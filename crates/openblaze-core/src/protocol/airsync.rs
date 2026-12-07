//! Parser for the WeChat Sport pedometer value (`0xFEA1`).

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

/// The steps field is present and required.
pub const FLAG_STEPS: u8 = 0x01;
/// A distance field in meters follows the steps field.
pub const FLAG_DISTANCE: u8 = 0x02;
/// A calorie field follows the step and optional distance fields.
pub const FLAG_CALORIES: u8 = 0x04;

/// Decoded pedometer measurement.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pedometer {
    /// Step count.
    pub steps: u32,
    /// Distance in meters, when the payload includes it.
    pub distance_meters: Option<u32>,
    /// Calories, when the payload includes them.
    pub calories: Option<u32>,
}

/// Parses a WeChat pedometer payload.
///
/// The payload starts with a flag byte, followed by 24-bit little-endian
/// values in this order: steps (required), distance in meters (optional), and
/// calories (optional). Extra trailing bytes are ignored for forward
/// compatibility.
///
/// # Errors
///
/// Returns [`Error::Protocol`] when the payload is empty, omits the required
/// steps flag, or is truncated.
pub fn parse_pedometer(data: &[u8]) -> Result<Pedometer> {
    let flags = *data
        .first()
        .ok_or_else(|| Error::Protocol("pedometer payload is empty".to_string()))?;

    if flags & FLAG_STEPS == 0 {
        return Err(Error::Protocol(
            "pedometer payload is missing the steps flag".to_string(),
        ));
    }

    let mut offset = 1;
    let steps = read_u24(data, &mut offset, "steps")?;
    let distance_meters = if flags & FLAG_DISTANCE != 0 {
        Some(read_u24(data, &mut offset, "distance")?)
    } else {
        None
    };
    let calories = if flags & FLAG_CALORIES != 0 {
        Some(read_u24(data, &mut offset, "calories")?)
    } else {
        None
    };

    Ok(Pedometer {
        steps,
        distance_meters,
        calories,
    })
}

fn read_u24(data: &[u8], offset: &mut usize, field: &str) -> Result<u32> {
    let end = *offset + 3;
    let bytes = data.get(*offset..end).ok_or_else(|| {
        Error::Protocol(format!("pedometer payload is truncated: missing {field}"))
    })?;
    *offset = end;
    Ok(u32::from(bytes[0]) | (u32::from(bytes[1]) << 8) | (u32::from(bytes[2]) << 16))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_steps_only() {
        let pedometer = parse_pedometer(&[0x01, 0x10, 0x27, 0x00]).expect("payload should parse");
        assert_eq!(
            pedometer,
            Pedometer {
                steps: 10_000,
                distance_meters: None,
                calories: None,
            }
        );
    }

    #[test]
    fn parses_steps_and_distance() {
        let pedometer =
            parse_pedometer(&[0x03, 0x10, 0x27, 0x00, 0x64, 0x00, 0x00]).expect("payload");
        assert_eq!(pedometer.steps, 10_000);
        assert_eq!(pedometer.distance_meters, Some(100));
        assert_eq!(pedometer.calories, None);
    }

    #[test]
    fn parses_steps_and_calories_without_distance() {
        let pedometer =
            parse_pedometer(&[0x05, 0x10, 0x27, 0x00, 0xC8, 0x00, 0x00]).expect("payload");
        assert_eq!(pedometer.steps, 10_000);
        assert_eq!(pedometer.distance_meters, None);
        assert_eq!(pedometer.calories, Some(200));
    }

    #[test]
    fn parses_all_fields() {
        let pedometer =
            parse_pedometer(&[0x07, 0x10, 0x27, 0x00, 0x64, 0x00, 0x00, 0xC8, 0x00, 0x00])
                .expect("payload");
        assert_eq!(
            pedometer,
            Pedometer {
                steps: 10_000,
                distance_meters: Some(100),
                calories: Some(200),
            }
        );
    }

    #[test]
    fn parses_maximum_step_count() {
        let pedometer = parse_pedometer(&[0x01, 0xFF, 0xFF, 0xFF]).expect("payload");
        assert_eq!(pedometer.steps, 0x00FF_FFFF);
    }

    #[test]
    fn ignores_trailing_bytes() {
        let pedometer = parse_pedometer(&[0x01, 0x01, 0x00, 0x00, 0xAA, 0xBB]).expect("payload");
        assert_eq!(pedometer.steps, 1);
    }

    #[test]
    fn rejects_empty_payload() {
        assert!(parse_pedometer(&[]).is_err());
    }

    #[test]
    fn rejects_missing_steps_flag() {
        assert!(parse_pedometer(&[0x02, 0x01, 0x00, 0x00]).is_err());
    }

    #[test]
    fn rejects_truncated_steps() {
        assert!(parse_pedometer(&[0x01, 0x01, 0x00]).is_err());
    }

    #[test]
    fn rejects_truncated_distance() {
        assert!(parse_pedometer(&[0x03, 0x01, 0x00, 0x00, 0x64]).is_err());
    }

    #[test]
    fn rejects_truncated_calories() {
        assert!(parse_pedometer(&[0x04, 0x01, 0x00, 0x00, 0x64, 0x00]).is_err());
    }
}
