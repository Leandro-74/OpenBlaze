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

The protocol envelope below is provisional. It is implemented in `openblaze-core` so the codec and its tests can evolve in one place. The first task with a physical watch is to capture the GATT profile with `openblaze-cli inspect`, then replace provisional fields with observed bytes.

## Transport

The watch exposes a GATT server. The working assumption is one service for commands and notifications, with a write characteristic and a notify characteristic. The UUIDs are not confirmed yet.

| Role | UUID | Properties | Notes |
| --- | --- | --- | --- |
| Command service | TBD | - | Confirmed with `inspect`. |
| Write characteristic | TBD | Write or write without response | Confirmed with `inspect`. |
| Notify characteristic | TBD | Notify | Confirmed with `inspect`. |
| Device information service | `0x180A` | Read | Standard service, expected. |
| Battery service | `0x180F` | Read, notify | Standard service, expected. |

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

- Exact service and characteristic UUIDs.
- Whether the watch fragments messages above the negotiated MTU.
- The command identifier space and the meaning of each payload.
- Whether the checksum is a sum, a CRC, or a vendor-specific value.
- The authentication or pairing sequence, if any.
- Watchface and firmware update framing for the RTL8763EW.

## Method

1. Run `openblaze-cli scan` and confirm the watch appears with its advertised name.
2. Run `openblaze-cli inspect --address <address>` and save the output.
3. Enable notifications on the notify characteristic in a controlled test.
4. Trigger one action in the official app at a time and record the bytes.
5. Add confirmed findings to this document, with the date and the device firmware version.

## Known limitations

- The codec covers the envelope only. It does not interpret commands.
- Captures from the official app are needed before the command layer can be written.
- The project does not claim compatibility with other models until their dumps are collected.
