<h1 align="center">OpenBlaze</h1>

<p align="center">
  Open-source desktop tools for Zeblaze and FitCloudPro smartwatches, written in Rust.
</p>

<p align="center">
  <a href="https://github.com/Leandro-74/OpenBlaze">English</a> | <a href="README.pt-BR.md">Português</a>
</p>

> ⚠️ OpenBlaze is unofficial and experimental. It is not affiliated with Zeblaze or Topstep. Use it at your own risk.

## About

OpenBlaze is a desktop client for BLE smartwatches that use the FitCloudPro ecosystem, with the Zeblaze GTR 3 Pro as the reference device. It exists because the official app is mobile-only and closed. The project studies the protocol in the open and builds tools to inspect the watch, starting with BLE discovery and a complete GATT dump.

The code is a Rust workspace with a hardware-independent core library, a command-line tool, and a desktop application. The protocol layer is tested without Bluetooth hardware.

## Features

- Scan nearby BLE peripherals and filter by name, address, or signal strength.
- Connect to a watch and dump every GATT service, characteristic, property, and descriptor.
- Read characteristics, preview values as hex and UTF-8, and decode WeChat pedometer data.
- Monitor notifications in hex for a fixed duration.
- Write guarded hex payloads, with protection against accidental OTA and DFU writes.
- Export results as JSON.
- Frame FitCloudPro messages with a pure protocol layer covered by unit tests.
- Explore devices in a desktop application built with `iced`, with known GATT names and buttons to read readable characteristics.

## Requirements

- Rust 1.89 or higher, with Cargo.
- Windows 10 or 11, or a Linux distribution with BlueZ.
- A Bluetooth Low Energy adapter.

### Note for Linux

`btleplug` uses BlueZ through D-Bus on Linux. Install the development headers before building.

```bash
# Arch Linux
sudo pacman -S --needed base-devel pkg-config dbus

# Debian and Ubuntu
sudo apt install build-essential pkg-config libdbus-1-dev
```

## Installation

```bash
git clone https://github.com/Leandro-74/OpenBlaze.git
cd OpenBlaze
cargo build --release
```

## Usage

List nearby BLE devices:

```bash
cargo run -p openblaze-cli -- scan
```

Inspect the GATT profile of a device:

```bash
cargo run -p openblaze-cli -- inspect --address AA:BB:CC:DD:EE:FF
```

Filter a scan and print JSON:

```bash
cargo run -p openblaze-cli -- scan --name gtr --min-rssi -70
cargo run -p openblaze-cli -- scan --json
```

Read a characteristic:

```bash
cargo run -p openblaze-cli -- read --name "GTR 3 Pro" --characteristic 0000fea1-0000-1000-8000-00805f9b34fb
```

Read every characteristic that supports reading:

```bash
cargo run -p openblaze-cli -- read --name "GTR 3 Pro" --all-readable
```

Monitor notifications for ten seconds:

```bash
cargo run -p openblaze-cli -- monitor --name "GTR 3 Pro" --duration 10
```

Write hexadecimal bytes:

```bash
cargo run -p openblaze-cli -- write --name "GTR 3 Pro" --data 010203
```

Start the desktop application:

```bash
cargo run -p openblaze-gui
```

### First run

1. Press `Scan` and wait for nearby BLE devices.
2. Select your watch in the list.
3. Press `Connect` to load its GATT profile.

### Options

- **scan**: discovers BLE peripherals. Use `--name` to match part of a name, `--address` to match part of an address, and `--min-rssi` to hide weak signals.
- **inspect**: connects to one device and prints its GATT profile. Select the device with `--address` or `--name`.
- **read**: reads one characteristic with `--characteristic`, or every readable characteristic with `--all-readable`. Prints hex, a printable UTF-8 preview, and decoded pedometer steps for `0xFEA1`.
- **monitor**: subscribes to a characteristic, by default `0000ff03-0000-1000-8000-00805f9b34fb`, and prints packets in hex for `--duration` seconds.
- **write**: writes `--data` as hex to a characteristic, by default `0000ff02-0000-1000-8000-00805f9b34fb`. Use `--without-response` to force a write without response, and `--listen` to capture responses. The command refuses OTA and DFU characteristics unless `--allow-unsafe` is set.
- **--json**: prints the result as JSON instead of text.
- **--timeout**: sets the discovery duration in seconds.
- **OPENBLAZE_LOG**: sets the log filter, for example `OPENBLAZE_LOG=debug`.
- **Desktop application**: scans, connects, shows known GATT names, and reads readable characteristics.

## Project structure

```text
OpenBlaze/
├── crates/
│   ├── openblaze-core/   # models, protocol framing, transport trait
│   ├── openblaze-cli/    # scan, inspect, read, monitor, and write commands
│   └── openblaze-gui/    # desktop application
├── docs/                 # architecture, protocol notes, status
├── AGENTS.md             # project conventions
└── README.md
```

## How it works

`openblaze-core` owns the device models, the FitCloudPro frame codec, and the `BleTransport` trait. The trait hides the platform BLE stack, so tests use a deterministic mock. `openblaze-core` also ships the `btleplug` implementation behind the `ble` feature. `openblaze-cli` and `openblaze-gui` consume the same API, so scanning and inspection behave the same in both.

The GATT dump is the base for protocol work. It shows which services the watch exposes, which characteristics accept writes, and which send notifications.

## Troubleshooting

- **No Bluetooth adapter found**: check that Bluetooth is enabled and that the adapter supports BLE. On Linux, confirm that `bluetooth.service` is running.
- **Build fails on Linux with a D-Bus error**: install the development headers listed in the requirements.
- **The watch does not appear**: bring it close to the computer, wake the screen, and scan again.

## Contributing

Found a bug or have an idea? Open an [issue](https://github.com/Leandro-74/OpenBlaze/issues) or send a pull request. GATT dumps from other FitCloudPro models are welcome.

## License

This project is licensed under the MIT license. See the [LICENSE](LICENSE) file for details.
