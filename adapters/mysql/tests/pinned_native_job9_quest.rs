//! Actual isolated schema13 first original C31, not game/network authentication.
#![cfg(unix)]
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    native_job9_tutorial_xp::TrustedJob9TutorialDeath, native_tutorial::ordinary_tutorial,
};
use dof100_mysql_adapter::pinned_native_skill::{
    MysqlPinnedJob9CreationOutcome as C5, MysqlPinnedJob9QuestCurrentRole,
    MysqlPinnedJob9QuestOutcome as Q, MysqlPinnedJob9QuestRepository as Repo,
    MysqlPinnedJob9QuestSelection, MysqlPinnedSkillError as E, SyntheticMysqlPinnedQuestConfig,
    SyntheticSqlJob9TutorialSession,
};
use dof100_server::{
    HostContentStageConfig,
    native_completed_quest342::EffectiveCompletionSnapshot,
    native_early_c31_parts::{
        EarlyC31PartKind, ObservedFirstC31Availability, PreparedEarlyC31Parts,
    },
};
use dof100_storage::{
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
fn config(stage: Option<&str>) -> Result<SyntheticMysqlPinnedQuestConfig, E> {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("schema13 disposable marker");
    let mut marker = [0; 16];
    assert_eq!(hex.len(), 32);
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlPinnedQuestConfig::new(
        &PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("isolated password"),
        nz(1),
        marker,
        NativeRealmKey::new(nz(13001)),
        PROFILE,
        HostContentStageConfig::parse(stage.map(OsStr::new)).unwrap(),
    )
}
fn open() -> Repo {
    Repo::open(config(None).unwrap()).unwrap()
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
#[test]
#[ignore = "requires isolated schema13 original C31 fixture"]
fn mysql_pinned_job9_quest_contract() {
    assert_eq!(config(Some("86")).err(), Some(E::StageUnsupportedScope));
    let repo = open();
    let before = repo.observe_shared_document().unwrap();
    repo.commit_shared_genesis(&before).unwrap();
    create(&repo, 1, CJK, id(100));
    create(&repo, 5, NON_BMP, id(101));
    let mut session = finish(&repo, 1, 7);
    let terminal = repo.load_role(owner(1), id(100)).unwrap();
    assert_eq!(
        (terminal.revision(), terminal.account().world_revision),
        (24, 126)
    );
    assert!(terminal.raw_accepted_quests().is_empty());
    assert_baseline(&terminal);
    let selected = select(&repo, 1, &terminal);
    assert_eq!(
        repo.accept_c31_with_prepared_parts(owner(5), &selected, &c31(3145))
            .err(),
        Some(E::WrongRepository)
    );
    let (rejected, prepared) = repo
        .accept_c31_with_prepared_parts(owner(1), &selected, &c31(4873))
        .unwrap();
    assert_eq!(rejected, Q::RejectedKnown);
    let prepared = prepared.unwrap();
    assert_eq!(prepared.kind(), EarlyC31PartKind::KnownRejection);
    assert_eq!(prepared.parts().len(), 1);
    assert_eq!(prepared.parts()[0].key().class, 1);
    assert_eq!(prepared.parts()[0].key().opcode, 31);
    assert_eq!(prepared.parts()[0].body(), &[0, 20, 0]);
    assert_eq!(
        repo.accept_c31(owner(1), &selected, &[31, 0, 73]).unwrap(),
        Q::RejectedKnown
    );
    assert_eq!(
        repo.accept_c31(owner(1), &selected, &c31(9999)).err(),
        Some(E::StageUnsupportedScope)
    );
    assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), terminal);
    let (outcome, prepared) = repo
        .accept_c31_for_complete_preparation(owner(1), &selected, &c31(3145))
        .unwrap();
    let Q::Committed(first) = outcome else {
        panic!("actual first C31");
    };
    let continuation = prepared.unwrap();
    check_first_response(continuation.parts());
    let accepted = first.current();
    // Explicit fixture-only, source-observed complete effective catalog.
    // Generation is a synthetic host observation, not a SQL login/lease.
    let scope = dof100_domain::native_posttutorial_rewards::TownRewardScope {
        realm: accepted.identity().realm,
        owner: accepted.identity().owner,
        character: accepted.identity().id,
        role_revision: accepted.revision(),
        selection_generation: nz(1),
    };
    let completion = EffectiveCompletionSnapshot {
        scope,
        complete: true,
        current_player: true,
        effective_completed: &[],
        faction_answers: &[],
    };
    let available = ObservedFirstC31Availability {
        scope,
        current_player: true,
        complete_original_availability: true,
        current_level: 2,
        available_ids: Some(&[3145]),
    };
    let complete = continuation
        .complete_first(scope, completion, available)
        .unwrap();
    check_complete_response(&complete);
    assert!(
        continuation
            .complete_first(
                scope,
                completion,
                ObservedFirstC31Availability {
                    available_ids: None,
                    ..available
                }
            )
            .is_err()
    );
    assert!(
        continuation
            .complete_first(
                dof100_domain::native_posttutorial_rewards::TownRewardScope {
                    owner: owner(5),
                    ..scope
                },
                completion,
                available
            )
            .is_err()
    );
    assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), *accepted);
    assert!(first.changes_state());
    assert_eq!(
        (accepted.revision(), accepted.account().world_revision),
        (25, 127)
    );
    assert_eq!(accepted.raw_accepted_quests(), &[3145]);
    let state = accepted.accepted_state().unwrap();
    assert_eq!(state.quest_revision(), 1);
    assert!(!state.quest_ready());
    assert_eq!(
        state.historical_terminal(),
        terminal.tutorial_state().unwrap()
    );
    assert_eq!(accepted.live_starter(), terminal.live_starter());
    assert_eq!(accepted.current_skills(), terminal.current_skills());
    assert_eq!(accepted.entry_state(), terminal.entry_state());
    assert_eq!(accepted.account().wallet, terminal.account().wallet);
    assert_eq!(
        accepted.account().roster_revision,
        terminal.account().roster_revision
    );
    assert_baseline(accepted);
    assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), *accepted);
    let roster = repo.observe_native_roster(owner(1)).unwrap();
    assert_eq!(
        (roster.rows[0].role_revision, roster.rows[0].level),
        (25, 2)
    );
    // Old current scope cannot be replay authority; fresh same role is no-op.
    assert_eq!(
        repo.accept_c31_with_prepared_parts(owner(1), &selected, &c31(3145))
            .err(),
        Some(E::StaleRole)
    );
    let fresh = select(&repo, 1, accepted);
    let (outcome, prepared) = repo
        .accept_c31_with_prepared_parts(owner(1), &fresh, &c31(3145))
        .unwrap();
    let Q::Replay(replayed) = outcome else {
        panic!("actual no-op C31");
    };
    check_replay_response(&prepared.unwrap());
    assert!(!replayed.changes_state());
    assert_eq!(replayed.current(), accepted);
    assert_eq!(
        repo.accept_c31(owner(1), &fresh, &c31(4873)).unwrap(),
        Q::RejectedKnown
    );
    assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), *accepted);
    // Prior terminal tutorial scope cannot act after the real C31 write.
    let duplicate = TrustedJob9TutorialDeath {
        scope: session.scope(),
        expected_revision: session.local_revision(),
        map: 61013,
        actor: 401,
    };
    assert_eq!(
        repo.observe_synthetic_death(&mut session, duplicate).err(),
        Some(E::StaleRole)
    );
    // A second real role can still finish its original tutorial while the
    // first role's current accepted state is validated by every realm scan.
    let _rollback = finish(&repo, 5, 8);
    let pre = repo.load_role(owner(5), id(101)).unwrap();
    assert_eq!((pre.revision(), pre.account().world_revision), (24, 151));
    let selected5 = select(&repo, 5, &pre);
    assert_eq!(
        repo.accept_c31_with_prepared_parts(owner(5), &selected5, &c31(3145))
            .err(),
        Some(E::Unavailable)
    );
    assert_eq!(repo.load_role(owner(5), id(101)).unwrap(), pre);
    assert!(pre.raw_accepted_quests().is_empty());
    let final_main = repo.load_role(owner(1), id(100)).unwrap();
    assert_eq!(
        continuation
            .complete_first(scope, completion, available)
            .err(),
        Some(E::StaleRole)
    );
    assert_eq!(final_main.accepted_state(), accepted.accepted_state());
    assert_eq!(final_main.account().world_revision, 151);
    assert_eq!(
        repo.accept_c31(owner(1), &fresh, &c31(3145)).err(),
        Some(E::StaleRole)
    );
    assert_eq!(repo.load_role(owner(1), id(100)).unwrap(), final_main);
    println!("MYSQL84_V13_PINNED_JOB9_QUEST_CONTRACT_PASS");
}
#[test]
#[ignore = "requires actual MySQL restart of same schema13 fixture"]
fn mysql_pinned_job9_quest_restart() {
    let repo = open();
    let accepted = repo.load_role(owner(1), id(100)).unwrap();
    assert_eq!(
        (accepted.revision(), accepted.account().world_revision),
        (25, 151)
    );
    assert_eq!(accepted.raw_accepted_quests(), &[3145]);
    assert_eq!(accepted.identity().name.raw(), CJK);
    assert_eq!(
        accepted
            .accepted_state()
            .unwrap()
            .historical_terminal()
            .live_progression()
            .total_exp(),
        1248
    );
    assert_eq!(accepted.account().wallet.unwrap().amount(), 0);
    assert_eq!(accepted.account().wallet.unwrap().revision(), 7);
    assert_eq!(accepted.account().roster_revision, 11);
    assert_baseline(&accepted);
    let selected = select(&repo, 1, &accepted);
    let (outcome, prepared) = repo
        .accept_c31_with_prepared_parts(owner(1), &selected, &c31(3145))
        .unwrap();
    let Q::Replay(replay) = outcome else {
        panic!("actual current re-observation");
    };
    check_replay_response(&prepared.unwrap());
    assert!(!replay.changes_state());
    assert_eq!(replay.current(), &accepted);
    let rolled = repo.load_role(owner(5), id(101)).unwrap();
    assert_eq!(
        (rolled.revision(), rolled.account().world_revision),
        (24, 151)
    );
    assert_eq!(rolled.identity().name.raw(), NON_BMP);
    assert!(rolled.raw_accepted_quests().is_empty());
    assert!(rolled.accepted_state().is_none());
    assert_eq!(rolled.account().wallet.unwrap().amount(), i32::MAX);
    assert_eq!(rolled.account().wallet.unwrap().revision(), 10);
    assert_eq!(rolled.account().roster_revision, 51);
    assert_baseline(&rolled);
    assert_eq!(
        repo.load_role(owner(5), id(100)).err(),
        Some(E::RoleNotFound)
    );
    println!("MYSQL84_V13_PINNED_JOB9_QUEST_RESTART_PASS");
}

