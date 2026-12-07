//! Command-line interface for OpenBlaze.

use clap::{ArgGroup, Args, Parser, Subcommand};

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

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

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
}
