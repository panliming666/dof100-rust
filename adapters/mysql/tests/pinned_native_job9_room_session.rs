//! Actual isolated schema15 first original C16, not game/network authentication.
#![cfg(unix)]
use dof100_domain::native_early_story3145_run::{LoadObservation, MoveObservation};
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    native_job9_tutorial_xp::TrustedJob9TutorialDeath, native_tutorial::ordinary_tutorial,
};
use dof100_mysql_adapter::pinned_native_skill::{
    MysqlPinnedJob9CreationOutcome as C5, MysqlPinnedJob9QuestCurrentRole,
    MysqlPinnedJob9QuestOutcome as Q, MysqlPinnedJob9QuestRepository as Repo,
    MysqlPinnedJob9QuestSelection, MysqlPinnedSkillError as E, SyntheticMysqlPinnedMaterialConfig,
    SyntheticSqlJob9RoomHostObservation, SyntheticSqlJob9TutorialSession,
};
use dof100_server::{
    HostContentStageConfig,
    native_job9_story_room_session_plan::{
        NativeJob9StoryRoomEffects, NativeJob9StoryRoomPlanError,
    },
};
use dof100_storage::{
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
fn config(stage: Option<&str>) -> Result<SyntheticMysqlPinnedMaterialConfig, E> {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("schema15 disposable marker");
    let mut marker = [0; 16];
    assert_eq!(hex.len(), 32);
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlPinnedMaterialConfig::new(
        &PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("isolated password"),
        nz(1),
        marker,
        NativeRealmKey::new(nz(15001)),
        PROFILE,
        HostContentStageConfig::parse(stage.map(OsStr::new)).unwrap(),
    )
}
fn open() -> Repo {
    Repo::open_materials(config(None).unwrap()).unwrap()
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
fn move_body(x: u8, y: u8) -> [u8; 64] {
    let mut b = [0; 64];
    b[0] = x;
    b[1] = y;
    b
}
#[test]
#[ignore = "requires separate fresh isolated schema15 actual paid-room fixture"]
fn mysql_pinned_job9_room_session_contract() {
    let repo = open();
    let doc = repo.observe_shared_document().unwrap();
    repo.commit_shared_genesis(&doc).unwrap();
    create(&repo, 1, CJK, id(100));
    let accepted = admit_ready(&repo, 1, id(100), 7);
    assert_eq!(
        (accepted.revision(), accepted.account().world_revision),
        (25, 126)
    );
    let selected = select(&repo, 1, &accepted);
    let mats = repo.observe_account_materials(owner(1)).unwrap();
    let mut old_padded = [0; 25];
    old_padded[..5].copy_from_slice(&[16, 0, 3, 0, 0]);
    let mut unknown_tail = C16;
    unknown_tail[24] = 1;
    for wrong in [
        &[16, 0, 3, 0, 0][..],
        &old_padded,
        &C16[..24],
        &unknown_tail,
    ] {
        assert_eq!(
            repo.accept_c16_with_room_session(
                owner(1),
                &selected,
                observed(&accepted, 90),
                wrong,
                CLOSED,
            )
            .err(),
            Some(E::Job9StoryEntryCodec(
                dof100_storage::native_pinned_job9_story_entry_codec::NativePinnedJob9StoryEntryError::WrongRequest
            ))
        );
        assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), accepted);
        assert_eq!(repo.observe_account_materials(owner(1)).unwrap(), mats);
    }
    let effect_unknown = NativeJob9StoryRoomEffects {
        auto_repair_contract_active: None,
        ..CLOSED
    };
    assert_eq!(
        repo.accept_c16_with_room_session(
            owner(1),
            &selected,
            observed(&accepted, 90),
            &C16,
            effect_unknown
        )
        .err(),
        Some(E::Job9StoryRoomPlan(
            NativeJob9StoryRoomPlanError::UnsupportedOrUnknownSideEffects
        ))
    );
    assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), accepted);
    assert_eq!(repo.observe_account_materials(owner(1)).unwrap(), mats);
    let (paid, mut session) = repo
        .accept_c16_with_room_session(owner(1), &selected, observed(&accepted, 90), &C16, CLOSED)
        .unwrap();
    assert_eq!((paid.revision(), paid.account().world_revision), (26, 127));
    assert_eq!(paid.entry_state().role().fatigue().remaining(), 155);
    assert_eq!(session.materials(), &mats);
    assert_eq!(session.epoch().world_revision, 127);
    assert_eq!(
        session.epoch().material_revision,
        Some(mats.scope().revision)
    );
    assert_eq!(session.visit().map, 76121);
    assert!(!session.loaded());
    assert_eq!(session.observation_revision(), 0);
    let day = session.epoch().day;
    let first = LoadObservation {
        visit: session.visit(),
        original_load_confirmed: true,
    };
    assert_eq!(
        repo.observe_synthetic_story_c37(
            owner(1),
            &mut session,
            host(
                dof100_domain::FatigueDay::from_ordinal(day.ordinal() + 1),
                0,
                CLOSED
            ),
            first
        )
        .err(),
        Some(E::StaleRole)
    );
    let move_first = MoveObservation {
        from: session.visit(),
        to_map: 76122,
        original_move_confirmed: true,
    };
    assert!(
        repo.observe_synthetic_story_c45(
            owner(1),
            &mut session,
            host(day, 0, CLOSED),
            &move_body(1, 1),
            move_first
        )
        .is_err()
    );
    assert_eq!(
        repo.observe_synthetic_story_c37(owner(5), &mut session, host(day, 0, CLOSED), first)
            .err(),
        Some(E::WrongRepository)
    );
    let separate = open();
    assert_eq!(
        separate
            .observe_synthetic_story_c37(owner(1), &mut session, host(day, 0, CLOSED), first)
            .err(),
        Some(E::WrongRepository)
    );
    let no_proof = NativeJob9StoryRoomEffects {
        activity_side_effects_possible: None,
        ..CLOSED
    };
    assert_eq!(
        repo.observe_synthetic_story_c37(owner(1), &mut session, host(day, 0, no_proof), first)
            .err(),
        Some(E::Job9StoryRoomPlan(
            NativeJob9StoryRoomPlanError::UnsupportedOrUnknownSideEffects
        ))
    );
    assert_eq!(session.observation_revision(), 0);
    let ready = repo
        .observe_synthetic_story_c37(owner(1), &mut session, host(day, 0, CLOSED), first)
        .unwrap();
    assert!(ready.changes_observation());
    assert!(ready.loaded());
    assert_eq!(ready.observation_revision(), 1);
    let replay = repo
        .observe_synthetic_story_c37(owner(1), &mut session, host(day, 1, CLOSED), first)
        .unwrap();
    assert!(!replay.changes_observation());
    assert_eq!(
        repo.observe_synthetic_story_c37(owner(1), &mut session, host(day, 0, CLOSED), first)
            .err(),
        Some(E::Job9StoryRoomPlan(
            NativeJob9StoryRoomPlanError::StaleVisit
        ))
    );
    assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), paid);
    assert!(
        repo.observe_synthetic_story_c45(
            owner(1),
            &mut session,
            host(day, 1, CLOSED),
            &move_body(2, 1),
            move_first
        )
        .is_err()
    );
    let next = repo
        .observe_synthetic_story_c45(
            owner(1),
            &mut session,
            host(day, 1, CLOSED),
            &move_body(1, 1),
            move_first,
        )
        .unwrap();
    assert_eq!(next.visit().map, 76122);
    assert!(!next.loaded());
    assert_eq!(next.observation_revision(), 2);
    assert!(
        repo.observe_synthetic_story_c37(owner(1), &mut session, host(day, 2, CLOSED), first)
            .is_err()
    );
    let second = LoadObservation {
        visit: session.visit(),
        original_load_confirmed: true,
    };
    let ready2 = repo
        .observe_synthetic_story_c37(owner(1), &mut session, host(day, 2, CLOSED), second)
        .unwrap();
    assert_eq!(ready2.observation_revision(), 3);
    assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), paid);
    assert_eq!(repo.observe_account_materials(owner(1)).unwrap(), mats);
    // A genuine independent owner creation changes world version. The old
    // session may not refresh/reissue itself from a newly read paid row.
    create(&repo, 5, NON_BMP, id(101));
    assert_eq!(
        repo.observe_synthetic_story_c37(owner(1), &mut session, host(day, 3, CLOSED), second)
            .err(),
        Some(E::StaleRole)
    );
    assert_eq!(session.observation_revision(), 3);
    let live = repo.load_role(owner(1), id(100)).unwrap();
    assert_eq!(live.account().world_revision, 128);
    assert_eq!(live.revision(), paid.revision());
    assert_eq!(live.entry_state(), paid.entry_state());
    assert_eq!(live.story_entry_state(), paid.story_entry_state());
    assert_eq!(repo.observe_account_materials(owner(1)).unwrap(), mats);
    let list = repo.observe_trusted_creation_list(owner(1)).unwrap();
    assert_eq!(
        repo.observe_quest_selection(owner(1), &list, 0, selection(&live))
            .err(),
        Some(E::StageUnsupportedScope)
    );
    println!("MYSQL84_V15_PINNED_JOB9_ROOM_SESSION_CONTRACT_PASS");
}
#[test]
#[ignore = "requires actual MySQL stop/start of same fresh schema15 room session fixture"]
fn mysql_pinned_job9_room_session_restart() {
    let repo = open();
    let paid = repo.load_role(owner(1), id(100)).unwrap();
    assert_eq!((paid.revision(), paid.account().world_revision), (26, 128));
    assert_eq!(paid.entry_state().role_revision(), 1);
    assert_eq!(paid.entry_state().role().fatigue().remaining(), 155);
    assert_eq!(paid.story_entry_state().unwrap().run(), nz(90));
    assert_eq!(paid.live_progression().total_exp(), 1248);
    assert_eq!(
        repo.observe_account_materials(owner(1))
            .unwrap()
            .scope()
            .revision,
        0
    );
    assert_eq!(
        repo.observe_account_materials(owner(1))
            .unwrap()
            .rows()
            .len(),
        12
    );
    let list = repo.observe_trusted_creation_list(owner(1)).unwrap();
    assert_eq!(
        repo.observe_quest_selection(owner(1), &list, 0, selection(&paid))
            .err(),
        Some(E::StageUnsupportedScope)
    );
    assert_eq!(
        repo.load_role(owner(5), id(100)).err(),
        Some(E::RoleNotFound)
    );
    assert_eq!(repo.load_role(owner(5), id(101)).unwrap().revision(), 0);
    println!("MYSQL84_V15_PINNED_JOB9_ROOM_SESSION_RESTART_PASS");
}
