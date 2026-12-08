//! FitCloudPro L2 packets and watch event decoding.

use serde::{Deserialize, Serialize};

use super::l1::{L1Flags, L1Frame};
use crate::error::{Error, Result};

/// One key-value entry inside an L2 packet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct L2Entry {
    /// Entry key.
    pub key: u8,
    /// Entry value.
    pub value: Vec<u8>,
}

/// An L2 command packet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct L2Packet {
    /// Command identifier.
    pub command: u8,
    /// Protocol version.
    pub version: u8,
    /// Key-value entries.
    pub entries: Vec<L2Entry>,
}

impl L2Packet {
    /// Creates a packet.
    #[must_use]
    pub fn new(command: u8, version: u8, entries: Vec<L2Entry>) -> Self {
        Self {
            command,
            version,
            entries,
        }
    }

    /// Creates a version 0 packet with one entry.
    #[must_use]
    pub fn single(command: u8, key: u8, value: impl Into<Vec<u8>>) -> Self {
        Self {
            command,
            version: 0,
            entries: vec![L2Entry {
                key,
                value: value.into(),
            }],
        }
    }

    /// Encodes the packet.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Protocol`] when an entry value does not fit in a
    /// `u16`.
    pub fn encode(&self) -> Result<Vec<u8>> {
        let mut bytes = Vec::new();
        bytes.push(self.command);
        bytes.push(self.version);

        for entry in &self.entries {
            let length = u16::try_from(entry.value.len()).map_err(|_| {
                Error::Protocol(format!(
                    "L2 entry value length {} exceeds {}",
                    entry.value.len(),
                    u16::MAX
                ))
            })?;
            bytes.push(entry.key);
            bytes.extend_from_slice(&length.to_be_bytes());
            bytes.extend_from_slice(&entry.value);
        }

        Ok(bytes)
    }

    /// Decodes an L2 packet.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Protocol`] when the packet is shorter than the fixed
    /// fields, an entry header is truncated, or an entry value is truncated.
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < 2 {
            return Err(Error::Protocol(format!(
                "L2 packet is too short: {} bytes",
                bytes.len()
            )));
        }

        let command = bytes[0];
        let version = bytes[1];
        let mut entries = Vec::new();
        let mut offset = 2;

        while offset < bytes.len() {
            if bytes.len() - offset < 3 {
                return Err(Error::Protocol("L2 entry header is truncated".to_string()));
            }

            let key = bytes[offset];
            let length = usize::from(u16::from_be_bytes([bytes[offset + 1], bytes[offset + 2]]));
            offset += 3;

            let end = offset + length;
            if end > bytes.len() {
                return Err(Error::Protocol(format!(
                    "L2 entry value is truncated: expected {length} bytes"
                )));
            }

            entries.push(L2Entry {
                key,
                value: bytes[offset..end].to_vec(),
            });
            offset = end;
        }

        Ok(Self {
            command,
            version,
            entries,
        })
    }
}

/// A media action reported by the watch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaAction {
    /// Play or pause the current track.
    PlayPause,
    /// Skip to the next track.
    Next,
    /// Return to the previous track.
    Previous,
    /// Increase the volume.
    VolumeUp,
    /// Decrease the volume.
    VolumeDown,
    /// An action byte this decoder does not recognize.
    Unknown(u8),
}

impl MediaAction {
    /// Maps a raw action byte to a typed action.
    #[must_use]
    pub const fn from_byte(byte: u8) -> Self {
        match byte {
            0x02 => Self::PlayPause,
            0x03 => Self::Next,
            0x04 => Self::Previous,
            0x05 => Self::VolumeUp,
            0x06 => Self::VolumeDown,
            other => Self::Unknown(other),
        }
    }

    /// Returns the raw action byte.
    #[must_use]
    pub const fn to_byte(self) -> u8 {
        match self {
            Self::PlayPause => 0x02,
            Self::Next => 0x03,
            Self::Previous => 0x04,
            Self::VolumeUp => 0x05,
            Self::VolumeDown => 0x06,
            Self::Unknown(byte) => byte,
        }
    }
}

