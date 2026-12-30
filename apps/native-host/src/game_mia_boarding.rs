//! Ordinary retained Mia communicator, pinned source fd72. Only the
//! verified current-owner completed 3870/12121/12122 path is supported.
//! Destination is this item operation, not a general town travel route.
use super::*;
use crate::{
    manual_past_skip::{canonical_bag, canonical_quests, same_physical_authority},
    ordinary_kept_potion::{canonical_position_metadata, unchanged_commit_projection},
    personal_cargo_sort::{exact_triple, unmapped},
    quests::{accepted_ids, ids},
    tutorial_flags::{expansion, inventory, locked},
};

const ITEM: i64 = 10312154;
const STAMP: &str = "airship_used_at_ms";
const COOLDOWN_MS: i64 = 3000;
const WAIT: &str = "米娅的通讯器 · 通讯器使用间隔为 3 秒，请稍后再试。";
const FAILED: &str = "米娅的通讯器 · 未能登船，请检查通讯器所在的背包格。";

fn ready(state: &Value, now: i64) -> bool {
    now > 0
        && match state.get(STAMP) {
            None => true,
            Some(v) => v.as_i64().is_some_and(|last| {
                last >= 0 && (last == 0 || now >= last && now - last >= COOLDOWN_MS)
            }),
        }
}

fn actor_scope(row: &CharacterRecord, state: &Value) -> bool {
    row.level == 96
        && row.job == 0
        && state.get("grow_type").map_or(Some(0), Value::as_u64) == Some(0)
        && state.get("blade_song").is_none_or(Value::is_null)
        && state.get("faction_choice").and_then(Value::as_u64) == Some(3870)
        && state
            .get("faction_question_answers")
            .is_none_or(|v| v.is_null() || v.as_object().is_some_and(|m| m.is_empty()))
        && state.get("quest_airship_used").is_none_or(Value::is_null)
        && canonical_quests(state)
        && accepted_ids(state).is_ok_and(|a| {
            !a.iter()
                .any(|id| (3868..=3874).contains(id) || matches!(id, 12121 | 12122))
        })
        && ids(state, "completed_quests").is_ok_and(|d| {
            [3779, 3868, 3870, 12121, 12122]
                .iter()
                .all(|id| d.contains(id))
                && !d.contains(&3869)
                && d.iter()
                    .filter(|id| (3870..=3874).contains(*id))
                    .copied()
                    .eq([3870])
        })
}

fn lawful_slot(state: &Value, slot: i32) -> bool {
    ((3..=8).contains(&slot) || (65..=96 + expansion(state)).contains(&slot))
        && !locked(state, slot)
}

fn scope(row: &CharacterRecord, state: &Value, slot: i32, seconds: i64) -> bool {
    actor_scope(row, state)
        && lawful_slot(state, slot)
        && canonical_bag(state, seconds).is_some_and(|bag| {
            bag.iter()
                .filter(|r| r.1 == ITEM)
                .copied()
                .eq([(slot, ITEM, 1)])
        })
}

/// The existing authenticated C4 ordinary archive validation can recognize
/// the exact retained source role produced by this operation. This is purely
/// physical shape recognition: no store write, no room/quest admission, no
/// cooldown evaluation, and no client-supplied clock. Actual use still calls
/// the trusted-clock ready() and authoritative physical/fixed snapshot CAS.
pub(crate) fn reselect_archive(row: &CharacterRecord, state: &Value) -> bool {
    if !actor_scope(row, state)
        || !state
            .get(STAMP)
            .and_then(Value::as_i64)
            .is_some_and(|v| v >= 0)
        || !canonical_position_metadata(state)
        || unmapped(state, false)
    {
        return false;
    }
    let Some(raw) = state.get("inventory").and_then(Value::as_array) else {
        return false;
    };
    let mut slots = BTreeSet::new();
    let mut communicator = None;
    for value in raw {
        let Some(r) = value.as_array().filter(|r| r.len() == 3) else {
            return false;
        };
        let (Some(slot), Some(item), Some(count)) = (
            r[0].as_i64()
                .and_then(|v| u16::try_from(v).ok())
                .map(i32::from),
            r[1].as_i64(),
            r[2].as_i64(),
        ) else {
            return false;
        };
        if !(1..i64::from(u32::MAX)).contains(&item)
            || !(1..=i64::from(i32::MAX)).contains(&count)
            || !slots.insert(slot)
            || !exact_triple(state, false, (slot, item, count))
        {
            return false;
        }
        if item == ITEM {
            if count != 1 || communicator.replace(slot).is_some() || !lawful_slot(state, slot) {
                return false;
            }
        }
    }
    communicator.is_some()
}

#[derive(Clone, Copy)]
struct Request {
    opcode: u16,
    slot: u16,
    echo: u32,
    valid: bool,
}

