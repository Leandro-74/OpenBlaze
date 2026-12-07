//! Text and JSON rendering.

use openblaze_core::protocol::gatt::{WECHAT_PEDOMETER, describe_characteristic};
use openblaze_core::{
    DeviceInfo, Error, GattProfile, Notification, Pedometer, Result, Uuid, format_hex_bytes,
    parse_pedometer, printable_preview,
};
use serde::Serialize;

#[derive(Serialize)]
struct Inspection<'a> {
    device: &'a DeviceInfo,
    gatt: &'a GattProfile,
}

#[derive(Serialize)]
struct ReadReport<'a> {
    device: &'a DeviceInfo,
    values: &'a [ReadValue],
}

#[derive(Serialize)]
struct MonitorReport<'a> {
    device: &'a DeviceInfo,
    characteristic: Uuid,
    name: Option<String>,
    notifications: &'a [NotificationValue],
}

#[derive(Serialize)]
struct WriteReport<'a> {
    device: &'a DeviceInfo,
    characteristic: Uuid,
    name: Option<String>,
    data: String,
    mode: &'static str,
    notifications: &'a [NotificationValue],
}

/// A characteristic read result.
#[derive(Debug, Clone, Serialize)]
pub struct ReadValue {
    /// Characteristic UUID.
    pub uuid: Uuid,
    /// Known name, when the registry recognizes the UUID.
    pub name: Option<String>,
    /// Raw value in hexadecimal.
    pub hex: String,
    /// Printable UTF-8 preview.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub utf8: Option<String>,
    /// Decoded pedometer value for `0xFEA1`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pedometer: Option<Pedometer>,
    /// Read error, when the value could not be read.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl ReadValue {
    /// Builds a value from raw bytes.
    #[must_use]
    pub fn from_bytes(uuid: Uuid, bytes: &[u8]) -> Self {
        let pedometer = (uuid == WECHAT_PEDOMETER)
            .then(|| parse_pedometer(bytes).ok())
            .flatten();
        Self {
            uuid,
            name: describe_characteristic(uuid).map(str::to_string),
            hex: format_hex_bytes(bytes),
            utf8: printable_preview(bytes),
            pedometer,
            error: None,
        }
    }

    /// Builds an error entry for an all-readable pass.
    #[must_use]
    pub fn from_error(uuid: Uuid, error: impl Into<String>) -> Self {
        Self {
            uuid,
            name: describe_characteristic(uuid).map(str::to_string),
            hex: String::new(),
            utf8: None,
            pedometer: None,
            error: Some(error.into()),
        }
    }
}

/// A received notification rendered for output.
#[derive(Debug, Clone, Serialize)]
pub struct NotificationValue {
    /// Characteristic UUID.
    pub characteristic: Uuid,
    /// Known name, when the registry recognizes the UUID.
    pub name: Option<String>,
    /// Raw value in hexadecimal.
    pub hex: String,
}

impl NotificationValue {
    /// Builds an output value from a notification.
    #[must_use]
    pub fn from_notification(notification: &Notification) -> Self {
        Self {
            characteristic: notification.characteristic,
            name: describe_characteristic(notification.characteristic).map(str::to_string),
            hex: format_hex_bytes(&notification.value),
        }
    }
}

/// Prints a scan result as a table.
pub fn devices_table(devices: &[DeviceInfo]) {
    if devices.is_empty() {
        println!("No devices found.");
        return;
    }

    println!("{:<30}  {:<17}  {:>5}  ID", "NAME", "ADDRESS", "RSSI");
    for device in devices {
        let rssi = device
            .rssi
            .map_or_else(|| "-".to_string(), |value| value.to_string());
        println!(
            "{:<30.30}  {:<17.17}  {:>5}  {}",
            device.display_name(),
            device.address,
            rssi,
            device.id
        );
    }
}

/// Prints a scan result as JSON.
pub fn devices_json(devices: &[DeviceInfo]) -> Result<()> {
    let json = serde_json::to_string_pretty(devices).map_err(serialization_error)?;
    println!("{json}");
    Ok(())
}

/// Prints an inspection result as text.
pub fn profile_text(device: &DeviceInfo, profile: &GattProfile) {
    println!("Device: {} ({})", device.display_name(), device.address);
    println!("ID: {}", device.id);
    println!("Services: {}", profile.services.len());

    for service in &profile.services {
        println!();
        println!("Service {}", service.uuid);
        for characteristic in &service.characteristics {
            println!(
                "  Characteristic {} [{}]",
                characteristic.uuid,
                characteristic.properties.summary()
            );
            for descriptor in &characteristic.descriptors {
                println!("    Descriptor {}", descriptor.uuid);
            }
        }
    }
}

/// Prints an inspection result as JSON.
pub fn profile_json(device: &DeviceInfo, profile: &GattProfile) -> Result<()> {
    let inspection = Inspection {
        device,
        gatt: profile,
    };
    let json = serde_json::to_string_pretty(&inspection).map_err(serialization_error)?;
    println!("{json}");
    Ok(())
}

/// Prints read results as text.
pub fn read_text(device: &DeviceInfo, values: &[ReadValue]) {
    println!("Device: {} ({})", device.display_name(), device.address);
    for value in values {
        print!("{}", read_value_text(value));
    }
}