impl std::fmt::Display for MediaAction {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::PlayPause => formatter.write_str("Play/Pause"),
            Self::Next => formatter.write_str("Next Track"),
            Self::Previous => formatter.write_str("Previous Track"),
            Self::VolumeUp => formatter.write_str("Volume Up"),
            Self::VolumeDown => formatter.write_str("Volume Down"),
            Self::Unknown(byte) => write!(formatter, "Unknown media action 0x{byte:02X}"),
        }
    }
}

/// A decoded event from the watch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WatchEvent {
    /// A media control action.
    MediaControl(MediaAction),
    /// A find-phone request.
    FindPhone,
    /// An event this decoder does not recognize yet.
    Unknown {
        /// Command identifier.
        command: u8,
        /// Protocol version.
        version: u8,
        /// Raw entries.
        entries: Vec<L2Entry>,
    },
}

impl WatchEvent {
    /// Decodes an event from an L2 packet.
    #[must_use]
    pub fn decode(packet: &L2Packet) -> Self {
        if packet.command == 0x07
            && packet.version == 0
            && let Some(entry) = packet.entries.iter().find(|entry| entry.key == 0x03)
            && entry.value.len() == 1
        {
            return Self::MediaControl(MediaAction::from_byte(entry.value[0]));
        }

        if packet.command == 0x02
            && packet.version == 0
            && let Some(entry) = packet.entries.iter().find(|entry| entry.key == 0x3C)
            && entry.value.is_empty()
        {
            return Self::FindPhone;
        }

        Self::Unknown {
            command: packet.command,
            version: packet.version,
            entries: packet.entries.clone(),
        }
    }

    /// Returns a short human-readable label.
    #[must_use]
    pub fn label(&self) -> String {
        match self {
            Self::MediaControl(action) => format!("media control: {action}"),
            Self::FindPhone => "find phone".to_string(),
            Self::Unknown { command, .. } => {
                format!("unknown event command 0x{command:02X}")
            }
        }
    }
}

/// A decoded L1 frame with optional L2 and event data.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DecodedWatchFrame {
    /// Sequence identifier.
    pub sequence: u16,
    /// Frame flags.
    pub flags: L1Flags,
    /// Raw L2 payload.
    pub payload: Vec<u8>,
    /// Decoded command, when the frame is a data frame.
    pub command: Option<u8>,
    /// Decoded version, when the frame is a data frame.
    pub version: Option<u8>,
    /// Decoded entries, when the frame is a data frame.
    pub entries: Vec<L2Entry>,
    /// Decoded event, when the frame is a data frame.
    pub event: Option<WatchEvent>,
    /// L2 decoding error, when the payload is not a valid packet.
    pub error: Option<String>,
}

