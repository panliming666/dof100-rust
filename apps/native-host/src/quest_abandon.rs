//! Original C32 abandon transaction. Parent/child rules, objective progress,
//! quest-owned consumable, and the post-save quest snapshot follow source.
use crate::{
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::{NativeQuestCatalog, QuestEnvironment, accepted_ids, ids},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

// Original EpicQuests.Objectives.Locked, pinned source epic-quests-meta.json.
const LOCKED: [u32; 33] = [
    12735, 12746, 12786, 12791, 8660, 8661, 8662, 8663, 8664, 8665, 8666, 8667, 8668, 8669, 8670,
    8671, 6220, 6221, 6222, 6223, 6224, 16001, 6413, 6420, 6421, 6422, 6423, 6238, 6239, 12330,
    12313, 12434, 12435,
];

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn packet(class: u8, opcode: u16, body: Vec<u8>, compressed: bool) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed,
    }
}

fn request_id(body: &[u8]) -> Option<u32> {
    let raw = if body.len() >= 4 {
        &body[2..4]
    } else {
        body.get(..2)?
    };
    let id = u32::from(u16::from_le_bytes(raw.try_into().ok()?));
    (id > 0 && id < 30_000).then_some(id)
}

fn remove_object_key(root: &mut Value, field: &str, key: &str) {
    if let Some(map) = root.get_mut(field).and_then(Value::as_object_mut) {
        map.shift_remove(key);
    }
}

// DazzlementCN.Read deserializes an ordered task HashSet and a typed Record;
// when a removed task was present, it serializes the full Record + Box defaults
// rather than retaining unknown fields from the old tower JSON.
fn remove_tower_task(state: &mut Value, id: u32) -> Result<(), StoreError> {
    let Some(tower) = state.get("tower_dazzlement").filter(|v| !v.is_null()) else {
        return Ok(());
    };
    let tasks = tower
        .get("Tasks")
        .map_or(Some(&[][..]), |v| v.as_array().map(Vec::as_slice))
        .ok_or_else(invalid)?;
    let mut unique = Vec::new();
    for task in tasks {
        let task = task
            .as_u64()
            .and_then(|t| u32::try_from(t).ok())
            .ok_or_else(invalid)?;
        if !unique.contains(&task) {
            unique.push(task);
        }
    }
    if !unique.contains(&id) {
        return Ok(());
    }
    unique.retain(|&t| t != id);
    let mut boxes = serde_json::Map::new();
    if let Some(original) = tower.get("Boxes") {
        for (key, b) in original.as_object().ok_or_else(invalid)? {
            let key = key.parse::<i32>().map_err(|_| invalid())?.to_string();
            let items = b
                .get("Items")
                .map_or(Some(&[][..]), |v| v.as_array().map(Vec::as_slice))
                .ok_or_else(invalid)?;
            let mut normalized = Vec::new();
            for item in items {
                normalized.push(json!({"Item":number(item,"Item",0)?, "Count":number(item,"Count",0)?, "ClaimedSlot":number(item,"ClaimedSlot",0)?}));
            }
            boxes.insert(key,json!({"LastDay":number(b,"LastDay",-1)?, "Depth":number(b,"Depth",0)?, "Fixed":number(b,"Fixed",0)?, "Items":normalized}));
        }
    }
    state["tower_dazzlement"] =
        json!({"Boxes":boxes,"Tasks":unique,"Last":number(tower,"Last",-1)?});
    Ok(())
}
fn number(row: &Value, field: &str, fallback: i32) -> Result<i32, StoreError> {
    row.get(field)
        .map_or(Some(fallback), |v| {
            v.as_i64().and_then(|n| i32::try_from(n).ok())
        })
        .ok_or_else(invalid)
}

