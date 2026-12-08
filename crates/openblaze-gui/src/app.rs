//! Desktop application state, messages, and views.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use iced::widget::{Column, button, column, container, row, scrollable, text, text_input};
use iced::{Element, Length, Task};
use openblaze_core::protocol::gatt::{
    FITCLOUD_NOTIFY, FITCLOUD_WRITE, WECHAT_PEDOMETER, describe_characteristic, describe_service,
    is_sensitive_characteristic,
};
use openblaze_core::{
    BleTransport, BtleplugTransport, DecodedWatchFrame, DesktopController, DeviceInfo, GattProfile,
    HealthSnapshot, HealthStore, L1Frame, L1Reassembler, Notification, Pedometer, ScanFilter,
    SystemDesktopController, Uuid, WatchEvent, WriteMode, collect_notifications,
    default_health_store_path, format_hex_bytes, now_unix_secs, parse_pedometer, printable_preview,
};

/// Scan duration used by the application.
const SCAN_TIMEOUT: Duration = Duration::from_secs(3);
/// Duration of one live monitor batch.
const MONITOR_TICK: Duration = Duration::from_secs(1);
/// Maximum number of decoded monitor frames kept in memory.
const MAX_MONITOR_FRAMES: usize = 100;
/// Maximum number of log entries kept in memory.
const MAX_LOG_ENTRIES: usize = 200;

/// Connection and discovery state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Status {
    /// Nothing has happened yet.
    #[default]
    Idle,
    /// Discovery is in progress.
    Scanning,
    /// Ready for a connection.
    Ready,
    /// A connection is being established.
    Connecting,
    /// Connected to a device.
    Connected,
    /// A connection is being closed.
    Disconnecting,
    /// The last operation failed.
    Error(String),
}

impl Status {
    fn is_busy(&self) -> bool {
        matches!(
            self,
            Self::Scanning | Self::Connecting | Self::Disconnecting
        )
    }

    fn label(&self) -> String {
        match self {
            Self::Idle => "Idle".to_string(),
            Self::Scanning => "Scanning...".to_string(),
            Self::Ready => "Ready".to_string(),
            Self::Connecting => "Connecting...".to_string(),
            Self::Connected => "Connected".to_string(),
            Self::Disconnecting => "Disconnecting...".to_string(),
            Self::Error(error) => format!("Error: {error}"),
        }
    }
}

/// Application state.
#[derive(Debug)]
pub struct OpenBlaze {
    transport: Option<Arc<BtleplugTransport>>,
    devices: Vec<DeviceInfo>,
    selected: Option<String>,
    profile: Option<GattProfile>,
    reads: HashMap<Uuid, ReadDisplay>,
    monitoring: bool,
    reassembler: L1Reassembler,
    frames: Vec<DecodedWatchFrame>,
    desktop_controller: Arc<dyn DesktopController>,
    control_desktop: bool,
    last_data_sequence: Option<u16>,
    find_phone_alert: bool,
    health_store: Option<HealthStore>,
    health_store_error: Option<String>,
    health_latest: Option<HealthSnapshot>,
    health_snapshot_count: usize,
    status: Status,
    connected: bool,
    log: Vec<String>,
    name_filter: String,
}

impl Default for OpenBlaze {
    fn default() -> Self {
        let (health_store, health_store_error) = match default_health_store_path() {
            Ok(path) => (Some(HealthStore::new(path)), None),
            Err(error) => (None, Some(error.to_string())),
        };
        Self {
            transport: None,
            devices: Vec::new(),
            selected: None,
            profile: None,
            reads: HashMap::new(),
            monitoring: false,
            reassembler: L1Reassembler::new(),
            frames: Vec::new(),
            desktop_controller: Arc::new(SystemDesktopController),
            control_desktop: false,
            last_data_sequence: None,
            find_phone_alert: false,
            health_store,
            health_store_error,
            health_latest: None,
            health_snapshot_count: 0,
            status: Status::default(),
            connected: false,
            log: Vec::new(),
            name_filter: String::new(),
        }
    }
}

/// A characteristic value read from the connected device.
#[derive(Debug, Clone)]
struct ReadDisplay {
    hex: String,
    utf8: Option<String>,
    pedometer: Option<Pedometer>,
    sensitive: bool,
    error: Option<String>,
}

impl ReadDisplay {
    fn from_bytes(characteristic: Uuid, bytes: &[u8]) -> Self {
        if is_sensitive_characteristic(characteristic) {
            return Self {
                hex: "hidden by policy".to_string(),
                utf8: None,
                pedometer: None,
                sensitive: true,
                error: None,
            };
        }

        let pedometer = (characteristic == WECHAT_PEDOMETER)
            .then(|| parse_pedometer(bytes).ok())
            .flatten();
        Self {
            hex: format_hex_bytes(bytes),
            utf8: printable_preview(bytes),
            pedometer,
            sensitive: false,
            error: None,
        }
    }

    fn from_error(error: String) -> Self {
        Self {
            hex: String::new(),
            utf8: None,
            pedometer: None,
            sensitive: false,
            error: Some(error),
        }
    }
}

/// Outcome of a health sync.
#[derive(Debug, Clone)]
pub struct HealthSyncResult {
    /// Saved snapshot.
    pub snapshot: HealthSnapshot,
    /// Step difference from the previous snapshot.
    pub steps_delta: Option<i64>,
    /// Number of snapshots in the history after saving.
    pub count: usize,
}

