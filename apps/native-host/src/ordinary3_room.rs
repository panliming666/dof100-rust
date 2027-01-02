//! C45 ordinary dungeon 3: six base cells and four original story mazes.
use crate::{
    ordinary3_entry::{Ordinary3Cell, Ordinary3Layout},
    room_loading::RoomRuntime,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Actor {
    id: u32,
    special: u8,
    friend: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Map {
    map: u32,
    body29: String,
    actors: Vec<Actor>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Route {
    layout: Ordinary3Layout,
    doors: Option<Vec<String>>,
    layered_doors: Option<Vec<String>>,
    scene: Option<Value>,
    full_clear_required: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    dungeon: u32,
    ordinary: Vec<Ordinary3Cell>,
    layouts: Vec<Route>,
    maps: Vec<Map>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Catalog = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/ordinary3-room-catalog.json"
        ))
        .map_err(|_| invalid())?;
        if data.schema != 1
            || data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || data.dungeon != 3
            || data.ordinary.len() != 6
            || data.layouts.len() != 4
            || data.maps.len() != 26
            || data.layouts.iter().any(|r| r.full_clear_required)
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BaseCatalog {
    ordinary: Vec<Ordinary3Cell>,
    maps: Vec<Map>,
}
// Separate content registration for the dedicated ordinary Sky Castle route.
// This is the actual shared room-body loader, not a native_ordinary admission
// registration. The existing C45 selected/current-owner/game route checks
// remain unchanged until the original dedicated source gate is implemented.
fn base10_catalog() -> Result<&'static BaseCatalog, StoreError> {
    static DATA: OnceLock<Result<BaseCatalog, StoreError>> = OnceLock::new();
    const CONTENT: &[u8] =
        include_bytes!("../resources/native-entry/sky-castle-base10-content.json");
    const EXISTING: &[u8] =
        include_bytes!("../resources/native-entry/sky-castle-base10-resource.json");
    const PIN: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
    const HASH: &str = "866cf20a4ecea11d5def974febcecffcbdfa3849fcf16933580ebfda5a267442";
    DATA.get_or_init(|| {
        use sha2::{Digest, Sha256};
        if CONTENT.len() != 10023 || format!("{:x}", Sha256::digest(CONTENT)) != HASH {
            return Err(invalid());
        }
        crate::sky_castle_base_resource::validate_sky_castle_base_source()?;
        let original: Value = serde_json::from_slice(EXISTING).map_err(|_| invalid())?;
        let content: Value = serde_json::from_slice(CONTENT).map_err(|_| invalid())?;
        let field_count = content.as_object().map(|v| v.len());
        if field_count != Some(9)
            || content["Schema"] != 1
            || content["SourceCommit"] != PIN
            || content["Dungeon"] != 10
            || content["Level"] != 20
            || content["FirstMap"] != original["FirstMap"]
            || content["ClearExperience"] != original["ClearExperience"]
        {
            return Err(invalid());
        }
        let info = STANDARD
            .decode(content["Body28"].as_str().ok_or_else(invalid)?)
            .map_err(|_| invalid())?;
        if info.len() < 10
            || info[..4] != 10u32.to_le_bytes()
            || info[4] != 0
            || info[7..10] != [1, 2, 0]
        {
            return Err(invalid());
        }
        let frozen = original["Rooms"].as_array().ok_or_else(invalid)?;
        let maps = content["Maps"].as_array().ok_or_else(invalid)?;
        let cells = content["Ordinary"].as_array().ok_or_else(invalid)?;
        if frozen.len() != 8 || maps.len() != 8 || cells.len() != 8 {
            return Err(invalid());
        }
        for ((raw, cell), room) in maps.iter().zip(cells).zip(frozen) {
            let known = &room["Cell"];
            if raw["Map"] != known["Map"]
                || raw["Actors"] != known["Actors"]
                || raw["RoomMonsterCount"] != known["EnemyCount"]
                || raw["BossRoom"] != known["BossRoom"]
                || cell["Id"] != known["Map"]
                || cell["X"] != known["X"]
                || cell["Y"] != known["Y"]
                || cell["Layer"] != false
            {
                return Err(invalid());
            }
            let bytes = STANDARD
                .decode(raw["Body29"].as_str().ok_or_else(invalid)?)
                .map_err(|_| invalid())?;
            let actors = raw["Actors"].as_array().ok_or_else(invalid)?;
            if bytes.len() != 23 + 22 * actors.len()
                || bytes[13] != 1
                || cell["X"] != bytes[0]
                || cell["Y"] != bytes[1]
                || usize::from(bytes[18]) != actors.len()
                || raw["Map"]
                    != u32::from_le_bytes(bytes[14..18].try_into().map_err(|_| invalid())?)
                || bytes[3..7] != 523124044u32.to_le_bytes()
            {
                return Err(invalid());
            }
            for (actor, row) in actors
                .iter()
                .zip(bytes[19..bytes.len() - 4].chunks_exact(22))
            {
                if actor["Id"] != u16::from_le_bytes([row[6], row[7]])
                    || actor["Code"]
                        != u32::from_le_bytes(row[8..12].try_into().map_err(|_| invalid())?)
                    || actor["Level"] != row[12]
                    || actor["Kind"] != row[13]
                {
                    return Err(invalid());
                }
            }
        }
        serde_json::from_value(content).map_err(|_| invalid())
    })
    .as_ref()
    .map_err(|e| *e)
}
fn base_catalog(dungeon: u32) -> Result<(&'static [Ordinary3Cell], &'static [Map]), StoreError> {
    if dungeon == 3 {
        let data = catalog()?;
        return Ok((&data.ordinary, &data.maps));
    }
    if dungeon == 10 {
        let data = base10_catalog()?;
        return Ok((&data.ordinary, &data.maps));
    }
    let (index, route) = crate::ordinary_catalog::additional(dungeon).ok_or_else(invalid)?;
    static DATA: [OnceLock<Result<BaseCatalog, StoreError>>;
        crate::ordinary_catalog::ADDITIONAL_COUNT] =
        [const { OnceLock::new() }; crate::ordinary_catalog::ADDITIONAL_COUNT];
    let data = DATA[index]
        .get_or_init(|| serde_json::from_slice(route.metadata).map_err(|_| invalid()))
        .as_ref()
        .map_err(|error| *error)?;
    Ok((&data.ordinary, &data.maps))
}
pub fn metadata() -> Result<Value, StoreError> {
    serde_json::from_slice(include_bytes!(
        "../resources/native-entry/ordinary3-room-catalog.json"
    ))
    .map_err(|_| invalid())
}
pub struct Ordinary3RoomContext<'a> {
    pub selected: bool,
    pub current_owner: bool,
    pub now: i64,
    pub loopback: bool,
    pub siroco_chain_quest: u32,
    pub runtime: &'a RoomRuntime,
}
pub struct Ordinary3RoomPlan {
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
fn current_room<'a>(
    layout: &'a Ordinary3Layout,
    runtime: &RoomRuntime,
) -> Option<&'a Ordinary3Cell> {
    if let Some(cell) = usize::try_from(runtime.room)
        .ok()
        .and_then(|i| layout.rooms.get(i))
        .filter(|c| c.id == runtime.map_id)
    {
        return Some(cell);
    }
    let mut matching = layout.rooms.iter().filter(|c| c.id == runtime.map_id);
    let one = matching.next()?;
    if matching.next().is_none() {
        Some(one)
    } else {
        None
    }
}
fn doors_allow(
    route: &Route,
    layout: &Ordinary3Layout,
    next: &Ordinary3Cell,
    runtime: &RoomRuntime,
    siroco: u32,
) -> bool {
    let grid = route.layered_doors.as_ref().or(route.doors.as_ref());
    let Some(grid) = grid else {
        return true;
    };
    let Some(here) = current_room(layout, runtime) else {
        return false;
    };
    if siroco != layout.quest || runtime.dungeon_id != layout.dungeon {
        return false;
    }
    if next.layer || here.layer {
        return false;
    }
    let outgoing = match (
        i32::from(next.x) - i32::from(here.x),
        i32::from(next.y) - i32::from(here.y),
    ) {
        (1, 0) => 1,
        (0, -1) => 2,
        (-1, 0) => 4,
        (0, 1) => 8,
        _ => 0,
    };
    let incoming = (outgoing >> 2) | ((outgoing & 3) << 2);
    let at = |cell: &Ordinary3Cell| {
        grid.get(usize::from(cell.y))
            .and_then(|line| line.as_bytes().get(usize::from(cell.x)))
            .map_or(0, |c| i32::from(*c) - i32::from(b'A'))
    };
    at(here) & outgoing != 0 && at(next) & incoming != 0
}
/// Validate the pillar cell and reserve actor IDs after every original spawn.
pub(crate) fn pillar_cell(dungeon: u32, x: u8, y: u8) -> Result<([u32; 3], u16), StoreError> {
    let (cells, maps) = base_catalog(dungeon)?;
    // The legacy index still describes I. J moves its seal to the physical
    // start cell, keeping ordinary actor IDs and the original routing grid.
    let cell = if crate::campaign86::j_profile() {
        cells.first()
    } else {
        cells.iter().skip(1).find(|c| (c.x, c.y) == (x, y))
    }
    .ok_or_else(invalid)?;
    let map = maps.iter().find(|m| m.map == cell.id).ok_or_else(invalid)?;
    let base = maps
        .iter()
        .flat_map(|m| &m.actors)
        .map(|a| a.id)
        .max()
        .ok_or_else(invalid)?;
    if map.actors.len() > 200 || cells.iter().filter(|c| c.id == cell.id).count() != 1 {
        return Err(invalid());
    }
    Ok((
        [cell.x.into(), cell.y.into(), cell.id],
        u16::try_from(base + 1).map_err(|_| invalid())?,
    ))
}

