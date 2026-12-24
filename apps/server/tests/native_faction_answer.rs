use dof100_domain::{
    AccountId, Character, CharacterId,
    native_faction_question::{AnswerState, QuestionRequest},
    native_faction_state::{
        NativeFactionAnswerEffect, NativeFactionLocation, NativeFactionSnapshot, NativeFactionState,
    },
};
use dof100_server::{ErrorCode, FactionAnswerService, TrustedFactionAnswerContext};
use dof100_storage::{
    CharacterFactionRepository, CharacterRepository, CharacterVersion, FactionTransactionError,
    MemoryCharacterRepository, NativeFactionWrite, StoreError, VersionedCharacter,
};

fn role(
    id: u64,
    level: u8,
    job: u8,
    question: u16,
    accepted: bool,
    completed: bool,
    answer: AnswerState,
) -> Character {
    let owner = AccountId::new(1).unwrap();
    let character = CharacterId::new(id).unwrap();
    let mut role = Character::restore(character, owner, "合成阵营".into(), level, 200).unwrap();
    let mut history = vec![3867];
    if completed {
        history.push(question);
    }
    role.initialize_native_faction(
        NativeFactionState::restore(NativeFactionSnapshot {
            owner,
            character,
            job,
            grow_type: 2,
            accepted: if accepted { vec![question] } else { vec![] },
            completed: history,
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
fn town() -> NativeFactionLocation {
    NativeFactionLocation {
        current_player: true,
        in_town: true,
        town: 22,
        area: 3,
    }
}
fn context(row: &VersionedCharacter) -> TrustedFactionAnswerContext {
    TrustedFactionAnswerContext {
        version: version(row),
        location: town(),
    }
}
fn body(question: u16, answer: u8) -> [u8; 6] {
    let [lo, hi] = question.to_le_bytes();
    [33, 0, lo, hi, 0, answer]
}

#[test]
fn all_five_original_answers_real_memory_cas_same_answer_no_write() {
    let store = MemoryCharacterRepository::default();
    let svc = FactionAnswerService::new(&store);
    for (idx, (job, question, answer)) in [
        (0, 3868, 0),
        (0, 3868, 1),
        (0, 3868, 2),
        (11, 3869, 0),
        (11, 3869, 1),
    ]
    .into_iter()
    .enumerate()
    {
        let initial = store
            .create(role(
                10 + idx as u64,
                85,
                job,
                question,
                true,
                false,
                AnswerState::default(),
            ))
            .unwrap();
        let owner = initial.state.owner();
        let receipt = svc
            .answer_trusted(
                owner,
                version(&initial),
                context(&initial),
                &body(question, answer),
            )
            .unwrap();
        assert_eq!(receipt.effect(), NativeFactionAnswerEffect::Recorded);
        let saved = store.load(owner, initial.state.id()).unwrap();
        assert_eq!(receipt.character(), &saved);
        assert_eq!(saved.revision, initial.revision + 1);
        let mut expected = initial.state.native_faction().unwrap().snapshot().clone();
        let target = if question == 3868 {
            &mut expected.question_3868
        } else {
            &mut expected.question_3869
        };
        *target = AnswerState {
            answer: Some(answer),
            ready: true,
        };
        assert_eq!(saved.state.native_faction().unwrap().snapshot(), &expected);
        assert_eq!(saved.state.gold(), initial.state.gold());
        assert_eq!(saved.state.quests(), initial.state.quests());
        let replay = svc
            .answer_trusted(
                owner,
                version(&saved),
                context(&saved),
                &body(question, answer),
            )
            .unwrap();
        assert_eq!(replay.effect(), NativeFactionAnswerEffect::Replay);
        assert_eq!(replay.character(), &saved);
        let other = if answer == 0 { 1 } else { 0 };
        assert_eq!(
            svc.answer_trusted(
                owner,
                version(&saved),
                context(&saved),
                &body(question, other)
            ),
            Err(ErrorCode::Conflict)
        );
        assert_eq!(
            svc.answer_trusted(
                owner,
                version(&initial),
                context(&initial),
                &body(question, answer)
            ),
            Err(ErrorCode::Conflict)
        );
        assert_eq!(store.load(owner, initial.state.id()).unwrap(), saved);
    }
}

#[test]
fn generic_save_still_rejects_even_a_valid_detached_answer_change() {
    let store = MemoryCharacterRepository::default();
    let initial = store
        .create(role(1, 85, 0, 3868, true, false, AnswerState::default()))
        .unwrap();
    let mut detached = initial.state.clone();
    detached
        .apply_native_faction_answer(
            town(),
            QuestionRequest {
                question: 3868,
                answer: 1,
            },
        )
        .unwrap();
    assert_eq!(
        store.save(initial.revision, detached),
        Err(StoreError::NativeStateWouldBeLost)
    );
    assert_eq!(
        store
            .load(initial.state.owner(), initial.state.id())
            .unwrap(),
        initial
    );
}

#[test]
fn invalid_identity_location_original_job_level_and_missing_state_do_not_mutate() {
    let store = MemoryCharacterRepository::default();
    let svc = FactionAnswerService::new(&store);
    let initial = store
        .create(role(1, 85, 0, 3868, true, false, AnswerState::default()))
        .unwrap();
    let owner = initial.state.owner();
    let v = version(&initial);
    assert_eq!(
        svc.answer_trusted(
            AccountId::new(2).unwrap(),
            v,
            context(&initial),
            &body(3868, 1)
        ),
        Err(ErrorCode::CharacterUnavailable)
    );
    for location in [
        NativeFactionLocation {
            current_player: false,
            ..town()
        },
        NativeFactionLocation {
            in_town: false,
            ..town()
        },
        NativeFactionLocation { area: 4, ..town() },
    ] {
        assert_eq!(
            svc.answer_trusted(
                owner,
                v,
                TrustedFactionAnswerContext {
                    version: v,
                    location
                },
                &body(3868, 1)
            ),
            Err(ErrorCode::EligibilityRequired)
        );
    }
    for (id, level, job, accepted) in [(2, 84, 0, true), (3, 85, 11, true), (4, 85, 0, false)] {
        let row = store
            .create(role(
                id,
                level,
                job,
                3868,
                accepted,
                false,
                AnswerState::default(),
            ))
            .unwrap();
        assert_eq!(
            svc.answer_trusted(owner, version(&row), context(&row), &body(3868, 1)),
            Err(ErrorCode::EligibilityRequired)
        );
        assert_eq!(store.load(owner, row.state.id()).unwrap(), row);
    }
    let missing = store
        .create(
            Character::restore(
                CharacterId::new(5).unwrap(),
                owner,
                "旧角色".into(),
                85,
                200,
            )
            .unwrap(),
        )
        .unwrap();
    assert_eq!(
        svc.answer_trusted(owner, version(&missing), context(&missing), &body(3868, 1)),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(store.load(owner, initial.state.id()).unwrap(), initial);
}

#[test]
fn completed_legacy_answer_not_filled_and_completed_same_answer_is_replay() {
    let store = MemoryCharacterRepository::default();
    let svc = FactionAnswerService::new(&store);
    let legacy = store
        .create(role(
            1,
            85,
            0,
            3868,
            false,
            true,
            AnswerState {
                answer: None,
                ready: true,
            },
        ))
        .unwrap();
    let known = store
        .create(role(
            2,
            84,
            0,
            3868,
            false,
            true,
            AnswerState {
                answer: Some(1),
                ready: false,
            },
        ))
        .unwrap();
    assert_eq!(
        svc.answer_trusted(
            legacy.state.owner(),
            version(&legacy),
            context(&legacy),
            &body(3868, 1)
        ),
        Err(ErrorCode::Conflict)
    );
    let receipt = svc
        .answer_trusted(
            known.state.owner(),
            version(&known),
            context(&known),
            &body(3868, 1),
        )
        .unwrap();
    assert_eq!(receipt.effect(), NativeFactionAnswerEffect::Replay);
    assert_eq!(receipt.character(), &known);
    assert_eq!(
        store.load(legacy.state.owner(), legacy.state.id()).unwrap(),
        legacy
    );
}

struct UncommittedStore(MemoryCharacterRepository);
impl CharacterRepository for UncommittedStore {
    fn create(&self, state: Character) -> Result<VersionedCharacter, StoreError> {
        self.0.create(state)
    }
    fn load(&self, owner: AccountId, id: CharacterId) -> Result<VersionedCharacter, StoreError> {
        self.0.load(owner, id)
    }
    fn save(&self, _: u64, _: Character) -> Result<VersionedCharacter, StoreError> {
        panic!("must not route through generic save")
    }
}
impl CharacterFactionRepository for UncommittedStore {
    fn answer_native_faction(
        &self,
        expected: CharacterVersion,
        location: NativeFactionLocation,
        request: QuestionRequest,
    ) -> Result<NativeFactionWrite, FactionTransactionError> {
        // Deliberately faulty test double: returns candidate without committing.
        self.0
            .load(expected.owner, expected.id)?
            .checked_faction_answer(expected, location, request)
    }
}

#[test]
fn uncommitted_candidate_cannot_be_a_success_receipt() {
    let store = UncommittedStore(MemoryCharacterRepository::default());
    let row = store
        .create(role(1, 85, 0, 3868, true, false, AnswerState::default()))
        .unwrap();
    assert_eq!(
        FactionAnswerService::new(&store).answer_trusted(
            row.state.owner(),
            version(&row),
            context(&row),
            &body(3868, 1)
        ),
        Err(ErrorCode::CommitOutcomeUnknown)
    );
    assert_eq!(store.load(row.state.owner(), row.state.id()).unwrap(), row);
}

#[cfg(unix)]
#[test]
fn actual_snapshot_file_reopen_and_same_answer_does_not_rename() {
    use dof100_domain::{InventoryRules, QuestCatalog};
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        num::NonZeroU64,
        os::unix::fs::MetadataExt,
        time::{SystemTime, UNIX_EPOCH},
    };
    let path = std::env::temp_dir().join(format!(
        "dof100-faction-answer-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let rules = InventoryRules::new(1, []).unwrap();
    let quests = QuestCatalog::new([]).unwrap();
    let codec = || SnapshotCodec::new(NonZeroU64::MIN, &rules, &quests);
    let store = SnapshotFileRepository::create(&path, codec()).unwrap();
    let before = store
        .create(role(1, 85, 0, 3868, true, false, AnswerState::default()))
        .unwrap();
    let svc = FactionAnswerService::new(&store);
    let saved = svc
        .answer_trusted(
            before.state.owner(),
            version(&before),
            context(&before),
            &body(3868, 1),
        )
        .unwrap()
        .character()
        .clone();
    assert_eq!(saved.revision, 1);
    let data = path.join("characters.snapshot");
    let bytes = fs::read(&data).unwrap();
    let inode = fs::metadata(&data).unwrap().ino();
    let replay = svc
        .answer_trusted(
            saved.state.owner(),
            version(&saved),
            context(&saved),
            &body(3868, 1),
        )
        .unwrap();
    assert_eq!(replay.effect(), NativeFactionAnswerEffect::Replay);
    assert_eq!(fs::metadata(&data).unwrap().ino(), inode);
    assert_eq!(fs::read(&data).unwrap(), bytes);
    drop(store);
    let reopened = SnapshotFileRepository::open(&path, codec()).unwrap();
    assert_eq!(
        reopened
            .load(saved.state.owner(), saved.state.id())
            .unwrap(),
        saved
    );
    assert_eq!(
        FactionAnswerService::new(&reopened).answer_trusted(
            saved.state.owner(),
            version(&saved),
            context(&saved),
            &body(3868, 2)
        ),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(fs::metadata(&data).unwrap().ino(), inode);
    drop(reopened);
    fs::remove_dir_all(path).unwrap();
}
