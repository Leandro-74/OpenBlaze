//! Frame encoding and decoding.

use bytes::{BufMut, BytesMut};

use crate::error::{Error, Result};

/// First magic byte of a frame.
pub const MAGIC: [u8; 2] = [0xA5, 0x5A];
/// Protocol version understood by this codec.
pub const VERSION: u8 = 0x01;
/// Fixed header size in bytes.
pub const HEADER_LEN: usize = 7;
/// Size of the checksum field in bytes.
const CHECKSUM_LEN: usize = 1;
/// Largest payload the codec accepts.
pub const MAX_PAYLOAD_LEN: usize = 512;

/// A single protocol frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    /// Command identifier.
    pub command: u8,
    /// Sender sequence number.
    pub sequence: u8,
    /// Command payload.
    pub payload: Vec<u8>,
}

impl Frame {
    /// Creates a frame from its parts.
    #[must_use]
    pub fn new(command: u8, sequence: u8, payload: impl Into<Vec<u8>>) -> Self {
        Self {
            command,
            sequence,
            payload: payload.into(),
        }
    }

    /// Encodes the frame into its wire representation.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Protocol`] when the payload is larger than
    /// [`MAX_PAYLOAD_LEN`].
    pub fn encode(&self) -> Result<Vec<u8>> {
        let payload_len = self.payload.len();
        if payload_len > MAX_PAYLOAD_LEN {
            return Err(Error::Protocol(format!(
                "payload length {payload_len} exceeds maximum {MAX_PAYLOAD_LEN}"
            )));
        }

        let mut buffer = BytesMut::with_capacity(HEADER_LEN + payload_len + CHECKSUM_LEN);
        buffer.put_u8(MAGIC[0]);
        buffer.put_u8(MAGIC[1]);
        buffer.put_u8(VERSION);
        buffer.put_u8(self.command);
        buffer.put_u8(self.sequence);
        // The length is bounded by MAX_PAYLOAD_LEN, which fits in a u16.
        buffer.put_u16_le(payload_len as u16);
        buffer.put_slice(&self.payload);
        let checksum = checksum(&buffer[2..]);
        buffer.put_u8(checksum);
        Ok(buffer.to_vec())
    }

    /// Decodes a frame from its wire representation.
    ///
    /// The input must contain exactly one frame.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Protocol`] when the input is truncated, has a bad
    /// magic or version, declares an oversized payload, has an unexpected
    /// length, or fails the checksum.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < HEADER_LEN + CHECKSUM_LEN {
            return Err(Error::Protocol(format!(
                "frame is too short: {} bytes",
                bytes.len()
            )));
        }

        if bytes[0] != MAGIC[0] || bytes[1] != MAGIC[1] {
            return Err(Error::Protocol("invalid magic bytes".to_string()));
        }

        if bytes[2] != VERSION {
            return Err(Error::Protocol(format!(
                "unsupported protocol version {}",
                bytes[2]
            )));
        }

        let payload_len = usize::from(u16::from_le_bytes([bytes[5], bytes[6]]));
        if payload_len > MAX_PAYLOAD_LEN {
            return Err(Error::Protocol(format!(
                "payload length {payload_len} exceeds maximum {MAX_PAYLOAD_LEN}"
            )));
        }

        let expected_len = HEADER_LEN + payload_len + CHECKSUM_LEN;
        if bytes.len() != expected_len {
            return Err(Error::Protocol(format!(
                "frame length mismatch: expected {expected_len}, got {}",
                bytes.len()
            )));
        }

        let expected_checksum = checksum(&bytes[2..expected_len - CHECKSUM_LEN]);
        let actual_checksum = bytes[expected_len - CHECKSUM_LEN];
        if expected_checksum != actual_checksum {
            return Err(Error::Protocol(format!(
                "checksum mismatch: expected {expected_checksum:#04x}, got {actual_checksum:#04x}"
            )));
        }

        Ok(Self {
            command: bytes[3],
            sequence: bytes[4],
            payload: bytes[HEADER_LEN..expected_len - CHECKSUM_LEN].to_vec(),
        })
    }
}

