//! Original job9 quest3145 bag placement candidate; no reward transaction.
use crate::native_posttutorial_rewards::{
    CompleteRewardBagObservation, FIRST_STORY_QUEST, ObservedRewardBagRow,
    RewardCatalogCategory, TownRewardScope, assess_3145_reward_capacity,
    job9_3145_equipment_metadata, job9_3145_quest_item_metadata, job9_reward_layout,
};
use std::collections::BTreeSet;

/// The same saved role's complete original slot metadata observation.
/// Listed positions are vacant and have no existing unsealed, durability,
/// equipment_craft or change_ability data, including legacy bare-slot worn
/// metadata. Dirty/unknown positions are not rehomed or silently skipped.
/// A future actual writer must separately revalidate this observed scope.
#[derive(Clone, Copy, Debug)]
pub struct VacantRewardMetadata<'a> {
    pub scope: TownRewardScope,
    pub complete: bool,
    pub clean_vacant_slots: &'a [u16],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlacementKind {
    MergeExisting { expected_quantity: u64 },
    NewVacant { initial_durability: Option<u16> },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RewardPlacement {
    pub slot: u16,
    pub item: u32,
    pub quantity_after: u64,
    pub kind: PlacementKind,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RewardPlacementError {
    WrongScope,
    UnknownBagOrMetadata,
    InconsistentMetadata,
    InsufficientCapacity,
    UnknownVacantMetadata,
    UnsupportedSource,
}

/// Candidate only. Existing metadata/wear is untouched: no replacement
/// instance, cleanup, or write is performed. New durability observations
/// refer to the new bag copy only, never the same numbered worn position.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RewardPlacementPlan {
    scope: TownRewardScope,
    before: Vec<ObservedRewardBagRow>,
    after: Vec<ObservedRewardBagRow>,
    placements: Vec<RewardPlacement>,
}

impl RewardPlacementPlan {
    pub fn scope(&self) -> TownRewardScope {
        self.scope
    }

    pub fn before(&self) -> &[ObservedRewardBagRow] {
        &self.before
    }

    /// Original WithInventory ascending slot order.
    pub fn after(&self) -> &[ObservedRewardBagRow] {
        &self.after
    }

    /// Original fixed-reward order, not the resulting sorted bag order.
    pub fn placements(&self) -> &[RewardPlacement] {
        &self.placements
    }
}

fn first_empty(
    rows: &[ObservedRewardBagRow],
    locks: &[u16],
    first: u16,
    last: u16,
) -> Option<u16> {
    (first..=last).find(|slot| {
        !rows.iter().any(|row| row.slot == *slot) && !locks.contains(slot)
    })
}

/// Source PlaceInBag processes each fixed reward in order. Category4 first
/// searches the *original input order* for a matching compatible stack; six
/// independent gear copies use the first unlocked empty slot each. If the
/// chosen vacant position has unresolved metadata, refuse the entire plan
/// rather than guessing original legacy rehoming or selecting another slot.
pub fn plan_3145_reward_placement(
    bag: CompleteRewardBagObservation<'_>,
    metadata: VacantRewardMetadata<'_>,
    expected: TownRewardScope,
) -> Result<RewardPlacementPlan, RewardPlacementError> {
    use RewardPlacementError as E;
    if bag.scope != expected || metadata.scope != expected {
        return Err(E::WrongScope);
    }
    if !metadata.complete {
        return Err(E::UnknownBagOrMetadata);
    }
    let capacity = assess_3145_reward_capacity(bag).ok_or(E::UnknownBagOrMetadata)?;
    if !capacity.fits_capacity_only() {
        return Err(E::InsufficientCapacity);
    }
    let clean: BTreeSet<u16> = metadata.clean_vacant_slots.iter().copied().collect();
    if clean.len() != metadata.clean_vacant_slots.len()
        || clean.iter().any(|slot| {
            *slot < 3 || bag.rows.iter().any(|row| row.slot == *slot)
        })
    {
        return Err(E::InconsistentMetadata);
    }
    let layout =
        job9_reward_layout(FIRST_STORY_QUEST, bag.job, bag.growth).ok_or(E::UnsupportedSource)?;
    let quest_item =
        job9_3145_quest_item_metadata(bag.rules, bag.job, bag.growth).ok_or(E::UnsupportedSource)?;
    let mut after = bag.rows.to_vec();
    let mut placements = Vec::with_capacity(layout.fixed.len());
    for reward in layout.fixed {
        if reward.amount.quantity != 1 {
            return Err(E::UnsupportedSource);
        }
        let item = reward.amount.item;
        let (first, last, durability) = match reward.category {
            RewardCatalogCategory::Category4 => {
                if item != quest_item.template || quest_item.separate_copies {
                    return Err(E::UnsupportedSource);
                }
                if let Some(existing) = after.iter_mut().find(|row| {
                    row.item == item
                        && row.quantity < u64::from(quest_item.current_stack_capacity)
                        && (capacity.quest_item_first..=capacity.quest_item_last)
                            .contains(&row.slot)
                        && !bag.locked_slots.contains(&row.slot)
                }) {
                    let expected_quantity = existing.quantity;
                    existing.quantity += 1;
                    placements.push(RewardPlacement {
                        slot: existing.slot,
                        item,
                        quantity_after: existing.quantity,
                        kind: PlacementKind::MergeExisting { expected_quantity },
                    });
                    continue;
                }
                (capacity.quest_item_first, capacity.quest_item_last, None)
            }
            RewardCatalogCategory::Equipment => {
                let gear = job9_3145_equipment_metadata(bag.job, bag.growth, item)
                    .ok_or(E::UnsupportedSource)?;
                (
                    capacity.equipment.equipment_first,
                    capacity.equipment.equipment_last,
                    Some(gear.new_item_durability()),
                )
            }
        };
        let slot =
            first_empty(&after, bag.locked_slots, first, last).ok_or(E::InsufficientCapacity)?;
        if !clean.contains(&slot) {
            return Err(E::UnknownVacantMetadata);
        }
        after.push(ObservedRewardBagRow {
            slot,
            item,
            quantity: 1,
        });
        placements.push(RewardPlacement {
            slot,
            item,
            quantity_after: 1,
            kind: PlacementKind::NewVacant {
                initial_durability: durability,
            },
        });
    }
    after.sort_unstable_by_key(|row| row.slot);
    Ok(RewardPlacementPlan {
        scope: expected,
        before: bag.rows.to_vec(),
        after,
        placements,
    })
}
