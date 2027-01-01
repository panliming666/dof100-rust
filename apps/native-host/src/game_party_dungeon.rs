use super::*;
use crate::online_delivery::OwnerBinding;
use std::sync::{MutexGuard, Weak};

type Shared = Arc<Mutex<Session>>;
#[derive(Default)]
pub(super) struct Sessions(Mutex<BTreeMap<u32, Registered>>);
struct Registered {
    state: Weak<Mutex<Session>>,
    scene: Option<Scene>,
    run: Option<Weak<Run>>,
    ready: Option<(Arc<PeerEndpoint>, crate::town_entry::EntryPacket)>,
}
#[derive(PartialEq, Eq)]
enum Scene {
    Town(u32, u32),
    Loading,
    Battle(u32, u32),
}
pub(super) struct Registration<'a>(&'a Sessions, u32);
impl Drop for Registration<'_> {
    fn drop(&mut self) {
        if let Ok(mut map) = self.0.0.lock() {
            map.remove(&self.1);
        }
    }
}
pub(super) fn lock<T>(m: &Mutex<T>) -> io::Result<MutexGuard<'_, T>> {
    m.lock()
        .map_err(|_| io::Error::other("ordinary party lock"))
}
impl Sessions {
    // Keep relay checks off the session mutexes during blocking packet writes.
    pub(super) fn observe(&self, session: &Session) -> io::Result<()> {
        let rt = &session.room_runtime;
        if let Some(row) = lock(&self.0)?.get_mut(&session.peer) {
            row.run = session
                .ordinary_run
                .as_ref()
                .filter(|_| matches!(rt.phase.as_str(), "Dungeon" | "DungeonSelect"))
                .map(Arc::downgrade);
            row.scene = match rt.phase.as_str() {
                "DungeonSelect" => Some(Scene::Loading),
                "Dungeon" if rt.pending_room.is_some() => Some(Scene::Loading),
                "Town" if session.selected.is_some() => Some(Scene::Town(rt.town, rt.area)),
                "Dungeon" if rt.map_id != 0 && session.ordinary_run.is_some() => {
                    Some(Scene::Battle(rt.dungeon_id, rt.map_id))
                }
                _ => None,
            };
            if !matches!(row.scene, Some(Scene::Battle(..))) {
                row.ready = None;
            }
        }
        Ok(())
    }

