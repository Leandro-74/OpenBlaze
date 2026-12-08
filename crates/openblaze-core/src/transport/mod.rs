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

/// Requested write behavior.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WriteMode {
    /// Use a response when the characteristic supports it, otherwise write
    /// without a response.
    #[default]
    Auto,
    /// Require a write with response.
    WithResponse,
    /// Require a write without response.
    WithoutResponse,
}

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

    /// Writes a value to a characteristic using the requested mode.
    fn write(
        &self,
        characteristic: Uuid,
        data: Vec<u8>,
        mode: WriteMode,
    ) -> TransportFuture<'_, ()>;

    /// Enables notifications or indications for a characteristic.
    fn subscribe(&self, characteristic: Uuid) -> TransportFuture<'_, ()>;

    /// Disables notifications or indications for a characteristic.
    fn unsubscribe(&self, characteristic: Uuid) -> TransportFuture<'_, ()>;

    /// Streams characteristic notifications for the current connection.
    fn notifications(&self) -> BoxFuture<'_, Result<BoxStream<'static, Result<Notification>>>>;
}

/// A stream of characteristic notifications.
///
/// This wrapper exposes an async `next` method without requiring front ends to
/// depend on the futures crate directly.
pub struct NotificationStream {
    inner: BoxStream<'static, Result<Notification>>,
}

impl NotificationStream {
    /// Wraps a boxed notification stream.
    #[must_use]
    pub fn new(inner: BoxStream<'static, Result<Notification>>) -> Self {
        Self { inner }
    }

    /// Returns the next notification, or `None` when the stream ends.
    pub async fn next(&mut self) -> Option<Result<Notification>> {
        use futures::StreamExt;
        self.inner.next().await
    }
}

/// Collects notifications for a fixed duration.
///
/// The function stops early if the stream ends or returns an error. This
/// helper lives in the core so the CLI can monitor without another dependency
/// on the futures crate.
#[cfg(feature = "ble")]
pub async fn collect_notifications(
    stream: BoxStream<'static, Result<Notification>>,
    duration: Duration,
) -> Result<Vec<Notification>> {
    let mut stream = NotificationStream::new(stream);
    let deadline = tokio::time::sleep(duration);
    tokio::pin!(deadline);
    let mut notifications = Vec::new();

    loop {
        tokio::select! {
            () = &mut deadline => break,
            item = stream.next() => {
                match item {
                    Some(Ok(notification)) => notifications.push(notification),
                    Some(Err(error)) => return Err(error),
                    None => break,
                }
            }
        }
    }

    Ok(notifications)
}
