//! `btleplug` implementation of [`BleTransport`].
//!
//! The adapter hides the platform backend: WinRT on Windows and BlueZ over
//! D-Bus on Linux.

use std::sync::Mutex;
use std::time::Duration;

use btleplug::api::{
    Central, CharPropFlags, Characteristic, Manager as _, Peripheral as _,
    ScanFilter as PlatformScanFilter, WriteType,
};
use btleplug::platform::{Adapter, Manager, Peripheral};
use futures::StreamExt;
use futures::future::{BoxFuture, FutureExt};
use futures::stream::BoxStream;
use tracing::{debug, info};
use uuid::Uuid;

use super::{BleTransport, TransportFuture, WriteMode};
use crate::error::{Error, Result};
use crate::model::{
    DeviceInfo, GattCharacteristic, GattDescriptor, GattProfile, GattProperties, GattService,
    Notification, ScanFilter,
};

/// BLE transport backed by `btleplug`.
#[derive(Debug)]
pub struct BtleplugTransport {
    adapter: Adapter,
    connected: Mutex<Option<Peripheral>>,
}

impl BtleplugTransport {
    /// Creates a transport using the first available Bluetooth adapter.
    ///
    /// # Errors
    ///
    /// Returns [`Error::AdapterUnavailable`] when the machine has no Bluetooth
    /// adapter, or a platform error when the stack cannot be queried.
    pub async fn new() -> Result<Self> {
        let manager = Manager::new().await?;
        let adapters = manager.adapters().await?;
        let adapter = adapters
            .into_iter()
            .next()
            .ok_or(Error::AdapterUnavailable)?;
        Ok(Self {
            adapter,
            connected: Mutex::new(None),
        })
    }

    /// Returns the identifier of the connected device, if any.
    fn connected_peripheral(&self) -> Result<Peripheral> {
        self.connected
            .lock()
            .map_err(|_| Error::Closed)?
            .clone()
            .ok_or(Error::NotConnected)
    }

    async fn find_peripheral(&self, device_id: &str) -> Result<Peripheral> {
        let peripherals = self.adapter.peripherals().await?;
        peripherals
            .into_iter()
            .find(|peripheral| peripheral.id().to_string() == device_id)
            .ok_or_else(|| Error::DeviceNotFound(device_id.to_string()))
    }
}

