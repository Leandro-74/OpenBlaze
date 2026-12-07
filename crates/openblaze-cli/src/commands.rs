//! Command execution.

use std::time::Duration;

use openblaze_core::{BleTransport, BtleplugTransport, DeviceInfo, Error, Result, ScanFilter};

use crate::cli::{Command, InspectArgs, ScanArgs};

/// Runs a parsed command.
pub async fn run(command: Command) -> Result<()> {
    match command {
        Command::Scan(args) => scan(args).await,
        Command::Inspect(args) => inspect(args).await,
    }
}

async fn scan(args: ScanArgs) -> Result<()> {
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
    let filter = ScanFilter {
        name_contains: args.name.clone(),
        address_contains: args.address.clone(),
        min_rssi: args.min_rssi,
    };
    let devices = transport
        .scan(filter, Duration::from_secs(args.timeout))
        .await?;
    let device = select_device(devices, &args)?;

    transport.connect(device.id.clone()).await?;
    let profile = transport.gatt_profile().await;
    let disconnect = transport.disconnect().await;
    let profile = profile?;
    disconnect?;

    if args.json {
        crate::output::profile_json(&device, &profile)
    } else {
        crate::output::profile_text(&device, &profile);
        Ok(())
    }
}

fn select_device(devices: Vec<DeviceInfo>, args: &InspectArgs) -> Result<DeviceInfo> {
    let matches: Vec<DeviceInfo> = if let Some(address) = &args.address {
        let wanted = address.to_lowercase();
        devices
            .into_iter()
            .filter(|device| device.address.to_lowercase().contains(&wanted))
            .collect()
    } else if let Some(name) = &args.name {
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
        return Err(Error::Protocol("inspect requires a target".to_string()));
    };

    let target = args
        .address
        .as_deref()
        .or(args.name.as_deref())
        .unwrap_or_default();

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

    fn device(name: &str, address: &str) -> DeviceInfo {
        DeviceInfo {
            id: format!("id-{address}"),
            name: Some(name.to_string()),
            address: address.to_string(),
            rssi: Some(-40),
            is_connected: false,
        }
    }

    fn args(address: Option<&str>, name: Option<&str>) -> InspectArgs {
        InspectArgs {
            address: address.map(str::to_string),
            name: name.map(str::to_string),
            min_rssi: None,
            timeout: 5,
            json: false,
        }
    }

    #[test]
    fn selects_unique_address() {
        let devices = vec![device("GTR 3 Pro", "AA:BB:CC:DD:EE:FF")];
        let selected = select_device(devices, &args(Some("aa:bb"), None)).expect("one match");
        assert_eq!(selected.address, "AA:BB:CC:DD:EE:FF");
    }

    #[test]
    fn selects_by_name() {
        let devices = vec![
            device("Other Watch", "11:22:33:44:55:66"),
            device("Zeblaze GTR 3 Pro", "AA:BB:CC:DD:EE:FF"),
        ];
        let selected = select_device(devices, &args(None, Some("gtr"))).expect("one match");
        assert_eq!(selected.address, "AA:BB:CC:DD:EE:FF");
    }

    #[test]
    fn reports_missing_device() {
        let devices = vec![device("Other Watch", "11:22:33:44:55:66")];
        let error = select_device(devices, &args(Some("AA:BB"), None)).expect_err("no match");
        assert!(matches!(error, Error::DeviceNotFound(_)));
    }

    #[test]
    fn rejects_ambiguous_target() {
        let devices = vec![
            device("GTR 3 Pro", "AA:BB:CC:DD:EE:01"),
            device("GTR 3 Pro", "AA:BB:CC:DD:EE:02"),
        ];
        let error = select_device(devices, &args(None, Some("gtr"))).expect_err("two matches");
        assert!(matches!(error, Error::Protocol(_)));
    }
}
