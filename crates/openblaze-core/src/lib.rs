//! Core library for OpenBlaze.
//!
//! The crate contains the device models, the FitCloudPro frame codec, and the
//! [`BleTransport`] trait. It does not depend on any user interface crate, and
//! its tests run without Bluetooth hardware.
//!
//! The `btleplug` implementation of the transport is available through the
//! default `ble` feature. Disable default features to build only the
//! hardware-independent layer.

pub mod desktop;
pub mod error;
pub mod model;
pub mod protocol;
pub mod storage;
pub mod transport;

pub use desktop::{DesktopController, MockDesktopController, SystemDesktopController};
pub use error::{Error, Result};
pub use model::{
    BatteryStatus, DeviceInfo, GattCharacteristic, GattDescriptor, GattProfile, GattProperties,
    GattService, Notification, ScanFilter,
};
pub use protocol::gatt::{
    describe_characteristic, describe_service, is_sensitive_characteristic,
    is_unsafe_write_characteristic,
};
pub use protocol::{
    DecodedWatchFrame, FitCloudSession, L1Flags, L1Frame, L1Reassembler, L2Entry, L2Packet,
    MediaAction, Pedometer, WatchEvent, crc16_arc, format_hex_bytes, parse_hex_bytes,
    parse_pedometer, printable_preview,
};
pub use storage::{
    HEALTH_FILE_NAME, HealthSnapshot, HealthStore, HealthSummary, default_health_store_path,
    export_csv, export_json, now_unix_secs,
};
pub use transport::mock::MockTransport;
pub use transport::{BleTransport, NotificationStream, TransportFuture, WriteMode};
pub use uuid::Uuid;

#[cfg(feature = "ble")]
pub use transport::{BtleplugTransport, collect_notifications};
