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
- Monitor notifications live, reassemble FitCloudPro L1/L2 frames, acknowledge data frames, decode named watch events, and optionally control desktop media.
- Save pedometer snapshots to a local health history, summarize step trends, and export CSV or JSON.
- Send FitCloudPro frames with CRC-16/ARC and optionally capture responses.
- Write guarded hex payloads, with protection against accidental OTA and DFU writes.
- Export results as JSON.
- Frame FitCloudPro messages with a pure protocol layer covered by unit tests.
- Monitor notifications live in the desktop application, acknowledge FitCloudPro data frames, ignore retransmitted events, and show watch events.
- Sync the watch pedometer from the desktop application and keep a local health history.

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

Desktop control uses optional utilities when they are installed:

- `playerctl` for play/pause, next, and previous.
- `wpctl` from WirePlumber, or `pactl` from PulseAudio, for volume.
- `notify-send` from libnotify for find-phone alerts.

Install them with your distribution package manager. On Arch Linux, the corresponding packages are `playerctl`, `wireplumber`, `pulseaudio` for `pactl`, and `libnotify`.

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

Sensitive characteristic values are skipped by default. Include them explicitly:

```bash
cargo run -p openblaze-cli -- read --name "GTR 3 Pro" --all-readable --include-sensitive
```

Monitor notifications for ten seconds:

```bash
cargo run -p openblaze-cli -- monitor --name "GTR 3 Pro" --duration 10
```

Monitor, decode frames, and acknowledge them:

```bash
cargo run -p openblaze-cli -- monitor --name "GTR 3 Pro" --duration 10 --ack
```

Monitor and control desktop media from watch events:

```bash
cargo run -p openblaze-cli -- monitor --name "GTR 3 Pro" --duration 30 --control-desktop
```

`--control-desktop` acknowledges data frames automatically so the watch does not retransmit them. A retransmitted sequence number is still acknowledged but does not repeat the desktop action.

Save a pedometer snapshot and print the step delta:

```bash
cargo run -p openblaze-cli -- sync-health --name "GTR 3 Pro"
```

Summarize the local history:

```bash
cargo run -p openblaze-cli -- health-summary
```

Export the history as CSV or JSON:

```bash
cargo run -p openblaze-cli -- export-health --format csv --output health.csv
cargo run -p openblaze-cli -- export-health --format json
```

The health history is stored as JSON Lines. By default it lives in the platform data directory; set `OPENBLAZE_DATA_DIR` or pass `--store <PATH>` to use another file. Snapshots store the watch name, never its address.

Send a FitCloudPro frame and capture responses:

```bash
cargo run -p openblaze-cli -- send-frame --name "GTR 3 Pro" --cmd 07 --key 03 --value 02 --listen 3
```

Write hexadecimal bytes:

```bash
cargo run -p openblaze-cli -- write --name "GTR 3 Pro" --data 010203
```

Start the desktop application:

```bash
cargo run -p openblaze-gui
```

Connect to the watch and press `Sync Health` to read the pedometer, save a snapshot, and show the current steps, distance, calories, and saved snapshot count. The desktop application uses the same health history path as the CLI; set `OPENBLAZE_DATA_DIR` before starting it to override the default.

### First run

1. Press `Scan` and wait for nearby BLE devices.
2. Select your watch in the list.
3. Press `Connect` to load its GATT profile.

### Options

