//! Command execution.

use std::time::Duration;

use openblaze_core::protocol::gatt::{self, FITCLOUD_NOTIFY};
use openblaze_core::{
    BleTransport, BtleplugTransport, DeviceInfo, Error, GattProfile, Notification, Result,
    ScanFilter, Uuid, WriteMode, collect_notifications, format_hex_bytes, parse_hex_bytes,
};

use crate::cli::{Command, InspectArgs, MonitorArgs, ReadArgs, WriteArgs};
use crate::output::{NotificationValue, ReadValue};

/// Runs a parsed command.
pub async fn run(command: Command) -> Result<()> {
    match command {
        Command::Scan(args) => scan(args).await,
        Command::Inspect(args) => inspect(args).await,
        Command::Read(args) => read(args).await,
        Command::Monitor(args) => monitor(args).await,
        Command::Write(args) => write(args).await,
    }
}

async fn scan(args: crate::cli::ScanArgs) -> Result<()> {
    let transport = BtleplugTransport::new().await?;
    let filter = ScanFilter {
        name_contains: args.name,
        address_contains: args.address,
        min_rssi: args.min_rssi,
    };
    let devices = transport
        .scan(filter, Duration::from_secs(args.timeout))
        .await?;

    if args.json {
        crate::output::devices_json(&devices)
    } else {
        crate::output::devices_table(&devices);
        Ok(())
    }
}

async fn inspect(args: InspectArgs) -> Result<()> {
    let transport = BtleplugTransport::new().await?;
    let (device, profile) = scan_and_connect(
        &transport,
        args.address.as_deref(),
        args.name.as_deref(),
        args.min_rssi,
        args.timeout,
    )
    .await?;
    transport.disconnect().await?;

    if args.json {
        crate::output::profile_json(&device, &profile)
    } else {
        crate::output::profile_text(&device, &profile);
        Ok(())
    }
}

async fn read(args: ReadArgs) -> Result<()> {
    let transport = BtleplugTransport::new().await?;
    let (device, profile) = scan_and_connect(
        &transport,
        args.target.address.as_deref(),
        args.target.name.as_deref(),
        args.target.min_rssi,
        args.target.timeout,
    )
    .await?;

    let result = read_values(
        &transport,
        &profile,
        args.characteristic.as_deref(),
        args.all_readable,
    )
    .await;
    transport.disconnect().await?;
    let values = result?;

    if args.json {
        crate::output::read_json(&device, &values)
    } else {
        crate::output::read_text(&device, &values);
        Ok(())
    }
}

async fn monitor(args: MonitorArgs) -> Result<()> {
    let characteristic = parse_characteristic(&args.characteristic)?;
    let transport = BtleplugTransport::new().await?;
    let (device, profile) = scan_and_connect(
        &transport,
        args.target.address.as_deref(),
        args.target.name.as_deref(),
        args.target.min_rssi,
        args.target.timeout,
    )
    .await?;

    match profile.characteristic(characteristic) {
        None => {
            transport.disconnect().await?;
            return Err(Error::CharacteristicNotFound(characteristic));
        }
        Some(info) if !info.properties.notify && !info.properties.indicate => {
            transport.disconnect().await?;
            return Err(Error::UnsupportedOperation {
                uuid: characteristic,
                operation: "subscribe",
            });
        }
        Some(_) => {}
    }

    let result: Result<Vec<Notification>> = async {
        transport.subscribe(characteristic).await?;
        eprintln!(
            "Listening on {characteristic} for {} second(s)...",
            args.duration
        );
        let stream = transport.notifications().await?;
        let notifications =
            collect_notifications(stream, Duration::from_secs(args.duration)).await?;
        let _ = transport.unsubscribe(characteristic).await;
        Ok(notifications)
    }
    .await;
    transport.disconnect().await?;
    let notifications = result?;
    let values: Vec<NotificationValue> = notifications
        .iter()
        .map(NotificationValue::from_notification)
        .collect();

    if args.json {
        crate::output::monitor_json(&device, characteristic, &values)
    } else {
        crate::output::monitor_text(characteristic, &values);
        Ok(())
    }
}