fn request(opcode: u16, body: &[u8], held: impl Fn(u16) -> bool) -> Option<Request> {
    match (opcode, body.len()) {
        (44, 10) => {
            let slot = u16::from_le_bytes(body[0..2].try_into().ok()?);
            let instance = u32::from_le_bytes(body[2..6].try_into().ok()?);
            let item = u32::from_le_bytes(body[6..10].try_into().ok()?);
            (held(slot) || item == ITEM as u32).then_some(Request {
                opcode,
                slot,
                echo: instance,
                valid: item == 0 || item == ITEM as u32,
            })
        }
        (507, 19) => {
            let slot = u16::from_le_bytes(body[..2].try_into().ok()?);
            let action = u32::from_le_bytes(body[7..11].try_into().ok()?);
            held(slot).then_some(Request {
                opcode,
                slot,
                echo: action,
                // Only the verified ordinary request shape; no additional
                // action, marker, or generic item-use authority is inferred.
                valid: body[2..].iter().all(|b| *b == 0),
            })
        }
        _ => None,
    }
}

impl Request {
    fn ack(self, success: bool) -> Vec<u8> {
        if !success && self.opcode == 44 {
            return vec![0, 20, 0];
        }
        let mut bytes = if success { vec![1] } else { vec![0, 19, 0] };
        bytes.extend(self.slot.to_le_bytes());
        bytes.push(0);
        bytes.extend(self.echo.to_le_bytes());
        if success && self.opcode == 44 {
            bytes.extend((ITEM as u32).to_le_bytes());
        }
        bytes
    }
}

fn deny(writer: &mut SharedWriter, req: Request, detail: Option<&str>) -> io::Result<bool> {
    send(writer, 1, req.opcode, &req.ack(false))?;
    if let Some(detail) = detail {
        send(
            writer,
            0,
            488,
            &crate::town_entry::activity_body(detail, false).map_err(db)?,
        )?;
    }
    Ok(true)
}

