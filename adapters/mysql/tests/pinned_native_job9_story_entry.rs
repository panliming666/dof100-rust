//! Actual isolated schema14 first original C16, not game/network authentication.
#![cfg(unix)]
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    native_job9_tutorial_xp::TrustedJob9TutorialDeath, native_tutorial::ordinary_tutorial,
};
use dof100_mysql_adapter::pinned_native_skill::{
    MysqlPinnedJob9CreationOutcome as C5, MysqlPinnedJob9QuestCurrentRole,
    MysqlPinnedJob9QuestOutcome as Q, MysqlPinnedJob9QuestRepository as Repo,
    MysqlPinnedJob9QuestSelection, MysqlPinnedSkillError as E,
    SyntheticMysqlPinnedStoryEntryConfig, SyntheticSqlJob9TutorialSession,
};
use dof100_server::HostContentStageConfig;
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
fn config(stage: Option<&str>) -> Result<SyntheticMysqlPinnedStoryEntryConfig, E> {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("schema14 disposable marker");
    let mut marker = [0; 16];
    assert_eq!(hex.len(), 32);
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlPinnedStoryEntryConfig::new(
        &PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("isolated password"),
        nz(1),
        marker,
        NativeRealmKey::new(nz(14001)),
        PROFILE,
        HostContentStageConfig::parse(stage.map(OsStr::new)).unwrap(),
    )
}
fn open() -> Repo {
    Repo::open_story_entry(config(None).unwrap()).unwrap()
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
    let (outcome, parts) = repo
        .accept_c31_for_complete_preparation(owner(who), &h, &c31(3145))
        .unwrap();
    let Q::Committed(r) = outcome else {
        panic!("actual C31")
    };
    let continuation = parts.unwrap();
    let parts = continuation.parts();
    assert_eq!(
        parts.kind(),
        dof100_server::native_early_c31_parts::EarlyC31PartKind::IncompleteFirstAcceptance
    );
    assert_eq!(
        parts
            .parts()
            .iter()
            .map(|f| (f.key().class, f.key().opcode))
            .collect::<Vec<_>>(),
        [(1, 31), (0, 345), (0, 561)]
    );
    assert_eq!(parts.parts()[0].body(), &[1, 0x49, 0x0c, 1, 0, 0, 0, 0]);
    assert_eq!(parts.parts()[1].body(), &[0; 20]);
    assert_eq!(
        parts.parts()[2].body(),
        &[1, 0, 0, 0, 0x49, 0x0c, 1, 0, 0, 0]
    );
    let current = r.current();
    // Independently supplied fixture oracle facts, not global quest
    // availability or a verified player selection.
    let scope = dof100_domain::native_posttutorial_rewards::TownRewardScope {
        realm: current.identity().realm,
        owner: current.identity().owner,
        character: current.identity().id,
        role_revision: current.revision(),
        selection_generation: nz(1),
    };
    let full = continuation
        .complete_first(
            scope,
            dof100_server::native_completed_quest342::EffectiveCompletionSnapshot {
                scope,
                complete: true,
                current_player: true,
                effective_completed: &[],
                faction_answers: &[],
            },
            dof100_server::native_early_c31_parts::ObservedFirstC31Availability {
                scope,
                current_player: true,
                complete_original_availability: true,
                current_level: 2,
                available_ids: Some(&[3145]),
            },
        )
        .unwrap();
    assert_eq!(
        full.kind(),
        dof100_server::native_early_c31_parts::EarlyC31PartKind::CompleteFirstAcceptance
    );
    assert_eq!(full.parts()[..3], parts.parts()[..]);
    assert_eq!(
        (
            full.parts()[3].key().opcode,
            full.parts()[3].compressed(),
            full.parts()[3].body().len()
        ),
        (342, true, 55)
    );
    assert_eq!(
        full.parts()[4].body(),
        &[
            0x09, 0, 0, 0, 0x08, 0x15, 0x10, 0x02, 0x18, 0x02, 0x20, 0xc9, 0x18
        ]
    );
    assert_eq!(repo.load_role(owner(who), role_id).unwrap(), *current);
    current.clone()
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
#[test]
#[ignore = "requires isolated schema14 original C16 fixture"]
fn mysql_pinned_job9_story_entry_contract() {
    assert_eq!(config(Some("86")).err(), Some(E::StageUnsupportedScope));
    let repo = open();
    let genesis = repo.observe_shared_document().unwrap();
    repo.commit_shared_genesis(&genesis).unwrap();
    create(&repo, 1, CJK, id(100));
    create(&repo, 5, NON_BMP, id(101));
    let accepted = admit_ready(&repo, 1, id(100), 7);
    assert_eq!(
        (accepted.revision(), accepted.account().world_revision),
        (25, 127)
    );
    let selected = select(&repo, 1, &accepted);
    let proof = observed(&accepted, 90);
    let second = open();
    let competing = select(&second, 1, &accepted);
    assert_eq!(
        repo.accept_c16(owner(5), &selected, proof, &C16).err(),
        Some(E::WrongRepository)
    );
    for bad in [
        TrustedNativeJob9StoryEntrance { area: 0, ..proof },
        TrustedNativeJob9StoryEntrance {
            party_size: 2,
            ..proof
        },
        TrustedNativeJob9StoryEntrance {
            day: dof100_domain::FatigueDay::from_ordinal(proof.day.ordinal() + 1),
            ..proof
        },
    ] {
        assert!(repo.accept_c16(owner(1), &selected, bad, &C16).is_err());
    }
    let mut old_padded = [0; 25];
    old_padded[..5].copy_from_slice(&[16, 0, 3, 0, 0]);
    let mut wrong_dungeon = C16;
    wrong_dungeon[2] = 1;
    let mut wrong_difficulty = C16;
    wrong_difficulty[4] = 1;
    let mut unknown_tail = C16;
    unknown_tail[24] = 1;
    let extra_tail = [C16.as_slice(), &[0]].concat();
    for wrong in [
        &[16, 0, 3, 0, 0][..],
        &old_padded,
        &C16[..5],
        &C16[..24],
        &wrong_dungeon,
        &wrong_difficulty,
        &unknown_tail,
        &extra_tail,
    ] {
        assert_eq!(
            repo.accept_c16(owner(1), &selected, proof, wrong).err(),
            Some(E::Job9StoryEntryCodec(
                dof100_storage::native_pinned_job9_story_entry_codec::NativePinnedJob9StoryEntryError::WrongRequest
            ))
        );
        assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), accepted);
    }
    assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), accepted);
    let paid = repo.accept_c16(owner(1), &selected, proof, &C16).unwrap();
    assert_eq!((paid.revision(), paid.account().world_revision), (26, 128));
    assert_eq!(paid.entry_state().role_revision(), 1);
    assert_eq!(paid.entry_state().role().fatigue().remaining(), 155);
    assert_eq!(
        paid.entry_state()
            .role()
            .fatigue()
            .consumed_entries()
            .collect::<Vec<_>>(),
        [proof.run]
    );
    let entered = paid.story_entry_state().unwrap();
    assert_eq!(entered.quest(), accepted.accepted_state().unwrap());
    assert_eq!(
        (
            entered.dungeon(),
            entered.difficulty(),
            entered.maze(),
            entered.first_map(),
            entered.first_cell()
        ),
        (3, 0, 1, 76121, (0, 1))
    );
    assert_eq!(paid.live_progression(), accepted.live_progression());
    assert_eq!(paid.live_gold(), accepted.live_gold());
    assert_eq!(paid.current_skills(), accepted.current_skills());
    assert_eq!(paid.live_starter(), accepted.live_starter());
    assert_eq!(paid.raw_accepted_quests(), [3145]);
    assert!(paid.raw_completed_quests().is_empty());
    assert_eq!(paid.account().wallet, accepted.account().wallet);
    assert_eq!(
        paid.account().roster_revision,
        accepted.account().roster_revision
    );
    assert_eq!(
        paid.entry_state().account(),
        accepted.entry_state().account()
    );
    assert_eq!(
        paid.shared_document_revision(),
        accepted.shared_document_revision()
    );
    assert_eq!(
        repo.accept_c16(owner(1), &selected, proof, &C16).err(),
        Some(E::StaleRole)
    );
    assert_eq!(
        second.accept_c16(owner(1), &competing, proof, &C16).err(),
        Some(E::StaleRole)
    );
    assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), paid);
    let list = repo.observe_trusted_creation_list(owner(1)).unwrap();
    assert_eq!(
        repo.observe_quest_selection(owner(1), &list, 0, selection(&paid))
            .err(),
        Some(E::StageUnsupportedScope)
    );
    let rollback = admit_ready(&repo, 5, id(101), 8);
    assert_eq!(
        (rollback.revision(), rollback.account().world_revision),
        (25, 153)
    );
    let selected5 = select(&repo, 5, &rollback);
    assert_eq!(
        repo.accept_c16(owner(5), &selected5, observed(&rollback, 91), &C16)
            .err(),
        Some(E::Unavailable)
    );
    assert_eq!(repo.load_role(owner(5), id(101)).unwrap(), rollback);
    let current = repo.load_role(owner(1), id(100)).unwrap();
    assert_eq!(current.story_entry_state(), paid.story_entry_state());
    assert_eq!(current.entry_state(), paid.entry_state());
    assert_eq!(current.account().world_revision, 153);
    println!("MYSQL84_V14_PINNED_JOB9_STORY_ENTRY_CONTRACT_PASS");
}
#[test]
#[ignore = "requires actual MySQL restart of same schema14 fixture"]
fn mysql_pinned_job9_story_entry_restart() {
    let repo = open();
    let paid = repo.load_role(owner(1), id(100)).unwrap();
    assert_eq!((paid.revision(), paid.account().world_revision), (26, 153));
    assert_eq!(paid.identity().name.raw(), CJK);
    assert_eq!(paid.entry_state().role_revision(), 1);
    assert_eq!(paid.entry_state().role().fatigue().remaining(), 155);
    assert_eq!(
        paid.entry_state()
            .role()
            .fatigue()
            .consumed_entries()
            .collect::<Vec<_>>(),
        [nz(90)]
    );
    assert_eq!(paid.story_entry_state().unwrap().run(), nz(90));
    assert_eq!(paid.live_progression().total_exp(), 1248);
    assert_eq!(paid.live_gold(), 0);
    assert_eq!(paid.raw_accepted_quests(), [3145]);
    assert_eq!(paid.account().wallet.unwrap().amount(), 0);
    let list = repo.observe_trusted_creation_list(owner(1)).unwrap();
    assert_eq!(
        repo.observe_quest_selection(owner(1), &list, 0, selection(&paid))
            .err(),
        Some(E::StageUnsupportedScope)
    );
    let rolled = repo.load_role(owner(5), id(101)).unwrap();
    assert_eq!(
        (rolled.revision(), rolled.account().world_revision),
        (25, 153)
    );
    assert_eq!(rolled.identity().name.raw(), NON_BMP);
    assert_eq!(rolled.account().wallet.unwrap().amount(), i32::MAX);
    assert!(rolled.story_entry_state().is_none());
    assert_eq!(rolled.raw_accepted_quests(), [3145]);
    assert_baseline(&rolled);
    assert_eq!(
        repo.load_role(owner(5), id(100)).err(),
        Some(E::RoleNotFound)
    );
    println!("MYSQL84_V14_PINNED_JOB9_STORY_ENTRY_RESTART_PASS");
}
