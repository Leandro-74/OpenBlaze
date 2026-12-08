# FitCloudPro protocol notes

This document records what is known about the protocol used by the Zeblaze GTR 3 Pro and other FitCloudPro devices. It is a living document. Every claim includes how it was observed so other people can reproduce it.

## Reference device

| Item | Value |
| --- | --- |
| Model | Zeblaze GTR 3 Pro |
| SoC | Realtek RTL8763EW |
| Bluetooth | BLE 5.2 |
| Display | 1.43 inch AMOLED, 466 x 466 pixels |
| Sensors | HX3605 heart rate and SpO2, 3-axis accelerometer and gyroscope |
| Battery | 260 mAh |
| Vendor app | FitCloudPro (Topstep) |

The RTL8763EW matters for watchface and firmware work. Realtek variants do not share the Bluetrum update flow.

## Status

The GATT profile and the L1/L2 framing below were observed on a physical Zeblaze GTR 3 Pro on 2026-12-08 with `openblaze-cli` on Windows. The observation used `read --all-readable`, `monitor` on `0000ff03-0000-1000-8000-00805f9b34fb`, and live watch events. The device address is deliberately omitted and must never be committed. Use a fictitious placeholder such as `AA:BB:CC:DD:EE:FF` in examples.

No personal health measurement from the watch is recorded in this repository.

## Observed GATT profile

The watch exposes six services. Service UUIDs use the Realtek base `3c17-d293-8e48-14fe2e4da212` for vendor services, while several characteristics inside those services use the Bluetooth SIG base `0000-1000-8000-00805f9b34fb`. Do not assume a characteristic shares its service base.

| Service UUID | Role | Characteristics |
| --- | --- | --- |
| `000001ff-3c17-d293-8e48-14fe2e4da212` | FitCloudPro command service | `ff02`, `ff03`, `ff04` |
| `0000d0ff-3c17-d293-8e48-14fe2e4da212` | Realtek vendor information and OTA entry | `ffd1` through `fff5` |
| `00006287-3c17-d293-8e48-14fe2e4da212` | Realtek DFU and bulk transfer | `6387`, `6487` |
| `0000fee7-0000-1000-8000-00805f9b34fb` | WeChat Sport simple BLE protocol | `fea1`, `fec9` |
| `00001800-0000-1000-8000-00805f9b34fb` | Generic Access | `2a00`, `2a01`, `2a04`, `2aa6` |
| `00001801-0000-1000-8000-00805f9b34fb` | Generic Attribute | `2a05`, `2b3a` |

### FitCloudPro command service

| Characteristic UUID | Properties | Descriptors | Role |
| --- | --- | --- | --- |
| `0000ff02-0000-1000-8000-00805f9b34fb` | write | none | L1 frame write channel. |
| `0000ff03-0000-1000-8000-00805f9b34fb` | read, write-without-response, notify | `2902` | L1 frame notification channel. |
| `0000ff04-0000-1000-8000-00805f9b34fb` | read, write | none | Metadata channel. |

### Realtek vendor information and OTA entry

| Characteristic UUID | Properties | Role |
| --- | --- | --- |
| `0000ffd1-0000-1000-8000-00805f9b34fb` | write-without-response | OTA entry. Do not write without a verified firmware flow. |
| `0000ffd2-0000-1000-8000-00805f9b34fb` | read | Realtek device address. Treat the value as sensitive. |
| `0000ffd3-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. Read fails on Windows UWP. |
| `0000ffd4-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. Read fails on Windows UWP. |
| `0000ffe0-0000-1000-8000-00805f9b34fb` | read | Realtek image version and size table. |
| `0000ffe1-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. |
| `0000fff1-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. |
| `0000fff3-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. |
| `0000fff4-0000-1000-8000-00805f9b34fb` | read | Realtek image version and size table. |
| `0000fff5-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. |

### Realtek DFU and bulk transfer

| Characteristic UUID | Properties | Descriptors | Role |
| --- | --- | --- | --- |
| `00006387-3c17-d293-8e48-14fe2e4da212` | write-without-response | none | DFU data. Do not write. |
| `00006487-3c17-d293-8e48-14fe2e4da212` | write, notify | `2902` | DFU control and status. Do not write. |

### WeChat Sport

| Characteristic UUID | Properties | Descriptors | Role |
| --- | --- | --- | --- |
| `0000fea1-0000-1000-8000-00805f9b34fb` | read, notify | `2902` | Pedometer measurement. Confirmed on this device with flags `0x07`. |
| `0000fec9-0000-1000-8000-00805f9b34fb` | read | none | WeChat device address. Treat the value as sensitive. |

### Generic Access and Generic Attribute

| Characteristic UUID | Properties | Descriptors | Role |
| --- | --- | --- | --- |
| `00002a00-0000-1000-8000-00805f9b34fb` | read | none | Device Name. The advertised value is `GTR 3 Pro`. |
| `00002a01-0000-1000-8000-00805f9b34fb` | read | none | Appearance. |
| `00002a04-0000-1000-8000-00805f9b34fb` | read | none | Peripheral Preferred Connection Parameters. |
| `00002aa6-0000-1000-8000-00805f9b34fb` | read | none | Central Address Resolution. |
| `00002a05-0000-1000-8000-00805f9b34fb` | indicate | `2902` | Service Changed. |
| `00002b3a-0000-1000-8000-00805f9b34fb` | read | none | Database Hash. |

### Absent services

The watch does **not** expose the Bluetooth SIG Device Information service (`0x180A`) or the Battery service (`0x180F`). Do not assume battery or firmware data is available through those standard services.

