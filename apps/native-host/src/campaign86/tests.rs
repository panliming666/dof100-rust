use super::*;
use crate::room_loading::RoomRuntime;
use serde_json::json;

fn fixture(level: u8, state: serde_json::Value) -> CharacterRecord {
    CharacterRecord {
        id: 1,
        account_id: "story-test".into(),
        slot: 0,
        name: "fixture".into(),
        level,
        job: 2,
        state_json: state.to_string(),
        favorite_slot: 0,
        other: BTreeMap::new(),
    }
}

fn runtime(l: &Ordinary3Layout) -> RoomRuntime {
    RoomRuntime {
        campaign86: true,
        phase: "Dungeon".into(),
        map_id: l.first,
        room: l.rooms.iter().position(|c| c.id == l.first).unwrap() as i32,
        dungeon_id: l.dungeon,
        siroco_chain_quest: l.quest,
        accepted_quests: vec![l.quest],
        ..Default::default()
    }
}

#[test]
fn missing_private_pack_fails_closed() {
    assert!(Campaign::load(Path::new("no-such-story-index")).is_err());
    assert!(
        !serde_json::from_value::<RoomRuntime>(
            serde_json::to_value(RoomRuntime {
                campaign86: true,
                ..Default::default()
            })
            .unwrap()
        )
        .unwrap()
        .campaign86
    )
}

#[test]
#[ignore = "requires private AradForge story86 index"]
fn all_routes_and_overlay_protocol() {
    let book = configured().unwrap().unwrap();
    assert_eq!(
        (
            book.nodes.len(),
            book.grids.len(),
            book.directory.entries.len()
        ),
        (657, 404, 121)
    );
    for &q in book.grids.keys() {
        let l = book.layout(q).unwrap();
        let mut stack = vec![runtime(l).room as usize];
        let mut seen = BTreeSet::new();
        while let Some(i) = stack.pop() {
            if !seen.insert(i) {
                continue;
            }
            let c = &l.rooms[i];
            for d in &l.rooms {
                for layer in [false, true] {
                    if let Some((next, _)) = book.destination(l, c, d.x, d.y, layer) {
                        stack.push(next)
                    }
                }
            }
        }
        assert_eq!(seen.len(), l.rooms.len(), "inaccessible cell for {q}");
    }
    let l = book.layout(3151).unwrap();
    let mut r = runtime(l);
    let row = fixture(
        15,
        json!({"accepted_quests":[3151],"completed_quests":[3150],"grow_type":1}),
    );
    assert!(book.select(&row, 38, 0, 1000, 0).unwrap().is_none());
    assert_eq!(
        book.select(&row, 38, 2, 1000, 0).unwrap().unwrap().0.quest,
        3151
    );
    assert_eq!(
        book.packet(&mut r, &l.rooms[runtime(l).room as usize], 0),
        crate::story3151_entry::first_room_body().unwrap()
    );
    r.pending_room = None;
    let mut b = [0; 64];
    assert!(book.advance(&mut r, &b).is_none());
    assert!(book.record(&mut r, &row, Some(410)).unwrap().is_none());
    let mut row = row;
    for (x, y, layer) in [
        (0, 0, 0),
        (1, 0, 0),
        (1, 1, 0),
        (2, 1, 0),
        (3, 1, 0),
        (3, 1, 1),
    ] {
        let id = r.map_id;
        for &uid in &book.rooms[&id].enemies {
            row = book.record(&mut r, &row, Some(uid)).unwrap().unwrap();
            assert!(book.record(&mut r, &row, Some(uid)).unwrap().is_none());
        }
        if id == 76186 {
            assert!(!r.settlement_started);
            assert!(row.state().unwrap()["wisdom_map_ready"]["3151"].is_null());
        }
        b[0] = x;
        b[1] = y;
        b[10] = layer;
        let packet = book.advance(&mut r, &b).unwrap();
        if let Some(cell) = r.pending_room.take() {
            r.loaded_rooms.push(cell)
        }
        if r.map_id == 76187 {
            assert_eq!(packet[2], 1);
            let mut back = r.clone();
            back.phase = "Dungeon".into();
            back.killed_by_map
                .insert(76187, book.rooms[&76187].enemies.clone());
            let packet = book.advance(&mut back, &b).unwrap();
            assert_eq!((packet[2], packet[13], packet.len()), (2, 0, 16));
        }
        r.phase = "Dungeon".into();
    }
    row = book.record(&mut r, &row, Some(437)).unwrap().unwrap();
    assert_eq!(row.state().unwrap()["wisdom_map_ready"]["3151"], true);
    assert!(book.record(&mut r, &row, None).unwrap().is_none());
    assert!(boss(&r).unwrap());
}