    // C37 acknowledges each load individually. Hold the original N30 until
    // every connected participant in this paid room can consume a kill.
    pub(super) fn loaded(
        &self,
        session: &Session,
        packet: crate::town_entry::EntryPacket,
    ) -> io::Result<()> {
        self.observe(session)?;
        if let Some(row) = lock(&self.0)?.get_mut(&session.peer) {
            row.ready = Some((session.endpoint.clone(), packet));
        }
        self.start_room(session)
    }
    pub(super) fn start_room(&self, session: &Session) -> io::Result<()> {
        let Some(run) = session.ordinary_run.as_ref() else {
            return Ok(());
        };
        let group = Arc::downgrade(run);
        let mut map = lock(&self.0)?;
        let same = |r: &Registered| r.run.as_ref().is_some_and(|v| v.ptr_eq(&group));
        if !map
            .get(&session.peer)
            .is_some_and(|p| p.ready.is_some() && same(p))
        {
            return Ok(());
        }
        let scene = Some(Scene::Battle(run.dungeon, session.room_runtime.map_id));
        if map.values().any(|r| same(r) && r.scene != scene) {
            return Ok(());
        }
        let sends = map
            .values_mut()
            .filter(|r| same(r))
            .filter_map(|r| r.ready.take())
            .collect::<Vec<_>>();
        drop(map);
        for (endpoint, p) in sends {
            if endpoint
                .writer
                .write_packet(
                    MessageKey {
                        class: p.class,
                        opcode: p.opcode,
                    },
                    &p.body,
                    p.compressed,
                )
                .is_err()
            {
                endpoint.retire();
            }
        }
        Ok(())
    }
    pub(super) fn together(&self, left: u32, right: u32) -> bool {
        let Ok(map) = self.0.lock() else { return false };
        let scene = |p| map.get(&p).and_then(|r| r.scene.as_ref());
        scene(left).is_some_and(|a| !matches!(a, Scene::Loading) && Some(a) == scene(right))
    }
    pub(super) fn register(&self, peer: u32, s: &Shared) -> io::Result<Registration<'_>> {
        lock(&self.0)?.insert(
            peer,
            Registered {
                state: Arc::downgrade(s),
                scene: None,
                ready: None,
                run: None,
            },
        );
        Ok(Registration(self, peer))
    }
}
pub(super) struct Run {
    party: u16,
    members: Vec<OwnerBinding>,
    dungeon: u32,
    difficulty: u8,
}
fn reject(s: &Session, op: u16) -> io::Result<bool> {
    send(&mut s.endpoint.writer.clone(), 1, op, &[0, 20, 0])?;
    Ok(true)
}
// Never wait for another reader while holding the global command gate.
fn with_party(
    s: &mut Session,
    services: &Services,
    op: u16,
    action: impl FnOnce(&mut [&mut Session], usize, &crate::ordinary_party::Party) -> io::Result<bool>,
) -> io::Result<bool> {
    let Some(binding) = s.endpoint.binding().map_err(db)? else {
        return Ok(false);
    };
    let party = lock(&services.town_presence)?
        .current_party(&binding)
        .cloned();
    let Some(party) = party.filter(|p| p.members.len() > 1) else {
        return Ok(false);
    };
    let Some(index) = party.members.iter().position(|p| p == &binding) else {
        return reject(s, op);
    };
    let others = {
        let online = lock(&services.online)?;
        let map = lock(&services.party_sessions.0)?;
        party
            .members
            .iter()
            .filter(|p| **p != binding)
            .map(|p| map.get(online.get(&p.character)?)?.state.upgrade())
            .collect::<Option<Vec<_>>>()
    };
    let Some(others) = others else {
        return reject(s, op);
    };
    let Ok(mut guards) = others
        .iter()
        .map(|p| p.try_lock())
        .collect::<Result<Vec<_>, _>>()
    else {
        return reject(s, op);
    };
    let mut players: Vec<&mut Session> = guards.iter_mut().map(|g| &mut **g).collect();
    players.insert(index, s);
    for (p, expected) in players.iter().zip(&party.members) {
        if p.endpoint.writer.retired()
            || p.rejected
            || !story3147_current_town_owner(p, services)?
            || p.endpoint.binding().map_err(db)?.as_ref() != Some(expected)
        {
            return reject(players[index], op);
        }
    }
    let outcome = action(&mut players, index, &party);
    for player in players {
        services.party_sessions.observe(player)?;
    }
    outcome
}