fn filtered(dungeon: u32, map: u32, killed: Option<&BTreeSet<u32>>) -> Result<Vec<u8>, StoreError> {
    let entry = base_catalog(dungeon)?
        .1
        .iter()
        .find(|entry| entry.map == map)
        .ok_or_else(invalid)?;
    let bytes = STANDARD.decode(&entry.body29).map_err(|_| invalid())?;
    if bytes.len() < 23 || bytes.len() != 23 + 22 * usize::from(bytes[18]) {
        return Err(invalid());
    }
    let mut result = bytes[..19].to_vec();
    let mut count = 0u8;
    for actor in bytes[19..bytes.len() - 4].chunks_exact(22) {
        let id = u32::from(u16::from_le_bytes([actor[6], actor[7]]));
        if !killed.is_some_and(|k| k.contains(&id)) {
            result.extend(actor);
            count = count.checked_add(1).ok_or_else(invalid)?;
        }
    }
    result[18] = count;
    result.extend(&bytes[bytes.len() - 4..]);
    Ok(result)
}
pub(crate) fn visit(runtime: &mut RoomRuntime, packet: Vec<u8>) -> Vec<u8> {
    runtime.pending_room = None;
    if packet.len() < 23
        || packet[13] != 1
        || u32::from_le_bytes(packet[14..18].try_into().expect("checked map bytes"))
            != runtime.map_id
        || packet[2] != 0
    {
        return packet;
    }
    let cell = [u32::from(packet[0]), u32::from(packet[1]), runtime.map_id];
    if !runtime.loaded_rooms.contains(&cell) {
        runtime.pending_room = Some(cell);
        return packet;
    }
    let mut short = vec![0; 16];
    short[..13].copy_from_slice(&packet[..13]);
    short[15] = 255;
    short
}
fn fatigue(row: &CharacterRecord, now: i64) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let int = |value: Option<&Value>, fallback: i32| {
        value
            .and_then(Value::as_i64)
            .and_then(|n| i32::try_from(n).ok())
            .unwrap_or(fallback)
    };
    let limit = int(state.get("fatigue_limit"), 156);
    let remaining = crate::daily_fatigue::normalize_fatigue(&state, now)
        .ok()
        .and_then(|s| {
            s.get("fatigue")
                .and_then(Value::as_i64)
                .and_then(|n| i32::try_from(n).ok())
        })
        .map_or(156, |n| n.clamp(0, limit.max(0)));
    let mut body = (limit.wrapping_sub(remaining) as u16)
        .to_le_bytes()
        .to_vec();
    body.extend((limit as u16).to_le_bytes());
    body.extend([0; 6]);
    Ok(body)
}
fn toby_feedback() -> Result<Vec<EntryPacket>, StoreError> {
    use dof100_domain::native_encoded_name::{
        VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    };
    let text = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| invalid())?
        .encode_text("请等托比的剧情结束，任务目标更新后再过门。")
        .map_err(|_| invalid())?;
    Ok([2, 3]
        .into_iter()
        .map(|kind| {
            let mut body = vec![kind];
            body.extend((text.len() as u32).to_le_bytes());
            body.extend(&text);
            packet(0, 488, body)
        })
        .collect())
}
pub fn plan(
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3RoomContext<'_>,
) -> Result<Ordinary3RoomPlan, StoreError> {
    let mut result = Ordinary3RoomPlan {
        character: row.clone(),
        runtime: context.runtime.clone(),
        packets: vec![],
    };
    let runtime = &mut result.runtime;
    if !context.selected
        || !context.current_owner
        || runtime.phase != "Dungeon"
        || runtime.dungeon_id == 0
        || runtime.map_id == 0
    {
        result.packets.push(packet(1, 45, vec![0, 20, 0]));
        return Ok(result);
    }
    if !crate::ordinary_catalog::native_ordinary(runtime.dungeon_id) {
        return Err(invalid());
    }
    let data = catalog()?;
    if let Some(value) = runtime.active_dungeon_route.as_ref() {
        if runtime.dungeon_id != 3 {
            return Err(invalid());
        }
        let layout: Ordinary3Layout =
            serde_json::from_value(value.clone()).map_err(|_| invalid())?;
        let source = data
            .layouts
            .iter()
            .find(|r| r.layout.quest == layout.quest && r.layout.dungeon == layout.dungeon)
            .ok_or_else(invalid)?;
        if layout.dungeon != 3 {
            return Err(invalid());
        }
        if !matches!(body.len(), 64 | 100) || body[10] > 1 {
            return Ok(result);
        }
        if source
            .scene
            .as_ref()
            .is_some_and(|s| s["Terminal"].as_u64().is_some_and(|v| v > 0))
            && (runtime.settlement_started || runtime.settlement_published || runtime.player_dead)
        {
            return Ok(result);
        }
        if body[10] == 1 {
            return Ok(result);
        } // All four original dungeon-3 mazes have no layer.
        let Some(target) = layout
            .rooms
            .iter()
            .find(|r| r.x == body[0] && r.y == body[1] && !r.layer)
        else {
            return Ok(result);
        };
        if target.id == runtime.map_id {
            return Ok(result);
        }
        if !doors_allow(source, &layout, target, runtime, context.siroco_chain_quest) {
            result.packets.push(packet(1, 45, vec![0, 20, 0]));
            return Ok(result);
        }
        if layout.quest == 3146
            && layout.first == 76131
            && context.siroco_chain_quest == 3146
            && runtime.map_id == 76131
            && !runtime.settlement_started
            && !runtime.settlement_published
            && !crate::quests::ids(&row.state()?, "completed_quests")?.contains(&3157)
        {
            result.packets.push(packet(1, 45, vec![0, 20, 0]));
            result.packets.extend(toby_feedback()?);
            return Ok(result);
        }
        runtime.map_id = target.id;
        runtime.room = layout
            .rooms
            .iter()
            .position(|r| std::ptr::eq(r, target))
            .ok_or_else(invalid)? as i32;
        runtime.room_kills.clear();
        runtime.phase = "DungeonSelect".to_owned();
        let mut map = filtered(
            runtime.dungeon_id,
            runtime.map_id,
            runtime.killed_by_map.get(&runtime.map_id),
        )?;
        map[0] = target.x;
        map[1] = target.y;
        map[2] = 0;
        result.packets.push(packet(1, 45, vec![1]));
        let body = visit(runtime, map);
        result.packets.push(packet(0, 29, body));
        return Ok(result);
    }
    if body.len() < 2 {
        return Ok(result);
    }
    let (ordinary, maps) = base_catalog(runtime.dungeon_id)?;
    let target = ordinary
        .iter()
        .enumerate()
        .find(|(_, r)| r.x == body[0] && r.y == body[1]);
    if target
        .is_some_and(|(index, target)| target.id == runtime.map_id && index as i32 == runtime.room)
    {
        result.packets.push(packet(1, 45, vec![1]));
        return Ok(result);
    }
    let actors = maps
        .iter()
        .find(|m| m.map == runtime.map_id)
        .ok_or_else(invalid)?;
    let cleared = actors
        .actors
        .iter()
        .filter(|a| a.special != 1 && !a.friend)
        .all(|a| {
            runtime
                .killed_by_map
                .get(&runtime.map_id)
                .is_some_and(|dead| dead.contains(&a.id))
        });
    let adjacent = ordinary
        .iter()
        .find(|r| r.id == runtime.map_id)
        .is_some_and(|here| {
            (i32::from(here.x) - i32::from(body[0])).abs()
                + (i32::from(here.y) - i32::from(body[1])).abs()
                == 1
        });
    if runtime.settlement_started
        || runtime.player_dead
        || target.is_none()
        || (crate::ordinary_catalog::anton_hunt(runtime.dungeon_id)
            // Tremor branches from the start. All other hunt paths, including
            // the two rows of 61086, require consecutive room indices.
            && runtime.dungeon_id != 9596
            && target.is_some_and(|(index, _)| (index as i32).abs_diff(runtime.room) != 1))
        || !cleared
        || runtime.hell86.as_ref().is_some_and(|r| r.pending(runtime))
        || !adjacent
    {
        result.packets.push(packet(1, 45, vec![0, 20, 0]));
        return Ok(result);
    }
    let (index, target) = target.ok_or_else(invalid)?;
    runtime.map_id = target.id;
    runtime.room = index as i32;
    let map = filtered(
        runtime.dungeon_id,
        runtime.map_id,
        runtime.killed_by_map.get(&runtime.map_id),
    )?;
    runtime.room_kills.clear();
    runtime.special_peer_ready_map = 0;
    runtime.special_peer_published_map = 0;
    result.packets.push(packet(1, 45, vec![1]));
    let mut body = visit(runtime, map);
    if let Some(run) = &runtime.hell86 {
        run.enter_room(runtime, &mut body)?;
    }
    result.packets.push(packet(0, 29, body));
    if context.loopback {
        runtime.room_load = true;
    }
    result
        .packets
        .push(packet(0, 36, fatigue(row, context.now)?));
    Ok(result)
}

