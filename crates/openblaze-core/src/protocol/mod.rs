//! FitCloudPro protocol codecs and supporting utilities.

pub mod airsync;
pub mod crc;
pub mod gatt;
pub mod hex;
pub mod l1;
pub mod l2;
pub mod session;

pub use airsync::{Pedometer, parse_pedometer};
pub use crc::crc16_arc;
pub use hex::{format_hex_bytes, parse_hex_bytes, printable_preview};
pub use l1::{L1_HEADER_LEN, L1_MAGIC, L1_MAX_PAYLOAD_LEN, L1Flags, L1Frame, L1Reassembler};
pub use l2::{DecodedWatchFrame, L2Entry, L2Packet, MediaAction, WatchEvent};
pub use session::FitCloudSession;
