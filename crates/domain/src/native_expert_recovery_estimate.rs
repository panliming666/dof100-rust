//! Deterministic base-count observation from the original ExpertJobs.Recover.
//! This excludes random experience, extra materials, the disassembly operation,
//! and all grants. Caller facts must already have been independently verified.

const MACHINE_RATES_HUNDREDTHS: [[u32; 8]; 7] = [
    [72, 99, 5, 120, 135, 54, 108, 135],
    [81, 108, 5, 130, 144, 59, 117, 144],
    [99, 126, 6, 139, 153, 63, 126, 153],
    [108, 135, 6, 148, 162, 68, 135, 162],
    [117, 144, 7, 157, 171, 72, 144, 171],
    [126, 153, 7, 162, 180, 77, 153, 180],
    [135, 162, 7, 167, 180, 81, 162, 180],
];
const DURABILITY_CAP: [i32; 11] = [300, 300, 300, 300, 300, 300, 300, 400, 500, 600, 700];

/// Facts for an already identified current owner's ordinary existing machine
/// and held item, not facts manufactured by the estimate or an admission check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExistingMachineRecoveryFacts {
    pub current_owner: Option<bool>,
    pub ordinary_held_item_verified: Option<bool>,
    pub profession: u8,
    pub profession_rank: u8,
    pub machine_rank: u8,
    pub durability: i32,
    pub rarity: i32,
    pub worn_slot: i32,
    pub sale_price: i32,
    pub original_price: i32,
}

/// Count only (no asset production or eligibility implied).
pub fn observe_existing_machine_base_count(facts: ExistingMachineRecoveryFacts) -> Option<u32> {
    if facts.current_owner != Some(true)
        || facts.ordinary_held_item_verified != Some(true)
        || facts.profession != 3
        || !(1..=11).contains(&facts.machine_rank)
        || !(facts.machine_rank..=11).contains(&facts.profession_rank)
        || !(1..=DURABILITY_CAP[usize::from(facts.machine_rank - 1)]).contains(&facts.durability)
        || !(0..=7).contains(&facts.rarity)
        || facts.worn_slot < 0
    {
        return None;
    }
    // C# uses decimal literals with at most two fractional digits.
    // For nonnegative i32 price the exact denominator is 15000, and
    // all numerators fit u64. Integer division gives the same floor.
    let price = if facts.sale_price >= 0 {
        facts.sale_price
    } else {
        facts.original_price.max(0)
    };
    let rank = usize::from(facts.machine_rank.min(7) - 1);
    let scale = MACHINE_RATES_HUNDREDTHS[rank][facts.rarity as usize];
    let count = (u64::try_from(price).ok()? * u64::from(scale) / 15_000).max(1);
    u32::try_from(count).ok()
}

/// Independently observed current-owner facts for the known ordinary extractor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExistingAlchemyExtractorRecoveryFacts {
    pub current_owner: Option<bool>,
    pub ordinary_held_item_verified: Option<bool>,
    pub ordinary_held_tool_verified: Option<bool>,
    pub profession: u8,
    pub profession_rank: u8,
    pub character_level: u8,
    pub tool: u32,
    pub rarity: i32,
    pub worn_slot: i32,
    pub sale_price: i32,
    pub original_price: i32,
}