#[cfg(test)]
mod pure_preflight {
    use super::*;
    use serde_json::json;

    const SOURCE: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    const ROUTES: [u32; 16] = [
        3, 5, 6, 7, 8, 9, 1000, 101, 102, 103, 104, 190, 191, 192, 193, 194,
    ];
    const COUNTS: [&str; 6] = [
        "rooms",
        "uniqueRooms",
        "knownCoordinates",
        "uniqueCoordinates",
        "roundTrips",
        "bossRooms",
    ];

    #[test]
    fn annihilation_path_has_no_vertical_shortcuts() {
        for dungeon in 243..=247 {
            assert!(!crate::ordinary_catalog::native_ordinary(dungeon));
        }
        let Some(layout) = crate::ordinary_catalog::hunt_layout(61086) else {
            assert!(!crate::campaign86::t_profile());
            return;
        };
        let snapshot = crate::ordinary_hell::tests::fixture(json!([]));
        let row = &snapshot.characters[0];
        let (cells, maps) = base_catalog(61086).unwrap();
        assert_eq!((cells.len(), maps.len()), (18, 18));
        let mut runtime = RoomRuntime {
            phase: "Dungeon".to_owned(),
            dungeon_id: 61086,
            dungeon_difficulty: 2,
            map_id: layout.first_map,
            room: 0,
            ..Default::default()
        };
        for (i, cell) in cells.iter().enumerate() {
            assert_eq!((runtime.map_id, runtime.room), (cell.id, i as i32));
            assert_eq!(maps[i].map, cell.id);
            let go = |runtime: &RoomRuntime, x, y| {
                plan(
                    row,
                    &[x, y],
                    &Ordinary3RoomContext {
                        selected: true,
                        current_owner: true,
                        now: 1798300000,
                        loopback: true,
                        siroco_chain_quest: 0,
                        runtime,
                    },
                )
                .unwrap()
            };
            let Some(next) = cells.get(i + 1) else { break };
            let locked = go(&runtime, next.x, next.y);
            assert_eq!(locked.packets[0].body, [0, 20, 0]);
            runtime
                .killed_by_map
                .insert(cell.id, maps[i].actors.iter().map(|a| a.id).collect());
            if cell.x < 8 {
                let shortcut = go(&runtime, cell.x, 1 - cell.y);
                assert_eq!(shortcut.packets[0].body, [0, 20, 0]);
                assert_eq!(shortcut.runtime.map_id, cell.id);
            }
            let moved = go(&runtime, next.x, next.y);
            assert_eq!(moved.packets[0].body, [1]);
            assert_eq!(moved.packets[1].opcode, 29);
            runtime = moved.runtime;
        }
        assert_eq!(runtime.map_id, layout.boss_map);
    }