### Read findings

- `0xFFD2` returns the Realtek device address. The repository must never include that value.
- `0xFEC9` returns the WeChat device address. The repository must never include that value.
- `0xFEA1` returns the WeChat pedometer payload. The physical watch reports all three optional fields (flags `0x07`).
- `0xFF03`, `0xFFD3`, and `0xFFD4` return a GATT read error on Windows UWP. These are notification or protected characteristics; use `monitor` instead of `read`.
- `0xFFE0` and `0xFFF4` expose Realtek image version and size tables.

## L1 frame (confirmed)

The watch sends the 8-byte L1 header in one BLE notification and the L2 payload in one or more following notifications. All multi-byte integers are big-endian.

| Offset | Size | Field | Rule |
| --- | --- | --- | --- |
| 0 | 1 | Magic | `0xAB` |
| 1 | 1 | Flags | `0x00` for a data frame; bit 4 (`0x10`) = ACK; bit 5 (`0x20`) = ERR; bits 0..3 = version (`0x00`) |
| 2..3 | 2 | Payload length | `u16` big-endian, length of the L2 payload |
| 4..5 | 2 | CRC | CRC-16/ARC of the L2 payload, big-endian |
| 6..7 | 2 | Sequence ID | `u16` big-endian, incremented for each packet |
| 8..8+N | N | Payload | L2 packet |

CRC-16/ARC parameters:

- polynomial `0x8005`
- initial value `0x0000`
- input reflected and output reflected
- final XOR `0x0000`

The checksum covers only the L2 payload, not the header. An ACK or ERR header with no payload carries CRC `0x0000`.

### Captured L1 vectors

The following L2 payloads and checksums were observed in the notification stream. They are protocol events, not health data.

| L2 payload | CRC | Sequence |
| --- | --- | --- |
| `07 00 03 00 01 02` | `A2 81` | `00 00` |
| `07 00 03 00 01 03` | `62 40` | `00 01` |
| `07 00 03 00 01 04` | `A0 01` | `00 02` |
| `07 00 03 00 01 06` | `61 80` | `00 03` |
| `07 00 03 00 01 05` | `60 C0` | `00 04` through `00 07` |
| `02 00 3C 00 00` | `CC B9` | `00 08` through `00 09` |

### ACK round-trip

The L1 ACK path is confirmed on the physical watch:

- `monitor --ack` decoded eight reassembled frames and sent eight L1 ACKs.
- `send-frame` written to `0xFF02` received an `L1 seq=0 ACK` on `0xFF03`.

This confirms bidirectional L1/L2 framing and CRC-16/ARC on real hardware.

### Retransmission

The watch retransmits an unacknowledged data frame with an unchanged L1 sequence number. Without an ACK, one Play/Pause press arrived repeatedly on `0xFF03`; writing the ACK for that sequence to `0xFF02` stops the retransmission.

Hosts must acknowledge every data frame and deduplicate repeated sequence numbers before acting on the decoded event. See [PITFALLS.md](PITFALLS.md) for the cause, fix, and regression-test guidance.

## L2 packet

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 1 | Command |
| 1 | 1 | Version |
| 2.. | variable | One or more key-value entries |

Each entry has:

| Offset | Size | Field |
| --- | --- | --- |
| 0 | 1 | Key |
| 1..2 | 2 | Value length, `u16` big-endian |
| 3..3+length | length | Value |

Observed events from the watch to the host:

| Command | Version | Key | Value | Meaning |
| --- | --- | --- | --- | --- |
| `0x07` | `0x00` | `0x03` | 1 byte | Media control pressed on the watch. See the action mapping below. |
| `0x02` | `0x00` | `0x3C` | empty | Device event, observed as a find-phone request. |

### Media action mapping

| Value | Action |
| --- | --- |
| `0x02` | Play/Pause |
| `0x03` | Next Track |
| `0x04` | Previous Track |
| `0x05` | Volume Up |
| `0x06` | Volume Down |

Other values remain unknown and are preserved as raw action bytes by the decoder.

## WeChat pedometer payload

The `0xFEA1` value follows the WeChat simple BLE protocol:

| Byte | Field |
| --- | --- |
| 0 | Flags |
| 1..3 | Steps, 24-bit little-endian |
| next 3 | Distance in meters, 24-bit little-endian, present when flag `0x02` is set |
| next 3 | Calories, 24-bit little-endian, present when flag `0x04` is set |

Flag values:

- `0x01`: steps are present and required.
- `0x02`: distance follows the steps field.
- `0x04`: calories follow the distance field when present, or the steps field otherwise.

The layout is confirmed on this device. No actual health measurement is recorded here. The parser in `openblaze-core` is covered by deterministic tests.

## Open questions

- The command identifier space beyond the two observed events.
- How the watch handles acknowledgements and retransmission for multi-chunk payloads.
- The authentication or pairing sequence, if any.
- The meaning of the Realtek vendor metadata characteristics.
- Watchface and firmware update framing for the RTL8763EW.

## Method

1. Run `openblaze-cli scan --name GTR` and confirm the watch appears with its advertised name.
2. Run `openblaze-cli inspect --name "GTR 3 Pro"` and save the output. Do not commit the device address.
3. Run `openblaze-cli monitor --name "GTR 3 Pro"` and trigger one watch action at a time.
4. Compare decoded L1/L2 frames with the action that was triggered.
5. Add confirmed findings to this document, with the date and the device firmware version.

## Known limitations

- The wider command space is not mapped yet.
- Captures from the official app are still needed for the command space.
- The project does not claim compatibility with other models until their dumps are collected.
