//! Desktop application state, messages, and views.

use std::sync::Arc;
use std::time::Duration;

use iced::widget::{Column, button, column, container, row, scrollable, text, text_input};
use iced::{Element, Length, Task};
use openblaze_core::{BleTransport, BtleplugTransport, DeviceInfo, GattProfile, ScanFilter};

/// Scan duration used by the application.
const SCAN_TIMEOUT: Duration = Duration::from_secs(3);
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
#[derive(Debug, Default)]
pub struct OpenBlaze {
    transport: Option<Arc<BtleplugTransport>>,
    devices: Vec<DeviceInfo>,
    selected: Option<String>,
    profile: Option<GattProfile>,
    status: Status,
    connected: bool,
    log: Vec<String>,
    name_filter: String,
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
    /// The name filter changed.
    FilterChanged(String),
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
                self.status = Status::Ready;
                self.log("Disconnected.");
                Task::none()
            }
            Message::DisconnectFinished(Err(error)) => {
                self.status = Status::Error(error.clone());
                self.log(format!("Disconnect failed: {error}"));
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
                profile = profile.push(text(format!("Service {}", service.uuid)).size(16));
                for characteristic in &service.characteristics {
                    profile = profile.push(text(format!(
                        "  {}  [{}]",
                        characteristic.uuid,
                        characteristic.properties.summary()
                    )));
                    for descriptor in &characteristic.descriptors {
                        profile = profile.push(text(format!("    descriptor {}", descriptor.uuid)));
                    }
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

        let connect = button("Connect").on_press_maybe(
            (!busy && !self.connected && self.selected.is_some()).then_some(Message::Connect),
        );
        let disconnect = button("Disconnect")
            .on_press_maybe((!busy && self.connected).then_some(Message::Disconnect));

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
                text(format!("Selected: {selected}")),
                scrollable(profile).height(Length::Fixed(300.0)),
                text("Event log").size(18),
                scrollable(log).height(Length::Fixed(160.0)),
            ]
            .spacing(10),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(12);

        row![left, right].spacing(10).padding(10).into()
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
    use openblaze_core::{GattCharacteristic, GattProperties, GattService};
    use uuid::Uuid;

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
    fn log_is_bounded() {
        let mut app = OpenBlaze::default();
        for index in 0..(MAX_LOG_ENTRIES + 10) {
            app.log(index.to_string());
        }
        assert_eq!(app.log.len(), MAX_LOG_ENTRIES);
        assert_eq!(app.log.last().map(String::as_str), Some("209"));
    }
}
