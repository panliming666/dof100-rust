//! C593 enchanter service on an existing bag equipment instance. Source
//! card/recipe/part guards, actual machine use and material debit are staged
//! together. No new equipment or unknown cards are created.
use crate::{
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    sync::OnceLock,
};
const EXP: [i32; 11] = [20, 133, 246, 359, 472, 585, 698, 811, 939, 1067, 1195];
const LIMIT: [u8; 11] = [20, 20, 30, 30, 40, 40, 50, 50, 60, 60, 70];
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Formula {
    learn: u8,
    guaranteed: u8,
    costs: Vec<i32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Card {
    recipe: i64,
    slots: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    source_commit: String,
    formulas: BTreeMap<i64, Formula>,
    cards: BTreeMap<i64, Card>,
    experience: Vec<[i32; 2]>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let c: Catalog = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/expert-enchant.json"
        ))
        .map_err(|_| invalid())?;
        if c.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || c.formulas.len() != 6
            || c.cards.len() != 1239
            || c.experience.len() != 11
            || c.formulas.values().any(|f| {
                f.learn == 0
                    || f.learn > f.guaranteed
                    || f.guaranteed > 11
                    || f.costs.len() % 2 != 0
                    || f.costs.chunks_exact(2).any(|c| c[0] <= 0 || c[1] <= 0)
            })
            || c.cards.iter().any(|(id, v)| {
                *id <= 0 || !c.formulas.contains_key(&v.recipe) || v.slots & !0x00ff_f800 != 0
            })
            || c.experience.iter().any(|e| e[0] < 0 || e[1] < e[0])
        {
            return Err(invalid());
        }
        Ok(c)
    })
    .as_ref()
    .map_err(|e| *e)
}
type Range = (u32, u32, u8, bool);
fn targets() -> Result<&'static Vec<Range>, StoreError> {
    static DATA: OnceLock<Result<Vec<Range>, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let encoded = include_str!("../resources/native-entry/expert-enchant-targets.b64")
            .lines()
            .collect::<String>();
        let zipped = STANDARD.decode(encoded).map_err(|_| invalid())?;
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(zipped.as_slice())
            .take(49091)
            .read_to_end(&mut bytes)
            .map_err(|_| invalid())?;
        if bytes.len() != 49090 {
            return Err(invalid());
        }
        let mut rows: Vec<Range> = Vec::new();
        let mut count = 0u64;
        let mut allowed = 0u64;
        for r in bytes.chunks_exact(10) {
            let first = u32::from_le_bytes(r[..4].try_into().map_err(|_| invalid())?);
            let last = u32::from_le_bytes(r[4..8].try_into().map_err(|_| invalid())?);
            if first == 0
                || first > last
                || !(11..=23).contains(&r[8])
                || r[9] > 1
                || rows.last().is_some_and(|old| old.1 >= first)
            {
                return Err(invalid());
            }
            count += u64::from(last - first + 1);
            if r[9] == 1 {
                allowed += u64::from(last - first + 1);
            }
            rows.push((first, last, r[8], r[9] == 1));
        }
        if count != 82014 || allowed != 79548 {
            return Err(invalid());
        }
        Ok(rows)
    })
    .as_ref()
    .map_err(|e| *e)
}
fn allowed_target(item: i64) -> Result<Option<u8>, StoreError> {
    let Ok(item) = u32::try_from(item) else {
        return Ok(None);
    };
    let rows = targets()?;
    let index = rows.partition_point(|r| r.0 <= item);
    Ok(index
        .checked_sub(1)
        .and_then(|i| rows.get(i))
        .filter(|r| item <= r.1 && r.3)
        .map(|r| r.2))
}
#[cfg(test)]
pub(crate) fn metadata() -> Result<(Value, usize, String), StoreError> {
    use sha2::{Digest, Sha256};
    let data = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/expert-enchant.json"
    ))
    .map_err(|_| invalid())?;
    let mut hash = Sha256::new();
    let mut count = 0;
    for &(first, last, slot, allowed) in targets()? {
        for id in first..=last {
            hash.update(id.to_le_bytes());
            hash.update([slot, u8::from(allowed)]);
            count += 1;
        }
    }
    Ok((data, count, format!("{:X}", hash.finalize())))
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
struct Plan {
    row: CharacterRecord,
    card: u32,
    durability: i32,
}
fn plan(
    row: &CharacterRecord,
    recipe: i64,
    a: u16,
    b: u16,
    now: i64,
    random: &mut impl LootRandom,
) -> Result<Option<Plan>, StoreError> {
    if a == b {
        return Ok(None);
    }
    let c = catalog()?;
    let Some(formula) = c.formulas.get(&recipe) else {
        return Ok(None);
    };
    let mut state = row.state()?;
    let prior = state.clone();
    let Some(job) = state.get("expert_job").filter(|v| v.is_object()) else {
        return Ok(None);
    };
    if job["id"].as_i64() != Some(1)
        || job["recipes"]
            .as_array()
            .is_none_or(|r| !r.iter().any(|id| id.as_i64() == Some(recipe)))
    {
        return Ok(None);
    }
    let Some(rank) = job["level"]
        .as_i64()
        .and_then(|n| u8::try_from(n).ok())
        .filter(|n| *n >= formula.learn && *n >= formula.guaranteed && *n <= 11)
    else {
        return Ok(None);
    };
    let Some(durability) = job["durability"]
        .as_i64()
        .and_then(|n| i32::try_from(n).ok())
        .filter(|n| *n >= 1)
    else {
        return Ok(None);
    };
    let Some(previous_exp) = job
        .get("exp")
        .map_or(Some(0), Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .filter(|n| *n >= 0)
    else {
        return Ok(None);
    };
    let old = crate::tutorial_flags::inventory(&state, now);
    let mut bag = old.clone();
    if bag.iter().map(|v| v.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Ok(None);
    }
    if [a, b]
        .iter()
        .any(|slot| crate::tutorial_flags::locked(&state, i32::from(*slot)))
    {
        return Ok(None);
    }
    let (Some(mut card), Some(mut target)) = (
        bag.iter().find(|e| e.0 == i32::from(a)).copied(),
        bag.iter().find(|e| e.0 == i32::from(b)).copied(),
    ) else {
        return Ok(None);
    };
    if c.cards.contains_key(&target.1) {
        std::mem::swap(&mut card, &mut target);
    }
    let Some(rule) = c
        .cards
        .get(&card.1)
        .filter(|r| r.recipe == recipe && r.slots != 0)
    else {
        return Ok(None);
    };
    let expansion = crate::tutorial_flags::expansion(&state);
    if card.2 < 1
        || target.2 != 1
        || !(9..=40 + expansion).contains(&target.0)
        || !((233..=264 + expansion).contains(&card.0)
            || (3..=8).contains(&card.0)
            || (65..=96 + expansion).contains(&card.0)
            || (121..=152 + expansion).contains(&card.0))
    {
        return Ok(None);
    }
    let Some(part) = allowed_target(target.1)? else {
        return Ok(None);
    };
    if rule.slots & (1u32 << part) == 0 {
        return Ok(None);
    }
    let craft = crate::craft::NativeCraftView::read(&state)?;
    let previous =
        craft
            .states
            .get(&target.0)
            .cloned()
            .unwrap_or_else(|| crate::craft::CraftState {
                item: target.1,
                ..Default::default()
            });
    if previous.item != target.1
        || (previous.enchant_stage != 0 && previous.enchant_card == 0)
        || previous.r#type >= 128
        || previous.growth_until != 0
    {
        return Ok(None);
    }
    let at = bag.iter().position(|e| e.0 == card.0).ok_or_else(invalid)?;
    if card.2 == 1 {
        bag.remove(at);
    } else {
        bag[at].2 -= 1;
    }
    let gold = crate::ordinary3_pickup::wallet(&state, "gold");
    let mut paid = gold;
    for cost in formula.costs.chunks_exact(2) {
        if !crate::expert_production::consume(
            &state,
            &mut bag,
            i64::from(cost[0]),
            i64::from(cost[1]),
            &mut paid,
        ) {
            return Ok(None);
        }
    }
    if gold != paid {
        return Ok(None);
    }
    for old in &old {
        if !bag.iter().any(|v| v.0 == old.0)
            && !crate::tutorial_flags::clear_position(&mut state, &prior, old.0, false, now)
        {
            return Ok(None);
        }
    }
    if state.get("equipment_craft").is_none_or(Value::is_null) {
        state["equipment_craft"] = json!({});
    }
    let Some(records) = state["equipment_craft"].as_object_mut() else {
        return Ok(None);
    };
    let expected = crate::craft::CraftState {
        enchant_card: card.1 as u32,
        enchant_stage: 0,
        ..previous
    };
    let key = target.0.to_string();
    if let Some(record) = records.get_mut(&key).filter(|v| v.is_object()) {
        record["EnchantCard"] = json!(card.1);
        record["EnchantStage"] = json!(0);
    } else {
        records.insert(key, serde_json::to_value(&expected).map_err(|_| invalid())?);
    }
    state["expert_job"]["durability"] = json!(durability - 1);
    let [min, max] = c.experience[usize::from(rank - 1)];
    let gain = random.draw(DrawKind::NextRange, i64::from(min), i64::from(max) + 1)?;
    let limit = LIMIT.iter().filter(|&&l| row.level >= l).count().max(1);
    let exp =
        previous_exp.max((i64::from(previous_exp) + gain).min(i64::from(EXP[limit - 1])) as i32);
    state["expert_job"]["exp"] = json!(exp);
    crate::premium_reconcile::ReconcileCatalog::pinned()?
        .refresh_expert(&mut state, i32::from(row.level))?;
    if crate::quests::accepted_ids(&prior)?.contains(&11009) {
        state["expert_job"]["practice"] = json!(11009);
    }
    let Some(next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)?
    else {
        return Ok(None);
    };
    if crate::craft::NativeCraftView::read(&next.state()?)?
        .states
        .get(&target.0)
        != Some(&expected)
    {
        return Ok(None);
    }
    Ok(Some(Plan {
        row: next,
        card: card.1 as u32,
        durability: durability - 1,
    }))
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
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: Context<'_>,
) -> Result<Outcome, StoreError> {
    let deny = || Outcome {
        prepared: None,
        packets: vec![packet(1, 593, vec![0, 20, 0])],
    };
    let Some(selected) =
        selected.filter(|_| context.current && context.phase == "Town" && body.len() == 13)
    else {
        return Ok(deny());
    };
    if u16::from_le_bytes([body[0], body[1]]) != selected.id
        || body[6] != 2
        || body[7] != 0
        || body[10] != 0
    {
        return Ok(deny());
    }
    let recipe = i64::from(i32::from_le_bytes(
        body[2..6].try_into().map_err(|_| invalid())?,
    ));
    let a = u16::from_le_bytes([body[8], body[9]]);
    let b = u16::from_le_bytes([body[11], body[12]]);
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|row| row.id == selected.id) else {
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
    let Some(plan) = plan(&row, recipe, a, b, context.now, &mut TrustedLootRandom)? else {
        return Ok(deny());
    };
    let before = row.state()?;
    let logical = plan.row.state()?;
    let (next, counts) = if crate::legacy_fixed::blocked(&snapshot.globals, &selected.account_id) {
        if crate::expert_production::raw_fixed_rows(&before)
            != crate::expert_production::raw_fixed_rows(&logical)
        {
            return Ok(deny());
        }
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
    } else {
        let counts = crate::expert_production::fixed_counts(&logical)?;
        if let Some(globals) =
            crate::expert_production::updated_globals(&snapshot, &selected.account_id, counts)?
        {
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
        store.save_native_expert_enchant_stage(&snapshot, &next, counts)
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
    let old_craft = crate::craft::NativeCraftView::read(&before)?;
    let new_craft = crate::craft::NativeCraftView::read(&after)?;
    let mut packets = Vec::new();
    for slot in old.iter().chain(&new).map(|e| e.0).collect::<BTreeSet<_>>() {
        let a = old.iter().find(|e| e.0 == slot);
        let b = new.iter().find(|e| e.0 == slot);
        if a == b && !new_craft.changed_from(&old_craft, slot) {
            continue;
        }
        let (item, count) = b.map_or((i64::from(u32::MAX), 0), |e| (e.1, e.2));
        let maximum =
            crate::repair_catalog::max_durability(u32::try_from(item).map_err(|_| invalid())?)?;
        packets.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&after, slot, item, count, maximum)?,
        ));
    }
    let mut ack = vec![1, 1];
    ack.extend(plan.card.to_le_bytes());
    ack.push(0);
    ack.extend((plan.durability as u32).to_le_bytes());
    ack.extend(0u32.to_le_bytes());
    ack.extend(plan.card.to_le_bytes());
    packets.push(packet(1, 593, ack));
    if before["expert_job"].get("exp") != after["expert_job"].get("exp") {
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