pub(super) fn enter(
    s: &mut Session,
    services: &Services,
    body: &[u8],
    now: u64,
) -> io::Result<bool> {
    with_party(s, services, 16, |players, index, party| {
        let dungeon = u32::from_le_bytes(body[..4].try_into().unwrap());
        if let Some(run) = players[index].ordinary_run.as_ref()
            && run.dungeon == dungeon
            && run.difficulty == body[4]
            && run.party == party.id
            && run.members == party.members
            && players.iter().all(|p| {
                p.ordinary_run.as_ref().is_some_and(|r| Arc::ptr_eq(run, r))
                    && matches!(p.room_runtime.phase.as_str(), "DungeonSelect" | "Dungeon")
                    && p.room_runtime.dungeon_id == dungeon
            })
        {
            let id = party.members[index].character.to_le_bytes();
            send(
                &mut players[index].endpoint.writer.clone(),
                1,
                16,
                &[1, 3, id[0], id[1]],
            )?;
            return Ok(true);
        }
        if index != 0
            || players.iter().any(|p| {
                p.room_runtime.phase != "Town"
                    || p.anton86.is_some()
                    || !p.room_runtime.backpack_init_sent
                    || p.entry_quest_pending
                    || p.room_runtime.seria_motion.is_some()
            })
        {
            return reject(players[index], 16);
        }
        let requests = players
            .iter()
            .map(|p| {
                (
                    p.selected.as_ref().unwrap(),
                    &p.room_runtime,
                    (p.scene_guild, p.scene_circle),
                )
            })
            .collect::<Vec<_>>();
        let ticks = crate::room_session::entered_at_ticks(now).map_err(db)?;
        let prepared = match services.store.prepare_party_entry(
            party,
            &requests,
            body,
            (now / 1000) as i64,
            ticks,
        ) {
            Ok(Some(v)) => v,
            Ok(None) | Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
                return reject(players[index], 16);
            }
            Err(e) => return Err(db(e)),
        };
        let run = Arc::new(Run {
            party: party.id,
            members: party.members.clone(),
            dungeon,
            difficulty: body[4],
        });
        // Install all paid states before the first socket write.
        let mut deliveries = Vec::new();
        for (player, (prepared, rt)) in players.iter_mut().zip(prepared) {
            player.ordinary_run = Some(run.clone());
            player.selected = Some(prepared.character);
            player.room_runtime = rt;
            player.adopt_roster_snapshot(&prepared.snapshot);
            player.owner_snapshot = Some(prepared.snapshot);
            deliveries.push(prepared.packets);
        }
        for (player, packets) in players.iter_mut().zip(deliveries) {
            let mut writer = player.endpoint.writer.clone();
            let result = (|| -> io::Result<()> {
                send(&mut writer, 0, 27, &[0; 47])?;
                for packet in packets {
                    observe_full_rest_profile(player, services, &packet)?;
                    writer.write_packet(
                        MessageKey {
                            class: packet.class,
                            opcode: packet.opcode,
                        },
                        &packet.body,
                        packet.compressed,
                    )?;
                }
                sync_town_presence(player, services, 16, body, now, false)
            })();
            if result.is_err() {
                player.endpoint.retire();
            }
        }
        Ok(true)
    })
}

fn valid_return(op: u16, body: &[u8]) -> bool {
    match op {
        42 => body.is_empty(),
        72 => matches!(body, [1, 0..=3] | [1, 0..=3, _] | [2, 0..=3, 1]),
        _ => true,
    }
}

pub(super) fn dispatch(
    s: &mut Session,
    services: &Services,
    op: u16,
    body: &[u8],
    now: u64,
) -> io::Result<bool> {
    if s.room_runtime.phase == "Town" || s.selected.is_none() {
        s.ordinary_run = None;
    }
    if !matches!(op, 39 | 45 | 46 | 42 | 72) {
        return Ok(false);
    }
    let Some(run) = s.ordinary_run.clone() else {
        return Ok(false);
    };
    if s.room_runtime.dungeon_id != run.dungeon || !ordinary_card_scope(s) {
        s.ordinary_run = None;
        return Ok(false);
    }
    with_party(s, services, op, |players, index, party| {
        if !valid_return(op, body) {
            return reject(players[index], op);
        }
        if op == 39 && body.len() < 4 {
            return Ok(true);
        }
        // Detached or reselected peers cannot regain a paid run by simply
        // rejoining. A follower already back in town cannot block its leader.
        let sender = players[index].peer;
        let mut active: Vec<&mut Session> = players
            .iter_mut()
            .zip(&party.members)
            .filter(|(p, binding)| {
                party.id == run.party
                    && run.members.contains(binding)
                    && p.room_runtime.dungeon_id == run.dungeon
                    && matches!(p.room_runtime.phase.as_str(), "DungeonSelect" | "Dungeon")
                    && ordinary_card_scope(p)
                    && p.ordinary_run
                        .as_ref()
                        .is_some_and(|r| Arc::ptr_eq(r, &run))
            })
            .map(|(p, _)| &mut **p)
            .collect();
        let Some(index) = active.iter().position(|p| p.peer == sender) else {
            return Ok(false);
        };
        let players = active.as_mut_slice();
        if matches!(op, 42 | 72) {
            if index != 0 || op == 72 && body.first() == Some(&2) {
                return Ok(false);
            }
        } else {
            let rt = &players[index].room_runtime;
            if players.iter().any(|p| {
                p.room_runtime.phase != "Dungeon"
                    || p.room_runtime.map_id != rt.map_id
                    || p.room_runtime.pending_room.is_some()
            }) || op == 39 && rt.player_dead
            {
                return if op == 39 {
                    Ok(true)
                } else {
                    reject(players[index], op)
                };
            }
            if op == 45 {
                return move_room(players, index, body, (now / 1000) as i64);
            }
        }
        for p in players {
            let mut writer = p.endpoint.writer.clone();
            let result = (|| -> io::Result<()> {
                if !run_ordinary_card_dispatch(&mut writer, p, services, op, body, now)? {
                    return Err(io::Error::other("ordinary party command lost owner"));
                }
                observe_town_title(&mut writer, p, services)?;
                if p.room_runtime.phase == "Town" {
                    p.ordinary_run = None;
                    sync_town_presence(p, services, op, body, now, false)?;
                }
                Ok(())
            })();
            if result.is_err() {
                p.endpoint.retire();
            }
        }
        Ok(true)
    })
}

