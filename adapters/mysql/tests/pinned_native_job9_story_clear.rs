//! Actual isolated schema20 ordinary same-entry C46 after the complete first traversal.
#![cfg(unix)]
use dof100_domain::native_dgn3_ground_roll::NativeDgn3GroundFacts;
use dof100_domain::native_dgn3_starter_wear::NativeDgn3WearDraw;
use dof100_domain::native_early_story3145::{DUNGEON, MAZE, QUEST, route};
use dof100_domain::native_early_story3145_run::{
    CombatObservation, LoadObservation, MoveObservation,
};
use dof100_domain::native_early_story3145_terminal::{RoleVersion, TerminalObservation};
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    native_job9_tutorial_xp::TrustedJob9TutorialDeath, native_tutorial::ordinary_tutorial,
};
use dof100_mysql_adapter::pinned_native_skill::{
    MysqlPinnedJob9CreationOutcome as C5, MysqlPinnedJob9FullCombatCurrentRole,
    MysqlPinnedJob9QuestCurrentRole, MysqlPinnedJob9QuestOutcome as Q,
    MysqlPinnedJob9QuestRepository as Repo, MysqlPinnedJob9QuestSelection,
    MysqlPinnedSkillError as E, MysqlPinnedStoryClearObservation,
    SyntheticMysqlPinnedStoryClearConfig, SyntheticSqlJob9FirstCombatHostObservation,
    SyntheticSqlJob9FullCombatSession, SyntheticSqlJob9RoomHostObservation,
    SyntheticSqlJob9TutorialSession,
};
use dof100_server::{
    HostContentStageConfig, native_job9_story_room_session_plan::NativeJob9StoryRoomEffects,
};
use dof100_storage::{
    native_job9_story_run_xp_candidate::NativeJob9StoryDeathFacts,
    native_pinned_job9_first_combat_codec::NativeJob9FirstCombatFacts,
    native_pinned_job9_story_entry_codec::TrustedNativeJob9StoryEntrance,
    native_pinned_job9_tutorial_codec::TrustedJob9TutorialLoad,
    native_pinned_live_codec::NativePinnedLiveSelection,
    native_shared_document::NativeSharedDocumentRevision,
};
use std::{ffi::OsStr, num::NonZeroU64, path::PathBuf};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1798197431;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn config(stage: Option<&str>) -> Result<SyntheticMysqlPinnedStoryClearConfig, E> {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("schema20 disposable marker");
    let mut marker = [0; 16];
    assert_eq!(hex.len(), 32);
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlPinnedStoryClearConfig::new(
        &PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("isolated password"),
        nz(1),
        marker,
        NativeRealmKey::new(nz(20001)),
        PROFILE,
        HostContentStageConfig::parse(stage.map(OsStr::new)).unwrap(),
    )
}
fn open() -> Repo {
    Repo::open_story_clear(config(None).unwrap()).unwrap()
}
fn body(name: &[u8]) -> Vec<u8> {
    let mut b = vec![9];
    b.extend((name.len() as u32).to_le_bytes());
    b.extend(name);
    b.extend([0, 0, 255, 0]);
    b.extend(1u32.to_le_bytes());
    b
}
fn c31(quest: u16) -> [u8; 4] {
    let [lo, hi] = quest.to_le_bytes();
    [31, 0, lo, hi]
}
fn selection(role: &MysqlPinnedJob9QuestCurrentRole) -> NativePinnedLiveSelection {
    NativePinnedLiveSelection {
        realm: role.identity().realm,
        owner: role.identity().owner,
        character: role.identity().id,
        expected_role_revision: role.revision(),
    }
}
fn select<'a>(
    repo: &'a Repo,
    who: u64,
    role: &MysqlPinnedJob9QuestCurrentRole,
) -> MysqlPinnedJob9QuestSelection<'a> {
    let h = repo.observe_trusted_creation_list(owner(who)).unwrap();
    repo.observe_quest_selection(owner(who), &h, 0, selection(role))
        .unwrap()
}
fn create(repo: &Repo, who: u64, name: &[u8], expected: CharacterId) {
    let host = repo.observe_trusted_creation_list(owner(who)).unwrap();
    let C5::Committed(done) = repo.create(owner(who), &host, &body(name), NOW).unwrap() else {
        panic!("actual C5");
    };
    assert_eq!(done.current().role().identity().id, expected);
    assert_eq!(done.current().role().identity().name.raw(), name);
    assert_eq!(done.current().role().revision(), 0);
}
fn finish(repo: &Repo, who: u64, run: u64) -> SyntheticSqlJob9TutorialSession<'_> {
    let host = repo.observe_trusted_creation_list(owner(who)).unwrap();
    let selected = repo
        .observe_tutorial_selection(owner(who), &host, 0)
        .unwrap();
    let (mut session, start) = repo
        .start_synthetic_tutorial(owner(who), &selected, nz(run))
        .unwrap();
    assert_eq!(start.current().role().revision(), 1);
    for room in ordinary_tutorial(9).unwrap().rooms {
        let loaded = TrustedJob9TutorialLoad {
            scope: session.scope(),
            expected_revision: session.local_revision(),
            map: room.map,
            x: room.x,
            y: room.y,
        };
        assert!(
            repo.observe_synthetic_loaded(&mut session, loaded)
                .unwrap()
                .changes_state()
        );
        for &actor in room.enemies {
            let death = TrustedJob9TutorialDeath {
                scope: session.scope(),
                expected_revision: session.local_revision(),
                map: room.map,
                actor,
            };
            let r = repo.observe_synthetic_death(&mut session, death).unwrap();
            assert_eq!(r.progression().unwrap().applied_character_exp, 78);
        }
    }
    assert_eq!(
        repo.observe_c475_after_complete(&session)
            .unwrap()
            .applied_character_exp,
        0
    );
    session
}
fn assert_baseline(role: &MysqlPinnedJob9QuestCurrentRole) {
    assert_eq!(
        (
            role.live_progression().level(),
            role.live_progression().total_exp()
        ),
        (2, 1248)
    );
    assert_eq!(role.live_progression().natural_points().sp, 30);
    assert_eq!(role.live_gold(), 0);
    assert_eq!(role.current_skills().len(), 22);
    assert_eq!(role.current_skill_paid_sp(), 0);
    assert_eq!(role.live_starter().scope().revision, 0);
    assert!(role.raw_completed_quests().is_empty());
    assert_eq!(role.entry_state().role_revision(), 0);
    assert_eq!(role.entry_state().role().fatigue().remaining(), 156);
    assert_eq!(role.entry_state().account_revision(), 0);
    assert!(role.entry_state().account().tutorial_flags().is_empty());
    assert_eq!(
        role.shared_document_revision(),
        NativeSharedDocumentRevision::Present(nz(1))
    );
}
fn admit_ready(
    repo: &Repo,
    who: u64,
    role_id: CharacterId,
    run: u64,
) -> MysqlPinnedJob9QuestCurrentRole {
    let _ = finish(repo, who, run);
    let terminal = repo.load_role(owner(who), role_id).unwrap();
    assert_baseline(&terminal);
    let h = select(repo, who, &terminal);
    let Q::Committed(r) = repo.accept_c31(owner(who), &h, &c31(3145)).unwrap() else {
        panic!("actual C31")
    };
    r.current().clone()
}
fn observed(role: &MysqlPinnedJob9QuestCurrentRole, run: u64) -> TrustedNativeJob9StoryEntrance {
    TrustedNativeJob9StoryEntrance {
        selection: selection(role),
        day: role.entry_state().role().fatigue().day().unwrap(),
        run: nz(run),
        town: 38,
        area: 2,
        party_size: 1,
    }
}
const C16: [u8; 25] = [
    3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];
