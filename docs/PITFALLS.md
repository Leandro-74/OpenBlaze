# Pitfalls

Curated lessons from FitCloudPro reverse engineering and from building the desktop front ends.

## Unacknowledged data frames are retransmitted

### Cause

The Zeblaze GTR 3 Pro keeps retransmitting a data frame on `0xFF03` until the host writes an L1 ACK with that sequence number to `0xFF02`. A monitor that decodes frames but never writes ACKs leaves the watch retransmitting the same frame. If the host runs a desktop action for every received copy, one watch button press repeats the action.

The retransmission reuses the original sequence number. Without a sequence check, a host cannot tell a retransmission from a new event by payload alone.

### Fix

- Write `L1Frame::ack(sequence).encode()` to `0xFF02` for every decoded data frame, including retransmissions.
- Track the last handled data-frame sequence number and skip desktop dispatch when the same sequence arrives again. The frame is still acknowledged.
- Reset the tracker on connect, disconnect, and when monitoring starts, so a new session never suppresses its first event.
- The CLI enables ACKs automatically when `--control-desktop` is set; the GUI always acknowledges data frames while monitoring.

### Prevention

- Treat the ACK write as part of frame handling on every path that acts on watch events, not as an optional debug feature.
- Keep an offline regression test that feeds the same sequence twice and asserts one desktop action with one ACK per received frame.
- When adding a new front end or event consumer, reuse the same acknowledge-then-deduplicate flow.