/// User actions and asynchronous results.
#[derive(Debug, Clone)]
pub enum Message {
    /// Start a discovery.
    Scan,
    /// Discovery finished.
    ScanFinished(Result<Vec<DeviceInfo>, String>),
    /// The transport was created.
    TransportReady(Result<Arc<BtleplugTransport>, String>),
    /// Select a discovered device.
    SelectDevice(String),
    /// Connect to the selected device.
    Connect,
    /// Connection finished and the profile was read.
    ConnectFinished(Result<GattProfile, String>),
    /// Disconnect from the current device.
    Disconnect,
    /// Disconnection finished.
    DisconnectFinished(Result<(), String>),
    /// Read a characteristic from the connected device.
    ReadCharacteristic(Uuid),
    /// A characteristic read finished.
    ReadFinished {
        /// Characteristic UUID.
        characteristic: Uuid,
        /// Raw value or error message.
        result: Result<Vec<u8>, String>,
    },
    /// The name filter changed.
    FilterChanged(String),
    /// Start listening for FitCloudPro notifications.
    StartMonitor,
    /// Stop listening for notifications.
    StopMonitor,
    /// One monitor batch finished.
    MonitorTick(Result<Vec<Notification>, String>),
    /// Unsubscribe finished after stopping the monitor.
    MonitorStopped(Result<(), String>),
    /// L1 ACK writes finished.
    AckSent(Result<(), String>),
    /// Read the pedometer and save a health snapshot.
    SyncHealth,
    /// The health sync finished.
    SyncHealthFinished(Result<HealthSyncResult, String>),
    /// Toggle desktop media and alert control.
    ToggleDesktopControl,
}