fn move_room(
    players: &mut [&mut Session],
    index: usize,
    body: &[u8],
    now: i64,
) -> io::Result<bool> {
    let mut plans = Vec::new();
    for p in players.iter() {
        let runtime = &p.room_runtime;
        let row = p.selected.as_ref().unwrap();
        let plan = crate::ordinary3_room::plan(
            row,
            body,
            &crate::ordinary3_room::Ordinary3RoomContext {
                selected: true,
                current_owner: true,
                now,
                loopback: true,
                siroco_chain_quest: 0,
                runtime,
            },
        )
        .map_err(db)?;
        if plan.character != *row
            || !plan
                .packets
                .first()
                .is_some_and(|pkt| pkt.class == 1 && pkt.opcode == 45 && pkt.body == [1])
        {
            return reject(players[index], 45);
        }
        if plan.runtime.map_id == runtime.map_id {
            send(&mut players[index].endpoint.writer.clone(), 1, 45, &[1])?;
            return Ok(true);
        }
        if index != 0 {
            return reject(players[index], 45);
        }
        plans.push(plan);
    }
    for (p, plan) in players.iter_mut().zip(plans) {
        p.room_runtime = plan.runtime;
        let writer = p.endpoint.writer.clone();
        for pkt in plan.packets {
            if writer
                .write_packet(
                    MessageKey {
                        class: pkt.class,
                        opcode: pkt.opcode,
                    },
                    &pkt.body,
                    pkt.compressed,
                )
                .is_err()
            {
                p.endpoint.retire();
                break;
            }
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use crate::{
        ordinary3_combat::{OrdinaryCombatContext, TrustedLootRandom, plan39_with_outcome},
        ordinary3_entry::{Ordinary3Context, plan},
        ordinary3_room::{Ordinary3RoomContext, plan as room},
        ordinary3_settlement::{OrdinarySettlementContext, plan46},
        room_loading::{RoomLoadingContext, RoomRuntime, plan_loading},
        store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
        tutorial_combat::CombatEntropy,
    };
    use serde_json::json;
    const NOW: i64 = 1798300000;
    const TICKS: i64 = 638000000000000000;
    fn fixture(id: u16) -> NativeAccountSnapshot {
        let name = format!("party{id}");
        let row=CharacterRecord{
            id,account_id:name.clone(),slot:0,name:name.clone(),level:15,job:2,
            state_json:json!({"tutorial_finished":true,"accepted_quests":[],"completed_quests":[],"job":2,"level":15,"grow_type":1,"inventory":[],"wisdom_map_ready":{},"created":1700000000,"fatigue":100+id,"gold":0,"equipment":[],"skills":dof100_domain::native_initial_career::initial_career(2,1).unwrap().skills().iter().map(|s|json!([s.id,s.rank,s.slot])).collect::<Vec<_>>()} ).to_string(),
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
    #[test]
    fn reject_invalid_group_exit_or_retry_before_fanout() {
        for body in [
            vec![],
            vec![1],
            vec![2, 0],
            vec![2, 1, 0],
            vec![1, 4],
            vec![1, 1, 1, 1],
        ] {
            assert!(!super::valid_return(72, &body));
        }
        assert!(super::valid_return(42, &[]));
        assert!(!super::valid_return(42, &[1]));
        assert!(super::valid_return(72, &[1, 0]));
        assert!(super::valid_return(72, &[2, 1, 1]));
    }
    #[test]
    fn two_independent_ordinary_routes_clear_only_after_confirmed_boss() {
        let town = RoomRuntime {
            town: 38,
            area: 2,
            phase: "Town".into(),
            ..Default::default()
        };
        let mut players = [1, 2].map(|id| {
            let mut snapshot = fixture(id);
            let row = &snapshot.characters[0];
            let actor =
                crate::ordinary3_exit_session::actor(&snapshot, row, "test", 1, NOW, (0, 0))
                    .unwrap();
            let admission = plan(
                &snapshot,
                row,
                &[3, 0, 0, 0, 0],
                &Ordinary3Context {
                    selected: true,
                    current_owner: true,
                    now: NOW,
                    entered_ticks: TICKS,
                    loopback: true,
                    runtime: &town,
                    actor: &actor,
                },
            )
            .unwrap();
            assert!(admission.admitted);
            assert_eq!(admission.character.state().unwrap()["fatigue"], 99 + id);
            snapshot.characters[0] = admission.character;
            (snapshot, admission.runtime)
        });
        let ctx = RoomLoadingContext {
            current_owner: true,
            now: NOW,
            has_room: false,
            room_type: None,
            skill_contract: false,
            privilege_enabled: false,
            privilege_until: 0,
        };
        for (first, last, next) in [
            (402u32, 405, [1, 1]),
            (406, 410, [1, 0]),
            (411, 415, [2, 0]),
            (421, 425, [3, 0]),
            (426, 433, [255, 255]),
        ] {
            for (snap, rt) in &mut players {
                let loaded = plan_loading(Some(&snap.characters[0]), rt, &ctx).unwrap();
                assert!(loaded.accepted);
                *rt = loaded.runtime;
                let room_request = |runtime: &RoomRuntime, row: &CharacterRecord| {
                    room(
                        row,
                        &next,
                        &Ordinary3RoomContext {
                            selected: true,
                            current_owner: true,
                            now: NOW,
                            loopback: true,
                            siroco_chain_quest: 0,
                            runtime,
                        },
                    )
                    .unwrap()
                };
                assert_eq!(
                    room_request(rt, &snap.characters[0]).runtime.map_id,
                    rt.map_id
                );
                for monster in first..=last {
                    if rt.settlement_started {
                        break;
                    }
                    let kill = plan39_with_outcome(
                        snap,
                        &snap.characters[0],
                        &monster.to_le_bytes(),
                        &OrdinaryCombatContext {
                            runtime: rt,
                            current_owner: true,
                            battle_pass_open: false,
                            now: NOW,
                            wear: CombatEntropy::legal_outcomes().next().unwrap(),
                            equipment_percent: 100,
                            world_percent: 100,
                        },
                        &[],
                    )
                    .unwrap();
                    *rt = kill.runtime;
                    snap.characters[0] = kill.character;
                    snap.globals = kill.globals;
                }
                if next != [255, 255] {
                    let move_plan = room_request(rt, &snap.characters[0]);
                    assert_ne!(move_plan.runtime.map_id, rt.map_id);
                    *rt = move_plan.runtime;
                }
            }
            assert_eq!(players[0].1.map_id, players[1].1.map_id);
        }
        for (snap, rt) in &players {
            assert!(rt.settlement_started && !rt.settlement_published);
            let row = &snap.characters[0];
            let settlement = OrdinarySettlementContext {
                runtime: rt,
                cards: &rt.cards,
                current_owner: true,
                now: NOW,
                now_ticks: TICKS + 120000000,
                adventure_level: 1,
                remaining_fatigue: 99 + row.id,
                fatigue_limit: 156,
                boosts: Default::default(),
                opal_active: false,
                activities_master_enabled: false,
                guild_present: false,
                guild_solo: false,
                store_ok: true,
            };
            let settled = plan46(snap, row, &[0; 11], &settlement, &mut TrustedLootRandom).unwrap();
            assert!(settled.runtime.settlement_published && settled.cards.round.is_some());
            assert_eq!(settled.character.account_id, snap.account.id);
        }
    }
}
