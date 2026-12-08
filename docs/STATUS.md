# Status

Last updated: 2026-12-08

## Current state

Phase 1, Phase 2A, Phase 2B, Phase 2C, the media retransmission fix, and Phase 3A are implemented:

- `openblaze-core` provides the device and GATT models, the confirmed FitCloudPro L1/L2 codec, the `FitCloudSession` client, the `BleTransport` trait, a mock transport, and the `btleplug` adapter.
- `openblaze_core::storage` provides privacy-preserving local health history: `HealthSnapshot`, `HealthSummary`, `HealthStore` with JSON Lines persistence, portable default path resolution, and pure CSV and JSON exporters.
- The L2 decoder maps the five confirmed media bytes to typed `MediaAction` values with readable names and preserves unknown bytes.
- `openblaze_core::desktop` provides a `DesktopController` trait, a platform-isolated `SystemDesktopController`, and an offline `MockDesktopController`.
- The Linux desktop controller passes `5%+`/`5%-` to `wpctl` and `+5%`/`-5%` to the `pactl` fallback.
- `openblaze-cli` provides `scan`, `inspect`, `read`, `monitor`, `write`, `send-frame`, `sync-health`, `health-summary`, and `export-health`. `monitor` processes notifications live, sends ACKs as frames complete, enables ACKs automatically with `--control-desktop`, and skips desktop dispatch for a repeated L1 sequence number. The health commands read `0xFEA1`, persist snapshots under the watch name, summarize the history, and export it as CSV or JSON.
- `openblaze-gui` shows known GATT names and named media events, hides sensitive values, runs a live monitor, displays a Find Phone alert, and has an optional desktop-media control toggle. The monitor acknowledges every data frame on `0xFF02` and dispatches a repeated sequence number only once. A `Sync Health` action reads the pedometer, appends a snapshot, and displays the latest values with the saved snapshot count.
- The GitHub Actions workflow runs formatting, lint, and tests on Windows and Linux.
- An offline regression test checks the workspace minimum supported Rust version against every resolved dependency and against both README files.

The health history never stores a device address or identifier. It records only a Unix timestamp, the watch name, steps, and optional distance and calories. The default path uses `OPENBLAZE_DATA_DIR`, then the platform data directory (`LOCALAPPDATA` on Windows; `XDG_DATA_HOME` or `HOME` on Linux), through `std::path::PathBuf` only.

The FitCloudPro L1 header, CRC-16/ARC, L2 key-value layout, media action mapping, L1 ACK round-trip, and retransmission behavior are documented in [PROTOCOL.md](PROTOCOL.md). [PITFALLS.md](PITFALLS.md) records the unacknowledged-frame retransmission pitfall and its prevention.

The workspace declares Rust 1.89 as the minimum supported version. The highest requirement in the current dependency graph is `uuid` 1.29.3 at Rust 1.89.0; `iced` 0.14 requires 1.88. The regression test runs `cargo metadata --format-version 1 --offline --locked` and fails if the workspace value falls below any resolved package or if `README.md` and `README.pt-BR.md` do not state the same version.

## Verification by system

| System | Commit | Checks | Result |
| --- | --- | --- | --- |
| Windows 11, x86_64-pc-windows-gnu | `b1a46ac` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` (174 tests); `cargo test -p openblaze-core --no-default-features` (89 tests); build; GUI startup smoke test; CLI help and empty-store smoke checks | Pass |
| Windows, `windows-latest` GitHub Actions (MSVC) | `b1a46ac` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace` | Pass (run 48075879210) |
| Linux, `ubuntu-latest` GitHub Actions | `b1a46ac` | `cargo fmt --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `cargo test --workspace`, including the Linux volume regression test | Pass (run 48075879210) |
| Windows 11, physical Zeblaze GTR 3 Pro (desktop media) | `bcce1bf` | One Play/Pause press with desktop media control; no retransmission loop | Pass (confirmed on the physical device) |
| Arch Linux | - | Native build, tests, and BLE runtime | Unverified |

### Windows details

The local machine has no MSVC linker, so verification used the `stable-x86_64-pc-windows-gnu` toolchain with rustc 1.99.1 and cargo 1.99.1. The GitHub Actions `windows-latest` job covers the MSVC toolchain and passed.

`cargo test --workspace` runs 174 tests: 88 in `openblaze-core`, 1 workspace MSRV integration test, 55 in `openblaze-cli`, and 30 in `openblaze-gui`. The `--no-default-features` run for `openblaze-core` passes 89 tests: 88 unit tests and the MSRV integration test.

Phase 3A adds deterministic offline coverage:

- Storage tests cover append and load, missing files, malformed lines, empty and multi-snapshot summaries, positive and negative deltas, CSV escaping, JSON round-trips, and Windows and Linux path resolution.
- The CLI sync test uses `MockTransport` with a temporary store, checks the reading, delta, count, and persistence, and asserts that the saved history contains the watch name but not the device address.
- The GUI sync test reads a mock pedometer into a temporary store and checks the saved snapshot and delta; state-transition tests cover the display, log, failure path, and missing-store label.

Physical verification of loop-free desktop media control on the Zeblaze GTR 3 Pro is confirmed at the `bcce1bf` code baseline (reported at `0a6bfec`): one Play/Pause press produced one desktop action and the watch stopped retransmitting. Phase 3A does not change the media-control path.

The Phase 3A health flow has not been exercised against the physical watch. No real pedometer value was read, printed, or stored during verification. The CLI health commands were smoke-tested against an empty temporary store outside the repository, and the GUI started and stayed running for an eight-second smoke test.

No device address, health value, or other personal data from physical checks is recorded in this repository.

### Linux details

The `ubuntu-latest` job installed `libdbus-1-dev` and `pkg-config`, then passed formatting, lint, and all tests in run 48075879210. This compiles and tests the Linux desktop controller path and the storage module.

The Linux volume regression test is compiled only on Linux. It passed on `ubuntu-latest` as `desktop::linux::tests::volume_deltas_use_tool_specific_sign_order`. The storage path-resolution tests exercise the Linux data-directory rules on every platform by passing the platform selector explicitly.

Arch Linux is the reference distribution, but no session has run there. The documented packages are `base-devel`, `pkg-config`, and `dbus`. Desktop control also uses the optional `playerctl`, `wpctl` or `pactl`, and `notify-send` utilities. Arch Linux remains unverified for native builds, tests, BLE access through BlueZ, desktop control, health storage, GUI runtime behavior, and real devices.

## Work in progress

None. Issues #1 through #25 are closed.

## Next steps

- Run `sync-health` and the GUI `Sync Health` action against the physical watch and confirm the local history without recording any health value in the repository.
- Run `health-summary` and `export-health` against that local history and confirm the summary, CSV escaping, and output paths.
- Re-confirm the physical Play/Pause path on the latest commit; Phase 3A does not modify it, but a hardware pass keeps the record current.
- Exercise `--control-desktop` on Linux with a real media player and alert service.
- Run the workspace and BLE flows on Arch Linux and record the result here.

## Blockers and gaps

- The CLI and GUI health sync flows have not been exercised against the physical watch; only mock transports and temporary stores cover them.
- No real health history was created or inspected during this session.
- Physical Play/Pause verification predates `b1a46ac`; Phase 3A leaves the media-control code unchanged.
- Linux BLE, desktop utilities, and health storage have not been exercised outside CI.
- Arch Linux remains unverified.
- The `windows-latest` and `ubuntu-latest` jobs emit a deprecation warning for `actions/checkout@v4`; the jobs still pass.
