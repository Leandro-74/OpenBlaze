//! FitCloudPro frame codec.
//!
//! The envelope is documented in `docs/PROTOCOL.md` and is provisional until
//! captures from a real watch confirm it. The codec has no I/O, so it can be
//! tested and fuzzed without Bluetooth hardware.

mod frame;

pub use frame::{Frame, HEADER_LEN, MAGIC, MAX_PAYLOAD_LEN, VERSION};