impl OpenBlaze {
    /// Applies a message and returns follow-up work.
    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Scan => {
                if self.connected || self.status.is_busy() {
                    return Task::none();
                }
                self.status = Status::Scanning;
                self.log("Scanning for BLE devices...");
                if let Some(transport) = &self.transport {
                    scan_task(Arc::clone(transport), scan_filter(&self.name_filter))
                } else {
                    Task::perform(
                        async {
                            BtleplugTransport::new()
                                .await
                                .map(Arc::new)
                                .map_err(|error| error.to_string())
                        },
                        Message::TransportReady,
                    )
                }
            }
            Message::TransportReady(Ok(transport)) => {
                self.log("Bluetooth adapter ready.");
                self.transport = Some(Arc::clone(&transport));
                scan_task(transport, scan_filter(&self.name_filter))
            }
            Message::TransportReady(Err(error)) => {
                self.status = Status::Error(error.clone());
                self.log(format!("Bluetooth error: {error}"));
                Task::none()
            }
            Message::ScanFinished(Ok(devices)) => {
                self.log(format!("Found {} device(s).", devices.len()));
                self.devices = devices;
                if self.selected.as_ref().is_some_and(|selected| {
                    !self.devices.iter().any(|device| &device.id == selected)
                }) {
                    self.selected = None;
                    self.profile = None;
                }
                self.status = Status::Ready;
                Task::none()
            }
            Message::ScanFinished(Err(error)) => {
                self.status = Status::Error(error.clone());
                self.log(format!("Scan failed: {error}"));
                Task::none()
            }
            Message::SelectDevice(device_id) => {
                if self.connected || self.status.is_busy() {
                    return Task::none();
                }
                self.selected = Some(device_id);
                self.profile = None;
                self.reads.clear();
                Task::none()
            }
            Message::Connect => {
                let Some(transport) = self.transport.clone() else {
                    self.status = Status::Error("scan for devices first".to_string());
                    return Task::none();
                };
                let Some(device_id) = self.selected.clone() else {
                    self.status = Status::Error("select a device first".to_string());
                    return Task::none();
                };
                self.status = Status::Connecting;
                self.log(format!("Connecting to {device_id}..."));
                Task::perform(
                    async move {
                        transport
                            .connect(device_id)
                            .await
                            .map_err(|error| error.to_string())?;
                        transport
                            .gatt_profile()
                            .await
                            .map_err(|error| error.to_string())
                    },
                    Message::ConnectFinished,
                )
            }
            Message::ConnectFinished(Ok(profile)) => {
                self.connected = true;
                self.status = Status::Connected;
                self.profile = Some(profile);
                self.reads.clear();
                self.monitoring = false;
                self.reassembler.reset();
                self.frames.clear();
                self.last_data_sequence = None;
                self.find_phone_alert = false;
                self.health_latest = None;
                self.health_snapshot_count = 0;
                let services = self
                    .profile
                    .as_ref()
                    .map_or(0, |profile| profile.services.len());
                self.log(format!("Connected. Found {services} GATT service(s)."));
                Task::none()
            }
            Message::ConnectFinished(Err(error)) => {
                self.connected = false;
                self.profile = None;
                self.reads.clear();
                self.monitoring = false;
                self.reassembler.reset();
                self.frames.clear();
                self.last_data_sequence = None;
                self.find_phone_alert = false;
                self.health_latest = None;
                self.health_snapshot_count = 0;
                self.status = Status::Error(error.clone());
                self.log(format!("Connection failed: {error}"));
                Task::none()
            }
            Message::Disconnect => {
                let Some(transport) = self.transport.clone() else {
                    return Task::none();
                };
                if !self.connected {
                    return Task::none();
                }
                self.status = Status::Disconnecting;
                self.monitoring = false;
                self.last_data_sequence = None;
                self.log("Disconnecting...");
                Task::perform(
                    async move {
                        transport
                            .disconnect()
                            .await
                            .map_err(|error| error.to_string())
                    },
                    Message::DisconnectFinished,
                )
            }
            Message::DisconnectFinished(Ok(())) => {
                self.connected = false;
                self.profile = None;
                self.reads.clear();
                self.monitoring = false;
                self.reassembler.reset();
                self.frames.clear();
                self.last_data_sequence = None;
                self.find_phone_alert = false;
                self.health_latest = None;
                self.health_snapshot_count = 0;
                self.status = Status::Ready;
                self.log("Disconnected.");
                Task::none()
            }
            Message::DisconnectFinished(Err(error)) => {
                self.last_data_sequence = None;
                self.status = Status::Error(error.clone());
                self.log(format!("Disconnect failed: {error}"));
                Task::none()
            }
            Message::ReadCharacteristic(characteristic) => {
                if !self.connected || self.status.is_busy() {
                    self.log("Read ignored: connect to a device first.");
                    return Task::none();
                }
                let Some(transport) = self.transport.clone() else {
                    self.log("Read failed: Bluetooth is not initialized.");
                    return Task::none();
                };

                let name = characteristic_label(characteristic);
                self.log(format!("Reading {name} ({characteristic})..."));
                Task::perform(
                    async move {
                        (
                            characteristic,
                            transport
                                .read(characteristic)
                                .await
                                .map_err(|error| error.to_string()),
                        )
                    },
                    |(characteristic, result)| Message::ReadFinished {
                        characteristic,
                        result,
                    },
                )
            }
            Message::ReadFinished {
                characteristic,
                result,
            } => {
                let name = characteristic_label(characteristic);
                match result {
                    Ok(bytes) => {
                        let value = ReadDisplay::from_bytes(characteristic, &bytes);
                        if value.sensitive {
                            self.log(format!("Read {name}: sensitive value hidden."));
                        } else {
                            self.log(format!("Read {name}: {}", value.hex));
                        }
                        self.reads.insert(characteristic, value);
                    }
                    Err(error) => {
                        self.log(format!("Read failed for {name}: {error}"));
                        self.reads
                            .insert(characteristic, ReadDisplay::from_error(error));
                    }
                }
                Task::none()
            }
            Message::StartMonitor => {
                if !self.connected || self.status.is_busy() {
                    self.log("Monitor ignored: connect to a device first.");
                    return Task::none();
                }
                if self.monitoring {
                    return Task::none();
                }
                let Some(transport) = self.transport.clone() else {
                    self.log("Monitor failed: Bluetooth is not initialized.");
                    return Task::none();
                };

                self.monitoring = true;
                self.reassembler.reset();
                self.frames.clear();
                self.last_data_sequence = None;
                self.find_phone_alert = false;
                self.log("Starting FitCloudPro monitor...");
                monitor_start_task(transport)
            }
            Message::StopMonitor => {
                if !self.monitoring {
                    return Task::none();
                }
                self.monitoring = false;
                self.log("Stopping FitCloudPro monitor...");
                self.transport
                    .clone()
                    .map_or_else(Task::none, monitor_stop_task)
            }
            Message::MonitorTick(Ok(notifications)) => {
                if !self.monitoring {
                    return Task::none();
                }

                let mut acks = Vec::new();
                for notification in notifications {
                    if notification.characteristic != FITCLOUD_NOTIFY {
                        continue;
                    }
                    match self.reassembler.push(&notification.value) {
                        Ok(Some(frame)) => {
                            let sequence = frame.sequence;
                            let is_data = !frame.flags.is_ack() && !frame.flags.is_error();
                            let duplicate = is_data && self.last_data_sequence == Some(sequence);
                            let decoded = DecodedWatchFrame::from_l1(frame);

                            if is_data {
                                self.last_data_sequence = Some(sequence);
                                acks.push(sequence);
                            }

                            if let Some(event) = decoded.event.clone() {
                                if matches!(event, WatchEvent::FindPhone) {
                                    self.find_phone_alert = true;
                                    self.log("Find Phone request received.");
                                }
                                if self.control_desktop {
                                    if duplicate {
                                        self.log(format!(
                                            "Monitor: duplicate L1 seq={sequence}; desktop action skipped."
                                        ));
                                    } else {
                                        let controller = Arc::clone(&self.desktop_controller);
                                        if let Err(error) = controller.handle_event(&event) {
                                            self.log(format!("Desktop action failed: {error}"));
                                        }
                                    }
                                }
                            }
                            self.log(format!("Monitor: {}", decoded_frame_label(&decoded)));
                            self.frames.push(decoded);
                            if self.frames.len() > MAX_MONITOR_FRAMES {
                                self.frames.remove(0);
                            }
                        }
                        Ok(None) => {}
                        Err(error) => self.log(format!("Monitor decode error: {error}")),
                    }
                }

                let next_tick = self
                    .transport
                    .clone()
                    .map_or_else(Task::none, monitor_tick_task);
                if acks.is_empty() {
                    next_tick
                } else {
                    let ack_task = self
                        .transport
                        .clone()
                        .map_or_else(Task::none, |transport| ack_task(transport, acks));
                    Task::batch(vec![ack_task, next_tick])
                }
            }
            Message::MonitorTick(Err(error)) => {
                self.monitoring = false;
                self.log(format!("Monitor failed: {error}"));
                self.transport
                    .clone()
                    .map_or_else(Task::none, monitor_stop_task)
            }
            Message::MonitorStopped(Ok(())) => {
                self.log("Monitor stopped.");
                Task::none()
            }
            Message::MonitorStopped(Err(error)) => {
                self.log(format!("Monitor unsubscribe failed: {error}"));
                Task::none()
            }
            Message::AckSent(Ok(())) => Task::none(),
            Message::AckSent(Err(error)) => {
                self.log(format!("ACK write failed: {error}"));
                Task::none()
            }
            Message::SyncHealth => {
                if !self.connected || self.status.is_busy() {
                    self.log("Health sync ignored: connect to a device first.");
                    return Task::none();
                }
                let Some(transport) = self.transport.clone() else {
                    self.log("Health sync failed: Bluetooth is not initialized.");
                    return Task::none();
                };
                let Some(store) = self.health_store.clone() else {
                    let error = self
                        .health_store_error
                        .clone()
                        .unwrap_or_else(|| "health store is unavailable".to_string());
                    self.log(format!("Health sync failed: {error}"));
                    return Task::none();
                };

                let device_name = self.selected_device_name();
                self.log("Reading health data from 0xFEA1...");
                Task::perform(
                    async move {
                        read_health_snapshot(&*transport, &store, device_name, now_unix_secs())
                            .await
                    },
                    Message::SyncHealthFinished,
                )
            }
            Message::SyncHealthFinished(Ok(result)) => {
                let label = health_sync_label(&result);
                self.health_latest = Some(result.snapshot);
                self.health_snapshot_count = result.count;
                self.log(label);
                Task::none()
            }
            Message::SyncHealthFinished(Err(error)) => {
                self.log(format!("Health sync failed: {error}"));
                Task::none()
            }
            Message::ToggleDesktopControl => {
                self.control_desktop = !self.control_desktop;
                if self.control_desktop {
                    self.log("Desktop media control enabled.");
                } else {
                    self.log("Desktop media control disabled.");
                }
                Task::none()
            }
            Message::FilterChanged(value) => {
                self.name_filter = value;
                Task::none()
            }
        }
    }

    /// Renders the application.
    pub fn view(&self) -> Element<'_, Message> {
        let busy = self.status.is_busy();

        let mut device_list = Column::new().spacing(4);
        if self.devices.is_empty() {
            device_list = device_list.push(text("No devices yet. Press Scan."));
        } else {
            for device in &self.devices {
                let selected = self.selected.as_deref() == Some(device.id.as_str());
                let marker = if selected { "> " } else { "  " };
                let rssi = device.rssi.map_or_else(
                    || "unknown signal".to_string(),
                    |value| format!("{value} dBm"),
                );
                let label = format!(
                    "{marker}{}\n{}  {rssi}",
                    device.display_name(),
                    device.address
                );
                let mut entry = button(text(label).size(14)).width(Length::Fill);
                if !busy && !self.connected {
                    entry = entry.on_press(Message::SelectDevice(device.id.clone()));
                }
                device_list = device_list.push(entry);
            }
        }

        let scan =
            button("Scan").on_press_maybe((!busy && !self.connected).then_some(Message::Scan));
        let filter = text_input("Filter by name", &self.name_filter)
            .on_input(Message::FilterChanged)
            .width(Length::Fixed(210.0));

        let left = container(
            column![
                text("Devices").size(22),
                row![scan, filter].spacing(8),
                scrollable(device_list).height(Length::Fill),
            ]
            .spacing(10),
        )
        .width(Length::Fixed(380.0))
        .height(Length::Fill)
        .padding(12);

        let mut profile = Column::new().spacing(4);
        if let Some(gatt) = &self.profile {
            if gatt.services.is_empty() {
                profile = profile.push(text("No GATT services reported."));
            }
            for service in &gatt.services {
                profile = profile.push(
                    text(format!(
                        "Service {}  {}",
                        service.uuid,
                        service_label(service.uuid)
                    ))
                    .size(16),
                );
                for characteristic in &service.characteristics {
                    let uuid = characteristic.uuid;
                    let mut entry = Column::new().spacing(2);
                    let mut header =
                        row![text(format!("  {}  {}", uuid, characteristic_label(uuid)))]
                            .spacing(8);
                    if characteristic.properties.read {
                        header = header.push(button("Read").on_press_maybe(
                            (!busy && self.connected).then_some(Message::ReadCharacteristic(uuid)),
                        ));
                    }
                    entry = entry.push(header);
                    entry = entry.push(text(format!(
                        "    properties: {}",
                        characteristic.properties.summary()
                    )));
                    if is_sensitive_characteristic(uuid) {
                        entry = entry.push(text("    sensitive value; hidden by policy"));
                    }
                    for descriptor in &characteristic.descriptors {
                        entry = entry.push(text(format!("    descriptor {}", descriptor.uuid)));
                    }
                    if let Some(read) = self.reads.get(&uuid) {
                        if let Some(error) = &read.error {
                            entry = entry.push(text(format!("    error: {error}")));
                        } else {
                            entry = entry.push(text(format!("    hex: {}", read.hex)));
                            if let Some(utf8) = &read.utf8 {
                                entry = entry.push(text(format!("    utf8: {utf8}")));
                            }
                            if let Some(pedometer) = &read.pedometer {
                                let mut summary = format!("    steps: {}", pedometer.steps);
                                if let Some(distance) = pedometer.distance_meters {
                                    summary.push_str(&format!("  distance: {distance} m"));
                                }
                                if let Some(calories) = pedometer.calories {
                                    summary.push_str(&format!("  calories: {calories}"));
                                }
                                entry = entry.push(text(summary));
                            }
                        }
                    }
                    profile = profile.push(entry);
                }
            }
        } else {
            profile = profile.push(text(
                "Select a device and connect to inspect its GATT profile.",
            ));
        }

        let mut log = Column::new().spacing(2);
        for entry in self.log.iter().rev().take(80) {
            log = log.push(text(entry).size(12));
        }

        let mut frames = Column::new().spacing(2);
        if self.frames.is_empty() {
            frames = frames.push(text("No decoded frames yet.").size(12));
        } else {
            for frame in self.frames.iter().rev().take(40) {
                frames = frames.push(text(decoded_frame_label(frame)).size(12));
            }
        }

        let connect = button("Connect").on_press_maybe(
            (!busy && !self.connected && self.selected.is_some()).then_some(Message::Connect),
        );
        let disconnect = button("Disconnect")
            .on_press_maybe((!busy && self.connected).then_some(Message::Disconnect));
        let start_monitor = button("Monitor").on_press_maybe(
            (!busy && self.connected && !self.monitoring).then_some(Message::StartMonitor),
        );
        let stop_monitor =
            button("Stop").on_press_maybe(self.monitoring.then_some(Message::StopMonitor));
        let sync_health = button("Sync Health")
            .on_press_maybe((!busy && self.connected).then_some(Message::SyncHealth));
        let health = text(self.health_label()).size(14);
        let desktop_toggle = button(if self.control_desktop {
            "Desktop control: ON"
        } else {
            "Desktop control: OFF"
        })
        .on_press(Message::ToggleDesktopControl);
        let alert = text(if self.find_phone_alert {
            "FIND PHONE: check your phone"
        } else {
            ""
        })
        .size(18);

        let selected = self
            .selected
            .as_ref()
            .and_then(|id| self.devices.iter().find(|device| &device.id == id))
            .map_or_else(
                || "none".to_string(),
                |device| device.display_name().to_string(),
            );

        let right = container(
            column![
                text("Inspection").size(22),
                row![text(self.status.label()).size(16), connect, disconnect].spacing(10),
                row![
                    start_monitor,
                    stop_monitor,
                    desktop_toggle,
                    text(if self.monitoring {
                        "Monitoring 0xFF03"
                    } else {
                        "Monitor idle"
                    })
                ]
                .spacing(10),
                alert,
                row![sync_health, health].spacing(10),
                text(format!("Selected: {selected}")),
                scrollable(profile).height(Length::Fixed(260.0)),
                text("Decoded frames").size(18),
                scrollable(frames).height(Length::Fixed(110.0)),
                text("Event log").size(18),
                scrollable(log).height(Length::Fixed(140.0)),
            ]
            .spacing(10),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(12);

        row![left, right].spacing(10).padding(10).into()
    }

    fn selected_device_name(&self) -> String {
        self.selected
            .as_ref()
            .and_then(|id| self.devices.iter().find(|device| &device.id == id))
            .and_then(|device| device.name.as_deref())
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .unwrap_or("Unknown device")
            .to_string()
    }

    fn health_label(&self) -> String {
        if self.health_store.is_none() {
            return self.health_store_error.as_ref().map_or_else(
                || "Health: storage unavailable".to_string(),
                |error| format!("Health: storage unavailable ({error})"),
            );
        }

        let Some(snapshot) = &self.health_latest else {
            return "Health: no snapshot synced yet.".to_string();
        };

        let mut label = format!("Health: {} steps", snapshot.steps);
        if let Some(distance) = snapshot.distance_meters {
            label.push_str(&format!("  {distance} m"));
        }
        if let Some(calories) = snapshot.calories {
            label.push_str(&format!("  {calories} cal"));
        }
        label.push_str(&format!("  snapshots: {}", self.health_snapshot_count));
        label
    }

    fn log(&mut self, message: impl Into<String>) {
        self.log.push(message.into());
        if self.log.len() > MAX_LOG_ENTRIES {
            self.log.remove(0);
        }
    }
}

