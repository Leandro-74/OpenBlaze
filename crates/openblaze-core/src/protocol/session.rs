//! FitCloudPro session management over a BLE transport.

use futures::stream::BoxStream;

use super::gatt::{FITCLOUD_NOTIFY, FITCLOUD_WRITE};
use super::l1::{L1Frame, L1Reassembler};
use super::l2::L2Packet;
use crate::error::Result;
use crate::model::Notification;
use crate::transport::{BleTransport, WriteMode};

/// A FitCloudPro session bound to a connected BLE transport.
///
/// The session owns the outgoing sequence counter and a reassembler for
/// incoming notifications. It writes L1 frames to `FITCLOUD_WRITE` and listens
/// on `FITCLOUD_NOTIFY`.
pub struct FitCloudSession<'a, T: BleTransport + ?Sized> {
    transport: &'a T,
    sequence: u16,
    reassembler: L1Reassembler,
}

impl<'a, T: BleTransport + ?Sized> FitCloudSession<'a, T> {
    /// Creates a session with sequence 0 and an empty reassembler.
    #[must_use]
    pub fn new(transport: &'a T) -> Self {
        Self {
            transport,
            sequence: 0,
            reassembler: L1Reassembler::new(),
        }
    }

    /// Returns the next outgoing sequence number.
    #[must_use]
    pub const fn sequence(&self) -> u16 {
        self.sequence
    }

    /// Encodes and sends an L2 packet as an L1 data frame.
    ///
    /// Returns the sequence number that was used. The sequence advances only
    /// after a successful write.
    ///
    /// # Errors
    ///
    /// Returns a protocol error when the packet cannot be encoded and a
    /// transport error when the write fails.
    pub async fn send_packet(&mut self, packet: &L2Packet) -> Result<u16> {
        let payload = packet.encode()?;
        let sequence = self.sequence;
        self.send_frame(&L1Frame::new(sequence, payload)).await?;
        self.sequence = self.sequence.wrapping_add(1);
        Ok(sequence)
    }

    /// Encodes and sends one L1 frame to `FITCLOUD_WRITE`.
    ///
    /// # Errors
    ///
    /// Returns a protocol error when the frame cannot be encoded and a
    /// transport error when the write fails.
    pub async fn send_frame(&self, frame: &L1Frame) -> Result<()> {
        self.transport
            .write(FITCLOUD_WRITE, frame.encode()?, WriteMode::Auto)
            .await
    }

    /// Sends an L1 ACK for the given sequence.
    ///
    /// # Errors
    ///
    /// Returns a protocol error when the ACK cannot be encoded and a transport
    /// error when the write fails.
    pub async fn send_ack(&self, sequence: u16) -> Result<()> {
        self.send_frame(&L1Frame::ack(sequence)).await
    }

    /// Subscribes to `FITCLOUD_NOTIFY`.
    ///
    /// # Errors
    ///
    /// Returns a transport error when the subscription fails.
    pub async fn subscribe(&self) -> Result<()> {
        self.transport.subscribe(FITCLOUD_NOTIFY).await
    }

    /// Unsubscribes from `FITCLOUD_NOTIFY`.
    ///
    /// # Errors
    ///
    /// Returns a transport error when the operation fails.
    pub async fn unsubscribe(&self) -> Result<()> {
        self.transport.unsubscribe(FITCLOUD_NOTIFY).await
    }