    #[test]
    #[ignore = "requires an explicit local summary from the fixed C# source"]
    fn csharp_fixed_ordinary_rooms() {
        let path = std::env::var_os("ORDINARY_ROOM_PREFLIGHT")
            .expect("explicit local C# summary required");
        let data = std::fs::read(path).expect("cannot read local summary");
        assert!(
            data.len() < 16_384,
            "summary must contain aggregate counts only"
        );
        let source: Value = serde_json::from_slice(&data).expect("invalid preflight summary JSON");
        assert_eq!(source["schema"].as_u64(), Some(1), "summary schema");
        assert!(
            source["sourceCommit"].as_str() == Some(SOURCE),
            "source revision"
        );
        let rows = source["routes"].as_array().expect("missing route summary");
        assert_eq!(rows.len(), ROUTES.len(), "fixed route count");

        for (&dungeon, expected) in ROUTES.iter().zip(rows) {
            assert_eq!(
                expected["route"].as_u64(),
                Some(u64::from(dungeon)),
                "fixed route"
            );
            assert_eq!(
                expected.as_object().map(|row| row.len()),
                Some(7),
                "aggregate fields"
            );
            assert!(crate::ordinary_catalog::native_ordinary(dungeon));
            let (cells, maps) = base_catalog(dungeon).expect("registered base catalog");
            assert!(!cells.is_empty(), "empty registered route {dungeon}");
            let mut ids = BTreeSet::new();
            let mut coordinates = BTreeSet::new();
            let mut round_trips = 0;
            let mut bosses = 0;
            for (index, cell) in cells.iter().enumerate() {
                assert_eq!(
                    maps.iter().filter(|map| map.map == cell.id).count(),
                    1,
                    "registered cell missing or ambiguous in route {dungeon}"
                );
                ids.insert(cell.id);
                coordinates.insert((cell.x, cell.y));
                if cells
                    .iter()
                    .enumerate()
                    .find(|(_, candidate)| candidate.x == cell.x && candidate.y == cell.y)
                    .is_some_and(|(i, candidate)| i == index && candidate.id == cell.id)
                {
                    round_trips += 1;
                }
                if crate::ordinary_catalog::base_boss(dungeon, cell.id).expect("boss catalog") {
                    bosses += 1;
                }
            }
            let actual = json!({
                "rooms": cells.len(),
                "uniqueRooms": ids.len(),
                "knownCoordinates": cells.len(),
                "uniqueCoordinates": coordinates.len(),
                "roundTrips": round_trips,
                "bossRooms": bosses
            });
            for field in COUNTS {
                let source_count = expected[field].as_u64().expect("invalid aggregate count");
                assert_eq!(
                    actual[field].as_u64(),
                    Some(source_count),
                    "source aggregate differs for route {dungeon}, field {field}"
                );
            }
        }
        println!(
            "ORDINARY_ROOM_PURE_PREFLIGHT_PASS routes={} fields={}",
            ROUTES.len(),
            COUNTS.len()
        );
    }
}

