//! Legacy pillar encounters in the 86 ordinary dungeon map set. The server
//! retains the original cell for movement, loot and clear ledgers. Only the
//! first N29 for that cell changes its visible map and adds dormant waves.
use crate::{
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom, encode_ground_death},
    room_loading::{RoomGroundDrop, RoomRuntime},
    stage_resources::{Encounter, EntryContext, Kill, Mode, StageResources},
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use dof100_domain::content_stage::ContentStage;
use serde_json::Value;
use std::collections::BTreeMap;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    encounter: Encounter<'static>,
    cell: [u32; 3],
    first_actor: u16,
    rewards: BTreeMap<u32, (i64, i64)>,
}

pub(crate) fn requested(body: &[u8]) -> bool {
    // SELECT_DUNGEON's hell marker. Do not quietly treat failed
    // hell-party admission as permission to spend fatigue on a normal run.
    body.get(7) == Some(&1)
}

fn valid_request(body: &[u8]) -> bool {
    matches!(body.len(), 21 | 25)
        && requested(body)
        && body[5..7] == [0; 2]
        && body[8] == 0
        && matches!(&body[9..11], [0, 0] | [255, 255])
        && body[11..].iter().all(|&b| b == 0)
}

// The resource planner accepts an infallible draw callback. Discard the
// candidate if entropy fails; never substitute a lucky zero in a live run.
fn checked_draw<T>(
    random: &mut impl LootRandom,
    f: impl FnOnce(&mut dyn FnMut(u32) -> u32) -> T,
) -> Result<T, StoreError> {
    let mut failed = false;
    let value = f(
        &mut |limit| match random.draw(DrawKind::NextMax, 0, limit.into()) {
            Ok(v) if (0..i64::from(limit)).contains(&v) => v as u32,
            _ => {
                failed = true;
                0
            }
        },
    );
    if failed { Err(invalid()) } else { Ok(value) }
}

pub(crate) fn admit(
    resources: &'static StageResources,
    row: &CharacterRecord,
    rt: &RoomRuntime,
    body: &[u8],
    state: &Value,
    now: i64,
) -> Result<Option<(Run, Value)>, StoreError> {
    if !valid_request(body)
        || !matches!(rt.dungeon_id,101..=104 | 190..=194)
        || u32::from_le_bytes(body[..4].try_into().map_err(|_| invalid())?) != rt.dungeon_id
        || rt.phase != "Town"
    {
        return Ok(None);
    }
    let completed = crate::quests::NativeQuestCatalog::pinned()?
        .effective_completed(row)?
        .into_iter()
        .collect();
    let active = crate::quests::accepted_ids(state)?.into_iter().collect();
    let c = EntryContext {
        town: rt.town,
        area: rt.area,
        dungeon: rt.dungeon_id,
        worldmap: if rt.dungeon_id <= 104 { 19 } else { 32 },
        mode: Mode::HellParty,
        difficulty: body[4],
        account: ContentStage::Level86,
        release: ContentStage::Level86,
        level: row.level,
        party_size: 1,
        completed: &completed,
        active: &active,
    };
    let mut inventory = crate::period_inventory::effective_inventory(state, now);
    inventory.sort_by_key(|e| e.0);
    if inventory.windows(2).any(|w| w[0].0 == w[1].0) {
        return Ok(None);
    }
    let usable = |slot: i32, count: i64| {
        (3..=176).contains(&slot)
            && count > 0
            && !crate::terranium_sale::locked_for_craft(state, slot)
    };
    let mut bag: Vec<(u32, u32)> = Vec::new();
    for &(slot, item, count) in &inventory {
        if !usable(slot, count) {
            continue;
        }
        let (Ok(id), Ok(n)) = (u32::try_from(item), u32::try_from(count)) else {
            continue;
        };
        if let Some((_, qty)) = bag.iter_mut().find(|e| e.0 == id) {
            *qty = qty.saturating_add(n)
        } else {
            bag.push((id, n))
        }
    }
    let Some(encounter) = checked_draw(&mut TrustedLootRandom, |mut rng| {
        resources.encounter(&c, 0, &bag, &mut rng)
    })?
    else {
        return Ok(None);
    };
    let [x, y] = encounter.room.seal_door_pos[..] else {
        return Err(invalid());
    };
    let (cell, first_actor) = crate::ordinary3_room::pillar_cell(
        c.dungeon,
        x.try_into().map_err(|_| invalid())?,
        y.try_into().map_err(|_| invalid())?,
    )?;
    if encounter.room.seal_map_id.is_none()
        || encounter.waves.len() != 2
        || encounter.waves.iter().any(Vec::is_empty)
        || encounter.waves.iter().flatten().count() > 55
        || first_actor > u16::MAX - 55
    {
        return Err(invalid());
    }
    let (ticket, n) = encounter.ticket;
    let mut left = i64::from(n);
    let mut next = state.clone();
    for (slot, item, count) in &mut inventory {
        if left == 0 {
            break;
        }
        if *item != i64::from(ticket) || !usable(*slot, *count) {
            continue;
        }
        let take = left.min(*count);
        *count -= take;
        left -= take;
        if *count == 0
            && !crate::tutorial_flags::clear_position(&mut next, state, *slot, false, now)
        {
            return Ok(None);
        }
    }
    if left != 0 || n == 0 {
        return Ok(None);
    }
    inventory.retain(|e| e.2 != 0);
    let next = crate::period_inventory::write_remaining_inventory(&next, &inventory, now)?;
    Ok(Some((
        Run {
            encounter,
            cell,
            first_actor,
            rewards: BTreeMap::new(),
        },
        next,
    )))
}

// AICharacter minimum info of the current 100 release. Only the 25 APCs
// in the pinned 86 group pool, never a client-supplied level or actor ID.
fn apc_level(id: u32) -> Result<u8, StoreError> {
    Ok(match id {
        55015 => 40,
        10414 | 25405..=25408 | 36404 => 70,
        443 | 1010 | 10510 => 80,
        20438 | 25409 | 30410 => 83,
        206 | 20450 | 25625 | 25626 | 36454 | 65002 | 65003 => 85,
        1522 | 10631 | 21113 | 25415 | 55501 => 90,
        _ => return Err(invalid()),
    })
}

