use dof100_domain::{
    AccountId, Character, CharacterId,
    native_faction_question::AnswerState,
    native_faction_state::{NativeFactionSnapshot, NativeFactionState},
};
use dof100_server::{ErrorCode, FactionAbandonService, TrustedFactionAbandonContext};
use dof100_storage::{
    CharacterFactionAbandonRepository, CharacterRepository, CharacterVersion,
    FactionAbandonTransactionError, MemoryCharacterRepository, NativeFactionAbandonWrite,
    StoreError, VersionedCharacter,
};

fn owner() -> AccountId {
    AccountId::new(1).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}

fn role(n: u64, completed: bool) -> Character {
    let mut role = Character::restore(id(n), owner(), "合成放弃".into(), 1, 20).unwrap();
    // Legacy accepted original state can disagree with job, level or
    // predecessor. Abandoning it must not be gated by answer eligibility.
    role.initialize_native_faction(
        NativeFactionState::restore(NativeFactionSnapshot {
            owner: owner(),
            character: id(n),
            job: 11,
            grow_type: 34,
            accepted: vec![100, 3868, 3869, 101],
            completed: if completed {
                vec![3868, 201]
            } else {
                vec![201]
            },
            prior_choice: Some(3872),
            question_3868: AnswerState {
                answer: Some(2),
                ready: true,
            },
            question_3869: AnswerState {
                answer: Some(1),
                ready: true,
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
fn context(row: &VersionedCharacter) -> TrustedFactionAbandonContext {
    TrustedFactionAbandonContext {
        version: version(row),
        current_player: true,
    }
}

fn body(q: u16) -> [u8; 2] {
    q.to_le_bytes()
}

#[test]
fn exact_two_question_abandon_preserves_all_unrelated_legacy_and_assets() {
    let store = MemoryCharacterRepository::default();
    let svc = FactionAbandonService::new(&store);
    for (n, quest) in [(1, 3868), (2, 3869)] {
        let before = store.create(role(n, false)).unwrap();
        let receipt = svc
            .abandon_trusted(owner(), version(&before), context(&before), &body(quest))
            .unwrap();
        let saved = store.load(owner(), id(n)).unwrap();
        assert_eq!(receipt.character(), &saved);
        assert_eq!(receipt.quest(), quest);
        assert_eq!(saved.revision, before.revision + 1);
        let mut expected = before.state.native_faction().unwrap().snapshot().clone();
        expected.accepted.retain(|&q| q != quest);
        let target = if quest == 3868 {
            &mut expected.question_3868
        } else {
            &mut expected.question_3869
        };
        *target = AnswerState::default();
        assert_eq!(saved.state.native_faction().unwrap().snapshot(), &expected);
        assert_eq!(saved.state.gold(), before.state.gold());
        assert_eq!(saved.state.level(), before.state.level());
        assert_eq!(saved.state.inventory(), before.state.inventory());
        assert_eq!(saved.state.quests(), before.state.quests());
        assert_eq!(
            svc.abandon_trusted(owner(), version(&saved), context(&saved), &body(quest)),
            Err(ErrorCode::EligibilityRequired)
        );
        assert_eq!(
            svc.abandon_trusted(owner(), version(&before), context(&before), &body(quest)),
            Err(ErrorCode::Conflict)
        );
        assert_eq!(store.load(owner(), id(n)).unwrap(), saved);
    }
}

#[test]
fn actual_original_two_three_and_long_payloads_preserve_opaque_contract() {
    let store = MemoryCharacterRepository::default();
    let svc = FactionAbandonService::new(&store);
    let [lo, hi] = body(3868);
    for (n, raw) in [
        (1, vec![lo, hi]),
        (2, vec![lo, hi, 99]),
        (3, vec![3, 77, lo, hi]),
        (4, vec![31, 2, lo, hi, 9, 8]),
    ] {
        let before = store.create(role(n, false)).unwrap();
        assert_eq!(
            svc.abandon_trusted(owner(), version(&before), context(&before), &raw)
                .unwrap()
                .quest(),
            3868
        );
    }
    let before = store.create(role(5, false)).unwrap();
    for raw in [
        vec![],
        vec![lo],
        body(0).to_vec(),
        body(30000).to_vec(),
        body(3870).to_vec(),
        body(649).to_vec(),
    ] {
        assert_eq!(
            svc.abandon_trusted(owner(), version(&before), context(&before), &raw),
            Err(ErrorCode::InvalidCommand)
        );
    }
    assert_eq!(store.load(owner(), id(5)).unwrap(), before);
}

#[test]
fn completed_missing_state_foreign_selection_and_stale_versions_rejected() {
    let store = MemoryCharacterRepository::default();
    let svc = FactionAbandonService::new(&store);
    let completed = store.create(role(1, true)).unwrap();
    assert_eq!(
        svc.abandon_trusted(
            owner(),
            version(&completed),
            context(&completed),
            &body(3868)
        ),
        Err(ErrorCode::EligibilityRequired)
    );
    let missing = store
        .create(Character::new(id(2), owner(), "旧角色".into()).unwrap())
        .unwrap();
    assert_eq!(
        svc.abandon_trusted(owner(), version(&missing), context(&missing), &body(3869)),
        Err(ErrorCode::Unavailable)
    );
    let before = store.create(role(3, false)).unwrap();
    let v = version(&before);
    for bad in [
        TrustedFactionAbandonContext {
            current_player: false,
            ..context(&before)
        },
        TrustedFactionAbandonContext {
            version: CharacterVersion { id: id(4), ..v },
            ..context(&before)
        },
    ] {
        assert_eq!(
            svc.abandon_trusted(owner(), v, bad, &body(3868)),
            Err(ErrorCode::CharacterUnavailable)
        );
    }
    assert_eq!(
        svc.abandon_trusted(AccountId::new(9).unwrap(), v, context(&before), &body(3868)),
        Err(ErrorCode::CharacterUnavailable)
    );
    let changed = store.save(before.revision, before.state.clone()).unwrap();
    assert_eq!(
        svc.abandon_trusted(owner(), v, context(&before), &body(3868)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(store.load(owner(), id(3)).unwrap(), changed);
    assert_eq!(store.load(owner(), id(1)).unwrap(), completed);
}

#[test]
fn unanswered_active_question_abandons_but_generic_save_still_cannot() {
    let store = MemoryCharacterRepository::default();
    let mut original = Character::new(id(1), owner(), "未回答".into()).unwrap();
    let mut facts = role(1, false).native_faction().unwrap().snapshot().clone();
    facts.question_3868 = AnswerState::default();
    original
        .initialize_native_faction(NativeFactionState::restore(facts).unwrap())
        .unwrap();
    let before = store.create(original).unwrap();
    let mut detached = before.state.clone();
    detached.apply_native_faction_abandon(3868).unwrap();
    assert_eq!(
        store.save(before.revision, detached),
        Err(StoreError::NativeStateWouldBeLost)
    );
    let receipt = FactionAbandonService::new(&store)
        .abandon_trusted(owner(), version(&before), context(&before), &body(3868))
        .unwrap();
    assert!(
        !receipt
            .character()
            .state
            .native_faction()
            .unwrap()
            .snapshot()
            .accepted
            .contains(&3868)
    );
    assert_eq!(receipt.character().revision, 1);
}

#[cfg(unix)]
#[test]
fn real_snapshot_file_reopen_preserves_other_question_and_duplicate_no_write() {
    use dof100_domain::{InventoryRules, QuestCatalog};
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        num::NonZeroU64,
        os::unix::fs::MetadataExt,
        time::{SystemTime, UNIX_EPOCH},
    };
    let path = std::env::temp_dir().join(format!(
        "dof100-faction-abandon-{}-{}",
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
    let before = store.create(role(1, false)).unwrap();
    let saved = FactionAbandonService::new(&store)
        .abandon_trusted(owner(), version(&before), context(&before), &body(3868))
        .unwrap()
        .character()
        .clone();
    let data = path.join("characters.snapshot");
    let inode = fs::metadata(&data).unwrap().ino();
    let bytes = fs::read(&data).unwrap();
    drop(store);
    let reopened = SnapshotFileRepository::open(&path, codec()).unwrap();
    assert_eq!(reopened.load(owner(), id(1)).unwrap(), saved);
    assert_eq!(
        saved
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
    assert_eq!(
        FactionAbandonService::new(&reopened).abandon_trusted(
            owner(),
            version(&saved),
            context(&saved),
            &body(3868)
        ),
        Err(ErrorCode::EligibilityRequired)
    );
    assert_eq!(fs::metadata(&data).unwrap().ino(), inode);
    assert_eq!(fs::read(&data).unwrap(), bytes);
    drop(reopened);
    fs::remove_dir_all(path).unwrap();
}

struct Uncommitted(MemoryCharacterRepository);
impl CharacterRepository for Uncommitted {
    fn create(&self, state: Character) -> Result<VersionedCharacter, StoreError> {
        self.0.create(state)
    }
    fn load(&self, owner: AccountId, id: CharacterId) -> Result<VersionedCharacter, StoreError> {
        self.0.load(owner, id)
    }
    fn save(&self, _: u64, _: Character) -> Result<VersionedCharacter, StoreError> {
        panic!("must not route native C32 through generic save")
    }
}
impl CharacterFactionAbandonRepository for Uncommitted {
    fn abandon_native_faction(
        &self,
        expected: CharacterVersion,
        current_player: bool,
        quest: u16,
    ) -> Result<NativeFactionAbandonWrite, FactionAbandonTransactionError> {
        // Deliberately faulty test double; candidate without persistence.
        self.0
            .load(expected.owner, expected.id)?
            .checked_faction_abandon(expected, current_player, quest)
    }
}

#[test]
fn detached_candidate_is_not_a_committed_abandon_receipt() {
    let store = Uncommitted(MemoryCharacterRepository::default());
    let row = store.create(role(1, false)).unwrap();
    assert_eq!(
        FactionAbandonService::new(&store).abandon_trusted(
            owner(),
            version(&row),
            context(&row),
            &body(3868)
        ),
        Err(ErrorCode::CommitOutcomeUnknown)
    );
    assert_eq!(store.load(owner(), id(1)).unwrap(), row);
}
