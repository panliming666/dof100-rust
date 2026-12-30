//! Original ordinary random parent 8111, with one weighted 8107/8108 draw.
use crate::{
    dark_remodel::{GiftPlan, Reward},
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    store::{CharacterRecord, StoreError},
};
use serde::Deserialize;
use std::{collections::BTreeSet, sync::OnceLock};
mod service;
pub use crate::dark_remodel::{Outcome, publish};
pub use service::{Context, execute, execute_observed, execute_with_random, recognizes};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PoolItem {
    item: i64,
    weight: i64,
    count: i64,
    stack: i64,
    range: [i32; 2],
    durability: u16,
    contains: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Pool {
    kind: String,
    draws: u8,
    rewards: Vec<PoolItem>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    assembly_sha256: String,
    source_sha256: String,
    r#box: i64,
    r#type: String,
    minimum: String,
    maximum: String,
    pools: Vec<Pool>,
}
fn pool() -> Result<&'static Pool, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    let data = DATA
        .get_or_init(|| {
            let data: Catalog = serde_json::from_str(include_str!(
                "../resources/native-entry/random-gift-8111.json"
            ))
            .map_err(|_| StoreError::InvalidRecord)?;
            if data.schema != 1
                || data.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
                || data.assembly_sha256
                    != "05146a9e9e767a53fef809ceb43fafd24a27571b5d8a7da7b7d789a6decf98df"
                || data.source_sha256.len() != 64
                || data.r#box != 8111
                || data.r#type != "`[booster]` 0"
                || data.minimum != "1"
                || !data.maximum.is_empty()
                || data.pools.len() != 1
                || data.pools[0].kind != "etc"
                || data.pools[0].draws != 1
                || data.pools[0].rewards.len() != 2
                || data.pools[0]
                    .rewards
                    .iter()
                    .enumerate()
                    .any(|(index, item)| {
                        item.item != [8107, 8108][index]
                            || item.weight != 1000
                            || item.count != 1
                            || item.stack != i64::from(i32::MAX)
                            || item.range != [65, 96]
                            || item.durability != 0
                            || item.contains
                    })
            {
                return Err(StoreError::InvalidRecord);
            }
            Ok(data)
        })
        .as_ref()
        .map_err(|error| *error)?;
    Ok(&data.pools[0])
}
fn place(
    state: &serde_json::Value,
    inventory: &mut Vec<(i32, i64, i64)>,
    reward: &PoolItem,
) -> bool {
    let end = 96 + crate::tutorial_flags::expansion(state);
    if let Some(old) = inventory.iter_mut().find(|old| {
        old.1 == reward.item
            && old.2 <= reward.stack - reward.count
            && ((65..=end).contains(&old.0) || (3..=8).contains(&old.0))
            && !crate::terranium_sale::locked_for_craft(state, old.0)
    }) {
        old.2 += reward.count;
        return true;
    }
    let used = inventory.iter().map(|row| row.0).collect::<BTreeSet<_>>();
    if used.len() != inventory.len() {
        return false;
    }
    let Some(slot) = (65..=end).chain(3..=8).find(|slot| {
        !used.contains(slot) && !crate::terranium_sale::locked_for_craft(state, *slot)
    }) else {
        return false;
    };
    inventory.push((slot, reward.item, reward.count));
    true
}
/// The native engine always computes weights and stock; only trusted host/test
/// code supplies primitive bounded draws. Client bodies never supply tickets.
pub fn plan_with_random(
    row: &CharacterRecord,
    body: &[u8],
    opcode: u16,
    now: i64,
    random: &mut impl LootRandom,
) -> Result<Option<GiftPlan>, StoreError> {
    if row.level < 1
        || opcode != 160
        || !(body.len() == 6 || body.len() == 8 && body[6..] == [0, 0])
    {
        return Ok(None);
    }
    let amount = u32::from_le_bytes(body[2..6].try_into().unwrap());
    if !(1..=100).contains(&amount) {
        return Ok(None);
    }
    let slot = u16::from_le_bytes(body[..2].try_into().unwrap());
    let state = row.state()?;
    let mut inventory = crate::tutorial_flags::inventory(&state, now);
    let found = inventory
        .iter()
        .filter(|item| item.0 == i32::from(slot))
        .collect::<Vec<_>>();
    if found.len() != 1
        || found[0].1 != 8111
        || found[0].2 < i64::from(amount)
        || crate::terranium_sale::locked_for_craft(&state, i32::from(slot))
    {
        return Ok(None);
    }
    let pool = pool()?;
    let total = pool.rewards.iter().map(|item| item.weight).sum();
    let mut current = row.clone();
    let mut rewards = Vec::new();
    for iteration in 0..amount {
        let Some(at) = inventory
            .iter()
            .position(|item| item.0 == i32::from(slot) && item.1 == 8111)
        else {
            return Ok(None);
        };
        let ticket = random.draw(DrawKind::NextMax, 0, total)?;
        if !(0..total).contains(&ticket) {
            return Err(StoreError::InvalidRecord);
        }
        let mut cumulative = 0;
        let reward = pool
            .rewards
            .iter()
            .find(|item| {
                cumulative += item.weight;
                ticket < cumulative
            })
            .ok_or(StoreError::InvalidRecord)?;
        // Original ReadRandom draws before stock placement; failed whole plans
        // discard inventory but still consumed the original random operation.
        if inventory[at].2 == 1 {
            inventory.remove(at);
        } else {
            inventory[at].2 -= 1;
        }
        if !place(&state, &mut inventory, reward) {
            return Ok(None);
        }
        rewards.push(Reward {
            item: reward.item,
            count: reward.count,
            kind: pool.kind.clone(),
            model: 3,
            ability: 0,
            upgrade: 0,
            forge: 0,
        });
        if iteration + 1 < amount {
            let preview = crate::dark_remodel::preview_inventory(&current, &inventory, now)?;
            current.state_json = crate::source_state_json::state(&preview)?;
            inventory = crate::tutorial_flags::inventory(&preview, now);
        }
    }
    Ok(Some(GiftPlan {
        slot,
        source: 8111,
        open_count: amount,
        inventory,
        rewards,
        new_avatar_slots: Vec::new(),
    }))
}
pub fn plan(
    row: &CharacterRecord,
    body: &[u8],
    opcode: u16,
    now: i64,
) -> Result<Option<GiftPlan>, StoreError> {
    plan_with_random(row, body, opcode, now, &mut TrustedLootRandom)
}
pub fn received_candidate(
    row: &CharacterRecord,
    plan: &GiftPlan,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let preview = crate::dark_remodel::preview_inventory(row, &plan.inventory, now)?;
    crate::tutorial_flags::write_received_untimed(row, preview, &plan.inventory, now, |item| {
        matches!(item, 8107 | 8108).then_some(0)
    })
}