#[test]
#[ignore = "requires private AradForge story86 index"]
fn gunner_prerequisite_and_reward_curve() {
    let book = configured().unwrap().unwrap();
    let catalog = NativeQuestCatalog::pinned().unwrap();
    let mut data: serde_json::Value = serde_json::from_slice(include_bytes!(
        "../../resources/native-entry/quest-catalog.json"
    ))
    .unwrap();
    let rows = data["Rows"]
        .as_array_mut()
        .unwrap()
        .drain(..)
        .map(|r| (r["Id"].as_u64().unwrap() as u32, r))
        .collect::<BTreeMap<_, _>>();
    fn visit(q: u32, rows: &BTreeMap<u32, serde_json::Value>, ordered: &mut Vec<u32>) {
        if q == 0 || ordered.contains(&q) {
            return;
        }
        let n = &rows[&q];
        if q == 3427 {
            visit(3378, rows, ordered)
        } else {
            for i in n["Previous"].as_array().unwrap() {
                visit(i.as_u64().unwrap() as u32, rows, ordered)
            }
        }
        visit(n["AnswerParent"].as_u64().unwrap() as u32, rows, ordered);
        ordered.push(q)
    }
    let mut ordered = vec![];
    visit(3944, &rows, &mut ordered);
    assert_eq!(ordered.len(), 496);
    let mut row = fixture(
        1,
        json!({"job":2,"level":1,"accepted_quests":[],"completed_quests":[],"grow_type":1}),
    );
    let mut done = BTreeSet::new();
    let mut checked = 0;
    let mut meetings = 0;
    let mut hunts = 0;
    let mut rejected = vec![];
    for &id in &ordered {
        assert!(catalog.requirements_state(id, &done), "prerequisite {id}");
        assert!(
            row.level >= book.nodes[&id].level,
            "level {} before {id}",
            row.level
        );
        if let Some(l) = book.layout(id) {
            let e = book
                .directory
                .entries
                .iter()
                .find(|e| e.dungeon == l.dungeon)
                .unwrap();
            let gate = e.door.as_ref().map_or(185, |d| d.gate);
            if gate != 0 {
                let mut active = row.clone();
                let mut s = row.state().unwrap();
                s["accepted_quests"] = json!([id]);
                active.state_json = s.to_string();
                // Replay the layout's objective events against a fresh room
                // per fixture, keeping the character's counts across rooms.
                if !book.nodes[&id].hunt.is_empty() {
                    for (index, cell) in l.rooms.iter().enumerate() {
                        let mut room = runtime(l);
                        room.map_id = cell.id;
                        room.room = index as i32;
                        for &[_, m, code, q, count] in &book.objects {
                            if m == cell.id && q == id {
                                for _ in 0..count {
                                    active = book
                                        .object(&mut room, &active, code, 1798300000)
                                        .unwrap()
                                        .unwrap();
                                }
                            }
                        }
                        for &uid in &book.rooms[&cell.id].enemies {
                            active = book.record(&mut room, &active, Some(uid)).unwrap().unwrap();
                        }
                    }
                    if crate::quest_complete::campaign_handin(&snapshot(&active), &active, id)
                        .unwrap()
                        .is_some()
                    {
                        hunts += 1;
                    } else {
                        rejected.push(id);
                    }
                }
                // Independent terminal-room fixtures. Exercise the real objective
                // writer and C34 for plain clear objectives, without pretending
                // these inventories came from a single continuous session.
                if id >= 3151
                    && book.nodes[&id].kind == "[clear map]"
                    && !matches!(id, 3214 | 3265 | 3449 | 3553)
                {
                    let mut room = runtime(l);
                    room.map_id = l.target;
                    room.room = l.rooms.iter().position(|c| c.id == l.target).unwrap() as i32;
                    for uid in book.rooms[&room.map_id].enemies.clone() {
                        active = book.record(&mut room, &active, Some(uid)).unwrap().unwrap();
                    }
                    if !room.settlement_started {
                        active = book.record(&mut room, &active, None).unwrap().unwrap();
                    }
                    assert!(boss(&room).unwrap(), "terminal {id}");
                    match crate::quest_complete::campaign_handin(&snapshot(&active), &active, id) {
                        Ok(Some(saved))
                            if quests::ids(&saved.state().unwrap(), "completed_quests")
                                .unwrap()
                                .contains(&id) =>
                        {
                            checked += 1
                        }
                        _ => rejected.push(id),
                    }
                }
                assert!(
                    book.directory
                        .gates
                        .iter()
                        .filter(|g| g.gate.id == gate)
                        .any(|g| book
                            .select(&active, g.town, g.area, l.dungeon, 0)
                            .unwrap()
                            .is_some_and(|(a, _)| a.quest == id)),
                    "gate {gate} level {} quest {id}",
                    row.level
                );
            }
        }
        if book.nodes[&id].kind == "[meet npc]" && !matches!(id, 4873 | 4875) {
            let mut s = row.state().unwrap();
            s["accepted_quests"] = json!([id]);
            let mut active = row.clone();
            if id == 3870 {
                s["faction_choice"] = json!(3870);
                s["faction_question_answers"] = json!({"3868":1});
                active.state_json = s.to_string();
                assert!(!crate::mia_faction_prereq::eligible(&active, 1798300000, false).unwrap());
                s["faction_question_answers"] = json!({"3868":0});
            }
            active.state_json = s.to_string();
            let body = [33, 0, id as u8, (id >> 8) as u8, 0, 0];
            let table = book
                .meeting(id)
                .unwrap_or_else(|| panic!("no npc for {id}"));
            let sites = if id == 3287 { &[(43, 0)][..] } else { table };
            let accepted = sites.iter().any(|&(town, area)| {
                let here = RoomRuntime {
                    town,
                    area,
                    phase: "Town".into(),
                    accepted_quests: vec![id],
                    ..Default::default()
                };
                let Some(Some(next)) =
                    crate::quest_arrival::plan_npc(&active, &here, &body).unwrap()
                else {
                    return false;
                };
                crate::quest_complete::campaign_handin(&snapshot(&next), &next, id)
                    .unwrap()
                    .is_some()
            });
            if accepted {
                meetings += 1;
            } else {
                rejected.push(id);
            }
        }
        done.insert(id);
        let mut state = row.state().unwrap();
        state["completed_quests"] = json!(done);
        row.state_json = state.to_string();
        row = crate::quest_complete::campaign_growth(&book.awards, row, id)
            .unwrap_or_else(|e| panic!("reward {id} {e:?}"));
    }
    eprintln!("Plain clear hand-ins: {checked}");
    assert!(rejected.is_empty(), "{rejected:?}");
    // 217 map clears minus five tutorial and four scripted objectives.
    assert_eq!(checked, 208);
    assert_eq!(meetings, 131);
    assert_eq!(hunts, 44);
    eprintln!("Gunner: {} milestones, level {}", ordered.len(), row.level);
    assert_eq!(row.level, 86);
    assert_eq!(capped_exp(&row, 99999).unwrap(), 0)
}

