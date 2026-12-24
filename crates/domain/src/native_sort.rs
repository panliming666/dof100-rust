//! 原版 C20 list0/order0 原生背包窄排序计划，不执行持久化或协议。
//! 本切片不合并栈、不移动装备或未知引用状态，缺证据即拒绝。
use crate::{Character, ItemId, NativeBagError, NativeBagState, NativeStack, SeriaOffer, SeriaTab};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeSortCategory {
    Consumables,
    Materials,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeSortRequest {
    pub list: u32,
    pub category: u32,
    pub order: u32,
}
impl NativeSortRequest {
    pub fn supported_category(self) -> Result<NativeSortCategory, NativeSortError> {
        if self.list != 0 || self.order != 0 {
            return Err(NativeSortError::UnsupportedRequest);
        }
        match self.category {
            2 => Ok(NativeSortCategory::Consumables),
            3 => Ok(NativeSortCategory::Materials),
            _ => Err(NativeSortError::UnsupportedRequest),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeSortEvidence {
    Unknown,
    PresentUnsupported,
    ConfirmedAbsent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeSortError {
    UnsupportedRequest,
    MissingRecordEvidence,
    PotentialMaterialMerge,
    Bag(NativeBagError),
}
impl From<NativeBagError> for NativeSortError {
    fn from(error: NativeBagError) -> Self {
        Self::Bag(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeSortMove {
    pub before: NativeStack,
    pub destination: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeSortPlan {
    pub category: NativeSortCategory,
    pub moves: Vec<NativeSortMove>,
    replacement: Character,
}
impl NativeSortPlan {
    pub fn replacement(&self) -> &Character {
        &self.replacement
    }
}

/// 单次可信快照计划。原版属性映射、冒险物品有效期、未建模容器引用等
/// 必须由调用方证明整个参与分类（包含空目标位）明确不存在。
/// 仅类别2和无潜在物品合并的类别3，保留全部锁、独立实例、栈顺序和未参与角色状态。
pub fn plan_native_sort(
    character: &Character,
    request: NativeSortRequest,
    metadata: NativeSortEvidence,
    references: NativeSortEvidence,
) -> Result<NativeSortPlan, NativeSortError> {
    let category = request.supported_category()?;
    if metadata != NativeSortEvidence::ConfirmedAbsent
        || references != NativeSortEvidence::ConfirmedAbsent
    {
        return Err(NativeSortError::MissingRecordEvidence);
    }
    let bag = character.native_bag().ok_or(NativeBagError::MissingState)?;
    bag.verify_inventory(character.inventory())?;
    let first = match category {
        NativeSortCategory::Consumables => 65,
        NativeSortCategory::Materials => 121,
    };
    let last = first + 31 + bag.extra_slots();
    let locks = bag.locked_slots().collect::<BTreeSet<_>>();
    let positions = (first..=last)
        .filter(|slot| !locks.contains(slot))
        .collect::<Vec<_>>();
    let chosen = bag
        .stacks()
        .iter()
        .copied()
        .filter(|row| (first..=last).contains(&row.slot) && !locks.contains(&row.slot));
    let mut items = BTreeSet::<ItemId>::new();
    let mut rows = Vec::new();
    for row in chosen {
        let id = u32::try_from(row.item.get()).map_err(|_| NativeBagError::UnsupportedItem)?;
        let known = match category {
            NativeSortCategory::Consumables => {
                matches!(id, 1106 | 1107 | 1108 | 1112 | 1113 | 1114)
            }
            NativeSortCategory::Materials => {
                crate::roger_material_stack_limit(id).is_some()
                    || SeriaOffer::lookup(id).is_ok_and(|offer| offer.tab == SeriaTab::Material)
            }
        };
        if !known
            || bag
                .slot_identity(row.slot)
                .is_none_or(|i| i.instance.is_some())
        {
            return Err(NativeBagError::UnsupportedItem.into());
        }
        // Original C20 category3 can coalesce safe adjacent identical material.
        // Until binding and every material-specific merge predicate are modeled, reject
        // any repeated movable template; a locked copy is not a participant.
        if category == NativeSortCategory::Materials && !items.insert(row.item) {
            return Err(NativeSortError::PotentialMaterialMerge);
        }
        rows.push(row);
    }
    if rows.len() > positions.len() {
        return Err(NativeBagError::InvalidSlot.into());
    }
    // Exact C# ordinary sort: template ascending, original slot ascending, available slots ascending.
    rows.sort_unstable_by_key(|row| (row.item, row.slot));
    let moves: Vec<_> = rows
        .into_iter()
        .zip(positions)
        .filter_map(|(before, destination)| {
            (before.slot != destination).then_some(NativeSortMove {
                before,
                destination,
            })
        })
        .collect();
    if moves.is_empty() {
        return Ok(NativeSortPlan {
            category,
            moves,
            replacement: character.clone(),
        });
    }
    let mapping: BTreeMap<_, _> = moves
        .iter()
        .map(|m| (m.before.slot, m.destination))
        .collect();
    // Map each original row once. Never apply overlapping pairwise swaps or rewrite original vector order.
    let stacks = bag
        .stacks()
        .iter()
        .map(|row| NativeStack {
            slot: mapping.get(&row.slot).copied().unwrap_or(row.slot),
            ..*row
        })
        .collect();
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
    Ok(NativeSortPlan {
        category,
        moves,
        replacement,
    })
}
