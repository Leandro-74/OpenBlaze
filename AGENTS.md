# OpenBlaze project rules

## Stack

Rust workspace, edition 2024, resolver 2.

| Crate | Purpose |
| --- | --- |
| `openblaze-core` | Models, FitCloudPro framing, and the `BleTransport` trait. |
| `openblaze-cli` | `scan` and `inspect` commands built with `clap`. |
| `openblaze-gui` | Desktop application built with `iced`. |

BLE access uses `btleplug` behind the `ble` feature of `openblaze-core`.

## Target systems

- Windows 10 and 11, using WinRT through `btleplug`.
- Linux, with Arch Linux as the reference distribution, using BlueZ over D-Bus.

Both systems are supported. Record the verification state of each one in [docs/STATUS.md](docs/STATUS.md). Do not assume a system works without a record.

## Issue tracking

Issue-tracked: yes. Labels: `bug`, `enhancement`, `documentation`.

## Commands

Run from the repository root. Commands are the same on both systems unless noted.

Format, lint, and test:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Build and run:

```bash
cargo build --workspace
cargo run -p openblaze-cli -- scan
cargo run -p openblaze-cli -- inspect --address AA:BB:CC:DD:EE:FF
cargo run -p openblaze-gui
```

Tests must not require a Bluetooth adapter. CLI and GUI runs do.

### Windows

Use PowerShell. No extra packages are needed beyond the Rust toolchain.

### Linux

Install the build prerequisites first:

```bash
# Arch Linux
sudo pacman -S --needed base-devel pkg-config dbus

# Debian and Ubuntu
sudo apt install build-essential pkg-config libdbus-1-dev
```

## Project invariants

- Keep `openblaze-core` free of `clap` and `iced`.
- Keep hardware access behind the `ble` feature so tests run offline.
- Keep Windows and Linux support. Never remove one path to fix the other.
- Use `std::path` types and relative paths in committed files.
- Keep protocol claims in [docs/PROTOCOL.md](docs/PROTOCOL.md) tied to observed evidence.

## Documentation

Start at [docs/INDEX.md](docs/INDEX.md).
