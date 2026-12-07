//! FitCloudPro frame codec and supporting protocol utilities.

pub mod airsync;
mod frame;
pub mod gatt;
pub mod hex;

pub use airsync::{Pedometer, parse_pedometer};
pub use frame::{Frame, HEADER_LEN, MAGIC, MAX_PAYLOAD_LEN, VERSION};
pub use hex::{format_hex_bytes, parse_hex_bytes, printable_preview};