fn scan_filter(name_filter: &str) -> ScanFilter {
    let name = name_filter.trim();
    ScanFilter {
        name_contains: (!name.is_empty()).then(|| name.to_string()),
        address_contains: None,
        min_rssi: None,
    }
}

fn service_label(uuid: Uuid) -> &'static str {
    describe_service(uuid).unwrap_or("unknown service")
}

fn characteristic_label(uuid: Uuid) -> &'static str {
    describe_characteristic(uuid).unwrap_or("unknown characteristic")
}

fn decoded_frame_label(frame: &DecodedWatchFrame) -> String {
    let kind = if frame.flags.is_ack() {
        "ACK"
    } else if frame.flags.is_error() {
        "ERR"
    } else {
        "DATA"
    };
    let mut label = format!("L1 seq={} {kind}", frame.sequence);
    if let (Some(command), Some(version)) = (frame.command, frame.version) {
        label.push_str(&format!(" command=0x{command:02X} version={version}"));
    }
    if let Some(event) = &frame.event {
        label.push_str(&format!(" event={}", event.label()));
    }
    if let Some(error) = &frame.error {
        label.push_str(&format!(" error={error}"));
    }
    label
}

fn monitor_start_task(transport: Arc<BtleplugTransport>) -> Task<Message> {
    Task::perform(
        async move {
            transport
                .subscribe(FITCLOUD_NOTIFY)
                .await
                .map_err(|error| error.to_string())?;
            let stream = transport
                .notifications()
                .await
                .map_err(|error| error.to_string())?;
            collect_notifications(stream, MONITOR_TICK)
                .await
                .map_err(|error| error.to_string())
        },
        Message::MonitorTick,
    )
}

