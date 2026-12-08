//! Command execution.

use std::path::PathBuf;
use std::time::Duration;

use openblaze_core::protocol::gatt::{self, FITCLOUD_NOTIFY, FITCLOUD_WRITE, WECHAT_PEDOMETER};
use openblaze_core::{
    BleTransport, BtleplugTransport, DecodedWatchFrame, DesktopController, DeviceInfo, Error,
    FitCloudSession, GattProfile, HealthSnapshot, HealthStore, L1Frame, L2Packet, Notification,
    NotificationStream, Pedometer, Result, ScanFilter, SystemDesktopController, Uuid, WriteMode,
    collect_notifications, default_health_store_path, export_csv, export_json, format_hex_bytes,
    now_unix_secs, parse_hex_bytes, parse_pedometer,
};

use crate::cli::{
    Command, ExportFormat, ExportHealthArgs, HealthSummaryArgs, InspectArgs, MonitorArgs, ReadArgs,
    SendFrameArgs, SyncHealthArgs, WriteArgs,
};
use crate::output::{NotificationValue, ReadValue};

/// Runs a parsed command.
pub async fn run(command: Command) -> Result<()> {
    match command {
        Command::Scan(args) => scan(args).await,
        Command::Inspect(args) => inspect(args).await,
        Command::Read(args) => read(args).await,
        Command::Monitor(args) => monitor(args).await,
        Command::Write(args) => write(args).await,
        Command::SendFrame(args) => send_frame(args).await,
        Command::SyncHealth(args) => sync_health(args).await,
        Command::HealthSummary(args) => health_summary(args),
        Command::ExportHealth(args) => export_health(args),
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
        args.include_sensitive,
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

    let mut session = FitCloudSession::new(&transport);
    if let Err(error) = session.subscribe().await {
        let _ = transport.disconnect().await;
        return Err(error);
    }
    eprintln!(
        "Listening on {characteristic} for {} second(s)...",
        args.duration
    );

    let stream = match session.notifications().await {
        Ok(stream) => NotificationStream::new(stream),
        Err(error) => {
            let _ = session.unsubscribe().await;
            let _ = transport.disconnect().await;
            return Err(error);
        }
    };
    let mut stream = stream;
    let desktop = args.control_desktop.then_some(SystemDesktopController);
    let controller: Option<&dyn DesktopController> = desktop
        .as_ref()
        .map(|controller| controller as &dyn DesktopController);

    let deadline = tokio::time::sleep(Duration::from_secs(args.duration));
    tokio::pin!(deadline);
    let mut notifications = Vec::new();
    let mut frames = Vec::new();
    let mut acks_sent = 0;
    let mut last_sequence = None;

    loop {
        tokio::select! {
            () = &mut deadline => break,
            item = stream.next() => {
                match item {
                    Some(Ok(notification)) => {
                        notifications.push(NotificationValue::from_notification(&notification));
                        match process_notification(
                            &mut session,
                            &notification,
                            controller,
                            &mut last_sequence,
                            args.ack,
                        )
                        .await
                        {
                            Ok(Some(frame)) => {
                                if (args.ack || args.control_desktop)
                                    && !frame.flags.is_ack()
                                    && !frame.flags.is_error()
                                {
                                    acks_sent += 1;
                                }
                                frames.push(frame);
                            }
                            Ok(None) => {}
                            Err(error) => eprintln!("Frame processing error: {error}"),
                        }
                    }
                    Some(Err(error)) => {
                        let _ = session.unsubscribe().await;
                        let _ = transport.disconnect().await;
                        return Err(error);
                    }
                    None => break,
                }
            }
        }
    }

    let _ = session.unsubscribe().await;
    transport.disconnect().await?;

    if args.json {
        crate::output::monitor_json(&device, characteristic, &notifications, &frames, acks_sent)
    } else {
        crate::output::monitor_text(characteristic, &notifications, &frames, acks_sent);
        Ok(())
    }
}

async fn process_notification<T: BleTransport + ?Sized>(
    session: &mut FitCloudSession<'_, T>,
    notification: &Notification,
    controller: Option<&dyn DesktopController>,
    last_sequence: &mut Option<u16>,
    ack: bool,
) -> Result<Option<DecodedWatchFrame>> {
    if notification.characteristic != FITCLOUD_NOTIFY {
        return Ok(None);
    }

    let Some(frame) = session.push_chunk(&notification.value)? else {
        return Ok(None);
    };
    let sequence = frame.sequence;
    let is_data = !frame.flags.is_ack() && !frame.flags.is_error();
    let decoded = DecodedWatchFrame::from_l1(frame);

    if is_data {
        if *last_sequence != Some(sequence) {
            *last_sequence = Some(sequence);
            if let (Some(controller), Some(event)) = (controller, decoded.event.as_ref())
                && let Err(error) = controller.handle_event(event)
            {
                eprintln!("Desktop action failed: {error}");
            }
        }

        if ack || controller.is_some() {
            session.send_ack(sequence).await?;
        }
    }

    Ok(Some(decoded))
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

async fn send_frame(args: SendFrameArgs) -> Result<()> {
    if args.ack && args.listen.is_none() {
        return Err(Error::Protocol(
            "--ack requires --listen so responses can be acknowledged".to_string(),
        ));
    }

    let packet = build_packet(&args.cmd, &args.key, args.value.as_deref())?;
    let transport = BtleplugTransport::new().await?;
    let (device, profile) = scan_and_connect(
        &transport,
        args.target.address.as_deref(),
        args.target.name.as_deref(),
        args.target.min_rssi,
        args.target.timeout,
    )
    .await?;

    if profile.characteristic(FITCLOUD_WRITE).is_none() {
        transport.disconnect().await?;
        return Err(Error::CharacteristicNotFound(FITCLOUD_WRITE));
    }

    let mut session = FitCloudSession::new(&transport);
    let result = send_frame_flow(&mut session, &packet, args.listen, args.ack).await;
    transport.disconnect().await?;
    let (sequence, responses, acks_sent) = result?;
    let frame = format_hex_bytes(&L1Frame::new(sequence, packet.encode()?).encode()?);

    if args.json {
        crate::output::send_frame_json(&device, sequence, &frame, &packet, &responses, acks_sent)
    } else {
        crate::output::send_frame_text(&device, sequence, &frame, &packet, &responses, acks_sent);
        Ok(())
    }
}

async fn send_frame_flow<T: BleTransport + ?Sized>(
    session: &mut FitCloudSession<'_, T>,
    packet: &L2Packet,
    listen: Option<u64>,
    ack: bool,
) -> Result<(u16, Vec<DecodedWatchFrame>, usize)> {
    let Some(seconds) = listen else {
        let sequence = session.send_packet(packet).await?;
        return Ok((sequence, Vec::new(), 0));
    };

    session.subscribe().await?;
    let stream = session.notifications().await?;
    let sequence = match session.send_packet(packet).await {
        Ok(sequence) => sequence,
        Err(error) => {
            let _ = session.unsubscribe().await;
            return Err(error);
        }
    };

    let notifications = match collect_notifications(stream, Duration::from_secs(seconds)).await {
        Ok(notifications) => notifications,
        Err(error) => {
            let _ = session.unsubscribe().await;
            return Err(error);
        }
    };

    let mut frames = Vec::new();
    let mut acks_sent = 0;
    for notification in &notifications {
        if notification.characteristic != FITCLOUD_NOTIFY {
            continue;
        }
        match session.push_chunk(&notification.value) {
            Ok(Some(frame)) => {
                let received_sequence = frame.sequence;
                let is_data = !frame.flags.is_ack() && !frame.flags.is_error();
                frames.push(DecodedWatchFrame::from_l1(frame));
                if ack && is_data {
                    session.send_ack(received_sequence).await?;
                    acks_sent += 1;
                }
            }
            Ok(None) => {}
            Err(error) => eprintln!("L1 reassembly error: {error}"),
        }
    }
    let _ = session.unsubscribe().await;

    Ok((sequence, frames, acks_sent))
}

#[derive(Debug)]
struct SyncHealthOutcome {
    snapshot: HealthSnapshot,
    previous: Option<HealthSnapshot>,
    steps_delta: Option<i64>,
    count: usize,
}

async fn sync_health(args: SyncHealthArgs) -> Result<()> {
    let store = open_health_store(args.store)?;
    let transport = BtleplugTransport::new().await?;
    let (device, profile) = scan_and_connect(
        &transport,
        args.target.address.as_deref(),
        args.target.name.as_deref(),
        args.target.min_rssi,
        args.target.timeout,
    )
    .await?;

    let result = sync_health_snapshot(&transport, &device, &profile, &store, now_unix_secs()).await;
    transport.disconnect().await?;
    let outcome = result?;
    let device_name = health_device_name(&device);

    if args.json {
        crate::output::sync_health_json(
            &device_name,
            store.path(),
            &outcome.snapshot,
            outcome.previous.as_ref(),
            outcome.steps_delta,
            outcome.count,
        )
    } else {
        print!(
            "{}",
            crate::output::sync_health_text(
                &device_name,
                store.path(),
                &outcome.snapshot,
                outcome.previous.as_ref(),
                outcome.steps_delta,
                outcome.count,
            )
        );
        Ok(())
    }
}

async fn sync_health_snapshot<T: BleTransport>(
    transport: &T,
    device: &DeviceInfo,
    profile: &GattProfile,
    store: &HealthStore,
    timestamp_unix_secs: u64,
) -> Result<SyncHealthOutcome> {
    let pedometer = read_pedometer(transport, profile).await?;
    let snapshot = HealthSnapshot::new(timestamp_unix_secs, health_device_name(device), pedometer);
    let snapshots = store.load_all()?;
    let previous = snapshots.last().cloned();
    let steps_delta = previous
        .as_ref()
        .map(|previous| i64::from(snapshot.steps) - i64::from(previous.steps));
    store.append(&snapshot)?;

    Ok(SyncHealthOutcome {
        snapshot,
        previous,
        steps_delta,
        count: snapshots.len() + 1,
    })
}

async fn read_pedometer<T: BleTransport>(
    transport: &T,
    profile: &GattProfile,
) -> Result<Pedometer> {
    let Some(characteristic) = profile.characteristic(WECHAT_PEDOMETER) else {
        return Err(Error::CharacteristicNotFound(WECHAT_PEDOMETER));
    };
    if !characteristic.properties.read {
        return Err(Error::UnsupportedOperation {
            uuid: WECHAT_PEDOMETER,
            operation: "read",
        });
    }

    let value = transport.read(WECHAT_PEDOMETER).await?;
    parse_pedometer(&value)
}

fn health_device_name(device: &DeviceInfo) -> String {
    device
        .name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or("Unknown device")
        .to_string()
}

fn open_health_store(path: Option<PathBuf>) -> Result<HealthStore> {
    match path {
        Some(path) => Ok(HealthStore::new(path)),
        None => Ok(HealthStore::new(default_health_store_path()?)),
    }
}

fn health_summary(args: HealthSummaryArgs) -> Result<()> {
    let store = open_health_store(args.store)?;
    let summary = store.summarize()?;

    if args.json {
        crate::output::health_summary_json(&summary, store.path())
    } else {
        print!(
            "{}",
            crate::output::health_summary_text(&summary, store.path())
        );
        Ok(())
    }
}

fn export_health(args: ExportHealthArgs) -> Result<()> {
    let store = open_health_store(args.store)?;
    let snapshots = store.load_all()?;
    let content = match args.format {
        ExportFormat::Csv => export_csv(&snapshots),
        ExportFormat::Json => export_json(&snapshots)?,
    };

    match args.output {
        Some(path) => {
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent).map_err(|error| {
                    Error::Storage(format!(
                        "failed to create the export directory {}: {error}",
                        parent.display()
                    ))
                })?;
            }
            std::fs::write(&path, content).map_err(|error| {
                Error::Storage(format!(
                    "failed to write the export file {}: {error}",
                    path.display()
                ))
            })?;
            println!(
                "Exported {} snapshot(s) to {}.",
                snapshots.len(),
                path.display()
            );
        }
        None => {
            print!("{content}");
            if !content.ends_with('\n') {
                println!();
            }
        }
    }
    Ok(())
}

