# Architecture

## Overview

OpenBlaze is a Rust workspace with three crates:

| Crate | Kind | Responsibility |
| --- | --- | --- |
| `openblaze-core` | library | Device models, protocol framing, and the BLE transport trait. |
| `openblaze-cli` | binary | `scan` and `inspect` commands. |
| `openblaze-gui` | binary | Desktop application built with `iced`. |

## Dependency rule

Dependencies point inward:

```text
openblaze-cli ─┐
               ├──> openblaze-core
openblaze-gui ─┘
```

`openblaze-core` never depends on `clap` or `iced`. Platform BLE access lives behind the `ble` feature and the `btleplug` crate. The rest of the core compiles and tests without Bluetooth hardware.

## Layers

### Models

Plain data types: `DeviceInfo`, `GattProfile`, `GattService`, `GattCharacteristic`, `GattDescriptor`, `Notification`, `ScanFilter`, and `BatteryStatus`. They derive `serde` traits so the CLI can print JSON.

### Protocol

A pure codec for the confirmed FitCloudPro L1/L2 protocol. Encoding and decoding are deterministic and have no I/O. See [PROTOCOL.md](PROTOCOL.md) for the wire format.

The L1 layer uses an 8-byte big-endian header with magic `0xAB`, flags, payload length, CRC-16/ARC, and sequence ID. The checksum covers only the L2 payload. `L1Frame` encodes and decodes complete frames, while `L1Reassembler` accepts BLE notification chunks in order and emits a frame when the header and payload are complete. Errors reset the reassembler so the next valid header is accepted.

The L2 layer carries a command byte, a version byte, and key-value entries with 16-bit big-endian lengths. `L2Packet` encodes and decodes packets, `WatchEvent` maps known command-key pairs to media-control and find-phone events, and `DecodedWatchFrame` combines an L1 frame with its decoded L2 packet and event. `MediaAction` maps the five confirmed media bytes to typed actions with readable names and preserves unknown bytes.

`crc16_arc` implements CRC-16/ARC in pure Rust. All six captured CRC vectors and multi-chunk reassembly cases are covered by unit tests.

`FitCloudSession` binds a `BleTransport` to the protocol. It tracks the outgoing sequence number, sends L2 packets as L1 frames on `FITCLOUD_WRITE`, sends ACKs, subscribes to `FITCLOUD_NOTIFY`, and feeds incoming chunks into `L1Reassembler`. It is generic over the transport and object-safe behind a reference.

The `protocol::gatt` module records every UUID confirmed on the reference device. `describe_service` and `describe_characteristic` map UUIDs to names, and `is_unsafe_write_characteristic` marks the OTA and DFU channels that must not be written by accident: `0xFFD1`, `0x6387`, and `0x6487`. `is_sensitive_characteristic` marks `0xFFD2` and `0xFEC9`, whose values reveal device addresses. The CLI write command refuses unsafe UUIDs unless `--allow-unsafe` is passed.

The `protocol::airsync` module parses the WeChat pedometer value: a flag byte, a required 24-bit step count, and optional 24-bit distance and calorie fields. The `protocol::hex` module parses and formats hexadecimal input without an external hex crate and provides a printable UTF-8 preview helper.



### Desktop control

The `desktop` module translates decoded `WatchEvent` values into operating-system actions through the `DesktopController` trait.

- `windows.rs` uses `user32` `keybd_event` for media and volume keys and `MessageBeep` for find-phone.
- `linux.rs` uses `playerctl` for media, `wpctl` with a `pactl` fallback for volume, and `notify-send` with a bell fallback for find-phone.
- `unsupported.rs` returns a clear error on other platforms.

The platform modules are selected with `#[cfg(target_os = ...)]`. `MockDesktopController` records actions in memory and is the only controller used by tests.

### Transport

`BleTransport` is an asynchronous trait that describes the operations the applications need:

- scan for devices with a filter and a timeout;
- connect to a device by its platform identifier, then disconnect;
- report connection state;
- return the discovered GATT profile;
- read and write characteristics, with an explicit write mode;
- subscribe and unsubscribe to notifications, and open a notification stream.

`collect_notifications` drains a notification stream for a fixed duration. `NotificationStream` wraps a boxed stream and exposes `next()` so the CLI can process notifications live without a direct futures dependency. Both live in the core so front ends do not need another crate.

