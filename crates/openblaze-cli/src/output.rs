//! Text and JSON rendering.

use std::path::Path;

use openblaze_core::protocol::gatt::{FITCLOUD_NOTIFY, WECHAT_PEDOMETER, describe_characteristic};
use openblaze_core::{
    DecodedWatchFrame, DeviceInfo, Error, GattProfile, HealthSnapshot, HealthSummary, L2Packet,
    Notification, Pedometer, Result, Uuid, format_hex_bytes, parse_pedometer, printable_preview,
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
    frames: &'a [DecodedWatchFrame],
    acks_sent: usize,
}

#[derive(Serialize)]
struct SendFrameReport<'a> {
    device: &'a DeviceInfo,
    sequence: u16,
    frame: String,
    packet: &'a L2Packet,
    responses: &'a [DecodedWatchFrame],
    acks_sent: usize,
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

#[derive(Serialize)]
struct SyncHealthReport<'a> {
    device_name: &'a str,
    store: String,
    snapshot: &'a HealthSnapshot,
    previous: Option<&'a HealthSnapshot>,
    steps_delta: Option<i64>,
    snapshot_count: usize,
}

#[derive(Serialize)]
struct HealthSummaryReport<'a> {
    store: String,
    summary: &'a HealthSummary,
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
pub fn monitor_text(
    characteristic: Uuid,
    notifications: &[NotificationValue],
    frames: &[DecodedWatchFrame],
    acks_sent: usize,
) {
    let name = describe_characteristic(characteristic).unwrap_or("unknown characteristic");
    if notifications.is_empty() {
        println!("No notifications received from {characteristic} ({name}).");
    } else {
        println!("Notifications from {characteristic} ({name}):");
        for line in notification_lines(notifications) {
            println!("{line}");
        }
    }

    if characteristic == FITCLOUD_NOTIFY {
        if frames.is_empty() {
            println!("No complete L1 frames decoded.");
        } else {
            println!("Decoded frames:");
            for frame in frames {
                println!("{}", decoded_frame_text(frame));
            }
        }
    }

    if acks_sent > 0 {
        println!("ACKs sent: {acks_sent}");
    }
}

/// Prints monitor results as JSON.
pub fn monitor_json(
    device: &DeviceInfo,
    characteristic: Uuid,
    notifications: &[NotificationValue],
    frames: &[DecodedWatchFrame],
    acks_sent: usize,
) -> Result<()> {
    let report = MonitorReport {
        device,
        characteristic,
        name: describe_characteristic(characteristic).map(str::to_string),
        notifications,
        frames,
        acks_sent,
    };
    let json = serde_json::to_string_pretty(&report).map_err(serialization_error)?;
    println!("{json}");
    Ok(())
}

/// Renders one decoded L1/L2 frame as text.
#[must_use]
pub fn decoded_frame_text(frame: &DecodedWatchFrame) -> String {
    let kind = if frame.flags.is_ack() {
        "ACK"
    } else if frame.flags.is_error() {
        "ERR"
    } else {
        "DATA"
    };
    let mut text = format!(
        "L1 seq={} {kind} payload={}",
        frame.sequence,
        format_hex_bytes(&frame.payload)
    );

    if let (Some(command), Some(version)) = (frame.command, frame.version) {
        text.push_str(&format!(" command=0x{command:02X} version={version}"));
        for entry in &frame.entries {
            text.push_str(&format!(
                " key=0x{:02X} value={}",
                entry.key,
                format_hex_bytes(&entry.value)
            ));
        }
        if let Some(event) = &frame.event {
            text.push_str(&format!(" event={}", event.label()));
        }
    }

    if let Some(error) = &frame.error {
        text.push_str(&format!(" error={error}"));
    }

    text
}

/// Prints a sent frame and its responses as text.
pub fn send_frame_text(
    device: &DeviceInfo,
    sequence: u16,
    frame: &str,
    packet: &L2Packet,
    responses: &[DecodedWatchFrame],
    acks_sent: usize,
) {
    println!("Device: {} ({})", device.display_name(), device.address);
    println!("Sent L1 seq={sequence}: {frame}");
    println!(
        "L2 command=0x{:02X} version={} entries={}",
        packet.command,
        packet.version,
        packet.entries.len()
    );

    if !responses.is_empty() {
        println!("Responses:");
        for response in responses {
            println!("{}", decoded_frame_text(response));
        }
    }
    if acks_sent > 0 {
        println!("ACKs sent: {acks_sent}");
    }
}