impl BleTransport for BtleplugTransport {
    fn scan(&self, filter: ScanFilter, timeout: Duration) -> TransportFuture<'_, Vec<DeviceInfo>> {
        async move {
            self.adapter
                .start_scan(PlatformScanFilter::default())
                .await?;
            tokio::time::sleep(timeout).await;

            let mut devices = Vec::new();
            for peripheral in self.adapter.peripherals().await? {
                let properties = peripheral.properties().await?;
                let (name, rssi) = match properties {
                    Some(properties) => (
                        properties.local_name.or(properties.advertisement_name),
                        properties.rssi,
                    ),
                    None => (None, None),
                };
                let device = DeviceInfo {
                    id: peripheral.id().to_string(),
                    name,
                    address: peripheral.address().to_string(),
                    rssi,
                    is_connected: peripheral.is_connected().await.unwrap_or(false),
                };

                debug!(
                    id = %device.id,
                    address = %device.address,
                    name = ?device.name,
                    rssi = ?device.rssi,
                    "discovered peripheral"
                );

                if filter.matches(&device) {
                    devices.push(device);
                }
            }

            self.adapter.stop_scan().await?;
            devices.sort_by(|left, right| {
                right
                    .rssi
                    .unwrap_or(i16::MIN)
                    .cmp(&left.rssi.unwrap_or(i16::MIN))
            });
            Ok(devices)
        }
        .boxed()
    }

    fn connect(&self, device_id: String) -> TransportFuture<'_, ()> {
        async move {
            let peripheral = self.find_peripheral(&device_id).await?;
            peripheral.connect().await?;
            peripheral.discover_services().await?;
            *self.connected.lock().map_err(|_| Error::Closed)? = Some(peripheral);
            info!(device_id, "connected to peripheral");
            Ok(())
        }
        .boxed()
    }

    fn disconnect(&self) -> TransportFuture<'_, ()> {
        async move {
            let peripheral = self.connected.lock().map_err(|_| Error::Closed)?.take();
            if let Some(peripheral) = peripheral {
                peripheral.disconnect().await?;
            }
            Ok(())
        }
        .boxed()
    }

    fn is_connected(&self) -> TransportFuture<'_, bool> {
        async move {
            match self.connected_peripheral() {
                Ok(peripheral) => Ok(peripheral.is_connected().await?),
                Err(Error::NotConnected) => Ok(false),
                Err(error) => Err(error),
            }
        }
        .boxed()
    }

    fn gatt_profile(&self) -> TransportFuture<'_, GattProfile> {
        async move {
            let peripheral = self.connected_peripheral()?;
            let mut services: Vec<GattService> = peripheral
                .services()
                .into_iter()
                .map(|service| {
                    let mut characteristics: Vec<GattCharacteristic> = service
                        .characteristics
                        .into_iter()
                        .map(|characteristic| GattCharacteristic {
                            uuid: characteristic.uuid,
                            properties: map_properties(characteristic.properties),
                            descriptors: characteristic
                                .descriptors
                                .into_iter()
                                .map(|descriptor| GattDescriptor {
                                    uuid: descriptor.uuid,
                                })
                                .collect(),
                        })
                        .collect();
                    characteristics.sort_by_key(|characteristic| characteristic.uuid);
                    GattService {
                        uuid: service.uuid,
                        characteristics,
                    }
                })
                .collect();
            services.sort_by_key(|service| service.uuid);
            Ok(GattProfile { services })
        }
        .boxed()
    }

    fn read(&self, characteristic: Uuid) -> TransportFuture<'_, Vec<u8>> {
        async move {
            let peripheral = self.connected_peripheral()?;
            let target = find_characteristic(&peripheral, characteristic)?;
            Ok(peripheral.read(&target).await?)
        }
        .boxed()
    }

    fn write(
        &self,
        characteristic: Uuid,
        data: Vec<u8>,
        mode: WriteMode,
    ) -> TransportFuture<'_, ()> {
        async move {
            let peripheral = self.connected_peripheral()?;
            let target = find_characteristic(&peripheral, characteristic)?;
            let write_type = match mode {
                WriteMode::Auto if target.properties.contains(CharPropFlags::WRITE) => {
                    WriteType::WithResponse
                }
                WriteMode::Auto
                    if target
                        .properties
                        .contains(CharPropFlags::WRITE_WITHOUT_RESPONSE) =>
                {
                    WriteType::WithoutResponse
                }
                WriteMode::WithResponse if target.properties.contains(CharPropFlags::WRITE) => {
                    WriteType::WithResponse
                }
                WriteMode::WithoutResponse
                    if target
                        .properties
                        .contains(CharPropFlags::WRITE_WITHOUT_RESPONSE) =>
                {
                    WriteType::WithoutResponse
                }
                _ => {
                    return Err(Error::UnsupportedOperation {
                        uuid: characteristic,
                        operation: "write",
                    });
                }
            };
            Ok(peripheral.write(&target, &data, write_type).await?)
        }
        .boxed()
    }

    fn subscribe(&self, characteristic: Uuid) -> TransportFuture<'_, ()> {
        async move {
            let peripheral = self.connected_peripheral()?;
            let target = find_characteristic(&peripheral, characteristic)?;
            Ok(peripheral.subscribe(&target).await?)
        }
        .boxed()
    }

    fn unsubscribe(&self, characteristic: Uuid) -> TransportFuture<'_, ()> {
        async move {
            let peripheral = self.connected_peripheral()?;
            let target = find_characteristic(&peripheral, characteristic)?;
            Ok(peripheral.unsubscribe(&target).await?)
        }
        .boxed()
    }

    fn notifications(&self) -> BoxFuture<'_, Result<BoxStream<'static, Result<Notification>>>> {
        async move {
            let peripheral = self.connected_peripheral()?;
            let stream = peripheral.notifications().await?;
            Ok(stream
                .map(|value| {
                    Ok(Notification {
                        characteristic: value.uuid,
                        value: value.value,
                    })
                })
                .boxed())
        }
        .boxed()
    }
}

fn find_characteristic(peripheral: &Peripheral, uuid: Uuid) -> Result<Characteristic> {
    peripheral
        .characteristics()
        .into_iter()
        .find(|characteristic| characteristic.uuid == uuid)
        .ok_or(Error::CharacteristicNotFound(uuid))
}

fn map_properties(flags: CharPropFlags) -> GattProperties {
    GattProperties {
        broadcast: flags.contains(CharPropFlags::BROADCAST),
        read: flags.contains(CharPropFlags::READ),
        write: flags.contains(CharPropFlags::WRITE),
        write_without_response: flags.contains(CharPropFlags::WRITE_WITHOUT_RESPONSE),
        notify: flags.contains(CharPropFlags::NOTIFY),
        indicate: flags.contains(CharPropFlags::INDICATE),
        authenticated_signed_writes: flags.contains(CharPropFlags::AUTHENTICATED_SIGNED_WRITES),
        extended_properties: flags.contains(CharPropFlags::EXTENDED_PROPERTIES),
    }
}
