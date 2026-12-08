# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Initial repository configuration and documentation.
- Cargo workspace and `openblaze-core` with device models, FitCloudPro frame codec, BLE transport trait, mock transport, and a `btleplug` adapter.
- `openblaze-cli` with `scan` and `inspect` commands, filters, and JSON output.
- `openblaze-gui` desktop shell with device discovery, connection controls, GATT profile view, and event log.
- GitHub Actions workflow that checks formatting, lint, and tests on Windows and Linux.
- Confirmed GATT profile for the Zeblaze GTR 3 Pro documented in `docs/PROTOCOL.md`.
- Confirmed GATT UUID registry, OTA/DFU write guard, AirSync pedometer parser, and hex helpers in `openblaze-core`.
- `openblaze-cli` commands `read`, `monitor`, and guarded `write`, with hex output, UTF-8 previews, pedometer decoding, and notification capture.
- `openblaze-gui` GATT labels and per-characteristic read actions with value display.
- Confirmed FitCloudPro L1/L2 framing with CRC-16/ARC, split-notification reassembly, observed key-value events, and sensitive read findings documented in `docs/PROTOCOL.md`.
- Confirmed FitCloudPro L1/L2 codec with CRC-16/ARC, stream reassembler, watch event decoding, and sensitive-characteristic guard in `openblaze-core`.
- `FitCloudSession` for sequence management, frame writes, ACKs, notification subscription, and response reassembly.
- CLI frame decoding in `monitor`, `send-frame`, L1 ACKs, and sensitive-characteristic filtering in all-readable output.
- `openblaze-gui` live FitCloudPro monitor with reassembled L1/L2 frames, decoded events, and hidden sensitive values.
- Confirmed media action byte mapping and L1 ACK round-trip documented in `docs/PROTOCOL.md`.
- Typed `MediaAction` variants with readable names for the five confirmed media bytes.
- `DesktopController` with isolated Windows, Linux, and unsupported implementations plus an offline mock controller.
- Live CLI monitor processing with immediate ACKs, optional desktop control, and a stream wrapper that avoids new front-end dependencies.
- GUI desktop-media control toggle, named media events, and a visible Find Phone alert, with offline mock-controller tests.
- Local health snapshot storage with JSON Lines persistence, summaries, and CSV/JSON exporters in `openblaze-core`.
- CLI `sync-health`, `health-summary`, and `export-health` commands with a configurable local history file and text or JSON output.
- GUI `Sync Health` action that saves pedometer snapshots and displays the latest values and saved snapshot count.

### Fixed

- Corrected the declared minimum supported Rust version to 1.89.
- Use tool-specific volume delta formats in the Linux desktop controller: `5%+`/`5%-` for `wpctl` and `+5%`/`-5%` for the `pactl` fallback.
- Acknowledge FitCloudPro data frames in the GUI monitor and ignore retransmitted L1 sequence numbers in both front ends, with automatic CLI acknowledgements when `--control-desktop` is set.
