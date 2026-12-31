//! Source light-option fame contribution display only.
//! Fixed fd72 CharStore.LightUpgrade.cs LightFame and
//! GrowthDungeons.Fame.cs worn light observation. No item lookup, option
//! encoding, crafting, random roll, total fame, eligibility or state change.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedMatchingCraftGrade {
    KnownAbsent,
    Matching(i32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedLightOptions {
    /// Decoded observed source option levels, not a request or a packed value.
    pub levels: [u8; 3],
    /// Independent observation of the source reserved-field validation.
    pub source_reserved_field_zero: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedLightCraftFame {
    pub source_default_light_nonzero: Option<bool>,
    /// A matching observed worn-item change record only.
    pub matching_options: Option<ObservedLightOptions>,
    pub matching_craft_grade: Option<ObservedMatchingCraftGrade>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LightCraftContributionDisplay {
    pub first: u32,
    pub second: u32,
    pub third: u32,
    pub contribution_only: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LightCraftDisplayError {
    UnknownSourceMetadata,
    NotSourceLightItem,
    MissingMatchingOptions,
    InvalidSourceOption,
    UnknownCraftGrade,
}

pub fn observe_light_craft_contribution(
    observed: ObservedLightCraftFame,
) -> Result<LightCraftContributionDisplay, LightCraftDisplayError> {
    use LightCraftDisplayError::*;
    match observed.source_default_light_nonzero {
        None => return Err(UnknownSourceMetadata),
        Some(false) => return Err(NotSourceLightItem),
        Some(true) => {}
    }
    let options = observed.matching_options.ok_or(MissingMatchingOptions)?;
    if !options.source_reserved_field_zero
        || !options.levels.iter().all(|level| (1..=3).contains(level))
    {
        return Err(InvalidSourceOption);
    }
    let grade = match observed.matching_craft_grade.ok_or(UnknownCraftGrade)? {
        ObservedMatchingCraftGrade::KnownAbsent => 0,
        ObservedMatchingCraftGrade::Matching(grade) => grade,
    };
    let [a, b, c] = options.levels.map(|level| usize::from(level - 1));
    let first = [54, 71, 91][a];
    let second = if grade >= 6 { [9, 12, 15][b] } else { 0 };
    let third = if grade >= 7 { [6, 8, 10][c] } else { 0 };
    Ok(LightCraftContributionDisplay {
        first,
        second,
        third,
        contribution_only: first + second + third,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observed(levels: [u8; 3], grade: i32) -> ObservedLightCraftFame {
        ObservedLightCraftFame {
            source_default_light_nonzero: Some(true),
            matching_options: Some(ObservedLightOptions {
                levels,
                source_reserved_field_zero: true,
            }),
            matching_craft_grade: Some(ObservedMatchingCraftGrade::Matching(grade)),
        }
    }

    #[test]
    fn all_source_option_combinations_and_grade_boundaries() {
        for a in 1u8..=3 {
            for b in 1u8..=3 {
                for c in 1u8..=3 {
                    for grade in [0, 5, 6, 7, 8] {
                        let out =
                            observe_light_craft_contribution(observed([a, b, c], grade)).unwrap();
                        let first = [54, 71, 91][usize::from(a - 1)];
                        let second = if grade >= 6 {
                            [9, 12, 15][usize::from(b - 1)]
                        } else {
                            0
                        };
                        let third = if grade >= 7 {
                            [6, 8, 10][usize::from(c - 1)]
                        } else {
                            0
                        };
                        assert_eq!(
                            out,
                            LightCraftContributionDisplay {
                                first,
                                second,
                                third,
                                contribution_only: first + second + third,
                            }
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn missing_grade_is_not_assumed_but_known_absent_uses_source_zero() {
        let input = observed([3, 3, 3], 7);
        assert_eq!(
            observe_light_craft_contribution(ObservedLightCraftFame {
                matching_craft_grade: Some(ObservedMatchingCraftGrade::KnownAbsent),
                ..input
            })
            .unwrap()
            .contribution_only,
            91
        );
        assert_eq!(
            observe_light_craft_contribution(ObservedLightCraftFame {
                matching_craft_grade: None,
                ..input
            }),
            Err(LightCraftDisplayError::UnknownCraftGrade)
        );
    }

    #[test]
    fn absent_source_or_unmatched_and_invalid_options_do_not_invent_display() {
        let input = observed([1, 2, 3], 7);
        assert_eq!(
            observe_light_craft_contribution(ObservedLightCraftFame {
                source_default_light_nonzero: None,
                ..input
            }),
            Err(LightCraftDisplayError::UnknownSourceMetadata)
        );
        assert_eq!(
            observe_light_craft_contribution(ObservedLightCraftFame {
                source_default_light_nonzero: Some(false),
                ..input
            }),
            Err(LightCraftDisplayError::NotSourceLightItem)
        );
        assert_eq!(
            observe_light_craft_contribution(ObservedLightCraftFame {
                matching_options: None,
                ..input
            }),
            Err(LightCraftDisplayError::MissingMatchingOptions)
        );
        assert_eq!(
            observe_light_craft_contribution(observed([0, 2, 3], 7)),
            Err(LightCraftDisplayError::InvalidSourceOption)
        );
        assert_eq!(
            observe_light_craft_contribution(observed([1, 2, 4], 7)),
            Err(LightCraftDisplayError::InvalidSourceOption)
        );
        assert_eq!(
            observe_light_craft_contribution(ObservedLightCraftFame {
                matching_options: Some(ObservedLightOptions {
                    levels: [1, 2, 3],
                    source_reserved_field_zero: false,
                }),
                ..input
            }),
            Err(LightCraftDisplayError::InvalidSourceOption)
        );
    }
}