fn monitor_tick_task(transport: Arc<BtleplugTransport>) -> Task<Message> {
    Task::perform(
        async move {
            let stream = transport
                .notifications()
                .await
                .map_err(|error| error.to_string())?;
            collect_notifications(stream, MONITOR_TICK)
                .await
                .map_err(|error| error.to_string())
        },
        Message::MonitorTick,
    )
}

fn ack_task(transport: Arc<BtleplugTransport>, sequences: Vec<u16>) -> Task<Message> {
    Task::perform(
        async move {
            for sequence in sequences {
                let frame = L1Frame::ack(sequence)
                    .encode()
                    .map_err(|error| error.to_string())?;
                transport
                    .write(FITCLOUD_WRITE, frame, WriteMode::Auto)
                    .await
                    .map_err(|error| error.to_string())?;
            }
            Ok(())
        },
        Message::AckSent,
    )
}

async fn read_health_snapshot<T: BleTransport + ?Sized>(
    transport: &T,
    store: &HealthStore,
    device_name: String,
    timestamp_unix_secs: u64,
) -> Result<HealthSyncResult, String> {
    let value = transport
        .read(WECHAT_PEDOMETER)
        .await
        .map_err(|error| error.to_string())?;
    let pedometer = parse_pedometer(&value).map_err(|error| error.to_string())?;
    persist_health_snapshot(store, &device_name, pedometer, timestamp_unix_secs)
        .map_err(|error| error.to_string())
}

fn persist_health_snapshot(
    store: &HealthStore,
    device_name: &str,
    pedometer: Pedometer,
    timestamp_unix_secs: u64,
) -> openblaze_core::Result<HealthSyncResult> {
    let snapshot = HealthSnapshot::new(timestamp_unix_secs, device_name, pedometer);
    let snapshots = store.load_all()?;
    let previous = snapshots.last();
    let steps_delta =
        previous.map(|previous| i64::from(snapshot.steps) - i64::from(previous.steps));
    store.append(&snapshot)?;

    Ok(HealthSyncResult {
        snapshot,
        steps_delta,
        count: snapshots.len() + 1,
    })
}

