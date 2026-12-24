//! Explicit isolated synthetic MySQL V1 fixture; no original-client or production DB.
#![cfg(unix)]

use dof100_domain::{
    AccountId, Character, CharacterId, InventoryRules, QuestCatalog,
    native_faction_question::AnswerState,
    native_faction_state::{
        NativeFactionAnswerEffect, NativeFactionLocation, NativeFactionSnapshot, NativeFactionState,
    },
};
use dof100_mysql_adapter::{MysqlCharacterRepository, SyntheticMysqlConfig};
use dof100_server::{
    ErrorCode, FactionAbandonService, FactionAnswerService, TrustedFactionAbandonContext,
    TrustedFactionAnswerContext,
};
use dof100_storage::{CharacterRepository, CharacterVersion, VersionedCharacter};
use std::{num::NonZeroU64, path::Path, sync::Barrier};

fn config() -> SyntheticMysqlConfig {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("explicit disposable v1 marker");
    assert_eq!(hex.len(), 32);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()));
    let mut marker = [0; 16];
    for (i, b) in marker.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlConfig::new(
        Path::new(
            &std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR")
                .expect("explicit isolated Unix socket directory"),
        ),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("dedicated synthetic runtime password"),
        NonZeroU64::MIN,
        marker,
    )
    .unwrap()
}
fn owner() -> AccountId {
    AccountId::new(501).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn role(n: u64, job: u8, question: u16, answer: AnswerState) -> Character {
    let mut role = Character::restore(id(n), owner(), format!("合成阵营{n}"), 85, 100).unwrap();
    role.initialize_native_faction(
        NativeFactionState::restore(NativeFactionSnapshot {
            owner: owner(),
            character: id(n),
            job,
            grow_type: 2,
            accepted: vec![question],
            completed: vec![3867],
            prior_choice: None,
            question_3868: if question == 3868 {
                answer
            } else {
                AnswerState::default()
            },
            question_3869: if question == 3869 {
                answer
            } else {
                AnswerState::default()
            },
        })
        .unwrap(),
    )
    .unwrap();
    role
}
fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn context(row: &VersionedCharacter) -> TrustedFactionAnswerContext {
    TrustedFactionAnswerContext {
        version: version(row),
        location: NativeFactionLocation {
            current_player: true,
            in_town: true,
            town: 22,
            area: 3,
        },
    }
}
fn body(question: u16, answer: u8) -> [u8; 6] {
    let [lo, hi] = question.to_le_bytes();
    [33, 0, lo, hi, 0, answer]
}
fn read(store: &MysqlCharacterRepository<'_>, n: u64) -> VersionedCharacter {
    store.load(owner(), id(n)).unwrap()
}

#[test]
#[ignore = "requires a fresh independent authorized synthetic V1 fixture"]
fn mysql84_v1_native_faction_answer_contract() {
    let rules = InventoryRules::new(1, []).unwrap();
    let quests = QuestCatalog::new([]).unwrap();
    let store = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let other = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let svc = FactionAnswerService::new(&store);
    let first = store
        .create(role(18000, 0, 3868, AnswerState::default()))
        .unwrap();
    let receipt = svc
        .answer_trusted(owner(), version(&first), context(&first), &body(3868, 2))
        .unwrap();
    assert_eq!(receipt.effect(), NativeFactionAnswerEffect::Recorded);
    let saved = read(&other, 18000);
    assert_eq!(receipt.character(), &saved);
    assert_eq!(saved.revision, 1);
    assert_eq!(saved.state.gold(), 100);
    let mut expected = first.state.native_faction().unwrap().snapshot().clone();
    expected.question_3868 = AnswerState {
        answer: Some(2),
        ready: true,
    };
    assert_eq!(saved.state.native_faction().unwrap().snapshot(), &expected);
    let replay = svc
        .answer_trusted(owner(), version(&saved), context(&saved), &body(3868, 2))
        .unwrap();
    assert_eq!(replay.effect(), NativeFactionAnswerEffect::Replay);
    assert_eq!(replay.character(), &saved);
    assert_eq!(
        svc.answer_trusted(owner(), version(&saved), context(&saved), &body(3868, 1)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(
        svc.answer_trusted(owner(), version(&first), context(&first), &body(3868, 2)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(read(&other, 18000), saved);

    let race = store
        .create(role(18001, 11, 3869, AnswerState::default()))
        .unwrap();
    let barrier = Barrier::new(2);
    let outcomes = std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            barrier.wait();
            svc.answer_trusted(owner(), version(&race), context(&race), &body(3869, 1))
        });
        let b = scope.spawn(|| {
            barrier.wait();
            FactionAnswerService::new(&other).answer_trusted(
                owner(),
                version(&race),
                context(&race),
                &body(3869, 1),
            )
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        outcomes
            .iter()
            .filter(|r| **r == Err(ErrorCode::Conflict))
            .count(),
        1
    );
    let race_saved = read(&other, 18001);
    assert_eq!(race_saved.revision, 1);
    assert_eq!(
        race_saved
            .state
            .native_faction()
            .unwrap()
            .snapshot()
            .question_3869,
        AnswerState {
            answer: Some(1),
            ready: true
        }
    );

    // Existing fixture's real BEFORE UPDATE trigger blocks both IDs.
    // A first answer must fail and roll back; a same-answer replay on the
    // other blocked row must succeed because it never issues UPDATE.
    let blocked = store
        .create(role(900, 0, 3868, AnswerState::default()))
        .unwrap();
    assert_eq!(
        svc.answer_trusted(
            owner(),
            version(&blocked),
            context(&blocked),
            &body(3868, 1)
        ),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(read(&other, 900), blocked);
    let seeded = store
        .create(role(
            1900,
            0,
            3868,
            AnswerState {
                answer: Some(1),
                ready: true,
            },
        ))
        .unwrap();
    let no_write = svc
        .answer_trusted(owner(), version(&seeded), context(&seeded), &body(3868, 1))
        .unwrap();
    assert_eq!(no_write.effect(), NativeFactionAnswerEffect::Replay);
    assert_eq!(no_write.character(), &seeded);
    assert_eq!(read(&other, 1900), seeded);
    println!("MYSQL84_V1_NATIVE_FACTION_ANSWER_CONTRACT_PASS");
    let abandon = FactionAbandonService::new(&store);
    let selected = store
        .create(role(
            18002,
            11,
            3868,
            AnswerState {
                answer: Some(2),
                ready: true,
            },
        ))
        .unwrap();
    let [lo, hi] = 3868_u16.to_le_bytes();
    let ctx = TrustedFactionAbandonContext {
        version: version(&selected),
        current_player: true,
    };
    let receipt = abandon
        .abandon_trusted(owner(), version(&selected), ctx, &[lo, hi, 17])
        .unwrap();
    let abandoned = read(&other, 18002);
    assert_eq!(receipt.character(), &abandoned);
    assert_eq!(receipt.quest(), 3868);
    let mut preserved = selected.state.native_faction().unwrap().snapshot().clone();
    preserved.accepted.clear();
    preserved.question_3868 = AnswerState::default();
    assert_eq!(
        abandoned.state.native_faction().unwrap().snapshot(),
        &preserved
    );
    assert_eq!(abandoned.state.gold(), selected.state.gold());
    assert_eq!(abandoned.revision, 1);
    assert_eq!(
        abandon.abandon_trusted(
            owner(),
            version(&abandoned),
            TrustedFactionAbandonContext {
                version: version(&abandoned),
                current_player: true
            },
            &[lo, hi]
        ),
        Err(ErrorCode::EligibilityRequired)
    );
    assert_eq!(read(&other, 18002), abandoned);

    let race = store
        .create(role(
            18003,
            0,
            3869,
            AnswerState {
                answer: Some(1),
                ready: true,
            },
        ))
        .unwrap();
    let ctx = TrustedFactionAbandonContext {
        version: version(&race),
        current_player: true,
    };
    let [lo, hi] = 3869_u16.to_le_bytes();
    let request = [9, 8, lo, hi, 7];
    let gate = Barrier::new(2);
    let outcomes = std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            gate.wait();
            abandon.abandon_trusted(owner(), version(&race), ctx, &request)
        });
        let b = scope.spawn(|| {
            gate.wait();
            FactionAbandonService::new(&other).abandon_trusted(
                owner(),
                version(&race),
                ctx,
                &request,
            )
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        outcomes
            .iter()
            .filter(|r| **r == Err(ErrorCode::Conflict))
            .count(),
        1
    );
    let after = read(&other, 18003);
    assert_eq!(after.revision, 1);
    assert_eq!(
        after
            .state
            .native_faction()
            .unwrap()
            .snapshot()
            .question_3869,
        AnswerState::default()
    );
    assert!(
        after
            .state
            .native_faction()
            .unwrap()
            .snapshot()
            .accepted
            .is_empty()
    );

    // Existing V1 fixture trigger also blocks role6900. Real attempted
    // abandon must roll back both acceptance and prior answer/readiness.
    let blocked = store
        .create(role(
            6900,
            0,
            3868,
            AnswerState {
                answer: Some(1),
                ready: true,
            },
        ))
        .unwrap();
    let ctx = TrustedFactionAbandonContext {
        version: version(&blocked),
        current_player: true,
    };
    assert_eq!(
        abandon.abandon_trusted(owner(), version(&blocked), ctx, &3868_u16.to_le_bytes()),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(read(&other, 6900), blocked);
    println!("MYSQL84_V1_NATIVE_FACTION_ABANDON_CONTRACT_PASS");
}

#[test]
#[ignore = "requires the same synthetic fixture restarted after native faction answer contract"]
fn mysql84_v1_native_faction_answer_restart() {
    let rules = InventoryRules::new(1, []).unwrap();
    let quests = QuestCatalog::new([]).unwrap();
    let store = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    for (n, question, answer) in [(18000, 3868, 2), (18001, 3869, 1)] {
        let row = read(&store, n);
        assert_eq!(row.revision, 1);
        let expected = if question == 3868 {
            row.state.native_faction().unwrap().snapshot().question_3868
        } else {
            row.state.native_faction().unwrap().snapshot().question_3869
        };
        assert_eq!(
            expected,
            AnswerState {
                answer: Some(answer),
                ready: true
            }
        );
        assert_eq!(row.state.gold(), 100);
        let replay = FactionAnswerService::new(&store)
            .answer_trusted(
                owner(),
                version(&row),
                context(&row),
                &body(question, answer),
            )
            .unwrap();
        assert_eq!(replay.effect(), NativeFactionAnswerEffect::Replay);
        assert_eq!(replay.character(), &row);
    }
    let blocked = read(&store, 900);
    assert_eq!(blocked.revision, 0);
    assert_eq!(
        blocked
            .state
            .native_faction()
            .unwrap()
            .snapshot()
            .question_3868,
        AnswerState::default()
    );
    assert_eq!(read(&store, 1900).revision, 0);
    println!("MYSQL84_V1_NATIVE_FACTION_ANSWER_RESTART_PASS");
    for (n, q) in [(18002, 3868_u16), (18003, 3869_u16)] {
        let row = read(&store, n);
        let state = row.state.native_faction().unwrap().snapshot();
        assert_eq!(row.revision, 1);
        assert!(state.accepted.is_empty());
        assert_eq!(state.completed, vec![3867]);
        assert_eq!(state.question_3868, AnswerState::default());
        assert_eq!(state.question_3869, AnswerState::default());
        let ctx = TrustedFactionAbandonContext {
            version: version(&row),
            current_player: true,
        };
        assert_eq!(
            FactionAbandonService::new(&store).abandon_trusted(
                owner(),
                version(&row),
                ctx,
                &q.to_le_bytes()
            ),
            Err(ErrorCode::EligibilityRequired)
        );
        assert_eq!(read(&store, n), row);
    }
    let blocked = read(&store, 6900);
    assert_eq!(blocked.revision, 0);
    let state = blocked.state.native_faction().unwrap().snapshot();
    assert_eq!(state.accepted, vec![3868]);
    assert_eq!(
        state.question_3868,
        AnswerState {
            answer: Some(1),
            ready: true
        }
    );
    println!("MYSQL84_V1_NATIVE_FACTION_ABANDON_RESTART_PASS");
}
