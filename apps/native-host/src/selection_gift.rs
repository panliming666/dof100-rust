//! The three original ordinary parent selections that grant child STKs.
//! Other selection families retain their separate source owners and rules.
pub use crate::dark_remodel::{Outcome, publish};
use crate::store::NativeMysqlStore;
use crate::{
    dark_remodel::{GiftPlan, Reward},
    store::{CharacterRecord, StoreError},
};
use serde::Deserialize;
use std::{collections::BTreeSet, sync::OnceLock};

pub struct Context {
    pub opcode: u16,
    pub current_owner: bool,
    pub now: i64,
    pub fixed_revision: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct OptionRule {
    r#box: i64,
    category: u8,
    color: u8,
    item: i64,
    count: i64,
    stack_capacity: i64,
    separate_copies: bool,
    range: [i32; 2],
    voucher_days: i32,
    durability: u16,
    minimum: String,
    maximum: String,
    selection_count: String,
    rewards: Vec<Reward>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    assembly_sha256: String,
    source_sha256: String,
    options: Vec<OptionRule>,
}
fn options() -> Result<&'static [OptionRule], StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    let data = DATA
        .get_or_init(|| {
            let data: Catalog = serde_json::from_str(include_str!(
                "../resources/native-entry/ordinary-selection-catalog.json"
            ))
            .map_err(|_| StoreError::InvalidRecord)?;
            if data.schema != 1
                || data.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
                || data.assembly_sha256
                    != "05146a9e9e767a53fef809ceb43fafd24a27571b5d8a7da7b7d789a6decf98df"
                || data.source_sha256.len() != 64
                || data.options.len() != 6
                || data.options.iter().any(|rule| {
                    !matches!(rule.r#box, 10304847 | 10304848 | 10155152)
                        || rule.count != 1
                        || rule.stack_capacity != i64::from(i32::MAX)
                        || rule.separate_copies
                        || rule.range != [65, 96]
                        || rule.voucher_days != 0
                        || rule.durability != 0
                        || rule.minimum != "1"
                        || !rule.maximum.is_empty()
                        || rule.selection_count != "1"
                        || rule.rewards.len() != 1
                        || rule.rewards[0]
                            != (Reward {
                                item: rule.item,
                                count: 1,
                                kind: "stackable".into(),
                                model: 3,
                                ability: 0,
                                upgrade: 0,
                                forge: 0,
                            })
                })
            {
                return Err(StoreError::InvalidRecord);
            }
            Ok(data)
        })
        .as_ref()
        .map_err(|error| *error)?;
    Ok(&data.options)
}
pub fn parent(item: i64) -> bool {
    matches!(item, 10304847 | 10304848 | 10155152)
}
fn child(item: i64) -> bool {
    matches!(item, 10304375 | 10304376 | 10155197 | 10155198)
}
pub fn recognizes(row: &CharacterRecord, body: &[u8]) -> Result<bool, StoreError> {
    if body.len() < 2 {
        return Ok(false);
    }
    let slot = i64::from(u16::from_le_bytes(body[..2].try_into().unwrap()));
    let state = row.state()?;
    let held = state
        .get("inventory")
        .and_then(serde_json::Value::as_array)
        .and_then(|items| {
            items.iter().find(|item| {
                item.as_array()
                    .is_some_and(|item| item.len() >= 3 && item[0].as_i64() == Some(slot))
            })
        })
        .and_then(|item| item[1].as_i64());
    if held.is_some_and(parent) {
        return Ok(true);
    }
    // A spent parent may be replaced by its nested child at the same slot.
    // Claim its original rejected request, while other held families keep their
    // own dispatch owner even if the body happens to mention one of our items.
    Ok(body.len() == 14
        && child(i64::from(u32::from_le_bytes(
            body[8..12].try_into().unwrap(),
        )))
        && held.is_none_or(child))
}

/// The ordinary OpenGift branch has no blanket Town/cooldown restriction.
/// Its three parent IDs have no additional activity or premium owner.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context,
) -> Result<Option<Outcome>, StoreError> {
    if !matches!(context.opcode, 160 | 510) {
        return Ok(None);
    }
    let Some(selected) = selected else {
        return Ok(None);
    };
    if !recognizes(selected, body)? {
        return Ok(None);
    }
    if !context.current_owner {
        return Ok(Some(crate::dark_remodel::rejected(context.opcode)));
    }
    let planned = plan(selected, body, context.opcode, context.now);
    let plan = match planned {
        Ok(Some(plan)) => plan,
        Ok(None) | Err(StoreError::InvalidRecord) => {
            return Ok(Some(crate::dark_remodel::rejected(context.opcode)));
        }
        Err(error) => return Err(error),
    };
    let before = crate::tutorial_flags::inventory(&selected.state()?, context.now);
    let Some(candidate) = received_candidate(selected, &plan, context.now)? else {
        return Ok(Some(crate::dark_remodel::rejected(context.opcode)));
    };
    crate::dark_remodel::commit_received(
        store,
        selected,
        plan,
        candidate,
        before,
        &crate::dark_remodel::Context {
            opcode: context.opcode,
            current_owner: context.current_owner,
            // Shared commit helper only consumes now/opcode/fixed_revision.
            phase: "",
            now: context.now,
            tick: 0,
            ready_at: None,
            fixed_revision: context.fixed_revision,
        },
    )
    .map(Some)
}
fn position(state: &serde_json::Value, slot: i32) -> bool {
    (3..=8).contains(&slot) || (65..=96 + crate::tutorial_flags::expansion(state)).contains(&slot)
}
fn place(
    state: &serde_json::Value,
    inventory: &mut Vec<(i32, i64, i64)>,
    rule: &OptionRule,
) -> bool {
    if let Some(old) = inventory.iter_mut().find(|old| {
        old.1 == rule.item
            && old.2 <= rule.stack_capacity - rule.count
            && position(state, old.0)
            && !crate::terranium_sale::locked_for_craft(state, old.0)
    }) {
        old.2 += rule.count;
        return true;
    }
    let used: BTreeSet<_> = inventory.iter().map(|item| item.0).collect();
    if used.len() != inventory.len() {
        return false;
    }
    let Some(target) = (65..=96 + crate::tutorial_flags::expansion(state))
        .chain(3..=8)
        .find(|slot| {
            !used.contains(slot) && !crate::terranium_sale::locked_for_craft(state, *slot)
        })
    else {
        return false;
    };
    inventory.push((target, rule.item, rule.count));
    true
}
/// Build's bounded native batch. Each iteration consumes only the initial
/// parent's stack, then uses PreviewGift's sorted stock for the next iteration.
pub fn plan(
    row: &CharacterRecord,
    body: &[u8],
    opcode: u16,
    now: i64,
) -> Result<Option<GiftPlan>, StoreError> {
    if opcode != 160 || body.len() != 14 || body[12] != 0 || body[13] != 0 || row.level < 1 {
        return Ok(None);
    }
    let amount = u32::from_le_bytes(body[2..6].try_into().unwrap());
    if !(1..=100).contains(&amount) {
        return Ok(None);
    }
    let slot = u16::from_le_bytes(body[..2].try_into().unwrap());
    let state = row.state()?;
    let mut inventory = crate::tutorial_flags::inventory(&state, now);
    let found: Vec<_> = inventory
        .iter()
        .filter(|item| item.0 == i32::from(slot))
        .collect();
    if found.len() != 1 {
        return Ok(None);
    }
    let source = found[0].1;
    let Some(rule) = options()?.iter().find(|rule| {
        rule.r#box == source
            && rule.category == body[6]
            && rule.color == body[7]
            && rule.item == i64::from(u32::from_le_bytes(body[8..12].try_into().unwrap()))
    }) else {
        return Ok(None);
    };
    if found[0].2 < i64::from(amount)
        || crate::terranium_sale::locked_for_craft(&state, i32::from(slot))
    {
        return Ok(None);
    }
    let mut current = row.clone();
    for iteration in 0..amount {
        let Some(at) = inventory
            .iter()
            .position(|item| item.0 == i32::from(slot) && item.1 == source)
        else {
            return Ok(None);
        };
        if inventory[at].2 == 1 {
            inventory.remove(at);
        } else {
            inventory[at].2 -= 1;
        }
        if !place(&state, &mut inventory, rule) {
            return Ok(None);
        }
        // Build returns the final plan's insertion order; only intermediate
        // iterations receive PreviewGift before continuing the source loop.
        if iteration + 1 < amount {
            let preview = crate::dark_remodel::preview_inventory(&current, &inventory, now)?;
            current.state_json = crate::source_state_json::state(&preview)?;
            inventory = crate::tutorial_flags::inventory(&preview, now);
        }
    }
    Ok(Some(GiftPlan {
        slot,
        source,
        open_count: amount,
        inventory,
        rewards: (0..amount).map(|_| rule.rewards[0].clone()).collect(),
        new_avatar_slots: Vec::new(),
    }))
}
pub fn received_candidate(
    row: &CharacterRecord,
    plan: &GiftPlan,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let preview = crate::dark_remodel::preview_inventory(row, &plan.inventory, now)?;
    crate::tutorial_flags::write_received_untimed(row, preview, &plan.inventory, now, |item| {
        matches!(item, 10304375 | 10304376 | 10155197 | 10155198).then_some(0)
    })
}
