//! Fixed-source hard expedition countdown display arithmetic, not eligibility.
//! fd72 AeternaCN.Hours.cs 344b0533, AeternaCN.World.Pvf.cs 41ff4c27.
//! An already observed active hard encounter has a presentation timestamp.
//! The source explicitly does not use this timestamp for selection. No event,
//! active encounter, clock, entrance, settlement or reward is created here.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HardDisplayError {
    UnknownGroup,
    UnknownObservation,
    InvalidObservation,
}

/// Compute only the source hard countdown label for an externally observed
/// current timestamp and source hard group. The label is not a deadline for
/// combat or an assertion that the supplied group is actually present.
pub fn observed_hard_display_until(
    group: u16,
    observed_unix_seconds: Option<i64>,
) -> Result<i32, HardDisplayError> {
    let minute = match group {
        105 | 103 => 0,
        107 => 10,
        101 => 20,
        109 => 30,
        111 => 40,
        113 => 50,
        _ => return Err(HardDisplayError::UnknownGroup),
    };
    let now = observed_unix_seconds.ok_or(HardDisplayError::UnknownObservation)?;
    // HardNotice obtains seconds from DateTimeOffset.UtcNow. Values
    // after 9999-12-31T23:59:59Z cannot be source observations.
    if !(0..=253_402_300_799).contains(&now) {
        return Err(HardDisplayError::InvalidObservation);
    }
    let offset = i128::from(minute) * 60;
    let duration = 1_200i128;
    // C# integer division truncates toward zero, including now < offset.
    // Widen before arithmetic so saturation never follows integer overflow.
    let until = ((i128::from(now) - offset) / duration + 1) * duration + offset;
    Ok(until.min(i128::from(i32::MAX)) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_offsets_and_consecutive_display_intervals() {
        // Fixed detached input scalars; not a clock or encounter.
        let now = 1_800_000_000;
        for (group, expected) in [
            (105, 1_800_001_200),
            (107, 1_800_000_600),
            (101, 1_800_001_200),
            (109, 1_800_000_600),
            (111, 1_800_001_200),
            (113, 1_800_000_600),
            (103, 1_800_001_200),
        ] {
            assert_eq!(observed_hard_display_until(group, Some(now)), Ok(expected));
        }
        assert_eq!(
            observed_hard_display_until(107, Some(now + 599)),
            Ok(1_800_000_600)
        );
        assert_eq!(
            observed_hard_display_until(107, Some(now + 600)),
            Ok(1_800_001_800)
        );
        assert_eq!(observed_hard_display_until(107, Some(0)), Ok(1800));
    }

    #[test]
    fn unknown_or_invalid_observations_never_produce_labels() {
        assert_eq!(
            observed_hard_display_until(102, Some(1_800_000_000)),
            Err(HardDisplayError::UnknownGroup)
        );
        assert_eq!(
            observed_hard_display_until(101, None),
            Err(HardDisplayError::UnknownObservation)
        );
        assert_eq!(
            observed_hard_display_until(101, Some(-1)),
            Err(HardDisplayError::InvalidObservation)
        );
        for time in [i64::from(i32::MAX), 253_402_300_799] {
            assert_eq!(observed_hard_display_until(101, Some(time)), Ok(i32::MAX));
        }
        for time in [253_402_300_800, i64::MAX] {
            assert_eq!(
                observed_hard_display_until(101, Some(time)),
                Err(HardDisplayError::InvalidObservation)
            );
        }
    }
}
