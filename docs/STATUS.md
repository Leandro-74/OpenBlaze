# Status

Last updated: 2026-12-08

## Current state

Phase 1, Phase 2A, Phase 2B, and Phase 2C are implemented:

- `openblaze-core` provides the device and GATT models, the confirmed FitCloudPro L1/L2 codec, the `FitCloudSession` client, the `BleTransport` trait, a mock transport, and the `btleplug` adapter.
- The L2 decoder maps the five confirmed media bytes to typed `MediaAction` values with readable names and preserves unknown bytes.
- `openblaze_core::desktop` provides a `DesktopController` trait, a platform-isolated `SystemDesktopController`, and an offline `MockDesktopController`.
- The Linux desktop controller now passes `5%+`/`5%-` to `wpctl` and the correct `+5%`/`-5%` deltas to the `pactl` fallback.
- `openblaze-cli` provides `scan`, `inspect`, `read`, `monitor`, `write`, and `send-frame`. `monitor` processes notifications live, sends ACKs as frames complete, and can dispatch media and find-phone events to the desktop with `--control-desktop`.
- `openblaze-gui` shows known GATT names and named media events, hides sensitive values, runs a live monitor, displays a Find Phone alert, and has an optional desktop-media control toggle.
- The GitHub Actions workflow runs formatting, lint, and tests on Windows and Linux.
- An offline regression test checks the workspace minimum supported Rust version against every resolved dependency and against both README files.

The FitCloudPro L1 header, CRC-16/ARC, L2 key-value layout, media action mapping, and the L1 ACK round-trip are documented in [PROTOCOL.md](PROTOCOL.md).

The workspace declares Rust 1.89 as the minimum supported version. The highest requirement in the current dependency graph is `uuid` 1.29.3 at Rust 1.89.0; `iced` 0.14 requires 1.88. The regression test runs `cargo metadata --format-version 1 --offline --locked` and fails if the workspace value falls below any resolved package or if `README.md` and `README.pt-BR.md` do not state the same version.

## Verification by system

| System | Commit | Checks | Result |
| --- | --- | --- | --- |
| Windows 11, x86_64-pc-windows-gnu | `7302192` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` (137 tests); `cargo test -p openblaze-core --no-default-features` (73 tests) | Pass |
| Windows, `windows-latest` GitHub Actions (MSVC) | `7302192` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` | Pass (run 48057467802) |
| Linux, `ubuntu-latest` GitHub Actions | `7302192` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace`, including the Linux volume regression test | Pass (run 48057467802) |
| Arch Linux | - | Native build, tests, and BLE runtime | Unverified |

### Windows details

The local machine has no MSVC linker, so verification used the `stable-x86_64-pc-windows-gnu` toolchain with rustc 1.99.1 and cargo 1.99.1. The GitHub Actions `windows-latest` job covers the MSVC toolchain and passed.

`cargo test --workspace` runs 137 tests: 72 in `openblaze-core`, 1 workspace MSRV integration test, 41 in `openblaze-cli`, and 23 in `openblaze-gui`. The `--no-default-features` run for `openblaze-core` passes 73 tests: 72 unit tests and the MSRV integration test.

The Linux volume regression test is compiled only on Linux. It passed on `ubuntu-latest` as `desktop::linux::tests::volume_deltas_use_tool_specific_sign_order`.

Physical checks from Phase 2C remain recorded for commit `34334ca`. The Linux fallback fix does not change the Windows code path:

- `send-frame --cmd 07 --key 03 --value 02 --listen 3` received one L1 ACK (flags `0x10`) at sequence 0.
- `monitor --ack --duration 10` received no unsolicited frames, so no ACK was sent in that run.

No device address, health value, or other personal data from the physical checks is recorded in this repository.

### Linux details

The `ubuntu-latest` job installed `libdbus-1-dev` and `pkg-config`, then passed formatting, lint, and all tests in run 48057467802. This compiles and tests the Linux desktop controller path.

Arch Linux is the reference distribution, but no session has run there. The documented packages are `base-devel`, `pkg-config`, and `dbus`. Desktop control also uses the optional `playerctl`, `wpctl` or `pactl`, and `notify-send` utilities. Arch Linux remains unverified for native builds, tests, BLE access through BlueZ, desktop control, GUI runtime behavior, and real devices.

## Work in progress

None. Issues #1 through #21 are closed.

## Next steps

- Capture a monitor window with a physical watch media-button press to verify live ACK transmission.
- Exercise `--control-desktop` on Windows and Linux with a real media player and alert service.
- Exercise the GUI monitor, desktop toggle, and Find Phone alert against the physical watch.
- Run the workspace and BLE flows on Arch Linux and record the result here.

## Blockers and gaps

- CLI live monitoring received no unsolicited frames during the physical check; live ACK transmission is covered by mock tests and the documented capture, not by this run.
- Desktop media and alert actions have not been exercised on real hardware or a real desktop session.
- The GUI live monitor, desktop toggle, and Find Phone alert have not been exercised against hardware.
- Linux BLE and desktop utilities have not been exercised outside CI.
- Arch Linux remains unverified.
- The `windows-latest` and `ubuntu-latest` jobs emit a deprecation warning for `actions/checkout@v4`; the jobs still pass.
