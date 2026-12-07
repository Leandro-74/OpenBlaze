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

The GATT profile below was observed on a physical Zeblaze GTR 3 Pro on 2026-12-07 with `openblaze-cli inspect --name "GTR 3 Pro" --timeout 8 --json` on Windows. The device address is deliberately omitted and must never be committed. Use a fictitious placeholder such as `AA:BB:CC:DD:EE:FF` in examples.

The FitCloudPro frame envelope remains provisional. It is implemented in `openblaze-core` so the codec and its tests can evolve in one place. Traffic captures are still needed before the command layer can be written.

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
| `0000ff02-0000-1000-8000-00805f9b34fb` | write | none | Command write channel. |
| `0000ff03-0000-1000-8000-00805f9b34fb` | read, write-without-response, notify | `2902` | Response and notification channel. |
| `0000ff04-0000-1000-8000-00805f9b34fb` | read, write | none | Metadata channel. |

### Realtek vendor information and OTA entry

| Characteristic UUID | Properties | Role |
| --- | --- | --- |
| `0000ffd1-0000-1000-8000-00805f9b34fb` | write-without-response | OTA entry. Do not write without a verified firmware flow. |
| `0000ffd2-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. |
| `0000ffd3-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. |
| `0000ffd4-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. |
| `0000ffe0-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. |
| `0000ffe1-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. |
| `0000fff1-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. |
| `0000fff3-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. |
| `0000fff4-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. |
| `0000fff5-0000-1000-8000-00805f9b34fb` | read | Vendor metadata. |

### Realtek DFU and bulk transfer

| Characteristic UUID | Properties | Descriptors | Role |
| --- | --- | --- | --- |
| `00006387-3c17-d293-8e48-14fe2e4da212` | write-without-response | none | DFU data. Do not write. |
| `00006487-3c17-d293-8e48-14fe2e4da212` | write, notify | `2902` | DFU control and status. Do not write. |

### WeChat Sport

| Characteristic UUID | Properties | Descriptors | Role |
| --- | --- | --- | --- |
| `0000fea1-0000-1000-8000-00805f9b34fb` | read, notify | `2902` | Pedometer measurement. |
| `0000fec9-0000-1000-8000-00805f9b34fb` | read | none | Device address in the WeChat protocol. Treat the value as sensitive. |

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

Example: `01 10 27 00` decodes to 10,000 steps. This example comes from the public protocol description; it is not a capture from this watch. The parser in `openblaze-core` uses this layout and is covered by deterministic tests.

## Frame envelope (provisional)

All multi-byte integers are little-endian.

| Offset | Size | Field | Value |
| --- | --- | --- | --- |
| 0 | 1 | Magic first byte | `0xA5` |
| 1 | 1 | Magic second byte | `0x5A` |
| 2 | 1 | Version | `0x01` |
| 3 | 1 | Command | Command identifier. |
| 4 | 1 | Sequence | Sender sequence number, wraps at 255. |
| 5 | 2 | Payload length | Number of payload bytes. |
| 7 | n | Payload | Command data. |
| 7 + n | 1 | Checksum | Sum of bytes from offset 2 to the end of the payload, modulo 256. |

Limits:

- Maximum payload length: 512 bytes.
- A frame with an unknown version, a short buffer, a bad magic, or a bad checksum is rejected.
- The decoder does not resynchronize on garbage input; callers discard the buffer and reconnect.

The envelope is intentionally simple. The real vendor protocol may use a different magic, a different checksum, or a length that includes the header. Captured traffic will decide.

## Open questions

- Whether the watch fragments messages above the negotiated MTU.
- The command identifier space and the meaning of each payload.
- Whether the checksum is a sum, a CRC, or a vendor-specific value.
- The authentication or pairing sequence, if any.
- The meaning of the Realtek vendor metadata characteristics.
- Watchface and firmware update framing for the RTL8763EW.

## Method

1. Run `openblaze-cli scan --name GTR` and confirm the watch appears with its advertised name.
2. Run `openblaze-cli inspect --name "GTR 3 Pro"` and save the output. Do not commit the device address.
3. Enable notifications on the notify characteristic in a controlled test.
4. Trigger one action in the official app at a time and record the bytes.
5. Add confirmed findings to this document, with the date and the device firmware version.

## Known limitations

- The codec covers the envelope only. It does not interpret commands.
- The pedometer layout is documented from the public WeChat protocol, not from a capture of this watch.
- Captures from the official app are needed before the command layer can be written.
- The project does not claim compatibility with other models until their dumps are collected.