- **scan**: discovers BLE peripherals. Use `--name` to match part of a name, `--address` to match part of an address, and `--min-rssi` to hide weak signals.
- **inspect**: connects to one device and prints its GATT profile. Select the device with `--address` or `--name`.
- **read**: reads one characteristic with `--characteristic`, or every readable characteristic with `--all-readable`. Prints hex, a printable UTF-8 preview, and decoded pedometer steps for `0xFEA1`. Sensitive values (`0xFFD2`, `0xFEC9`) are skipped in an all-readable pass unless `--include-sensitive` is set.
- **monitor**: subscribes to a characteristic, by default `0000ff03-0000-1000-8000-00805f9b34fb`, and processes notifications live. It prints raw packets, decoded FitCloudPro L1/L2 frames, and watch events for `--duration` seconds. Use `--ack` to acknowledge decoded data frames and `--control-desktop` to apply media and find-phone events to the desktop. `--control-desktop` also acknowledges automatically, and repeated sequence numbers are acknowledged without repeating the desktop action.
- **sync-health**: connects to a watch, reads the `0xFEA1` pedometer, saves a snapshot with the current Unix timestamp, and prints the reading and step delta. Use `--store` to choose the history file and `--json` for JSON output.
- **health-summary**: shows the snapshot count, latest and previous readings, step delta, and peak steps from the local history. Use `--store` and `--json` to choose the file and output format.
- **export-health**: exports the history as CSV or JSON with `--format`, to stdout or to the `--output` path. Use `--store` to choose the history file.
- **send-frame**: builds a FitCloudPro L2 packet from `--cmd`, `--key`, and `--value`, wraps it in an L1 frame with CRC-16/ARC, and writes it to the command channel. Use `--listen` to capture responses and `--ack` to acknowledge them.
- **write**: writes `--data` as hex to a characteristic, by default `0000ff02-0000-1000-8000-00805f9b34fb`. Use `--without-response` to force a write without response, and `--listen` to capture responses. The command refuses OTA and DFU characteristics unless `--allow-unsafe` is set.
- **--json**: prints the result as JSON instead of text.
- **--timeout**: sets the discovery duration in seconds.
- **--include-sensitive**: includes device-address values in an all-readable pass.
- **--control-desktop**: applies media and find-phone watch events to the desktop during `monitor`.
- **--store**: sets the health history file for `sync-health`, `health-summary`, and `export-health`.
- **OPENBLAZE_DATA_DIR**: sets the directory used for the default `health.jsonl` path.
- **OPENBLAZE_LOG**: sets the log filter, for example `OPENBLAZE_LOG=debug`.
- **Desktop application**: scans, connects, shows known GATT names and named media events, hides sensitive values, monitors decoded FitCloudPro frames, acknowledges data frames, suppresses retransmitted events, syncs pedometer snapshots with `Sync Health`, shows a Find Phone alert, and has an optional desktop-media control toggle.

## Project structure

```text
OpenBlaze/
├── crates/
│   ├── openblaze-core/   # models, protocol framing, transport trait
│   ├── openblaze-cli/    # scan, inspect, read, monitor, write, and send-frame commands
│   └── openblaze-gui/    # desktop application
├── docs/                 # architecture, protocol notes, status
├── AGENTS.md             # project conventions
└── README.md
```

## How it works

`openblaze-core` owns the device models, the FitCloudPro L1/L2 codec, the session client, and the `BleTransport` trait. The trait hides the platform BLE stack, so tests use a deterministic mock. `openblaze-core` also ships the `btleplug` implementation behind the `ble` feature. `openblaze-cli` and `openblaze-gui` consume the same API, so scanning, inspection, and frame decoding behave the same in both.

The GATT dump is the base for protocol work. It shows which services the watch exposes, which characteristics accept writes, and which send notifications. The monitor reassembles the 8-byte L1 header and L2 payload from separate BLE notifications.

## Troubleshooting

- **No Bluetooth adapter found**: check that Bluetooth is enabled and that the adapter supports BLE. On Linux, confirm that `bluetooth.service` is running.
- **Build fails on Linux with a D-Bus error**: install the development headers listed in the requirements.
- **The watch does not appear**: bring it close to the computer, wake the screen, and scan again.

## Contributing

Found a bug or have an idea? Open an [issue](https://github.com/Leandro-74/OpenBlaze/issues) or send a pull request. GATT dumps from other FitCloudPro models are welcome.

## License

This project is licensed under the MIT license. See the [LICENSE](LICENSE) file for details.