pub(super) fn apply(
    writer: &mut SharedWriter,
    session: &mut Session,
    services: &Services,
    opcode: u16,
    body: &[u8],
) -> io::Result<bool> {
    if !matches!(opcode, 44 | 507) {
        return Ok(false);
    }
    let selected = command_selected_view(session).map_err(db)?;
    let Some(logical) = selected.as_ref() else {
        return Ok(false);
    };
    let state = logical.state().map_err(db)?;
    let now = i64::try_from(services.clock.unix_millis()?)
        .map_err(|_| io::Error::other("airship clock"))?;
    let seconds = now / 1000;
    let bag = inventory(&state, seconds);
    let held = |slot: u16| bag.iter().any(|r| r.0 == i32::from(slot) && r.1 == ITEM);
    let Some(req) = request(opcode, body, held) else {
        return Ok(false);
    };
    if !req.valid || !held(req.slot) {
        return deny(writer, req, None);
    }
    if !story3147_current_town_owner(session, services)? {
        return deny(writer, req, None);
    }
    let runtime = &session.room_runtime;
    if runtime.phase != "Town"
        || !runtime.backpack_init_sent
        || session.entry_quest_pending
        || runtime.channel_entry_area_pending
        || runtime.active_dungeon_route.is_some()
        || runtime.pending_story_walk.is_some()
        || runtime.siroco_chain_quest != 0
        || runtime.player_dead
        || runtime.dungeon_id != 0
        || runtime.wisdom.is_some()
        || runtime.pending_room.is_some()
        || runtime.map_id != 0
        || session.arad_region != 0
        || session.arad_refresh_at != 0
    {
        return deny(writer, req, Some("米娅的通讯器 · 请回普通频道的城镇使用。"));
    }
    // This source-proven ordinary solo flow cannot reinterpret party/raid
    // state or grant itself a new public-town route.
    let Some(binding) = session.endpoint.binding().map_err(db)? else {
        return deny(writer, req, None);
    };
    if services
        .town_presence
        .lock()
        .map_err(|_| io::Error::other("town-view lock"))?
        .current_party(&binding)
        .is_some()
        || !scope(logical, &state, i32::from(req.slot), seconds)
    {
        return deny(writer, req, Some(FAILED));
    }
    let Some(expected) = session.owner_snapshot.as_ref() else {
        return deny(writer, req, None);
    };
    let Some(physical) = expected
        .characters
        .iter()
        .find(|r| r.id == logical.id && r.account_id == logical.account_id)
    else {
        return deny(writer, req, None);
    };
    if crate::selection_switch::source_selected_runtime(expected, physical).map_err(db)? != *logical
    {
        return deny(writer, req, None);
    }
    let snapshot = match services.store.account_snapshot(&logical.account_id) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return deny(writer, req, None);
        }
        Err(e) => return Err(db(e)),
    };
    if !same_physical_authority(expected, &snapshot, physical) {
        return deny(writer, req, None);
    }
    if !ready(&state, now)
        || session
            .last_airship_use
            .is_some_and(|(id, at)| id == logical.id && (now < at || now - at < COOLDOWN_MS))
    {
        return deny(writer, req, Some(WAIT));
    }
    let mut next_state = state.clone();
    next_state[STAMP] = Value::from(now);
    let mut planned = logical.clone();
    planned.state_json =
        serde_json::to_string(&next_state).map_err(|_| db(StoreError::InvalidRecord))?;
    let Some(next) =
        unchanged_commit_projection(&snapshot, physical, &planned, seconds).map_err(db)?
    else {
        return deny(writer, req, Some(FAILED));
    };
    // Exact original wire receipt, retaining the original pre-held unit.
    // Source UpdateItem14(slot,item,1) uses default zero attributes.
    let mut retained = vec![0, 1, 0];
    retained.extend(
        dof100_wire::InventoryRow153 {
            slot: req.slot,
            template: ITEM as u32,
            quantity: 1,
            attributes: [0; 143],
        }
        .encode(),
    );
    let saved = match services
        .store
        .save_native_character_no_cera_delta_stage(&snapshot, &next)
    {
        Ok(v) => v,
        Err(StoreError::RevisionConflict) => return deny(writer, req, None),
        Err(StoreError::Unavailable | StoreError::InvalidRecord) => {
            return deny(writer, req, Some(FAILED));
        }
        Err(e) => return Err(db(e)),
    };
    // Neither session cooldown nor scene changes before confirmed save.
    title_bead_delivery::adopt_saved(session, &saved).map_err(db)?;
    session.last_airship_use = Some((saved.character.id, now));
    session.room_runtime.town = 76;
    session.room_runtime.area = 0;
    session.room_runtime.x = 1783;
    session.room_runtime.y = 300;
    session.room_runtime.dir = 5;
    let location = session.room_runtime.movement_view().location;
    send(writer, 1, opcode, &req.ack(true))?;
    send(writer, 0, 14, &retained)?;
    for packet in crate::town_exit::location_packets(&saved.character, &location) {
        send(writer, packet.class, packet.opcode, &packet.body)?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_wall_stamp_boundary() {
        assert!(ready(&serde_json::json!({}), 1));
        assert!(!ready(&serde_json::json!({}), 0));
        for bad in [
            Value::Null,
            Value::from(-1),
            Value::from("1000"),
            Value::from(4001),
        ] {
            assert!(!ready(&serde_json::json!({(STAMP): bad}), 4000));
        }
        assert!(ready(&serde_json::json!({(STAMP): 0}), 1));
        assert!(!ready(&serde_json::json!({(STAMP): 1000}), 3999));
        assert!(ready(&serde_json::json!({(STAMP): 1000}), 4000));
    }
    #[test]
    fn source_reselect_archive_shape() {
        let state = serde_json::json!({
            "grow_type":0, "accepted_quests":[], "completed_quests":[3779,3868,3870,12121,12122],
            "faction_choice":3870, "inventory":[[65,ITEM,1]], (STAMP):1000
        });
        let mut row = CharacterRecord {
            id: 1,
            account_id: "synthetic-owner".into(),
            name: "archive".into(),
            slot: 0,
            level: 96,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        assert!(reselect_archive(&row, &state));
        assert!(crate::town_entry::validate_ordinary_entry_character(&row).is_ok());
        let entry_allows = |row: &CharacterRecord, state: &Value| {
            let mut actual = row.clone();
            actual.state_json = state.to_string();
            crate::town_entry::validate_ordinary_entry_character(&actual).is_ok()
        };
        let mut future = state.clone();
        future[STAMP] = Value::from(i64::MAX);
        assert!(reselect_archive(&row, &future));
        assert!(entry_allows(&row, &future));
        assert!(!ready(&future, 4000));
        for bad in [
            Value::Null,
            Value::from(-1),
            Value::from("1000"),
            Value::from(1.5),
        ] {
            let mut s = state.clone();
            s[STAMP] = bad;
            assert!(!reselect_archive(&row, &s));
            assert!(!entry_allows(&row, &s));
        }
        let mut no_stamp = state.clone();
        no_stamp.as_object_mut().unwrap().remove(STAMP);
        assert!(!reselect_archive(&row, &no_stamp));
        row.job = 2;
        assert!(!reselect_archive(&row, &state));
        assert!(!entry_allows(&row, &state));
        row.job = 0;
        row.level = 95;
        assert!(!reselect_archive(&row, &state));
        assert!(!entry_allows(&row, &state));
        row.level = 96;
        for (key, bad) in [
            ("inventory", serde_json::json!([])),
            ("inventory", serde_json::json!([[65, ITEM, 2]])),
            (
                "inventory",
                serde_json::json!([[65, ITEM, 1], [66, ITEM, 1]]),
            ),
            (
                "inventory",
                serde_json::json!([[65, ITEM, 1], [65, 1000, 1]]),
            ),
            ("inventory", serde_json::json!([[177, ITEM, 1]])),
            ("inventory_locks", serde_json::json!({"65":1})),
            ("inventory_locks", serde_json::json!({"+65":0})),
            (
                "completed_quests",
                serde_json::json!([3779, 3868, 3870, 12121]),
            ),
            ("accepted_quests", serde_json::json!([12122])),
            ("faction_choice", serde_json::json!(3871)),
            ("quest_airship_used", serde_json::json!(true)),
            ("blade_song", serde_json::json!({"converted":false})),
        ] {
            let mut s = state.clone();
            s[key] = bad;
            assert!(!reselect_archive(&row, &s));
            assert!(!entry_allows(&row, &s));
        }
    }
}