/// Prints a sent frame and its responses as JSON.
pub fn send_frame_json(
    device: &DeviceInfo,
    sequence: u16,
    frame: &str,
    packet: &L2Packet,
    responses: &[DecodedWatchFrame],
    acks_sent: usize,
) -> Result<()> {
    let report = SendFrameReport {
        device,
        sequence,
        frame: frame.to_string(),
        packet,
        responses,
        acks_sent,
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

/// Renders a saved health snapshot as text.
#[must_use]
pub fn sync_health_text(
    device_name: &str,
    store: &Path,
    snapshot: &HealthSnapshot,
    previous: Option<&HealthSnapshot>,
    steps_delta: Option<i64>,
    snapshot_count: usize,
) -> String {
    let mut text = format!("Device: {device_name}\n");
    text.push_str(&format!("Steps: {}\n", snapshot.steps));
    if let Some(distance) = snapshot.distance_meters {
        text.push_str(&format!("Distance: {distance} m\n"));
    }
    if let Some(calories) = snapshot.calories {
        text.push_str(&format!("Calories: {calories}\n"));
    }
    text.push_str(&format!("Snapshots saved: {snapshot_count}\n"));
    text.push_str(&format!("Store: {}\n", store.display()));

    match (previous, steps_delta) {
        (Some(previous), Some(delta)) => {
            text.push_str(&format!("Previous steps: {}\n", previous.steps));
            text.push_str(&format!("Steps delta: {delta:+}\n"));
        }
        _ => text.push_str("Steps delta: first snapshot\n"),
    }
    text
}

/// Prints a saved health snapshot as JSON.
pub fn sync_health_json(
    device_name: &str,
    store: &Path,
    snapshot: &HealthSnapshot,
    previous: Option<&HealthSnapshot>,
    steps_delta: Option<i64>,
    snapshot_count: usize,
) -> Result<()> {
    let report = SyncHealthReport {
        device_name,
        store: store.display().to_string(),
        snapshot,
        previous,
        steps_delta,
        snapshot_count,
    };
    let json = serde_json::to_string_pretty(&report).map_err(serialization_error)?;
    println!("{json}");
    Ok(())
}

/// Renders a health history summary as text.
#[must_use]
pub fn health_summary_text(summary: &HealthSummary, store: &Path) -> String {
    let mut text = format!("Store: {}\nSnapshots: {}\n", store.display(), summary.count);

    let Some(latest) = &summary.latest else {
        text.push_str("No health snapshots saved.\n");
        return text;
    };

    text.push_str(&format!(
        "Latest: {} steps at {} on {}\n",
        latest.steps, latest.timestamp_unix_secs, latest.device_name
    ));
    if let Some(distance) = latest.distance_meters {
        text.push_str(&format!("Distance: {distance} m\n"));
    }
    if let Some(calories) = latest.calories {
        text.push_str(&format!("Calories: {calories}\n"));
    }
    match (&summary.previous, summary.steps_delta) {
        (Some(previous), Some(delta)) => {
            text.push_str(&format!(
                "Previous: {} steps at {} on {}\n",
                previous.steps, previous.timestamp_unix_secs, previous.device_name
            ));
            text.push_str(&format!("Steps delta: {delta:+}\n"));
        }
        _ => {
            text.push_str("Previous: none\nSteps delta: n/a\n");
        }
    }
    if let Some(max_steps) = summary.max_steps {
        text.push_str(&format!("Peak steps: {max_steps}\n"));
    }
    text
}

/// Prints a health history summary as JSON.
pub fn health_summary_json(summary: &HealthSummary, store: &Path) -> Result<()> {
    let report = HealthSummaryReport {
        store: store.display().to_string(),
        summary,
    };
    let json = serde_json::to_string_pretty(&report).map_err(serialization_error)?;
    println!("{json}");
    Ok(())
}

fn serialization_error(error: serde_json::Error) -> Error {
    Error::Protocol(format!("failed to serialize output: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use openblaze_core::L1Frame;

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

    #[test]
    fn decoded_frame_text_includes_command_and_event() {
        let decoded =
            DecodedWatchFrame::from_l1(L1Frame::new(0, [0x07, 0x00, 0x03, 0x00, 0x01, 0x02]));
        let text = decoded_frame_text(&decoded);
        assert!(text.contains("DATA"));
        assert!(text.contains("command=0x07"));
        assert!(text.contains("media control: Play/Pause"));
    }

    #[test]
    fn decoded_frame_text_marks_ack() {
        let text = decoded_frame_text(&DecodedWatchFrame::from_l1(L1Frame::ack(4)));
        assert!(text.contains("ACK"));
        assert!(text.contains("seq=4"));
    }

    #[test]
    fn sync_health_text_includes_delta_and_store() {
        let snapshot = HealthSnapshot::new(
            2_000,
            "GTR 3 Pro",
            Pedometer {
                steps: 12_000,
                distance_meters: Some(120),
                calories: Some(240),
            },
        );
        let previous = HealthSnapshot::new(
            1_000,
            "GTR 3 Pro",
            Pedometer {
                steps: 10_000,
                distance_meters: Some(100),
                calories: Some(200),
            },
        );
        let store = Path::new("health.jsonl");

        let text = sync_health_text(
            "GTR 3 Pro",
            store,
            &snapshot,
            Some(&previous),
            Some(2_000),
            2,
        );

        assert!(text.contains("Steps: 12000"));
        assert!(text.contains("Distance: 120 m"));
        assert!(text.contains("Calories: 240"));
        assert!(text.contains("Snapshots saved: 2"));
        assert!(text.contains("Steps delta: +2000"));
        assert!(text.contains("health.jsonl"));
    }

    #[test]
    fn health_summary_text_handles_empty_history() {
        let summary = HealthSummary::default();
        let text = health_summary_text(&summary, Path::new("health.jsonl"));

        assert!(text.contains("Snapshots: 0"));
        assert!(text.contains("No health snapshots saved."));
        assert!(text.contains("health.jsonl"));
    }

    #[test]
    fn health_summary_text_includes_peak_and_negative_delta() {
        let summary = HealthSummary::from_snapshots(&[
            HealthSnapshot::new(
                1_000,
                "GTR 3 Pro",
                Pedometer {
                    steps: 150,
                    distance_meters: None,
                    calories: None,
                },
            ),
            HealthSnapshot::new(
                2_000,
                "GTR 3 Pro",
                Pedometer {
                    steps: 100,
                    distance_meters: None,
                    calories: None,
                },
            ),
        ]);

        let text = health_summary_text(&summary, Path::new("health.jsonl"));

        assert!(text.contains("Snapshots: 2"));
        assert!(text.contains("Steps delta: -50"));
        assert!(text.contains("Peak steps: 150"));
    }
}
