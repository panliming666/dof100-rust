//! Fixed fd72 non-raid world-tree challenge labels, based solely on
//! independently observed, corresponding fields of one existing account
//! and its event summary. No lifecycle, progress generation, reward,
//! admission, qualification, state mutation, or account lookup.
//!
//! GameServer.ElfTree.cs (79f0f945) TreeFacts.Count, challenge 7 and 9;
//! GameServer.ElfActivities.cs (0187f3e1) JewelAlbum; TreeMissions
//! (b6350603) and WorldTreeDisplay (4f9c3b5d).
const JEWEL_ALBUM_MASK: u64 = (1u64 << 35) - 1;

/// Independently observed event and account set masks. Unknown is not an
/// observed empty set. Bits above the fixed original album are ignored.
pub fn observe_world_tree_recipe_label(
    event_sets: Option<u64>,
    account_found_sets: Option<u64>,
) -> Option<u32> {
    Some((event_sets? & account_found_sets? & JEWEL_ALBUM_MASK).count_ones())
}

/// Forest stage label, not a cleared-stage decision. The source final
/// label has priority and does not require inspecting the cleared mask.
pub fn observe_world_tree_forest_stage_label(
    final_stage: Option<bool>,
    cleared: Option<u32>,
) -> Option<u32> {
    match final_stage? {
        true => Some(20),
        false => Some(cleared?.count_ones().min(19)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn original_recipe_label_counts_only_overlap_inside_album() {
        let outside = (1u64 << 35) | (1u64 << 63);
        assert_eq!(
            observe_world_tree_recipe_label(Some(outside), Some(outside)),
            Some(0)
        );
        assert_eq!(
            observe_world_tree_recipe_label(Some(outside | 0b1011), Some(outside | 0b1101)),
            Some(2)
        );
        assert_eq!(
            observe_world_tree_recipe_label(Some(u64::MAX), Some(u64::MAX)),
            Some(35)
        );
        assert_eq!(observe_world_tree_recipe_label(Some(0), Some(0)), Some(0));
        assert_eq!(observe_world_tree_recipe_label(None, Some(0)), None);
        assert_eq!(observe_world_tree_recipe_label(Some(0), None), None);
    }

    #[test]
    fn original_forest_stage_label_caps_counts_and_prefers_observed_final() {
        for bits in [0, 1, 18, 19, 20, 31] {
            assert_eq!(
                observe_world_tree_forest_stage_label(Some(false), Some((1u32 << bits) - 1)),
                Some(bits.min(19))
            );
        }
        assert_eq!(
            observe_world_tree_forest_stage_label(Some(false), Some(u32::MAX)),
            Some(19)
        );
        assert_eq!(
            observe_world_tree_forest_stage_label(Some(true), Some(0)),
            Some(20)
        );
        assert_eq!(
            observe_world_tree_forest_stage_label(Some(true), None),
            Some(20)
        );
        assert_eq!(
            observe_world_tree_forest_stage_label(Some(false), None),
            None
        );
        assert_eq!(
            observe_world_tree_forest_stage_label(None, Some(u32::MAX)),
            None
        );
    }
}
