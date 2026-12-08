//! Command-line interface for OpenBlaze.

use std::path::PathBuf;

use clap::{ArgGroup, Args, Parser, Subcommand, ValueEnum};

/// Default notification characteristic used by `monitor` and `write --listen`.
pub const DEFAULT_NOTIFY_CHARACTERISTIC: &str = "0000ff03-0000-1000-8000-00805f9b34fb";
/// Default write characteristic.
pub const DEFAULT_WRITE_CHARACTERISTIC: &str = "0000ff02-0000-1000-8000-00805f9b34fb";

/// BLE tools for FitCloudPro smartwatches.
#[derive(Debug, Parser)]
#[command(name = "openblaze", version, about)]
pub struct Cli {
    /// Command to run.
    #[command(subcommand)]
    pub command: Command,
}

/// Available commands.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// Discover nearby BLE peripherals.
    Scan(ScanArgs),
    /// Connect to a device and print its GATT profile.
    Inspect(InspectArgs),
    /// Read one characteristic or every readable characteristic.
    Read(ReadArgs),
    /// Subscribe to notifications and print packets in hex.
    Monitor(MonitorArgs),
    /// Write hex bytes, refusing OTA and DFU characteristics by default.
    Write(WriteArgs),
    /// Send a FitCloudPro L1/L2 frame and optionally capture responses.
    SendFrame(SendFrameArgs),
    /// Read the pedometer, save a health snapshot, and print the step delta.
    SyncHealth(SyncHealthArgs),
    /// Summarize the local health history.
    HealthSummary(HealthSummaryArgs),
    /// Export the local health history as CSV or JSON.
    ExportHealth(ExportHealthArgs),
}

/// Options for `scan`.
#[derive(Debug, Args)]
pub struct ScanArgs {
    /// Match part of the device name, case-insensitive.
    #[arg(long, value_name = "TEXT")]
    pub name: Option<String>,

    /// Match part of the device address, case-insensitive.
    #[arg(long, value_name = "TEXT")]
    pub address: Option<String>,

    /// Hide devices weaker than this signal strength.
    #[arg(long, value_name = "DBM", allow_hyphen_values = true)]
    pub min_rssi: Option<i16>,

    /// Scan duration in seconds.
    #[arg(long, value_name = "SECONDS", default_value_t = 3, value_parser = clap::value_parser!(u64).range(1..=120))]
    pub timeout: u64,

    /// Print the result as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Options for `inspect`.
#[derive(Debug, Args)]
#[command(group = ArgGroup::new("target").required(true).args(["address", "name"]))]
pub struct InspectArgs {
    /// Device address, or part of it.
    #[arg(long, value_name = "ADDRESS")]
    pub address: Option<String>,

    /// Part of the device name, case-insensitive.
    #[arg(long, value_name = "TEXT")]
    pub name: Option<String>,

    /// Hide devices weaker than this signal strength during discovery.
    #[arg(long, value_name = "DBM", allow_hyphen_values = true)]
    pub min_rssi: Option<i16>,

    /// Discovery duration in seconds.
    #[arg(long, value_name = "SECONDS", default_value_t = 5, value_parser = clap::value_parser!(u64).range(1..=120))]
    pub timeout: u64,

    /// Print the result as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Connection target shared by the read, monitor, and write commands.
#[derive(Debug, Args)]
#[command(group = ArgGroup::new("target").required(true).args(["address", "name"]))]
pub struct TargetArgs {
    /// Device address, or part of it.
    #[arg(long, value_name = "ADDRESS")]
    pub address: Option<String>,

    /// Part of the device name, case-insensitive.
    #[arg(long, value_name = "TEXT")]
    pub name: Option<String>,

    /// Hide devices weaker than this signal strength during discovery.
    #[arg(long, value_name = "DBM", allow_hyphen_values = true)]
    pub min_rssi: Option<i16>,

    /// Discovery duration in seconds.
    #[arg(long, value_name = "SECONDS", default_value_t = 5, value_parser = clap::value_parser!(u64).range(1..=120))]
    pub timeout: u64,
}

/// Options for `read`.
#[derive(Debug, Args)]
#[command(group = ArgGroup::new("source").required(true).args(["characteristic", "all_readable"]))]
pub struct ReadArgs {
    /// Connection target.
    #[command(flatten)]
    pub target: TargetArgs,

    /// Characteristic UUID to read.
    #[arg(long, value_name = "UUID")]
    pub characteristic: Option<String>,

    /// Read every characteristic with the read property.
    #[arg(long)]
    pub all_readable: bool,

    /// Include sensitive characteristic values such as device addresses.
    #[arg(long)]
    pub include_sensitive: bool,

    /// Print the result as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Options for `monitor`.
#[derive(Debug, Args)]
pub struct MonitorArgs {
    /// Connection target.
    #[command(flatten)]
    pub target: TargetArgs,