fn snapshot(row: &CharacterRecord) -> crate::store::NativeAccountSnapshot {
    crate::store::NativeAccountSnapshot {
        revision: 1,
        globals: json!({"AccountFixedMaterials":{(row.account_id.clone()):{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
        account: crate::store::AccountRecord {
            id: row.account_id.clone(),
            created: 1,
            password_hash: None,
            other: BTreeMap::new(),
        },
        characters: vec![row.clone()],
    }
}
#[test]
#[ignore = "requires private AradForge story86 index"]
fn handin_and_objective_boundaries() {
    let book = configured().unwrap().unwrap();
    let mut town = RoomRuntime {
        town: 40,
        area: 1,
        x: 940,
        y: 163,
        phase: "Town".into(),
        ..Default::default()
    };
    assert!(book.report_here(3162, &town, &[33, 0, 90, 12, 0, 0]));
    town.x -= 1;
    assert!(!book.report_here(3162, &town, &[33, 0, 90, 12, 0, 0]));
    town.town = 22;
    town.area = 3;
    assert!(book.report_here(3868, &town, &[33, 0, 28, 15, 0, 2]));
    assert!(!book.report_here(3869, &town, &[33, 0, 29, 15, 0, 2]));
    let mut r = runtime(book.layout(3205).unwrap());
    let row = fixture(
        30,
        json!({"accepted_quests":[3205],"completed_quests":[3204],"job":2,"level":30}),
    );
    assert!(book.object(&mut r, &row, 80458, 1).unwrap().is_none());
    r.room = book
        .layout(3205)
        .unwrap()
        .rooms
        .iter()
        .position(|m| m.id == 53493)
        .unwrap() as i32;
    r.map_id = 53493;
    let next = book.object(&mut r, &row, 80458, 1).unwrap().unwrap();
    assert_eq!(
        next.state().unwrap()["epic_hunt_counts"]["3205"],
        json!([1])
    );
    assert!(book.object(&mut r, &next, 80458, 1).unwrap().is_none());
    let row = fixture(
        15,
        json!({"tutorial_finished":true,"accepted_quests":[3151],"completed_quests":[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150],"job":2,"level":15,"grow_type":1,"inventory":[],"wisdom_map_ready":{}}),
    );
    let finish = |r: &CharacterRecord| {
        crate::quest_complete::campaign_handin(&snapshot(r), r, 3151).unwrap()
    };
    assert!(finish(&row).is_none());
    let mut ready = row.clone();
    let mut state = row.state().unwrap();
    state["wisdom_map_ready"]["3151"] = json!(true);
    ready.state_json = state.to_string();
    let saved = finish(&ready).expect("3151 hand-in");
    assert!(
        quests::ids(&saved.state().unwrap(), "completed_quests")
            .unwrap()
            .contains(&3151)
    );
    assert!(
        !quests::accepted_ids(&saved.state().unwrap())
            .unwrap()
            .contains(&3151)
    );
    assert!(finish(&saved).is_none());
    assert_eq!(
        crate::tutorial_flags::inventory(&saved.state().unwrap(), 1798300000).len(),
        6
    );
    let r = runtime(book.layout(3229).unwrap());
    let mut row = fixture(
        33,
        json!({"accepted_quests":[3229],"completed_quests":[3228],"job":2,"level":33,"inventory":[]}),
    );
    for _ in 0..27 {
        row = book.collect(&r, &row, 400, 1, 1798300000).unwrap()
    }
    assert_eq!(
        crate::tutorial_flags::inventory(&row.state().unwrap(), 1798300000),
        vec![(177, 10164820, 25)]
    );
}

#[test]
#[ignore = "requires the pinned story pack"]
fn continued_history_at_cap() {
    use crate::story3150_archive::continued;

    let mut state = json!({
        "tutorial_finished":true,"accepted_quests":[3151],
        "completed_quests":[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150],
        "wisdom_map_ready":{},"npc_quest_ready":{},
        "story_clear_entry":60,
        "dungeon_reward_receipts":{"card:10":true,"card:20":true,"pickup:20:1":true,
            "card:30":true,"pickup:30:2":true,"card:40":true,"pickup:40:3":true,
            "card:50":true,"pickup:50:1":true,"card:60":true}
    });

    assert!(!continued(&state, 9, 86));
    state["completed_quests"]
        .as_array_mut()
        .unwrap()
        .push(json!(3151));
    state["accepted_quests"] = json!([3152]);
    assert!(continued(&state, 9, 86));
    state["dungeon_reward_receipts"]["card:70"] = json!(true);
    state["dungeon_reward_receipts"]["paid-card:70"] = json!(true);
    assert!(continued(&state, 9, 86));
    state["dungeon_reward_receipts"]["card:20"] = json!(false);
    assert!(!continued(&state, 9, 86));
}

#[test]
#[ignore = "requires private AradForge story86 index"]
fn native_entry_to_terminal_and_handin() {
    use crate::{
        entry_actor::ActorContext,
        ordinary3_entry::{Ordinary3Context, plan},
        room_loading::{RoomLoadingContext, plan_loading},
    };
    let book = configured().unwrap().unwrap();
    let now = 1798300000;
    let row = fixture(
        15,
        json!({"tutorial_finished":true,"accepted_quests":[3151],"completed_quests":[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150],"job":2,"level":15,"grow_type":1,"inventory":[],"wisdom_map_ready":{},"created":1700000000,"fatigue":156,"gold":0,"equipment":[],"skills":dof100_domain::native_initial_career::initial_career(2,1).unwrap().skills().iter().map(|s|json!([s.id,s.rank,s.slot])).collect::<Vec<_>>()}),
    );
    let town = RoomRuntime {
        town: 38,
        area: 2,
        phase: "Town".into(),
        accepted_quests: vec![3151],
        ..Default::default()
    };
    let actor = ActorContext {
        region: 1,
        channel: 1,
        adventure_name: "test",
        adventure_level: 1,
        has_room: false,
        black_diamond: false,
        skill_contract: false,
        speech_standing: 0,
        guild_id: 0,
        guild_group: 0,
    };
    let mut ctx = Ordinary3Context {
        selected: true,
        current_owner: false,
        now,
        entered_ticks: 638000000000000000,
        loopback: true,
        runtime: &town,
        actor: &actor,
    };
    let body = [232, 3, 0, 0, 0];
    assert!(!plan(&snapshot(&row), &row, &body, &ctx).unwrap().admitted);
    ctx.current_owner = true;
    let started = plan(&snapshot(&row), &row, &body, &ctx).expect("C16");
    assert!(started.admitted);
    let mut r = started.runtime;
    let mut row = started.character;
    assert_eq!(row.state().unwrap()["fatigue"], 155);
    assert!(r.campaign86 && !crate::story3151_entry::first_slice_active(&r));
    let load = RoomLoadingContext {
        current_owner: true,
        now,
        has_room: false,
        room_type: None,
        skill_contract: false,
        privilege_enabled: false,
        privilege_until: 0,
    };
    let mut terminals = 0;
    for (x, y, layer) in [
        (0, 0, 0),
        (1, 0, 0),
        (1, 1, 0),
        (2, 1, 0),
        (3, 1, 0),
        (3, 1, 1),
        (255, 255, 0),
    ] {
        if r.phase == "DungeonSelect" {
            let loaded = plan_loading(Some(&row), &r, &load).expect("C37");
            assert!(loaded.accepted);
            r = loaded.runtime;
            let mut packets = vec![];
            row = book
                .objective(&mut r, &snapshot(&row), &row, None, now, &mut packets)
                .unwrap();
            terminals += packets.iter().filter(|p| p.opcode == 31).count();
        }
        for uid in book.rooms[&r.map_id].enemies.clone() {
            let (next, packets) = book
                .command(&mut r, &snapshot(&row), &row, 39, &uid.to_le_bytes(), now)
                .expect("C39");
            terminals += packets.iter().filter(|p| p.opcode == 31).count();
            row = next;
        }
        if x == 255 {
            break;
        }
        let mut b = [0; 64];
        b[0] = x;
        b[1] = y;
        b[10] = layer;
        let (_, packets) = book
            .command(&mut r, &snapshot(&row), &row, 45, &b, now)
            .expect("C45");
        assert!(
            packets.iter().any(|p| p.opcode == 29),
            "missing room {x}/{y}/{layer}"
        );
    }
    assert_eq!(terminals, 1);
    assert!(boss(&r).unwrap());
    use crate::{
        ordinary3_combat::TrustedLootRandom,
        ordinary3_exit::{Ordinary3ExitContext, plan_after_card_attempt},
        ordinary3_settlement::{OrdinarySettlementContext, plan46},
    };
    let settlement = OrdinarySettlementContext {
        runtime: &r,
        cards: &r.cards,
        current_owner: true,
        now,
        now_ticks: ctx.entered_ticks + 120000000,
        adventure_level: 1,
        remaining_fatigue: 155,
        fatigue_limit: 156,
        boosts: Default::default(),
        opal_active: false,
        activities_master_enabled: false,
        guild_present: false,
        guild_solo: false,
        store_ok: true,
    };
    let cleared = plan46(
        &snapshot(&row),
        &row,
        &[0; 11],
        &settlement,
        &mut TrustedLootRandom,
    )
    .expect("C46");
    assert!(cleared.runtime.settlement_published && cleared.cards.round.is_some());
    let row = cleared.character;
    use crate::{
        ordinary3_cards::{CardClaimContext, plan71},
        ordinary3_settlement::{CardUiContext, plan_ui},
    };
    let ui = CardUiContext {
        phase: &cleared.runtime.phase,
        settlement_published: true,
        current_owner: true,
        now_ticks: settlement.now_ticks,
        remaining_fatigue: 155,
        free_fatigue: false,
    };
    let scroll = plan_ui(&row, &cleared.cards, 69, &[], &ui, &mut TrustedLootRandom).unwrap();
    let layout = plan_ui(&row, &scroll.cards, 70, &[], &ui, &mut TrustedLootRandom).unwrap();
    assert!(layout.cards.card_layout_ready);
    let claim = CardClaimContext {
        runtime: &cleared.runtime,
        cards: &layout.cards,
        current_owner: true,
        now,
        now_ticks: settlement.now_ticks,
        mailbox: None,
        persisted_mailbox: None,
        asset_store_ok: true,
        reserve_store_ok: true,
        mail_store_ok: true,
        confirm_store_ok: true,
    };
    let received = plan71(&snapshot(&row), &row, &[0], &claim).expect("C71");
    assert!(received.cards.free_card_claimed);
    let row = received.character;
    let replay = CardClaimContext {
        runtime: &received.runtime,
        cards: &received.cards,
        ..claim
    };
    let twice = plan71(&snapshot(&row), &row, &[1], &replay).unwrap();
    assert!(twice.asset_candidate.is_none() && twice.character == row);
    let exit = Ordinary3ExitContext {
        selected: true,
        current_owner: true,
        now,
        now_millis: now * 1000,
        runtime: &received.runtime,
        actor: &actor,
        rest_store_ok: true,
        title_store_ok: true,
        pending_clear: false,
        unclaimed_free_card: false,
    };
    let returned = plan_after_card_attempt(&snapshot(&row), &row, &[], &exit).expect("C42");
    assert_eq!(returned.runtime.phase, "Town");
    assert!(!returned.runtime.campaign86);
    let row = returned.character;
    let saved = crate::quest_complete::campaign_handin(&snapshot(&row), &row, 3151)
        .unwrap()
        .expect("C34");
    assert!(
        quests::ids(&saved.state().unwrap(), "completed_quests")
            .unwrap()
            .contains(&3151)
    );
}
