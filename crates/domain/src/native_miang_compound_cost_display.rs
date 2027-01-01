//! Source-fixed F213 detached compound cost display only.
//! MiangCatalog.RarityRank/GetCompoundCost, CharStore.Miang higher-rarity
//! selection, and the pinned miang-catalog.json.gz cost table. No held item,
//! result generation, material template selection, wallet or transaction.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedOddFamily {
    Virtual,
    Real,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedOddClass {
    pub family: ObservedOddFamily,
    pub rarity: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DisplayCostMode {
    Mixed,
    MaterialOnly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompoundCostDisplay {
    pub source_material_count: u32,
    pub source_gold_amount: u32,
}

fn rank(class: ObservedOddClass) -> Option<u8> {
    match (class.family, class.rarity) {
        (_, 2) => Some(1),
        (_, 3) => Some(2),
        (ObservedOddFamily::Real, 6) => Some(3),
        (ObservedOddFamily::Real, 4) => Some(4),
        _ => None,
    }
}

/// Detached display for two independently observed known classes. Equal
/// family and the original rarity ordering only determine the table row,
/// never whether a compound operation is permitted or how it would result.
pub fn describe_observed_compound_cost(
    first: Option<ObservedOddClass>,
    second: Option<ObservedOddClass>,
    mode: Option<DisplayCostMode>,
) -> Option<CompoundCostDisplay> {
    let (first, second, mode) = (first?, second?, mode?);
    if first.family != second.family {
        return None;
    }
    let higher = rank(first)?.max(rank(second)?);
    let (material, gold) = match (first.family, higher, mode) {
        (ObservedOddFamily::Real, 1, DisplayCostMode::Mixed) => (1, 5000),
        (ObservedOddFamily::Real, 1, DisplayCostMode::MaterialOnly) => (2, 0),
        (ObservedOddFamily::Real, 2, DisplayCostMode::Mixed) => (2, 10000),
        (ObservedOddFamily::Real, 2, DisplayCostMode::MaterialOnly) => (4, 0),
        (ObservedOddFamily::Real, 3, DisplayCostMode::Mixed) => (3, 15000),
        (ObservedOddFamily::Real, 3, DisplayCostMode::MaterialOnly) => (6, 0),
        (ObservedOddFamily::Real, 4, DisplayCostMode::Mixed) => (4, 20000),
        (ObservedOddFamily::Real, 4, DisplayCostMode::MaterialOnly) => (7, 0),
        (ObservedOddFamily::Virtual, 1, DisplayCostMode::Mixed) => (2, 2500),
        (ObservedOddFamily::Virtual, 1, DisplayCostMode::MaterialOnly) => (3, 0),
        (ObservedOddFamily::Virtual, 2, DisplayCostMode::Mixed) => (4, 5000),
        (ObservedOddFamily::Virtual, 2, DisplayCostMode::MaterialOnly) => (6, 0),
        _ => return None,
    };
    Some(CompoundCostDisplay {
        source_material_count: material,
        source_gold_amount: gold,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use DisplayCostMode::*;
    use ObservedOddFamily::*;

    #[test]
    fn fixed_original_all_twelve_cost_rows_and_ordered_pairs() {
        let real = [
            (2, (1, 5000), (2, 0)),
            (3, (2, 10000), (4, 0)),
            (6, (3, 15000), (6, 0)),
            (4, (4, 20000), (7, 0)),
        ];
        let virtual_rows = [(2, (2, 2500), (3, 0)), (3, (4, 5000), (6, 0))];
        for (family, rows) in [(Real, real.as_slice()), (Virtual, virtual_rows.as_slice())] {
            for (i, &(a, _, _)) in rows.iter().enumerate() {
                for (j, &(b, _, _)) in rows.iter().enumerate() {
                    let (_, mixed, material_only) = rows[i.max(j)];
                    for (mode, (material, gold)) in [(Mixed, mixed), (MaterialOnly, material_only)]
                    {
                        assert_eq!(
                            describe_observed_compound_cost(
                                Some(ObservedOddClass { family, rarity: a }),
                                Some(ObservedOddClass { family, rarity: b }),
                                Some(mode)
                            ),
                            Some(CompoundCostDisplay {
                                source_material_count: material,
                                source_gold_amount: gold
                            })
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn missing_unknown_or_cross_family_class_is_not_a_display() {
        let real = Some(ObservedOddClass {
            family: Real,
            rarity: 2,
        });
        let virtual_class = Some(ObservedOddClass {
            family: Virtual,
            rarity: 2,
        });
        assert!(describe_observed_compound_cost(real, virtual_class, Some(Mixed)).is_none());
        assert!(describe_observed_compound_cost(None, real, Some(Mixed)).is_none());
        assert!(describe_observed_compound_cost(real, None, Some(Mixed)).is_none());
        assert!(describe_observed_compound_cost(real, real, None).is_none());
        for (family, rarity) in [
            (Real, 0),
            (Real, 1),
            (Real, 5),
            (Real, 7),
            (Real, u8::MAX),
            (Virtual, 4),
            (Virtual, 6),
        ] {
            let unsupported = Some(ObservedOddClass { family, rarity });
            assert!(
                describe_observed_compound_cost(unsupported, unsupported, Some(MaterialOnly))
                    .is_none()
            );
        }
    }
}