pub fn plan(
    row: &CharacterRecord,
    id: u32,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let catalog = NativeQuestCatalog::pinned()?;
    let mut state = row.state()?;
    let mut active = accepted_ids(&state)?;
    let done = ids(&state, "completed_quests")?;
    if !active.contains(&id)
        || LOCKED.contains(&id)
        || (matches!(id, 3868 | 3869) && done.contains(&id))
        || catalog.all_step_parent(id)
    {
        return Ok(None);
    }
    let mut clear = BTreeSet::from([id]);
    clear.extend(catalog.all_steps(id));
    if id == 8736 {
        active.retain(|&q| catalog.parent_id(q) != Some(8736));
    }
    active.retain(|q| !clear.contains(q));
    state["accepted_quests"] = json!(active);
    for q in clear {
        for field in [
            "npc_quest_ready",
            "epic_hunt_counts",
            "wisdom_map_ready",
            "quest_hunt_ready",
            "quest_clear_counts",
            "story_map_ready",
            "faction_question_answers",
        ] {
            remove_object_key(&mut state, field, &q.to_string());
        }
    }
    if (3870..=3874).contains(&id)
        && state.get("faction_choice").and_then(Value::as_u64) == Some(u64::from(id))
        && !done.contains(&id)
    {
        state
            .as_object_mut()
            .ok_or_else(invalid)?
            .shift_remove("faction_choice");
    }
    if id == 12122 {
        state
            .as_object_mut()
            .ok_or_else(invalid)?
            .shift_remove("quest_airship_used");
    }
    if (6400..=6403).contains(&id) {
        remove_tower_task(&mut state, id)?;
    }
    if matches!(id, 11009 | 11015 | 10021 | 11018) {
        remove_object_key(&mut state, "expert_job", "practice");
    }
    if dof100_domain::native_pet_quest_step_metadata::pet_quest_source_step(id).is_some() {
        remove_object_key(&mut state, "pet_quest_serial", &id.to_string());
    }
    if id == 5654 {
        let mut bag = crate::period_inventory::effective_inventory(&row.state()?, now);
        if bag.iter().any(|i| i.1 == 4365) {
            let Some(index) = bag
                .iter()
                .rposition(|i| i.1 == 4365 && !crate::tutorial_flags::locked(&state, i.0))
            else {
                return Ok(None);
            };
            if bag[index].2 == 1 {
                bag.remove(index);
            } else {
                bag[index].2 -= 1;
            }
            state = crate::period_inventory::write_effective_inventory(&state, &bag, now)?;
        }
    }
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(Some(next))
}

pub struct AbandonResult {
    pub quest: Option<u32>,
    pub saved: Option<PreparedSessionCommand>,
    pub failure: Option<u8>,
}

pub fn execute(
    store: &NativeMysqlStore,
    row: Option<&CharacterRecord>,
    account: Option<&str>,
    body: &[u8],
    now: i64,
) -> Result<AbandonResult, StoreError> {
    execute_scoped(
        store,
        AbandonScope {
            row,
            account,
            body,
            now,
            authority: None,
        },
    )
}

pub struct AbandonScope<'a> {
    pub row: Option<&'a CharacterRecord>,
    pub account: Option<&'a str>,
    pub body: &'a [u8],
    pub now: i64,
    pub authority: Option<&'a crate::selection_session::RequestedRoster>,
}

pub fn execute_scoped(
    store: &NativeMysqlStore,
    scope: AbandonScope<'_>,
) -> Result<AbandonResult, StoreError> {
    use crate::selection_switch::source_selected_physical;
    let AbandonScope {
        row,
        account,
        body,
        now,
        authority,
    } = scope;
    let fail = |error| {
        Ok(AbandonResult {
            quest: None,
            saved: None,
            failure: Some(error),
        })
    };
    let (Some(row), Some(account), Some(id)) = (row, account, request_id(body)) else {
        return fail(20);
    };
    if account != row.account_id {
        return fail(7);
    }
    let attempt = (|| {
        let snapshot = store.account_snapshot(account)?;
        if crate::selection_session::fixed_view_revision(&snapshot, account)?
            != authority.and_then(|a| a.fixed_revision)
        {
            return Err(StoreError::RevisionConflict);
        }
        let before = snapshot
            .characters
            .iter()
            .find(|p| p.id == row.id)
            .ok_or(StoreError::RevisionConflict)?;
        let logical = authority.map_or(row, |a| &a.row);
        if source_selected_physical(&snapshot, logical)? != *before
            || (row != before && source_selected_physical(&snapshot, row)? != *before)
        {
            return Err(StoreError::RevisionConflict);
        }
        let Some(next) = plan(logical, id, now)? else {
            return Ok(None);
        };
        let next = source_selected_physical(&snapshot, &next)?;
        let next = crate::selection_switch::commit_projection(&snapshot, before, &next, now)?;
        store
            .save_native_character_no_cera_delta_stage(&snapshot, &next)
            .map(Some)
    })();
    match attempt {
        Ok(Some(saved)) => Ok(AbandonResult {
            quest: Some(id),
            saved: Some(saved),
            failure: None,
        }),
        Ok(None) | Err(StoreError::Unavailable | StoreError::RevisionConflict) => fail(7),
        Err(error) => Err(error),
    }
}

