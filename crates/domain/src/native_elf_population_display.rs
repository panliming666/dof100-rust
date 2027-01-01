//! Read-only population display arithmetic, fixed CN100 fd72.
//! Activities03/GameServer.ElfDefense03.cs (b04e611bf0fede7cc22eae5a4c22b52cc84406ed)
//! and ElfDefenseTable.Pvf.cs (17e66414c406adcae935ce2f1fdbf4379c1d2214).
//! No building, troop, research, placement, resource or admission state.

pub const SOURCE_INITIAL_POPULATION: i32 = 4;
pub const SOURCE_DISPLAY_CAP: i32 = 99;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedPopulationEffect {
    pub effect: u32,
    pub count: i32,
}

fn source_value(effect: u32) -> Option<i32> {
    match effect {
        13 | 16 => Some(2),
        14 => Some(3),
        15 => Some(4),
        _ => None,
    }
}

/// The caller supplies an independently observed complete list containing
/// only population effects, not buildings or selectable technology. A
/// known empty list describes the initial value; missing data does not.
/// Separate observed contributions can refer to the same effect.
/// Checked arithmetic rejects unsupported numeric overflow rather than
/// claiming equivalence for malformed values. No result determines if a
/// troop can be placed or a technology can be acquired.
pub fn describe_observed_population(effects: Option<&[ObservedPopulationEffect]>) -> Option<i32> {
    let mut population = SOURCE_INITIAL_POPULATION;
    for effect in effects? {
        if effect.count < 0 {
            return None;
        }
        let contribution = source_value(effect.effect)?.checked_mul(effect.count)?;
        population = population.checked_add(contribution)?;
    }
    Some(population.min(SOURCE_DISPLAY_CAP))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn effect(effect: u32, count: i32) -> ObservedPopulationEffect {
        ObservedPopulationEffect { effect, count }
    }

    #[test]
    fn initial_and_all_four_source_values() {
        assert_eq!(describe_observed_population(Some(&[])), Some(4));
        for (id, value) in [(13, 2), (14, 3), (15, 4), (16, 2)] {
            assert_eq!(
                describe_observed_population(Some(&[effect(id, 3)])),
                Some(4 + 3 * value)
            );
        }
        assert_eq!(
            describe_observed_population(Some(&[
                effect(13, 2),
                effect(14, 1),
                effect(15, 3),
                effect(16, 2),
                effect(13, 1),
            ])),
            Some(29)
        );
    }

    #[test]
    fn source_display_cap_does_not_skip_unknown_contributions() {
        for (effects, expected) in [
            ([effect(13, 47), effect(14, 0)], 98),
            ([effect(13, 46), effect(14, 1)], 99),
            ([effect(13, 48), effect(14, 0)], 99),
        ] {
            assert_eq!(describe_observed_population(Some(&effects)), Some(expected));
        }
        assert_eq!(
            describe_observed_population(Some(&[effect(13, 48), effect(99, 1)])),
            None
        );
    }

    #[test]
    fn incomplete_unknown_negative_or_overflow_is_not_a_display() {
        assert_eq!(describe_observed_population(None), None);
        for effects in [
            [effect(0, 1), effect(13, 0)],
            [effect(13, -1), effect(14, 0)],
            [effect(15, i32::MAX), effect(13, 0)],
            [effect(13, i32::MAX / 2), effect(14, 1)],
        ] {
            assert_eq!(describe_observed_population(Some(&effects)), None);
        }
    }
}
