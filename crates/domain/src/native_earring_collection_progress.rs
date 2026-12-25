//! Original quest2636 material progress: read-only mixed current role
//! gold/ordinary refined terranium plus the unique account cube pool.
//! No hand-in, debit, unlock, reward, live selection, or persisted state.
use crate::{
    native_collection_quests::definition,
    native_current_role_assets::{NativeAssetPosition, NativeAssetScope, NativeCurrentRoleAssets},
    native_shared_materials::{SharedMaterialBalances, SharedMaterialKind, SharedMaterialScope},
};
use std::collections::BTreeSet;

pub const EARRING_COLLECTION_QUEST: u16 = 2636;
const REFINED_TERRANIUM: u32 = 10158964;
// Source exact pair order; original Remaining uses one bit per pair.
const ORIGINAL_REQUIREMENTS: [(u32, u32); 6] = [
    (0, 500000),
    (3034, 1000),
    (3033, 1000),
    (3035, 1000),
    (3036, 1000),
    (REFINED_TERRANIUM, 5),
];

/// Independent observed current account and role/asset revisions. This is
/// a descriptive identity, not a role-selection or write authorization.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EarringProgressScope {
    pub account: SharedMaterialScope,
    pub role_assets: NativeAssetScope,
}
#[derive(Clone, Copy, Debug)]
pub struct EarringProgressObservation<'a> {
    pub scope: EarringProgressScope,
    pub complete_quest_observation: Option<bool>,
    pub original_collection_eligible: Option<bool>,
    pub level: u8,
    pub accepted: &'a [u16],
    pub effective_completed: &'a [u16],
    /// Independent complete fixed-slot lock observation. None is unknown,
    /// not an empty list. The role asset view never mirrors those slots.
    pub fixed_locked: Option<&'a [SharedMaterialKind]>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EarringObjectiveProgress {
    /// Zero is only the original role gold wallet.
    pub item: u32,
    pub required: u32,
    pub held: u64,
    pub missing: u32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EarringCollectionProgress {
    pub scope: EarringProgressScope,
    /// Original N561/C33 seeking value, NOT a sum of remaining quantities.
    pub missing_mask: u32,
    pub objectives: [EarringObjectiveProgress; 6],
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EarringProgressError {
    WrongScope,
    Unknown,
    Ineligible,
    InvalidRequirements,
    InvalidAssets,
    Overflow,
}
/// Current ordinary bag and fixed pool are distinctly supplied existing
/// typed values. No synthesized material rows or second current authority.
pub fn observe_earring_collection_progress(
    expected: EarringProgressScope,
    balances: &SharedMaterialBalances,
    assets: &NativeCurrentRoleAssets,
    observation: EarringProgressObservation<'_>,
) -> Result<EarringCollectionProgress, EarringProgressError> {
    use EarringProgressError as E;
    if observation.scope != expected
        || assets.scope() != expected.role_assets
        || balances.scope() != expected.account
        || expected.account.realm != expected.role_assets.realm
        || expected.account.owner != expected.role_assets.owner
    {
        return Err(E::WrongScope);
    }
    if observation.complete_quest_observation != Some(true)
        || observation.original_collection_eligible.is_none()
        || !assets.all_closed_fields_known()
    {
        return Err(E::Unknown);
    }
    if observation.original_collection_eligible != Some(true)
        || !(90..=100).contains(&observation.level)
        || !observation.accepted.contains(&EARRING_COLLECTION_QUEST)
        || observation
            .effective_completed
            .contains(&EARRING_COLLECTION_QUEST)
        || !observation.effective_completed.contains(&2635)
    {
        return Err(E::Ineligible);
    }
    let locks = observation.fixed_locked.ok_or(E::Unknown)?;
    let locked: BTreeSet<_> = locks.iter().copied().collect();
    if locked.len() != locks.len() {
        return Err(E::Unknown);
    }
    let required = definition(EARRING_COLLECTION_QUEST)
        .ok_or(E::InvalidRequirements)?
        .requirements;
    if required != ORIGINAL_REQUIREMENTS {
        return Err(E::InvalidRequirements);
    }
    if assets.gear().iter().any(|g| g.item == REFINED_TERRANIUM) {
        return Err(E::InvalidAssets);
    }
    // Original GetInventory positive filtered rows; Held excludes all
    // three original lock maps. Warehouse and fixed rows are not here.
    let ordinary = assets
        .stacks()
        .iter()
        .filter(|row| {
            row.item == REFINED_TERRANIUM && !assets.locked(NativeAssetPosition::Bag(row.slot))
        })
        .try_fold(0u64, |sum, row| {
            sum.checked_add(u64::from(row.quantity)).ok_or(E::Overflow)
        })?;
    if ordinary > i64::MAX as u64 {
        return Err(E::Overflow);
    }
    let mut mask = 0u32;
    let mut objectives = [EarringObjectiveProgress {
        item: 0,
        required: 0,
        held: 0,
        missing: 0,
    }; 6];
    for (index, &(item, count)) in required.iter().enumerate() {
        let held = match item {
            0 => u64::from(assets.gold()),
            REFINED_TERRANIUM => ordinary,
            _ => {
                let kind = SharedMaterialKind::from_item(item).ok_or(E::InvalidRequirements)?;
                if locked.contains(&kind) {
                    0
                } else {
                    u64::from(balances.quantity(kind))
                }
            }
        };
        let missing = u64::from(count).saturating_sub(held) as u32;
        if missing != 0 {
            mask |= 1u32 << index;
        }
        objectives[index] = EarringObjectiveProgress {
            item,
            required: count,
            held,
            missing,
        };
    }
    Ok(EarringCollectionProgress {
        scope: expected,
        missing_mask: mask,
        objectives,
    })
}
