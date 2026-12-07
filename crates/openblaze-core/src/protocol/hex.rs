//! Hex parsing and formatting helpers.
//!
//! These helpers avoid a dedicated hex crate so the core keeps its approved
//! dependency set.

use crate::error::{Error, Result};

/// Parses hexadecimal input into bytes.
///
/// Whitespace, `:`, `-`, `_`, and `,` are ignored as separators. The input
/// must contain an even number of hexadecimal digits. An empty input returns
/// an empty vector.
///
/// # Errors
///
/// Returns [`Error::Protocol`] for an odd number of digits or a non-hex
/// character.
pub fn parse_hex_bytes(input: &str) -> Result<Vec<u8>> {
    let digits: String = input
        .chars()
        .filter(|character| {
            !character.is_ascii_whitespace() && !matches!(character, ':' | '-' | '_' | ',')
        })
        .collect();

    if digits.is_empty() {
        return Ok(Vec::new());
    }

    if let Some(character) = digits
        .chars()
        .find(|character| !character.is_ascii_hexdigit())
    {
        return Err(Error::Protocol(format!(
            "invalid hex character '{character}'"
        )));
    }

    if !digits.len().is_multiple_of(2) {
        return Err(Error::Protocol(
            "hex input must contain an even number of digits".to_string(),
        ));
    }

    let mut bytes = Vec::with_capacity(digits.len() / 2);
    for index in (0..digits.len()).step_by(2) {
        let pair = &digits[index..index + 2];
        let byte = u8::from_str_radix(pair, 16)
            .map_err(|_| Error::Protocol(format!("invalid hex byte '{pair}'")))?;
        bytes.push(byte);
    }
    Ok(bytes)
}

/// Formats bytes as uppercase hexadecimal separated by spaces.
#[must_use]
pub fn format_hex_bytes(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Returns a printable UTF-8 preview, or `None` for empty, invalid, or
/// control-character data.
#[must_use]
pub fn printable_preview(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    if text.is_empty() || text.chars().any(char::is_control) {
        return None;
    }
    Some(text.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_compact_hex() {
        assert_eq!(
            parse_hex_bytes("AABBCC").expect("hex"),
            vec![0xAA, 0xBB, 0xCC]
        );
        assert_eq!(
            parse_hex_bytes("aabbcc").expect("hex"),
            vec![0xAA, 0xBB, 0xCC]
        );
    }

    #[test]
    fn parses_separated_hex() {
        assert_eq!(
            parse_hex_bytes("AA:BB CC-DD_EE,FF").expect("hex"),
            vec![0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0xFF]
        );
    }

    #[test]
    fn parses_empty_input() {
        assert!(parse_hex_bytes("   ").expect("hex").is_empty());
    }

    #[test]
    fn rejects_odd_digit_count() {
        assert!(parse_hex_bytes("AAB").is_err());
    }

    #[test]
    fn rejects_invalid_character() {
        assert!(parse_hex_bytes("AAZZ").is_err());
    }

    #[test]
    fn formats_uppercase_with_spaces() {
        assert_eq!(format_hex_bytes(&[0x00, 0x0A, 0xFF]), "00 0A FF");
        assert_eq!(format_hex_bytes(&[]), "");
    }

    #[test]
    fn preview_accepts_printable_utf8() {
        assert_eq!(
            printable_preview(b"OpenBlaze"),
            Some("OpenBlaze".to_string())
        );
        assert_eq!(
            printable_preview("relógio".as_bytes()),
            Some("relógio".to_string())
        );
    }

    #[test]
    fn preview_rejects_non_printable_data() {
        assert!(printable_preview(&[]).is_none());
        assert!(printable_preview(&[0x00, 0x01]).is_none());
        assert!(printable_preview(&[0xFF, 0xFE]).is_none());
    }
}
