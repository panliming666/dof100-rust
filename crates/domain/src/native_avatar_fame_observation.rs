//! Fixed fd72 GrowthDungeons.Fame.cs worn-avatar contribution formula.
//! Pure independently observed source metadata only: no wear operation,
//! role/identity, item creation, complete fame, attribute write or entry.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedMatchingCraftAvatar {
    Unknown,
    NoMatchingSourcePart,
    MatchingGrade(i32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedAvatarFame {
    /// Original internal worn equipment slot.
    pub slot: u8,
    /// True only for the observed matching worn-avatar record.
    pub matching_worn_avatar: Option<bool>,
    /// Observed original AvatarExpiry result (expired means UINT_MAX).
    pub expired: Option<bool>,
    /// Complete source GrowthAvatarFame lookup result, including known zero.
    pub source_table_value: Option<i32>,
    pub collection_grade: Option<i32>,
    /// Original part match and option compatibility observation, checked
    /// only for a positive collection grade.
    pub collection_matches: Option<bool>,
    pub craft: ObservedMatchingCraftAvatar,
    pub skin_slot_matches: Option<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AvatarFameComponent {
    pub fame_only: i32,
    pub missing_source: bool,
}

fn known(points: i32, missing_source: bool) -> Option<AvatarFameComponent> {
    Some(AvatarFameComponent {
        fame_only: points,
        missing_source,
    })
}

/// Calculate only the observed source branch for one existing positive
/// worn template, already first-selected by its ordinary slot. Source
/// direct lookup is preferred, then wardrobe/craft grade on slots 0..7,
/// or known skin fallback on slot 8. Appearance-only slot 24 adds nothing.
/// Unknown facts do not license a lower-priority fallback.
pub fn observe_avatar_fame(observed: ObservedAvatarFame) -> Option<AvatarFameComponent> {
    if observed.slot > 10 {
        return known(0, false);
    }
    let matched = observed.matching_worn_avatar?;
    if !matched {
        return known(0, true);
    }
    if observed.expired? {
        return known(0, false);
    }
    let mut points = observed.source_table_value?;
    if points == 0 && observed.slot <= 7 {
        let mut grade = observed.collection_grade?;
        if grade > 0 && !observed.collection_matches? {
            grade = 0;
        }
        if grade == 0 {
            grade = match observed.craft {
                ObservedMatchingCraftAvatar::Unknown => return None,
                ObservedMatchingCraftAvatar::NoMatchingSourcePart => 0,
                ObservedMatchingCraftAvatar::MatchingGrade(grade) => grade,
            };
        }
        points = match grade {
            1 => 30,
            2 => 45,
            3 => 88,
            4 => 116,
            _ => 0,
        };
    }
    if points == 0 && observed.slot == 8 && observed.skin_slot_matches? {
        points = 30;
    }
    known(points, points == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row() -> ObservedAvatarFame {
        ObservedAvatarFame {
            slot: 0,
            matching_worn_avatar: Some(true),
            expired: Some(false),
            source_table_value: Some(0),
            collection_grade: Some(0),
            collection_matches: None,
            craft: ObservedMatchingCraftAvatar::NoMatchingSourcePart,
            skin_slot_matches: None,
        }
    }

    #[test]
    fn source_grade_curve_precedence_and_skin_fallback() {
        for (grade, expected) in [(1, 30), (2, 45), (3, 88), (4, 116)] {
            let mut observed = row();
            observed.collection_grade = Some(grade);
            observed.collection_matches = Some(true);
            observed.craft = ObservedMatchingCraftAvatar::MatchingGrade(4);
            assert_eq!(observe_avatar_fame(observed), known(expected, false));
            observed.collection_matches = Some(false);
            assert_eq!(observe_avatar_fame(observed), known(116, false));
            observed.source_table_value = Some(7);
            assert_eq!(observe_avatar_fame(observed), known(7, false));
        }
        let mut observed = row();
        observed.slot = 8;
        observed.skin_slot_matches = Some(true);
        assert_eq!(observe_avatar_fame(observed), known(30, false));
        observed.skin_slot_matches = Some(false);
        assert_eq!(observe_avatar_fame(observed), known(0, true));
    }

    #[test]
    fn absent_expired_appearance_only_and_unknown_have_distinct_meanings() {
        let mut observed = row();
        observed.matching_worn_avatar = Some(false);
        assert_eq!(observe_avatar_fame(observed), known(0, true));
        observed.matching_worn_avatar = Some(true);
        observed.expired = Some(true);
        assert_eq!(observe_avatar_fame(observed), known(0, false));
        observed.expired = Some(false);
        observed.source_table_value = None;
        assert_eq!(observe_avatar_fame(observed), None);
        observed.source_table_value = Some(0);
        observed.collection_grade = Some(2);
        observed.collection_matches = None;
        assert_eq!(observe_avatar_fame(observed), None);
        observed.slot = 9;
        assert_eq!(observe_avatar_fame(observed), known(0, true));
        observed.slot = 24;
        assert_eq!(observe_avatar_fame(observed), known(0, false));
    }
}