impl DecodedWatchFrame {
    /// Decodes an L1 frame.
    #[must_use]
    pub fn from_l1(frame: L1Frame) -> Self {
        if frame.flags.is_ack() || frame.flags.is_error() {
            return Self {
                sequence: frame.sequence,
                flags: frame.flags,
                payload: frame.payload,
                command: None,
                version: None,
                entries: Vec::new(),
                event: None,
                error: None,
            };
        }

        match L2Packet::decode(&frame.payload) {
            Ok(packet) => {
                let event = WatchEvent::decode(&packet);
                Self {
                    sequence: frame.sequence,
                    flags: frame.flags,
                    payload: frame.payload,
                    command: Some(packet.command),
                    version: Some(packet.version),
                    entries: packet.entries,
                    event: Some(event),
                    error: None,
                }
            }
            Err(error) => Self {
                sequence: frame.sequence,
                flags: frame.flags,
                payload: frame.payload,
                command: None,
                version: None,
                entries: Vec::new(),
                event: None,
                error: Some(error.to_string()),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::hex::format_hex_bytes;

    #[test]
    fn decodes_captured_media_control_packet() {
        let packet =
            L2Packet::decode(&[0x07, 0x00, 0x03, 0x00, 0x01, 0x02]).expect("packet should decode");
        assert_eq!(packet.command, 0x07);
        assert_eq!(packet.version, 0);
        assert_eq!(packet.entries.len(), 1);
        assert_eq!(packet.entries[0].key, 0x03);
        assert_eq!(packet.entries[0].value, vec![0x02]);
        assert_eq!(
            WatchEvent::decode(&packet),
            WatchEvent::MediaControl(MediaAction::PlayPause)
        );
    }

    #[test]
    fn decodes_captured_find_phone_packet() {
        let packet =
            L2Packet::decode(&[0x02, 0x00, 0x3C, 0x00, 0x00]).expect("packet should decode");
        assert_eq!(packet.command, 0x02);
        assert_eq!(packet.entries[0].key, 0x3C);
        assert!(packet.entries[0].value.is_empty());
        assert_eq!(WatchEvent::decode(&packet), WatchEvent::FindPhone);
    }

    #[test]
    fn packet_round_trips_with_multiple_entries() {
        let packet = L2Packet::new(
            0x10,
            0,
            vec![
                L2Entry {
                    key: 0x01,
                    value: vec![0xAA, 0xBB],
                },
                L2Entry {
                    key: 0x02,
                    value: Vec::new(),
                },
            ],
        );
        let encoded = packet.encode().expect("packet should encode");
        assert_eq!(format_hex_bytes(&encoded), "10 00 01 00 02 AA BB 02 00 00");
        assert_eq!(L2Packet::decode(&encoded).expect("packet"), packet);
    }

    #[test]
    fn unknown_events_are_preserved() {
        let packet = L2Packet::single(0x55, 0xAA, [0x01, 0x02]);
        assert_eq!(
            WatchEvent::decode(&packet),
            WatchEvent::Unknown {
                command: 0x55,
                version: 0,
                entries: packet.entries.clone(),
            }
        );
    }

    #[test]
    fn media_actions_map_all_confirmed_bytes() {
        let cases = [
            (0x02, MediaAction::PlayPause, "Play/Pause"),
            (0x03, MediaAction::Next, "Next Track"),
            (0x04, MediaAction::Previous, "Previous Track"),
            (0x05, MediaAction::VolumeUp, "Volume Up"),
            (0x06, MediaAction::VolumeDown, "Volume Down"),
        ];
        for (byte, action, label) in cases {
            assert_eq!(MediaAction::from_byte(byte), action);
            assert_eq!(action.to_byte(), byte);
            assert_eq!(action.to_string(), label);
        }
    }

    #[test]
    fn media_actions_keep_unknown_bytes() {
        let action = MediaAction::from_byte(0x42);
        assert_eq!(action, MediaAction::Unknown(0x42));
        assert_eq!(action.to_byte(), 0x42);
        assert_eq!(action.to_string(), "Unknown media action 0x42");
    }

    #[test]
    fn media_event_labels_are_readable() {
        let event = WatchEvent::MediaControl(MediaAction::VolumeUp);
        assert_eq!(event.label(), "media control: Volume Up");
    }

    #[test]
    fn rejects_truncated_entry_header() {
        assert!(L2Packet::decode(&[0x07, 0x00, 0x01]).is_err());
    }

    #[test]
    fn rejects_truncated_entry_value() {
        assert!(L2Packet::decode(&[0x07, 0x00, 0x03, 0x00, 0x05, 0x02]).is_err());
    }

    #[test]
    fn decoded_frame_keeps_ack_without_l2_error() {
        let decoded = DecodedWatchFrame::from_l1(L1Frame::ack(3));
        assert_eq!(decoded.sequence, 3);
        assert!(decoded.flags.is_ack());
        assert!(decoded.error.is_none());
        assert!(decoded.event.is_none());
    }

    #[test]
    fn decoded_frame_reports_invalid_l2_payload() {
        let decoded = DecodedWatchFrame::from_l1(L1Frame::new(0, [0x07]));
        assert!(decoded.error.is_some());
        assert!(decoded.command.is_none());
    }
}