/// Renders one read result as text.
#[must_use]
pub fn read_value_text(value: &ReadValue) -> String {
    let name = value.name.as_deref().unwrap_or("unknown characteristic");
    let mut text = format!("\nCharacteristic {} ({name})\n", value.uuid);

    if let Some(error) = &value.error {
        text.push_str(&format!("  error: {error}\n"));
        return text;
    }

    text.push_str(&format!("  hex: {}\n", value.hex));
    if let Some(preview) = &value.utf8 {
        text.push_str(&format!("  utf8: {preview}\n"));
    }
    if let Some(pedometer) = &value.pedometer {
        text.push_str(&format!("  steps: {}\n", pedometer.steps));
        if let Some(distance) = pedometer.distance_meters {
            text.push_str(&format!("  distance: {distance} m\n"));
        }
        if let Some(calories) = pedometer.calories {
            text.push_str(&format!("  calories: {calories}\n"));
        }
    }
    text
}

/// Prints read results as JSON.
pub fn read_json(device: &DeviceInfo, values: &[ReadValue]) -> Result<()> {
    let report = ReadReport { device, values };
    let json = serde_json::to_string_pretty(&report).map_err(serialization_error)?;
    println!("{json}");
    Ok(())
}

/// Prints monitor results as text.
pub fn monitor_text(characteristic: Uuid, notifications: &[NotificationValue]) {
    let name = describe_characteristic(characteristic).unwrap_or("unknown characteristic");
    if notifications.is_empty() {
        println!("No notifications received from {characteristic} ({name}).");
        return;
    }

    println!("Notifications from {characteristic} ({name}):");
    for line in notification_lines(notifications) {
        println!("{line}");
    }
}

/// Prints monitor results as JSON.
pub fn monitor_json(
    device: &DeviceInfo,
    characteristic: Uuid,
    notifications: &[NotificationValue],
) -> Result<()> {
    let report = MonitorReport {
        device,
        characteristic,
        name: describe_characteristic(characteristic).map(str::to_string),
        notifications,
    };
    let json = serde_json::to_string_pretty(&report).map_err(serialization_error)?;
    println!("{json}");
    Ok(())
}

/// Prints write results as text.
pub fn write_text(
    device: &DeviceInfo,
    characteristic: Uuid,
    data: &str,
    mode: &str,
    notifications: &[NotificationValue],
) {
    let name = describe_characteristic(characteristic).unwrap_or("unknown characteristic");
    println!("Device: {} ({})", device.display_name(), device.address);
    println!("Wrote {data} to {characteristic} ({name}) using {mode}.");

    if !notifications.is_empty() {
        println!("Responses:");
        for line in notification_lines(notifications) {
            println!("{line}");
        }
    }
}

/// Prints write results as JSON.
pub fn write_json(
    device: &DeviceInfo,
    characteristic: Uuid,
    data: &str,
    mode: &'static str,
    notifications: &[NotificationValue],
) -> Result<()> {
    let report = WriteReport {
        device,
        characteristic,
        name: describe_characteristic(characteristic).map(str::to_string),
        data: data.to_string(),
        mode,
        notifications,
    };
    let json = serde_json::to_string_pretty(&report).map_err(serialization_error)?;
    println!("{json}");
    Ok(())
}

/// Renders notification lines for text output.
#[must_use]
pub fn notification_lines(notifications: &[NotificationValue]) -> Vec<String> {
    notifications
        .iter()
        .enumerate()
        .map(|(index, notification)| {
            format!(
                "[{index}] {} ({}): {}",
                notification.characteristic,
                notification
                    .name
                    .as_deref()
                    .unwrap_or("unknown characteristic"),
                notification.hex
            )
        })
        .collect()
}

fn serialization_error(error: serde_json::Error) -> Error {
    Error::Protocol(format!("failed to serialize output: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_value_decodes_pedometer() {
        let value = ReadValue::from_bytes(WECHAT_PEDOMETER, &[0x01, 0x10, 0x27, 0x00]);
        assert_eq!(value.hex, "01 10 27 00");
        assert_eq!(
            value.pedometer.map(|pedometer| pedometer.steps),
            Some(10_000)
        );
        let text = read_value_text(&value);
        assert!(text.contains("steps: 10000"));
    }

    #[test]
    fn read_value_shows_printable_utf8() {
        let value = ReadValue::from_bytes(Uuid::from_u128(0x2A00), b"GTR 3 Pro");
        assert_eq!(value.utf8.as_deref(), Some("GTR 3 Pro"));
        assert!(read_value_text(&value).contains("utf8: GTR 3 Pro"));
    }

    #[test]
    fn read_error_is_rendered() {
        let value = ReadValue::from_error(Uuid::from_u128(0x2A00), "not permitted");
        assert!(read_value_text(&value).contains("error: not permitted"));
    }

    #[test]
    fn notification_lines_include_name_and_hex() {
        let notification = Notification {
            characteristic: WECHAT_PEDOMETER,
            value: vec![0x01, 0x01, 0x00, 0x00],
        };
        let value = NotificationValue::from_notification(&notification);
        let lines = notification_lines(&[value]);
        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("WeChat pedometer"));
        assert!(lines[0].contains("01 01 00 00"));
    }
}
