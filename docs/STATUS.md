# Status

Last updated: 2026-12-07

## Current state

Phase 1, the walking skeleton, is implemented:

- `openblaze-core` provides the device and GATT models, the provisional FitCloudPro frame codec, the `BleTransport` trait, a mock transport, and the `btleplug` adapter.
- `openblaze-cli` provides `scan` with name, address, and RSSI filters, and `inspect` with text and JSON output.
- `openblaze-gui` provides an `iced` desktop shell with discovery, selection, connection controls, a GATT profile panel, and an event log.
- The GitHub Actions workflow runs formatting, lint, and tests on Windows and Linux.
- An offline regression test checks the workspace minimum supported Rust version against every resolved dependency and against both README files.

The protocol envelope is provisional. No capture from a physical watch has been recorded yet, so command payloads and the real GATT UUIDs remain unknown. See [PROTOCOL.md](PROTOCOL.md).

The workspace declares Rust 1.89 as the minimum supported version. The highest requirement in the current dependency graph is `uuid` 1.29.3 at Rust 1.89.0; `iced` 0.14 requires 1.88. The regression test runs `cargo metadata --format-version 1 --offline --locked` and fails if the workspace value falls below any resolved package or if `README.md` and `README.pt-BR.md` do not state the same version.

## Verification by system

| System | Commit | Checks | Result |
| --- | --- | --- | --- |
| Windows 11, x86_64-pc-windows-gnu | `6e788ce` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` (44 tests) | Pass |
| Windows, `windows-latest` GitHub Actions (MSVC) | `6e788ce` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` | Pass (run 47848460492) |
| Linux, `ubuntu-latest` GitHub Actions | `6e788ce` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` | Pass (run 47848460492) |
| Arch Linux | - | Native build, tests, and BLE runtime | Unverified |

### Windows details

The local machine has no MSVC linker, so verification used the `stable-x86_64-pc-windows-gnu` toolchain with rustc 1.99.1 and cargo 1.99.1. The GitHub Actions `windows-latest` job covers the MSVC toolchain and passed.

`cargo test --workspace` runs 44 tests: 24 in `openblaze-core`, 1 workspace MSRV integration test, 11 in `openblaze-cli`, and 8 in `openblaze-gui`.

The MSRV regression test was checked against the original defect: declaring Rust 1.85 makes it fail with `workspace rust-version 1.85 is lower than 1.89.0, required by uuid`. With Rust 1.89 restored, the test passes. The test invokes Cargo from `env!("CARGO")`, resolves the workspace root from `CARGO_MANIFEST_DIR` with `std::path`, and uses `--offline --locked`.

No physical Bluetooth adapter was used for a scan or connection during this session. Hardware behavior and real GATT output remain untested.

### Linux details

The `ubuntu-latest` job installed `libdbus-1-dev` and `pkg-config`, then passed formatting, lint, and all tests in run 47848460492. This verifies compilation and offline behavior on Linux, including the MSRV regression test.

Arch Linux is the reference distribution, but no session has run there. The documented packages are `base-devel`, `pkg-config`, and `dbus`. Arch Linux remains unverified for native builds, tests, BLE access through BlueZ, GUI runtime behavior, and real devices.

## Work in progress

None. Issues #1 through #6 are closed.

## Next steps

- File Phase 2 issues for device information, time synchronization, find-watch, notifications, and watch settings.
- Capture a GATT profile from a physical Zeblaze GTR 3 Pro and update [PROTOCOL.md](PROTOCOL.md) with confirmed UUIDs and frames.
- Run the workspace and BLE flows on Arch Linux and record the result here.

## Blockers and gaps

- The FitCloudPro frame envelope and command payloads are provisional until a real device is captured.
- No physical watch was available for end-to-end verification on either system.
- Linux BLE functionality and the GUI runtime have not been exercised outside CI.
- Arch Linux remains unverified.
- The `windows-latest` and `ubuntu-latest` jobs emit a deprecation warning for `actions/checkout@v4`; the jobs still pass.
