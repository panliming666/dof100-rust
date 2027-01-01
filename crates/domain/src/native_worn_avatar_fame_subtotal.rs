//! Original fd72 GrowthDungeons.Fame.cs L78–97 and
//! GrowthDungeons.Gear.Pvf.cs (47b9098212979680fb334fc4cf6f14a575bd29cb).
//! Only a read-only selected subtotal of independently observed avatar
//! rows. No role, equipment acceptance, full fame or authorization.
use crate::{
    native_avatar_enchant_fame_source_lookup::observe_avatar_source_fame,
    native_avatar_fame_observation::{
        ObservedAvatarFame, ObservedMatchingCraftAvatar, observe_avatar_fame,
    },
    native_normal_fame_subtotal::ObservedFameComponent,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedWornAvatarFameRow {
    pub slot: u8,
    /// None means unobserved, not an empty source item. Some(0) is known empty.
    pub template: Option<u32>,
    pub matching_worn_avatar: Option<bool>,
    pub expired: Option<bool>,
    pub collection_grade: Option<i32>,
    pub collection_matches: Option<bool>,
    pub craft: ObservedMatchingCraftAvatar,
    pub skin_slot_matches: Option<bool>,
}

/// Rows must be the observed complete ordered source list or a confirmed
/// contiguous prefix of that list, never an arbitrarily sampled subset,
/// sorted by template or inferred from a wardrobe. If an exact prefix is
/// unavailable, supply no rows with unobserved completeness. Known positive
/// rows are selected
/// first by slot; a preceding unknown template leaves its slot unobserved.
/// A known empty item does not consume the slot. No complete total is
/// inferred when the list's completeness itself is unobserved.
pub fn observe_worn_avatar_fame_subtotal(
    rows: &[ObservedWornAvatarFameRow],
    source_rows_complete: Option<bool>,
) -> ObservedFameComponent {
    let mut seen = [false; 11];
    let mut known = None;
    let mut incomplete = source_rows_complete != Some(true);
    let mut source_missing = false;
    for row in rows {
        let slot = usize::from(row.slot);
        if slot >= seen.len() || seen[slot] {
            continue;
        }
        let Some(template) = row.template else {
            // We cannot know whether the original first-positive selection
            // would choose this or any subsequent row in the same slot.
            seen[slot] = true;
            incomplete = true;
            continue;
        };
        if template == 0 {
            continue;
        }
        seen[slot] = true;
        let component = observe_avatar_fame(ObservedAvatarFame {
            slot: row.slot,
            matching_worn_avatar: row.matching_worn_avatar,
            expired: row.expired,
            source_table_value: observe_avatar_source_fame(Some(template)),
            collection_grade: row.collection_grade,
            collection_matches: row.collection_matches,
            craft: row.craft,
            skin_slot_matches: row.skin_slot_matches,
        });
        match component {
            Some(component) => {
                // Source table and exact grade/skin curve are nonnegative;
                // at most eleven i32 values can contribute.
                let Ok(value) = u64::try_from(component.fame_only) else {
                    incomplete = true;
                    continue;
                };
                known = Some(known.unwrap_or(0u64) + value);
                source_missing |= component.missing_source;
            }
            None => incomplete = true,
        }
    }
    if incomplete {
        ObservedFameComponent::Unobserved {
            known_subtotal: known,
            source_missing,
        }
    } else {
        ObservedFameComponent::Known {
            value: known.unwrap_or(0),
            source_missing,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(slot: u8, template: Option<u32>) -> ObservedWornAvatarFameRow {
        ObservedWornAvatarFameRow {
            slot,
            template,
            matching_worn_avatar: Some(true),
            expired: Some(false),
            collection_grade: Some(0),
            collection_matches: None,
            craft: ObservedMatchingCraftAvatar::NoMatchingSourcePart,
            skin_slot_matches: Some(false),
        }
    }

    #[test]
    fn original_first_positive_slot_expiry_match_and_grade() {
        let mut missing_match = row(1, Some(42700));
        missing_match.matching_worn_avatar = Some(false);
        let mut expired = row(2, Some(42700));
        expired.expired = Some(true);
        let mut grade = row(3, Some(1));
        grade.craft = ObservedMatchingCraftAvatar::MatchingGrade(3);
        let mut skin = row(8, Some(1));
        skin.skin_slot_matches = Some(true);
        let rows = [
            row(0, Some(0)),
            row(0, Some(42700)),
            row(0, Some(416600075)), // later duplicate cannot add 72
            missing_match,
            row(1, Some(42700)), // missing first match still consumes slot
            expired,
            row(2, Some(42700)), // expired first match still consumes slot
            grade,
            skin,
            row(24, Some(42700)), // appearance-only
        ];
        assert_eq!(
            observe_worn_avatar_fame_subtotal(&rows, Some(true)),
            ObservedFameComponent::Known {
                value: 140 + 88 + 30,
                source_missing: true,
            }
        );
        assert_eq!(
            observe_worn_avatar_fame_subtotal(&[], Some(true)),
            ObservedFameComponent::Known {
                value: 0,
                source_missing: false
            }
        );
    }

    #[test]
    fn unknown_first_slot_and_list_completeness_do_not_grant_known_zero() {
        let mut unknown_match = row(3, Some(42700));
        unknown_match.matching_worn_avatar = None;
        let rows = [
            row(0, None),
            row(0, Some(42700)),
            row(1, Some(416600075)),
            row(9, Some(1)), // known miss, no fallback in slot 9
            unknown_match,
        ];
        assert_eq!(
            observe_worn_avatar_fame_subtotal(&rows, Some(true)),
            ObservedFameComponent::Unobserved {
                known_subtotal: Some(72),
                source_missing: true,
            }
        );
        assert_eq!(
            observe_worn_avatar_fame_subtotal(&[row(0, Some(42700))], None),
            ObservedFameComponent::Unobserved {
                known_subtotal: Some(140),
                source_missing: false,
            }
        );
        assert_eq!(
            observe_worn_avatar_fame_subtotal(&[], None),
            ObservedFameComponent::default()
        );
    }
}
