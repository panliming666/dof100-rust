//! Ordinary original C238 learned, at-rank-or-below production. The source
//! explicitly grants a 100% compound result for this admitted rank branch;
//! above-rank/failure branches are rejected in that version, not invented.
use crate::{
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::native_shared_materials::SharedMaterialKind;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
const EXP: [i32; 11] = [20, 133, 246, 359, 472, 585, 698, 811, 939, 1067, 1195];
const LIMIT: [u8; 11] = [20, 20, 30, 30, 40, 40, 50, 50, 60, 60, 70];
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Product {
    start: i32,
    end: i32,
    capacity: i64,
    separate: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Products {
    source_commit: String,
    products: BTreeMap<i64, Product>,
}
fn products() -> Result<&'static BTreeMap<i64, Product>, StoreError> {
    static DATA: OnceLock<Result<Products, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let d: Products = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/expert-products.json"
        ))
        .map_err(|_| invalid())?;
        if d.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || d.products.len() != 131
            || d.products.iter().any(|(item, p)| {
                *item <= 0 || p.start < 3 || p.end < p.start || p.capacity <= 0 || p.end > 374
            })
        {
            return Err(invalid());
        }
        Ok(d)
    })
    .as_ref()
    .map(|v| &v.products)
    .map_err(|err| *err)
}
#[cfg(test)]
pub(crate) fn product_metadata() -> Result<Value, StoreError> {
    serde_json::from_slice(include_bytes!(
        "../resources/native-entry/expert-products.json"
    ))
    .map_err(|_| invalid())
}
pub(crate) type Bag = Vec<(i32, i64, i64)>;
fn fixed(item: i64) -> Option<SharedMaterialKind> {
    u32::try_from(item)
        .ok()
        .and_then(SharedMaterialKind::from_item)
}
fn legal_fixed(state: &Value, slot: i32, item: i64) -> bool {
    fixed(item).is_none_or(|kind| {
        slot == i32::from(kind.slot())
            || item == 3262 && (121..=152 + crate::tutorial_flags::expansion(state)).contains(&slot)
    })
}
pub(crate) fn consume(
    state: &Value,
    bag: &mut Bag,
    item: i64,
    mut amount: i64,
    gold: &mut i32,
) -> bool {
    if item == 0 {
        let Ok(amount) = i32::try_from(amount) else {
            return false;
        };
        if *gold < amount {
            return false;
        }
        *gold -= amount;
        return true;
    }
    for index in (0..bag.len()).rev() {
        if amount == 0 {
            break;
        }
        let e = bag[index];
        if e.1 != item
            || !legal_fixed(state, e.0, item)
            || crate::tutorial_flags::locked(state, e.0)
        {
            continue;
        }
        let take = e.2.min(amount);
        amount -= take;
        if take == e.2 {
            bag.remove(index);
        } else {
            bag[index].2 -= take;
        }
    }
    amount == 0
}
fn place(state: &Value, bag: &mut Bag, item: i64, rule: &Product, amount: i64) -> bool {
    let start = rule.start;
    let end = if matches!(start, 9 | 65 | 121 | 177 | 233) {
        rule.end
            .min(start + 31 + crate::tutorial_flags::expansion(state))
    } else {
        rule.end
    };
    let single = rule.separate || rule.capacity == 1;
    if amount <= 0 || !single && amount > rule.capacity {
        return false;
    }
    if !single
        && let Some(e) = bag.iter_mut().find(|e| {
            e.1 == item
                && e.2 <= rule.capacity - amount
                && !crate::tutorial_flags::locked(state, e.0)
                && ((start..=end).contains(&e.0) || start == 65 && (3..=8).contains(&e.0))
        })
    {
        e.2 += amount;
        return true;
    }
    let mut used = bag.iter().map(|e| e.0).collect::<BTreeSet<_>>();
    if used.len() != bag.len() {
        return false;
    }
    let slots = || (start..=end).chain((3..=8).filter(|_| start == 65));
    for slot in slots() {
        if crate::tutorial_flags::locked(state, slot) {
            used.insert(slot);
        }
    }
    let copies = if single { amount } else { 1 };
    if copies > slots().count() as i64 {
        return false;
    }
    for _ in 0..copies {
        let Some(slot) = slots().find(|s| !used.contains(s)) else {
            return false;
        };
        used.insert(slot);
        bag.push((slot, item, if single { 1 } else { amount }));
    }
    true
}
fn gain(
    random: &mut impl LootRandom,
    job: u8,
    recipe_rank: u8,
    count: u16,
    role_level: u8,
    rank: i32,
    previous: i32,
) -> Result<i32, StoreError> {
    let limit = LIMIT.iter().filter(|&&l| role_level >= l).count().max(1);
    let mut exp = previous;
    for _ in 0..count {
        if exp >= EXP[limit - 1] {
            break;
        }
        let current = rank.max(limit.min(1 + EXP.iter().filter(|&&v| exp >= v).count()) as i32);
        let extra = if job == 1 {
            random.draw(DrawKind::NextMax, 0, 2)?
        } else if i32::from(recipe_rank) == current {
            if job == 4 {
                random.draw(DrawKind::NextRange, 2, 5)?
            } else {
                random.draw(DrawKind::NextRange, 1, 3)?
            }
        } else if i32::from(recipe_rank) == current - 1 {
            random.draw(DrawKind::NextMax, 0, 2)?
        } else {
            break;
        };
        exp = (i64::from(exp) + extra).min(i64::from(EXP[limit - 1])) as i32;
    }
    Ok(exp - previous)
}
struct Plan {
    row: CharacterRecord,
    item: i64,
    count: i64,
    gain: i32,
}
fn plan(
    row: &CharacterRecord,
    recipe: i64,
    count: u16,
    catalyst: u16,
    now: i64,
    random: &mut impl LootRandom,
) -> Result<Option<Plan>, StoreError> {
    if !(1..=999).contains(&count) || catalyst != u16::MAX {
        return Ok(None);
    }
    let Some(formula) = crate::expert_recipe::formula(recipe)? else {
        return Ok(None);
    };
    let Some(product) = products()?.get(&i64::from(formula.product)) else {
        return Ok(None);
    };
    let item = i64::from(formula.product);
    let mut state = row.state()?;
    let prior = state.clone();
    let Some(job) = state.get("expert_job").filter(|v| v.is_object()) else {
        return Ok(None);
    };
    if job["id"].as_i64() != Some(i64::from(formula.job))
        || job["recipes"]
            .as_array()
            .is_none_or(|l| !l.iter().any(|v| v.as_i64() == Some(recipe)))
    {
        return Ok(None);
    }
    let Some(rank) = job["level"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .filter(|n| (1..=11).contains(n) && *n >= i32::from(formula.rank))
    else {
        return Ok(None);
    };
    let Some(previous) = job
        .get("exp")
        .map_or(Some(0), Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .filter(|n| *n >= 0)
    else {
        return Ok(None);
    };
    let old = crate::tutorial_flags::inventory(&state, now);
    let mut bag = old.clone();
    if bag.iter().map(|e| e.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Ok(None);
    }
    let mut gold = crate::ordinary3_pickup::wallet(&state, "gold");
    for cost in formula.inputs.chunks_exact(2) {
        let amount = i64::from(cost[1]) * i64::from(count);
        if amount <= 0
            || amount > i64::from(i32::MAX)
            || !consume(&state, &mut bag, i64::from(cost[0]), amount, &mut gold)
        {
            return Ok(None);
        }
    }
    let increment = gain(
        random,
        formula.job,
        formula.rank,
        count,
        row.level,
        rank,
        previous,
    )?;
    for old in &old {
        if !bag.iter().any(|e| e.0 == old.0)
            && !crate::tutorial_flags::clear_position(&mut state, &prior, old.0, false, now)
        {
            return Ok(None);
        }
    }
    let amount = i64::from(formula.count) * i64::from(count);
    if amount <= 0
        || amount > i64::from(i32::MAX)
        || !place(&state, &mut bag, item, product, amount)
    {
        return Ok(None);
    }
    let Some(mut next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |id| {
            (id == item).then_some(0)
        })?
    else {
        return Ok(None);
    };
    let mut state = next.state()?;
    let limit = LIMIT.iter().filter(|&&l| row.level >= l).count().max(1);
    let exp = previous.max(
        (i64::from(previous) + i64::from(increment.max(0))).min(i64::from(EXP[limit - 1])) as i32,
    );
    state["expert_job"]["exp"] = json!(exp);
    crate::premium_reconcile::ReconcileCatalog::pinned()?
        .refresh_expert(&mut state, i32::from(row.level))?;
    if let Some(quest) = match formula.job {
        2 => Some(11015),
        4 => Some(11018),
        _ => None,
    } && crate::quests::accepted_ids(&prior)?.contains(&quest)
    {
        state["expert_job"]["practice"] = json!(quest);
    }
    state["gold"] = json!(gold);
    next.state_json = state.to_string();
    Ok(Some(Plan {
        row: next,
        item,
        count: amount,
        gain: exp - previous,
    }))
}
/// Canonical material slots are projected role views, not independently saved
/// role copies. Validate all twelve before forming a single-account delta.
pub(crate) fn fixed_counts(state: &Value) -> Result<[i64; 12], StoreError> {
    let mut counts = [0; 12];
    if let Some(rows) = state.get("inventory").and_then(Value::as_array) {
        for v in rows {
            let Some(r) = v.as_array().filter(|r| r.len() == 3) else {
                continue;
            };
            let Some(kind) = r[1].as_i64().and_then(fixed) else {
                continue;
            };
            let index = kind as usize;
            if r[0].as_i64() != Some(i64::from(kind.slot())) || counts[index] != 0 {
                return Err(invalid());
            }
            counts[index] = r[2]
                .as_i64()
                .filter(|v| (1..=i64::from(i32::MAX)).contains(v))
                .ok_or_else(invalid)?;
        }
    }
    Ok(counts)
}
/// The only global edit accepted by the dedicated production transaction.
pub(crate) fn raw_fixed_rows(state: &Value) -> Vec<Value> {
    state
        .get("inventory")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|row| {
            let Some(row) = row.as_array() else {
                return false;
            };
            row.first()
                .and_then(Value::as_u64)
                .and_then(|n| u16::try_from(n).ok())
                .and_then(SharedMaterialKind::from_slot)
                .is_some()
                || row.get(1).and_then(Value::as_i64).and_then(fixed).is_some()
        })
        .cloned()
        .collect()
}
pub(crate) fn updated_globals(
    snapshot: &NativeAccountSnapshot,
    owner: &str,
    counts: [i64; 12],
) -> Result<Option<Value>, StoreError> {
    if owner != snapshot.account.id
        || crate::legacy_fixed::blocked(&snapshot.globals, owner)
        || counts
            .iter()
            .any(|n| !(0..=i64::from(i32::MAX)).contains(n))
    {
        return Err(invalid());
    }
    let Some(pool) = snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(|v| v.get(owner))
    else {
        if counts.iter().any(|n| *n != 0) {
            return Err(invalid());
        }
        return Ok(None);
    };
    let prior = pool
        .get("Counts")
        .and_then(Value::as_array)
        .filter(|a| {
            a.len() == 12
                && a.iter().all(|v| {
                    v.as_i64()
                        .is_some_and(|n| (0..=i64::from(i32::MAX)).contains(&n))
                })
        })
        .ok_or_else(invalid)?;
    if pool["Version"].as_i64() != Some(1) {
        return Err(invalid());
    }
    let revision = pool["Revision"]
        .as_i64()
        .filter(|n| *n >= 0)
        .ok_or_else(invalid)?;
    if prior.iter().zip(counts).all(|(a, b)| a.as_i64() == Some(b)) {
        return Ok(None);
    }
    let mut globals = snapshot.globals.clone();
    globals["AccountFixedMaterials"][owner]["Counts"] = json!(counts);
    globals["AccountFixedMaterials"][owner]["Revision"] =
        json!(revision.checked_add(1).ok_or_else(invalid)?);
    Ok(Some(globals))
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) phase: &'a str,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
    pub(crate) guild: (u32, u32),
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: Context<'_>,
) -> Result<Outcome, StoreError> {
    let deny = || Outcome {
        prepared: None,
        packets: vec![packet(1, 238, vec![0, 20, 0])],
    };
    let Some(selected) =
        selected.filter(|_| context.current && context.phase == "Town" && body.len() == 8)
    else {
        return Ok(deny());
    };
    let recipe = i64::from(i32::from_le_bytes(
        body[..4].try_into().map_err(|_| invalid())?,
    ));
    let count = u16::from_le_bytes([body[4], body[5]]);
    let catalyst = u16::from_le_bytes([body[6], body[7]]);
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
        return Ok(deny());
    };
    let row = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &row)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != context.fixed_revision
    {
        return Ok(deny());
    }
    let Some(plan) = plan(
        &row,
        recipe,
        count,
        catalyst,
        context.now,
        &mut TrustedLootRandom,
    )?
    else {
        return Ok(deny());
    };
    let before = row.state()?;
    let logical = plan.row.state()?;
    let (next, counts) = if crate::legacy_fixed::blocked(&snapshot.globals, &selected.account_id) {
        if raw_fixed_rows(&before) != raw_fixed_rows(&logical) {
            return Ok(deny());
        }
        // Existing blocked aliases may be read, but never alter their fixed
        // material inventory. The existing physical writer independently
        // enforces the no-delta blocked-row contract.
        let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.row)
            .and_then(|next| {
                crate::selection_switch::commit_projection(&snapshot, physical, &next, context.now)
            })?;
        (next, None)
    } else {
        let counts = fixed_counts(&logical)?;
        if let Some(globals) = updated_globals(&snapshot, &selected.account_id, counts)? {
            (
                crate::quest_shared_cube::physical_after(
                    physical,
                    &plan.row,
                    &snapshot,
                    &globals,
                    context.now,
                )?,
                Some(counts),
            )
        } else {
            (
                crate::selection_switch::source_selected_physical(&snapshot, &plan.row).and_then(
                    |next| {
                        crate::selection_switch::commit_projection(
                            &snapshot,
                            physical,
                            &next,
                            context.now,
                        )
                    },
                )?,
                None,
            )
        }
    };
    let result = if let Some(counts) = counts {
        store.save_native_expert_production_stage(&snapshot, &next, counts)
    } else {
        store.save_native_character_no_cera_delta_stage(&snapshot, &next)
    };
    let saved = match result {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::InvalidRecord | StoreError::RevisionConflict) => {
            return Ok(deny());
        }
        Err(e) => return Err(e),
    };
    let runtime = crate::inventory::runtime_row(&saved.snapshot, &saved.character, context.now)?;
    let after = runtime.state()?;
    let old = crate::tutorial_flags::inventory(&before, context.now);
    let new = crate::tutorial_flags::inventory(&after, context.now);
    let mut packets = Vec::new();
    for slot in old.iter().chain(&new).map(|e| e.0).collect::<BTreeSet<_>>() {
        let a = old.iter().find(|e| e.0 == slot);
        let b = new.iter().find(|e| e.0 == slot);
        if a == b {
            continue;
        }
        let (item, count) = b.map_or((i64::from(u32::MAX), 0), |e| (e.1, e.2));
        packets.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&after, slot, item, count, 0)?,
        ));
    }
    let gold = crate::ordinary3_pickup::wallet(&after, "gold");
    if gold != crate::ordinary3_pickup::wallet(&before, "gold") {
        packets.push(packet(
            0,
            14,
            dof100_wire::GoldWallet14::new(gold as u32)
                .map_err(|_| invalid())?
                .encode()
                .to_vec(),
        ));
    }
    let mut ack = vec![1, 1];
    ack.extend((plan.item as u32).to_le_bytes());
    ack.extend((plan.count as u32).to_le_bytes());
    ack.extend(u32::from(count).to_le_bytes());
    ack.extend(0u32.to_le_bytes());
    ack.push(plan.gain.min(255) as u8);
    packets.push(packet(1, 238, ack));
    if before["expert_job"]["exp"] != after["expert_job"]["exp"] {
        let profile =
            crate::adventure::NativeAdventureProfile::from_snapshot(&saved.snapshot, context.now)?;
        let premium = crate::premium_state::PremiumView::read(
            &saved.snapshot.globals,
            &saved.character.account_id,
        )?;
        let facts = crate::entry_actor::ActorContext {
            region: 99,
            channel: 14,
            adventure_name: &profile.name,
            adventure_level: profile.level,
            has_room: true,
            black_diamond: false,
            skill_contract: premium.skill_contract(context.now),
            speech_standing: crate::social_state::standing(
                &saved.snapshot.globals,
                &saved.character.account_id,
                i32::from(saved.character.id),
            )?,
            guild_id: context.guild.0,
            guild_group: context.guild.1,
        };
        packets.push(packet(
            0,
            2,
            crate::entry_actor::scene_actor(&saved.character, &facts, context.now)?,
        ));
    }
    packets.push(packet(0, 205, crate::expert_machine::details(&after)?));
    let progress = crate::quest_progress::NativeQuestProgressView::new(
        &runtime,
        crate::quests::NativeQuestCatalog::pinned()?,
        crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
        context.now,
    )?;
    packets.push(packet(0, 561, progress.active561()?));
    Ok(Outcome {
        prepared: Some(saved),
        packets,
    })
}