    /// Returns the notification stream of the connected transport.
    ///
    /// # Errors
    ///
    /// Returns a transport error when the stream cannot be opened.
    pub async fn notifications(&self) -> Result<BoxStream<'static, Result<Notification>>> {
        self.transport.notifications().await
    }

    /// Feeds one BLE notification chunk into the reassembler.
    ///
    /// # Errors
    ///
    /// Returns a protocol error for invalid or corrupted input. The
    /// reassembler resets after an error.
    pub fn push_chunk(&mut self, chunk: &[u8]) -> Result<Option<L1Frame>> {
        self.reassembler.push(chunk)
    }

    /// Resets the incoming reassembler.
    pub fn reset(&mut self) {
        self.reassembler.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MockTransport;
    use crate::model::{DeviceInfo, GattCharacteristic, GattProfile, GattProperties, GattService};

    const DEVICE_ID: &str = "device-1";

    fn device() -> DeviceInfo {
        DeviceInfo {
            id: DEVICE_ID.to_string(),
            name: Some("GTR 3 Pro".to_string()),
            address: "AA:BB:CC:DD:EE:FF".to_string(),
            rssi: Some(-40),
            is_connected: false,
        }
    }

    fn profile() -> GattProfile {
        GattProfile {
            services: vec![GattService {
                uuid: super::super::gatt::FITCLOUD_SERVICE,
                characteristics: vec![
                    GattCharacteristic {
                        uuid: FITCLOUD_WRITE,
                        properties: GattProperties {
                            write: true,
                            ..GattProperties::default()
                        },
                        descriptors: Vec::new(),
                    },
                    GattCharacteristic {
                        uuid: FITCLOUD_NOTIFY,
                        properties: GattProperties {
                            read: true,
                            notify: true,
                            ..GattProperties::default()
                        },
                        descriptors: Vec::new(),
                    },
                ],
            }],
        }
    }

    async fn connected_transport() -> MockTransport {
        let transport = MockTransport::new(vec![device()], profile());
        transport
            .connect(DEVICE_ID.to_string())
            .await
            .expect("connect");
        transport
    }

    #[tokio::test]
    async fn send_packet_writes_encoded_l1_frame() {
        let transport = connected_transport().await;
        let mut session = FitCloudSession::new(&transport);
        let packet = L2Packet::single(0x07, 0x03, [0x02]);

        let sequence = session.send_packet(&packet).await.expect("send");

        assert_eq!(sequence, 0);
        let expected = L1Frame::new(0, packet.encode().expect("packet"))
            .encode()
            .expect("frame");
        assert_eq!(transport.writes(), vec![(FITCLOUD_WRITE, expected)]);
        assert_eq!(session.sequence(), 1);
    }

    #[tokio::test]
    async fn sequence_increments_across_packets() {
        let transport = connected_transport().await;
        let mut session = FitCloudSession::new(&transport);
        let packet = L2Packet::single(0x07, 0x03, [0x02]);

        assert_eq!(session.send_packet(&packet).await.expect("first"), 0);
        assert_eq!(session.send_packet(&packet).await.expect("second"), 1);

        let writes = transport.writes();
        assert_eq!(writes.len(), 2);
        assert_eq!(&writes[0].1[6..8], &[0x00, 0x00]);
        assert_eq!(&writes[1].1[6..8], &[0x00, 0x01]);
    }

    #[tokio::test]
    async fn reassembles_response_across_two_chunks() {
        let transport = connected_transport().await;
        let mut session = FitCloudSession::new(&transport);
        let frame = L1Frame::new(0, [0x07, 0x00, 0x03, 0x00, 0x01, 0x02]);
        let encoded = frame.encode().expect("frame");

        assert_eq!(session.push_chunk(&encoded[..8]).expect("header"), None);
        assert_eq!(
            session
                .push_chunk(&encoded[8..11])
                .expect("first payload chunk"),
            None
        );
        assert_eq!(
            session
                .push_chunk(&encoded[11..])
                .expect("second payload chunk"),
            Some(frame)
        );
    }

    #[tokio::test]
    async fn sends_ack_on_write_channel() {
        let transport = connected_transport().await;
        let session = FitCloudSession::new(&transport);

        session.send_ack(7).await.expect("ack");

        assert_eq!(
            transport.writes(),
            vec![(FITCLOUD_WRITE, L1Frame::ack(7).encode().expect("ack"))]
        );
    }

    #[tokio::test]
    async fn rejects_invalid_crc_and_recovers() {
        let transport = connected_transport().await;
        let mut session = FitCloudSession::new(&transport);
        let frame = L1Frame::new(0, [0x01, 0x02]);
        let mut encoded = frame.encode().expect("frame");
        encoded[5] ^= 0x01;

        assert_eq!(session.push_chunk(&encoded[..8]).expect("header"), None);
        assert!(session.push_chunk(&encoded[8..]).is_err());

        let valid = frame.encode().expect("frame");
        assert_eq!(
            session.push_chunk(&valid).expect("valid frame"),
            Some(frame)
        );
    }

    #[tokio::test]
    async fn subscribe_uses_notify_characteristic() {
        let transport = connected_transport().await;
        let session = FitCloudSession::new(&transport);

        session.subscribe().await.expect("subscribe");

        assert_eq!(transport.subscriptions(), vec![FITCLOUD_NOTIFY]);
    }
}
