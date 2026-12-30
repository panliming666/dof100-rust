//! Original solo Wisdom admission debit and post-commit entry rendering.
//! This module does not publish packets or install a live run before SQL succeeds.
use super::{DUNGEON, RewardPlan, Run, invalid};
use crate::{
    ordinary3_entry::Ordinary3Context,
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};

pub fn metadata() -> Result<&'static Value, StoreError> {
    static DATA: OnceLock<Result<Value, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let value: Value = serde_json::from_slice(include_bytes!(
            "../../resources/native-entry/wisdom-entry-catalog.json"
        ))
        .map_err(|_| invalid())?;
        if value["SourceCommit"] != "fd72e69992bcdf9cf46257469944832420df8a28"
            || value["Dungeon"] != DUNGEON
            || value["EntryRule"] != Value::Null
            || value["Maps"].as_array().is_none_or(|v| v.len() != 5)
            || value["AutoQuest"]["Id"] != 9000
            || value["AutoQuestParent"] != 0
        {
            return Err(invalid());
        }
        Ok(value)
    })
    .as_ref()
    .map_err(|e| *e)
}
#[derive(Default)]
pub struct CostSettings {
    pub free_tickets: bool,
    pub privilege: bool,
    pub ring_stone: bool,
    /// Actual enabled event IDs after the master switch, supplied by the server.
    pub active_events: BTreeSet<u16>,
}
/// Dispatch's actual-fatigue bookkeeping is after successful Core, never a
/// C16 publisher-failure cleanup. A pet is credited only while still equipped.
pub fn after_dispatch_fatigue(
    runtime: &mut RoomRuntime,
    before: &CharacterRecord,
    after: &CharacterRecord,
    now: i64,
) -> Result<(), StoreError> {
    if before.id != after.id || !matches!(runtime.phase.as_str(), "DungeonSelect" | "Dungeon") {
        return Ok(());
    }
    let used = |row: &CharacterRecord| -> Result<u16, StoreError> {
        let body =
            crate::entry_selection::source_getter_selection_bodies(row, now, true)?.fatigue36;
        Ok(u16::from_le_bytes([body[0], body[1]]))
    };
    let paid = i32::from(used(after)?)
        .saturating_sub(i32::from(used(before)?))
        .max(0);
    if paid > 0 {
        runtime.material_run_paid = true;
        if runtime.entry_pet_serial != 0
            && crate::ordinary3_entry::pet_serial(after)? == runtime.entry_pet_serial
        {
            runtime.pet_fatigue_paid = runtime.pet_fatigue_paid.wrapping_add(paid);
        }
    }
    Ok(())
}
fn allowed(state: &Value, slot: i32) -> bool {
    (121..=152 + crate::tutorial_flags::expansion(state)).contains(&slot)
}
fn stone_end(state: &Value, slot: i32) -> i64 {
    let Some(pair) = state["adventure_item_expiry"][slot.to_string()]
        .as_array()
        .filter(|v| v.len() == 2)
    else {
        return 0;
    };
    if !matches!(pair[0].as_i64(), Some(490024545 | 490022159)) {
        return 0;
    }
    pair[1]
        .as_i64()
        .filter(|v| (1..=253_402_300_799).contains(v))
        .unwrap_or(0)
}
/// The original PlanGuideCost, with the weekly/flower/Neo event switches kept
/// independent. Normal legacy stones/tickets retain the source slot>=3 rule.
pub fn cost(state: &Value, now: i64, settings: &CostSettings) -> Result<Option<Value>, StoreError> {
    state.as_object().ok_or_else(invalid)?;
    let mut items = crate::period_inventory::effective_inventory(state, now);
    let usable = |slot: i32, count: i64| {
        slot >= 3 && count > 0 && !crate::terranium_sale::locked_for_craft(state, slot)
    };
    let pass = items
        .iter()
        .any(|&(slot, item, count)| item == 10314853 && usable(slot, count));
    let mut left = if pass {
        1
    } else {
        18 - i64::from(settings.privilege) * 2 - i64::from(settings.ring_stone)
    };
    let stone = |slot: i32, item: i64| match item {
        490022559 => settings.active_events.contains(&2208) && allowed(state, slot),
        490025793 => settings.active_events.contains(&2370) && allowed(state, slot),
        490024541 => settings.active_events.contains(&2631) && allowed(state, slot),
        490708185 | 490024545 | 490022159 | 10312874 => true,
        _ => false,
    };
    let order = |slot: i32, item: i64| match item {
        490024545 | 490022159 if stone_end(state, slot) > 0 => {
            621_355_968_000_000_000 + stone_end(state, slot) * 10_000_000
        }
        490708185 => i64::MAX - 4,
        490024545 => i64::MAX - 3,
        490022159 => i64::MAX - 2,
        490022559 | 490025793 | 490024541 => i64::MAX - 1,
        _ => i64::MAX,
    };
    let mut payable = items
        .iter()
        .copied()
        .filter(|&(slot, item, count)| {
            usable(slot, count)
                && if pass {
                    item == 10314853
                } else {
                    stone(slot, item)
                }
        })
        .collect::<Vec<_>>();
    payable.sort_by_key(|&(slot, item, _)| (order(slot, item), slot));
    let mut next = state.clone();
    if settings.free_tickets {
        return Ok(Some(next));
    }
    for (slot, item, count) in payable {
        if items.iter().filter(|i| i.0 == slot).count() != 1 {
            return Ok(None);
        }
        let take = left.min(count);
        let at = items
            .iter()
            .position(|i| *i == (slot, item, count))
            .ok_or_else(invalid)?;
        items.remove(at);
        if count > take {
            items.push((slot, item, count - take));
        } else if !crate::tutorial_flags::clear_position(&mut next, state, slot, false, now) {
            return Ok(None);
        }
        left -= take;
        if left == 0 {
            return crate::period_inventory::write_remaining_inventory(&next, &items, now)
                .map(Some);
        }
    }
    Ok(None)
}
fn number(value: &Value, key: &str, default: i32) -> Result<i32, StoreError> {
    value
        .get(key)
        .filter(|v| !v.is_null())
        .map_or(Ok(default), |v| {
            v.as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .ok_or_else(invalid)
        })
}
pub fn fatigue(state: &Value, now: i64) -> i32 {
    crate::daily_fatigue::normalize_fatigue(state, now)
        .ok()
        .and_then(|state| {
            if !state["fatigue"].is_number() {
                return Some(156);
            }
            let raw = number(&state, "fatigue", 156).ok()?;
            let limit = number(&state, "fatigue_limit", 156).unwrap_or(156).max(0);
            Some(raw.clamp(0, limit))
        })
        .unwrap_or(156)
}
/// Source PrepareQuestDungeon's candidate, including fatigue and the actual
/// automatic mission. SQL CAS/pruning and runtime fixed-pool projection follow.
pub fn debit(
    row: &CharacterRecord,
    difficulty: u8,
    now: i64,
    settings: &CostSettings,
    fatigue_multiplier: i32,
) -> Result<Option<CharacterRecord>, StoreError> {
    if row.level < 96
        || difficulty > 1
        || fatigue_multiplier != 0 && fatigue(&row.state()?, now) < 1
    {
        return Ok(None);
    }
    let normalized = crate::daily_fatigue::normalize_fatigue(&row.state()?, now)?;
    let Some(mut state) = cost(&normalized, now, settings)? else {
        return Ok(None);
    };
    let limit = number(&state, "fatigue_limit", 156)?.clamp(0, 65535);
    let current = number(&state, "fatigue", limit)?.clamp(0, limit);
    let cost = 8i32
        .checked_mul(fatigue_multiplier)
        .ok_or_else(invalid)?
        .clamp(0, current);
    state["fatigue"] = json!(current - cost);
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    let mut active = crate::quests::accepted_ids(&state)?;
    let completed = quests.effective_completed(row)?;
    let q = &metadata()?["AutoQuest"];
    // The complete original 9000 definition is exported, not inferred from ID.
    if q["Min"] != 96
        || q["Max"] != 99
        || q["Event"] != 0
        || q["Previous"] != json!([])
        || q["Excluded"] != json!([])
        || q["Chain"] != 0
        || q["Grade"] != "`[automission]`"
    {
        return Err(invalid());
    }
    if !active.contains(&9000)
        && !completed.contains(&9000)
        && row.level <= 99
        && quests.acceptance_character_eligible(row, 9000)?
        && crate::quests::faction_visible(&state, 9000, &active, &completed)
    {
        active.push(9000);
        state["accepted_quests"] = json!(active);
    }
    let mut next = row.clone();
    next.state_json = crate::source_state_json::state(&state)?;
    Ok(Some(next))
}
pub struct EntryPlan {
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    pub packets: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn decode(value: &Value) -> Result<Vec<u8>, StoreError> {
    STANDARD
        .decode(value.as_str().ok_or_else(invalid)?)
        .map_err(|_| invalid())
}
pub fn inventory_changes(
    before: &CharacterRecord,
    character: &CharacterRecord,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let mut packets = Vec::new();
    let old = crate::period_inventory::effective_inventory(&before.state()?, now);
    let new = crate::period_inventory::effective_inventory(&character.state()?, now);
    for slot in old
        .iter()
        .chain(new.iter())
        .map(|i| i.0)
        .collect::<BTreeSet<_>>()
    {
        let a = old
            .iter()
            .find(|i| i.0 == slot)
            .copied()
            .unwrap_or_default();
        let b = new
            .iter()
            .find(|i| i.0 == slot)
            .copied()
            .unwrap_or_default();
        if a != b {
            packets.push(packet(
                0,
                14,
                crate::ordinary3_pickup::item_update(
                    &character.state()?,
                    slot,
                    if b.1 > 0 { b.1 } else { i64::from(u32::MAX) },
                    b.2,
                    0,
                )?,
            ));
        }
    }
    Ok(packets)
}
/// Only call after the matching entry candidate has committed. Failed SQL must
/// neither adopt this run nor publish its N14/ACK/profile/N1774 sequence.
pub fn after_commit(
    snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    character: &CharacterRecord,
    context: &Ordinary3Context<'_, '_>,
    difficulty: u8,
    boss_map: u32,
    reward_plan: RewardPlan,
) -> Result<EntryPlan, StoreError> {
    if difficulty > 1
        || super::reward_actor(boss_map)? == 0
        || character.id != before.id
        || character.account_id != before.account_id
    {
        return Err(invalid());
    }
    let data = metadata()?;
    let mut packets = inventory_changes(before, character, context.now)?;
    let mut runtime = context.runtime.clone();
    runtime.pre_dungeon_town = runtime.town;
    runtime.pre_dungeon_area = runtime.area;
    runtime.pre_dungeon_x = runtime.x;
    runtime.pre_dungeon_y = runtime.y;
    runtime.pre_dungeon_dir = runtime.dir;
    runtime.dungeon_id = DUNGEON;
    runtime.dungeon_difficulty = difficulty;
    runtime.map_id = 100000221;
    runtime.room = 0;
    runtime.ground_drops.clear();
    runtime.player_dead = false;
    runtime.kills = 0;
    runtime.op43_count = 0;
    runtime.picked_drops.clear();
    runtime.room_kills.clear();
    runtime.killed_by_map.clear();
    runtime.destroyed_quest_objects.clear();
    runtime.loaded_rooms.clear();
    runtime.pending_room = Some([0, 0, 100000221]);
    runtime.pending_story_object = None;
    runtime.settlement_started = false;
    runtime.settlement_published = false;
    runtime.cards = Default::default();
    runtime.entry_pet_serial = crate::ordinary3_entry::pet_serial(character)?;
    runtime.pet_fatigue_paid = 0;
    runtime.material_run_paid = false;
    runtime.op31_sent = false;
    runtime.special_peer_ready_map = 0;
    runtime.special_peer_published_map = 0;
    runtime.active_dungeon_route = None;
    runtime.siroco_chain_quest = 0;
    runtime.dungeon_entered_at_ticks = context.entered_ticks;
    runtime.phase = "DungeonSelect".into();
    runtime.backpack_init_sent = true;
    runtime.room_load = context.loopback;
    let accepted = crate::quests::accepted_ids(&character.state()?)?;
    let changed = before != character && accepted != runtime.accepted_quests;
    if before != character {
        runtime.accepted_quests = accepted;
    }
    packets.push(packet(
        0,
        9,
        vec![
            1,
            0,
            15,
            39,
            0,
            0,
            context.actor.region,
            context.actor.channel,
            0,
            3,
            0,
        ],
    ));
    let mut ack = vec![1, 3];
    ack.extend(character.id.to_le_bytes());
    packets.push(packet(1, 16, ack));
    if changed {
        packets.push(packet(
            0,
            561,
            crate::quest_progress::NativeQuestProgressView::new(
                character,
                crate::quests::NativeQuestCatalog::pinned()?,
                crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
                context.now,
            )?
            .active561()?,
        ));
    }
    // This helper owns the single physical->GetInventory projection. Source
    // Selected already has that view; invert only this read-only argument.
    let physical = crate::selection_switch::source_selected_physical(snapshot, character)?;
    packets.extend(crate::dungeon_entry::profile(
        snapshot,
        &physical,
        context.actor,
        context.now,
        DUNGEON,
        decode(&data["Permission"])?,
    )?);
    packets.push(packet(
        0,
        28,
        decode(&data["Info"][usize::from(difficulty)]["Body"])?,
    ));
    packets.push(packet(
        0,
        1774,
        vec![reward_plan.native_type, reward_plan.pillar_type],
    ));
    packets.push(packet(
        0,
        29,
        decode(&data["Maps"][0]["Bodies"][0]["Body"])?,
    ));
    let state = character.state()?;
    let limit = number(&state, "fatigue_limit", 156)?.clamp(0, 65535);
    let left = number(&state, "fatigue", limit)?.clamp(0, limit);
    let mut body = ((limit - left) as u16).to_le_bytes().to_vec();
    body.extend((limit as u16).to_le_bytes());
    body.extend([0; 6]);
    packets.push(packet(0, 36, body));
    packets.push(packet(
        0,
        120,
        crate::entry_static::TownLiteral::N120.body().to_vec(),
    ));
    runtime.wisdom = Some(Run {
        boss_map,
        reward_plan: Some(reward_plan.clone()),
        loot_plan: Some(reward_plan.rewards),
        ..Run::default()
    });
    Ok(EntryPlan {
        character: character.clone(),
        runtime,
        packets,
    })
}
