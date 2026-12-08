//! CRC-16/ARC (also known as CRC-16/IBM).
//!
//! Parameters: polynomial `0x8005`, initial value `0x0000`, reflected input
//! and output, final XOR `0x0000`.

/// Computes CRC-16/ARC over the input bytes.
#[must_use]
pub fn crc16_arc(data: &[u8]) -> u16 {
    let mut crc = 0x0000_u16;

    for byte in data {
        crc ^= u16::from(*byte);
        for _ in 0..8 {
            if crc & 1 != 0 {
                crc = (crc >> 1) ^ 0xA001;
            } else {
                crc >>= 1;
            }
        }
    }

    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_check_value() {
        assert_eq!(crc16_arc(b"123456789"), 0xBB3D);
        assert_eq!(crc16_arc(&[]), 0x0000);
    }
}
