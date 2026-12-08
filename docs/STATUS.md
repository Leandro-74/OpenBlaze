# Status

Last updated: 2026-12-08

## Current state

Phase 1, Phase 2A, Phase 2B, Phase 2C, and the media retransmission fix are implemented:

- `openblaze-core` provides the device and GATT models, the confirmed FitCloudPro L1/L2 codec, the `FitCloudSession` client, the `BleTransport` trait, a mock transport, and the `btleplug` adapter.
- The L2 decoder maps the five confirmed media bytes to typed `MediaAction` values with readable names and preserves unknown bytes.
- `openblaze_core::desktop` provides a `DesktopController` trait, a platform-isolated `SystemDesktopController`, and an offline `MockDesktopController`.
- The Linux desktop controller passes `5%+`/`5%-` to `wpctl` and `+5%`/`-5%` to the `pactl` fallback.
- `openblaze-cli` provides `scan`, `inspect`, `read`, `monitor`, `write`, and `send-frame`. `monitor` processes notifications live, sends ACKs as frames complete, enables ACKs automatically with `--control-desktop`, and skips desktop dispatch for a repeated L1 sequence number.
- `openblaze-gui` shows known GATT names and named media events, hides sensitive values, runs a live monitor, displays a Find Phone alert, and has an optional desktop-media control toggle. The monitor acknowledges every data frame on `0xFF02` and dispatches a repeated sequence number only once.
- The GitHub Actions workflow runs formatting, lint, and tests on Windows and Linux.
- An offline regression test checks the workspace minimum supported Rust version against every resolved dependency and against both README files.

The FitCloudPro L1 header, CRC-16/ARC, L2 key-value layout, media action mapping, L1 ACK round-trip, and retransmission behavior are documented in [PROTOCOL.md](PROTOCOL.md). [PITFALLS.md](PITFALLS.md) records the unacknowledged-frame retransmission pitfall and its prevention.

The workspace declares Rust 1.89 as the minimum supported version. The highest requirement in the current dependency graph is `uuid` 1.29.3 at Rust 1.89.0; `iced` 0.14 requires 1.88. The regression test runs `cargo metadata --format-version 1 --offline --locked` and fails if the workspace value falls below any resolved package or if `README.md` and `README.pt-BR.md` do not state the same version.

## Verification by system

| System | Commit | Checks | Result |
| --- | --- | --- | --- |
| Windows 11, x86_64-pc-windows-gnu | `bcce1bf` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` (140 tests); `cargo test -p openblaze-core --no-default-features` (73 tests); build; GUI startup smoke test; CLI help check | Pass |
| Windows, `windows-latest` GitHub Actions (MSVC) | `bcce1bf` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` | Pass (run 48060847260) |
| Linux, `ubuntu-latest` GitHub Actions | `bcce1bf` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace`, including the Linux volume regression test | Pass (run 48060847260) |
| Arch Linux | - | Native build, tests, and BLE runtime | Unverified |

### Windows details

The local machine has no MSVC linker, so verification used the `stable-x86_64-pc-windows-gnu` toolchain with rustc 1.99.1 and cargo 1.99.1. The GitHub Actions `windows-latest` job covers the MSVC toolchain and passed.

`cargo test --workspace` runs 140 tests: 72 in `openblaze-core`, 1 workspace MSRV integration test, 42 in `openblaze-cli`, and 25 in `openblaze-gui`. The `--no-default-features` run for `openblaze-core` passes 73 tests: 72 unit tests and the MSRV integration test.

The retransmission fix adds two offline regression tests:

- `commands::tests::duplicate_sequence_dispatches_once_and_acks_every_frame` feeds the same CLI sequence twice and then a new sequence, checks one desktop action per sequence, and checks one L1 ACK write per received frame.
- `app::tests::duplicate_sequence_dispatches_desktop_action_once` feeds the same GUI sequence twice and checks that the mock controller records one action.

Physical verification at `34334ca` remains the latest hardware check, with the device address omitted:

- `send-frame --cmd 07 --key 03 --value 02 --listen 3` wrote sequence 0 to `0xFF02` and received one L1 response with flags `0x10` (ACK) at sequence 0 on `0xFF03`.
- `monitor --ack --duration 10` subscribed to `0xFF03` successfully and received no unsolicited notifications, so no data frame was decoded and no ACK was sent in that run.

The retransmission fix in `bcce1bf` was not exercised against the physical watch in this session. The GUI ACK write and duplicate suppression are covered by mock tests and code review; no real desktop action or media key was triggered during verification. The GUI started and stayed running for an eight-second smoke test.

No device address, health value, or other personal data from the physical checks is recorded in this repository.

### Linux details

The `ubuntu-latest` job installed `libdbus-1-dev` and `pkg-config`, then passed formatting, lint, and all tests in run 48060847260. This compiles and tests the Linux desktop controller path.

The Linux volume regression test is compiled only on Linux. It passed on `ubuntu-latest` as `desktop::linux::tests::volume_deltas_use_tool_specific_sign_order`.

Arch Linux is the reference distribution, but no session has run there. The documented packages are `base-devel`, `pkg-config`, and `dbus`. Desktop control also uses the optional `playerctl`, `wpctl` or `pactl`, and `notify-send` utilities. Arch Linux remains unverified for native builds, tests, BLE access through BlueZ, desktop control, GUI runtime behavior, and real devices.

## Work in progress

None. Issues #1 through #22 are closed.

## Next steps

- Run the GUI monitor against the physical watch, press Play/Pause once, and confirm that the ACK stops the retransmission loop and the desktop action runs once.
- Capture a CLI monitor window with a physical watch media-button press to verify live ACK transmission and duplicate suppression.
- Exercise `--control-desktop` on Windows and Linux with a real media player and alert service.
- Exercise the GUI monitor, desktop toggle, and Find Phone alert against the physical watch.
- Run the workspace and BLE flows on Arch Linux and record the result here.

## Blockers and gaps

- The GUI ACK write and duplicate suppression have not been exercised against the physical watch.
- CLI live monitoring received no unsolicited frames during the physical check; live ACK transmission is covered by mock tests and the documented capture, not by this run.
- Desktop media and alert actions have not been exercised on real hardware or a real desktop session.
- The GUI Find Phone alert has not been exercised against hardware.
- Linux BLE and desktop utilities have not been exercised outside CI.
- Arch Linux remains unverified.
- The `windows-latest` and `ubuntu-latest` jobs emit a deprecation warning for `actions/checkout@v4`; the jobs still pass.
