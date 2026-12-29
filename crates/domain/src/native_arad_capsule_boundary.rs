//! Read-only arithmetic of the original Arad unit EXP cap. It neither
//! establishes a usable seat nor produces a new XP or capsule balance.

pub const SOURCE_UNIT_EXP_CAPS: [i32; 5] =
    [5_186_544, 9_076_452, 12_966_360, 15_559_632, 12_966_360];
pub const SOURCE_CAPSULE_STEP: u32 = 50_000;
pub const SOURCE_CAPSULE_LIMIT: u32 = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ObservedCapsuleBoundary {
    pub remaining_exp: u32,
    pub nonredundant_step_upper_bound: u32,
}

/// Only the mathematical distance and upper bound at an observed EXP value.
/// Full grade cap has distance/steps zero; malformed grade or EXP is unknown.
pub fn observe_capsule_boundary(grade: i32, observed_exp: i32) -> Option<ObservedCapsuleBoundary> {
    let index = usize::try_from(grade.checked_sub(1)?).ok()?;
    let cap = *SOURCE_UNIT_EXP_CAPS.get(index)?;
    if !(0..=cap).contains(&observed_exp) {
        return None;
    }
    let remaining_exp = u32::try_from(cap - observed_exp).ok()?;
    Some(ObservedCapsuleBoundary {
        remaining_exp,
        nonredundant_step_upper_bound: remaining_exp
            .div_ceil(SOURCE_CAPSULE_STEP)
            .min(SOURCE_CAPSULE_LIMIT),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_capsule_distance_boundaries() {
        for (index, cap) in SOURCE_UNIT_EXP_CAPS.into_iter().enumerate() {
            let grade = index as i32 + 1;
            for (distance, steps) in [(0, 0), (1, 1), (49_999, 1), (50_000, 1), (50_001, 2)] {
                let observation = observe_capsule_boundary(grade, cap - distance).unwrap();
                assert_eq!(observation.remaining_exp, distance as u32);
                assert_eq!(observation.nonredundant_step_upper_bound, steps);
            }
            assert!(observe_capsule_boundary(grade, -1).is_none());
            assert!(observe_capsule_boundary(grade, cap + 1).is_none());
        }
        for grade in [i32::MIN, 0, 6, i32::MAX] {
            assert!(observe_capsule_boundary(grade, 0).is_none());
        }
    }
}
