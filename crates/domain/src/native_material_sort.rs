//! C20 list0 category3 order0: only four oracle-verified ordinary material mergers.
//! Original slot metadata/triples must be independently certified; no warehouses, protocol or rewards.
use crate::{
    Character, ItemId, NativeBagError, NativeBagState, NativeSortCategory, NativeSortError,
    NativeSortEvidence, NativeSortRequest, NativeStack, SeriaOffer, SeriaTab,
};
use std::collections::{BTreeMap, BTreeSet};

/// Actual C# production PlainSortMaterial and StackCapacity oracle (all free, tab121, cap1000).
pub const NATIVE_SORT_MERGE_MATERIALS: [u32; 4] = [2680313, 2680314, 2680328, 2680329];
pub const NATIVE_SORT_MERGE_STACK_LIMIT: u64 = 1000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeMaterialTripleEvidence {
    Unknown,
    ExtendedOrUnsupported,
    ConfirmedExact,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeMaterialSortChange {
    /// Actual source row; a fully consumed row has no corresponding after entry.
    pub before: NativeStack,
    pub after: Option<NativeStack>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeMaterialSortPlan {
    pub merged: bool,
    pub changes: Vec<NativeMaterialSortChange>,
    replacement: Character,
}
impl NativeMaterialSortPlan {
    pub fn replacement(&self) -> &Character {
        &self.replacement
    }
}

fn merge_cap(item: ItemId) -> Option<u64> {
    let id = u32::try_from(item.get()).ok()?;
    NATIVE_SORT_MERGE_MATERIALS
        .contains(&id)
        .then_some(NATIVE_SORT_MERGE_STACK_LIMIT)
}

/// Pure candidate from authoritative complete native bag state. Requires the complete category's
/// original triples to be exact and all source/target metadata/references explicitly absent.
/// Unsupported duplicate templates fail closed; no inferred binding or implicit metadata drop.
pub fn plan_native_material_sort(
    character: &Character,
    request: NativeSortRequest,
    metadata: NativeSortEvidence,
    references: NativeSortEvidence,
    triples: NativeMaterialTripleEvidence,
) -> Result<NativeMaterialSortPlan, NativeSortError> {
    if request.supported_category()? != NativeSortCategory::Materials {
        return Err(NativeSortError::UnsupportedRequest);
    }
    if metadata != NativeSortEvidence::ConfirmedAbsent
        || references != NativeSortEvidence::ConfirmedAbsent
        || triples != NativeMaterialTripleEvidence::ConfirmedExact
    {
        return Err(NativeSortError::MissingRecordEvidence);
    }
    let bag = character.native_bag().ok_or(NativeBagError::MissingState)?;
    bag.verify_inventory(character.inventory())?;
    let slots = 121..=152 + bag.extra_slots();
    let locks: BTreeSet<_> = bag.locked_slots().collect();
    let positions: Vec<_> = slots.clone().filter(|s| !locks.contains(s)).collect();
    let mut ordered: Vec<_> = bag
        .stacks()
        .iter()
        .copied()
        .filter(|r| slots.contains(&r.slot) && !locks.contains(&r.slot))
        .collect();
    if ordered.len() > positions.len() {
        return Err(NativeBagError::InvalidSlot.into());
    }
    let mut seen = BTreeSet::new();
    for row in &ordered {
        let id = u32::try_from(row.item.get()).map_err(|_| NativeBagError::UnsupportedItem)?;
        let known = crate::roger_material_stack_limit(id).is_some()
            || SeriaOffer::lookup(id).is_ok_and(|offer| offer.tab == SeriaTab::Material);
        if !known
            || bag
                .slot_identity(row.slot)
                .is_none_or(|slot| slot.instance.is_some())
        {
            return Err(NativeBagError::UnsupportedItem.into());
        }
        if !seen.insert(row.item) && merge_cap(row.item).is_none() {
            return Err(NativeSortError::PotentialMaterialMerge);
        }
    }
    ordered.sort_unstable_by_key(|r| (r.item, r.slot));
    // C# CoalescePlainSortRows: the compact vector retains the original source slot of each
    // surviving stack. Fill only the immediately preceding same-ID eligible row, then keep remainder.
    let mut compact: Vec<NativeStack> = Vec::with_capacity(ordered.len());
    let mut merged = false;
    for mut row in ordered.iter().copied() {
        if let Some(previous) = compact.last_mut().filter(|p| p.item == row.item) {
            let cap = merge_cap(row.item).ok_or(NativeSortError::PotentialMaterialMerge)?;
            let room = cap
                .checked_sub(previous.quantity)
                .ok_or(NativeBagError::StackLimit)?;
            let taken = room.min(row.quantity);
            if taken > 0 {
                previous.quantity = previous
                    .quantity
                    .checked_add(taken)
                    .ok_or(NativeBagError::StackLimit)?;
                row.quantity = row
                    .quantity
                    .checked_sub(taken)
                    .ok_or(NativeBagError::InvalidQuantity)?;
                merged = true;
            }
        }
        if row.quantity > 0 {
            compact.push(row);
        }
    }
    let mapped: Vec<_> = compact
        .iter()
        .zip(positions)
        .map(|(r, destination)| {
            (
                r.slot,
                NativeStack {
                    slot: destination,
                    ..*r
                },
            )
        })
        .collect();
    let after_by_source: BTreeMap<_, _> = mapped.iter().copied().collect();
    let changes: Vec<_> = ordered
        .iter()
        .copied()
        .filter_map(|before| {
            let after = after_by_source.get(&before.slot).copied();
            (after != Some(before)).then_some(NativeMaterialSortChange { before, after })
        })
        .collect();
    if changes.is_empty() {
        return Ok(NativeMaterialSortPlan {
            merged,
            changes,
            replacement: character.clone(),
        });
    }
    let stacks = if merged {
        // Exact C# coalesced path: keep the original non-selected rows in their original Vec order,
        // then append compact survivors in their sorted and newly mapped order.
        let selected: BTreeSet<_> = ordered.iter().map(|r| r.slot).collect();
        bag.stacks()
            .iter()
            .copied()
            .filter(|r| !selected.contains(&r.slot))
            .chain(mapped.into_iter().map(|(_, r)| r))
            .collect()
    } else {
        // No quantity transfer: use the existing non-coalesced source mapping semantics.
        bag.stacks()
            .iter()
            .map(|r| after_by_source.get(&r.slot).copied().unwrap_or(*r))
            .collect()
    };
    let next = NativeBagState::restore(
        bag.extra_slots(),
        stacks,
        bag.locked_slots(),
        bag.equipment_instances(),
        bag.next_instance(),
    )?;
    next.verify_inventory(character.inventory())?;
    let mut replacement = character.clone();
    replacement.native_bag = Some(next);
    Ok(NativeMaterialSortPlan {
        merged,
        changes,
        replacement,
    })
}
