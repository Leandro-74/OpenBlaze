# Status

Last updated: 2026-12-07

## Current state

Phase 1 and Phase 2A are implemented:

- `openblaze-core` provides the device and GATT models, the provisional FitCloudPro frame codec, the `BleTransport` trait, a mock transport, and the `btleplug` adapter.
- The confirmed GATT registry covers the Zeblaze GTR 3 Pro services and characteristics. `describe_service`, `describe_characteristic`, and the OTA/DFU write guard are covered by unit tests.
- The WeChat pedometer parser and hex helpers are pure and tested without hardware.
- `openblaze-cli` provides `scan`, `inspect`, `read`, `monitor`, and guarded `write`, with text and JSON output.
- `openblaze-gui` shows known GATT names and lets the user read readable characteristics.
- The GitHub Actions workflow runs formatting, lint, and tests on Windows and Linux.
- An offline regression test checks the workspace minimum supported Rust version against every resolved dependency and against both README files.

The GATT profile was confirmed on a physical Zeblaze GTR 3 Pro on Windows. The device exposes six services and does not expose the Bluetooth SIG Device Information (`0x180A`) or Battery (`0x180F`) services. The full profile is in [PROTOCOL.md](PROTOCOL.md). The device address is deliberately omitted from this repository.

The FitCloudPro frame envelope remains provisional. Traffic captures are still needed before the command layer can be written.

The workspace declares Rust 1.89 as the minimum supported version. The highest requirement in the current dependency graph is `uuid` 1.29.3 at Rust 1.89.0; `iced` 0.14 requires 1.88. The regression test runs `cargo metadata --format-version 1 --offline --locked` and fails if the workspace value falls below any resolved package or if `README.md` and `README.pt-BR.md` do not state the same version.

## Verification by system

| System | Commit | Checks | Result |
| --- | --- | --- | --- |
| Windows 11, x86_64-pc-windows-gnu | `b54ff3e` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` (93 tests); `cargo test -p openblaze-core --no-default-features` (51 tests); physical scan and inspect | Pass |
| Windows, `windows-latest` GitHub Actions (MSVC) | `b54ff3e` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` | Pass (run 47855987129) |
| Linux, `ubuntu-latest` GitHub Actions | `b54ff3e` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` | Pass (run 47855987129) |
| Arch Linux | - | Native build, tests, and BLE runtime | Unverified |

### Windows details

The local machine has no MSVC linker, so verification used the `stable-x86_64-pc-windows-gnu` toolchain with rustc 1.99.1 and cargo 1.99.1. The GitHub Actions `windows-latest` job covers the MSVC toolchain and passed.

`cargo test --workspace` runs 93 tests: 50 in `openblaze-core`, 1 workspace MSRV integration test, 29 in `openblaze-cli`, and 13 in `openblaze-gui`. The `--no-default-features` run for `openblaze-core` passes 51 tests: 50 unit tests and the MSRV integration test.

Physical verification at `b54ff3e`:

- `openblaze-cli scan --name "GTR 3 Pro" --timeout 10 --json` found the watch by its advertised name.
- `openblaze-cli inspect --name "GTR 3 Pro" --timeout 10 --json` returned six services and their characteristics, matching [PROTOCOL.md](PROTOCOL.md).
- `openblaze-cli read --name "GTR 3 Pro" --characteristic 0000fea1-0000-1000-8000-00805f9b34fb` decoded a real pedometer value into steps, distance, and calories.

The device address and all health values from the physical verification are intentionally omitted. No MAC address appears in this repository.

No write was sent to the physical watch. The OTA/DFU guard is covered by deterministic `MockTransport` tests. The CLI `monitor` command and the GUI were not exercised against the hardware during this session.

### Linux details

The `ubuntu-latest` job installed `libdbus-1-dev` and `pkg-config`, then passed formatting, lint, and all tests in run 47855987129. This verifies compilation and offline behavior on Linux, including the MSRV regression test.

Arch Linux is the reference distribution, but no session has run there. The documented packages are `base-devel`, `pkg-config`, and `dbus`. Arch Linux remains unverified for native builds, tests, BLE access through BlueZ, GUI runtime behavior, and real devices.

## Work in progress

None. Issues #1 through #10 are closed.

## Next steps

- File Phase 2B issues for device information, time synchronization, find-watch, notifications, and watch settings.
- Capture FitCloudPro traffic from the official app and replace the provisional frame envelope.
- Exercise `monitor`, the GUI read action, and a controlled write on the physical device.
- Run the workspace and BLE flows on Arch Linux and record the result here.

## Blockers and gaps

- The FitCloudPro frame envelope and command payloads are provisional until traffic is captured.
- No write has been sent to the physical watch; the guard is verified offline only.
- CLI monitoring and GUI hardware interactions remain untested against a device.
- Linux BLE functionality and the GUI runtime have not been exercised outside CI.
- Arch Linux remains unverified.
- The `windows-latest` and `ubuntu-latest` jobs emit a deprecation warning for `actions/checkout@v4`; the jobs still pass.