/// Source applies the saved selected row before publishing the optional
/// inventory delta, C32 ACK, reset, active + completed snapshot, and offers.
pub fn publish(
    before: &CharacterRecord,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    quest: u32,
    now: i64,
    environment: &QuestEnvironment<'_>,
    mut send: impl FnMut(EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    if quest == 5654 {
        let old = crate::selection_switch::source_selected_runtime(snapshot, before)
            .map_err(std::io::Error::other)?;
        let new = crate::selection_switch::source_selected_runtime(snapshot, row)
            .map_err(std::io::Error::other)?;
        let old = crate::period_inventory::effective_inventory(
            &old.state().map_err(std::io::Error::other)?,
            now,
        );
        let new = crate::period_inventory::effective_inventory(
            &new.state().map_err(std::io::Error::other)?,
            now,
        );
        let slots = old
            .iter()
            .chain(new.iter())
            .map(|i| i.0)
            .collect::<BTreeSet<_>>();
        for slot in slots {
            let prior = old.iter().find(|i| i.0 == slot);
            let current = new.iter().find(|i| i.0 == slot);
            if prior == current {
                continue;
            }
            let (item, count) = current.map_or((i64::from(u32::MAX), 0), |i| (i.1, i.2));
            let body = crate::ordinary3_pickup::item_update(
                &row.state().map_err(std::io::Error::other)?,
                slot,
                item,
                count,
                0,
            )
            .map_err(std::io::Error::other)?;
            send(packet(0, 14, body, false))?;
        }
    }
    let mut ack = vec![1];
    ack.extend((quest as u16).to_le_bytes());
    send(packet(1, 32, ack, false))?;
    send(packet(0, 345, vec![0; 20], false))?;
    let catalog = NativeQuestCatalog::pinned().map_err(std::io::Error::other)?;
    let runtime = crate::selection_switch::source_selected_runtime(snapshot, row)
        .map_err(std::io::Error::other)?;
    let progress = NativeQuestProgressView::new(
        &runtime,
        catalog,
        NativeQuestProgressCatalog::pinned().map_err(std::io::Error::other)?,
        now,
    )
    .map_err(std::io::Error::other)?;
    send(packet(
        0,
        561,
        progress.active561().map_err(std::io::Error::other)?,
        false,
    ))?;
    send(packet(
        0,
        342,
        catalog
            .completed342_body(row)
            .map_err(std::io::Error::other)?,
        true,
    ))?;
    send(packet(
        0,
        21,
        catalog
            .entry_view(&runtime, environment)
            .map_err(std::io::Error::other)?
            .available_quest21()
            .to_vec(),
        false,
    ))?;
    Ok(())
}

/// Collected packet trace of the same production publication path.
pub fn packets(
    before: &CharacterRecord,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    quest: u32,
    now: i64,
    environment: &QuestEnvironment<'_>,
) -> std::io::Result<Vec<EntryPacket>> {
    let mut packets = Vec::new();
    publish(before, snapshot, row, quest, now, environment, |packet| {
        packets.push(packet);
        Ok(())
    })?;
    Ok(packets)
}

/// The source clears the story walk after optional chalice N14, even when
/// the subsequent ACK or another quest snapshot write fails.
pub struct AbandonPublication<'a> {
    pub before: &'a CharacterRecord,
    pub snapshot: &'a NativeAccountSnapshot,
    pub row: &'a CharacterRecord,
    pub quest: u32,
    pub now: i64,
    pub environment: &'a QuestEnvironment<'a>,
    pub pending: &'a mut Option<Value>,
}

