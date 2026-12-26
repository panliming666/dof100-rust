//! Native collection objective remaining mask and material debit proposals.
//! This is not general quest-owner selection, drop generation, or a hand-in.
//! Original caller ownership and all non-collection rules must be verified.
use crate::{AccountId, CharacterId, ItemId};
use std::collections::BTreeSet;

#[path = "native_collection_quest_catalog.rs"]
mod catalog;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CollectionDefinition {
    pub quest: u16,
    /// Original ordered pairs. Template zero denotes only the gold wallet.
    pub requirements: &'static [(u32, u32)],
}

pub fn definitions() -> &'static [CollectionDefinition] {
    catalog::DEFINITIONS
}

pub fn definition(quest: u16) -> Option<&'static CollectionDefinition> {
    catalog::DEFINITIONS
        .binary_search_by_key(&quest, |q| q.quest)
        .ok()
        .map(|index| &catalog::DEFINITIONS[index])
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CollectionStack {
    pub slot: u16,
    pub item: ItemId,
    pub quantity: u64,
    pub locked: bool,
}

/// Trusted current character BAG rows, in native saved row order after
/// normal original validity/expiration filtering; never pass warehouses.
/// This view does not create or validate actual native inventory instances.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CollectionBag<'a> {
    pub account: AccountId,
    pub character: CharacterId,
    pub revision: u64,
    pub gold: u32,
    pub stacks: &'a [CollectionStack],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CollectionProjectionScope {
    /// The actual service has selected the ordinary collection owner over
    /// all higher-priority quest types. A client request cannot establish it.
    pub collection_owner_verified: bool,
    /// Native wedding quest 20738 reads its real prerequisite predicate.
    pub prerequisites_met: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VerifiedCollectionHandIn {
    pub account: AccountId,
    pub character: CharacterId,
    pub revision: u64,
    pub quest: u16,
    pub accepted: bool,
    pub completed: bool,
    pub character_eligible: bool,
    pub step_eligible: bool,
    pub prerequisites_met: bool,
    /// Actual ordinary collection material/gold cost owner, not a type guess.
    pub collection_cost_owner_verified: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CollectionDebit {
    pub slot: u16,
    pub item: ItemId,
    pub quantity_before: u64,
    /// Zero means remove exactly that physical stack row, not other rows.
    pub quantity_after: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CollectionCostPlan {
    pub account: AccountId,
    pub character: CharacterId,
    pub revision: u64,
    pub quest: u16,
    pub gold_before: u32,
    pub gold_after: u32,
    /// Original reverse-bag-record consumption order, not sorted slot order.
    pub debits: Vec<CollectionDebit>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CollectionQuestError {
    UnknownQuest,
    InvalidBag,
    InvalidRequirements,
    DeferredOwner,
    Ineligible,
    SnapshotMismatch,
    QuantityOverflow,
    Insufficient { missing_mask: u32 },
}

fn valid_bag(bag: CollectionBag<'_>) -> Result<(), CollectionQuestError> {
    if bag.gold > i32::MAX as u32 {
        return Err(CollectionQuestError::InvalidBag);
    }
    let mut seen = BTreeSet::new();
    for stack in bag.stacks {
        if (stack.slot < 3 && !(stack.slot == 1 && stack.item.get() == 1))
            || stack.quantity == 0
            || stack.quantity > i64::MAX as u64
            || !seen.insert(stack.slot)
        {
            return Err(CollectionQuestError::InvalidBag);
        }
    }
    Ok(())
}

fn held(bag: CollectionBag<'_>, template: u32) -> Result<u64, CollectionQuestError> {
    if template == 0 {
        return Ok(u64::from(bag.gold));
    }
    let mut count = 0_u64;
    for stack in bag
        .stacks
        .iter()
        .filter(|s| s.item.get() == u64::from(template) && !s.locked)
    {
        count = count
            .checked_add(stack.quantity)
            .ok_or(CollectionQuestError::QuantityOverflow)?;
        if count > i64::MAX as u64 {
            return Err(CollectionQuestError::QuantityOverflow);
        }
    }
    Ok(count)
}

fn missing_mask(
    definition: &CollectionDefinition,
    bag: CollectionBag<'_>,
) -> Result<u32, CollectionQuestError> {
    if definition.requirements.is_empty() || definition.requirements.len() > 32 {
        return Err(CollectionQuestError::InvalidRequirements);
    }
    let mut mask = 0;
    for (index, &(item, needed)) in definition.requirements.iter().enumerate() {
        if needed == 0 {
            return Err(CollectionQuestError::InvalidRequirements);
        }
        // Match native Required(): repeated template rows would share the
        // aggregate requirement while retaining each objective's bit index.
        let total = definition
            .requirements
            .iter()
            .filter(|(template, _)| *template == item)
            .try_fold(0_u64, |sum, (_, count)| {
                sum.checked_add(u64::from(*count))
                    .ok_or(CollectionQuestError::QuantityOverflow)
            })?;
        if held(bag, item)? < total {
            mask |= 1u32 << index;
        }
    }
    Ok(mask)
}

/// Native collection missing-objective bit mask (ordinary business and wire
/// value are the same here). It is not an item-count sum. Higher-priority
/// owners such as 4745 reserved duel medals must not use this projection.
pub fn collection_remaining(
    quest: u16,
    bag: CollectionBag<'_>,
    scope: CollectionProjectionScope,
) -> Result<u32, CollectionQuestError> {
    let definition = definition(quest).ok_or(CollectionQuestError::UnknownQuest)?;
    valid_bag(bag)?;
    if !scope.collection_owner_verified || quest == 4745 {
        return Err(CollectionQuestError::DeferredOwner);
    }
    if quest == 20738 && !scope.prerequisites_met {
        return Ok(1);
    }
    missing_mask(definition, bag)
}

/// Propose only native costs on a private snapshot. The future service must
/// revalidate actual revision, item instances/locks, quest eligibility and
/// original rewards/capacity, then atomically commit the full change. Does
/// not mutate bag, wallet, quest progress, warehouse or reward state.
/// The wedding and reserved-medal transactions remain deferred.
pub fn plan_collection_costs(
    bag: CollectionBag<'_>,
    authorization: VerifiedCollectionHandIn,
) -> Result<CollectionCostPlan, CollectionQuestError> {
    let definition = definition(authorization.quest).ok_or(CollectionQuestError::UnknownQuest)?;
    valid_bag(bag)?;
    if (bag.account, bag.character, bag.revision)
        != (
            authorization.account,
            authorization.character,
            authorization.revision,
        )
    {
        return Err(CollectionQuestError::SnapshotMismatch);
    }
    if !authorization.collection_cost_owner_verified || matches!(authorization.quest, 4745 | 20738)
    {
        return Err(CollectionQuestError::DeferredOwner);
    }
    if !authorization.accepted
        || authorization.completed
        || !authorization.character_eligible
        || !authorization.step_eligible
        || !authorization.prerequisites_met
    {
        return Err(CollectionQuestError::Ineligible);
    }
    let mask = missing_mask(definition, bag)?;
    if mask != 0 {
        return Err(CollectionQuestError::Insufficient { missing_mask: mask });
    }

    let mut gold = bag.gold;
    let mut quantities: Vec<u64> = bag.stacks.iter().map(|stack| stack.quantity).collect();
    let mut changed = Vec::new();
    for &(template, required) in definition.requirements {
        if template == 0 {
            gold = gold
                .checked_sub(required)
                .ok_or(CollectionQuestError::InvalidRequirements)?;
            continue;
        }
        let mut remaining = u64::from(required);
        for (index, stack) in bag.stacks.iter().enumerate().rev() {
            if remaining == 0 {
                break;
            }
            if stack.locked || stack.item.get() != u64::from(template) {
                continue;
            }
            let used = quantities[index].min(remaining);
            if used == 0 {
                continue;
            }
            quantities[index] -= used;
            remaining -= used;
            if !changed.contains(&index) {
                changed.push(index);
            }
        }
        if remaining != 0 {
            return Err(CollectionQuestError::InvalidRequirements);
        }
    }
    let debits = changed
        .into_iter()
        .map(|index| {
            let stack = bag.stacks[index];
            CollectionDebit {
                slot: stack.slot,
                item: stack.item,
                quantity_before: stack.quantity,
                quantity_after: quantities[index],
            }
        })
        .collect();
    Ok(CollectionCostPlan {
        account: bag.account,
        character: bag.character,
        revision: bag.revision,
        quest: authorization.quest,
        gold_before: bag.gold,
        gold_after: gold,
        debits,
    })
}

/// Original numeric low-nine-bit missing-count component from
/// C# NpcQuests.cs dbb813e8 L39-40 (int required, long held).
/// Only complete synthetic aligned nonnegative numeric observations
/// are accepted. This is a displayed number, not a task condition.
/// Unknown or out-of-source-width data is not normalized.
pub fn project_npc_missing_count(required: &[u32], held: &[u64]) -> Option<u16> {
    if required.len() != held.len() {
        return None;
    }
    let mut total = 0u64;
    for (&goal, &count) in required.iter().zip(held) {
        if goal == 0 || goal > i32::MAX as u32 || count > i64::MAX as u64 {
            return None;
        }
        // Each deficit is independent. Capping each partial sum is
        // equivalent to capping its final nonnegative total and avoids overflow.
        total = (total + u64::from(goal).saturating_sub(count)).min(511);
    }
    Some(total as u16)
}
