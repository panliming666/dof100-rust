//! Actual isolated schema17 first original synthetic death, not auth or raw C39.
#![cfg(unix)]
use dof100_domain::native_birth_item_ledger::BirthEquipmentPosition;
use dof100_domain::native_dgn3_starter_wear::NativeDgn3WearDraw;
use dof100_domain::native_early_story3145_run::{CombatObservation, LoadObservation};
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    native_job9_tutorial_xp::TrustedJob9TutorialDeath, native_tutorial::ordinary_tutorial,
};
use dof100_mysql_adapter::pinned_native_skill::{
    MysqlPinnedJob9CreationOutcome as C5, MysqlPinnedJob9QuestCurrentRole,
    MysqlPinnedJob9QuestOutcome as Q, MysqlPinnedJob9QuestRepository as Repo,
    MysqlPinnedJob9QuestSelection, MysqlPinnedSkillError as E, SyntheticMysqlPinnedCombatConfig,
    SyntheticSqlJob9FirstCombatHostObservation, SyntheticSqlJob9RoomHostObservation,
    SyntheticSqlJob9StoryRoomSession, SyntheticSqlJob9TutorialSession,
};
use dof100_server::{
    HostContentStageConfig, native_job9_story_room_session_plan::NativeJob9StoryRoomEffects,
};
use dof100_storage::{
    native_job9_story_run_xp_candidate::NativeJob9StoryDeathFacts,
    native_pinned_job9_first_combat_codec::{
        NativeJob9FirstCombatFacts, NativeJob9FirstCombatPhase as Phase,
    },
    native_pinned_job9_story_entry_codec::TrustedNativeJob9StoryEntrance,
    native_pinned_job9_tutorial_codec::TrustedJob9TutorialLoad,
    native_pinned_live_codec::NativePinnedLiveSelection,
    native_shared_document::NativeSharedDocumentRevision,
};
use std::{ffi::OsStr, num::NonZeroU64, path::PathBuf};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;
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
fn config(stage: Option<&str>) -> Result<SyntheticMysqlPinnedCombatConfig, E> {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("schema17 disposable marker");
    let mut marker = [0; 16];
    assert_eq!(hex.len(), 32);
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlPinnedCombatConfig::new(
        &PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("isolated password"),
        nz(1),
        marker,
        NativeRealmKey::new(nz(17001)),
        PROFILE,
        HostContentStageConfig::parse(stage.map(OsStr::new)).unwrap(),
    )
}
fn open() -> Repo {
    Repo::open_first_combat(config(None).unwrap()).unwrap()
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
const MISS: [u64; 9] = [986, 60, 50, 850, 830, 830, 830, 830, 830];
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
fn combat_host(
    session: &SyntheticSqlJob9StoryRoomSession<'_>,
) -> SyntheticSqlJob9FirstCombatHostObservation {
    SyntheticSqlJob9FirstCombatHostObservation {
        room: host(session.epoch().day, session.observation_revision(), CLOSED),
        facts: CLOSED_COMBAT,
    }
}
fn event(session: &SyntheticSqlJob9StoryRoomSession<'_>) -> CombatObservation {
    CombatObservation {
        visit: session.visit(),
        placement: 402,
        template: 1,
        original_death_confirmed: true,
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
    SyntheticSqlJob9StoryRoomSession<'a>,
) {
    let accepted = admit_ready(repo, who, role_id, tutorial_run);
    let selected = select(repo, who, &accepted);
    assert_eq!(
        repo.accept_c16(owner(who), &selected, observed(&accepted, story_run), &C16)
            .err(),
        Some(E::StageUnsupportedScope)
    );
    assert_eq!(repo.load_role(owner(who), role_id).unwrap(), accepted);
    let (paid, mut session) = repo
        .accept_c16_with_room_session(
            owner(who),
            &selected,
            observed(&accepted, story_run),
            &C16,
            CLOSED,
        )
        .unwrap();
    assert_eq!(paid.revision(), 26);
    assert_eq!(paid.entry_state().role().fatigue().remaining(), 155);
    assert_eq!(paid.live_progression().total_exp(), 1248);
    let load = LoadObservation {
        visit: session.visit(),
        original_load_confirmed: true,
    };
    let room_host = host(session.epoch().day, 0, CLOSED);
    let loaded = repo
        .observe_synthetic_story_c37(owner(who), &mut session, room_host, load)
        .unwrap();
    assert!(loaded.loaded());
    assert_eq!(session.observation_revision(), 1);
    assert_eq!(repo.load_role(owner(who), role_id).unwrap(), paid);
    (paid, session)
}
fn assert_preserved(
    old: &MysqlPinnedJob9QuestCurrentRole,
    new: &MysqlPinnedJob9QuestCurrentRole,
    world_delta: u64,
) {
    let mut account = old.account().clone();
    account.world_revision += world_delta;
    assert_eq!(new.account(), &account);
    assert_eq!(new.entry_state(), old.entry_state());
    assert_eq!(
        new.shared_document_revision(),
        old.shared_document_revision()
    );
    assert_eq!(new.stage(), old.stage());
    assert_eq!(new.stage_revision(), old.stage_revision());
    assert_eq!(new.current_skills(), old.current_skills());
    assert_eq!(new.current_skill_paid_sp(), old.current_skill_paid_sp());
    assert_eq!(new.live_gold(), old.live_gold());
    assert_eq!(new.raw_accepted_quests(), &[3145]);
    assert!(new.raw_completed_quests().is_empty());
    assert!(!new.first_combat_state().unwrap().quest_ready());
}
#[test]
#[ignore = "requires separate actual fresh schema17 socket fixture"]
fn mysql_pinned_job9_first_combat_contract() {
    let repo = open();
    let doc = repo.observe_shared_document().unwrap();
    repo.commit_shared_genesis(&doc).unwrap();
    create(&repo, 1, CJK, id(100));
    let (paid, mut session) = paid_loaded(&repo, 1, id(100), 7, 90);
    let materials = repo.observe_account_materials(owner(1)).unwrap();
    let original_event = event(&session);
    let good_host = combat_host(&session);
    let unknown = SyntheticSqlJob9FirstCombatHostObservation {
        facts: NativeJob9FirstCombatFacts {
            adventure_refresh_due: None,
            ..CLOSED_COMBAT
        },
        ..good_host
    };
    assert!(
        repo.observe_synthetic_first_story_xp(
            owner(1),
            &mut session,
            unknown,
            original_event,
            &MISS
        )
        .is_err()
    );
    let wrong_event = CombatObservation {
        placement: 403,
        ..original_event
    };
    assert!(
        repo.observe_synthetic_first_story_xp(
            owner(1),
            &mut session,
            good_host,
            wrong_event,
            &MISS
        )
        .is_err()
    );
    assert_eq!(
        repo.observe_synthetic_first_story_xp(
            owner(5),
            &mut session,
            good_host,
            original_event,
            &MISS
        )
        .err(),
        Some(E::WrongRepository)
    );
    let other = open();
    assert_eq!(
        other
            .observe_synthetic_first_story_xp(
                owner(1),
                &mut session,
                good_host,
                original_event,
                &MISS
            )
            .err(),
        Some(E::WrongRepository)
    );
    assert!(
        repo.observe_synthetic_first_story_wear(owner(1), &mut session, good_host, WEAR)
            .is_err()
    );
    assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), paid);
    assert_eq!(session.observation_revision(), 1);
    let xp = repo
        .observe_synthetic_first_story_xp(
            owner(1),
            &mut session,
            good_host,
            original_event,
            &[0; 14],
        )
        .unwrap();
    assert!(xp.changes_state());
    assert_eq!(xp.progression().unwrap().applied_character_exp, 208);
    assert_eq!(xp.staged_ground().len(), 9);
    assert_eq!(xp.staged_ground()[0].key(), 202000);
    assert_eq!(xp.current().revision(), 27);
    assert_eq!(xp.current().live_progression().total_exp(), 1456);
    assert_eq!(xp.current().live_progression().level(), 2);
    assert_eq!(xp.current().live_starter(), paid.live_starter());
    assert_eq!(
        xp.current().first_combat_state().unwrap().phase(),
        Phase::XpCommitted
    );
    assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), *xp.current());
    assert_preserved(&paid, xp.current(), 1);
    assert_eq!(session.observation_revision(), 2);
    assert_eq!(repo.observe_account_materials(owner(1)).unwrap(), materials);
    let current_host = combat_host(&session);
    assert!(
        repo.observe_synthetic_first_story_xp(
            owner(1),
            &mut session,
            good_host,
            original_event,
            &[]
        )
        .is_err()
    );
    assert!(
        repo.observe_synthetic_first_story_xp(
            owner(1),
            &mut session,
            current_host,
            original_event,
            &MISS
        )
        .is_err()
    );
    let repeat = repo
        .observe_synthetic_first_story_xp(owner(1), &mut session, current_host, original_event, &[])
        .unwrap();
    assert!(!repeat.changes_state());
    assert!(repeat.progression().is_none());
    assert!(repeat.staged_ground().is_empty());
    assert_eq!(repeat.current(), xp.current());

    let wear = repo
        .observe_synthetic_first_story_wear(owner(1), &mut session, current_host, WEAR)
        .unwrap();
    assert!(wear.changes_state());
    assert_eq!(wear.current().revision(), 28);
    assert_eq!(
        wear.current().first_combat_state().unwrap().phase(),
        Phase::WearCommitted
    );
    assert_eq!(wear.current().live_starter().scope().revision, 1);
    for (old, new) in paid
        .live_starter()
        .instances()
        .iter()
        .zip(wear.current().live_starter().instances())
    {
        let BirthEquipmentPosition::Worn(slot) = old.position else {
            panic!("closed original six");
        };
        assert_eq!(
            *new,
            dof100_domain::native_birth_item_ledger::BirthEquipmentInstance {
                current_durability: old.current_durability
                    - u16::from(matches!(slot.internal_slot(), 11 | 15)),
                ..*old
            }
        );
    }
    assert_eq!(
        wear.current().live_progression(),
        xp.current().live_progression()
    );
    assert_preserved(xp.current(), wear.current(), 1);
    assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), *wear.current());
    assert_eq!(repo.observe_account_materials(owner(1)).unwrap(), materials);
    let current_host = combat_host(&session);
    assert!(
        repo.observe_synthetic_first_story_wear(owner(1), &mut session, current_host, WEAR)
            .is_err()
    );
    let repeat = repo
        .observe_synthetic_first_story_xp(owner(1), &mut session, current_host, original_event, &[])
        .unwrap();
    assert_eq!(repeat.current(), wear.current());
    assert!(!repeat.changes_state());

    create(&repo, 5, NON_BMP, id(101));
    assert_eq!(
        repo.observe_synthetic_first_story_xp(
            owner(1),
            &mut session,
            current_host,
            original_event,
            &[]
        )
        .err(),
        Some(E::StaleRole)
    );
    let (paid5, mut session5) = paid_loaded(&repo, 5, id(101), 8, 91);
    let materials5 = repo.observe_account_materials(owner(5)).unwrap();
    let event5 = event(&session5);
    let host5 = combat_host(&session5);
    let xp5 = repo
        .observe_synthetic_first_story_xp(owner(5), &mut session5, host5, event5, &MISS)
        .unwrap();
    assert!(xp5.staged_ground().is_empty());
    assert_eq!(xp5.current().live_progression().total_exp(), 1456);
    assert_preserved(&paid5, xp5.current(), 1);
    let host5 = combat_host(&session5);
    let wear5 = repo
        .observe_synthetic_first_story_wear(owner(5), &mut session5, host5, NO_WEAR)
        .unwrap();
    assert!(!wear5.changes_state());
    assert_eq!(wear5.current(), xp5.current());
    assert_eq!(wear5.current().revision(), 27);
    assert_eq!(wear5.current().live_starter().scope().revision, 0);
    assert_eq!(
        repo.observe_account_materials(owner(5)).unwrap(),
        materials5
    );
    let host5 = combat_host(&session5);
    assert!(
        repo.observe_synthetic_first_story_wear(owner(5), &mut session5, host5, WEAR)
            .is_err()
    );

    create(&repo, 6, b"WearRollback", id(102));
    let (paid6, mut session6) = paid_loaded(&repo, 6, id(102), 9, 92);
    let materials6 = repo.observe_account_materials(owner(6)).unwrap();
    let event6 = event(&session6);
    let host6 = combat_host(&session6);
    let xp6 = repo
        .observe_synthetic_first_story_xp(owner(6), &mut session6, host6, event6, &MISS)
        .unwrap();
    assert_preserved(&paid6, xp6.current(), 1);
    assert_eq!(xp6.current().live_progression().total_exp(), 1456);
    let host6 = combat_host(&session6);
    // Actual trigger rejects realm publication after the wear role update.
    assert_eq!(
        repo.observe_synthetic_first_story_wear(owner(6), &mut session6, host6, WEAR)
            .err(),
        Some(E::Unavailable)
    );
    assert_eq!(repo.load_role(owner(6), id(102)).unwrap(), *xp6.current());
    assert_eq!(
        repo.observe_account_materials(owner(6)).unwrap(),
        materials6
    );
    assert!(
        repo.observe_synthetic_first_story_wear(owner(6), &mut session6, host6, WEAR)
            .is_err()
    );
    let repeat6 = repo
        .observe_synthetic_first_story_xp(owner(6), &mut session6, host6, event6, &[])
        .unwrap();
    assert_eq!(repeat6.current(), xp6.current());
    assert!(!repeat6.changes_state());
    create(&repo, 7, b"ExpRollback", id(103));
    let (paid7, mut session7) = paid_loaded(&repo, 7, id(103), 10, 93);
    let materials7 = repo.observe_account_materials(owner(7)).unwrap();
    let event7 = event(&session7);
    let host7 = combat_host(&session7);
    assert_eq!(
        repo.observe_synthetic_first_story_xp(owner(7), &mut session7, host7, event7, &[0; 14])
            .err(),
        Some(E::Unavailable)
    );
    // Real rollback before world commit; the private observer still has no
    // published death/ground or XP and the role remains exact paid NPQ2.
    assert_eq!(repo.load_role(owner(7), id(103)).unwrap(), paid7);
    assert_eq!(session7.observation_revision(), 1);
    assert_eq!(
        repo.observe_account_materials(owner(7)).unwrap(),
        materials7
    );
    assert!(
        repo.observe_synthetic_first_story_wear(owner(7), &mut session7, host7, WEAR)
            .is_err()
    );
    println!("MYSQL84_V17_PINNED_JOB9_FIRST_COMBAT_CONTRACT_PASS");
}
#[test]
#[ignore = "requires actual restart of schema17 same isolated database"]
fn mysql_pinned_job9_first_combat_restart() {
    let repo = open();
    for (who, role, revision, asset_revision, phase) in [
        (1, 100, 28, 1, Phase::WearCommitted),
        (5, 101, 27, 0, Phase::XpCommitted),
        (6, 102, 27, 0, Phase::XpCommitted),
    ] {
        let current = repo.load_role(owner(who), id(role)).unwrap();
        assert_eq!(current.revision(), revision);
        assert_eq!(current.live_progression().total_exp(), 1456);
        assert_eq!(current.live_starter().scope().revision, asset_revision);
        assert_eq!(current.entry_state().role().fatigue().remaining(), 155);
        assert_eq!(current.live_gold(), 0);
        assert_eq!(current.raw_accepted_quests(), &[3145]);
        let combat = current.first_combat_state().unwrap();
        assert_eq!(combat.phase(), phase);
        assert_eq!(
            combat.paid_witness().quest().live_progression().total_exp(),
            1248
        );
        for (old, new) in combat
            .paid_witness()
            .quest()
            .live_starter()
            .instances()
            .iter()
            .zip(current.live_starter().instances())
        {
            let BirthEquipmentPosition::Worn(slot) = old.position else {
                panic!("source wear");
            };
            let expected = old.current_durability
                - u16::from(who == 1 && matches!(slot.internal_slot(), 11 | 15));
            assert_eq!(new.current_durability, expected);
        }
        assert_eq!(
            repo.observe_account_materials(owner(who))
                .unwrap()
                .scope()
                .revision,
            0
        );
        let list = repo.observe_trusted_creation_list(owner(who)).unwrap();
        assert_eq!(
            repo.observe_quest_selection(owner(who), &list, 0, selection(&current))
                .err(),
            Some(E::StageUnsupportedScope)
        );
    }
    let paid = repo.load_role(owner(7), id(103)).unwrap();
    assert_eq!(paid.revision(), 26);
    assert_eq!(paid.live_progression().total_exp(), 1248);
    assert!(paid.first_combat_state().is_none());
    assert!(paid.story_entry_state().is_some());
    assert_eq!(paid.entry_state().role().fatigue().remaining(), 155);
    let list = repo.observe_trusted_creation_list(owner(7)).unwrap();
    assert_eq!(
        repo.observe_quest_selection(owner(7), &list, 0, selection(&paid))
            .err(),
        Some(E::StageUnsupportedScope)
    );
    println!("MYSQL84_V17_PINNED_JOB9_FIRST_COMBAT_RESTART_PASS");
}
