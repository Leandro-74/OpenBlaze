//! BLE transport abstraction and its implementations.

use std::time::Duration;

use futures::future::BoxFuture;
use futures::stream::BoxStream;
use uuid::Uuid;

use crate::error::Result;
use crate::model::{DeviceInfo, GattProfile, Notification, ScanFilter};

pub mod mock;

#[cfg(feature = "ble")]
mod btleplug_adapter;

#[cfg(feature = "ble")]
pub use btleplug_adapter::BtleplugTransport;

/// A boxed future used by transport methods.
///
/// Boxing keeps [`BleTransport`] object safe, so front ends can hold a
/// `Box<dyn BleTransport>` without knowing the platform implementation.
pub type TransportFuture<'a, T> = BoxFuture<'a, Result<T>>;

/// Asynchronous operations a BLE central must provide.
///
/// Implementations are expected to be safe to share across threads. Methods
/// that need a connection return [`crate::Error::NotConnected`] otherwise.
pub trait BleTransport: Send + Sync {
    /// Scans for peripherals for the given duration and applies the filter.
    fn scan(&self, filter: ScanFilter, timeout: Duration) -> TransportFuture<'_, Vec<DeviceInfo>>;

    /// Connects to a device previously returned by [`BleTransport::scan`].
    ///
    /// The identifier is the [`DeviceInfo::id`] value.
    fn connect(&self, device_id: String) -> TransportFuture<'_, ()>;

    /// Disconnects from the current device, if any.
    fn disconnect(&self) -> TransportFuture<'_, ()>;

    /// Reports whether a device is connected.
    fn is_connected(&self) -> TransportFuture<'_, bool>;

    /// Discovers and returns the GATT profile of the connected device.
    fn gatt_profile(&self) -> TransportFuture<'_, GattProfile>;

    /// Reads the current value of a characteristic.
    fn read(&self, characteristic: Uuid) -> TransportFuture<'_, Vec<u8>>;

    /// Writes a value to a characteristic.
    ///
    /// The implementation chooses a write with or without response based on
    /// the characteristic properties.
    fn write(&self, characteristic: Uuid, data: Vec<u8>) -> TransportFuture<'_, ()>;

    /// Streams characteristic notifications for the current connection.
    fn notifications(&self) -> BoxFuture<'_, Result<BoxStream<'static, Result<Notification>>>>;
}