async fn write(args: WriteArgs) -> Result<()> {
    let characteristic = parse_characteristic(&args.characteristic)?;
    let data = parse_hex_bytes(&args.data)?;
    if data.is_empty() {
        return Err(Error::Protocol("write data is empty".to_string()));
    }
    ensure_write_allowed(characteristic, args.allow_unsafe)?;

    let mode = if args.without_response {
        WriteMode::WithoutResponse
    } else {
        WriteMode::Auto
    };
    let transport = BtleplugTransport::new().await?;
    let (device, profile) = scan_and_connect(
        &transport,
        args.target.address.as_deref(),
        args.target.name.as_deref(),
        args.target.min_rssi,
        args.target.timeout,
    )
    .await?;

    if profile.characteristic(characteristic).is_none() {
        transport.disconnect().await?;
        return Err(Error::CharacteristicNotFound(characteristic));
    }

    let result: Result<Vec<Notification>> = async {
        let listener = if let Some(seconds) = args.listen {
            transport.subscribe(FITCLOUD_NOTIFY).await?;
            Some((transport.notifications().await?, seconds))
        } else {
            None
        };

        guarded_write(
            &transport,
            characteristic,
            data.clone(),
            mode,
            args.allow_unsafe,
        )
        .await?;

        match listener {
            Some((stream, seconds)) => {
                let notifications =
                    collect_notifications(stream, Duration::from_secs(seconds)).await?;
                let _ = transport.unsubscribe(FITCLOUD_NOTIFY).await;
                Ok(notifications)
            }
            None => Ok(Vec::new()),
        }
    }
    .await;
    transport.disconnect().await?;
    let notifications = result?;
    let values: Vec<NotificationValue> = notifications
        .iter()
        .map(NotificationValue::from_notification)
        .collect();
    let data_hex = format_hex_bytes(&data);
    let mode_label = match mode {
        WriteMode::Auto => "auto",
        WriteMode::WithResponse => "with response",
        WriteMode::WithoutResponse => "without response",
    };

    if args.json {
        crate::output::write_json(&device, characteristic, &data_hex, mode_label, &values)
    } else {
        crate::output::write_text(&device, characteristic, &data_hex, mode_label, &values);
        Ok(())
    }
}

async fn scan_and_connect<T: BleTransport>(
    transport: &T,
    address: Option<&str>,
    name: Option<&str>,
    min_rssi: Option<i16>,
    timeout: u64,
) -> Result<(DeviceInfo, GattProfile)> {
    let filter = ScanFilter {
        name_contains: name.map(str::to_string),
        address_contains: address.map(str::to_string),
        min_rssi,
    };
    let devices = transport.scan(filter, Duration::from_secs(timeout)).await?;
    let device = select_device(devices, address, name)?;
    transport.connect(device.id.clone()).await?;

    match transport.gatt_profile().await {
        Ok(profile) => Ok((device, profile)),
        Err(error) => {
            let _ = transport.disconnect().await;
            Err(error)
        }
    }
}

async fn read_values<T: BleTransport>(
    transport: &T,
    profile: &GattProfile,
    characteristic: Option<&str>,
    all_readable: bool,
) -> Result<Vec<ReadValue>> {
    if let Some(input) = characteristic {
        let uuid = parse_characteristic(input)?;
        let Some(info) = profile.characteristic(uuid) else {
            return Err(Error::CharacteristicNotFound(uuid));
        };
        if !info.properties.read {
            return Err(Error::UnsupportedOperation {
                uuid,
                operation: "read",
            });
        }
        return Ok(vec![read_one(transport, uuid).await?]);
    }

    if !all_readable {
        return Err(Error::Protocol(
            "read requires --characteristic or --all-readable".to_string(),
        ));
    }

    let mut values = Vec::new();
    for service in &profile.services {
        for characteristic in &service.characteristics {
            if !characteristic.properties.read {
                continue;
            }
            match read_one(transport, characteristic.uuid).await {
                Ok(value) => values.push(value),
                Err(error) => {
                    values.push(ReadValue::from_error(
                        characteristic.uuid,
                        error.to_string(),
                    ));
                }
            }
        }
    }
    Ok(values)
}