const CLOSED: NativeJob9StoryRoomEffects = NativeJob9StoryRoomEffects {
    selected_current_owner: Some(true),
    ordinary_story: Some(true),
    player_dead: Some(false),
    settlement_started: Some(false),
    settlement_published: Some(false),
    broken_equipment: Some(false),
    auto_repair_contract_active: Some(false),
    elite_deployment_active: Some(false),
    team_buff_active: Some(false),
    privilege_buff_active: Some(false),
    special_room_active: Some(false),
    pending_story_object: Some(false),
    activity_side_effects_possible: Some(false),
    adventure_refresh_due: Some(false),
    festival_refresh_due: Some(false),
    pending_account_callback: Some(false),
};
fn host(
    day: dof100_domain::FatigueDay,
    revision: u64,
    effects: NativeJob9StoryRoomEffects,
) -> SyntheticSqlJob9RoomHostObservation {
    SyntheticSqlJob9RoomHostObservation {
        trusted_day: day,
        expected_observation_revision: revision,
        effects,
    }
}
const CLOSED_COMBAT: NativeJob9FirstCombatFacts = NativeJob9FirstCombatFacts {
    death: NativeJob9StoryDeathFacts {
        opal_active: Some(false),
        growth_contract_active: Some(false),
        settlement_started: Some(false),
        settlement_published: Some(false),
    },
    activity_side_effects_possible: Some(false),
    adventure_refresh_due: Some(false),
    festival_refresh_due: Some(false),
    pending_account_callback: Some(false),
    pet_or_other_quest_side_effects_possible: Some(false),
    repair_contract_active: Some(false),
    broken_equipment: Some(false),
    special_run_active: Some(false),
};

