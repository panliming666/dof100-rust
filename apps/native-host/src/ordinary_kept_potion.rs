//! Original ordinary held 2600020 only. It uses the one persisted wall-clock
//! cooldown and existing title counter, never creates a product or title reward.
use crate::{
    personal_cargo_sort::{exact_triple, slot_evidence, unmapped},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use dof100_domain::native_regular_potion_metadata::{
    PotionSourceDeclaration, potion_source_declaration,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const ITEM: u32 = 2600020;
const TITLE: u32 = 6579;
const DELAY: i64 = 1_200_000;
const KEY: &str = "354";
const MAX_COUNT: i64 = 500;

#[derive(Clone, Copy)]
pub(crate) struct Request {
    slot: u16,
    instance: u32,
}
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    // The actual #484 compact ordinary main-bag request.
    if body.len() != 10 || u32::from_le_bytes(body[6..10].try_into().ok()?) != ITEM {
        return None;
    }
    Some(Request {
        slot: u16::from_le_bytes(body[..2].try_into().ok()?),
        instance: u32::from_le_bytes(body[2..6].try_into().ok()?),
    })
}
fn rule() -> bool {
    matches!(potion_source_declaration(ITEM), Some(PotionSourceDeclaration::Regular(row))
      if row.minimum_level == 1 && row.delay_ms == DELAY as u32 && row.timer_key == 354
      && row.keep && row.title == TITLE && row.second_title == 0)
}
/// The fixed C4 source archive permits only this one original retained
/// numeric deadline. All other unsupported kept-potion state remains gated.
pub(crate) fn retained_archive(state: &Value) -> bool {
    match state.get("potion_cooldowns") {
        None | Some(Value::Null) => true,
        Some(v) => v.as_object().is_some_and(|map| {
            map.len() == 1 && map.get(KEY).and_then(Value::as_i64).is_some_and(|n| n >= 0)
        }),
    }
}
/// The original readers parse signed/whitespace numeric property names.
/// A legacy alias must never be hidden from this strict owned use scope.
pub(crate) fn canonical_position_metadata(state: &Value) -> bool {
    for name in [
        "equipment_lock",
        "inventory_locks",
        "sort_lock",
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
    ] {
        let Some(value) = state.get(name).filter(|v| !v.is_null()) else {
            continue;
        };
        let Some(map) = value.as_object() else {
            return false;
        };
        if map.keys().any(|key| {
            key.parse::<i32>()
                .ok()
                .is_none_or(|slot| slot < 0 || key != &slot.to_string())
        }) {
            return false;
        }
    }
    true
}
fn other_state(mut state: Value) -> Value {
    if let Some(root) = state.as_object_mut() {
        for key in ["inventory", "potion_cooldowns", "title_actions"] {
            root.remove(key);
        }
    }
    state
}
fn unrelated_rows(state: &Value, slot: i32) -> Option<Vec<Value>> {
    let mut rows = state["inventory"]
        .as_array()?
        .iter()
        .filter(|v| v.get(0).and_then(Value::as_i64) != Some(i64::from(slot)))
        .cloned()
        .collect::<Vec<_>>();
    rows.sort_by_key(|v| v.get(0).and_then(Value::as_i64));
    Some(rows)
}
fn plan(
    row: &CharacterRecord,
    request: Request,
    now_ms: u64,
) -> Result<Option<(CharacterRecord, i64)>, StoreError> {
    let Some(now) = i64::try_from(now_ms).ok().filter(|n| *n > 0) else {
        return Ok(None);
    };
    let Some(deadline) = now.checked_add(DELAY) else {
        return Ok(None);
    };
    if !rule() || row.level < 1 {
        return Ok(None);
    }
    let seconds = now / 1000;
    let before = row.state()?;
    if !retained_archive(&before) || !canonical_position_metadata(&before) {
        return Ok(None);
    }
    // Source fixture proved the unaccepted title branch; no unverified N561
    // publication or title hand-in path is admitted by this isolated use.
    if crate::quests::accepted_ids(&before)?.contains(&TITLE) {
        return Ok(None);
    }
    let slot = i32::from(request.slot);
    if !((3..=8).contains(&slot)
        || (65..=96 + crate::tutorial_flags::expansion(&before)).contains(&slot))
        || crate::tutorial_flags::locked(&before, slot)
        || crate::period_inventory::classify(i64::from(ITEM)) != 0
        || unmapped(&before, false)
        || slot_evidence(&before, slot)
    {
        return Ok(None);
    }
    let mut kept = match before.get("potion_cooldowns") {
        None | Some(Value::Null) => json!({}),
        Some(value) if value.is_object() => value.clone(),
        _ => return Ok(None),
    };
    if kept
        .get(KEY)
        .filter(|v| !v.is_null())
        .is_some_and(|v| v.as_i64().is_none_or(|n| n > now))
    {
        return Ok(None);
    }
    // Read existing canonical source-effective inventory, reject malformed/
    // ambiguous siblings (source cannot debit a hidden or unreadable stack).
    let mut bag = crate::tutorial_flags::inventory(&before, seconds);
    let mut seen = BTreeSet::new();
    if bag.iter().any(|r| !seen.insert(r.0))
        || bag.iter().any(|r| !exact_triple(&before, false, *r))
        || before["inventory"]
            .as_array()
            .is_none_or(|rows| rows.len() != bag.len())
    {
        return Ok(None);
    }
    let Some(at) = bag
        .iter()
        .position(|r| r.0 == slot && r.1 == i64::from(ITEM))
    else {
        return Ok(None);
    };
    if !(1..=i64::from(i32::MAX)).contains(&bag[at].2) {
        return Ok(None);
    }
    let mut state = before.clone();
    let remaining = bag[at].2 - 1;
    if remaining == 0 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &before, slot, false, seconds) {
            return Ok(None);
        }
    } else {
        bag[at].2 = remaining;
    }
    let mut next = crate::period_inventory::write_effective_inventory(&state, &bag, seconds)?;
    if other_state(before.clone()) != other_state(next.clone())
        || before["potion_cooldowns"] != next["potion_cooldowns"]
        || before["title_actions"] != next["title_actions"]
        || unrelated_rows(&before, slot) != unrelated_rows(&next, slot)
    {
        return Ok(None);
    }
    let mut visible = crate::tutorial_flags::inventory(&next, seconds);
    visible.sort_unstable();
    bag.sort_unstable();
    if visible != bag {
        return Ok(None);
    }
    // Original Keep=true writes wall time on the very same bag commit.
    kept[KEY] = json!(deadline);
    next["potion_cooldowns"] = kept;
    // Original TitleBook.Advance requires minimum Lv10, incomplete title,
    // and clamps to 500. No quest completion or reward item is granted.
    if row.level >= 10 && !crate::quests::ids(&before, "completed_quests")?.contains(&TITLE) {
        let mut actions = match before.get("title_actions") {
            None | Some(Value::Null) => json!({}),
            Some(value) if value.is_object() => value.clone(),
            _ => return Ok(None),
        };
        let title = TITLE.to_string();
        let prior = match actions.get(&title) {
            None | Some(Value::Null) => 0,
            Some(v) => match v.as_i64().and_then(|n| i32::try_from(n).ok()) {
                Some(n) => i64::from(n.max(0)),
                None => return Ok(None),
            },
        };
        if prior < MAX_COUNT {
            actions[title] = json!(prior + 1);
            next["title_actions"] = actions;
        }
    }
    let mut candidate = row.clone();
    candidate.state_json = next.to_string();
    Ok(Some((candidate, remaining)))
}

