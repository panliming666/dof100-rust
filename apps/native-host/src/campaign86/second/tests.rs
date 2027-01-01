use super::*;
use crate::{
    campaign86::tests::{accept, fixture, snapshot},
    entry_actor::ActorContext,
    ordinary3_entry::{Ordinary3Context, plan},
    room_loading::{RoomLoadingContext, plan_loading},
};
use serde_json::json;
const NOW: i64 = 1798300000;

fn trainee(job: u8, branch: u8) -> CharacterRecord {
    let mut row = fixture(
        75,
        json!({
          "job":job,"grow_type":16+branch,"level":75,"tutorial_finished":true,"created":1700000000,
          "completed_quests":[3616,3622,3378],"accepted_quests":[],"wisdom_map_ready":{},"fatigue":156,
          "gold":0,"equipment":[],"skills":[],"inventory":[[121,3051,10],[122,3052,40]]
        }),
    );
    row.job = job;
    row
}
fn fight(book: &Campaign, row: CharacterRecord, id: u32, d: u32) -> CharacterRecord {
    let trial = d == 5100;
    let town = RoomRuntime {
        town: if trial { 12 } else { 11 },
        area: if trial { 0 } else { 2 },
        phase: "Town".into(),
        accepted_quests: vec![id],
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
    let ctx = Ordinary3Context {
        selected: true,
        current_owner: true,
        now: NOW,
        entered_ticks: 638000000000000000,
        loopback: true,
        runtime: &town,
        actor: &actor,
    };
    let body = [d as u8, (d >> 8) as u8, 0, 0, 2];
    let started = plan(&snapshot(&row), &row, &body, &ctx).unwrap();
    assert!(started.admitted, "C16 {d} {id}");
    if !trial {
        for n in [372, 373] {
            assert!(started.packets.iter().any(|p| p.opcode == n));
        }
        assert_eq!(started.character.state().unwrap()["fatigue"], 156);
    }
    let mut row = started.character;
    let mut r = started.runtime;
    let load = RoomLoadingContext {
        current_owner: true,
        now: NOW,
        has_room: false,
        room_type: None,
        skill_contract: false,
        privilege_enabled: false,
        privilege_until: 0,
    };
    for x in 0..4u8 {
        if trial && x > 0 {
            let mut move_to = [0; 64];
            move_to[0] = x;
            let (_, p) = book
                .command(&mut r, &snapshot(&row), &row, 45, &move_to, NOW)
                .unwrap();
            assert!(p.iter().any(|p| p.opcode == 29), "C45 {id} {x}");
        }
        if x == 0 || trial {
            let loaded = plan_loading(Some(&row), &r, &load).unwrap();
            assert!(loaded.accepted, "C37 {d} {x}");
            r = loaded.runtime;
            row = book
                .objective(&mut r, &snapshot(&row), &row, None, NOW, &mut vec![])
                .unwrap();
            if trial && x == 0 {
                continue;
            }
        }
        let kill = |r: &mut RoomRuntime, row: &CharacterRecord, uid: u32| {
            book.command(r, &snapshot(row), row, 39, &uid.to_le_bytes(), NOW)
                .unwrap()
        };
        if !trial && x == 0 {
            assert!(kill(&mut r, &row, 404).1.is_empty());
        }
        let uid = 401 + u32::from(x);
        let (next, p) = kill(&mut r, &row, uid);
        assert!(p.iter().any(|p| p.opcode == 38), "C39 {id} {uid}");
        row = next;
        if !trial {
            assert!(kill(&mut r, &row, uid).1.is_empty());
            assert_eq!(p.iter().any(|p| p.opcode == 374), x == 3);
        }
    }
    assert!(r.settlement_started);
    if trial {
        assert!(r.op31_sent);
        let cleared = crate::ordinary3_settlement::plan46(
            &snapshot(&row),
            &row,
            &[0; 11],
            &crate::ordinary3_settlement::OrdinarySettlementContext {
                runtime: &r,
                cards: &r.cards,
                current_owner: true,
                now: NOW,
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
            },
            &mut crate::ordinary3_combat::TrustedLootRandom,
        )
        .unwrap();
        assert!(
            cleared.runtime.settlement_published
                && cleared.cards.free_card_claimed
                && cleared.cards.round.is_none()
        );
        assert!(
            cleared
                .packets
                .iter()
                .any(|p| p.opcode == 35 && p.body.len() == 261)
        );
        row = cleared.character;
        r = cleared.runtime;
    } else {
        for (op, body) in [(449, vec![]), (450, vec![0, 0]), (450, vec![1, 1])] {
            let (same, packets) = book
                .command(&mut r, &snapshot(&row), &row, op, &body, NOW)
                .unwrap();
            assert_eq!(same, row);
            assert_eq!(packets[0].body[0], 1);
        }
    }
    let exit = crate::ordinary3_exit::Ordinary3ExitContext {
        selected: true,
        current_owner: true,
        now: NOW,
        now_millis: NOW * 1000,
        runtime: &r,
        actor: &actor,
        rest_store_ok: true,
        title_store_ok: true,
        pending_clear: false,
        unclaimed_free_card: false,
    };
    let town =
        crate::ordinary3_exit::plan_after_card_attempt(&snapshot(&row), &row, &[], &exit).unwrap();
    assert_eq!(town.runtime.phase, "Town");
    assert!(!town.runtime.campaign86);
    town.character
}

#[test]
#[ignore = "requires private AradForge story86 index"]
fn each_class_takes_its_own_first_awakening_then_opens_second() {
    let book = configured().unwrap().unwrap();
    for (job, branch, route) in branches() {
        let mut row = fixture(
            50,
            json!({"job":job,"level":50,"grow_type":branch,"tutorial_finished":true,"accepted_quests":[],"completed_quests":[3356],"inventory":[]}),
        );
        row.job = job;
        let mut candidates = book
            .nodes
            .keys()
            .copied()
            .filter(|&id| quests::northmyre(id) && book.layout(id).is_some())
            .filter_map(|id| accept(&row, id).map(|r| (id, r)));
        let (id, mut active) = candidates
            .next()
            .unwrap_or_else(|| panic!("first awakening {job}/{branch}"));
        assert!(candidates.next().is_none(), "ambiguous {job}/{branch} {id}");
        if single_awakening() {
            let saved = pay(&active, id, 1);
            assert!(accept(&saved, 3427).is_some());
            continue;
        }
        let layout = book.layout(id).unwrap();
        let mut room = crate::campaign86::tests::runtime(layout);
        room.map_id = layout.target;
        room.room = layout
            .rooms
            .iter()
            .position(|c| c.id == room.map_id)
            .unwrap() as i32;
        for &uid in &book.rooms[&room.map_id].enemies {
            active = book.record(&mut room, &active, Some(uid)).unwrap().unwrap();
        }
        if !room.settlement_started {
            active = book.record(&mut room, &active, None).unwrap().unwrap();
        }
        assert!(boss(&room).unwrap());
        let saved = crate::quest_complete::campaign_handin(&snapshot(&active), &active, id)
            .unwrap()
            .unwrap();
        assert_eq!(
            crate::completion_projection::grow(&saved).unwrap(),
            0x10 | branch
        );
        assert!(accept(&saved, 3427).is_some());
        assert!(accept(&saved, route[0]).is_none());
        let high = crate::premium_reconcile::grant_growth_experience(
            &saved,
            dof100_domain::native_level_progression::experience_for_level(75).unwrap(),
            75,
        )
        .unwrap();
        assert!(
            accept(&high, route[0]).is_some(),
            "second awakening {job}/{branch} {id}"
        );
    }
}

#[test]
fn rank_and_tp_budget_follow_second_awaken_and_refund() {
    use crate::{
        skill_training::plan,
        skills::{NativeTpCatalog, skill19_body},
    };
    let mut first = fixture(
        85,
        json!({"job":0,"level":85,"grow_type":17,"completed_quests":[3368],
        "tutorial_finished":true,"skills":[],"sp_spent":0}),
    );
    first.job = 0;
    let edit = |row: &CharacterRecord, id, refund| {
        plan(row, &[0, 1, id, 0, refund, 1, 0], false)
            .unwrap()
            .map(|p| p.next)
    };
    assert!(edit(&first, 245, 0).is_none());
    let awake = crate::premium_reconcile::grant_awakening_stage(&first, 0x21).unwrap();
    assert!(
        crate::skills::learned_skills(&awake)
            .unwrap()
            .iter()
            .any(|s| (s.0, s.1) == (239, 1))
    );
    let panel = |row: &CharacterRecord| {
        skill19_body(row, NativeTpCatalog::pinned().unwrap(), false).unwrap()
    };
    let learned = edit(&awake, 245, 0).expect("85 skill");
    assert_eq!(learned.state().unwrap()["sp_spent"], 200);
    let tp = edit(&learned, 161, 0).expect("first TP rank");
    assert_eq!(tp.state().unwrap()["sp_spent"], 200);
    assert_ne!(panel(&tp), panel(&learned));
    let mut capped = tp.clone();
    let mut state = capped.state().unwrap();
    state["gm_tp"] = json!(-35);
    capped.state_json = state.to_string();
    assert!(edit(&capped, 161, 0).is_none());
    let refund = edit(&tp, 161, 1).expect("refund TP");
    assert_eq!(panel(&refund), panel(&learned));
    let refund = edit(&refund, 245, 1).expect("refund SP");
    assert_eq!(refund.state().unwrap()["sp_spent"], 0);
    assert_eq!(panel(&refund), panel(&awake));
    assert!(edit(&refund, 239, 1).is_none());
}

#[test]
#[ignore = "requires private AradForge story86 index"]
fn all_second_awakenings_from_first_stage() {
    let book = configured().unwrap().unwrap();
    assert_eq!(branches().count(), 63);
    for (job, branch, route) in branches() {
        let mut row = trainee(job, branch);
        if single_awakening() {
            let id = route[5];
            for &prior in &route[..5] {
                assert!(accept(&row, prior).is_none(), "old C31 {prior}");
            }
            let active =
                accept(&row, id).unwrap_or_else(|| panic!("second accept {job}/{branch}/{id}"));
            let saved = pay(&active, id, 2);
            assert_eq!(
                crate::tutorial_flags::inventory(&row.state().unwrap(), NOW),
                crate::tutorial_flags::inventory(&saved.state().unwrap(), NOW)
            );
            continue;
        }
        for (step, &id) in route.iter().enumerate() {
            row = accept(&row, id).unwrap_or_else(|| panic!("C31 {job}/{branch}/{id}"));
            assert!(book.current_second_step(&row, id).unwrap());
            if step == 0 {
                let town = RoomRuntime {
                    town: 11,
                    area: 0,
                    phase: "Town".into(),
                    accepted_quests: vec![id],
                    ..Default::default()
                };
                row = crate::quest_arrival::plan_story_arrival(
                    &snapshot(&row),
                    &row,
                    &town,
                    &[33, 0, id as u8, (id >> 8) as u8, 0, 0],
                    NOW,
                )
                .unwrap()
                .unwrap();
            } else if let Some(d) = match step {
                2 => Some(123),
                4 => Some(124),
                5 => Some(5100),
                _ => None,
            } {
                assert!(
                    crate::quest_complete::campaign_handin(&snapshot(&row), &row, id)
                        .unwrap()
                        .is_none()
                );
                row = fight(book, row, id, d);
            }
            let next = crate::quest_complete::campaign_handin(&snapshot(&row), &row, id)
                .unwrap()
                .unwrap_or_else(|| panic!("C34 {job}/{branch}/{id}"));
            if step == 5 {
                let p = crate::quest_complete::packets(&row, &snapshot(&next), &next, id, 123, NOW)
                    .unwrap();
                assert!(p.iter().any(|p| p.opcode == 19));
                assert_eq!(
                    crate::completion_projection::grow(&next).unwrap(),
                    0x20 | branch
                );
            }
            row = next;
        }
        let bag = crate::tutorial_flags::inventory(&row.state().unwrap(), NOW);
        for m in [3329, 3323] {
            assert!(bag.iter().any(|&(_, i, n)| i == m && n == 1));
        }
        assert!(!bag.iter().any(|&(_, i, _)| matches!(i, 3051 | 3052)));
    }
}

pub(in crate::campaign86) fn pay(row: &CharacterRecord, id: u32, stage: u8) -> CharacterRecord {
    let mut s = snapshot(row);
    let key = &row.account_id;
    for amount in [99, 100] {
        s.globals["AccountFixedMaterials"][key]["Counts"][4] = json!(amount);
        let selected = crate::selection_switch::source_selected_runtime(&s, row).unwrap();
        let room = RoomRuntime {
            phase: "Town".into(),
            accepted_quests: vec![id],
            ..Default::default()
        };
        let ack =
            crate::quest_arrival::collection_progress_response(&s, &selected, &room, true, id, NOW)
                .unwrap();
        assert_eq!(ack.len(), 7, "progress {id} {ack:?}");
        assert_eq!(ack[3], u8::from(amount < 100));
        if amount == 99 {
            assert!(
                crate::quest_complete::campaign_handin(&s, row, id)
                    .unwrap()
                    .is_none()
            );
        }
    }
    let saved = crate::quest_complete::campaign_handin(&s, row, id)
        .unwrap()
        .unwrap_or_else(|| panic!("single handin {id}"));
    assert_eq!(
        crate::completion_projection::grow(&saved).unwrap() >> 4,
        stage
    );
    s.globals = crate::quest_shared_cube::updated_globals(&s, key, id)
        .unwrap()
        .unwrap();
    assert_eq!(s.globals["AccountFixedMaterials"][key]["Counts"][4], 0);
    s.characters[0] = saved.clone();
    assert!(
        crate::quest_complete::packets(row, &s, &saved, id, 123, NOW)
            .unwrap()
            .iter()
            .any(|p| p.opcode == 19)
    );
    s.globals["AccountFixedMaterials"][key]["Counts"][4] = json!(100);
    assert!(
        crate::quest_complete::campaign_handin(&s, &saved, id)
            .unwrap()
            .is_none()
    );
    let mut with_ticket = row.clone();
    let mut state = row.state().unwrap();
    let item = 498000006 + i64::from(stage);
    state["inventory"] = json!([[65, item, 1]]);
    with_ticket.state_json = state.to_string();
    let grant = crate::awakening_ticket::plan(&with_ticket, 65, item, NOW)
        .unwrap()
        .unwrap();
    assert_eq!(grant.route, [id]);
    assert_eq!(grant.newly_completed, 1);
    let ticket = grant.character;
    assert!(
        !quests::accepted_ids(&ticket.state().unwrap())
            .unwrap()
            .contains(&id)
    );
    assert_eq!(
        crate::completion_projection::grow(&ticket).unwrap(),
        crate::completion_projection::grow(&saved).unwrap()
    );
    if quests::northmyre(id) {
        assert!(accept(&ticket, 3427).is_some());
    }
    s.characters[0] = ticket.clone();
    assert!(
        crate::quest_complete::campaign_handin(&s, &ticket, id)
            .unwrap()
            .is_none()
    );
    saved
}

#[test]
#[ignore = "requires private AradForge story86 index"]
fn starter_awakening_without_accepted_quests() {
    use crate::awakening_ticket::{plan, rule};
    const FIRST: i64 = 498000007;
    const SECOND: i64 = 498000008;
    for id in [FIRST, SECOND] {
        assert_eq!(rule(id).unwrap().is_some(), single_awakening());
    }
    if !single_awakening() {
        return;
    }
    for (job, branch, route) in branches() {
        let mut row = fixture(
            50,
            json!({"job":job,"level":50,"grow_type":branch,"tutorial_finished":true,"accepted_quests":[],"completed_quests":[],"inventory":[[65,FIRST,1],[66,SECOND,1]]}),
        );
        row.job = job;
        let mut bad = row.clone();
        bad.level = 49;
        assert!(plan(&bad, 65, FIRST, NOW).unwrap().is_none());
        assert!(plan(&row, 66, SECOND, NOW).unwrap().is_none());
        let first = plan(&row, 65, FIRST, NOW)
            .unwrap()
            .unwrap_or_else(|| panic!("first {job}/{branch}"));
        assert_eq!(first.rule.item, FIRST);
        assert_eq!(first.route.len(), 1);
        let side = first.route[0];
        assert!(accept(&row, side).is_none());
        let mut later = row.clone();
        let mut after_story = later.state().unwrap();
        after_story["completed_quests"] = json!([3427]);
        later.state_json = after_story.to_string();
        let active = accept(&later, side).unwrap_or_else(|| panic!("side {job}/{branch}/{side}"));
        pay(&active, side, 1);
        assert_eq!(first.remaining, 0);
        assert!(plan(&first.character, 65, FIRST, NOW).unwrap().is_none());
        assert!(plan(&first.character, 66, SECOND, NOW).unwrap().is_none());
        let mut high = first.character;
        let mut state = high.state().unwrap();
        assert_eq!(state["inventory"], json!([[66, SECOND, 1]]));
        high.level = 75;
        state["level"] = json!(75);
        high.state_json = state.to_string();
        let second = plan(&high, 66, SECOND, NOW).unwrap().unwrap();
        assert_eq!(second.rule.item, SECOND);
        assert_eq!(second.route, [route[5]]);
        assert_eq!(
            crate::completion_projection::grow(&second.character).unwrap(),
            32 + branch
        );
        assert_eq!(second.character.state().unwrap()["inventory"], json!([]));
        assert!(plan(&second.character, 66, SECOND, NOW).unwrap().is_none());
    }
}
