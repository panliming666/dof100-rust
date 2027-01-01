//! Original fd72 AmalgamationCN.Fame calculation for independently
//! observed existing source-valid fusion links. This does not validate
//! equipment admission, construct fusion/attributes, modify a role, or
//! calculate complete current fame or qualification.

/// A group-two part classification already resolved against the fixed
/// source Partner directory, in one of its five known link families.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedFusionLinkPart {
    Pants,
    Ring,
    Support,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedFusionPiece {
    Unobserved,
    GroupOne {
        primary: u8,
        secondary: u8,
    },
    GroupTwo {
        family: u8,
        part: ObservedFusionLinkPart,
    },
    GroupThree {
        primary: u8,
        secondary: u8,
    },
    GroupFour,
}

fn observed_option_tier(group_three: bool, value: u8) -> Option<usize> {
    if !(1..=18).contains(&value) {
        return None;
    }
    Some(usize::from(if group_three {
        (value - 1) / 6
    } else {
        (value - 1) % 3
    }))
}

fn partner(part: ObservedFusionLinkPart) -> ObservedFusionLinkPart {
    use ObservedFusionLinkPart::*;
    match part {
        Pants => Ring,
        Ring => Support,
        Support => Pants,
    }
}

/// Source first collects only existing links that match the worn item
/// and pass its independent Valid/Match checks. This function consumes
/// that complete observed list, not proposed links or an authorization
/// predicate. A missing classification/option returns no subtotal.
pub fn observe_amalgamation_fame(
    observed_valid_links: Option<&[ObservedFusionPiece]>,
) -> Option<u16> {
    use ObservedFusionPiece::*;
    let pieces = observed_valid_links?;
    if pieces.len() > 13 {
        return None;
    }
    let group_two_count = pieces
        .iter()
        .filter(|p| matches!(p, GroupTwo { .. }))
        .count();
    let secondary_active = group_two_count == 3;
    let mut subtotal = 0u16;
    for piece in pieces {
        subtotal += match *piece {
            Unobserved => return None,
            GroupFour => 116,
            GroupTwo { family, part } => {
                if family >= 5 {
                    return None;
                }
                if pieces.iter().any(|q| {
                    matches!(q, GroupTwo { family: other_family, part: other_part }
                        if *other_family == family && *other_part == partner(part))
                }) {
                    116
                } else {
                    58
                }
            }
            GroupOne { primary, secondary } | GroupThree { primary, secondary } => {
                let group_three = matches!(piece, GroupThree { .. });
                let first = observed_option_tier(group_three, primary)?;
                let second = observed_option_tier(group_three, secondary)?;
                [46, 61, 77][first]
                    + if secondary_active {
                        [23, 31, 39][second]
                    } else {
                        0
                    }
            }
        };
    }
    Some(subtotal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ObservedFusionLinkPart::*;
    use ObservedFusionPiece::*;

    #[test]
    fn source_group_one_and_three_tier_orders_are_distinct() {
        for value in 1..=18 {
            let tier_one = usize::from((value - 1) % 3);
            let tier_three = usize::from((value - 1) / 6);
            assert_eq!(
                observe_amalgamation_fame(Some(&[GroupOne {
                    primary: value,
                    secondary: value
                }])),
                Some([46, 61, 77][tier_one])
            );
            assert_eq!(
                observe_amalgamation_fame(Some(&[GroupThree {
                    primary: value,
                    secondary: value
                }])),
                Some([46, 61, 77][tier_three])
            );
        }
        assert_eq!(
            observe_amalgamation_fame(Some(&[GroupOne {
                primary: 0,
                secondary: 1
            }])),
            None
        );
        assert_eq!(
            observe_amalgamation_fame(Some(&[GroupThree {
                primary: 1,
                secondary: 19
            }])),
            None
        );
    }

    #[test]
    fn source_partner_is_directional_and_second_option_requires_exactly_three() {
        let pants = GroupTwo {
            family: 0,
            part: Pants,
        };
        let ring = GroupTwo {
            family: 0,
            part: Ring,
        };
        let support = GroupTwo {
            family: 0,
            part: Support,
        };
        let foreign = GroupTwo {
            family: 1,
            part: Ring,
        };
        let other = GroupTwo {
            family: 2,
            part: Pants,
        };
        let one = GroupOne {
            primary: 1,
            secondary: 3,
        };
        let three = GroupThree {
            primary: 7,
            secondary: 13,
        };
        assert_eq!(observe_amalgamation_fame(None), None);
        assert_eq!(observe_amalgamation_fame(Some(&[])), Some(0));
        assert_eq!(
            observe_amalgamation_fame(Some(&[pants, foreign])),
            Some(116)
        );
        assert_eq!(observe_amalgamation_fame(Some(&[pants, ring])), Some(174));
        assert_eq!(
            observe_amalgamation_fame(Some(&[pants, ring, support])),
            Some(348)
        );
        assert_eq!(
            observe_amalgamation_fame(Some(&[pants, ring, one])),
            Some(174 + 46)
        );
        assert_eq!(
            observe_amalgamation_fame(Some(&[pants, foreign, other, one, three])),
            Some(174 + 46 + 39 + 61 + 39)
        );
        assert_eq!(
            observe_amalgamation_fame(Some(&[pants, ring, support, other, one])),
            Some(348 + 58 + 46)
        );
        assert_eq!(observe_amalgamation_fame(Some(&[GroupFour])), Some(116));
        assert_eq!(
            observe_amalgamation_fame(Some(&[GroupTwo {
                family: 5,
                part: Pants
            }])),
            None
        );
        assert_eq!(
            observe_amalgamation_fame(Some(&[GroupFour, Unobserved])),
            None
        );
    }
}