fn health_sync_label(result: &HealthSyncResult) -> String {
    let mut label = format!("Health snapshot saved: steps={}", result.snapshot.steps);
    if let Some(distance) = result.snapshot.distance_meters {
        label.push_str(&format!(" distance={distance} m"));
    }
    if let Some(calories) = result.snapshot.calories {
        label.push_str(&format!(" calories={calories}"));
    }
    label.push_str(&format!(" snapshots={}", result.count));
    match result.steps_delta {
        Some(delta) => label.push_str(&format!(" delta={delta:+}")),
        None => label.push_str(" delta=first"),
    }
    label
}

fn monitor_stop_task(transport: Arc<BtleplugTransport>) -> Task<Message> {
    Task::perform(
        async move {
            transport
                .unsubscribe(FITCLOUD_NOTIFY)
                .await
                .map_err(|error| error.to_string())
        },
        Message::MonitorStopped,
    )
}

fn scan_task(transport: Arc<BtleplugTransport>, filter: ScanFilter) -> Task<Message> {
    Task::perform(
        async move {
            transport
                .scan(filter, SCAN_TIMEOUT)
                .await
                .map_err(|error| error.to_string())
        },
        Message::ScanFinished,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use openblaze_core::GattCharacteristic;
    use openblaze_core::GattProperties;
    use openblaze_core::GattService;
    use openblaze_core::L1Frame;
    use openblaze_core::MockDesktopController;
    use openblaze_core::MockTransport;
    use openblaze_core::protocol::gatt;

    fn device(id: &str, name: &str) -> DeviceInfo {
        DeviceInfo {
            id: id.to_string(),
            name: Some(name.to_string()),
            address: format!("AA:BB:CC:DD:EE:{id}"),
            rssi: Some(-40),
            is_connected: false,
        }
    }

    fn profile() -> GattProfile {
        GattProfile {
            services: vec![GattService {
                uuid: Uuid::from_u128(0x180A),
                characteristics: vec![GattCharacteristic {
                    uuid: Uuid::from_u128(0x2A29),
                    properties: GattProperties {
                        read: true,
                        ..GattProperties::default()
                    },
                    descriptors: Vec::new(),
                }],
            }],
        }
    }

    fn health_profile() -> GattProfile {
        GattProfile {
            services: vec![GattService {
                uuid: gatt::WECHAT_SPORT_SERVICE,
                characteristics: vec![GattCharacteristic {
                    uuid: gatt::WECHAT_PEDOMETER,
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
                "openblaze-gui-test-{label}-{}-{nanos}-{counter}",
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

    #[test]
    fn scan_moves_to_scanning() {
        let mut app = OpenBlaze::default();
        drop(app.update(Message::Scan));
        assert_eq!(app.status, Status::Scanning);
    }

    #[test]
    fn devices_are_listed_and_status_is_ready() {
        let mut app = OpenBlaze::default();
        drop(app.update(Message::ScanFinished(Ok(vec![device("01", "GTR 3 Pro")]))));
        assert_eq!(app.devices.len(), 1);
        assert_eq!(app.status, Status::Ready);
    }

    #[test]
    fn selection_clears_previous_profile() {
        let mut app = OpenBlaze {
            profile: Some(profile()),
            ..OpenBlaze::default()
        };
        drop(app.update(Message::SelectDevice("device-1".to_string())));
        assert_eq!(app.selected.as_deref(), Some("device-1"));
        assert!(app.profile.is_none());
    }

    #[test]
    fn successful_connection_marks_connected() {
        let mut app = OpenBlaze::default();
        drop(app.update(Message::ConnectFinished(Ok(profile()))));
        assert!(app.connected);
        assert_eq!(app.status, Status::Connected);
        assert_eq!(app.profile.as_ref().map(GattProfile::is_empty), Some(false));
    }

    #[test]
    fn failed_connection_is_reported() {
        let mut app = OpenBlaze::default();
        drop(app.update(Message::ConnectFinished(Err("timeout".to_string()))));
        assert!(!app.connected);
        assert!(matches!(app.status, Status::Error(_)));
        assert!(app.profile.is_none());
    }

    #[test]
    fn disconnect_resets_state() {
        let mut app = OpenBlaze::default();
        drop(app.update(Message::ConnectFinished(Ok(profile()))));
        drop(app.update(Message::DisconnectFinished(Ok(()))));
        assert!(!app.connected);
        assert!(app.profile.is_none());
        assert_eq!(app.status, Status::Ready);
    }

    #[test]
    fn filter_changes_are_stored() {
        let mut app = OpenBlaze::default();
        drop(app.update(Message::FilterChanged("gtr".to_string())));
        assert_eq!(app.name_filter, "gtr");
    }

    #[test]
    fn known_labels_are_available() {
        assert_eq!(
            service_label(gatt::FITCLOUD_SERVICE),
            "FitCloudPro command service"
        );
        assert_eq!(
            characteristic_label(gatt::WECHAT_PEDOMETER),
            "WeChat pedometer"
        );
        assert_eq!(
            characteristic_label(Uuid::from_u128(0x9999)),
            "unknown characteristic"
        );
    }

    #[test]
    fn successful_read_stores_value() {
        let mut app = OpenBlaze {
            connected: true,
            ..OpenBlaze::default()
        };
        drop(app.update(Message::ReadFinished {
            characteristic: gatt::WECHAT_PEDOMETER,
            result: Ok(vec![0x01, 0x10, 0x27, 0x00]),
        }));

        let read = app.reads.get(&gatt::WECHAT_PEDOMETER).expect("stored read");
        assert_eq!(read.hex, "01 10 27 00");
        assert_eq!(
            read.pedometer.map(|pedometer| pedometer.steps),
            Some(10_000)
        );
        assert!(read.error.is_none());
        assert!(
            app.log
                .last()
                .is_some_and(|entry| entry.contains("WeChat pedometer"))
        );
    }

    #[test]
    fn failed_read_is_reported() {
        let mut app = OpenBlaze {
            connected: true,
            ..OpenBlaze::default()
        };
        drop(app.update(Message::ReadFinished {
            characteristic: gatt::FITCLOUD_META,
            result: Err("not permitted".to_string()),
        }));

        let read = app.reads.get(&gatt::FITCLOUD_META).expect("stored error");
        assert_eq!(read.error.as_deref(), Some("not permitted"));
        assert!(
            app.log
                .last()
                .is_some_and(|entry| entry.contains("Read failed"))
        );
    }

    #[test]
    fn read_without_connection_is_ignored() {
        let mut app = OpenBlaze::default();
        drop(app.update(Message::ReadCharacteristic(gatt::WECHAT_PEDOMETER)));
        assert!(app.reads.is_empty());
        assert!(
            app.log
                .last()
                .is_some_and(|entry| entry.contains("connect to a device first"))
        );
    }

    #[test]
    fn reconnect_clears_reads() {
        let mut app = OpenBlaze {
            connected: true,
            ..OpenBlaze::default()
        };
        drop(app.update(Message::ReadFinished {
            characteristic: gatt::WECHAT_PEDOMETER,
            result: Ok(vec![0x01, 0x01, 0x00, 0x00]),
        }));
        assert!(!app.reads.is_empty());

        drop(app.update(Message::ConnectFinished(Ok(profile()))));
        assert!(app.reads.is_empty());
    }

    #[test]
    fn sensitive_read_is_hidden() {
        let mut app = OpenBlaze {
            connected: true,
            ..OpenBlaze::default()
        };
        drop(app.update(Message::ReadFinished {
            characteristic: gatt::REALTEK_INFO_FFD2,
            result: Ok(vec![0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]),
        }));

        let read = app
            .reads
            .get(&gatt::REALTEK_INFO_FFD2)
            .expect("stored read");
        assert!(read.sensitive);
        assert_eq!(read.hex, "hidden by policy");
        let last = app.log.last().expect("log entry");
        assert!(last.contains("sensitive value hidden"));
        assert!(!last.contains("AA BB"));
    }

    #[test]
    fn monitor_requires_connection() {
        let mut app = OpenBlaze::default();
        drop(app.update(Message::StartMonitor));
        assert!(!app.monitoring);
        assert!(
            app.log
                .last()
                .is_some_and(|entry| entry.contains("connect to a device first"))
        );
    }

    #[test]
    fn monitor_tick_decodes_split_frame() {
        let frame = L1Frame::new(0, [0x07, 0x00, 0x03, 0x00, 0x01, 0x02]);
        let encoded = frame.encode().expect("frame");
        let notifications = vec![
            Notification {
                characteristic: gatt::FITCLOUD_NOTIFY,
                value: encoded[..8].to_vec(),
            },
            Notification {
                characteristic: gatt::FITCLOUD_NOTIFY,
                value: encoded[8..].to_vec(),
            },
        ];
        let mut app = OpenBlaze {
            monitoring: true,
            ..OpenBlaze::default()
        };

        drop(app.update(Message::MonitorTick(Ok(notifications))));

        assert_eq!(app.frames.len(), 1);
        assert_eq!(
            app.frames[0].event.as_ref().map(|event| event.label()),
            Some("media control: Play/Pause".to_string())
        );
        assert!(
            app.log
                .last()
                .is_some_and(|entry| entry.contains("media control: Play/Pause"))
        );
    }

    #[test]
    fn monitor_tick_error_stops_monitoring() {
        let mut app = OpenBlaze {
            monitoring: true,
            ..OpenBlaze::default()
        };
        drop(app.update(Message::MonitorTick(Err("timeout".to_string()))));
        assert!(!app.monitoring);
        assert!(
            app.log
                .last()
                .is_some_and(|entry| entry.contains("Monitor failed"))
        );
    }

    #[test]
    fn stop_monitor_without_transport() {
        let mut app = OpenBlaze {
            monitoring: true,
            ..OpenBlaze::default()
        };
        drop(app.update(Message::StopMonitor));
        assert!(!app.monitoring);
    }

    fn app_with_mock_desktop(control: bool) -> (OpenBlaze, Arc<MockDesktopController>) {
        let controller = Arc::new(MockDesktopController::default());
        let desktop_controller: Arc<dyn DesktopController> = controller.clone();
        let app = OpenBlaze {
            monitoring: true,
            control_desktop: control,
            desktop_controller,
            ..OpenBlaze::default()
        };
        (app, controller)
    }

    fn feed_frame(app: &mut OpenBlaze, frame: L1Frame) {
        let notification = Notification {
            characteristic: gatt::FITCLOUD_NOTIFY,
            value: frame.encode().expect("frame"),
        };
        drop(app.update(Message::MonitorTick(Ok(vec![notification]))));
    }

    #[test]
    fn desktop_control_defaults_off() {
        let app = OpenBlaze::default();
        assert!(!app.control_desktop);
    }

    #[test]
    fn desktop_control_toggles() {
        let mut app = OpenBlaze::default();
        drop(app.update(Message::ToggleDesktopControl));
        assert!(app.control_desktop);
        drop(app.update(Message::ToggleDesktopControl));
        assert!(!app.control_desktop);
    }

    #[test]
    fn monitor_dispatches_media_to_mock_controller() {
        let (mut app, controller) = app_with_mock_desktop(true);
        feed_frame(
            &mut app,
            L1Frame::new(0, [0x07, 0x00, 0x03, 0x00, 0x01, 0x02]),
        );

        assert_eq!(
            controller.media_actions(),
            vec![openblaze_core::MediaAction::PlayPause]
        );
        assert_eq!(app.frames.len(), 1);
        assert!(
            app.log
                .iter()
                .any(|entry| entry.contains("media control: Play/Pause"))
        );
    }

    #[test]
    fn monitor_does_not_control_desktop_when_off() {
        let (mut app, controller) = app_with_mock_desktop(false);
        feed_frame(
            &mut app,
            L1Frame::new(0, [0x07, 0x00, 0x03, 0x00, 0x01, 0x03]),
        );

        assert!(controller.media_actions().is_empty());
        assert_eq!(app.frames.len(), 1);
    }

    #[test]
    fn duplicate_sequence_dispatches_desktop_action_once() {
        let (mut app, controller) = app_with_mock_desktop(true);
        let play_pause = L1Frame::new(0, [0x07, 0x00, 0x03, 0x00, 0x01, 0x02]);
        let next = L1Frame::new(1, [0x07, 0x00, 0x03, 0x00, 0x01, 0x03]);

        feed_frame(&mut app, play_pause.clone());
        feed_frame(&mut app, play_pause);
        feed_frame(&mut app, next);

        assert_eq!(
            controller.media_actions(),
            vec![
                openblaze_core::MediaAction::PlayPause,
                openblaze_core::MediaAction::Next
            ]
        );
        assert_eq!(app.frames.len(), 3);
        assert_eq!(app.last_data_sequence, Some(1));
        assert!(
            app.log
                .iter()
                .any(|entry| entry.contains("duplicate L1 seq=0"))
        );
    }

    #[test]
    fn connecting_resets_duplicate_sequence_tracking() {
        let (mut app, _controller) = app_with_mock_desktop(true);
        feed_frame(
            &mut app,
            L1Frame::new(0, [0x07, 0x00, 0x03, 0x00, 0x01, 0x02]),
        );
        assert_eq!(app.last_data_sequence, Some(0));

        drop(app.update(Message::ConnectFinished(Ok(profile()))));
        assert_eq!(app.last_data_sequence, None);
    }

    #[test]
    fn find_phone_sets_visible_alert() {
        let (mut app, controller) = app_with_mock_desktop(false);
        feed_frame(&mut app, L1Frame::new(1, [0x02, 0x00, 0x3C, 0x00, 0x00]));

        assert!(app.find_phone_alert);
        assert_eq!(controller.find_phone_count(), 0);
        assert!(
            app.log
                .iter()
                .any(|entry| entry.contains("Find Phone request received"))
        );
    }

    #[tokio::test]
    async fn read_health_snapshot_persists_without_device_address() {
        let temp = TempDir::new("health");
        let store = HealthStore::new(temp.join("health.jsonl"));
        let profile = health_profile();
        let device = device("01", "GTR 3 Pro");

        let first_transport = MockTransport::new(vec![device.clone()], profile.clone())
            .with_read(WECHAT_PEDOMETER, pedometer_payload(10_000, 100, 200));
        first_transport
            .connect("01".to_string())
            .await
            .expect("connect");
        let first = read_health_snapshot(&first_transport, &store, "GTR 3 Pro".to_string(), 1_000)
            .await
            .expect("first sync");

        assert_eq!(first.snapshot.steps, 10_000);
        assert_eq!(first.snapshot.distance_meters, Some(100));
        assert_eq!(first.snapshot.calories, Some(200));
        assert!(first.steps_delta.is_none());
        assert_eq!(first.count, 1);

        let second_transport = MockTransport::new(vec![device], profile)
            .with_read(WECHAT_PEDOMETER, pedometer_payload(12_000, 120, 240));
        second_transport
            .connect("01".to_string())
            .await
            .expect("connect");
        let second =
            read_health_snapshot(&second_transport, &store, "GTR 3 Pro".to_string(), 2_000)
                .await
                .expect("second sync");

        assert_eq!(second.steps_delta, Some(2_000));
        assert_eq!(second.count, 2);

        let history = std::fs::read_to_string(store.path()).expect("history");
        assert!(history.contains("GTR 3 Pro"));
        assert!(!history.contains("AA:BB:CC:DD:EE:01"));
    }

    #[test]
    fn sync_health_requires_connection() {
        let mut app = OpenBlaze::default();
        drop(app.update(Message::SyncHealth));

        assert!(!app.connected);
        assert!(
            app.log
                .last()
                .is_some_and(|entry| entry.contains("connect to a device first"))
        );
    }

    #[test]
    fn sync_health_finished_updates_display_and_log() {
        let temp = TempDir::new("health-state");
        let store = HealthStore::new(temp.join("health.jsonl"));
        let mut app = OpenBlaze {
            connected: true,
            health_store: Some(store),
            ..OpenBlaze::default()
        };
        let result = HealthSyncResult {
            snapshot: HealthSnapshot::new(
                2_000,
                "GTR 3 Pro",
                Pedometer {
                    steps: 12_000,
                    distance_meters: Some(120),
                    calories: Some(240),
                },
            ),
            steps_delta: Some(2_000),
            count: 2,
        };

        drop(app.update(Message::SyncHealthFinished(Ok(result))));

        assert_eq!(
            app.health_latest.as_ref().map(|snapshot| snapshot.steps),
            Some(12_000)
        );
        assert_eq!(app.health_snapshot_count, 2);
        assert!(app.health_label().contains("12000 steps"));
        assert!(app.health_label().contains("snapshots: 2"));
        let last = app.log.last().expect("log entry");
        assert!(last.contains("Health snapshot saved"));
        assert!(last.contains("delta=+2000"));
    }

    #[test]
    fn sync_health_failure_is_logged() {
        let mut app = OpenBlaze::default();
        drop(app.update(Message::SyncHealthFinished(Err("read failed".to_string()))));

        assert!(
            app.log
                .last()
                .is_some_and(|entry| entry.contains("Health sync failed: read failed"))
        );
    }

    #[test]
    fn health_label_reports_storage_errors() {
        let app = OpenBlaze {
            health_store: None,
            health_store_error: Some("no data directory".to_string()),
            ..OpenBlaze::default()
        };

        assert!(app.health_label().contains("storage unavailable"));
        assert!(app.health_label().contains("no data directory"));
    }

    #[test]
    fn log_is_bounded() {
        let mut app = OpenBlaze::default();
        for index in 0..(MAX_LOG_ENTRIES + 10) {
            app.log(index.to_string());
        }
        assert_eq!(app.log.len(), MAX_LOG_ENTRIES);
        assert_eq!(app.log.last().map(String::as_str), Some("209"));
    }
}