/// Fixed source C4 sets InLoginRoom for ordinary channel22 Town38/area1
/// (GameServer.cs:3310-3311). Actual #484 uses C4+C1715, without leaving
/// that location, and the original C44 accepts the already held item.
/// Preserve every other prior gate, allowing only that exact login room.
pub(crate) fn legal_room(runtime: &crate::room_loading::RoomRuntime, entry_pending: bool) -> bool {
    runtime.phase == "Town"
        && runtime.backpack_init_sent
        && !entry_pending
        && (!runtime.in_login_room
            || (runtime.town == 38
                && runtime.area == 1
                && runtime.dungeon_id == 0
                && runtime.map_id == 0
                && runtime.pending_room.is_none()
                && runtime.wisdom.is_none()))
        && runtime.active_dungeon_route.is_none()
        && runtime.pending_story_walk.is_none()
        && runtime.siroco_chain_quest == 0
        && !runtime.player_dead
}
pub(crate) struct Context {
    pub current: bool,
    pub legal: bool,
    pub now_ms: u64,
    pub fixed_revision: Option<i64>,
}
pub(crate) struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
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
fn denied(request: Request) -> Outcome {
    let mut fail = vec![0, 20, 0, 0];
    fail.extend(request.instance.to_le_bytes());
    fail.extend(ITEM.to_le_bytes());
    Outcome {
        prepared: None,
        packets: vec![packet(1, 44, fail)],
    }
}
/// C# normally prunes missing skill-switch parts on this save. That other
/// mutation is not proven by the controlled #484 use; reject rather than
/// silently modify an unrelated register. The physical projection itself is
/// unchanged, except its already validated removal of runtime fixed rows.
pub(crate) fn unchanged_commit_projection(
    snapshot: &crate::store::NativeAccountSnapshot,
    physical: &CharacterRecord,
    planned: &CharacterRecord,
    seconds: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let candidate = crate::selection_switch::source_selected_physical(snapshot, planned)?;
    let next = crate::selection_switch::commit_projection(snapshot, physical, &candidate, seconds)?;
    Ok((next == candidate).then_some(next))
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    request: Request,
    context: Context,
) -> Result<Outcome, StoreError> {
    let Some(row) = selected.filter(|_| context.current && context.legal) else {
        return Ok(denied(request));
    };
    let seconds = match i64::try_from(context.now_ms) {
        Ok(v) if v > 0 => v / 1000,
        _ => return Ok(denied(request)),
    };
    let snapshot = store.account_snapshot(&row.account_id)?;
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|v| v.id == row.id && v.account_id == row.account_id)
    else {
        return Ok(denied(request));
    };
    if crate::legacy_fixed::blocked(&snapshot.globals, &row.account_id) {
        return Ok(denied(request));
    }
    let runtime = if row.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, row)?
    } else {
        row.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &runtime)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
            != context.fixed_revision
    {
        return Ok(denied(request));
    }
    let (planned, remaining) = match plan(&runtime, request, context.now_ms) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(denied(request)),
        Err(e) => return Err(e),
    };
    let Some(next) = unchanged_commit_projection(&snapshot, physical, &planned, seconds)? else {
        return Ok(denied(request));
    };
    let item = if remaining == 0 { u32::MAX } else { ITEM };
    let update = crate::ordinary3_pickup::item_update(
        &next.state()?,
        i32::from(request.slot),
        i64::from(item),
        remaining,
        crate::repair_catalog::max_durability(item)?,
    )?;
    let mut ack = vec![1];
    ack.extend(request.slot.to_le_bytes());
    ack.push(0);
    ack.extend(request.instance.to_le_bytes());
    ack.extend(ITEM.to_le_bytes());
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(denied(request));
        }
        Err(e) => return Err(e),
    };
    Ok(Outcome {
        prepared: Some(saved),
        packets: vec![packet(1, 44, ack), packet(0, 14, update)],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{AccountRecord, NativeAccountSnapshot};
    use base64::{Engine, engine::general_purpose::STANDARD};

    #[test]
    #[ignore = "actual isolated original #484 held product; malformed negatives are planner-only, no DB writes"]
    fn source_owned_kept_potion_guard_negatives() {
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_KEPT_POTION_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
        assert_eq!(source["Complete"], true);
        let case = source["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["Label"] == "expired-use")
            .unwrap();
        let before = &case["Before"];
        let row: CharacterRecord =
            serde_json::from_str(before["Characters"][0].as_str().unwrap()).unwrap();
        let account: AccountRecord =
            serde_json::from_str(before["Accounts"][0].as_str().unwrap()).unwrap();
        assert_eq!(row.account_id, account.id);
        assert_eq!(
            row.account_id,
            std::env::var("CN100_TEST_GAME_OWNER").unwrap()
        );
        let globals: Value = serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
        let now = case["Now"].as_u64().unwrap();
        let request = parse(&STANDARD.decode(case["Body"].as_str().unwrap()).unwrap()).unwrap();
        let slot = request.slot;
        // Use the existing actual selection adapter, not a guessed room
        // shape; source #484's current role is the same owner fixture.
        let mut room = crate::room_loading::RoomRuntime::default();
        room.apply_ordinary_selection(None, &row, false, 0).unwrap();
        assert!(room.in_login_room && room.town == 38 && room.area == 1);
        assert!(legal_room(&room, false));
        assert!(!legal_room(&room, true));
        let mut denied = Vec::new();
        let mut wrong = room.clone();
        wrong.town = 40;
        denied.push(wrong);
        let mut wrong = room.clone();
        wrong.area = 2;
        denied.push(wrong);
        let mut wrong = room.clone();
        wrong.phase = "Dungeon".into();
        denied.push(wrong);
        let mut wrong = room.clone();
        wrong.backpack_init_sent = false;
        denied.push(wrong);
        let mut wrong = room.clone();
        wrong.player_dead = true;
        denied.push(wrong);
        let mut wrong = room.clone();
        wrong.dungeon_id = 3;
        denied.push(wrong);
        let mut wrong = room.clone();
        wrong.map_id = 1;
        denied.push(wrong);
        let mut wrong = room.clone();
        wrong.pending_room = Some([0, 0, 1]);
        denied.push(wrong);
        let mut wrong = room.clone();
        wrong.siroco_chain_quest = 1;
        denied.push(wrong);
        assert_eq!(denied.len(), 9);
        for invalid in denied {
            assert!(!legal_room(&invalid, false));
        }
        println!("KEPT_POTION_ROOM_GUARDS_PASS normal-login-room=1 entry-pending=1 wrong-room=9");
        let actual = row.state().unwrap();
        assert!(canonical_position_metadata(&actual));
        assert!(retained_archive(&actual));
        assert!(plan(&row, request, now).unwrap().is_some());
        let mut negatives = Vec::new();
        for (field, key) in [
            ("durability", format!("+{slot}")),
            ("durability", format!(" {slot} ")),
            ("unsealed", format!("0{slot}")),
            ("equipment_craft", format!("+{slot}")),
            ("change_ability", format!(" {slot}")),
            ("adventure_item_expiry", format!("{slot} ")),
            ("equipment_lock", format!("+{slot}")),
            ("inventory_locks", format!("0{slot}")),
            ("sort_lock", "2147483648".to_string()),
        ] {
            let mut malformed = actual.clone();
            if !malformed[field].is_object() {
                malformed[field] = json!({});
            }
            malformed[field][key] = json!(1);
            negatives.push(malformed);
        }
        let mut malformed = actual.clone();
        malformed["equipment_craft"] = json!([]);
        negatives.push(malformed);
        for value in [
            json!({"+354":1}),
            json!({"354":1,"770":2}),
            json!({"354":"1"}),
            json!({"354":-1}),
        ] {
            let mut malformed = actual.clone();
            malformed["potion_cooldowns"] = value;
            negatives.push(malformed);
        }
        assert_eq!(negatives.len(), 14);
        for state in negatives {
            let mut malformed = row.clone();
            malformed.state_json = state.to_string();
            let original = malformed.clone();
            assert!(plan(&malformed, request, now).unwrap().is_none());
            assert_eq!(malformed, original);
        }
        let snapshot = |row: &CharacterRecord| NativeAccountSnapshot {
            revision: before["Revision"].as_i64().unwrap(),
            account: account.clone(),
            globals: globals.clone(),
            characters: vec![row.clone()],
        };
        let (candidate, _) = plan(&row, request, now).unwrap().unwrap();
        assert!(
            unchanged_commit_projection(&snapshot(&row), &row, &candidate, (now / 1000) as i64)
                .unwrap()
                .is_some()
        );
        // Deliberately stale, non-authorizing old register: the genuine
        // source role already spent the held recipe 2600074. Do not insert
        // it in inventory, use it or persist this malformed negative state.
        let mut stale = actual;
        let other_slot = if slot == 65 { 66 } else { 65 };
        stale["skill_switch_cn"] = json!({"Skill":0,"Parts":[{"Target":11,"List":0,"Slot":other_slot,"Item":2600074,"Mark":0,"Period":0,"Ability":0}]});
        let mut stale_row = row.clone();
        stale_row.state_json = stale.to_string();
        let (candidate, _) = plan(&stale_row, request, now).unwrap().unwrap();
        assert!(
            unchanged_commit_projection(
                &snapshot(&stale_row),
                &stale_row,
                &candidate,
                (now / 1000) as i64
            )
            .unwrap()
            .is_none()
        );
        println!("KEPT_POTION_GUARDS_PASS malformed=14 unrelated-switch=1 candidates=0 writes=0");
    }
}
