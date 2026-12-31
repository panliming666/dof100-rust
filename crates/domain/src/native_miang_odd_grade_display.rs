//! Read-only original Miang odd-option grade metadata arithmetic.
//! The source uses this grade in dismantle cost calculation; this helper
//! does not compute a cost or authorize any operation.
//! No compass, relic, item, character, reward, route or permission is
//! created or changed. Input numbers must be independently read from the
//! source catalog and an existing observation.

/// Source option range, grade subdivision and already observed value.
/// No item code or actual equipment state is accepted by this calculation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedOddGrade {
    pub minimum: i32,
    pub maximum: i32,
    pub value: i32,
    pub separation: u16,
}

/// Exact integer interval convention in fixed C# MiangCatalog.OddGrade for
/// valid source option metadata. A grade of zero is a legitimate source
/// result for an uncovered value, not an invented default grade.
/// Unsupported observations are not interpreted as valid grades.
pub fn describe_odd_grade(observed: ObservedOddGrade) -> Option<u16> {
    let min = i64::from(observed.minimum);
    let max = i64::from(observed.maximum);
    let value = i64::from(observed.value);
    let sep = i64::from(observed.separation);
    if sep == 0 || min > max || value < min || value > max {
        return None;
    }
    let mut result = 0;
    let mut current = min;
    for i in 1..=observed.separation {
        let index = i64::from(i);
        let (lo, hi) = if min >= 0 {
            if min == max {
                (min, max)
            } else {
                (max * (index - 1) / sep + min, max * index / sep)
            }
        } else {
            let lo = if current == 0 { 1 } else { current };
            let hi = lo + (max - min) / sep - 1;
            current = hi + 1;
            (lo, hi)
        };
        if (lo..=hi).contains(&value) {
            // Original traversal retains the last matching interval.
            result = i;
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grade(minimum: i32, maximum: i32, separation: u16, value: i32) -> Option<u16> {
        describe_odd_grade(ObservedOddGrade {
            minimum,
            maximum,
            separation,
            value,
        })
    }

    #[test]
    fn ordinary_positive_intervals_keep_last_boundary_match_and_source_gaps() {
        assert_eq!(grade(0, 100, 5, 0), Some(1));
        assert_eq!(grade(0, 100, 5, 20), Some(2));
        assert_eq!(grade(0, 100, 5, 100), Some(5));
        assert_eq!(grade(20, 100, 5, 20), Some(1));
        assert_eq!(grade(20, 100, 5, 21), Some(0));
        assert_eq!(grade(20, 100, 5, 40), Some(2));
        assert_eq!(grade(7, 7, 5, 7), Some(5));
    }

    #[test]
    fn signed_intervals_preserve_original_zero_skip_and_unknown_rejection() {
        assert_eq!(grade(-10, 10, 4, -10), Some(1));
        assert_eq!(grade(-10, 10, 4, -1), Some(2));
        assert_eq!(grade(-10, 10, 4, 0), Some(0));
        assert_eq!(grade(-10, 10, 4, 1), Some(3));
        assert_eq!(grade(-10, 10, 4, 10), Some(4));
        assert_eq!(grade(-10, 10, 0, 1), None);
        assert_eq!(grade(10, 0, 4, 1), None);
        assert_eq!(grade(0, 100, 5, 101), None);
    }
}
