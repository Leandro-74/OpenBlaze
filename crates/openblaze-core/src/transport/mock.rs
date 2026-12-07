//! Deterministic in-memory transport for tests and examples.

use std::collections::{BTreeSet, HashMap};
use std::sync::Mutex;
use std::time::Duration;

use futures::StreamExt;
use futures::future::{BoxFuture, FutureExt, ready};
use futures::stream::BoxStream;
use uuid::Uuid;

use super::{BleTransport, TransportFuture, WriteMode};
use crate::error::{Error, Result};
use crate::model::{DeviceInfo, GattProfile, Notification, ScanFilter};

/// A transport that answers from memory.
///
/// Use it to test front ends and protocol code without a Bluetooth adapter.
/// Writes are recorded in order and reads return values registered with
/// [`MockTransport::with_read`].
#[derive(Debug)]
pub struct MockTransport {
    state: Mutex<MockState>,
}

#[derive(Debug, Default)]
struct MockState {
    devices: Vec<DeviceInfo>,
    profile: GattProfile,
    connected_id: Option<String>,
    reads: HashMap<Uuid, Vec<u8>>,
    writes: Vec<(Uuid, Vec<u8>, WriteMode)>,
    subscriptions: BTreeSet<Uuid>,
}

impl MockTransport {
    /// Creates a transport with the given devices and GATT profile.
    #[must_use]
    pub fn new(devices: Vec<DeviceInfo>, profile: GattProfile) -> Self {
        Self {
            state: Mutex::new(MockState {
                devices,
                profile,
                ..MockState::default()
            }),
        }
    }

    /// Registers the value returned when a characteristic is read.
    #[must_use]
    pub fn with_read(self, characteristic: Uuid, value: impl Into<Vec<u8>>) -> Self {
        self.lock().reads.insert(characteristic, value.into());
        self
    }

    /// Returns every write performed so far, in order.
    #[must_use]
    pub fn writes(&self) -> Vec<(Uuid, Vec<u8>)> {
        self.lock()
            .writes
            .iter()
            .map(|(uuid, data, _)| (*uuid, data.clone()))
            .collect()
    }

    /// Returns every write with the mode that was used.
    #[must_use]
    pub fn writes_with_mode(&self) -> Vec<(Uuid, Vec<u8>, WriteMode)> {
        self.lock().writes.clone()
    }

    /// Returns the characteristics with active subscriptions.
    #[must_use]
    pub fn subscriptions(&self) -> Vec<Uuid> {
        self.lock().subscriptions.iter().copied().collect()
    }

    /// Returns the identifier of the connected device, if any.
    #[must_use]
    pub fn connected_device(&self) -> Option<String> {
        self.lock().connected_id.clone()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, MockState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

impl BleTransport for MockTransport {
    fn scan(&self, filter: ScanFilter, _timeout: Duration) -> TransportFuture<'_, Vec<DeviceInfo>> {
        let devices = self
            .lock()
            .devices
            .iter()
            .filter(|device| filter.matches(device))
            .cloned()
            .collect();
        ready(Ok(devices)).boxed()
    }

    fn connect(&self, device_id: String) -> TransportFuture<'_, ()> {
        let mut state = self.lock();
        let result = if state.devices.iter().any(|device| device.id == device_id) {
            state.connected_id = Some(device_id);
            Ok(())
        } else {
            Err(Error::DeviceNotFound(device_id))
        };
        ready(result).boxed()
    }

