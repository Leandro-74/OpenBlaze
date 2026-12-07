//! Data models shared by the command-line tool, the GUI, and the protocol layer.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// A BLE peripheral discovered during a scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    /// Platform identifier, stable for the current session.
    pub id: String,
    /// Advertised name, when the device provides one.
    pub name: Option<String>,
    /// Bluetooth address.
    pub address: String,
    /// Most recent signal strength in dBm.
    pub rssi: Option<i16>,
    /// Whether the device is currently connected.
    pub is_connected: bool,
}

impl DeviceInfo {
    /// Returns the advertised name, or the address when there is no name.
    #[must_use]
    pub fn display_name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.address)
    }
}

/// Filters applied to a scan.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScanFilter {
    /// Match part of the device name, case-insensitive.
    pub name_contains: Option<String>,
    /// Match part of the device address, case-insensitive.
    pub address_contains: Option<String>,
    /// Hide devices weaker than this RSSI value.
    pub min_rssi: Option<i16>,
}

impl ScanFilter {
    /// Returns true when the device passes every configured filter.
    #[must_use]
    pub fn matches(&self, device: &DeviceInfo) -> bool {
        if let Some(pattern) = &self.name_contains {
            let Some(name) = &device.name else {
                return false;
            };
            if !name.to_lowercase().contains(&pattern.to_lowercase()) {
                return false;
            }
        }

        if let Some(pattern) = &self.address_contains
            && !device
                .address
                .to_lowercase()
                .contains(&pattern.to_lowercase())
        {
            return false;
        }

        if let Some(min_rssi) = self.min_rssi {
            match device.rssi {
                Some(rssi) if rssi >= min_rssi => {}
                _ => return false,
            }
        }

        true
    }
}

/// GATT characteristic properties.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GattProperties {
    /// The characteristic can be broadcast.
    pub broadcast: bool,
    /// The characteristic can be read.
    pub read: bool,
    /// The characteristic can be written with a response.
    pub write: bool,
    /// The characteristic can be written without a response.
    pub write_without_response: bool,
    /// The characteristic sends notifications.
    pub notify: bool,
    /// The characteristic sends indications.
    pub indicate: bool,
    /// The characteristic accepts authenticated signed writes.
    pub authenticated_signed_writes: bool,
    /// The characteristic has extended properties.
    pub extended_properties: bool,
}

impl GattProperties {
    /// Returns the property names that are set.
    #[must_use]
    pub fn labels(&self) -> Vec<&'static str> {
        let mut labels = Vec::new();
        if self.broadcast {
            labels.push("broadcast");
        }
        if self.read {
            labels.push("read");
        }
        if self.write {
            labels.push("write");
        }
        if self.write_without_response {
            labels.push("write-without-response");
        }
        if self.notify {
            labels.push("notify");
        }
        if self.indicate {
            labels.push("indicate");
        }
        if self.authenticated_signed_writes {
            labels.push("authenticated-signed-writes");
        }
        if self.extended_properties {
            labels.push("extended-properties");
        }
        labels
    }

    /// Returns a comma-separated summary, or `none` when no property is set.
    #[must_use]
    pub fn summary(&self) -> String {
        let labels = self.labels();
        if labels.is_empty() {
            "none".to_string()
        } else {
            labels.join(", ")
        }
    }
}

/// A GATT descriptor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GattDescriptor {
    /// Descriptor UUID.
    pub uuid: Uuid,
}

/// A GATT characteristic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GattCharacteristic {
    /// Characteristic UUID.
    pub uuid: Uuid,
    /// Supported operations.
    pub properties: GattProperties,
    /// Descriptors attached to the characteristic.
    pub descriptors: Vec<GattDescriptor>,
}

/// A GATT service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GattService {
    /// Service UUID.
    pub uuid: Uuid,
    /// Characteristics exposed by the service.
    pub characteristics: Vec<GattCharacteristic>,
}

/// The complete GATT profile of a device.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GattProfile {
    /// Discovered services.
    pub services: Vec<GattService>,
}

impl GattProfile {
    /// Returns true when no service was discovered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.services.is_empty()
    }

    /// Finds a service by UUID.
    #[must_use]
    pub fn service(&self, uuid: Uuid) -> Option<&GattService> {
        self.services.iter().find(|service| service.uuid == uuid)
    }

    /// Finds a characteristic by UUID across all services.
    #[must_use]
    pub fn characteristic(&self, uuid: Uuid) -> Option<&GattCharacteristic> {
        self.services
            .iter()
            .flat_map(|service| &service.characteristics)
            .find(|characteristic| characteristic.uuid == uuid)
    }
}

/// A value received from a characteristic notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notification {
    /// Characteristic that produced the value.
    pub characteristic: Uuid,
    /// Raw value.
    pub value: Vec<u8>,
}

/// Battery level reported by the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatteryStatus {
    /// Charge level from 0 to 100.
    pub level: u8,
    /// Whether the device reports that it is charging.
    pub charging: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: Option<&str>, address: &str, rssi: Option<i16>) -> DeviceInfo {
        DeviceInfo {
            id: address.to_string(),
            name: name.map(str::to_string),
            address: address.to_string(),
            rssi,
            is_connected: false,
        }
    }

    #[test]
    fn display_name_falls_back_to_address() {
        assert_eq!(
            device(Some("GTR 3 Pro"), "AA:BB", None).display_name(),
            "GTR 3 Pro"
        );
        assert_eq!(device(None, "AA:BB", None).display_name(), "AA:BB");
    }

    #[test]
    fn filter_matches_name_case_insensitively() {
        let filter = ScanFilter {
            name_contains: Some("gtr".to_string()),
            ..ScanFilter::default()
        };
        assert!(filter.matches(&device(Some("Zeblaze GTR 3 Pro"), "AA", Some(-40))));
        assert!(!filter.matches(&device(Some("Other"), "BB", Some(-40))));
        assert!(!filter.matches(&device(None, "CC", Some(-40))));
    }

    #[test]
    fn filter_matches_address_and_rssi() {
        let filter = ScanFilter {
            address_contains: Some("aa:bb".to_string()),
            min_rssi: Some(-70),
            ..ScanFilter::default()
        };
        assert!(filter.matches(&device(None, "AA:BB:CC:DD:EE:FF", Some(-60))));
        assert!(!filter.matches(&device(None, "AA:BB:CC:DD:EE:FF", Some(-80))));
        assert!(!filter.matches(&device(None, "AA:BB:CC:DD:EE:FF", None)));
        assert!(!filter.matches(&device(None, "11:22", Some(-60))));
    }

    #[test]
    fn properties_summary_lists_set_flags() {
        let properties = GattProperties {
            read: true,
            notify: true,
            ..GattProperties::default()
        };
        assert_eq!(properties.summary(), "read, notify");
        assert_eq!(GattProperties::default().summary(), "none");
    }

    #[test]
    fn profile_finds_service_and_characteristic() {
        let service_uuid = Uuid::from_u128(1);
        let characteristic_uuid = Uuid::from_u128(2);
        let profile = GattProfile {
            services: vec![GattService {
                uuid: service_uuid,
                characteristics: vec![GattCharacteristic {
                    uuid: characteristic_uuid,
                    properties: GattProperties {
                        read: true,
                        ..GattProperties::default()
                    },
                    descriptors: vec![GattDescriptor {
                        uuid: Uuid::from_u128(3),
                    }],
                }],
            }],
        };

        assert!(profile.service(service_uuid).is_some());
        assert!(profile.characteristic(characteristic_uuid).is_some());
        assert!(profile.service(Uuid::from_u128(99)).is_none());
        assert!(!profile.is_empty());
    }
}