    /// Characteristic UUID to subscribe to.
    #[arg(long, value_name = "UUID", default_value = DEFAULT_NOTIFY_CHARACTERISTIC)]
    pub characteristic: String,

    /// How long to listen, in seconds.
    #[arg(long, value_name = "SECONDS", default_value_t = 10, value_parser = clap::value_parser!(u64).range(1..=3600))]
    pub duration: u64,

    /// Send an L1 ACK for each decoded data frame; automatic with `--control-desktop`.
    #[arg(long)]
    pub ack: bool,

    /// Dispatch media and find-phone events to the desktop and acknowledge data frames.
    #[arg(long)]
    pub control_desktop: bool,

    /// Print the result as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Options for `write`.
#[derive(Debug, Args)]
pub struct WriteArgs {
    /// Connection target.
    #[command(flatten)]
    pub target: TargetArgs,

    /// Bytes to write, as hexadecimal.
    #[arg(long, value_name = "HEX")]
    pub data: String,

    /// Characteristic UUID to write.
    #[arg(long, value_name = "UUID", default_value = DEFAULT_WRITE_CHARACTERISTIC)]
    pub characteristic: String,

    /// Force a write without response.
    #[arg(long)]
    pub without_response: bool,

    /// Subscribe to the notify channel and listen after writing, in seconds.
    #[arg(long, value_name = "SECONDS", value_parser = clap::value_parser!(u64).range(1..=120))]
    pub listen: Option<u64>,

    /// Allow writing to OTA and DFU characteristics.
    #[arg(long)]
    pub allow_unsafe: bool,

    /// Print the result as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Options for `sync-health`.
#[derive(Debug, Args)]
pub struct SyncHealthArgs {
    /// Connection target.
    #[command(flatten)]
    pub target: TargetArgs,

    /// Path to the health history file. Defaults to the platform data directory.
    #[arg(long, value_name = "PATH")]
    pub store: Option<PathBuf>,

    /// Print the result as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Options for `health-summary`.
#[derive(Debug, Args)]
pub struct HealthSummaryArgs {
    /// Path to the health history file. Defaults to the platform data directory.
    #[arg(long, value_name = "PATH")]
    pub store: Option<PathBuf>,

    /// Print the result as JSON.
    #[arg(long)]
    pub json: bool,
}

/// Export format for `export-health`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, ValueEnum)]
pub enum ExportFormat {
    /// Comma-separated values.
    #[default]
    Csv,
    /// Pretty-printed JSON array.
    Json,
}

/// Options for `export-health`.
#[derive(Debug, Args)]
pub struct ExportHealthArgs {
    /// Path to the health history file. Defaults to the platform data directory.
    #[arg(long, value_name = "PATH")]
    pub store: Option<PathBuf>,

    /// Export format.
    #[arg(long, value_name = "FORMAT", value_enum, default_value = "csv")]
    pub format: ExportFormat,

    /// Write to this file instead of stdout.
    #[arg(long, value_name = "PATH")]
    pub output: Option<PathBuf>,
}

/// Options for `send-frame`.
#[derive(Debug, Args)]
pub struct SendFrameArgs {
    /// Connection target.
    #[command(flatten)]
    pub target: TargetArgs,

    /// L2 command byte as hexadecimal.
    #[arg(long, value_name = "HEX")]
    pub cmd: String,

    /// L2 entry key as hexadecimal.
    #[arg(long, value_name = "HEX")]
    pub key: String,

    /// L2 entry value as hexadecimal. Defaults to empty.
    #[arg(long, value_name = "HEX")]
    pub value: Option<String>,

    /// Listen for responses after sending, in seconds.
    #[arg(long, value_name = "SECONDS", value_parser = clap::value_parser!(u64).range(1..=120))]
    pub listen: Option<u64>,

    /// Send an L1 ACK for each decoded response frame.
    #[arg(long)]
    pub ack: bool,

    /// Print the result as JSON.
    #[arg(long)]
    pub json: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use openblaze_core::protocol::gatt;

    #[test]
    fn scan_defaults() {
        let cli = Cli::try_parse_from(["openblaze", "scan"]).expect("scan should parse");
        let Command::Scan(args) = cli.command else {
            panic!("expected scan command");
        };
        assert_eq!(args.timeout, 3);
        assert_eq!(args.min_rssi, None);
        assert!(!args.json);
    }

    #[test]
    fn scan_accepts_filters_and_json() {
        let cli = Cli::try_parse_from([
            "openblaze",
            "scan",
            "--name",
            "gtr",
            "--address",
            "AA:BB",
            "--min-rssi",
            "-70",
            "--timeout",
            "10",
            "--json",
        ])
        .expect("scan should parse");
        let Command::Scan(args) = cli.command else {
            panic!("expected scan command");
        };
        assert_eq!(args.name.as_deref(), Some("gtr"));
        assert_eq!(args.address.as_deref(), Some("AA:BB"));
        assert_eq!(args.min_rssi, Some(-70));
        assert_eq!(args.timeout, 10);
        assert!(args.json);
    }