#[cfg(test)]
mod pure_visit_preflight {
    use super::*;

    const SOURCE: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
    const ROUTES: [u32; 16] = [
        3, 5, 6, 7, 8, 9, 1000, 101, 102, 103, 104, 190, 191, 192, 193, 194,
    ];
    const CASES: [&str; 6] = [
        "initial",
        "unconfirmed",
        "confirmed",
        "confirmedRepeat",
        "mismatchedCache",
        "otherCellCache",
    ];
    const COUNTS: [&str; 4] = ["observations", "unchanged", "pending", "pendingMatches"];

    fn record(
        counters: &mut [usize; 4],
        original: &[u8],
        result: &[u8],
        runtime: &RoomRuntime,
        pending: [u32; 3],
    ) {
        counters[0] += 1;
        counters[1] += usize::from(original == result);
        counters[2] += usize::from(runtime.pending_room.is_some());
        counters[3] += usize::from(runtime.pending_room == Some(pending));
    }

    #[test]
    #[ignore = "requires an explicit local visit summary from the fixed C# source"]
    fn csharp_fixed_ordinary_visits() {
        let path = std::env::var_os("ORDINARY_ROOM_VISIT_PREFLIGHT")
            .expect("explicit local C# visit summary required");
        let data = std::fs::read(path).expect("cannot read local visit summary");
        assert!(
            data.len() < 32_768,
            "summary must contain aggregate counts only"
        );
        let source: Value = serde_json::from_slice(&data).expect("invalid visit summary JSON");
        assert_eq!(source["schema"].as_u64(), Some(1), "summary schema");
        assert!(
            source["mode"].as_str() == Some("ordinaryVisit"),
            "visit summary mode"
        );
        assert!(
            source["sourceCommit"].as_str() == Some(SOURCE),
            "source revision"
        );
        let rows = source["routes"].as_array().expect("missing route summary");
        assert_eq!(rows.len(), ROUTES.len(), "fixed route count");

        for (&dungeon, expected) in ROUTES.iter().zip(rows) {
            assert_eq!(
                expected["route"].as_u64(),
                Some(u64::from(dungeon)),
                "fixed route"
            );
            assert_eq!(
                expected.as_object().map(|row| row.len()),
                Some(2),
                "aggregate route"
            );
            assert!(crate::ordinary_catalog::native_ordinary(dungeon));
            let (cells, _) = base_catalog(dungeon).expect("registered base catalog");
            assert!(!cells.is_empty(), "empty registered route {dungeon}");
            let mut totals = [[0usize; 4]; 6];

            for cell in cells {
                let display = filtered(dungeon, cell.id, None).expect("base room display");
                let empty = RoomRuntime {
                    dungeon_id: dungeon,
                    map_id: cell.id,
                    ..RoomRuntime::default()
                };
                let mut current = empty.clone();
                let initial = visit(&mut current, display.clone());
                let pending = current
                    .pending_room
                    .expect("initial ordinary display has no pending cell");
                assert!(pending[2] == cell.id, "ordinary display pending room");
                record(&mut totals[0], &display, &initial, &current, pending);

                let again = visit(&mut current, display.clone());
                record(&mut totals[1], &display, &again, &current, pending);

                // These are synthetic display-cache inputs only, not an actual
                // load confirmation, gameplay run, or authorized role.
                current.loaded_rooms.push(pending);
                let confirmed = visit(&mut current, display.clone());
                record(&mut totals[2], &display, &confirmed, &current, pending);
                let repeated = visit(&mut current, display.clone());
                record(&mut totals[3], &display, &repeated, &current, pending);

                let other_room = cells
                    .iter()
                    .find(|candidate| candidate.id != cell.id)
                    .expect("registered alternate room");
                let mut wrong = empty.clone();
                wrong
                    .loaded_rooms
                    .push([pending[0], pending[1], other_room.id]);
                let mismatched = visit(&mut wrong, display.clone());
                record(&mut totals[4], &display, &mismatched, &wrong, pending);

                let elsewhere = cells
                    .iter()
                    .find(|candidate| {
                        (u32::from(candidate.x), u32::from(candidate.y)) != (pending[0], pending[1])
                    })
                    .expect("registered alternate coordinate");
                let mut other = empty;
                other.loaded_rooms.push([
                    u32::from(elsewhere.x),
                    u32::from(elsewhere.y),
                    elsewhere.id,
                ]);
                let unrelated = visit(&mut other, display.clone());
                record(&mut totals[5], &display, &unrelated, &other, pending);
            }

            let cases = expected["cases"].as_array().expect("missing visit cases");
            assert_eq!(cases.len(), CASES.len(), "fixed visit cases");
            for (index, ((&name, actual), original)) in
                CASES.iter().zip(totals).zip(cases).enumerate()
            {
                assert_eq!(
                    original.as_object().map(|row| row.len()),
                    Some(5),
                    "aggregate case"
                );
                assert!(
                    original["case"].as_str() == Some(name),
                    "fixed visit case order"
                );
                for (field, value) in COUNTS.iter().zip(actual) {
                    let source_count = original[*field].as_u64().expect("invalid aggregate count");
                    assert_eq!(
                        u64::try_from(value).expect("aggregate count width"),
                        source_count,
                        "source visit aggregate differs for route {dungeon}, case {index}, field {field}"
                    );
                }
            }
        }
        println!(
            "ORDINARY_ROOM_VISIT_PREFLIGHT_PASS routes={} cases={} fields={}",
            ROUTES.len(),
            CASES.len(),
            COUNTS.len()
        );
    }
}