impl Run {
    pub(crate) fn enter_first(
        &self,
        rt: &RoomRuntime,
        map: &mut Vec<u8>,
    ) -> Result<(), StoreError> {
        if self.cell[2] != rt.map_id || rt.pending_room != Some(self.cell) {
            return Err(invalid());
        }
        self.enter_room(rt, map)
    }
    pub(crate) fn reserves_trophy(&self, map: u32) -> bool {
        map == self.cell[2] && crate::campaign86::j_profile()
    }
    pub(crate) fn info(&self, info: &mut [u8]) -> Result<(), StoreError> {
        info.get_mut(10..13).ok_or_else(invalid)?.copy_from_slice(&[
            self.cell[0] as u8,
            self.cell[1] as u8,
            self.encounter.tier,
        ]);
        Ok(())
    }
    pub(crate) fn owns(&self, drop: &RoomGroundDrop) -> bool {
        drop.map == self.cell[2] && self.rewards.get(&drop.key) == Some(&(drop.item, drop.count))
    }
    fn actors(&self) -> impl Iterator<Item = (usize, u16, &crate::stage_resources::Entity)> {
        self.encounter
            .waves
            .iter()
            .enumerate()
            .flat_map(|(i, w)| w.iter().map(move |m| (i, m)))
            .enumerate()
            .map(|(n, (i, m))| (i, self.first_actor + n as u16, m))
    }
    pub(crate) fn pending(&self, rt: &RoomRuntime) -> bool {
        self.cell[2] == rt.map_id
            && self.actors().any(|(_, id, _)| {
                !rt.killed_by_map
                    .get(&rt.map_id)
                    .is_some_and(|s| s.contains(&u32::from(id)))
            })
    }
    pub(crate) fn enter_room(&self, rt: &RoomRuntime, map: &mut Vec<u8>) -> Result<(), StoreError> {
        if rt.map_id != self.cell[2] || map.len() == 16 {
            return Ok(());
        }
        if map.len() < 23
            || map.len() != 23 + usize::from(map[18]) * 22
            || rt.dungeon_id != self.encounter.room.dungeon_id
            || rt.pending_room != Some(self.cell)
        {
            return Err(invalid());
        }
        let level = crate::ordinary_catalog::monster_level(rt.dungeon_id).ok_or_else(invalid)?;
        map[14..18].copy_from_slice(
            &self
                .encounter
                .room
                .seal_map_id
                .ok_or_else(invalid)?
                .to_le_bytes(),
        );
        let tail = map.split_off(map.len() - 4);
        for (wave, actor, entity) in self.actors() {
            let (level, kind) = match entity.flag {
                0 => (level, 0),
                1 => (apc_level(entity.id)?, 5),
                _ => return Err(invalid()),
            };
            // 100 actor rows are 22 bytes. Preserve the native hidden flag,
            // absent selector and battle scale, including for APC templates.
            map.extend(((wave + 1) as u16).to_le_bytes());
            map.extend(u32::from(map[18]).to_le_bytes());
            map.extend(actor.to_le_bytes());
            map.extend(entity.id.to_le_bytes());
            map.extend([level, kind, 0, 1, 255]);
            map.extend(100u32.to_le_bytes());
            map.push(0);
            map[18] = map[18].checked_add(1).ok_or_else(invalid)?;
        }
        map.extend(tail);
        Ok(())
    }
}

// Called after the ordinary authenticated owner and duplicate-death checks.
// Returning true handles only a registered pillar actor. No experience or
// ordinary monster rolls are synthesized for hidden templates.
pub(crate) fn report(
    rt: &mut RoomRuntime,
    body: &[u8],
    random: &mut impl LootRandom,
    packets: &mut Vec<EntryPacket>,
) -> Result<bool, StoreError> {
    let Some(run) = rt.hell86.as_mut() else {
        return Ok(false);
    };
    if rt.map_id != run.cell[2] || rt.dungeon_id != run.encounter.room.dungeon_id || body.len() < 4
    {
        return Ok(false);
    }
    let id = u32::from_le_bytes(body[..4].try_into().map_err(|_| invalid())?);
    let Some((wave, actor, _)) = run.actors().find(|&(_, actor, _)| u32::from(actor) == id) else {
        return Ok(false);
    };
    if rt.player_dead
        || rt.pending_room.is_some()
        || !rt.loaded_rooms.contains(&run.cell)
        || rt.dungeon_entered_at_ticks <= 0
        || rt.settlement_started
        || rt.settlement_published
        || rt.phase != "Dungeon"
        || body.len() < 74
        || body.len() != 74 + 14 * usize::from(body[30])
    {
        return Ok(true);
    }
    let dead = rt.killed_by_map.entry(rt.map_id).or_default();
    if dead.contains(&id)
        || run
            .actors()
            .any(|(w, k, _)| w < wave && !dead.contains(&u32::from(k)))
    {
        return Ok(true);
    }
    let remaining = run
        .actors()
        .filter(|(_, k, _)| *k != actor && !dead.contains(&u32::from(*k)))
        .count();
    let rewards = checked_draw(random, |mut rng| {
        run.encounter
            .death(
                Kill::Pillar {
                    wave_index: wave,
                    remaining_after: remaining,
                },
                &mut rng,
            )
            .map(<[u32]>::to_vec)
    })?;
    // Some(empty) is still a completed seal. A duplicate death or an early
    // wave returns None and must never mint a second trophy stack.
    let bonus = if rewards.is_some() && run.reserves_trophy(rt.map_id) {
        Some((
            crate::campaign86::expedition::ITEM,
            crate::campaign86::expedition::seal_count(random)?,
        ))
    } else {
        None
    };
    let mut drops = vec![];
    for (item, count) in rewards
        .into_iter()
        .flatten()
        .map(|i| (i64::from(i), 1))
        .chain(bonus)
    {
        let scene = u16::try_from(2000 + rt.ground_drops.len()).map_err(|_| invalid())?;
        let key = 200000 + u32::from(scene);
        if rt.ground_drops.contains_key(&key) {
            return Err(invalid());
        }
        let drop = RoomGroundDrop {
            key,
            scene,
            item,
            count,
            map: rt.map_id,
            picked: false,
            slot: -1,
            raw: None,
            coin_source: None,
        };
        run.rewards.insert(key, (item, count));
        rt.ground_drops.insert(key, drop.clone());
        drops.push(drop);
    }
    let body = encode_ground_death(actor, &drops, |item| {
        if item == crate::campaign86::expedition::ITEM {
            Some(0)
        } else {
            crate::repair_catalog::max_durability(item as u32).ok()
        }
    })?;
    dead.insert(id);
    rt.room_kills.insert(id);
    rt.kills = rt.kills.wrapping_add(1);
    packets.push(EntryPacket {
        class: 0,
        opcode: 38,
        body,
        compressed: false,
    });
    Ok(true)
}

pub(crate) fn finished(before: &RoomRuntime, after: &RoomRuntime) -> bool {
    before.dungeon_entered_at_ticks > 0
        && before.dungeon_entered_at_ticks == after.dungeon_entered_at_ticks
        && before.dungeon_id == after.dungeon_id
        && before.map_id == after.map_id
        && before
            .hell86
            .as_ref()
            .is_some_and(|run| run.pending(before))
        && after.hell86.as_ref().is_some_and(|run| !run.pending(after))
}

pub(crate) struct Credit {
    pub character: CharacterRecord,
    pub globals: Value,
    pub packet: EntryPacket,
}

