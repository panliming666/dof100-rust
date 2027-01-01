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
fn gunner_six_early_layouts_toby_and_terminal() {
    use crate::{
        entry_actor::ActorContext,
        ordinary3_entry::{Ordinary3Context, plan},
        room_loading::{RoomLoadingContext, plan_loading},
    };
    let book = configured().unwrap().unwrap();
    let now = 1798300000;
    // Only the earlier quests are supplied. Earn the current objective
    // through C37/C39 and move along every real dungeon edge with C45.
    let prior = [3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875, 3149, 3150];
    for (quest, count, queued) in [
        (3145, 0, false),
        (3146, 2, true),
        (3146, 2, false),
        (3147, 5, false),
        (3148, 6, false),
        (3149, 8, false),
        (3150, 9, false),
    ] {
        let layout = book.layout(quest).unwrap();
        let level = book.nodes[&quest].level;
        let mut active = vec![quest];
        NativeQuestCatalog::pinned()
            .unwrap()
            .append_accept_steps(&mut active, &prior[..count].iter().copied().collect());
        let row = fixture(
            level,
            json!({"tutorial_finished":true,"accepted_quests":active,"completed_quests":&prior[..count],"job":2,"level":level,"exp":dof100_domain::native_level_progression::experience_for_level(level).unwrap(),"grow_type":1,"inventory":[],"wisdom_map_ready":{},"created":1700000000,"fatigue":156,"gold":0,"equipment":[],"skills":dof100_domain::native_initial_career::initial_career(2,1).unwrap().skills().iter().map(|s|json!([s.id,s.rank,s.slot])).collect::<Vec<_>>()}),
        );
        let town = RoomRuntime {
            town: 38,
            area: 2,
            phase: "Town".into(),
            accepted_quests: active,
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
        let mut body = layout.dungeon.to_le_bytes().to_vec();
        body.push(0);
        assert!(requested(&row, &town, layout.dungeon).unwrap());
        let mut special = row.clone();
        special.job = 9;
        assert!(!requested(&special, &town, layout.dungeon).unwrap());
        assert!(!plan(&snapshot(&row), &row, &body, &ctx).unwrap().admitted);
        ctx.current_owner = true;
        let mut wrong = town.clone();
        wrong.area = 0;
        let rejected = plan(
            &snapshot(&row),
            &row,
            &body,
            &Ordinary3Context {
                runtime: &wrong,
                ..ctx
            },
        )
        .unwrap();
        assert!(!rejected.admitted && rejected.character == row);
        if quest == 3146 {
            let mut stale = town.clone();
            stale.accepted_quests = vec![3146];
            let denied = plan(
                &snapshot(&row),
                &row,
                &body,
                &Ordinary3Context {
                    runtime: &stale,
                    ..ctx
                },
            )
            .unwrap();
            assert!(!denied.admitted && denied.character == row);
        }
        let started = plan(&snapshot(&row), &row, &body, &ctx).expect("C16");
        assert!(started.admitted, "quest {quest}");
        let mut r = started.runtime;
        let mut row = started.character;
        assert_eq!(row.state().unwrap()["fatigue"], 155);
        assert!(r.campaign86 && r.siroco_chain_quest == quest);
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

        let mut object = [0; 70];
        object[..4].copy_from_slice(&13099u32.to_le_bytes());
        object[4..6].fill(255);
        object[37] = 1;
        for (i, cell) in layout.rooms.iter().enumerate() {
            assert_eq!(r.map_id, cell.id);
            if cell.id == 76131 && queued {
                let (unchanged, packets) = book
                    .command(&mut r, &snapshot(&row), &row, 39, &object, now)
                    .unwrap();
                assert_eq!(unchanged, row);
                assert!(packets.is_empty() && r.pending_story_object.is_some());
            }
            let loaded = plan_loading(Some(&row), &r, &load).unwrap();
            assert!(loaded.accepted);
            r = loaded.runtime;
            let mut packets = vec![];
            row = book
                .objective(&mut r, &snapshot(&row), &row, None, now, &mut packets)
                .unwrap();
            terminals += packets.iter().filter(|p| p.opcode == 31).count();
            if cell.id == 76131 {
                let mut b = [0; 64];
                b[1] = 1;
                assert!(book.advance(&mut r, &b).is_none());
                if queued {
                    let resumed = crate::ordinary3_object::resume(
                        &snapshot(&row),
                        &row,
                        &crate::ordinary3_object::Ordinary3ObjectContext {
                            selected: true,
                            current_owner: true,
                            now,
                            siroco_chain_quest: quest,
                            store_ok: true,
                            runtime: &r,
                        },
                    )
                    .unwrap();
                    row = resumed.character;
                    r = resumed.runtime;
                } else {
                    row = book
                        .command(&mut r, &snapshot(&row), &row, 39, &object, now)
                        .unwrap()
                        .0;
                }
                assert_eq!(r.accepted_quests, [3146, 3054]);
                let (duplicate, _) = book
                    .command(&mut r, &snapshot(&row), &row, 39, &object, now)
                    .unwrap();
                assert_eq!(duplicate, row);
            }
            for uid in &book.rooms[&cell.id].enemies {
                let (updated, packets) = book
                    .command(&mut r, &snapshot(&row), &row, 39, &uid.to_le_bytes(), now)
                    .unwrap();
                assert!(packets.iter().any(|p| p.opcode == 38), "C39 {quest} {uid}");
                row = updated;
                terminals += packets.iter().filter(|p| p.opcode == 31).count();
            }
            if let Some(next) = layout.rooms.get(i + 1) {
                assert!(!r.settlement_started);
                let mut b = [0; 64];
                b[0] = next.x;
                b[1] = next.y;
                let (_, packets) = book
                    .command(&mut r, &snapshot(&row), &row, 45, &b, now)
                    .unwrap();
                assert!(packets.iter().any(|p| p.opcode == 29), "C45 {quest} {i}");
            }
        }
        assert_eq!(terminals, 1, "N31 {quest}");
        assert!(boss(&r).unwrap());
        assert!(crate::ordinary3_combat::combat_supported(&snapshot(&row), &row, &r).unwrap());
        if quest == 3146 {
            let completed = quests::ids(&row.state().unwrap(), "completed_quests").unwrap();
            assert!(completed.contains(&3157) && completed.contains(&3054));
            hand_in_before_exit(row, r, &actor, queued);
        } else {
            assert_eq!(
                row.state().unwrap()["wisdom_map_ready"][quest.to_string()],
                true
            );
        }
    }
}

// Toby's parent can be handed in while Delilah and the end-of-dungeon UI
// are still visible. The client may send C34 on either side of C46.
fn hand_in_before_exit(
    mut row: CharacterRecord,
    mut r: RoomRuntime,
    actor: &crate::entry_actor::ActorContext<'_>,
    early: bool,
) {
    use crate::{
        ordinary3_cards::{CardClaimContext, plan71, plan72},
        ordinary3_combat::{TrustedLootRandom, combat_supported},
        ordinary3_exit::{Ordinary3ExitContext, plan_after_card_attempt},
        ordinary3_settlement::{CardUiContext, OrdinarySettlementContext, plan_ui, plan46},
    };
    let now = 1798300000;
    let now_ticks = r.dungeon_entered_at_ticks + 120000000;
    let deliver = |row: &mut CharacterRecord, r: &mut RoomRuntime| {
        *row = crate::quest_complete::campaign_handin_at(&snapshot(row), row, 3146, "Dungeon")
            .unwrap()
            .expect("C34 in boss room");
        r.adopt_quest_handin(3146, row).unwrap();
        assert!(!r.accepted_quests.contains(&3146));
        assert!(combat_supported(&snapshot(row), row, r).unwrap());
        let mut stale = r.clone();
        stale.dungeon_entered_at_ticks += 1;
        assert!(!combat_supported(&snapshot(row), row, &stale).unwrap());
        stale = r.clone();
        stale.campaign_handin = None;
        assert!(!combat_supported(&snapshot(row), row, &stale).unwrap());
        let mut other = row.clone();
        other.id += 1;
        assert!(!combat_supported(&snapshot(&other), &other, r).unwrap());
        assert!(
            crate::quest_complete::campaign_handin_at(&snapshot(row), row, 3146, "Dungeon")
                .unwrap()
                .is_none()
        );
    };
    if early {
        deliver(&mut row, &mut r);
    }
    let settlement = OrdinarySettlementContext {
        runtime: &r,
        cards: &r.cards,
        current_owner: true,
        now,
        now_ticks,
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
    if early {
        // C42/C72 without a preceding C46, including failed save and retry.
        crate::ordinary3_card_dispatch::assert_story_exit_cards(&snapshot(&row), &row, &settlement);
        return;
    }
    let mut rng = TrustedLootRandom;
    let cleared = plan46(&snapshot(&row), &row, &[0; 11], &settlement, &mut rng).unwrap();
    row = cleared.character;
    r = cleared.runtime;
    assert!(r.settlement_published);
    deliver(&mut row, &mut r);
    let ui = CardUiContext {
        phase: &r.phase,
        settlement_published: r.settlement_published,
        current_owner: true,
        now_ticks,
        remaining_fatigue: 155,
        free_fatigue: false,
    };
    let scroll = plan_ui(&row, &r.cards, 69, &[], &ui, &mut rng).unwrap();
    let layout = plan_ui(&row, &scroll.cards, 70, &[], &ui, &mut rng).unwrap();
    let claim = CardClaimContext {
        runtime: &r,
        cards: &layout.cards,
        current_owner: true,
        now,
        now_ticks,
        mailbox: None,
        persisted_mailbox: None,
        asset_store_ok: true,
        reserve_store_ok: true,
        mail_store_ok: true,
        confirm_store_ok: true,
    };
    let free = plan71(&snapshot(&row), &row, &[0], &claim).expect("C71");
    assert!(free.cards.free_card_claimed);
    let choice = CardClaimContext {
        runtime: &free.runtime,
        cards: &free.cards,
        ..claim
    };
    let leave = plan72(
        &snapshot(&free.character),
        &free.character,
        &[1, 2],
        &choice,
        &mut rng,
    )
    .expect("C72");
    assert!(leave.town_exit_requested && !leave.attempted);
    assert!(
        leave
            .grant
            .packets
            .iter()
            .any(|p| p.class == 1 && p.opcode == 72 && p.body == [1, 1, 2])
    );
    let exit = Ordinary3ExitContext {
        selected: true,
        current_owner: true,
        now,
        now_millis: now * 1000,
        runtime: &leave.grant.runtime,
        actor,
        rest_store_ok: true,
        title_store_ok: true,
        pending_clear: false,
        unclaimed_free_card: false,
    };
    let town = plan_after_card_attempt(&snapshot(&free.character), &free.character, &[], &exit)
        .expect("C42");
    assert_eq!(town.runtime.phase, "Town");
    assert!(town.runtime.campaign_handin.is_none());
    assert!(
        quests::ids(&town.character.state().unwrap(), "completed_quests")
            .unwrap()
            .contains(&3146)
    );
}