async fn read_one<T: BleTransport>(transport: &T, characteristic: Uuid) -> Result<ReadValue> {
    let bytes = transport.read(characteristic).await?;
    Ok(ReadValue::from_bytes(characteristic, &bytes))
}

fn ensure_write_allowed(characteristic: Uuid, allow_unsafe: bool) -> Result<()> {
    if gatt::is_unsafe_write_characteristic(characteristic) && !allow_unsafe {
        return Err(Error::Protocol(format!(
            "refusing to write to protected OTA/DFU characteristic {characteristic}; pass --allow-unsafe to override"
        )));
    }
    Ok(())
}

async fn guarded_write<T: BleTransport>(
    transport: &T,
    characteristic: Uuid,
    data: Vec<u8>,
    mode: WriteMode,
    allow_unsafe: bool,
) -> Result<()> {
    ensure_write_allowed(characteristic, allow_unsafe)?;
    transport.write(characteristic, data, mode).await
}

fn parse_characteristic(input: &str) -> Result<Uuid> {
    Uuid::parse_str(input.trim())
        .map_err(|error| Error::Protocol(format!("invalid UUID '{input}': {error}")))
}

fn select_device(
    devices: Vec<DeviceInfo>,
    address: Option<&str>,
    name: Option<&str>,
) -> Result<DeviceInfo> {
    let matches: Vec<DeviceInfo> = if let Some(address) = address {
        let wanted = address.to_lowercase();
        devices
            .into_iter()
            .filter(|device| device.address.to_lowercase().contains(&wanted))
            .collect()
    } else if let Some(name) = name {
        let wanted = name.to_lowercase();
        devices
            .into_iter()
            .filter(|device| {
                device
                    .name
                    .as_deref()
                    .is_some_and(|value| value.to_lowercase().contains(&wanted))
            })
            .collect()
    } else {
        return Err(Error::Protocol("a target is required".to_string()));
    };

    let target = address.or(name).unwrap_or_default();

    match matches.len() {
        0 => Err(Error::DeviceNotFound(target.to_string())),
        1 => Ok(matches.into_iter().next().expect("one match")),
        count => Err(Error::Protocol(format!(
            "target '{target}' matched {count} devices; use a more specific filter"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openblaze_core::{GattCharacteristic, GattProperties, GattService, MockTransport};

    const DEVICE_ID: &str = "device-1";

    fn device(name: &str, address: &str) -> DeviceInfo {
        DeviceInfo {
            id: format!("id-{address}"),
            name: Some(name.to_string()),
            address: address.to_string(),
            rssi: Some(-40),
            is_connected: false,
        }
    }

    fn protected_profile() -> GattProfile {
        GattProfile {
            services: vec![GattService {
                uuid: gatt::REALTEK_INFO_SERVICE,
                characteristics: vec![
                    GattCharacteristic {
                        uuid: gatt::REALTEK_OTA_ENTRY,
                        properties: GattProperties {
                            write_without_response: true,
                            ..GattProperties::default()
                        },
                        descriptors: Vec::new(),
                    },
                    GattCharacteristic {
                        uuid: gatt::REALTEK_DFU_WRITE,
                        properties: GattProperties {
                            write_without_response: true,
                            ..GattProperties::default()
                        },
                        descriptors: Vec::new(),
                    },
                    GattCharacteristic {
                        uuid: gatt::REALTEK_DFU_NOTIFY,
                        properties: GattProperties {
                            write: true,
                            notify: true,
                            ..GattProperties::default()
                        },
                        descriptors: Vec::new(),
                    },
                ],
            }],
        }
    }

    #[test]
    fn selects_unique_address() {
        let devices = vec![device("GTR 3 Pro", "AA:BB:CC:DD:EE:FF")];
        let selected = select_device(devices, Some("aa:bb"), None).expect("one match");
        assert_eq!(selected.address, "AA:BB:CC:DD:EE:FF");
    }

    #[test]
    fn selects_by_name() {
        let devices = vec![
            device("Other Watch", "11:22:33:44:55:66"),
            device("Zeblaze GTR 3 Pro", "AA:BB:CC:DD:EE:FF"),
        ];
        let selected = select_device(devices, None, Some("gtr")).expect("one match");
        assert_eq!(selected.address, "AA:BB:CC:DD:EE:FF");
    }

    #[test]
    fn reports_missing_device() {
        let devices = vec![device("Other Watch", "11:22:33:44:55:66")];
        let error = select_device(devices, Some("AA:BB"), None).expect_err("no match");
        assert!(matches!(error, Error::DeviceNotFound(_)));
    }

    #[test]
    fn rejects_ambiguous_target() {
        let devices = vec![
            device("GTR 3 Pro", "AA:BB:CC:DD:EE:01"),
            device("GTR 3 Pro", "AA:BB:CC:DD:EE:02"),
        ];
        let error = select_device(devices, None, Some("gtr")).expect_err("two matches");
        assert!(matches!(error, Error::Protocol(_)));
    }

    #[test]
    fn parses_characteristic_uuid() {
        let uuid =
            parse_characteristic("0000fea1-0000-1000-8000-00805f9b34fb").expect("valid UUID");
        assert_eq!(uuid, gatt::WECHAT_PEDOMETER);
        assert!(parse_characteristic("not-a-uuid").is_err());
    }

    #[test]
    fn write_guard_rejects_unsafe_characteristics() {
        for uuid in [
            gatt::REALTEK_OTA_ENTRY,
            gatt::REALTEK_DFU_WRITE,
            gatt::REALTEK_DFU_NOTIFY,
        ] {
            let error = ensure_write_allowed(uuid, false).expect_err("unsafe write must fail");
            assert!(matches!(error, Error::Protocol(_)));
        }
        assert!(ensure_write_allowed(gatt::FITCLOUD_WRITE, false).is_ok());
        assert!(ensure_write_allowed(gatt::REALTEK_OTA_ENTRY, true).is_ok());
    }

    #[tokio::test]
    async fn guarded_write_blocks_before_touching_transport() {
        let transport = MockTransport::new(
            vec![DeviceInfo {
                id: DEVICE_ID.to_string(),
                name: Some("GTR 3 Pro".to_string()),
                address: "AA:BB:CC:DD:EE:FF".to_string(),
                rssi: Some(-40),
                is_connected: false,
            }],
            protected_profile(),
        );
        transport
            .connect(DEVICE_ID.to_string())
            .await
            .expect("connect");

        for uuid in [
            gatt::REALTEK_OTA_ENTRY,
            gatt::REALTEK_DFU_WRITE,
            gatt::REALTEK_DFU_NOTIFY,
        ] {
            assert!(
                guarded_write(&transport, uuid, vec![0x01], WriteMode::Auto, false)
                    .await
                    .is_err()
            );
        }
        assert!(transport.writes().is_empty());

        guarded_write(
            &transport,
            gatt::REALTEK_OTA_ENTRY,
            vec![0x01],
            WriteMode::Auto,
            true,
        )
        .await
        .expect("allow-unsafe write should reach the transport");
        assert_eq!(
            transport.writes_with_mode(),
            vec![(
                gatt::REALTEK_OTA_ENTRY,
                vec![0x01],
                WriteMode::WithoutResponse
            )]
        );
    }
}