/// Deterministic count only; does not perform an extraction or establish eligibility.
pub fn observe_existing_alchemy_extractor_base_count(
    facts: ExistingAlchemyExtractorRecoveryFacts,
) -> Option<u32> {
    use crate::native_extractor_metadata::{original_extractor_rate, original_extractor_tool};
    if facts.current_owner != Some(true)
        || facts.ordinary_held_item_verified != Some(true)
        || facts.ordinary_held_tool_verified != Some(true)
        || facts.tool != 2600463
        || facts.profession != 2
        || facts.profession_rank != 1
        || !(1..=100).contains(&facts.character_level)
        || !(0..=7).contains(&facts.rarity)
        || facts.worn_slot < 0
    {
        return None;
    }
    let tool = original_extractor_tool(facts.tool)?;
    if tool.profession != u32::from(facts.profession)
        || tool.rank != u32::from(facts.profession_rank)
        || u32::from(facts.character_level) < tool.min_level
    {
        return None;
    }
    let rate = original_extractor_rate(facts.tool, u32::try_from(facts.rarity).ok()?)?;
    let price = if facts.sale_price >= 0 {
        facts.sale_price
    } else {
        facts.original_price.max(0)
    };
    // The original decimal rate's denominator is 10000 and Recover divides by 150.
    let count = (u64::try_from(price).ok()? * u64::from(rate.scale_per_10000) / 1_500_000).max(1);
    u32::try_from(count).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> ExistingMachineRecoveryFacts {
        ExistingMachineRecoveryFacts {
            current_owner: Some(true),
            ordinary_held_item_verified: Some(true),
            profession: 3,
            profession_rank: 11,
            machine_rank: 1,
            durability: 1,
            rarity: 0,
            worn_slot: 14,
            sale_price: 1000,
            original_price: 10000,
        }
    }

    #[test]
    fn source_decimal_complete_residue_classes_and_price_fallback() {
        let mut digest = 14_695_981_039_346_656_037u64;
        let mut record = |value| {
            digest = (digest ^ u64::from(value)).wrapping_mul(1_099_511_628_211);
        };
        for rank in 1..=11 {
            for rarity in 0..=7 {
                let facts = ExistingMachineRecoveryFacts {
                    machine_rank: rank,
                    rarity,
                    ..base()
                };
                // Every residue of the denominator and i32 upper boundaries.
                for sale_price in 0..15_000 {
                    record(
                        observe_existing_machine_base_count(ExistingMachineRecoveryFacts {
                            sale_price,
                            ..facts
                        })
                        .unwrap(),
                    );
                }
                for (sale_price, original_price) in [
                    (0, i32::MAX),
                    (-1, i32::MAX),
                    (i32::MAX, 0),
                    (-1, -1),
                    (-1, 15000),
                    (-1, 14999),
                    (-1, 15001),
                ] {
                    record(
                        observe_existing_machine_base_count(ExistingMachineRecoveryFacts {
                            sale_price,
                            original_price,
                            ..facts
                        })
                        .unwrap(),
                    );
                }
            }
        }
        // Matched by the pinned C# decimal source-only oracle.
        assert_eq!(digest, 0x53658f72b3880155);
        assert_eq!(observe_existing_machine_base_count(base()), Some(4));
        assert_eq!(
            observe_existing_machine_base_count(ExistingMachineRecoveryFacts {
                sale_price: 0,
                ..base()
            }),
            Some(1)
        );
        assert_eq!(
            observe_existing_machine_base_count(ExistingMachineRecoveryFacts {
                sale_price: -1,
                ..base()
            }),
            Some(48)
        );
    }

    #[test]
    fn refuses_unverified_or_invalid_existing_machine_observation() {
        let f = base();
        for facts in [
            ExistingMachineRecoveryFacts {
                current_owner: None,
                ..f
            },
            ExistingMachineRecoveryFacts {
                current_owner: Some(false),
                ..f
            },
            ExistingMachineRecoveryFacts {
                ordinary_held_item_verified: None,
                ..f
            },
            ExistingMachineRecoveryFacts {
                ordinary_held_item_verified: Some(false),
                ..f
            },
            ExistingMachineRecoveryFacts { profession: 1, ..f },
            ExistingMachineRecoveryFacts {
                machine_rank: 0,
                ..f
            },
            ExistingMachineRecoveryFacts {
                machine_rank: 12,
                ..f
            },
            ExistingMachineRecoveryFacts {
                profession_rank: 0,
                ..f
            },
            ExistingMachineRecoveryFacts {
                profession_rank: 12,
                ..f
            },
            ExistingMachineRecoveryFacts { durability: 0, ..f },
            ExistingMachineRecoveryFacts {
                durability: 301,
                ..f
            },
            ExistingMachineRecoveryFacts { rarity: -1, ..f },
            ExistingMachineRecoveryFacts { rarity: 8, ..f },
            ExistingMachineRecoveryFacts { worn_slot: -1, ..f },
        ] {
            assert_eq!(observe_existing_machine_base_count(facts), None);
        }
    }

    fn extractor() -> ExistingAlchemyExtractorRecoveryFacts {
        ExistingAlchemyExtractorRecoveryFacts {
            current_owner: Some(true),
            ordinary_held_item_verified: Some(true),
            ordinary_held_tool_verified: Some(true),
            profession: 2,
            profession_rank: 1,
            character_level: 30,
            tool: 2600463,
            rarity: 0,
            worn_slot: 14,
            sale_price: 1_500_000,
            original_price: 0,
        }
    }

    #[test]
    fn original_alchemy_extractor_decimal_counts_and_boundaries() {
        let base = extractor();
        for (rarity, scale) in [
            (0, 110u32),
            (1, 220),
            (2, 330),
            (3, 440),
            (5, 400),
            (6, 440),
        ] {
            let facts = ExistingAlchemyExtractorRecoveryFacts { rarity, ..base };
            assert_eq!(
                observe_existing_alchemy_extractor_base_count(facts),
                Some(scale)
            );
            let threshold = 3_000_000_u32.div_ceil(scale) as i32;
            for (sale_price, expected) in [(0, 1), (threshold - 1, 1), (threshold, 2)] {
                assert_eq!(
                    observe_existing_alchemy_extractor_base_count(
                        ExistingAlchemyExtractorRecoveryFacts {
                            sale_price,
                            original_price: i32::MAX,
                            ..facts
                        }
                    ),
                    Some(expected)
                );
            }
            for (sale_price, original_price, expected) in [
                (-1, 1_500_000, scale),
                (-1, -1, 1),
                (-1, 0, 1),
                (
                    i32::MAX,
                    0,
                    ((i32::MAX as u64 * u64::from(scale)) / 1_500_000) as u32,
                ),
            ] {
                assert_eq!(
                    observe_existing_alchemy_extractor_base_count(
                        ExistingAlchemyExtractorRecoveryFacts {
                            sale_price,
                            original_price,
                            ..facts
                        }
                    ),
                    Some(expected)
                );
            }
        }
        assert_eq!(
            observe_existing_alchemy_extractor_base_count(ExistingAlchemyExtractorRecoveryFacts {
                rarity: 3,
                sale_price: i32::MAX,
                ..base
            }),
            Some(629_928)
        );
    }

    #[test]
    fn original_alchemy_extractor_no_unknown_or_unverified_existing_rows() {
        let base = extractor();
        for invalid in [
            ExistingAlchemyExtractorRecoveryFacts { rarity: 4, ..base },
            ExistingAlchemyExtractorRecoveryFacts { rarity: 7, ..base },
            ExistingAlchemyExtractorRecoveryFacts { rarity: -1, ..base },
            ExistingAlchemyExtractorRecoveryFacts { rarity: 8, ..base },
            ExistingAlchemyExtractorRecoveryFacts {
                worn_slot: -1,
                ..base
            },
            ExistingAlchemyExtractorRecoveryFacts {
                current_owner: None,
                ..base
            },
            ExistingAlchemyExtractorRecoveryFacts {
                current_owner: Some(false),
                ..base
            },
            ExistingAlchemyExtractorRecoveryFacts {
                ordinary_held_item_verified: None,
                ..base
            },
            ExistingAlchemyExtractorRecoveryFacts {
                ordinary_held_item_verified: Some(false),
                ..base
            },
            ExistingAlchemyExtractorRecoveryFacts {
                ordinary_held_tool_verified: None,
                ..base
            },
            ExistingAlchemyExtractorRecoveryFacts {
                ordinary_held_tool_verified: Some(false),
                ..base
            },
            ExistingAlchemyExtractorRecoveryFacts {
                profession: 1,
                ..base
            },
            ExistingAlchemyExtractorRecoveryFacts {
                profession_rank: 0,
                ..base
            },
            ExistingAlchemyExtractorRecoveryFacts {
                profession_rank: 2,
                ..base
            },
            ExistingAlchemyExtractorRecoveryFacts {
                character_level: 0,
                ..base
            },
            ExistingAlchemyExtractorRecoveryFacts {
                character_level: 101,
                ..base
            },
            ExistingAlchemyExtractorRecoveryFacts {
                tool: 2600464,
                ..base
            },
        ] {
            assert_eq!(observe_existing_alchemy_extractor_base_count(invalid), None);
        }
        assert_eq!(
            observe_existing_alchemy_extractor_base_count(base),
            Some(110)
        );
    }
}