const WEAR: NativeDgn3WearDraw = NativeDgn3WearDraw {
    weapon: 0,
    armor: 0,
    armor_part: Some(15),
};
const NO_WEAR: NativeDgn3WearDraw = NativeDgn3WearDraw {
    weapon: 1,
    armor: 1,
    armor_part: None,
};

fn host_for(
    session: &SyntheticSqlJob9FullCombatSession<'_>,
    day: dof100_domain::FatigueDay,
) -> SyntheticSqlJob9FirstCombatHostObservation {
    SyntheticSqlJob9FirstCombatHostObservation {
        room: host(day, session.observation_revision(), CLOSED),
        facts: CLOSED_COMBAT,
    }
}
fn ground(entry: dof100_domain::native_story::StoryEntry, level: u8) -> NativeDgn3GroundFacts {
    NativeDgn3GroundFacts {
        entry: Some(entry),
        job: Some(9),
        raw_grow: Some(0),
        character_level: Some(level),
        difficulty: Some(0),
        party_members: Some(1),
        world_rate_percent: Some(100),
        equipment_rate_percent: Some(100),
        first_death_observed: Some(true),
        ordinary_story_drop_enabled: Some(true),
        settlement_started: Some(false),
        settlement_published: Some(false),
        activity_drops_active: Some(false),
        mod_drops_active: Some(false),
        special_run_active: Some(false),
        opal_active: Some(false),
        growth_contract_active: Some(false),
    }
}
fn paid_loaded<'a>(
    repo: &'a Repo,
    who: u64,
    role_id: CharacterId,
    tutorial_run: u64,
    story_run: u64,
) -> (
    MysqlPinnedJob9QuestCurrentRole,
    SyntheticSqlJob9FullCombatSession<'a>,
) {
    let accepted = admit_ready(repo, who, role_id, tutorial_run);
    let selected = select(repo, who, &accepted);
    assert_eq!(
        repo.accept_c16(owner(who), &selected, observed(&accepted, story_run), &C16)
            .err(),
        Some(E::StageUnsupportedScope)
    );
    assert_eq!(
        repo.accept_c16_with_room_session(
            owner(who),
            &selected,
            observed(&accepted, story_run),
            &C16,
            CLOSED
        )
        .err(),
        Some(E::StageUnsupportedScope)
    );
    assert_eq!(repo.load_role(owner(who), role_id).unwrap(), accepted);
    let (paid, mut session) = repo
        .accept_c16_with_full_combat(
            owner(who),
            &selected,
            observed(&accepted, story_run),
            &C16,
            CLOSED,
        )
        .unwrap();
    assert_eq!(paid.revision(), 26);
    let day = paid.entry_state().role().fatigue().day().unwrap();
    let load = LoadObservation {
        visit: session.visit(),
        original_load_confirmed: true,
    };
    let h = host_for(&session, day).room;
    assert!(
        repo.observe_full_story_load(owner(who), &mut session, h, load)
            .unwrap()
    );
    assert_eq!(repo.load_role(owner(who), role_id).unwrap(), paid);
    (paid, session)
}
fn full(
    repo: &Repo,
    who: u64,
    paid: &MysqlPinnedJob9QuestCurrentRole,
    session: &mut SyntheticSqlJob9FullCombatSession<'_>,
    positive_wear: bool,
    done: bool,
) -> MysqlPinnedJob9FullCombatCurrentRole {
    let day = paid.entry_state().role().fatigue().day().unwrap();
    let materials = repo.observe_account_materials(owner(who)).unwrap();
    let expected = [
        1456, 1664, 1872, 2080, 2266, 2452, 2638, 2824, 3010, 3196, 3382, 3568, 3754, 3940, 4126,
        4312, 4498, 4684, 4870, 5056, 5242, 5428, 5614, 5800, 5986, 6232, 6418, 6604,
    ];
    let mut i = 0;
    let mut latest = None;
    let mut level = 2;
    let mut world = paid.account().world_revision;
    for (n, room) in route(QUEST, DUNGEON, MAZE).unwrap().iter().enumerate() {
        if n > 0 {
            let movement = MoveObservation {
                from: session.visit(),
                to_map: room.map,
                original_move_confirmed: true,
            };
            let mut body = [0u8; 64];
            body[0] = room.x;
            body[1] = room.y;
            let h = host_for(session, day).room;
            repo.observe_full_story_move(owner(who), session, h, &body, movement)
                .unwrap();
            let load = LoadObservation {
                visit: session.visit(),
                original_load_confirmed: true,
            };
            let h = host_for(session, day).room;
            assert!(
                repo.observe_full_story_load(owner(who), session, h, load)
                    .unwrap()
            );
        }
        for (j, actor) in room.actors.iter().filter(|a| a.hostile).enumerate() {
            let event = CombatObservation {
                visit: session.visit(),
                placement: actor.placement,
                template: actor.template,
                original_death_confirmed: true,
            };
            let h = host_for(session, day);
            let mut samples = vec![9999; 9];
            if actor.boss {
                samples.push(999999);
            }
            if who == 1 && i == 0 {
                samples[3] = 0;
            }
            let r = repo
                .observe_full_story_death(
                    owner(who),
                    session,
                    h,
                    event,
                    Some(ground(event.visit.entry, level)),
                    &samples,
                )
                .unwrap();
            world += 1;
            level = r.payload().live_progression().level();
            assert_eq!(r.payload().live_progression().total_exp(), expected[i]);
            assert_eq!(r.account().world_revision, world);
            assert_eq!(r.entry_state(), paid.entry_state());
            assert_eq!(r.payload().live_assets().gold(), 0);
            assert!(r.payload().live_assets().stacks().is_empty());
            assert_eq!(r.payload().observed_ground().len(), usize::from(who == 1));
            assert_eq!(r.payload().raw_accepted_quests(), &[3145]);
            assert!(!r.payload().quest_ready());
            let replay_host = host_for(session, day);
            assert_eq!(
                repo.observe_full_story_death(owner(who), session, replay_host, event, None, &[])
                    .unwrap(),
                r
            );
            assert!(
                repo.observe_full_story_death(owner(who), session, h, event, None, &[])
                    .is_err()
            );
            latest = Some(r);
            if j == 0 {
                let h = host_for(session, day);
                let positive = positive_wear && n == 0;
                assert_eq!(
                    repo.observe_full_story_wear(
                        owner(who),
                        session,
                        h,
                        event,
                        if positive { WEAR } else { NO_WEAR }
                    )
                    .unwrap(),
                    positive
                );
                if positive {
                    world += 1;
                    latest = Some(
                        repo.load_full_combat_role(owner(who), paid.identity().id)
                            .unwrap(),
                    );
                }
            }
            i += 1;
        }
    }
    assert_eq!(i, 28);
    let before = latest.unwrap();
    let payload = before.payload();
    assert_eq!(payload.live_progression().total_exp(), 6604);
    let observed = TerminalObservation {
        visit: session.visit(),
        role: RoleVersion {
            owner: paid.identity().owner,
            character: paid.identity().id,
            revision: payload.revision(),
        },
        original_end_confirmed: true,
        settlement_started: false,
        settlement_published: false,
        entered: payload.paid_witness().run(),
        last_story_clear_entry: None,
    };
    let h = host_for(session, day).room;
    let result = repo.observe_full_story_ready(owner(who), session, h, observed);
    if done {
        let actual = result.unwrap();
        assert!(actual.payload().quest_ready());
        assert_eq!(actual.account().world_revision, world + 1);
        assert_eq!(
            actual.payload().live_assets().gear(),
            payload.live_assets().gear()
        );
        assert!(
            repo.observe_full_story_ready(owner(who), session, h, observed)
                .is_err()
        );
        assert_eq!(
            repo.load_full_combat_role(owner(who), paid.identity().id)
                .unwrap(),
            actual
        );
        assert_eq!(
            repo.observe_account_materials(owner(who)).unwrap(),
            materials
        );
        actual
    } else {
        assert!(result.is_err());
        assert_eq!(
            repo.load_full_combat_role(owner(who), paid.identity().id)
                .unwrap(),
            before
        );
        assert_eq!(
            repo.observe_account_materials(owner(who)).unwrap(),
            materials
        );
        before
    }
}