/// The account piece balance and the run's receipt must commit together,
/// before publishing N38. A missing or repeated marker never rerolls.
pub(crate) fn credit(
    snapshot: &crate::store::NativeAccountSnapshot,
    row: &CharacterRecord,
    rt: &RoomRuntime,
    now: i64,
    random: &mut impl LootRandom,
) -> Result<Credit, StoreError> {
    use crate::adventure_account::{account_challenges, normalized_account};
    use serde_json::json;
    let run = rt.hell86.as_ref().ok_or_else(invalid)?;
    if run.pending(rt)
        || run.cell[2] != rt.map_id
        || row.account_id != snapshot.account.id
        || !snapshot.characters.contains(row)
        || rt.dungeon_entered_at_ticks <= 0
    {
        return Err(invalid());
    }
    let mut state = row.state()?;
    let root = state.as_object_mut().ok_or_else(invalid)?;
    if root
        .get("dungeon_reward_receipts")
        .is_none_or(Value::is_null)
    {
        root.insert("dungeon_reward_receipts".to_owned(), json!({}));
    }
    let receipts = root
        .get_mut("dungeon_reward_receipts")
        .and_then(Value::as_object_mut)
        .ok_or_else(invalid)?;
    let key = format!("hell86-piece:{}", rt.dungeon_entered_at_ticks);
    if receipts.contains_key(&key) {
        return Err(invalid());
    }
    let prior = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|a| a.get(&row.account_id));
    let mut account = normalized_account(prior, now)?;
    let pieces = checked_draw(random, |mut rng| {
        run.encounter.fragments(rt.dungeon_difficulty, &mut rng)
    })?
    .ok_or_else(invalid)?;
    if account.get("EpicPieces").is_none_or(Value::is_null) {
        account["EpicPieces"] = json!({});
    }
    let balances = account["EpicPieces"].as_object_mut().ok_or_else(invalid)?;
    for piece in pieces {
        let entry = balances.entry(piece.to_string()).or_insert(json!(0));
        let n = entry
            .as_u64()
            .filter(|&n| n < i32::MAX as u64)
            .ok_or_else(invalid)?;
        *entry = json!(n + 1);
    }
    receipts.insert(key, Value::Bool(true));
    let mut globals = snapshot.globals.clone();
    globals["AdventureAccounts"][&row.account_id] = account_challenges(prior, &account, now)?;
    let mut character = row.clone();
    character.state_json = crate::source_state_json::state(&state)?;
    let packet = crate::wisdom_pillar::settlement::piece_packet(&globals, &row.account_id)?;
    Ok(Credit {
        character,
        globals,
        packet,
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::{
        ordinary3_combat::{OrdinaryCombatContext, plan39_with_outcome},
        ordinary3_entry::{Ordinary3Context, Ordinary3Plan, plan},
        ordinary3_pickup::{OrdinaryPickupContext, plan43},
        ordinary3_room::{Ordinary3RoomContext, plan as move_room},
        room_loading::{RoomLoadingContext, plan_loading},
        store::{AccountRecord, NativeAccountSnapshot},
        tutorial_combat::CombatEntropy,
    };
    use serde_json::json;
    const NOW: i64 = 1798300000;
    const TICKS: i64 = 638000000000000000;
    fn request(d: u32) -> [u8; 25] {
        let mut body = [0; 25];
        body[..4].copy_from_slice(&d.to_le_bytes());
        body[7] = 1;
        body[9..11].fill(255);
        body
    }
    pub(crate) fn fixture(inventory: Value) -> NativeAccountSnapshot {
        let name = "pillar".to_string();
        let row=CharacterRecord{
            id:1,account_id:name.clone(),slot:0,name:name.clone(),level:86,job:2,
            state_json:json!({"tutorial_finished":true,"accepted_quests":[],"completed_quests":[3697,3779,4539,2002],"job":2,"level":86,"grow_type":1,"inventory":inventory,"wisdom_map_ready":{},"created":1700000000,"fatigue":100,"gold":0,"equipment":[],"skills":dof100_domain::native_initial_career::initial_career(2,1).unwrap().skills().iter().map(|s|json!([s.id,s.rank,s.slot])).collect::<Vec<_>>()} ).to_string(),
            favorite_slot:0,other:Default::default()};
        NativeAccountSnapshot {
            revision: 1,
            globals: json!({"AccountFixedMaterials":{(name.clone()):{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
            account: AccountRecord {
                id: name,
                created: 1,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row],
        }
    }
    fn enter(s: &NativeAccountSnapshot, town: u32, body: &[u8]) -> Ordinary3Plan {
        let row = &s.characters[0];
        let actor = crate::ordinary3_exit_session::actor(s, row, "test", 1, NOW, (0, 0)).unwrap();
        plan(
            s,
            row,
            body,
            &Ordinary3Context {
                selected: true,
                current_owner: true,
                now: NOW,
                entered_ticks: TICKS,
                loopback: true,
                runtime: &RoomRuntime {
                    phase: "Town".to_owned(),
                    town,
                    area: if town == 40 { 7 } else { 2 },
                    ..Default::default()
                },
                actor: &actor,
            },
        )
        .unwrap()
    }
    #[test]
    fn starter86_dungeon9_c43_reads_account_materials_once() {
        use crate::campaign86::expedition::ITEM;
        use crate::ordinary3_pickup::plan43_grant;
        use crate::selection_switch::source_selected_runtime;

        // Real C43 body from Frost: the second ground record, with
        // client coordinates and the 16 trailing bytes in the 100 build.
        let body = [
            0x11, 0x15, 0x03, 0, 0, 4, 0xce, 3, 0x3f, 1, 0x13, 0x74, 0xc4, 3, 0x2e, 1, 0x7e, 0x31,
            0x7d, 0x66,
        ];
        let key = u32::from_le_bytes(body[..4].try_into().unwrap());
        for item in [3028, ITEM] {
            if item == ITEM && !crate::campaign86::expedition::active(ITEM) {
                continue;
            }
            let mut s = fixture(json!([[121, item, 3]]));
            s.globals["AccountFixedMaterials"]["pillar"]["Counts"] =
                json!([9, 8, 7, 6, 5, 4, 3, 2, 1, 8, 7, 6]);
            let mut request = request(9);
            request[7] = 0;
            let entry = enter(&s, 38, &request);
            assert!(entry.admitted);
            s.characters[0] = entry.character;
            let mut rt = loaded(&s, &entry.runtime);
            rt.killed_by_map.entry(rt.map_id).or_default().insert(402);
            rt.ground_drops.insert(
                key,
                crate::room_loading::RoomGroundDrop {
                    key,
                    scene: 2001,
                    item,
                    count: 1,
                    map: rt.map_id,
                    picked: false,
                    slot: -1,
                    raw: None,
                    coin_source: None,
                },
            );
            let selected = source_selected_runtime(&s, &s.characters[0]).unwrap();
            assert_ne!(
                selected.state().unwrap()["inventory"],
                s.characters[0].state().unwrap()["inventory"]
            );
            let pick = |snapshot: &NativeAccountSnapshot,
                        row: &CharacterRecord,
                        runtime: &RoomRuntime,
                        ok| {
                plan43_grant(
                    snapshot,
                    row,
                    &body,
                    &OrdinaryPickupContext {
                        runtime,
                        current_owner: true,
                        now: NOW,
                        journey_visible: false,
                        pickup_rules: &json!([]),
                        store_ok: ok,
                    },
                )
                .unwrap()
            };
            let failed = pick(&s, &selected, &rt, false);
            assert!(!failed.runtime.ground_drops[&key].picked);
            assert_eq!(failed.packets[0].body, [0, 22, 0]);
            let granted = pick(&s, &selected, &rt, true);
            assert!(granted.runtime.ground_drops[&key].picked);
            assert_eq!(granted.packets[0].body, [1]);
            assert_eq!(granted.globals, s.globals);
            let saved = granted.candidate.unwrap();
            assert_eq!(saved.state().unwrap()["inventory"], json!([[121, item, 4]]));
            s.characters[0] = saved;
            let current = source_selected_runtime(&s, &s.characters[0]).unwrap();
            let replay = pick(&s, &current, &granted.runtime, true);
            assert!(replay.candidate.is_none());
            assert_eq!(replay.character, current);
        }
    }
    #[test]
    fn annihilation_18_rooms_without_normal_progress() {
        for d in 243..=247 {
            assert!(!crate::ordinary_catalog::native_ordinary(d));
        }
        if !crate::campaign86::t_profile() {
            assert!(!crate::ordinary_catalog::native_ordinary(61086));
            return;
        }
        let mut body = request(61086);
        body[4] = 2;
        body[7] = 0;
        let mut snap = fixture(json!([[121, 3341, 50]]));
        let mut state = snap.characters[0].state().unwrap();
        state["completed_quests"] = json!([]);
        state["gold"] = json!(99999);
        snap.characters[0].state_json = state.to_string();
        let poor = enter(&snap, 20, &body);
        assert!(!poor.admitted);
        assert_eq!(poor.character, snap.characters[0]);
        state["gold"] = json!(100000);
        snap.characters[0].state_json = state.to_string();
        snap.characters[0].level = 85;
        assert!(!enter(&snap, 20, &body).admitted);
        snap.characters[0].level = 86;
        assert!(!enter(&snap, 14, &body).admitted);
        let entered = enter(&snap, 20, &body);
        assert!(entered.admitted);
        let paid = entered.character.state().unwrap();
        assert_eq!(paid["gold"], 0);
        assert_eq!(paid["inventory"], json!([]));
        assert_eq!(paid["fatigue"], 100);
        snap.characters[0] = entered.character;
        let mut rt = loaded(&snap, &entered.runtime);
        let layout = crate::ordinary_catalog::hunt_layout(61086).unwrap();
        let data: Value = serde_json::from_slice(
            crate::ordinary_catalog::additional(61086)
                .unwrap()
                .1
                .metadata,
        )
        .unwrap();
        assert_eq!(layout.rooms.len(), 18);
        for (idx, room) in layout.rooms.iter().enumerate() {
            if idx > 0 {
                let moved = travel(&snap, &rt, [room.x, room.y]);
                rt = loaded(&snap, &moved.runtime);
            }
            assert_eq!(rt.map_id, room.map);
            for actor in data["Maps"][idx]["Actors"].as_array().unwrap() {
                let packets = hit(&mut snap, &mut rt, actor["Id"].as_u64().unwrap() as u16);
                assert!(packets.iter().any(|p| p.opcode == 38));
            }
            assert_eq!(rt.settlement_started, idx == 17);
        }
        let won = snap.characters[0].state().unwrap();
        assert_eq!(won["gold"], 136000);
        assert!(won["anton_hunts"].is_null());
        assert_eq!(
            snap.globals["AccountAnnihilationAnton"]["pillar"]["used"],
            1
        );
    }
    #[test]
    #[ignore = "requires the growth U6 indexes"]
    fn starter86_death_timeout_returns_to_town_without_spending_or_settling() {
        use crate::tutorial_life::{SoloDeath, plan40, plan41};
        for (dungeon, town) in [(61086, 20), (9595, 20), (9, 38), (101, 14)] {
            let mut s = fixture(json!([[1, 1, 75], [121, 3341, 50], [122, 3330, 50]]));
            let mut state = s.characters[0].state().unwrap();
            state["gold"] = json!(100000);
            state["completed_quests"] = json!([3757, 3778, 3697, 3779, 4539, 2002]);
            s.characters[0].state_json = state.to_string();
            let mut b = request(dungeon);
            if town == 20 {
                b[4] = 2;
            }
            if dungeon != 101 {
                b[7] = 0;
            }
            let entry = enter(&s, town, &b);
            assert!(entry.admitted, "{dungeon}");
            s.characters[0] = entry.character;
            let rt = loaded(&s, &entry.runtime);
            let row = &s.characters[0];
            let dead = plan40(row, &rt, true, &[0; 6]).unwrap().runtime;
            let clock = SoloDeath::observe(None, row.id, &dead, true, 100);
            assert!(clock.is_some());
            assert!(SoloDeath::observe(None, row.id, &dead, false, 100).is_none());
            let repeated = plan40(row, &dead, true, &[0; 6]).unwrap().runtime;
            assert_eq!(
                clock,
                SoloDeath::observe(clock, row.id, &repeated, true, 8000)
            );
            let denied = plan41(row, &dead, true, &[0, 0], NOW).unwrap();
            assert_eq!(
                clock,
                SoloDeath::observe(clock, row.id, &denied.runtime, true, 9000)
            );
            let revived = plan41(row, &dead, true, &row.id.to_le_bytes(), NOW).unwrap();
            assert!(!revived.runtime.player_dead);
            assert!(SoloDeath::observe(clock, row.id, &revived.runtime, true, 9000).is_none());
            let mut changed = dead.clone();
            changed.dungeon_entered_at_ticks += 1;
            let mut cleared = dead.clone();
            cleared.settlement_started = true;
            for (actor, active, solo) in [
                (Some(row.id), &revived.runtime, true),
                (Some(row.id), &changed, true),
                (Some(row.id), &cleared, true),
                (None, &dead, true),
                (Some(row.id + 1), &dead, true),
                (Some(row.id), &dead, false),
            ] {
                let mut timer = clock;
                assert!(!SoloDeath::poll(&mut timer, actor, active, solo, 10100));
                assert!(timer.is_none());
            }
            let mut timer = clock;
            assert!(!SoloDeath::poll(
                &mut timer,
                Some(row.id),
                &dead,
                true,
                10099
            ));
            assert!(SoloDeath::poll(
                &mut timer,
                Some(row.id),
                &dead,
                true,
                10100
            ));
            assert!(!SoloDeath::poll(
                &mut timer,
                Some(row.id),
                &dead,
                true,
                10600
            ));
            let actor =
                crate::ordinary3_exit_session::actor(&s, row, "test", 1, NOW, (0, 0)).unwrap();
            let exit = crate::ordinary3_exit::plan_after_card_attempt(
                &s,
                row,
                &[],
                &crate::ordinary3_exit::Ordinary3ExitContext {
                    selected: true,
                    current_owner: true,
                    now: NOW,
                    now_millis: NOW * 1000,
                    runtime: &dead,
                    actor: &actor,
                    rest_store_ok: true,
                    title_store_ok: true,
                    pending_clear: false,
                    unclaimed_free_card: true,
                },
            )
            .unwrap();
            assert_eq!(exit.runtime.phase, "Town");
            assert_eq!(exit.runtime.town, town);
            assert!(!exit.runtime.player_dead && !exit.runtime.settlement_started);
            let after = exit.character.state().unwrap();
            for field in [
                "inventory",
                "gold",
                "fatigue",
                "anton_hunts",
                "annihilation_anton_reward",
                "completed_quests",
            ] {
                assert_eq!(
                    after[field],
                    row.state().unwrap()[field],
                    "{dungeon} {field}"
                );
            }
            let mut manual = clock;
            assert!(!SoloDeath::poll(
                &mut manual,
                Some(row.id),
                &exit.runtime,
                true,
                10100
            ));
            let ops = exit
                .packets
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>();
            assert!(ops.windows(3).any(|w| w == [(0, 23), (0, 24), (0, 32)]));
            assert_eq!(
                exit.packets.iter().find(|p| p.opcode == 32).unwrap().body,
                [1, 0, 1, 0]
            );
            assert_eq!(
                exit.packets
                    .iter()
                    .filter(|p| p.class == 1 && p.opcode == 42 && p.body == [1])
                    .count(),
                1
            );
        }
    }

    #[test]
    fn starter86_anton_ordinary_hunts_pay_once_and_reach_each_boss() {
        use crate::ordinary_catalog::anton_progress::{blocked, clear, info};
        let mut progress = Value::Null;
        let mut fork = Value::Null;
        // Use only progress actually obtained at the boss. The four normal
        // routes share a prefix and diverge after the third clear.
        for dungeon in [
            9595, 9596, 9597, 9599, 9603, 9607, 9600, 9604, 9607, 9601, 9605, 9607, 9602, 9606,
            9607,
        ] {
            let mut body = request(dungeon);
            body[4] = 2;
            body[7] = 0;
            if !crate::campaign86::k_profile()
                || (matches!(dungeon, 9596 | 9607) && !crate::campaign86::t_profile())
            {
                assert!(!crate::ordinary_catalog::native_ordinary(dungeon));
                continue;
            }
            let mut snap = fixture(json!([[121, 3341, 7]]));
            let mut state = snap.characters[0].state().unwrap();
            state["completed_quests"] = json!([3757, 3778]);
            state["accepted_quests"] = json!([2683, 10019]);
            assert!(crate::ordinary3_combat::ordinary_quest_scope(
                dungeon,
                &[2683, 10019, 13050, 13053]
            ));
            assert!(!crate::ordinary3_combat::ordinary_quest_scope(
                dungeon,
                &[2683, 10019, 3146]
            ));
            assert!(crate::campaign86::allows_dungeon(dungeon).unwrap());
            snap.characters[0].state_json = state.to_string();
            let wrong_town = enter(&snap, 14, &body);
            assert!(!wrong_town.admitted);
            {
                let short = enter(&snap, 20, &body);
                assert!(!short.admitted);
                assert_eq!(short.character, snap.characters[0]);
                state["inventory"] = json!([[121, 3341, 5], [122, 3341, 4]]);
                snap.characters[0].state_json = state.to_string();
            }
            if crate::campaign86::t_profile() {
                if dungeon != 9595 {
                    let rejected = enter(&snap, 20, &body);
                    assert!(!rejected.admitted, "fresh {dungeon}");
                    assert_eq!(rejected.character, snap.characters[0]);
                    assert!(
                        rejected
                            .packets
                            .iter()
                            .any(|p| p.opcode == 589 && p.body[4] == 1)
                    );
                }
                if (9600..=9602).contains(&dungeon) {
                    progress = fork.clone();
                }
                if !progress.is_null() {
                    state["anton_hunts"] = progress.clone();
                    snap.characters[0].state_json = state.to_string();
                }
            }
            let fatigue = 96;
            let entered = enter(&snap, 20, &body);
            assert!(entered.admitted, "{dungeon}");
            let paid = entered.character.state().unwrap();
            assert_eq!(paid["fatigue"], fatigue);
            assert_eq!(paid["inventory"], json!([[122, 3341, 1]]));
            assert_eq!(entered.runtime.dungeon_difficulty, 2);
            if crate::campaign86::t_profile() {
                assert_eq!(paid["anton_hunts"], progress);
                if dungeon == 9595 {
                    assert!(
                        blocked(&entered.character, dungeon + 1, NOW)
                            .unwrap()
                            .is_some()
                    );
                }
            }
            snap.characters[0] = entered.character;
            let mut rt = loaded(&snap, &entered.runtime);
            let mut notifications = Vec::new();
            let layout = crate::ordinary_catalog::hunt_layout(dungeon).unwrap();
            let data: Value = serde_json::from_slice(
                crate::ordinary_catalog::additional(dungeon)
                    .unwrap()
                    .1
                    .metadata,
            )
            .unwrap();
            for (index, room) in layout.rooms.iter().enumerate() {
                if dungeon == 9596 && index > 1 {
                    let start = layout.rooms[0];
                    let back = travel(&snap, &rt, [start.x, start.y]);
                    rt = loaded(&snap, &back.runtime);
                    assert_eq!(rt.map_id, start.map);
                }
                if index > 0 {
                    let moved = travel(&snap, &rt, [room.x, room.y]);
                    rt = loaded(&snap, &moved.runtime);
                }
                assert_eq!(rt.map_id, room.map, "{dungeon}/{index}");
                assert!(
                    crate::ordinary3_combat::combat_supported(&snap, &snap.characters[0], &rt)
                        .unwrap()
                );
                for actor in data["Maps"][index]["Actors"].as_array().unwrap() {
                    let packets = hit(&mut snap, &mut rt, actor["Id"].as_u64().unwrap() as u16);
                    assert!(packets.iter().any(|p| p.opcode == 38), "{dungeon}/{index}");
                    for p in packets.iter().filter(|p| p.opcode == 589) {
                        assert!(packets.iter().any(|p| p.opcode == 31));
                        assert!(!p.compressed);
                        notifications.push(p.body.clone());
                    }
                }
            }
            assert!(rt.settlement_started, "{dungeon}");
            assert_eq!(snap.characters[0].state().unwrap()["fatigue"], fatigue);
            if crate::campaign86::t_profile() {
                let row = &mut snap.characters[0];
                progress = row.state().unwrap()["anton_hunts"].clone();
                if dungeon == 9597 {
                    fork = progress.clone();
                }
                let before = row.clone();
                assert_eq!(clear(row, dungeon, NOW).unwrap(), None);
                assert_eq!(*row, before);
                let gate = 28;
                let report = info(row, gate, NOW).unwrap().unwrap();
                assert_eq!(notifications.as_slice(), std::slice::from_ref(&report));
                assert_eq!(report.len(), 17);
                let count = match dungeon {
                    9595..=9597 => dungeon - 9594,
                    9599..=9602 => 4,
                    9603..=9606 => 5,
                    9607 => 6,
                    _ => unreachable!(),
                };
                assert_eq!(u32::from(report[4]), count + 1);
                assert_eq!(report[5], (1u8 << (count + 1)) - 1);
                assert_eq!(report[13], 1);
                if (9599..=9602).contains(&dungeon) {
                    assert_eq!(u32::from(report[9]), dungeon - 9598);
                    assert!(
                        blocked(row, if dungeon == 9599 { 9604 } else { 9603 }, NOW)
                            .unwrap()
                            .is_some()
                    );
                }
                let reset = NOW + 86400 - (NOW + 7200).rem_euclid(86400);
                assert_eq!(info(row, gate, reset - 1).unwrap().unwrap(), report);
                assert_eq!(info(row, gate, reset).unwrap().unwrap()[4], 1);
                assert!(clear(row, 9596, reset).unwrap().is_none());
                assert_eq!(*row, before);
                assert!(blocked(row, 9596, reset).unwrap().is_some());

                assert!(clear(row, 9595, reset).unwrap().is_some());
                assert!(info(row, 41, reset).unwrap().is_none());
                assert_eq!(info(row, 28, reset).unwrap().unwrap()[4], 2);
                assert!(blocked(row, 9596, reset).unwrap().is_none());
            }
        }
    }
    #[test]
    fn starter86_sky_castle_base_towers_preserve_story_gate_and_first_combat() {
        if !crate::campaign86::k_profile() {
            assert!(!crate::ordinary_catalog::native_ordinary(10));
            return;
        }
        assert!(!crate::ordinary_catalog::native_ordinary(11));
        for dungeon in [10, 12, 13, 14, 15, 17] {
            let mut body = request(dungeon);
            body[7] = 0;
            let mut s = fixture(json!([]));
            assert!(!enter(&s, 40, &body).admitted);
            let mut state = s.characters[0].state().unwrap();
            state["completed_quests"] = json!([3161, 3167]);
            s.characters[0].state_json = state.to_string();
            assert!(!enter(&s, 38, &body).admitted);
            body[4] = 2;
            assert!(!enter(&s, 40, &body).admitted);
            for difficulty in [0, 1] {
                let mut snap = s.clone();
                body[4] = difficulty;
                let entered = enter(&snap, 40, &body);
                assert!(entered.admitted, "{dungeon} / {difficulty}");
                assert_eq!(entered.runtime.dungeon_difficulty, difficulty);
                snap.characters[0] = entered.character;
                let mut rt = loaded(&snap, &entered.runtime);
                assert!(
                    crate::ordinary3_combat::combat_supported(&snap, &snap.characters[0], &rt)
                        .unwrap()
                );
                let packets = hit(&mut snap, &mut rt, 402);
                assert!(packets.iter().any(|p| p.opcode == 38), "{dungeon}");
            }
        }
    }
    #[test]
    fn starter86_saved_switch_survives_first_room_and_repeated_loading() {
        let mut row = fixture(json!([])).characters.remove(0);
        // In non-growth mode the C16 transaction has already normalized
        // fatigue_day before the generic C37 selection projection.
        let mut state =
            crate::daily_fatigue::normalize_fatigue(&row.state().unwrap(), NOW).unwrap();
        state["skill_switch_cn"] = json!({"Skill":38,"Parts":[]});
        row.state_json = state.to_string();
        let original = row.clone();
        let ctx = RoomLoadingContext {
            current_owner: true,
            now: NOW,
            has_room: true,
            room_type: Some(128),
            skill_contract: false,
            privilege_enabled: false,
            privilege_until: 0,
        };
        for dungeon in [7, 103] {
            let mut rt = RoomRuntime {
                phase: "DungeonSelect".into(),
                dungeon_id: dungeon,
                map_id: 58553,
                ..Default::default()
            };
            for first in [true, false] {
                let plan =
                    crate::room_loading::plan_loading_with_switch(Some(&row), &rt, &ctx, false)
                        .unwrap();
                assert!(plan.accepted);
                assert_eq!(plan.first_load, first);
                assert_eq!(plan.packets[0].opcode, 37);
                assert_eq!(plan.packets[0].body, [1]);
                assert_eq!(plan.packets[1].opcode, 30);
                assert!(plan.packets.iter().any(|p| p.opcode == 1361));
                assert!(row == original);
                rt = plan.runtime;
            }
        }
    }
    fn loaded(s: &NativeAccountSnapshot, rt: &RoomRuntime) -> RoomRuntime {
        let loaded = plan_loading(
            Some(&s.characters[0]),
            rt,
            &RoomLoadingContext {
                current_owner: true,
                now: NOW,
                has_room: false,
                room_type: None,
                skill_contract: false,
                privilege_enabled: false,
                privilege_until: 0,
            },
        )
        .unwrap();
        assert!(loaded.accepted);
        loaded.runtime
    }
    fn hit(s: &mut NativeAccountSnapshot, rt: &mut RoomRuntime, actor: u16) -> Vec<EntryPacket> {
        let mut body = [0; 74];
        body[..2].copy_from_slice(&actor.to_le_bytes());
        // Inject a guaranteed ordinary roll to exercise the no-double-drop
        // boundary even if the ordinary world roll would miss.
        let guarantee = [crate::ordinary3_combat::LootItem {
            item: crate::campaign86::expedition::ITEM,
            count: 1,
        }];
        let drops = if rt.hell86.is_some() && crate::campaign86::j_profile() {
            guarantee.as_slice()
        } else {
            &[]
        };
        let plan = plan39_with_outcome(
            s,
            &s.characters[0],
            &body,
            &OrdinaryCombatContext {
                runtime: rt,
                current_owner: true,
                battle_pass_open: false,
                now: NOW,
                wear: CombatEntropy::legal_outcomes().next().unwrap(),
                equipment_percent: 100,
                world_percent: 100,
            },
            drops,
        )
        .unwrap();
        *rt = plan.runtime;
        s.characters[0] = plan.character;
        s.globals = plan.globals;
        plan.packets
    }
    fn travel(
        s: &NativeAccountSnapshot,
        rt: &RoomRuntime,
        to: [u8; 2],
    ) -> crate::ordinary3_room::Ordinary3RoomPlan {
        move_room(
            &s.characters[0],
            &to,
            &Ordinary3RoomContext {
                selected: true,
                current_owner: true,
                now: NOW,
                loopback: true,
                siroco_chain_quest: 0,
                runtime: rt,
            },
        )
        .unwrap()
    }
    #[test]
    #[ignore = "requires independent profile I"]
    fn expedition_from_ordinary_monster_to_personal_cargo() {
        use crate::{
            campaign86::expedition::{CAP, ITEM},
            personal_cargo::{PersonalRequest, plan_plain_move},
        };
        if !crate::campaign86::single_awakening() {
            return;
        }
        let mut s = fixture(json!([[121, ITEM, CAP]]));
        let mut body = request(101);
        body[7] = 0;
        let entered = enter(&s, 14, &body);
        assert!(entered.admitted);
        s.characters[0] = entered.character;
        let mut rt = loaded(&s, &entered.runtime);
        // Full-map payout is phased per visit. For 101 this visit awards
        // the first unit in room 42101, so the pickup/cargo test can stay
        // in this room without forcing loot or changing production rates.
        rt.dungeon_entered_at_ticks = TICKS + 25;
        let n29 = &entered
            .packets
            .iter()
            .find(|p| p.opcode == 29)
            .unwrap()
            .body;
        for actor in n29[19..n29.len() - 4].chunks_exact(22) {
            let mut kill = [0; 74];
            kill[..2].copy_from_slice(&actor[6..8]);
            let defeated = crate::ordinary3_combat::plan39(
                &s,
                &s.characters[0],
                &kill,
                &OrdinaryCombatContext {
                    runtime: &rt,
                    current_owner: true,
                    battle_pass_open: false,
                    now: NOW,
                    wear: CombatEntropy::legal_outcomes().next().unwrap(),
                    equipment_percent: 100,
                    world_percent: 100,
                },
                &mut Fixed(true),
            )
            .unwrap();
            rt = defeated.runtime;
            s.characters[0] = defeated.character;
            s.globals = defeated.globals;
            if rt.ground_drops.values().any(|r| r.item == ITEM) {
                break;
            }
        }
        let key = rt
            .ground_drops
            .values()
            .find(|r| r.item == ITEM)
            .unwrap()
            .key;
        assert_eq!(
            rt.ground_drops.values().filter(|r| r.item == ITEM).count(),
            1
        );
        let pick = |s: &NativeAccountSnapshot, rt: &RoomRuntime, store_ok| {
            plan43(
                s,
                &s.characters[0],
                &key.to_le_bytes(),
                &OrdinaryPickupContext {
                    runtime: rt,
                    current_owner: true,
                    now: NOW,
                    journey_visible: false,
                    pickup_rules: &json!([]),
                    store_ok,
                },
            )
            .unwrap()
        };
        let failed = pick(&s, &rt, false);
        assert!(!failed.runtime.ground_drops[&key].picked);
        assert_eq!(failed.character, s.characters[0]);
        let p = pick(&s, &rt, true);
        assert!(p.runtime.ground_drops[&key].picked);
        s.characters[0] = p.character;
        assert!(pick(&s, &p.runtime, true).candidate.is_none());
        let items = |s: &NativeAccountSnapshot| {
            crate::tutorial_flags::inventory(&s.characters[0].state().unwrap(), NOW)
        };
        assert!(items(&s).contains(&(121, ITEM, CAP)));
        assert!(items(&s).contains(&(122, ITEM, 1)));
        let mv = |s: &NativeAccountSnapshot, source, source_slot, destination, target| {
            plan_plain_move(
                s,
                &s.characters[0],
                PersonalRequest {
                    source,
                    source_slot,
                    destination,
                    target,
                    count: 1,
                    item: ITEM as u32,
                },
                NOW,
            )
            .unwrap()
            .unwrap()
            .character
        };
        s.characters[0] = mv(&s, 0, 122, 2, 0);
        assert!(!items(&s).contains(&(122, ITEM, 1)));
        s.characters[0] = mv(&s, 2, 0, 0, 122);
        assert!(items(&s).contains(&(122, ITEM, 1)));
    }
    struct Fixed(bool);
    impl LootRandom for Fixed {
        fn draw(&mut self, _: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            // First 85 item in the 75-85 legacy weighted pool.
            Ok(if self.0 && max == 51930 {
                375
            } else if self.0 {
                min
            } else {
                max - 1
            })
        }
    }
    #[test]
    fn native_marker_and_packet_shape() {
        let mut body = request(101);
        assert!(valid_request(&body));
        assert!(valid_request(&body[..21]));
        assert!(!valid_request(&body[..20]));
        body[8] = 1;
        assert!(!valid_request(&body));
        body[8] = 0;
        body[7] = 0;
        assert!(!requested(&body));
    }
    #[test]
    #[ignore = "requires the standalone campaign or stage directory"]
    fn missing_pack_or_unsupported_variant_preserves_fatigue() {
        let has_pack = crate::stage_resources::configured().unwrap().is_some();
        assert!(has_pack || crate::campaign86::configured().unwrap().is_some());
        let s = fixture(json!([[121, 3330, 24]]));
        let mut bad = request(101);
        bad[8] = u8::from(has_pack);
        let rejected = enter(&s, 14, &bad);
        assert!(!rejected.admitted);
        assert_eq!(rejected.character, s.characters[0]);
        let mut ordinary = request(101);
        ordinary[7] = 0;
        let accepted = enter(&s, 14, &ordinary);
        assert!(accepted.admitted);
        assert!(accepted.runtime.hell86.is_none());
        assert_eq!(
            accepted.character.state().unwrap()["inventory"],
            json!([[121, 3330, 24]])
        );
    }
    #[test]
    #[ignore = "requires pinned stage resource directory"]
    fn paid_nine_routes_and_rejections() {
        let s = fixture(json!([[121, 3330, 50]]));
        for d in [101, 102, 103, 104, 190, 191, 192, 193, 194] {
            let plan = enter(&s, if d <= 104 { 14 } else { 22 }, &request(d));
            assert!(plan.admitted, "{d}");
            let run = plan.runtime.hell86.unwrap();
            let left = 50 - run.encounter.ticket.1;
            assert_eq!(
                plan.character.state().unwrap()["inventory"],
                json!([[121, 3330, left]])
            );
            assert_eq!(plan.character.state().unwrap()["fatigue"], 99);
            let n28 = &plan.packets.iter().find(|p| p.opcode == 28).unwrap().body;
            assert_eq!(&n28[10..13], &[run.cell[0] as u8, run.cell[1] as u8, 1]);
            assert!(plan.packets.iter().any(|p| p.opcode == 14));
        }
        let insufficient = fixture(json!([[121, 3330, 23]]));
        let mut locked = s.clone();
        let mut state = locked.characters[0].state().unwrap();
        state["inventory_locks"] = json!({"121":1});
        locked.characters[0].state_json = state.to_string();
        let mut missing = s.clone();
        let mut state = missing.characters[0].state().unwrap();
        state["completed_quests"] = json!([3697]);
        missing.characters[0].state_json = state.to_string();
        for bad in [insufficient, locked, missing] {
            let plan = enter(&bad, 14, &request(101));
            assert!(!plan.admitted);
            assert_eq!(plan.character, bad.characters[0]);
            assert!(plan.runtime.hell86.is_none());
        }
        let pass = fixture(json!([[65, 10307590, 1], [121, 3330, 50]]));
        let plan = enter(&pass, 14, &request(101));
        assert!(plan.admitted);
        assert_eq!(
            plan.character.state().unwrap()["inventory"],
            json!([[121, 3330, 50]])
        );
    }
    #[test]
    #[ignore = "requires pinned stage resource directory"]
    fn all_seals_loaded_and_cleared_with_native_combat() {
        for d in [101, 102, 103, 104, 190, 191, 192, 193, 194] {
            let path: &[[u8; 2]] = match d {
                101 | 102 | 104 | 192 => &[[1, 0], [2, 0], [2, 1]],
                103 => &[[1, 0], [2, 0], [3, 0]],
                190 => &[[2, 1], [3, 1], [4, 1]],
                191 => &[[3, 1]],
                193 => &[[1, 1]],
                194 => &[[2, 0], [1, 0], [1, 1]],
                _ => unreachable!(),
            };
            let mut s = fixture(json!([[121, 3330, 50]]));
            let plan = enter(&s, if d <= 104 { 14 } else { 22 }, &request(d));
            assert!(plan.admitted);
            s.characters[0] = plan.character;
            let mut rt = loaded(&s, &plan.runtime);
            let mut n29 = plan
                .packets
                .into_iter()
                .find(|p| p.opcode == 29)
                .unwrap()
                .body;
            let j = crate::campaign86::j_profile();
            if j {
                let run = rt.hell86.as_ref().unwrap();
                assert_eq!(rt.loaded_rooms.first(), Some(&run.cell));
                assert_eq!(&n29[..2], &[run.cell[0] as u8, run.cell[1] as u8]);
                assert_eq!(
                    u32::from_le_bytes(n29[14..18].try_into().unwrap()),
                    run.encounter.room.seal_map_id.unwrap()
                );
                assert_eq!(travel(&s, &rt, path[0]).runtime.map_id, rt.map_id);
            }
            for &to in if j { &[] } else { path } {
                for actor in n29[19..n29.len() - 4].chunks_exact(22) {
                    hit(&mut s, &mut rt, u16::from_le_bytes([actor[6], actor[7]]));
                }
                let moved = travel(&s, &rt, to);
                assert_ne!(moved.runtime.map_id, rt.map_id, "{d} at {to:?}");
                n29 = moved
                    .packets
                    .into_iter()
                    .find(|p| p.opcode == 29)
                    .unwrap()
                    .body;
                rt = loaded(&s, &moved.runtime);
            }
            assert!(rt.hell86.as_ref().unwrap().pending(&rt));
            let before = rt.clone();
            for actor in n29[19..n29.len() - 4].chunks_exact(22) {
                let frames = hit(&mut s, &mut rt, u16::from_le_bytes([actor[6], actor[7]]));
                if actor[0] > 0 {
                    assert!(frames.iter().any(|p| p.opcode == 38), "{d}: {actor:?}");
                }
            }
            assert!(finished(&before, &rt), "{d}");
            let run = rt.hell86.as_ref().unwrap();
            for (difficulty, n) in [6, 7, 9, 10, 11].into_iter().enumerate() {
                assert_eq!(
                    run.encounter
                        .fragments(difficulty as u8, &mut |_| 0)
                        .unwrap()
                        .len(),
                    n
                );
            }
            assert!(run.encounter.fragments(5, &mut |_| 0).is_none());
            if j {
                let trophies: Vec<_> = rt
                    .ground_drops
                    .values()
                    .filter(|drop| drop.item == crate::campaign86::expedition::ITEM)
                    .collect();
                assert_eq!(trophies.len(), 1);
                assert!((4..=5).contains(&trophies[0].count));
                assert!(run.owns(trophies[0]));
                assert_ne!(travel(&s, &rt, path[0]).runtime.map_id, rt.map_id);
            }
        }
    }
    #[test]
    #[ignore = "requires pinned stage resource directory"]
    fn paid_101_to_seal_last_wave_ground_receipt_and_revisit() {
        let mut s = fixture(json!([[121, 3330, 11], [122, 3330, 13]]));
        let plan = enter(&s, 14, &request(101));
        assert!(plan.admitted);
        s.characters[0] = plan.character;
        let mut rt = loaded(&s, &plan.runtime);
        let mut n29 = plan
            .packets
            .into_iter()
            .find(|p| p.opcode == 29)
            .unwrap()
            .body;
        let j = crate::campaign86::j_profile();
        let next = if j { [1, 0] } else { [2, 0] };
        let seal = if j { [0, 0] } else { [2, 1] };
        let to_pillar: &[[u8; 2]] = if j { &[] } else { &[[1, 0], [2, 0], [2, 1]] };
        for &to in to_pillar {
            for m in n29[19..n29.len() - 4].chunks_exact(22) {
                let packets = hit(&mut s, &mut rt, u16::from_le_bytes([m[6], m[7]]));
                assert!(packets.iter().any(|p| p.opcode == 38));
            }
            let moved = travel(&s, &rt, to);
            assert_ne!(moved.runtime.map_id, rt.map_id);
            n29 = moved
                .packets
                .into_iter()
                .find(|p| p.opcode == 29)
                .unwrap()
                .body;
            rt = moved.runtime;
            assert!(hit(&mut s, &mut rt, 5000).is_empty());
            rt = loaded(&s, &rt);
        }
        assert_eq!(u32::from_le_bytes(n29[14..18].try_into().unwrap()), 60067);
        assert_eq!(n29.len(), 23 + 22 * usize::from(n29[18]));
        let actors: Vec<_> = n29[19..n29.len() - 4]
            .chunks_exact(22)
            .map(|m| (m[0], u16::from_le_bytes([m[6], m[7]])))
            .collect();
        let last = actors.last().unwrap().1;
        assert!(hit(&mut s, &mut rt, last).is_empty());
        for &(wave, id) in &actors[..actors.len() - 1] {
            let packets = hit(&mut s, &mut rt, id);
            assert!(packets.iter().any(|p| p.opcode == 38));
            if wave != 0 {
                assert!(rt.ground_drops.is_empty())
            }
        }
        assert_eq!(travel(&s, &rt, next).runtime.map_id, rt.map_id);
        let mut body = [0; 74];
        body[..2].copy_from_slice(&last.to_le_bytes());
        let before = rt.clone();
        let mut missed = rt.clone();
        assert!(report(&mut missed, &body, &mut Fixed(false), &mut vec![]).unwrap());
        assert_eq!(missed.ground_drops.len(), usize::from(j));
        if j {
            let trophy = missed.ground_drops.values().next().unwrap();
            assert_eq!(
                (trophy.item, trophy.count),
                (crate::campaign86::expedition::ITEM, 5)
            );
        }
        let prior = missed.ground_drops.clone();
        assert!(report(&mut missed, &body, &mut Fixed(true), &mut vec![]).unwrap());
        assert_eq!(missed.ground_drops, prior);
        let mut frames = vec![];
        assert!(report(&mut rt, &body, &mut Fixed(true), &mut frames).unwrap());
        assert_eq!(frames[0].opcode, 38);
        assert_eq!(rt.ground_drops.len(), 8 + usize::from(j));
        let drop = rt.ground_drops.values().next().unwrap().clone();
        assert!(rt.hell86.as_ref().unwrap().owns(&drop));
        assert_eq!(drop.item, 100050203);
        assert!(finished(&before, &rt));
        assert!(!finished(&rt, &rt));
        let grant = credit(&s, &s.characters[0], &rt, NOW, &mut Fixed(true)).unwrap();
        assert_eq!(grant.packet.opcode, 1140);
        let piece =
            dof100_domain::native_epic_piece_metadata::original_epic_piece_by_equipment(100050203)
                .unwrap()
                .piece;
        assert_eq!(
            grant.globals["AdventureAccounts"]["pillar"]["EpicPieces"][piece.to_string()],
            6
        );
        s.characters[0] = grant.character;
        s.globals = grant.globals;
        assert!(credit(&s, &s.characters[0], &rt, NOW, &mut Fixed(true)).is_err());
        hit(&mut s, &mut rt, last);
        assert_eq!(rt.ground_drops.len(), 8 + usize::from(j));
        let pick = |s: &NativeAccountSnapshot, rt: &RoomRuntime, store_ok| {
            plan43(
                s,
                &s.characters[0],
                &drop.key.to_le_bytes(),
                &OrdinaryPickupContext {
                    runtime: rt,
                    current_owner: true,
                    now: NOW,
                    journey_visible: false,
                    pickup_rules: &json!([]),
                    store_ok,
                },
            )
            .unwrap()
        };
        let failure = pick(&s, &rt, false);
        assert_eq!(failure.character, s.characters[0]);
        assert!(!failure.runtime.ground_drops[&drop.key].picked);
        let picked = pick(&s, &rt, true);
        assert!(picked.runtime.ground_drops[&drop.key].picked);
        assert!(picked.packets.iter().any(|p| p.opcode == 14));
        s.characters[0] = picked.character;
        s.globals = picked.globals;
        rt = picked.runtime;
        assert_eq!(pick(&s, &rt, true).character, s.characters[0]);
        if j {
            use crate::campaign86::expedition::ITEM;
            let trophy = rt
                .ground_drops
                .values()
                .find(|d| d.item == ITEM)
                .unwrap()
                .clone();
            assert_eq!(trophy.count, 4);
            assert!(rt.hell86.as_ref().unwrap().owns(&trophy));
            let mut tampered = trophy.clone();
            tampered.count = 5;
            assert!(!rt.hell86.as_ref().unwrap().owns(&tampered));
            let pickup = |s: &NativeAccountSnapshot, rt: &RoomRuntime, store_ok| {
                plan43(
                    s,
                    &s.characters[0],
                    &trophy.key.to_le_bytes(),
                    &OrdinaryPickupContext {
                        runtime: rt,
                        current_owner: true,
                        now: NOW,
                        journey_visible: false,
                        pickup_rules: &json!([]),
                        store_ok,
                    },
                )
                .unwrap()
            };
            let failed = pickup(&s, &rt, false);
            assert!(!failed.runtime.ground_drops[&trophy.key].picked);
            assert_eq!(failed.character, s.characters[0]);
            let accepted = pickup(&s, &rt, true);
            assert!(accepted.runtime.ground_drops[&trophy.key].picked);
            s.characters[0] = accepted.character;
            s.globals = accepted.globals;
            rt = accepted.runtime;
            assert!(
                crate::tutorial_flags::inventory(&s.characters[0].state().unwrap(), NOW)
                    .contains(&(121, ITEM, 4))
            );
            assert!(pickup(&s, &rt, true).candidate.is_none());
        }
        let moved = travel(&s, &rt, next);
        assert_ne!(moved.runtime.map_id, rt.map_id);
        let mut rt2 = loaded(&s, &moved.runtime);
        // Returning to I crosses a previously cleared cell. J exits into
        // a fresh cell whose ordinary monsters must be cleared first.
        if j {
            let map = &moved.packets.iter().find(|p| p.opcode == 29).unwrap().body;
            for actor in map[19..map.len() - 4].chunks_exact(22) {
                hit(&mut s, &mut rt2, u16::from_le_bytes([actor[6], actor[7]]));
            }
        }
        if j {
            assert!(
                !rt2.ground_drops
                    .values()
                    .any(|d| d.map == rt2.map_id && d.item == crate::campaign86::expedition::ITEM)
            );
        }
        let back = travel(&s, &rt2, seal);
        assert_eq!(back.runtime.map_id, rt.map_id);
        assert_eq!(
            back.packets
                .iter()
                .find(|p| p.opcode == 29)
                .unwrap()
                .body
                .len(),
            16
        );
    }
}