fn build_packet(command: &str, key: &str, value: Option<&str>) -> Result<L2Packet> {
    let command = parse_hex_byte(command)?;
    let key = parse_hex_byte(key)?;
    let value = match value {
        Some(value) => parse_hex_bytes(value)?,
        None => Vec::new(),
    };
    Ok(L2Packet::single(command, key, value))
}

fn parse_hex_byte(input: &str) -> Result<u8> {
    let bytes = parse_hex_bytes(input)?;
    match bytes.as_slice() {
        [byte] => Ok(*byte),
        _ => Err(Error::Protocol(format!(
            "expected one hex byte, got {} byte(s)",
            bytes.len()
        ))),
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
    include_sensitive: bool,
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
            if !include_sensitive && gatt::is_sensitive_characteristic(characteristic.uuid) {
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
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use openblaze_core::{
        GattCharacteristic, GattProperties, GattService, L1Frame, MediaAction,
        MockDesktopController, MockTransport,
    };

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

    fn health_profile() -> GattProfile {
        GattProfile {
            services: vec![GattService {
                uuid: gatt::WECHAT_SPORT_SERVICE,
                characteristics: vec![GattCharacteristic {
                    uuid: WECHAT_PEDOMETER,
                    properties: GattProperties {
                        read: true,
                        ..GattProperties::default()
                    },
                    descriptors: Vec::new(),
                }],
            }],
        }
    }

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(label: &str) -> Self {
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let counter = COUNTER.fetch_add(1, Ordering::Relaxed);
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("clock should be after the Unix epoch")
                .as_nanos();
            let path = std::env::temp_dir().join(format!(
                "openblaze-cli-test-{label}-{}-{nanos}-{counter}",
                std::process::id()
            ));
            std::fs::create_dir_all(&path).expect("temporary directory should be created");
            Self { path }
        }

        fn join(&self, name: &str) -> PathBuf {
            self.path.join(name)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    fn pedometer_payload(steps: u32, distance: u32, calories: u32) -> Vec<u8> {
        let mut payload = vec![0x07];
        for value in [steps, distance, calories] {
            payload.extend_from_slice(&value.to_le_bytes()[..3]);
        }
        payload
    }

    fn command_profile() -> GattProfile {
        GattProfile {
            services: vec![GattService {
                uuid: gatt::FITCLOUD_SERVICE,
                characteristics: vec![
                    GattCharacteristic {
                        uuid: gatt::FITCLOUD_WRITE,
                        properties: GattProperties {
                            write: true,
                            ..GattProperties::default()
                        },
                        descriptors: Vec::new(),
                    },
                    GattCharacteristic {
                        uuid: gatt::FITCLOUD_NOTIFY,
                        properties: GattProperties {
                            notify: true,
                            ..GattProperties::default()
                        },
                        descriptors: Vec::new(),
                    },
                    GattCharacteristic {
                        uuid: gatt::FITCLOUD_META,
                        properties: GattProperties {
                            read: true,
                            ..GattProperties::default()
                        },
                        descriptors: Vec::new(),
                    },
                    GattCharacteristic {
                        uuid: gatt::REALTEK_INFO_FFD2,
                        properties: GattProperties {
                            read: true,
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

    #[test]
    fn build_packet_parses_single_byte_fields() {
        let packet = build_packet("07", "03", Some("02")).expect("packet");
        assert_eq!(packet.command, 0x07);
        assert_eq!(packet.version, 0);
        assert_eq!(packet.entries[0].key, 0x03);
        assert_eq!(packet.entries[0].value, vec![0x02]);

        let empty = build_packet("02", "3c", None).expect("packet");
        assert_eq!(empty.command, 0x02);
        assert_eq!(empty.entries[0].key, 0x3C);
        assert!(empty.entries[0].value.is_empty());
    }

    #[test]
    fn build_packet_rejects_multi_byte_fields() {
        assert!(build_packet("0708", "03", None).is_err());
        assert!(build_packet("07", "0304", None).is_err());
        assert!(build_packet("07", "03", Some("GG")).is_err());
    }

    #[tokio::test]
    async fn send_frame_flow_writes_to_command_characteristic() {
        let transport = MockTransport::new(
            vec![device("GTR 3 Pro", "AA:BB:CC:DD:EE:FF")],
            command_profile(),
        );
        transport
            .connect("id-AA:BB:CC:DD:EE:FF".to_string())
            .await
            .expect("connect");
        let mut session = FitCloudSession::new(&transport);
        let packet = build_packet("07", "03", Some("02")).expect("packet");

        let (sequence, responses, acks_sent) = send_frame_flow(&mut session, &packet, None, false)
            .await
            .expect("send");

        assert_eq!(sequence, 0);
        assert!(responses.is_empty());
        assert_eq!(acks_sent, 0);
        let expected = L1Frame::new(0, packet.encode().expect("packet"))
            .encode()
            .expect("frame");
        assert_eq!(transport.writes(), vec![(gatt::FITCLOUD_WRITE, expected)]);
    }

    #[tokio::test]
    async fn all_readable_hides_sensitive_values_by_default() {
        let profile = command_profile();
        let transport = MockTransport::new(
            vec![device("GTR 3 Pro", "AA:BB:CC:DD:EE:FF")],
            profile.clone(),
        )
        .with_read(gatt::FITCLOUD_META, [0x01, 0x02])
        .with_read(gatt::REALTEK_INFO_FFD2, [0xAA, 0xBB]);
        transport
            .connect("id-AA:BB:CC:DD:EE:FF".to_string())
            .await
            .expect("connect");

        let visible = read_values(&transport, &profile, None, true, false)
            .await
            .expect("read");
        let visible_uuids: Vec<Uuid> = visible.iter().map(|value| value.uuid).collect();
        assert_eq!(visible_uuids, vec![gatt::FITCLOUD_META]);

        let all = read_values(&transport, &profile, None, true, true)
            .await
            .expect("read");
        let all_uuids: Vec<Uuid> = all.iter().map(|value| value.uuid).collect();
        assert_eq!(
            all_uuids,
            vec![gatt::FITCLOUD_META, gatt::REALTEK_INFO_FFD2]
        );
    }

    #[tokio::test]
    async fn process_notification_dispatches_and_acks_with_mocks() {
        let transport = MockTransport::new(
            vec![device("GTR 3 Pro", "AA:BB:CC:DD:EE:FF")],
            command_profile(),
        );
        transport
            .connect("id-AA:BB:CC:DD:EE:FF".to_string())
            .await
            .expect("connect");
        let mut session = FitCloudSession::new(&transport);
        let controller = MockDesktopController::default();
        let frame = L1Frame::new(0, [0x07, 0x00, 0x03, 0x00, 0x01, 0x02]);
        let notification = Notification {
            characteristic: gatt::FITCLOUD_NOTIFY,
            value: frame.encode().expect("frame"),
        };

        let mut last_sequence = None;
        let decoded = process_notification(
            &mut session,
            &notification,
            Some(&controller as &dyn DesktopController),
            &mut last_sequence,
            true,
        )
        .await
        .expect("process")
        .expect("frame");

        assert_eq!(
            decoded.event.as_ref().map(|event| event.label()),
            Some("media control: Play/Pause".to_string())
        );
        assert_eq!(controller.media_actions(), vec![MediaAction::PlayPause]);
        assert_eq!(
            transport.writes(),
            vec![(FITCLOUD_WRITE, L1Frame::ack(0).encode().expect("ack"))]
        );
    }

    #[tokio::test]
    async fn process_notification_dispatches_find_phone_without_real_os() {
        let transport = MockTransport::new(
            vec![device("GTR 3 Pro", "AA:BB:CC:DD:EE:FF")],
            command_profile(),
        );
        transport
            .connect("id-AA:BB:CC:DD:EE:FF".to_string())
            .await
            .expect("connect");
        let mut session = FitCloudSession::new(&transport);
        let controller = MockDesktopController::default();
        let frame = L1Frame::new(1, [0x02, 0x00, 0x3C, 0x00, 0x00]);
        let notification = Notification {
            characteristic: gatt::FITCLOUD_NOTIFY,
            value: frame.encode().expect("frame"),
        };

        let mut last_sequence = None;
        let decoded = process_notification(
            &mut session,
            &notification,
            Some(&controller as &dyn DesktopController),
            &mut last_sequence,
            false,
        )
        .await
        .expect("process")
        .expect("frame");

        assert_eq!(
            decoded.event.as_ref().map(|event| event.label()),
            Some("find phone".to_string())
        );
        assert_eq!(controller.find_phone_count(), 1);
        assert!(controller.media_actions().is_empty());
    }

    #[tokio::test]
    async fn duplicate_sequence_dispatches_once_and_acks_every_frame() {
        let transport = MockTransport::new(
            vec![device("GTR 3 Pro", "AA:BB:CC:DD:EE:FF")],
            command_profile(),
        );
        transport
            .connect("id-AA:BB:CC:DD:EE:FF".to_string())
            .await
            .expect("connect");
        let mut session = FitCloudSession::new(&transport);
        let controller = MockDesktopController::default();
        let mut last_sequence = None;
        let play_pause = L1Frame::new(0, [0x07, 0x00, 0x03, 0x00, 0x01, 0x02]);
        let next = L1Frame::new(1, [0x07, 0x00, 0x03, 0x00, 0x01, 0x03]);

        for frame in [play_pause.clone(), play_pause, next] {
            let notification = Notification {
                characteristic: gatt::FITCLOUD_NOTIFY,
                value: frame.encode().expect("frame"),
            };
            process_notification(
                &mut session,
                &notification,
                Some(&controller as &dyn DesktopController),
                &mut last_sequence,
                false,
            )
            .await
            .expect("process")
            .expect("frame");
        }

        assert_eq!(
            controller.media_actions(),
            vec![MediaAction::PlayPause, MediaAction::Next]
        );
        assert_eq!(
            transport.writes(),
            vec![
                (FITCLOUD_WRITE, L1Frame::ack(0).encode().expect("ack")),
                (FITCLOUD_WRITE, L1Frame::ack(0).encode().expect("ack")),
                (FITCLOUD_WRITE, L1Frame::ack(1).encode().expect("ack")),
            ]
        );
    }

    #[tokio::test]
    async fn sync_health_persists_snapshots_without_device_address() {
        let temp = TempDir::new("sync-health");
        let store = HealthStore::new(temp.join("health.jsonl"));
        let profile = health_profile();
        let device = device("GTR 3 Pro", "AA:BB:CC:DD:EE:FF");

        let first_transport = MockTransport::new(vec![device.clone()], profile.clone())
            .with_read(WECHAT_PEDOMETER, pedometer_payload(10_000, 100, 200));
        first_transport
            .connect(device.id.clone())
            .await
            .expect("connect");
        let first = sync_health_snapshot(&first_transport, &device, &profile, &store, 1_000)
            .await
            .expect("first sync");

        assert_eq!(first.snapshot.steps, 10_000);
        assert_eq!(first.snapshot.distance_meters, Some(100));
        assert_eq!(first.snapshot.calories, Some(200));
        assert_eq!(first.snapshot.device_name, "GTR 3 Pro");
        assert!(first.previous.is_none());
        assert!(first.steps_delta.is_none());
        assert_eq!(first.count, 1);

        let second_transport = MockTransport::new(vec![device.clone()], profile.clone())
            .with_read(WECHAT_PEDOMETER, pedometer_payload(12_000, 120, 240));
        second_transport
            .connect(device.id.clone())
            .await
            .expect("connect");
        let second = sync_health_snapshot(&second_transport, &device, &profile, &store, 2_000)
            .await
            .expect("second sync");

        assert_eq!(second.snapshot.steps, 12_000);
        assert_eq!(
            second.previous.as_ref().map(|snapshot| snapshot.steps),
            Some(10_000)
        );
        assert_eq!(second.steps_delta, Some(2_000));
        assert_eq!(second.count, 2);

        assert_eq!(
            store.load_all().expect("load"),
            vec![first.snapshot, second.snapshot]
        );
        let history = std::fs::read_to_string(store.path()).expect("history");
        assert!(!history.contains("AA:BB:CC:DD:EE:FF"));
        assert!(history.contains("GTR 3 Pro"));
    }

    #[tokio::test]
    async fn sync_health_rejects_missing_pedometer_characteristic() {
        let temp = TempDir::new("sync-health-missing");
        let store = HealthStore::new(temp.join("health.jsonl"));
        let profile = GattProfile {
            services: Vec::new(),
        };
        let device = device("GTR 3 Pro", "AA:BB:CC:DD:EE:FF");
        let transport = MockTransport::new(vec![device.clone()], profile.clone());
        transport.connect(device.id.clone()).await.expect("connect");

        let error = sync_health_snapshot(&transport, &device, &profile, &store, 1_000)
            .await
            .expect_err("missing characteristic");

        assert!(matches!(error, Error::CharacteristicNotFound(_)));
        assert!(store.load_all().expect("load").is_empty());
    }

    #[test]
    fn health_device_name_never_uses_the_address() {
        let mut unnamed = device("Unnamed", "AA:BB:CC:DD:EE:FF");
        unnamed.name = None;
        assert_eq!(health_device_name(&unnamed), "Unknown device");
        assert_eq!(
            health_device_name(&device("GTR 3 Pro", "AA:BB:CC:DD:EE:FF")),
            "GTR 3 Pro"
        );
    }

    #[test]
    fn export_health_writes_csv_and_json_to_output() {
        let temp = TempDir::new("export-health");
        let store = HealthStore::new(temp.join("health.jsonl"));
        let snapshot = HealthSnapshot::new(
            1_000,
            "GTR, \"Pro\"",
            Pedometer {
                steps: 10,
                distance_meters: None,
                calories: None,
            },
        );
        store.append(&snapshot).expect("append");

        let csv_path = temp.join("health.csv");
        export_health(ExportHealthArgs {
            store: Some(store.path().to_path_buf()),
            format: ExportFormat::Csv,
            output: Some(csv_path.clone()),
        })
        .expect("csv export");
        let csv = std::fs::read_to_string(csv_path).expect("csv");
        assert!(
            csv.starts_with("timestamp_unix_secs,device_name,steps,distance_meters,calories\n")
        );
        assert!(csv.contains("\"GTR, \"\"Pro\"\"\",10,,"));

        let json_path = temp.join("health.json");
        export_health(ExportHealthArgs {
            store: Some(store.path().to_path_buf()),
            format: ExportFormat::Json,
            output: Some(json_path.clone()),
        })
        .expect("json export");
        let json = std::fs::read_to_string(json_path).expect("json");
        let decoded: Vec<HealthSnapshot> = serde_json::from_str(&json).expect("decode");
        assert_eq!(decoded, vec![snapshot]);
    }
}
