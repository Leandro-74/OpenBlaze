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

A pure codec for FitCloudPro frames. Encoding and decoding are deterministic and have no I/O. Unit tests cover round trips and malformed input. The frame envelope is provisional until captures from a real watch confirm it; see [PROTOCOL.md](PROTOCOL.md).

### Transport

`BleTransport` is an asynchronous trait that describes the operations the applications need:

- scan for devices with a filter and a timeout;
- connect to a device by its platform identifier, then disconnect;
- report connection state;
- return the discovered GATT profile;
- read and write characteristics;
- stream notifications.

Methods return boxed futures so the trait stays object safe and can be used as `dyn BleTransport`. The trait uses no platform types, which keeps it implementable by a mock.

`btleplug` provides the platform implementation. On Windows it uses WinRT; on Linux it uses BlueZ through D-Bus. Platform differences stay inside this adapter.

## Data flow

1. A front end creates a transport.
2. `scan` starts discovery, waits for the timeout, then reads the peripherals and their properties.
3. The user selects a device; `connect` finds it by identifier and starts a connection.
4. `gatt_profile` discovers services and maps every characteristic and descriptor into core models.
5. The front end prints, exports, or displays the profile.

## Invariants

- Core tests must pass with no Bluetooth adapter.
- No hardware-specific type appears in the public API of `openblaze-core`.
- Paths use `std::path` types; no hardcoded separators or absolute paths.
- Both Windows and Linux code paths stay available. A change for one system must not remove support for the other.
- Protocol code does no I/O, so it can be fuzzed and tested offline.

## Cross-cutting concerns

### Logging

Both binaries use `tracing` with `tracing-subscriber`. The filter comes from `OPENBLAZE_LOG`, then `RUST_LOG`, then `info`.

### Errors

`openblaze-core` defines a single error enum with `thiserror`. Front ends add context and print a clear message instead of a panic.

### Serialization

JSON output is produced from the same models used by the GUI. The format is stable within a release and documented by the exported fields.
