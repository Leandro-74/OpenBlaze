//! FitCloudPro L1 header, frame encoding, and BLE stream reassembly.

use serde::{Deserialize, Serialize};

use super::crc::crc16_arc;
use crate::error::{Error, Result};

/// Magic byte that starts every L1 header.
pub const L1_MAGIC: u8 = 0xAB;
/// Size of the fixed L1 header.
pub const L1_HEADER_LEN: usize = 8;
/// Maximum L2 payload size representable by the header.
pub const L1_MAX_PAYLOAD_LEN: usize = u16::MAX as usize;

/// L1 flags byte.
///
/// Bits 0..3 carry the version, bit 4 marks an ACK, and bit 5 marks an error.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct L1Flags(u8);

impl L1Flags {
    /// Data frame with version 0.
    pub const DATA: Self = Self(0x00);
    /// ACK frame with version 0.
    pub const ACK: Self = Self(0x10);
    /// Error frame with version 0.
    pub const ERROR: Self = Self(0x20);

    /// Builds flags from the raw byte.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        Self(byte)
    }

    /// Returns the raw byte.
    #[must_use]
    pub const fn to_byte(self) -> u8 {
        self.0
    }

    /// Returns the protocol version in the low nibble.
    #[must_use]
    pub const fn version(self) -> u8 {
        self.0 & 0x0F
    }

    /// Returns true for an ACK frame.
    #[must_use]
    pub const fn is_ack(self) -> bool {
        self.0 & 0x10 != 0
    }

    /// Returns true for an error frame.
    #[must_use]
    pub const fn is_error(self) -> bool {
        self.0 & 0x20 != 0
    }
}

/// A complete L1 frame.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct L1Frame {
    /// Frame flags.
    pub flags: L1Flags,
    /// Sequence identifier.
    pub sequence: u16,
    /// L2 payload.
    pub payload: Vec<u8>,
}

impl L1Frame {
    /// Creates a data frame.
    #[must_use]
    pub fn new(sequence: u16, payload: impl Into<Vec<u8>>) -> Self {
        Self {
            flags: L1Flags::DATA,
            sequence,
            payload: payload.into(),
        }
    }

    /// Creates an ACK frame with an empty payload.
    #[must_use]
    pub fn ack(sequence: u16) -> Self {
        Self {
            flags: L1Flags::ACK,
            sequence,
            payload: Vec::new(),
        }
    }

    /// Creates an error frame.
    #[must_use]
    pub fn error(sequence: u16, payload: impl Into<Vec<u8>>) -> Self {
        Self {
            flags: L1Flags::ERROR,
            sequence,
            payload: payload.into(),
        }
    }

    /// Encodes the frame, including the header and CRC.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Protocol`] when the payload does not fit in a `u16`.
    pub fn encode(&self) -> Result<Vec<u8>> {
        let payload_len = u16::try_from(self.payload.len()).map_err(|_| {
            Error::Protocol(format!(
                "payload length {} exceeds {}",
                self.payload.len(),
                L1_MAX_PAYLOAD_LEN
            ))
        })?;
        let crc = crc16_arc(&self.payload);

        let mut bytes = Vec::with_capacity(L1_HEADER_LEN + self.payload.len());
        bytes.push(L1_MAGIC);
        bytes.push(self.flags.to_byte());
        bytes.extend_from_slice(&payload_len.to_be_bytes());
        bytes.extend_from_slice(&crc.to_be_bytes());
        bytes.extend_from_slice(&self.sequence.to_be_bytes());
        bytes.extend_from_slice(&self.payload);
        Ok(bytes)
    }

    /// Decodes one complete L1 frame.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Protocol`] for a bad magic byte, a truncated buffer, a
    /// length mismatch, or a CRC mismatch.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < L1_HEADER_LEN {
            return Err(Error::Protocol(format!(
                "L1 frame is too short: {} bytes",
                bytes.len()
            )));
        }

        let header = L1Header::parse(&bytes[..L1_HEADER_LEN])?;
        let expected_len = L1_HEADER_LEN + header.payload_len;
        if bytes.len() != expected_len {
            return Err(Error::Protocol(format!(
                "L1 frame length mismatch: expected {expected_len}, got {}",
                bytes.len()
            )));
        }

        header.finish(&bytes[L1_HEADER_LEN..])
    }
}

#[derive(Debug, Clone, Copy)]
struct L1Header {
    flags: L1Flags,
    payload_len: usize,
    crc: u16,
    sequence: u16,
}

impl L1Header {
    fn parse(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < L1_HEADER_LEN {
            return Err(Error::Protocol(format!(
                "L1 header is too short: {} bytes",
                bytes.len()
            )));
        }

        if bytes[0] != L1_MAGIC {
            return Err(Error::Protocol(format!(
                "invalid L1 magic: expected {L1_MAGIC:#04x}, got {:#04x}",
                bytes[0]
            )));
        }

        Ok(Self {
            flags: L1Flags::from_byte(bytes[1]),
            payload_len: usize::from(u16::from_be_bytes([bytes[2], bytes[3]])),
            crc: u16::from_be_bytes([bytes[4], bytes[5]]),
            sequence: u16::from_be_bytes([bytes[6], bytes[7]]),
        })
    }

