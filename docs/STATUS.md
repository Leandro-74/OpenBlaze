# Status

Last updated: 2026-12-07

## Current state

Phase 1, the walking skeleton, is implemented:

- `openblaze-core` provides the device and GATT models, the provisional FitCloudPro frame codec, the `BleTransport` trait, a mock transport, and the `btleplug` adapter.
- `openblaze-cli` provides `scan` with name, address, and RSSI filters, and `inspect` with text and JSON output.
- `openblaze-gui` provides an `iced` desktop shell with discovery, selection, connection controls, a GATT profile panel, and an event log.
- The GitHub Actions workflow runs formatting, lint, and tests on Windows and Linux.

The protocol envelope is provisional. No capture from a physical watch has been recorded yet, so command payloads and the real GATT UUIDs remain unknown. See [PROTOCOL.md](PROTOCOL.md).

The workspace declares Rust 1.89 as the minimum supported version. This matches the highest requirement among the resolved dependencies: `uuid` 1.29.3 requires 1.89 and `iced` 0.14 requires 1.88. `cargo check --workspace --all-targets` passes with Rust 1.89.0.

## Verification by system

| System | Commit | Checks | Result |
| --- | --- | --- | --- |
| Windows 11, x86_64-pc-windows-gnu | `df9bc03` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` (43 tests); `cargo build --workspace`; CLI help; GUI startup smoke test | Pass |
| Windows, `windows-latest` GitHub Actions (MSVC) | `df9bc03` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` | Pass (run 47844912731) |
| Linux, `ubuntu-latest` GitHub Actions | `df9bc03` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` | Pass (run 47844912731) |
| Arch Linux | - | Native build, tests, and BLE runtime | Unverified |

### Windows details

The local machine has no MSVC linker, so verification used the `stable-x86_64-pc-windows-gnu` toolchain with rustc 1.99.1 and cargo 1.99.1. The GitHub Actions `windows-latest` job covers the MSVC toolchain and passed.

Additional checks:

- `cargo test -p openblaze-core --no-default-features`: 24 tests passed, confirming the hardware-independent layer builds without the `ble` feature.
- `openblaze-cli --help` and `openblaze-cli scan --help` printed the expected commands and options.
- The GUI binary started and stayed running for an eight-second smoke test, with no error output.

No physical Bluetooth adapter was used for a scan or connection during this session. Hardware behavior and real GATT output remain untested.

### Linux details

The `ubuntu-latest` job installed `libdbus-1-dev` and `pkg-config`, then passed formatting, lint, and all tests. This verifies compilation and offline behavior on Linux.

Arch Linux is the reference distribution, but no session has run there. The documented packages are `base-devel`, `pkg-config`, and `dbus`. BLE access through BlueZ, GUI runtime behavior, and real devices on Linux are unverified.

## Work in progress

None. All Phase 1 issues are closed.

## Next steps

- File Phase 2 issues for device information, time synchronization, find-watch, notifications, and watch settings.
- Capture a GATT profile from a physical Zeblaze GTR 3 Pro and update [PROTOCOL.md](PROTOCOL.md) with confirmed UUIDs and frames.
- Run the workspace and BLE flows on Arch Linux and record the result here.

## Blockers and gaps

- The FitCloudPro frame envelope and command payloads are provisional until a real device is captured.
- No physical watch was available for end-to-end verification on either system.
- Linux BLE functionality and the GUI runtime have not been exercised outside CI.
- The `windows-latest` and `ubuntu-latest` jobs emit a deprecation warning for `actions/checkout@v4`; the jobs still pass.