    #[test]
    fn scan_rejects_zero_timeout() {
        assert!(Cli::try_parse_from(["openblaze", "scan", "--timeout", "0"]).is_err());
    }

    #[test]
    fn inspect_requires_a_target() {
        assert!(Cli::try_parse_from(["openblaze", "inspect"]).is_err());
    }

    #[test]
    fn inspect_rejects_two_targets() {
        let result = Cli::try_parse_from([
            "openblaze",
            "inspect",
            "--address",
            "AA:BB",
            "--name",
            "GTR",
        ]);
        assert!(result.is_err());
    }

    #[test]
    fn inspect_accepts_address() {
        let cli = Cli::try_parse_from([
            "openblaze",
            "inspect",
            "--address",
            "AA:BB:CC:DD:EE:FF",
            "--json",
        ])
        .expect("inspect should parse");
        let Command::Inspect(args) = cli.command else {
            panic!("expected inspect command");
        };
        assert_eq!(args.address.as_deref(), Some("AA:BB:CC:DD:EE:FF"));
        assert!(args.name.is_none());
        assert!(args.json);
    }

    #[test]
    fn inspect_accepts_name() {
        let cli = Cli::try_parse_from(["openblaze", "inspect", "--name", "gtr"])
            .expect("inspect should parse");
        let Command::Inspect(args) = cli.command else {
            panic!("expected inspect command");
        };
        assert_eq!(args.name.as_deref(), Some("gtr"));
    }

    #[test]
    fn read_accepts_one_characteristic() {
        let cli = Cli::try_parse_from([
            "openblaze",
            "read",
            "--name",
            "gtr",
            "--characteristic",
            "0000fea1-0000-1000-8000-00805f9b34fb",
        ])
        .expect("read should parse");
        let Command::Read(args) = cli.command else {
            panic!("expected read command");
        };
        assert_eq!(args.target.name.as_deref(), Some("gtr"));
        assert_eq!(
            args.characteristic.as_deref(),
            Some("0000fea1-0000-1000-8000-00805f9b34fb")
        );
        assert!(!args.all_readable);
        assert!(!args.include_sensitive);
        assert!(!args.json);
    }

    #[test]
    fn read_accepts_all_readable() {
        let cli = Cli::try_parse_from(["openblaze", "read", "--name", "gtr", "--all-readable"])
            .expect("read should parse");
        let Command::Read(args) = cli.command else {
            panic!("expected read command");
        };
        assert!(args.all_readable);
    }

    #[test]
    fn read_requires_a_source() {
        assert!(Cli::try_parse_from(["openblaze", "read", "--name", "gtr"]).is_err());
    }

    #[test]
    fn read_rejects_two_sources() {
        assert!(
            Cli::try_parse_from([
                "openblaze",
                "read",
                "--name",
                "gtr",
                "--all-readable",
                "--characteristic",
                "0000fea1-0000-1000-8000-00805f9b34fb",
            ])
            .is_err()
        );
    }

    #[test]
    fn read_requires_a_target() {
        assert!(
            Cli::try_parse_from([
                "openblaze",
                "read",
                "--all-readable",
                "--characteristic",
                "0000fea1-0000-1000-8000-00805f9b34fb",
            ])
            .is_err()
        );
    }

    #[test]
    fn monitor_defaults() {
        let cli = Cli::try_parse_from(["openblaze", "monitor", "--name", "gtr"])
            .expect("monitor should parse");
        let Command::Monitor(args) = cli.command else {
            panic!("expected monitor command");
        };
        assert_eq!(args.characteristic, DEFAULT_NOTIFY_CHARACTERISTIC);
        assert_eq!(args.duration, 10);
        assert!(!args.ack);
        assert!(!args.control_desktop);
        assert!(!args.json);
    }

    #[test]
    fn monitor_rejects_zero_duration() {
        assert!(
            Cli::try_parse_from(["openblaze", "monitor", "--name", "gtr", "--duration", "0"])
                .is_err()
        );
    }

    #[test]
    fn monitor_accepts_control_desktop() {
        let cli =
            Cli::try_parse_from(["openblaze", "monitor", "--name", "gtr", "--control-desktop"])
                .expect("monitor should parse");
        let Command::Monitor(args) = cli.command else {
            panic!("expected monitor command");
        };
        assert!(args.control_desktop);
    }