#[cfg(test)]
mod sky_castle_base_content_tests {
    use super::*;

    #[test]
    fn current_source_map10_shared_room_filter_preserves_original_rows() {
        let (cells, maps) = base_catalog(10).unwrap();
        assert_eq!(cells.len(), 8);
        assert_eq!(maps.len(), 8);
        let expected = [4, 7, 11, 8, 6, 12, 20, 10];
        let mut total = 0usize;
        for ((cell, map), count) in cells.iter().zip(maps).zip(expected) {
            assert_eq!(cell.id, map.map);
            assert_eq!(map.actors.len(), count);
            let full = STANDARD.decode(&map.body29).unwrap();
            assert_eq!(filtered(10, map.map, None).unwrap(), full);
            let ids: Vec<_> = map.actors.iter().map(|actor| actor.id).collect();
            for killed in [
                BTreeSet::from([ids[0]]),
                BTreeSet::from([*ids.last().unwrap()]),
                ids.iter().copied().collect(),
            ] {
                let filtered = filtered(10, map.map, Some(&killed)).unwrap();
                assert_eq!(usize::from(filtered[18]), count - killed.len());
                let remaining: Vec<_> = ids
                    .iter()
                    .copied()
                    .filter(|id| !killed.contains(id))
                    .collect();
                assert_eq!(filtered.len(), 23 + 22 * remaining.len());
                assert_eq!(filtered[..18], full[..18]);
                assert_eq!(filtered[filtered.len() - 4..], full[full.len() - 4..]);
                for (id, actual) in remaining
                    .iter()
                    .zip(filtered[19..filtered.len() - 4].chunks_exact(22))
                {
                    let index = ids.iter().position(|known| known == id).unwrap();
                    assert_eq!(actual, &full[19 + 22 * index..19 + 22 * (index + 1)]);
                }
            }
            total += count;
        }
        assert_eq!(total, 78);
        assert!(filtered(10, 58600, None).is_err());
        assert!(filtered(10, 57879, None).is_err());
        // Content lookup is not a registration in the existing live gate.
        assert_eq!(
            crate::ordinary_catalog::native_ordinary(10),
            crate::campaign86::k_profile()
        );
    }
}
