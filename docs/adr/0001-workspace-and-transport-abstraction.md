# 0001 - Workspace with a transport abstraction

- Status: Accepted
- Date: 2026-12-07

## Context

OpenBlaze needs a command-line tool and a desktop application that share BLE discovery, GATT inspection, and, later, the FitCloudPro protocol. The BLE stack differs between Windows (WinRT) and Linux (BlueZ over D-Bus). Unit tests and CI must run without a Bluetooth adapter.

A single binary would mix user interface code, platform code, and protocol code. That makes the protocol hard to test and ties reusable logic to one front end.

## Decision

Use a Cargo workspace with three crates:

- `openblaze-core` for models, protocol framing, and the `BleTransport` trait;
- `openblaze-cli` for the command-line interface;
- `openblaze-gui` for the `iced` desktop application.

`BleTransport` is an object-safe asynchronous trait. It returns boxed futures and uses only core types. The `btleplug` implementation sits behind the `ble` feature. Tests use a mock transport.

## Consequences

- Protocol and model tests run on any machine, including CI without Bluetooth.
- Both front ends exercise the same API, so behavior stays consistent.
- One more layer exists between a front end and `btleplug`; changes to the platform stack stay in one adapter.
- Boxed futures add a small allocation per call. This is irrelevant next to BLE latency.
- A new front end can be added without touching platform code.

## Alternatives considered

**Two crates (library plus one binary).** Simpler at first, but the GUI and CLI would either share a binary or duplicate setup code.

**Platform-specific traits behind `cfg`.** This would expose WinRT and BlueZ details to both front ends. The abstraction boundary would move upward and tests would need platform stubs.

**`async-trait` crate.** It solves the same problem, but native boxed futures avoid another dependency. The trait is small, so the boilerplate is acceptable.
