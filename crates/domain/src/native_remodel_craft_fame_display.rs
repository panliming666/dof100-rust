//! Read-only craft-only remodel fame display arithmetic.
//! Fixed fd72 source: RemodelCN.Pvf.cs FameLevels, CharStore.Remodel.cs
//! FameRank, GrowthDungeons.WornFame.cs WornCraftFame.
//! No item catalog lookup, total fame, equipment change, eligibility,
//! authorization, request or reward is produced.

use crate::native_worn_craft_display::observed_nonremodel_craft_fame;

/// Source metadata observation for an already observed worn item.
/// Missing group metadata is never assumed to mark a remodel item.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedRemodelCraft {
    pub source_remodel_group_nonzero: Option<bool>,
    pub internal_slot: u8,
    pub rarity: u8,
    pub upgrade_type: i32,
    pub remodel_rank: u8,
    pub forge_rank: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RemodelCraftFameDisplay {
    pub observed_remodel_rank: u8,
    pub source_corresponding_rank: u8,
    pub craft_contribution_only: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RemodelCraftFameError {
    MissingGroupObservation,
    NotRemodel,
    UnsupportedRank,
    UnsupportedCraftMetadata,
}

const SOURCE_FAME_RANKS: [u8; 21] = [
    0, 4, 6, 8, 10, 12, 14, 16, 18, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
];

/// Only the existing source remodel-rank conversion and craft contribution.
/// Emblems, medals, stones, total fame and eligibility are all excluded.
/// The source marks an unmappable positive remodel rank as missing data;
/// this detached display declines that incomplete observation.
pub fn observe_remodel_craft_fame(
    observed: ObservedRemodelCraft,
) -> Result<RemodelCraftFameDisplay, RemodelCraftFameError> {
    use RemodelCraftFameError::*;
    match observed.source_remodel_group_nonzero {
        None => return Err(MissingGroupObservation),
        Some(false) => return Err(NotRemodel),
        Some(true) => {}
    }
    let rank = *SOURCE_FAME_RANKS
        .get(usize::from(observed.remodel_rank))
        .ok_or(UnsupportedRank)?;
    let contribution = observed_nonremodel_craft_fame(
        observed.internal_slot,
        observed.rarity,
        observed.upgrade_type,
        rank,
        observed.forge_rank,
    )
    .ok_or(UnsupportedCraftMetadata)?;
    Ok(RemodelCraftFameDisplay {
        observed_remodel_rank: observed.remodel_rank,
        source_corresponding_rank: rank,
        craft_contribution_only: contribution,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn observed(rank: u8) -> ObservedRemodelCraft {
        ObservedRemodelCraft {
            source_remodel_group_nonzero: Some(true),
            internal_slot: 11,
            rarity: 4,
            upgrade_type: 0,
            remodel_rank: rank,
            forge_rank: 0,
        }
    }

    #[test]
    fn source_corresponding_rank_observations() {
        let expected = [
            0, 4, 6, 8, 10, 12, 14, 16, 18, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31,
        ];
        for (rank, converted) in expected.into_iter().enumerate() {
            assert_eq!(
                observe_remodel_craft_fame(observed(rank as u8))
                    .unwrap()
                    .source_corresponding_rank,
                converted
            );
        }
    }

    #[test]
    fn source_weapon_correspondence_takes_greater_contribution_not_sum() {
        assert_eq!(
            observe_remodel_craft_fame(observed(1))
                .unwrap()
                .craft_contribution_only,
            20
        );
        assert_eq!(
            observe_remodel_craft_fame(observed(20))
                .unwrap()
                .craft_contribution_only,
            157
        );
        let with_forge = ObservedRemodelCraft {
            forge_rank: 8,
            ..observed(1)
        };
        assert_eq!(
            observe_remodel_craft_fame(with_forge)
                .unwrap()
                .craft_contribution_only,
            66
        );
    }

    #[test]
    fn unknown_group_or_unsupported_rank_remain_missing_observation() {
        assert_eq!(
            observe_remodel_craft_fame(observed(21)),
            Err(RemodelCraftFameError::UnsupportedRank)
        );
        assert_eq!(
            observe_remodel_craft_fame(ObservedRemodelCraft {
                source_remodel_group_nonzero: None,
                ..observed(1)
            }),
            Err(RemodelCraftFameError::MissingGroupObservation)
        );
        assert_eq!(
            observe_remodel_craft_fame(ObservedRemodelCraft {
                source_remodel_group_nonzero: Some(false),
                ..observed(1)
            }),
            Err(RemodelCraftFameError::NotRemodel)
        );
        assert_eq!(
            observe_remodel_craft_fame(ObservedRemodelCraft {
                rarity: 8,
                ..observed(1)
            }),
            Err(RemodelCraftFameError::UnsupportedCraftMetadata)
        );
    }
}