    fn finish(self, payload: &[u8]) -> Result<L1Frame> {
        let actual_crc = crc16_arc(payload);
        if actual_crc != self.crc {
            return Err(Error::Protocol(format!(
                "L1 CRC mismatch: expected {:#06x}, got {actual_crc:#06x}",
                self.crc
            )));
        }

        Ok(L1Frame {
            flags: self.flags,
            sequence: self.sequence,
            payload: payload.to_vec(),
        })
    }
}

/// Reassembles L1 frames from split BLE notifications.
///
/// The watch sends the 8-byte header in one notification and the L2 payload in
/// the following notification or notifications. A frame with an empty payload
/// completes as soon as the header arrives. Errors reset the assembler so the
/// next valid header can be accepted.
#[derive(Debug, Default)]
pub struct L1Reassembler {
    header: Option<L1Header>,
    payload: Vec<u8>,
}

impl L1Reassembler {
    /// Creates an empty reassembler.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears any partial frame.
    pub fn reset(&mut self) {
        self.header = None;
        self.payload.clear();
    }

    /// Returns true when a header has been received and the payload is
    /// incomplete.
    #[must_use]
    pub fn is_assembling(&self) -> bool {
        self.header.is_some()
    }

    /// Feeds one BLE notification chunk.
    ///
    /// Returns `Ok(Some(frame))` when a complete frame is available,
    /// `Ok(None)` otherwise, and an error for invalid or corrupted input. An
    /// error clears the assembler.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Protocol`] for a missing magic byte, a truncated
    /// header, an oversized payload, or a CRC mismatch.
    pub fn push(&mut self, chunk: &[u8]) -> Result<Option<L1Frame>> {
        if chunk.is_empty() {
            return Ok(None);
        }

        let result = if self.header.is_some() {
            self.append(chunk)
        } else {
            self.start(chunk)
        };

        if result.is_err() {
            self.reset();
        }
        result
    }

    fn start(&mut self, chunk: &[u8]) -> Result<Option<L1Frame>> {
        if chunk[0] != L1_MAGIC {
            return Err(Error::Protocol(format!(
                "invalid L1 magic: expected {L1_MAGIC:#04x}, got {:#04x}",
                chunk[0]
            )));
        }
        if chunk.len() < L1_HEADER_LEN {
            return Err(Error::Protocol(format!(
                "L1 header is too short: {} bytes",
                chunk.len()
            )));
        }

        let header = L1Header::parse(&chunk[..L1_HEADER_LEN])?;
        self.header = Some(header);
        self.payload.clear();

        if header.payload_len == 0 {
            if chunk.len() > L1_HEADER_LEN {
                return Err(Error::Protocol(
                    "unexpected bytes after an empty L1 payload".to_string(),
                ));
            }
            self.header = None;
            return header.finish(&[]).map(Some);
        }

        if chunk.len() == L1_HEADER_LEN {
            Ok(None)
        } else {
            self.append(&chunk[L1_HEADER_LEN..])
        }
    }