    fn disconnect(&self) -> TransportFuture<'_, ()> {
        self.lock().connected_id = None;
        ready(Ok(())).boxed()
    }

    fn is_connected(&self) -> TransportFuture<'_, bool> {
        ready(Ok(self.lock().connected_id.is_some())).boxed()
    }

    fn gatt_profile(&self) -> TransportFuture<'_, GattProfile> {
        let state = self.lock();
        let result = if state.connected_id.is_some() {
            Ok(state.profile.clone())
        } else {
            Err(Error::NotConnected)
        };
        ready(result).boxed()
    }

    fn read(&self, characteristic: Uuid) -> TransportFuture<'_, Vec<u8>> {
        let state = self.lock();
        let result = if state.connected_id.is_none() {
            Err(Error::NotConnected)
        } else if state.profile.characteristic(characteristic).is_none() {
            Err(Error::CharacteristicNotFound(characteristic))
        } else {
            Ok(state
                .reads
                .get(&characteristic)
                .cloned()
                .unwrap_or_default())
        };
        ready(result).boxed()
    }

    fn write(
        &self,
        characteristic: Uuid,
        data: Vec<u8>,
        mode: WriteMode,
    ) -> TransportFuture<'_, ()> {
        let mut state = self.lock();
        let result = if state.connected_id.is_none() {
            Err(Error::NotConnected)
        } else {
            match state.profile.characteristic(characteristic) {
                None => Err(Error::CharacteristicNotFound(characteristic)),
                Some(characteristic_info) => {
                    let selected = match mode {
                        WriteMode::Auto if characteristic_info.properties.write => {
                            Some(WriteMode::WithResponse)
                        }
                        WriteMode::Auto
                            if characteristic_info.properties.write_without_response =>
                        {
                            Some(WriteMode::WithoutResponse)
                        }
                        WriteMode::WithResponse if characteristic_info.properties.write => {
                            Some(WriteMode::WithResponse)
                        }
                        WriteMode::WithoutResponse
                            if characteristic_info.properties.write_without_response =>
                        {
                            Some(WriteMode::WithoutResponse)
                        }
                        _ => None,
                    };

                    match selected {
                        Some(selected) => {
                            state.writes.push((characteristic, data, selected));
                            Ok(())
                        }
                        None => Err(Error::UnsupportedOperation {
                            uuid: characteristic,
                            operation: "write",
                        }),
                    }
                }
            }
        };
        ready(result).boxed()
    }

    fn subscribe(&self, characteristic: Uuid) -> TransportFuture<'_, ()> {
        let mut state = self.lock();
        let result = if state.connected_id.is_none() {
            Err(Error::NotConnected)
        } else {
            match state.profile.characteristic(characteristic) {
                None => Err(Error::CharacteristicNotFound(characteristic)),
                Some(characteristic_info)
                    if characteristic_info.properties.notify
                        || characteristic_info.properties.indicate =>
                {
                    state.subscriptions.insert(characteristic);
                    Ok(())
                }
                Some(_) => Err(Error::UnsupportedOperation {
                    uuid: characteristic,
                    operation: "subscribe",
                }),
            }
        };
        ready(result).boxed()
    }

    fn unsubscribe(&self, characteristic: Uuid) -> TransportFuture<'_, ()> {
        self.lock().subscriptions.remove(&characteristic);
        ready(Ok(())).boxed()
    }

    fn notifications(&self) -> BoxFuture<'_, Result<BoxStream<'static, Result<Notification>>>> {
        let connected = self.lock().connected_id.is_some();
        async move {
            if !connected {
                return Err(Error::NotConnected);
            }
            Ok(futures::stream::empty::<Result<Notification>>().boxed())
        }
        .boxed()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{GattCharacteristic, GattProperties, GattService};

    const DEVICE_ID: &str = "device-1";
    const READ_UUID: u128 = 0x1000;
    const WRITE_UUID: u128 = 0x1001;
    const NOTIFY_UUID: u128 = 0x1002;

    fn device() -> DeviceInfo {
        DeviceInfo {
            id: DEVICE_ID.to_string(),
            name: Some("Zeblaze GTR 3 Pro".to_string()),
            address: "AA:BB:CC:DD:EE:FF".to_string(),
            rssi: Some(-45),
            is_connected: false,
        }
    }

    fn profile() -> GattProfile {
        GattProfile {
            services: vec![GattService {
                uuid: Uuid::from_u128(0x2000),
                characteristics: vec![
                    GattCharacteristic {
                        uuid: Uuid::from_u128(READ_UUID),
                        properties: GattProperties {
                            read: true,
                            ..GattProperties::default()
                        },
                        descriptors: Vec::new(),
                    },
                    GattCharacteristic {
                        uuid: Uuid::from_u128(WRITE_UUID),
                        properties: GattProperties {
                            write: true,
                            ..GattProperties::default()
                        },
                        descriptors: Vec::new(),
                    },
                    GattCharacteristic {
                        uuid: Uuid::from_u128(NOTIFY_UUID),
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

    #[tokio::test]
    async fn scan_applies_filter() {
        let transport = MockTransport::new(vec![device()], profile());
        let filter = ScanFilter {
            name_contains: Some("gtr".to_string()),
            ..ScanFilter::default()
        };
        let devices = transport
            .scan(filter, Duration::from_millis(1))
            .await
            .expect("scan should succeed");
        assert_eq!(devices.len(), 1);
        assert_eq!(devices[0].id, DEVICE_ID);
    }

    #[tokio::test]
    async fn scan_hides_devices_that_do_not_match() {
        let transport = MockTransport::new(vec![device()], profile());
        let filter = ScanFilter {
            name_contains: Some("other".to_string()),
            ..ScanFilter::default()
        };
        let devices = transport
            .scan(filter, Duration::from_millis(1))
            .await
            .expect("scan should succeed");
        assert!(devices.is_empty());
    }

    #[tokio::test]
    async fn connect_rejects_unknown_device() {
        let transport = MockTransport::new(vec![device()], profile());
        let error = transport
            .connect("missing".to_string())
            .await
            .expect_err("unknown device must fail");
        assert!(matches!(error, Error::DeviceNotFound(_)));
    }

    #[tokio::test]
    async fn connected_device_exposes_profile() {
        let transport = MockTransport::new(vec![device()], profile());
        assert!(!transport.is_connected().await.expect("state should load"));

        transport
            .connect(DEVICE_ID.to_string())
            .await
            .expect("connect");
        assert!(transport.is_connected().await.expect("state should load"));
        assert_eq!(transport.connected_device().as_deref(), Some(DEVICE_ID));

        let discovered = transport.gatt_profile().await.expect("profile");
        assert_eq!(discovered, profile());

        transport.disconnect().await.expect("disconnect");
        assert!(!transport.is_connected().await.expect("state should load"));
    }

    #[tokio::test]
    async fn operations_require_a_connection() {
        let transport = MockTransport::new(vec![device()], profile());
        assert!(matches!(
            transport.gatt_profile().await,
            Err(Error::NotConnected)
        ));
        assert!(matches!(
            transport.read(Uuid::from_u128(READ_UUID)).await,
            Err(Error::NotConnected)
        ));
        assert!(matches!(
            transport.notifications().await,
            Err(Error::NotConnected)
        ));
    }

    #[tokio::test]
    async fn read_returns_registered_value() {
        let transport = MockTransport::new(vec![device()], profile())
            .with_read(Uuid::from_u128(READ_UUID), [0x2A]);
        transport
            .connect(DEVICE_ID.to_string())
            .await
            .expect("connect");
        let value = transport
            .read(Uuid::from_u128(READ_UUID))
            .await
            .expect("read");
        assert_eq!(value, vec![0x2A]);
    }

    #[tokio::test]
    async fn read_rejects_unknown_characteristic() {
        let transport = MockTransport::new(vec![device()], profile());
        transport
            .connect(DEVICE_ID.to_string())
            .await
            .expect("connect");
        assert!(matches!(
            transport.read(Uuid::from_u128(0x9999)).await,
            Err(Error::CharacteristicNotFound(_))
        ));
    }

    #[tokio::test]
    async fn write_is_recorded() {
        let transport = MockTransport::new(vec![device()], profile());
        transport
            .connect(DEVICE_ID.to_string())
            .await
            .expect("connect");
        transport
            .write(
                Uuid::from_u128(WRITE_UUID),
                vec![0x01, 0x02],
                WriteMode::Auto,
            )
            .await
            .expect("write");
        assert_eq!(
            transport.writes(),
            vec![(Uuid::from_u128(WRITE_UUID), vec![0x01, 0x02])]
        );
        assert_eq!(
            transport.writes_with_mode(),
            vec![(
                Uuid::from_u128(WRITE_UUID),
                vec![0x01, 0x02],
                WriteMode::WithResponse
            )]
        );
    }

    #[tokio::test]
    async fn write_rejects_read_only_characteristic() {
        let transport = MockTransport::new(vec![device()], profile());
        transport
            .connect(DEVICE_ID.to_string())
            .await
            .expect("connect");
        assert!(matches!(
            transport
                .write(Uuid::from_u128(READ_UUID), vec![0x01], WriteMode::Auto)
                .await,
            Err(Error::UnsupportedOperation { .. })
        ));
    }

    #[tokio::test]
    async fn write_rejects_unsupported_mode() {
        let transport = MockTransport::new(vec![device()], profile());
        transport
            .connect(DEVICE_ID.to_string())
            .await
            .expect("connect");
        assert!(matches!(
            transport
                .write(
                    Uuid::from_u128(WRITE_UUID),
                    vec![0x01],
                    WriteMode::WithoutResponse
                )
                .await,
            Err(Error::UnsupportedOperation { .. })
        ));
    }

    #[tokio::test]
    async fn subscribe_tracks_notifying_characteristics() {
        let transport = MockTransport::new(vec![device()], profile());
        transport
            .connect(DEVICE_ID.to_string())
            .await
            .expect("connect");
        transport
            .subscribe(Uuid::from_u128(NOTIFY_UUID))
            .await
            .expect("subscribe");
        assert_eq!(
            transport.subscriptions(),
            vec![Uuid::from_u128(NOTIFY_UUID)]
        );
        transport
            .unsubscribe(Uuid::from_u128(NOTIFY_UUID))
            .await
            .expect("unsubscribe");
        assert!(transport.subscriptions().is_empty());
    }

    #[tokio::test]
    async fn subscribe_rejects_non_notifying_characteristic() {
        let transport = MockTransport::new(vec![device()], profile());
        transport
            .connect(DEVICE_ID.to_string())
            .await
            .expect("connect");
        assert!(matches!(
            transport.subscribe(Uuid::from_u128(READ_UUID)).await,
            Err(Error::UnsupportedOperation { .. })
        ));
    }
}
