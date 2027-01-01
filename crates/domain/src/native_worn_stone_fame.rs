//! Fixed fd72 GrowthDungeons.WornFame.cs WornStoneFame component.
//! Only independently observed existing worn talisman/rune fields.
//! No equipment or rune is created, moved, modified, or made wearable;
//! this is not complete fame, an attribute write, or qualification.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedStoneSource {
    Unknown,
    MissingOrSourceRejected,
    /// Original family and wear checks were independently observed.
    Known {
        skill: i32,
        rarity: i32,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedRuneSource {
    Unknown,
    MissingOrSourceRejected,
    /// Original rune family and wear checks were independently observed.
    Known {
        skill: i32,
        camp: i32,
        rarity: i32,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedStoneSockets<'a> {
    Unknown,
    Missing,
    Source(&'a [i32]),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedWornStone<'a> {
    pub slot: u16,
    pub source: ObservedStoneSource,
    pub sockets: ObservedStoneSockets<'a>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedWornRune {
    pub slot: u16,
    pub source: ObservedRuneSource,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WornStoneFameComponent {
    pub fame_only: u16,
    pub missing_source: bool,
}

fn stone_fame(rarity: i32) -> u16 {
    match rarity {
        0 => 40,
        1 => 60,
        2 => 80,
        3 => 120,
        _ => 185,
    }
}

fn rune_fame(rarity: i32) -> u16 {
    6 * (i64::from(rarity) + 1).clamp(1, 4) as u16
}

/// Exact additive source arithmetic over observed ordered lists. The
/// source considers stone slots 34..36 and keeps the first row per slot;
/// colors must be three distinct members of 1..5 and a skill counts once.
/// For a retained stone, its three rune slots use the first row per slot,
/// and a (skill,camp) pair counts once within that stone. Known invalid
/// source metadata contributes no value and marks missing, while unknown
/// metadata never becomes an inferred zero. Callers must independently
/// observe the existing source state; this function cannot establish it.
pub fn observe_worn_stone_fame(
    stones: Option<&[ObservedWornStone<'_>]>,
    runes: Option<&[ObservedWornRune]>,
) -> Option<WornStoneFameComponent> {
    let stones = stones?;
    let mut result = WornStoneFameComponent {
        fame_only: 0,
        missing_source: false,
    };
    let mut seen_stone_slots = [false; 3];
    let mut seen_skills = Vec::with_capacity(3);
    for stone in stones {
        if !(34..=36).contains(&stone.slot) {
            continue;
        }
        let index = usize::from(stone.slot - 34);
        if seen_stone_slots[index] {
            continue;
        }
        seen_stone_slots[index] = true;
        let (skill, rarity) = match stone.source {
            ObservedStoneSource::Unknown => return None,
            ObservedStoneSource::MissingOrSourceRejected => {
                result.missing_source = true;
                continue;
            }
            ObservedStoneSource::Known { skill, rarity } => (skill, rarity),
        };
        let sockets = match stone.sockets {
            ObservedStoneSockets::Unknown => return None,
            ObservedStoneSockets::Missing => {
                result.missing_source = true;
                continue;
            }
            ObservedStoneSockets::Source(values) => values,
        };
        if sockets.len() != 3
            || sockets.iter().any(|color| !(1..=5).contains(color))
            || sockets[0] == sockets[1]
            || sockets[0] == sockets[2]
            || sockets[1] == sockets[2]
            || seen_skills.contains(&skill)
        {
            result.missing_source = true;
            continue;
        }
        seen_skills.push(skill);
        result.fame_only += stone_fame(rarity);
        let first = 320 + 3 * (stone.slot - 34);
        let mut seen_rune_slots = [false; 3];
        let mut used = Vec::with_capacity(3);
        for rune in runes? {
            if rune.slot < first || rune.slot >= first + 3 {
                continue;
            }
            let i = usize::from(rune.slot - first);
            if seen_rune_slots[i] {
                continue;
            }
            seen_rune_slots[i] = true;
            let (skill, camp, rarity) = match rune.source {
                ObservedRuneSource::Unknown => return None,
                ObservedRuneSource::MissingOrSourceRejected => {
                    result.missing_source = true;
                    continue;
                }
                ObservedRuneSource::Known {
                    skill,
                    camp,
                    rarity,
                } => (skill, camp, rarity),
            };
            if used.contains(&(skill, camp)) {
                result.missing_source = true;
                continue;
            }
            used.push((skill, camp));
            result.fame_only += rune_fame(rarity);
        }
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stone(slot: u16, skill: i32, rarity: i32) -> ObservedWornStone<'static> {
        ObservedWornStone {
            slot,
            source: ObservedStoneSource::Known { skill, rarity },
            sockets: ObservedStoneSockets::Source(&[1, 2, 3]),
        }
    }

    fn rune(slot: u16, skill: i32, camp: i32, rarity: i32) -> ObservedWornRune {
        ObservedWornRune {
            slot,
            source: ObservedRuneSource::Known {
                skill,
                camp,
                rarity,
            },
        }
    }

    fn known(fame_only: u16, missing_source: bool) -> Option<WornStoneFameComponent> {
        Some(WornStoneFameComponent {
            fame_only,
            missing_source,
        })
    }

    #[test]
    fn source_stone_and_rune_rarity_curves_are_separate() {
        for (rarity, expected) in [(0, 40), (1, 60), (2, 80), (3, 120), (4, 185)] {
            assert_eq!(
                observe_worn_stone_fame(Some(&[stone(34, 1, rarity)]), Some(&[])),
                known(expected, false)
            );
        }
        for (rarity, expected) in [(-1, 6), (0, 6), (1, 12), (2, 18), (3, 24), (4, 24)] {
            assert_eq!(
                observe_worn_stone_fame(Some(&[stone(34, 1, 0)]), Some(&[rune(320, 2, 1, rarity)])),
                known(40 + expected, false)
            );
        }
    }

    #[test]
    fn source_first_slot_color_skill_pair_and_unknown_boundaries() {
        let stones = [stone(34, 1, 0), stone(34, 2, 4), stone(35, 1, 4)];
        let runes = [
            rune(320, 2, 1, 0),
            rune(320, 3, 2, 4),
            rune(321, 2, 1, 4),
            rune(322, 2, 2, 1),
            rune(323, 4, 1, 4),
        ];
        assert_eq!(
            observe_worn_stone_fame(Some(&stones), Some(&runes)),
            known(40 + 6 + 12, true)
        );
        // The same (skill,camp) may be counted in a different retained stone.
        let other = [stone(34, 1, 0), stone(35, 2, 1)];
        let separate = [rune(320, 5, 1, 0), rune(323, 5, 1, 0)];
        assert_eq!(
            observe_worn_stone_fame(Some(&other), Some(&separate)),
            known(40 + 60 + 12, false)
        );
        let mut bad = stone(34, 1, 0);
        bad.sockets = ObservedStoneSockets::Source(&[1, 1, 3]);
        assert_eq!(observe_worn_stone_fame(Some(&[bad]), None), known(0, true));
        bad.sockets = ObservedStoneSockets::Source(&[1, 2, 6]);
        assert_eq!(observe_worn_stone_fame(Some(&[bad]), None), known(0, true));
        bad.sockets = ObservedStoneSockets::Source(&[-1, 2, 3]);
        assert_eq!(observe_worn_stone_fame(Some(&[bad]), None), known(0, true));
        bad.sockets = ObservedStoneSockets::Missing;
        assert_eq!(observe_worn_stone_fame(Some(&[bad]), None), known(0, true));
        bad.sockets = ObservedStoneSockets::Unknown;
        assert_eq!(observe_worn_stone_fame(Some(&[bad]), Some(&[])), None);
        assert_eq!(observe_worn_stone_fame(None, Some(&[])), None);
        assert_eq!(observe_worn_stone_fame(Some(&[]), None), known(0, false));
        assert_eq!(
            observe_worn_stone_fame(Some(&[stone(34, 1, 0)]), None),
            None
        );
    }
}
