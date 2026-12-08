//! Error types shared by the crate.

use thiserror::Error;
use uuid::Uuid;

/// Result type used across the crate.
pub type Result<T> = std::result::Result<T, Error>;

/// Errors returned by the core library.
#[derive(Debug, Error)]
pub enum Error {
    /// The platform Bluetooth stack returned an error.
    #[error("bluetooth error: {0}")]
    Bluetooth(String),

    /// No Bluetooth adapter is available on this machine.
    #[error("no bluetooth adapter is available")]
    AdapterUnavailable,

    /// The requested device was not found.
    #[error("device not found: {0}")]
    DeviceNotFound(String),

    /// The operation requires a connection, but there is none.
    #[error("device is not connected")]
    NotConnected,

    /// The requested characteristic does not exist on the device.
    #[error("characteristic not found: {0}")]
    CharacteristicNotFound(Uuid),

    /// The characteristic does not support the requested operation.
    #[error("characteristic {uuid} does not support {operation}")]
    UnsupportedOperation {
        /// Characteristic UUID.
        uuid: Uuid,
        /// Operation name, such as `read` or `write`.
        operation: &'static str,
    },

    /// A protocol frame is malformed.
    #[error("protocol error: {0}")]
    Protocol(String),

    /// Local health history storage failed.
    #[error("storage error: {0}")]
    Storage(String),

    /// The transport was closed or an internal lock was poisoned.
    #[error("transport closed")]
    Closed,
}

#[cfg(feature = "ble")]
impl From<btleplug::Error> for Error {
    fn from(value: btleplug::Error) -> Self {
        Self::Bluetooth(value.to_string())
    }
}