fn check_first_response(prepared: &PreparedEarlyC31Parts) {
    assert_eq!(prepared.kind(), EarlyC31PartKind::IncompleteFirstAcceptance);
    let frames = prepared.parts();
    assert_eq!(frames.len(), 3);
    assert_eq!(
        frames
            .iter()
            .map(|f| (f.key().class, f.key().opcode))
            .collect::<Vec<_>>(),
        [(1, 31), (0, 345), (0, 561)]
    );
    assert_eq!(frames[0].body(), &[1, 0x49, 0x0c, 1, 0, 0, 0, 0]);
    assert_eq!(frames[1].body(), &[0; 20]);
    assert_eq!(frames[2].body(), &[1, 0, 0, 0, 0x49, 0x0c, 1, 0, 0, 0]);
}

fn check_replay_response(prepared: &PreparedEarlyC31Parts) {
    assert_eq!(prepared.kind(), EarlyC31PartKind::ActiveReplayAckOnly);
    assert_eq!(prepared.parts().len(), 1);
    let frame = &prepared.parts()[0];
    assert_eq!((frame.key().class, frame.key().opcode), (1, 31));
    assert_eq!(frame.body(), &[1, 0x49, 0x0c, 1, 0, 0, 0, 0]);
}

fn check_complete_response(prepared: &PreparedEarlyC31Parts) {
    assert_eq!(prepared.kind(), EarlyC31PartKind::CompleteFirstAcceptance);
    let frames = prepared.parts();
    let order: Vec<_> = frames
        .iter()
        .map(|p| {
            (
                p.key().class,
                p.key().opcode,
                p.compressed(),
                p.body().len(),
            )
        })
        .collect();
    assert_eq!(
        order,
        [
            (1, 31, false, 8),
            (0, 345, false, 20),
            (0, 561, false, 10),
            (0, 342, true, 55),
            (0, 21, false, 13)
        ]
    );
    assert_eq!(frames[0].body(), &[1, 0x49, 0x0c, 1, 0, 0, 0, 0]);
    assert_eq!(frames[1].body(), &[0; 20]);
    assert_eq!(frames[2].body(), &[1, 0, 0, 0, 0x49, 0x0c, 1, 0, 0, 0]);
    let captured = frames[3]
        .body()
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<String>();
    assert_eq!(
        captured,
        "789CEDC1310100000C02202359CEFE2BB113E80200000000000000000000000000000000000000000000000000000000902F0703B700A6"
    );
    assert_eq!(
        frames[4].body(),
        &[
            0x09, 0, 0, 0, 0x08, 0x15, 0x10, 0x02, 0x18, 0x02, 0x20, 0xc9, 0x18
        ]
    );
}
