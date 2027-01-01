//! Fixed fd72 GrowthDungeons.Fame.cs / MiangCatalog.cs real-jade fame
//! component. Only independently observed worn-jade metadata is described.
//! No inventory, item generation, wear change, role, attribute write,
//! complete fame, qualification, or route permission is produced.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedRealJadeOption {
    Unknown,
    Missing,
    Source { id: u8, minimum: i32, maximum: i32 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedRealJadeRoll {
    pub id: u8,
    /// Source is a signed byte, not an unsigned option value.
    pub value: i8,
    /// Independently resolved original indexed option metadata.
    pub rule: ObservedRealJadeOption,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedWornRealJade {
    Unobserved,
    NoneWorn,
    MultipleWorn,
    Single {
        /// Known exact source record length, zero marker and matching item.
        source_shape_matches: Option<bool>,
        /// Independently observed original catalog Real flag.
        source_real: Option<bool>,
        rarity: Option<i32>,
        rolls: Option<[ObservedRealJadeRoll; 4]>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RealJadeFameComponent {
    Known(u16),
    MissingSourceValue,
    Unobserved,
}

/// Original rarity rank table, including the known source default.
fn rarity_rank(rarity: i32) -> usize {
    match rarity {
        3 => 2,
        6 => 3,
        4 => 4,
        _ => 1,
    }
}

/// One additive fame branch only. The actual source uses a single complete
/// real jade at its worn slot. The caller must already have observed that
/// exact existing collection; this helper cannot establish it.
pub fn observe_real_jade_fame(observed: ObservedWornRealJade) -> RealJadeFameComponent {
    use RealJadeFameComponent::*;
    let (source_shape_matches, source_real, rarity, rolls) = match observed {
        ObservedWornRealJade::Unobserved => return Unobserved,
        ObservedWornRealJade::NoneWorn => return Known(0),
        ObservedWornRealJade::MultipleWorn => return MissingSourceValue,
        ObservedWornRealJade::Single {
            source_shape_matches,
            source_real,
            rarity,
            rolls,
        } => (source_shape_matches, source_real, rarity, rolls),
    };
    if source_shape_matches == Some(false) || source_real == Some(false) {
        return MissingSourceValue;
    }
    let (Some(true), Some(true), Some(rarity), Some(rolls)) =
        (source_shape_matches, source_real, rarity, rolls)
    else {
        return Unobserved;
    };
    let rank = rarity_rank(rarity);
    let mut incomplete = false;
    for (index, roll) in rolls.iter().enumerate() {
        if index >= rank {
            if roll.id != 0 || roll.value != 0 {
                return MissingSourceValue;
            }
            continue;
        }
        if !(1..=48).contains(&roll.id) {
            return MissingSourceValue;
        }
        match roll.rule {
            ObservedRealJadeOption::Unknown => incomplete = true,
            ObservedRealJadeOption::Missing => return MissingSourceValue,
            ObservedRealJadeOption::Source {
                id,
                minimum,
                maximum,
            } => {
                if id != roll.id || !(minimum..=maximum).contains(&i32::from(roll.value)) {
                    return MissingSourceValue;
                }
            }
        }
    }
    if incomplete {
        Unobserved
    } else {
        Known((rank as u16) * 20)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(rarity: i32, count: usize) -> ObservedWornRealJade {
        let zero = ObservedRealJadeRoll {
            id: 0,
            value: 0,
            rule: ObservedRealJadeOption::Unknown,
        };
        let mut rolls = [zero; 4];
        for roll in rolls.iter_mut().take(count) {
            *roll = ObservedRealJadeRoll {
                id: 1,
                value: -50,
                rule: ObservedRealJadeOption::Source {
                    id: 1,
                    minimum: -50,
                    maximum: 50,
                },
            };
        }
        ObservedWornRealJade::Single {
            source_shape_matches: Some(true),
            source_real: Some(true),
            rarity: Some(rarity),
            rolls: Some(rolls),
        }
    }

    #[test]
    fn fixed_rarity_and_signed_roll_completeness_boundaries() {
        use RealJadeFameComponent::*;
        for (rarity, rank) in [(2, 1), (3, 2), (6, 3), (4, 4), (0, 1)] {
            assert_eq!(
                observe_real_jade_fame(sample(rarity, rank)),
                Known(rank as u16 * 20)
            );
            assert_eq!(
                observe_real_jade_fame(sample(rarity, rank - 1)),
                MissingSourceValue
            );
            if rank < 4 {
                assert_eq!(
                    observe_real_jade_fame(sample(rarity, rank + 1)),
                    MissingSourceValue
                );
            }
        }
        assert_eq!(
            observe_real_jade_fame(ObservedWornRealJade::NoneWorn),
            Known(0)
        );
        assert_eq!(
            observe_real_jade_fame(ObservedWornRealJade::MultipleWorn),
            MissingSourceValue
        );
        assert_eq!(
            observe_real_jade_fame(ObservedWornRealJade::Unobserved),
            Unobserved
        );
    }

    #[test]
    fn invalid_and_unobserved_jade_source_values_are_distinct() {
        use RealJadeFameComponent::*;
        let ObservedWornRealJade::Single { mut rolls, .. } = sample(2, 1) else {
            unreachable!()
        };
        let mut values = rolls.take().unwrap();
        let observed = |source_shape_matches, source_real, rolls| ObservedWornRealJade::Single {
            source_shape_matches,
            source_real,
            rarity: Some(2),
            rolls: Some(rolls),
        };
        assert_eq!(
            observe_real_jade_fame(observed(Some(false), Some(true), values)),
            MissingSourceValue
        );
        assert_eq!(
            observe_real_jade_fame(observed(Some(true), Some(false), values)),
            MissingSourceValue
        );
        assert_eq!(
            observe_real_jade_fame(observed(None, Some(true), values)),
            Unobserved
        );
        values[0].value = -51;
        assert_eq!(
            observe_real_jade_fame(observed(Some(true), Some(true), values)),
            MissingSourceValue
        );
        values[0].value = 50;
        assert_eq!(
            observe_real_jade_fame(observed(Some(true), Some(true), values)),
            Known(20)
        );
        values[0].value = 0;
        assert_eq!(
            observe_real_jade_fame(observed(Some(true), Some(true), values)),
            Known(20)
        );
        values[0].rule = ObservedRealJadeOption::Unknown;
        assert_eq!(
            observe_real_jade_fame(observed(Some(true), Some(true), values)),
            Unobserved
        );
        values[0].rule = ObservedRealJadeOption::Missing;
        assert_eq!(
            observe_real_jade_fame(observed(Some(true), Some(true), values)),
            MissingSourceValue
        );
        // The fixed public real-option directory contains exactly 48 rows.
        values[0].id = 49;
        values[0].rule = ObservedRealJadeOption::Source {
            id: 49,
            minimum: -50,
            maximum: 50,
        };
        assert_eq!(
            observe_real_jade_fame(observed(Some(true), Some(true), values)),
            MissingSourceValue
        );
    }
}
