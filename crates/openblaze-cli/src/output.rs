//! Text and JSON rendering.

use openblaze_core::{DeviceInfo, Error, GattProfile, Result};
use serde::Serialize;

#[derive(Serialize)]
struct Inspection<'a> {
    device: &'a DeviceInfo,
    gatt: &'a GattProfile,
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

fn serialization_error(error: serde_json::Error) -> Error {
    Error::Protocol(format!("failed to serialize output: {error}"))
}
