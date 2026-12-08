# Status

Last updated: 2026-12-08

## Current state

Phase 1, Phase 2A, and Phase 2B are implemented:

- `openblaze-core` provides the device and GATT models, the confirmed FitCloudPro L1/L2 codec, the `FitCloudSession` client, the `BleTransport` trait, a mock transport, and the `btleplug` adapter.
- CRC-16/ARC is implemented in pure Rust. All six captured CRC vectors, multi-chunk reassembly, ACK/ERR frames, CRC corruption, and stream recovery are covered by unit tests.
- The confirmed GATT registry covers the Zeblaze GTR 3 Pro services and characteristics. It identifies sensitive device-address characteristics (`0xFFD2`, `0xFEC9`) and protects OTA/DFU characteristics (`0xFFD1`, `0x6387`, `0x6487`).
- `openblaze-cli` provides `scan`, `inspect`, `read`, `monitor`, `write`, and `send-frame`, with text and JSON output, frame decoding, L1 ACKs, and sensitive filtering.
- `openblaze-gui` shows known GATT names, reads readable characteristics, hides sensitive values, and has a live FitCloudPro monitor with a decoded frames panel.
- The GitHub Actions workflow runs formatting, lint, and tests on Windows and Linux.
- An offline regression test checks the workspace minimum supported Rust version against every resolved dependency and against both README files.

The FitCloudPro L1 header, CRC-16/ARC, L2 key-value layout, and the observed media-control and find-phone events are documented in [PROTOCOL.md](PROTOCOL.md). The meaning of each media action byte and the wider command space remain unknown.

The workspace declares Rust 1.89 as the minimum supported version. The highest requirement in the current dependency graph is `uuid` 1.29.3 at Rust 1.89.0; `iced` 0.14 requires 1.88. The regression test runs `cargo metadata --format-version 1 --offline --locked` and fails if the workspace value falls below any resolved package or if `README.md` and `README.pt-BR.md` do not state the same version.

## Verification by system

| System | Commit | Checks | Result |
| --- | --- | --- | --- |
| Windows 11, x86_64-pc-windows-gnu | `348893a` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` (123 tests); `cargo test -p openblaze-core --no-default-features` (67 tests); physical read and monitor checks | Pass |
| Windows, `windows-latest` GitHub Actions (MSVC) | `348893a` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` | Pass (run 48046338792) |
| Linux, `ubuntu-latest` GitHub Actions | `348893a` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` | Pass (run 48046338792) |
| Arch Linux | - | Native build, tests, and BLE runtime | Unverified |

### Windows details

The local machine has no MSVC linker, so verification used the `stable-x86_64-pc-windows-gnu` toolchain with rustc 1.99.1 and cargo 1.99.1. The GitHub Actions `windows-latest` job covers the MSVC toolchain and passed.

`cargo test --workspace` runs 123 tests: 66 in `openblaze-core`, 1 workspace MSRV integration test, 38 in `openblaze-cli`, and 18 in `openblaze-gui`. The `--no-default-features` run for `openblaze-core` passes 67 tests: 66 unit tests and the MSRV integration test.

Physical verification at `348893a`:

- `read --all-readable` returned 16 entries and omitted the sensitive `0xFFD2` and `0xFEC9` characteristics.
- `read --all-readable --include-sensitive` returned 18 entries and included both sensitive characteristics.
- `monitor` subscribed to `0xFF03` successfully for a five-second window. No unsolicited notifications arrived, so no live frames were decoded during this run.

No characteristic values, device address, or health measurement from the physical checks is recorded in this repository. The sensitive reads were used only to confirm the presence or absence of the two UUIDs.

The six captured L1/L2 vectors and the split-notification reassembler are verified by deterministic unit tests. `send-frame` and the GUI monitor are covered by `MockTransport` and state-transition tests, but neither was exercised against the physical watch during this session.

### Linux details

The `ubuntu-latest` job installed `libdbus-1-dev` and `pkg-config`, then passed formatting, lint, and all tests in run 48046338792. This verifies compilation and offline behavior on Linux, including the MSRV regression test.

Arch Linux is the reference distribution, but no session has run there. The documented packages are `base-devel`, `pkg-config`, and `dbus`. Arch Linux remains unverified for native builds, tests, BLE access through BlueZ, GUI runtime behavior, and real devices.

## Work in progress

None. Issues #1 through #15 are closed.

## Next steps

- Map the observed media control action bytes to named actions.
- Capture official-app traffic to extend the L2 command space.
- Exercise `send-frame` with a safe command and verify live frame decoding in the GUI against the physical watch.
- Run the workspace and BLE flows on Arch Linux and record the result here.

## Blockers and gaps

- Media action names and most L2 commands remain unknown.
- `send-frame` has not been exercised against hardware.
- The GUI live monitor has not been exercised against hardware.
- CLI live monitoring received no unsolicited frames during the verification window.
- Linux BLE functionality and the GUI runtime have not been exercised outside CI.
- Arch Linux remains unverified.
- The `windows-latest` and `ubuntu-latest` jobs emit a deprecation warning for `actions/checkout@v4`; the jobs still pass.