/// Adds every byte, wrapping at 255.
fn checksum(bytes: &[u8]) -> u8 {
    bytes.iter().fold(0u8, |sum, byte| sum.wrapping_add(*byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_without_payload() {
        let frame = Frame::new(0x01, 0x00, Vec::new());
        let encoded = frame.encode().expect("frame should encode");
        assert_eq!(Frame::decode(&encoded).expect("frame should decode"), frame);
    }

    #[test]
    fn round_trip_with_payload() {
        let frame = Frame::new(0x2A, 0x10, vec![0x01, 0x02, 0x03, 0xFF]);
        let encoded = frame.encode().expect("frame should encode");
        assert_eq!(encoded.len(), HEADER_LEN + 4 + CHECKSUM_LEN);
        assert_eq!(Frame::decode(&encoded).expect("frame should decode"), frame);
        assert_eq!(&encoded[0..2], &MAGIC);
        assert_eq!(encoded[2], VERSION);
    }

    #[test]
    fn accepts_maximum_payload() {
        let frame = Frame::new(0x7F, 0xFE, vec![0x5A; MAX_PAYLOAD_LEN]);
        let encoded = frame.encode().expect("frame should encode");
        assert_eq!(Frame::decode(&encoded).expect("frame should decode"), frame);
    }

    #[test]
    fn encode_rejects_oversized_payload() {
        let frame = Frame::new(0x01, 0x00, vec![0x00; MAX_PAYLOAD_LEN + 1]);
        assert!(matches!(frame.encode(), Err(Error::Protocol(_))));
    }

    #[test]
    fn decode_rejects_short_input() {
        assert!(matches!(
            Frame::decode(&[MAGIC[0], MAGIC[1], VERSION]),
            Err(Error::Protocol(_))
        ));
        assert!(matches!(Frame::decode(&[]), Err(Error::Protocol(_))));
    }

    #[test]
    fn decode_rejects_bad_magic() {
        let mut encoded = Frame::new(0x01, 0x00, vec![0x00])
            .encode()
            .expect("frame should encode");
        encoded[0] = 0x00;
        assert!(matches!(Frame::decode(&encoded), Err(Error::Protocol(_))));
    }

    #[test]
    fn decode_rejects_bad_version() {
        let mut encoded = Frame::new(0x01, 0x00, vec![0x00])
            .encode()
            .expect("frame should encode");
        encoded[2] = 0x02;
        assert!(matches!(Frame::decode(&encoded), Err(Error::Protocol(_))));
    }

    #[test]
    fn decode_rejects_bad_checksum() {
        let mut encoded = Frame::new(0x01, 0x00, vec![0x00])
            .encode()
            .expect("frame should encode");
        let last = encoded.len() - 1;
        encoded[last] = encoded[last].wrapping_add(1);
        assert!(matches!(Frame::decode(&encoded), Err(Error::Protocol(_))));
    }

    #[test]
    fn decode_rejects_length_mismatch() {
        let encoded = Frame::new(0x01, 0x00, vec![0x00])
            .encode()
            .expect("frame should encode");

        let mut truncated = encoded.clone();
        truncated.pop();
        assert!(matches!(Frame::decode(&truncated), Err(Error::Protocol(_))));

        let mut extended = encoded;
        extended.push(0x00);
        assert!(matches!(Frame::decode(&extended), Err(Error::Protocol(_))));
    }

    #[test]
    fn decode_rejects_oversized_declared_length() {
        let bytes = [MAGIC[0], MAGIC[1], VERSION, 0x01, 0x00, 0x01, 0x02, 0x00];
        assert!(matches!(Frame::decode(&bytes), Err(Error::Protocol(_))));
    }
}
