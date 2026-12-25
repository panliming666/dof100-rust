//! Read-only original collection material preview from the unique account pool.
//! Closed seven-quest subset; no debit, slot allocation, reward or response.
use crate::{
    native_collection_quests::definition,
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialKind,
    },
};
use std::collections::{BTreeMap, BTreeSet};

pub const QUESTS: [u16; 7] = [649, 650, 676, 677, 2711, 3209, 3270];

fn original_gate(quest: u16) -> Option<(u8, u16)> {
    match quest {
        649 => Some((60, 674)),
        650 => Some((65, 675)),
        676 => Some((60, 649)),
        677 => Some((65, 650)),
        2711 => Some((90, 2636)),
        3209 => Some((29, 3208)),
        3270 => Some((38, 3269)),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SharedCollectionObservation<'a> {
    /// Actual selected role identity/version bound to account realm/revision.
    pub actor: SharedMaterialActorScope,
    pub current_owner_and_original_eligible: bool,
    pub level: u8,
    pub accepted: &'a [u16],
    pub effective_completed: &'a [u16],
    pub role_gold: u32,
    /// The original lock check for the selected role's fixed material view
    /// must be complete. Empty locked list is meaningful only with this fact.
    pub lock_evidence_complete: bool,
    pub locked: &'a [SharedMaterialKind],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SharedCollectionCost {
    RoleGold(u32),
    AccountMaterial {
        kind: SharedMaterialKind,
        count: u32,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SharedCollectionReport {
    pub actor: SharedMaterialActorScope,
    pub quest: u16,
    pub missing_mask: u32,
    /// Original pair order, not a set of authorized debits.
    /// None on any missing requirement, never partial spending.
    pub cost_preview: Option<Vec<SharedCollectionCost>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SharedCollectionError {
    UnsupportedQuest,
    WrongAccount,
    StaleObservation,
    Ineligible,
    UnknownLocks,
    InvalidRequirements,
    Overflow,
}

/// The full account observation is provided by the existing unique owner.
/// C31/C34 and N561 must not create it from role mirrors or client frames.
pub fn inspect(
    balances: &SharedMaterialBalances,
    expected: SharedMaterialActorScope,
    observation: SharedCollectionObservation<'_>,
    quest: u16,
) -> Result<SharedCollectionReport, SharedCollectionError> {
    use SharedCollectionError as E;
    let (minimum_level, previous) = original_gate(quest).ok_or(E::UnsupportedQuest)?;
    let current = balances.scope();
    if current.realm != expected.account.realm
        || current.owner != expected.account.owner
        || observation.actor.account.realm != expected.account.realm
        || observation.actor.account.owner != expected.account.owner
    {
        return Err(E::WrongAccount);
    }
    if current != expected.account || observation.actor != expected {
        return Err(E::StaleObservation);
    }
    if !observation.current_owner_and_original_eligible
        || observation.level < minimum_level
        || observation.level > 100
        || !observation.accepted.contains(&quest)
        || observation.effective_completed.contains(&quest)
        || !observation.effective_completed.contains(&previous)
    {
        return Err(E::Ineligible);
    }
    if !observation.lock_evidence_complete {
        return Err(E::UnknownLocks);
    }
    if observation.role_gold > i32::MAX as u32 {
        return Err(E::Overflow);
    }
    let locked: BTreeSet<_> = observation.locked.iter().copied().collect();
    if locked.len() != observation.locked.len() {
        return Err(E::UnknownLocks);
    }
    let requirements = definition(quest)
        .ok_or(E::InvalidRequirements)?
        .requirements;
    inspect_requirements(balances, observation, &locked, quest, requirements)
}

fn inspect_requirements(
    balances: &SharedMaterialBalances,
    observation: SharedCollectionObservation<'_>,
    locked: &BTreeSet<SharedMaterialKind>,
    quest: u16,
    requirements: &[(u32, u32)],
) -> Result<SharedCollectionReport, SharedCollectionError> {
    use SharedCollectionError as E;
    if requirements.is_empty() || requirements.len() > u32::BITS as usize {
        return Err(E::InvalidRequirements);
    }
    let mut totals = BTreeMap::<u32, u32>::new();
    let mut costs = Vec::with_capacity(requirements.len());
    for &(item, count) in requirements {
        if count == 0 {
            return Err(E::InvalidRequirements);
        }
        let cost = match item {
            0 => SharedCollectionCost::RoleGold(count),
            3033..=3037 => SharedCollectionCost::AccountMaterial {
                kind: SharedMaterialKind::from_item(item).ok_or(E::InvalidRequirements)?,
                count,
            },
            _ => return Err(E::InvalidRequirements),
        };
        costs.push(cost);
        let total = totals.entry(item).or_default();
        *total = total.checked_add(count).ok_or(E::Overflow)?;
    }
    let mut missing_mask = 0u32;
    for (index, &(item, _)) in requirements.iter().enumerate() {
        let held = if item == 0 {
            observation.role_gold
        } else {
            let kind = SharedMaterialKind::from_item(item).ok_or(E::InvalidRequirements)?;
            if locked.contains(&kind) {
                0
            } else {
                balances.quantity(kind)
            }
        };
        if held < totals[&item] {
            missing_mask |= 1u32 << index;
        }
    }
    Ok(SharedCollectionReport {
        actor: observation.actor,
        quest,
        missing_mask,
        cost_preview: (missing_mask == 0).then_some(costs),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_pair_uses_total_for_every_original_bit() {
        // Abstract requirement rows exercise the arithmetic only, not a
        // claimed new original quest or a real account debit.
        let realm = crate::NativeRealmKey::new(std::num::NonZeroU64::new(1).unwrap());
        let owner = crate::AccountId::new(1).unwrap();
        let scope = crate::native_shared_materials::SharedMaterialScope {
            realm,
            owner,
            revision: 2,
        };
        let rows =
            SharedMaterialKind::ALL.map(|kind| crate::native_shared_materials::SharedMaterialRow {
                item: kind.item(),
                quantity: if kind == SharedMaterialKind::ColorlessCube {
                    4
                } else {
                    0
                },
            });
        let balances = SharedMaterialBalances::restore_complete(scope, &rows).unwrap();
        let actor = SharedMaterialActorScope {
            account: scope,
            role: crate::CharacterId::new(2).unwrap(),
            role_revision: 3,
            selection_generation: std::num::NonZeroU64::new(4).unwrap(),
        };
        let proof = SharedCollectionObservation {
            actor,
            current_owner_and_original_eligible: true,
            level: 60,
            accepted: &[676],
            effective_completed: &[649],
            role_gold: 10,
            lock_evidence_complete: true,
            locked: &[],
        };
        let report = inspect_requirements(
            &balances,
            proof,
            &BTreeSet::new(),
            676,
            &[(3037, 2), (0, 5), (3037, 3)],
        )
        .unwrap();
        assert_eq!(report.missing_mask, 5);
        assert_eq!(report.cost_preview, None);
        assert_eq!(balances.quantity(SharedMaterialKind::ColorlessCube), 4);
    }
}