    fn append(&mut self, chunk: &[u8]) -> Result<Option<L1Frame>> {
        let Some(header) = self.header else {
            return Err(Error::Protocol(
                "L1 payload received without a header".to_string(),
            ));
        };

        let new_len = self.payload.len() + chunk.len();
        if new_len > header.payload_len {
            return Err(Error::Protocol(format!(
                "L1 payload overflow: expected {}, got at least {new_len}",
                header.payload_len
            )));
        }

        self.payload.extend_from_slice(chunk);
        if self.payload.len() < header.payload_len {
            return Ok(None);
        }

        self.header = None;
        let payload = std::mem::take(&mut self.payload);
        header.finish(&payload).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// L2 payload, CRC-16/ARC, and the sequence observed for the capture.
    const CAPTURED_VECTORS: [(&[u8], u16, u16); 6] = [
        (&[0x07, 0x00, 0x03, 0x00, 0x01, 0x02], 0xA281, 0),
        (&[0x07, 0x00, 0x03, 0x00, 0x01, 0x03], 0x6240, 1),
        (&[0x07, 0x00, 0x03, 0x00, 0x01, 0x04], 0xA001, 2),
        (&[0x07, 0x00, 0x03, 0x00, 0x01, 0x06], 0x6180, 3),
        (&[0x07, 0x00, 0x03, 0x00, 0x01, 0x05], 0x60C0, 4),
        (&[0x02, 0x00, 0x3C, 0x00, 0x00], 0xCCB9, 8),
    ];

    #[test]
    fn captured_vectors_match_crc_and_round_trip() {
        for (payload, expected_crc, sequence) in CAPTURED_VECTORS {
            assert_eq!(
                crc16_arc(payload),
                expected_crc,
                "payload {}",
                crate::protocol::hex::format_hex_bytes(payload)
            );

            let frame = L1Frame::new(sequence, payload);
            let encoded = frame.encode().expect("frame should encode");
            assert_eq!(&encoded[4..6], &expected_crc.to_be_bytes());
            assert_eq!(
                L1Frame::decode(&encoded).expect("frame should decode"),
                frame
            );
        }
    }

    #[test]
    fn reassembler_handles_all_captured_vectors_in_two_chunks() {
        for (payload, _crc, sequence) in CAPTURED_VECTORS {
            let encoded = L1Frame::new(sequence, payload)
                .encode()
                .expect("frame should encode");
            let mut reassembler = L1Reassembler::new();

            assert_eq!(
                reassembler.push(&encoded[..L1_HEADER_LEN]).expect("header"),
                None
            );
            let split = 2.min(payload.len());
            assert_eq!(
                reassembler
                    .push(&encoded[L1_HEADER_LEN..L1_HEADER_LEN + split])
                    .expect("first payload chunk"),
                None
            );
            let frame = reassembler
                .push(&encoded[L1_HEADER_LEN + split..])
                .expect("second payload chunk")
                .expect("frame should be complete");
            assert_eq!(frame.sequence, sequence);
            assert_eq!(frame.payload, payload);
        }
    }

    #[test]
    fn reassembler_accepts_header_and_payload_in_one_chunk() {
        let frame = L1Frame::new(7, [0x02, 0x00, 0x3C, 0x00, 0x00]);
        let encoded = frame.encode().expect("frame should encode");
        let mut reassembler = L1Reassembler::new();
        assert_eq!(reassembler.push(&encoded).expect("chunk"), Some(frame));
    }

    #[test]
    fn ack_has_empty_payload_and_zero_crc() {
        let frame = L1Frame::ack(5);
        let encoded = frame.encode().expect("frame should encode");
        assert_eq!(
            encoded,
            vec![0xAB, 0x10, 0x00, 0x00, 0x00, 0x00, 0x00, 0x05]
        );
        assert_eq!(L1Frame::decode(&encoded).expect("frame"), frame);
        assert!(frame.flags.is_ack());
        assert!(!frame.flags.is_error());
    }

    #[test]
    fn error_frame_round_trips() {
        let frame = L1Frame::error(9, [0x01]);
        let encoded = frame.encode().expect("frame should encode");
        let decoded = L1Frame::decode(&encoded).expect("frame");
        assert!(decoded.flags.is_error());
        assert_eq!(decoded.sequence, 9);
        assert_eq!(decoded.payload, vec![0x01]);
    }

    #[test]
    fn flags_carry_version_and_bits() {
        let flags = L1Flags::from_byte(0x13);
        assert_eq!(flags.version(), 3);
        assert!(flags.is_ack());
        assert!(!flags.is_error());
        assert_eq!(flags.to_byte(), 0x13);
    }

    #[test]
    fn reassembler_emits_empty_payload_frame_from_header_only() {
        let mut reassembler = L1Reassembler::new();
        let frame = reassembler
            .push(&[0xAB, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01])
            .expect("header")
            .expect("empty frame");
        assert_eq!(frame, L1Frame::new(1, Vec::new()));
    }

    #[test]
    fn reassembler_rejects_bad_magic_and_recovers() {
        let mut reassembler = L1Reassembler::new();
        assert!(reassembler.push(&[0x00]).is_err());
        assert!(!reassembler.is_assembling());

        let frame = L1Frame::new(0, [0x01]);
        let encoded = frame.encode().expect("frame");
        assert_eq!(
            reassembler.push(&encoded).expect("valid frame"),
            Some(frame)
        );
    }

    #[test]
    fn reassembler_rejects_crc_mismatch_and_recovers() {
        let mut reassembler = L1Reassembler::new();
        let frame = L1Frame::new(0, [0x07, 0x00, 0x03, 0x00, 0x01, 0x02]);
        let mut encoded = frame.encode().expect("frame");
        encoded[5] ^= 0x01;

        assert_eq!(
            reassembler.push(&encoded[..L1_HEADER_LEN]).expect("header"),
            None
        );
        assert!(reassembler.push(&encoded[L1_HEADER_LEN..]).is_err());
        assert!(!reassembler.is_assembling());

        let valid = frame.encode().expect("frame");
        assert_eq!(reassembler.push(&valid).expect("valid frame"), Some(frame));
    }

    #[test]
    fn reassembler_rejects_payload_overflow_and_recovers() {
        let mut reassembler = L1Reassembler::new();
        let encoded = L1Frame::new(0, [0x01, 0x02]).encode().expect("frame");
        assert_eq!(
            reassembler.push(&encoded[..L1_HEADER_LEN]).expect("header"),
            None
        );
        assert!(reassembler.push(&[0x01, 0x02, 0x03]).is_err());

        let valid = encoded;
        assert_eq!(
            reassembler.push(&valid).expect("valid frame"),
            Some(L1Frame::new(0, [0x01, 0x02]))
        );
    }
}