Methods return boxed futures so the trait stays object safe and can be used as a `Box<dyn BleTransport>`. The trait uses no platform types, which keeps it implementable by a mock.

`openblaze-core` ships `MockTransport`, an in-memory implementation used by tests. It records writes and returns registered read values.

`btleplug` provides the platform implementation in `BtleplugTransport`. On Windows it uses WinRT; on Linux it uses BlueZ through D-Bus. Platform differences stay inside this adapter. The adapter is compiled only with the `ble` feature, which is enabled by default. Building with `--no-default-features` keeps the models, protocol, and mock transport available without any platform BLE dependency.

### Health storage

The `storage` module keeps a local pedometer history without Bluetooth or UI dependencies.

- `HealthSnapshot` stores a Unix timestamp, a device name, steps, and optional distance and calories. It never stores a device address, identifier, or MAC.
- `HealthStore` persists snapshots as JSON Lines in `health.jsonl`. `append` creates parent directories on demand, `load_all` treats a missing file as empty and skips blank or malformed lines, and `summarize` returns the latest and previous snapshots, the step delta, and the peak step count.
- `default_health_store_path` uses `OPENBLAZE_DATA_DIR` first, then `LOCALAPPDATA` on Windows or `XDG_DATA_HOME` and `HOME` on Linux. All paths use `std::path::PathBuf`; no separators or absolute user paths are hardcoded.
- `export_json` and `export_csv` are pure exporters. CSV quotes fields with commas, quotes, or line breaks and renders missing optional values as empty cells.

The storage module compiles with `--no-default-features`. Its tests use unique directories under the system temporary directory and remove them when each test finishes.

## Data flow

1. A front end creates a transport.
2. `scan` starts discovery, waits for the timeout, then reads the peripherals and their properties.
3. The user selects a device; `connect` finds it by identifier and starts a connection.
4. `gatt_profile` discovers services and maps every characteristic and descriptor into core models.
5. The front end prints, exports, or displays the profile.

## Front ends

`openblaze-cli` maps `scan`, `inspect`, `read`, `monitor`, `write`, `send-frame`, `sync-health`, `health-summary`, and `export-health` to transport calls and local storage, then renders text or JSON. Read output includes hex, a printable UTF-8 preview, and decoded pedometer fields; all-readable passes skip sensitive values unless `--include-sensitive` is set. `monitor` processes notifications live, reassembles L1/L2 frames, sends ACKs, deduplicates repeated sequence numbers before dispatching events, and can apply media and find-phone events to the desktop as they arrive. `sync-health` reads `0xFEA1`, appends a snapshot under the watch name, and prints the step delta; `health-summary` and `export-health` read and render the same JSON Lines history. `send-frame` builds an L2 packet, wraps it in an L1 frame with CRC-16/ARC, and optionally captures and acknowledges responses. The write command checks the OTA/DFU guard before contacting the transport. `openblaze-gui` keeps the same operations in an Elm-style state machine: it shows known GATT names, lets the user read readable characteristics, hides sensitive values, and runs a live monitor that reassembles notifications, acknowledges data frames, suppresses retransmitted sequences, displays named events, shows a Find Phone alert, and can optionally dispatch media actions to the desktop. A `Sync Health` action reads `0xFEA1`, appends a snapshot under the watch name, and displays the latest values with the saved snapshot count. Both front ends own their rendering; `openblaze-core` only returns models.

## Invariants

- Core tests must pass with no Bluetooth adapter.
- No hardware-specific type appears in the public API of `openblaze-core`.
- Paths use `std::path` types; no hardcoded separators or absolute paths.
- Both Windows and Linux code paths stay available. A change for one system must not remove support for the other.
- Protocol code does no I/O, so it can be fuzzed and tested offline.

## Cross-cutting concerns

### Continuous integration

`.github/workflows/ci.yml` runs on `windows-latest` and `ubuntu-latest` for every push to `main` and every pull request. It checks formatting, runs Clippy with warnings denied, and runs the workspace tests. The Linux job installs `libdbus-1-dev` and `pkg-config` before building.

### Logging

Both binaries use `tracing` with `tracing-subscriber`. The filter comes from `OPENBLAZE_LOG`, then `RUST_LOG`, then `info`.

### Errors

`openblaze-core` defines a single error enum with `thiserror`. Front ends add context and print a clear message instead of a panic.

### Serialization

JSON output is produced from the same models used by the GUI. The format is stable within a release and documented by the exported fields.