    #[test]
    fn write_accepts_data_and_flags() {
        let cli = Cli::try_parse_from([
            "openblaze",
            "write",
            "--name",
            "gtr",
            "--data",
            "AABB",
            "--without-response",
            "--listen",
            "3",
            "--allow-unsafe",
            "--json",
        ])
        .expect("write should parse");
        let Command::Write(args) = cli.command else {
            panic!("expected write command");
        };
        assert_eq!(args.data, "AABB");
        assert_eq!(args.characteristic, DEFAULT_WRITE_CHARACTERISTIC);
        assert!(args.without_response);
        assert_eq!(args.listen, Some(3));
        assert!(args.allow_unsafe);
        assert!(args.json);
    }

    #[test]
    fn write_requires_data() {
        assert!(Cli::try_parse_from(["openblaze", "write", "--name", "gtr"]).is_err());
    }

    #[test]
    fn write_requires_a_target() {
        assert!(Cli::try_parse_from(["openblaze", "write", "--data", "AABB"]).is_err());
    }

    #[test]
    fn send_frame_accepts_options() {
        let cli = Cli::try_parse_from([
            "openblaze",
            "send-frame",
            "--name",
            "gtr",
            "--cmd",
            "07",
            "--key",
            "03",
            "--value",
            "02",
            "--listen",
            "3",
            "--ack",
            "--json",
        ])
        .expect("send-frame should parse");
        let Command::SendFrame(args) = cli.command else {
            panic!("expected send-frame command");
        };
        assert_eq!(args.cmd, "07");
        assert_eq!(args.key, "03");
        assert_eq!(args.value.as_deref(), Some("02"));
        assert_eq!(args.listen, Some(3));
        assert!(args.ack);
        assert!(args.json);
    }

    #[test]
    fn send_frame_requires_cmd_and_key() {
        assert!(
            Cli::try_parse_from(["openblaze", "send-frame", "--name", "gtr", "--key", "03"])
                .is_err()
        );
        assert!(
            Cli::try_parse_from(["openblaze", "send-frame", "--name", "gtr", "--cmd", "07"])
                .is_err()
        );
    }

    #[test]
    fn read_accepts_include_sensitive() {
        let cli = Cli::try_parse_from([
            "openblaze",
            "read",
            "--name",
            "gtr",
            "--all-readable",
            "--include-sensitive",
        ])
        .expect("read should parse");
        let Command::Read(args) = cli.command else {
            panic!("expected read command");
        };
        assert!(args.include_sensitive);
    }

    #[test]
    fn default_uuids_match_the_gatt_registry() {
        assert_eq!(
            DEFAULT_NOTIFY_CHARACTERISTIC,
            gatt::FITCLOUD_NOTIFY.to_string()
        );
        assert_eq!(
            DEFAULT_WRITE_CHARACTERISTIC,
            gatt::FITCLOUD_WRITE.to_string()
        );
    }

    #[test]
    fn sync_health_accepts_target_store_and_json() {
        let cli = Cli::try_parse_from([
            "openblaze",
            "sync-health",
            "--name",
            "gtr",
            "--store",
            "health.jsonl",
            "--timeout",
            "7",
            "--json",
        ])
        .expect("sync-health should parse");
        let Command::SyncHealth(args) = cli.command else {
            panic!("expected sync-health command");
        };
        assert_eq!(args.target.name.as_deref(), Some("gtr"));
        assert_eq!(args.store, Some(PathBuf::from("health.jsonl")));
        assert_eq!(args.target.timeout, 7);
        assert!(args.json);
    }

    #[test]
    fn sync_health_requires_a_target() {
        assert!(Cli::try_parse_from(["openblaze", "sync-health", "--json"]).is_err());
    }

    #[test]
    fn health_summary_defaults() {
        let cli = Cli::try_parse_from(["openblaze", "health-summary"])
            .expect("health-summary should parse");
        let Command::HealthSummary(args) = cli.command else {
            panic!("expected health-summary command");
        };
        assert!(args.store.is_none());
        assert!(!args.json);
    }

    #[test]
    fn export_health_defaults_to_csv() {
        let cli = Cli::try_parse_from(["openblaze", "export-health"])
            .expect("export-health should parse");
        let Command::ExportHealth(args) = cli.command else {
            panic!("expected export-health command");
        };
        assert_eq!(args.format, ExportFormat::Csv);
        assert!(args.output.is_none());
    }

    #[test]
    fn export_health_accepts_json_and_output() {
        let cli = Cli::try_parse_from([
            "openblaze",
            "export-health",
            "--format",
            "json",
            "--output",
            "health-export.json",
        ])
        .expect("export-health should parse");
        let Command::ExportHealth(args) = cli.command else {
            panic!("expected export-health command");
        };
        assert_eq!(args.format, ExportFormat::Json);
        assert_eq!(args.output, Some(PathBuf::from("health-export.json")));
    }

    #[test]
    fn export_health_rejects_unknown_format() {
        assert!(Cli::try_parse_from(["openblaze", "export-health", "--format", "xml"]).is_err());
    }
}