use dof100_domain::native_dgn3_xp::{NativeDgn3ClearXpFacts, NativeDgn3RoleXpFacts};
use dof100_storage::native_pinned_job9_story_clear_codec::{
    ObservedOrdinaryClearEffects, ObservedOrdinaryFrozenRound, ObservedOrdinaryStoryClear,
};
fn observed_clear(
    ready: &MysqlPinnedJob9FullCombatCurrentRole,
    session: &SyntheticSqlJob9FullCombatSession<'_>,
    free: u32,
    paid: u32,
    gold: u32,
) -> ObservedOrdinaryStoryClear {
    let p = ready.payload();
    let visit = session.visit();
    let role = RoleVersion {
        owner: p.identity().owner,
        character: p.identity().id,
        revision: p.revision(),
    };
    let entered = p.paid_witness().run();
    ObservedOrdinaryStoryClear {
        terminal: TerminalObservation {
            visit,
            role,
            original_end_confirmed: true,
            settlement_started: true,
            settlement_published: false,
            entered,
            last_story_clear_entry: None,
        },
        facts: NativeDgn3ClearXpFacts {
            role: NativeDgn3RoleXpFacts {
                entry: Some(visit.entry),
                job: Some(9),
                raw_grow: Some(0),
                progression: Some(p.live_progression()),
                difficulty: Some(0),
                opal_active: Some(false),
            },
            settlement_started: Some(true),
            settlement_published: Some(false),
            story_end_confirmed: Some(true),
            adventure_level: Some(1),
            reward_grade: Some(true),
            black_diamond: Some(false),
            summer_clear_elixir: Some(false),
            assault_potion_active: Some(false),
            joann_bonus: Some(false),
        },
        effects: ObservedOrdinaryClearEffects {
            complete_account_unchanged_candidate: Some(true),
            quest_title_or_pet_side_effects_possible: Some(false),
            activity_or_recommended_side_effects_possible: Some(false),
            adventure_refresh_due: Some(false),
        },
        round: ObservedOrdinaryFrozenRound {
            entry: visit.entry,
            entered_utc_ticks: entered,
            role,
            pre_level: 5,
            observed_free_item: free,
            observed_paid_item: paid,
            observed_gold: gold,
            frozen_round_confirmed: Some(true),
            ordinary_solo_confirmed: Some(true),
            inactive_mod_rules: Some(true),
            ordinary_paid_card_enabled: Some(true),
        },
    }
}
fn from_hex(s: &str) -> Vec<u8> {
    s.trim()
        .as_bytes()
        .chunks_exact(2)
        .map(|p| u8::from_str_radix(std::str::from_utf8(p).unwrap(), 16).unwrap())
        .collect()
}
const ACCOUNT1: &str = include_str!("fixture_pinned_job9_adventure_v20_owner1.hex");
#[test]
#[ignore = "requires separate actual schema20 disposable socket fixture"]
fn mysql_pinned_job9_story_clear_contract() {
    let repo = open();
    let doc = repo.observe_shared_document().unwrap();
    repo.commit_shared_genesis(&doc).unwrap();
    create(&repo, 1, CJK, id(100));
    let (paid, mut session) = paid_loaded(&repo, 1, id(100), 7, 639_337_942_332_072_449);
    let day = paid.entry_state().role().fatigue().day().unwrap();
    let ready = full(&repo, 1, &paid, &mut session, true, true);
    assert_eq!(ready.payload().revision(), 56);
    let materials = repo.observe_account_materials(owner(1)).unwrap();
    let first_clear = observed_clear(&ready, &session, 400290164, 400150177, 975);
    let h = host_for(&session, day).room;
    let mut bad = first_clear;
    bad.effects.activity_or_recommended_side_effects_possible = None;
    assert!(
        repo.observe_full_story_clear(owner(1), &mut session, h, Some(bad))
            .is_err()
    );
    bad = first_clear;
    bad.round.observed_free_item = 100270550;
    assert!(
        repo.observe_full_story_clear(owner(1), &mut session, h, Some(bad))
            .is_err()
    );
    bad = first_clear;
    bad.facts.adventure_level = Some(2);
    assert!(
        repo.observe_full_story_clear(owner(1), &mut session, h, Some(bad))
            .is_err()
    );
    assert_eq!(
        repo.load_full_combat_role(owner(1), id(100)).unwrap(),
        ready
    );
    let MysqlPinnedStoryClearObservation::Committed(receipt) = repo
        .observe_full_story_clear(owner(1), &mut session, h, Some(first_clear))
        .unwrap()
    else {
        panic!("actual clear result");
    };
    let actual = receipt.current;
    assert_eq!(actual.payload().revision(), 57);
    assert_eq!(actual.payload().live_progression().total_exp(), 7972);
    assert_eq!(actual.payload().live_progression().natural_points().sp, 120);
    assert_eq!(
        actual.payload().live_assets().gear(),
        ready.payload().live_assets().gear()
    );
    assert_eq!(actual.payload().live_assets().scope().asset_revision, 1);
    assert_eq!(actual.payload().live_assets().gold(), 0);
    assert_eq!(actual.payload().pending_free_card().gold, 975);
    assert_eq!(actual.payload().pending_free_card().item, 400290164);
    assert_eq!(
        actual.payload().story_clear_entry().get(),
        639_337_942_332_072_449
    );
    assert!(actual.payload().quest_ready());
    assert_eq!(actual.payload().raw_accepted_quests(), &[3145]);
    assert_eq!(
        actual.roster_account().world_revision,
        ready.account().world_revision + 1
    );
    assert_eq!(actual.account().canonical_bytes(), &from_hex(ACCOUNT1));
    assert_eq!(receipt.before_progress.progress().experience, 1981);
    assert_eq!(receipt.after_progress.progress().experience, 2391);
    assert_eq!(receipt.observed_frozen_round, first_clear.round);
    assert_eq!(actual.entry_state(), ready.entry_state());
    assert_eq!(repo.observe_account_materials(owner(1)).unwrap(), materials);
    let replay_host = host_for(&session, day).room;
    assert!(matches!(
        repo.observe_full_story_clear(owner(1), &mut session, replay_host, None)
            .unwrap(),
        MysqlPinnedStoryClearObservation::ReplayNoNewResult
    ));
    assert!(
        repo.observe_full_story_clear(owner(1), &mut session, replay_host, Some(first_clear))
            .is_err()
    );
    assert_eq!(
        repo.load_story_clear_role(owner(1), id(100)).unwrap(),
        actual
    );
    create(&repo, 5, NON_BMP, id(101));
    let (paid5, mut s5) = paid_loaded(&repo, 5, id(101), 8, 639_337_942_332_072_450);
    let ready5 = full(&repo, 5, &paid5, &mut s5, false, true);
    assert_eq!(ready5.payload().revision(), 55);
    let day5 = paid5.entry_state().role().fatigue().day().unwrap();
    let h5 = host_for(&s5, day5).room;
    let o5 = observed_clear(&ready5, &s5, 27800, 35903, 1038);
    let materials5 = repo.observe_account_materials(owner(5)).unwrap();
    assert!(
        repo.observe_full_story_clear(owner(5), &mut s5, h5, Some(o5))
            .is_err()
    );
    let mut changed = o5;
    changed.round.observed_free_item = 17201;
    assert_eq!(
        repo.observe_full_story_clear(owner(5), &mut s5, h5, Some(changed))
            .err(),
        Some(E::StaleRole)
    );
    assert_eq!(
        repo.load_full_combat_role(owner(5), id(101)).unwrap(),
        ready5
    );
    assert_eq!(
        repo.observe_account_materials(owner(5)).unwrap(),
        materials5
    );
    // A provisioned synthetic account with no observed account pair does
    // not gain one through a read or debit; no actual role/entry change.
    create(&repo, 7, b"NoAdv7", id(102));
    let a7 = admit_ready(&repo, 7, id(102), 9);
    let h7 = select(&repo, 7, &a7);
    assert!(
        repo.accept_c16_with_full_combat(
            owner(7),
            &h7,
            observed(&a7, 639_337_942_332_072_451),
            &C16,
            CLOSED
        )
        .is_err()
    );
    assert_eq!(repo.load_role(owner(7), id(102)).unwrap(), a7);
    println!("MYSQL84_V20_PINNED_JOB9_STORY_CLEAR_CONTRACT_PASS");
}
#[test]
#[ignore = "requires actual schema20 contract then server restart"]
fn mysql_pinned_job9_story_clear_restart() {
    let repo = open();
    let clear = repo.load_story_clear_role(owner(1), id(100)).unwrap();
    assert_eq!(clear.payload().revision(), 57);
    assert_eq!(
        clear.payload().story_clear_entry().get(),
        639_337_942_332_072_449
    );
    assert_eq!(clear.payload().pending_free_card().item, 400290164);
    assert_eq!(clear.payload().pending_free_card().gold, 975);
    assert_eq!(clear.payload().live_progression().total_exp(), 7972);
    assert_eq!(clear.account().canonical_bytes(), &from_hex(ACCOUNT1));
    // Reopened role does not restore any paid/live round or session.
    let ready = repo.load_full_combat_role(owner(5), id(101)).unwrap();
    assert_eq!(ready.payload().revision(), 55);
    assert_eq!(ready.payload().live_progression().total_exp(), 6604);
    assert!(ready.payload().quest_ready());
    assert!(repo.load_story_clear_role(owner(5), id(101)).is_err());
    let absent = repo.load_role(owner(7), id(102)).unwrap();
    assert_eq!(absent.revision(), 25);
    assert_eq!(absent.entry_state().role().fatigue().remaining(), 156);
    println!("MYSQL84_V20_PINNED_JOB9_STORY_CLEAR_RESTART_PASS");
}