pub fn publish_session(
    publication: AbandonPublication<'_>,
    mut send: impl FnMut(EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let AbandonPublication {
        before,
        snapshot,
        row,
        quest,
        now,
        environment,
        pending,
    } = publication;
    publish(before, snapshot, row, quest, now, environment, |packet| {
        if packet.class == 1 && packet.opcode == 32 {
            *pending = None;
        }
        send(packet)
    })
}

pub struct AbandonCache<'a> {
    pub selected: &'a mut Option<CharacterRecord>,
    pub owner_snapshot: &'a mut Option<NativeAccountSnapshot>,
    pub roster: &'a mut [CharacterRecord],
    pub authority: &'a mut BTreeMap<u16, crate::selection_session::RequestedRoster>,
    pub accepted: &'a mut Vec<u32>,
}

/// ApplyTicketRow changes the current Selected and its matching old Roster
/// entry, not an unrelated character's cached raw/hidden material authority.
pub fn adopt_saved(
    saved: PreparedSessionCommand,
    cache: AbandonCache<'_>,
) -> Result<(), StoreError> {
    let row = saved.character;
    let view = crate::selection_session::RequestedRoster::from_physical(&saved.snapshot, &row)?;
    *cache.accepted = accepted_ids(&row.state()?)?;
    if let Some(cached) = cache.roster.iter_mut().find(|cached| cached.id == row.id) {
        *cached = row.clone();
    }
    cache.authority.insert(row.id, view);
    *cache.selected = Some(row);
    *cache.owner_snapshot = Some(saved.snapshot);
    Ok(())
}

/// Only the pinned QuestCatalog's show-on-event IDs are relevant to C32 N21.
/// This is not the general N108 activity HUD or permission to execute events.
const OFFER_EVENT_IDS: [u16; 10] = [364, 368, 455, 2245, 2301, 2631, 2646, 4171, 9999, 10003];

pub struct ConfiguredQuestActivity {
    pub visible_events: BTreeSet<u16>,
    pub sanctuary_week: i32,
}
impl ConfiguredQuestActivity {
    pub fn view(&self) -> QuestEnvironment<'_> {
        QuestEnvironment {
            visible_events: &self.visible_events,
            sanctuary_week: self.sanctuary_week,
        }
    }
}

/// Source ActivityControl constructor appends missing legacy entries in order
/// while a slot remains. The present (even disabled) 2107 setting replaces
/// standalone 368/851; the full-capacity old file can lack that setting.
/// Sanctuary's original MayPeriod returns day 14 whenever explicitly enabled.
pub fn configured_quest_activity(
    file: Option<&std::path::Path>,
) -> Result<ConfiguredQuestActivity, StoreError> {
    let disabled = || ConfiguredQuestActivity {
        visible_events: BTreeSet::new(),
        sanctuary_week: -1,
    };
    let Some(file) = file else {
        return Ok(disabled());
    };
    let raw = match std::fs::read(file) {
        Ok(raw) => raw,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(disabled()),
        Err(_) => return Err(StoreError::Unavailable),
    };
    let value: Value = serde_json::from_slice(&raw).map_err(|_| invalid())?;
    if value["Revision"].as_i64().is_none_or(|r| r < 0) {
        return Err(invalid());
    }
    let master = value["MasterEnabled"].as_bool().ok_or_else(invalid)?;
    let entries = value["Events"]
        .as_array()
        .filter(|entries| entries.len() <= 256)
        .ok_or_else(invalid)?;
    let mut present = BTreeSet::new();
    let mut visible = BTreeSet::new();
    for entry in entries {
        let id = entry["Id"]
            .as_u64()
            .and_then(|id| u16::try_from(id).ok())
            .filter(|id| *id > 0)
            .ok_or_else(invalid)?;
        if !present.insert(id)
            || entry["Name"]
                .as_str()
                .is_none_or(|name| name.trim().is_empty() || name.encode_utf16().count() > 80)
        {
            return Err(invalid());
        }
        if entry["Enabled"].as_bool().ok_or_else(invalid)? && master {
            visible.insert(id);
        }
    }
    // Missing entries after 2107 never change whether the alias exists.
    for id in [10003, 320, 313, 2107] {
        if present.len() < 256 {
            present.insert(id);
        }
    }
    if present.contains(&2107) {
        visible.remove(&368);
        if visible.contains(&2107) {
            visible.insert(368);
        }
    }
    visible.retain(|id| OFFER_EVENT_IDS.contains(id));
    let sanctuary_week = if visible.contains(&2646) { 2 } else { -1 };
    Ok(ConfiguredQuestActivity {
        visible_events: visible,
        sanctuary_week,
    })
}
