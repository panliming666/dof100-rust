use dof100_domain::{
    AccountId, Character, CharacterId, Inventory, InventoryRules, ItemId, NativeBagState,
    NativeStack,
};
use dof100_server::{
    ErrorCode, NativeCollectionQuestState, NativeCollectionService,
    SUPPORTED_NATIVE_COLLECTION_QUESTS,
};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterRepository, CharacterVersion, MemoryCharacterRepository,
    StoreError, VersionedCharacter,
};
use std::{
    num::NonZeroU64,
    sync::atomic::{AtomicUsize, Ordering},
};

fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn item(n: u32) -> ItemId {
    ItemId::new(u64::from(n)).unwrap()
}

fn rules() -> InventoryRules {
    InventoryRules::new(16, (3033..=3037).map(|n| (item(n), i32::MAX as u64))).unwrap()
}

fn role(
    who: u64,
    which: u64,
    level: u8,
    gold: u64,
    cubes: &[(u32, u64)],
    locks: &[u16],
) -> Character {
    let stacks: Vec<_> = cubes
        .iter()
        .map(|&(template, quantity)| NativeStack {
            slot: (template - 3033) as u16 + 363,
            item: item(template),
            quantity,
        })
        .collect();
    let inventory =
        Inventory::from_counts(&rules(), stacks.iter().map(|r| (r.item, r.quantity))).unwrap();
    let mut character = Character::restore_with_inventory(
        id(which),
        owner(who),
        "合成原版晶块".into(),
        level,
        gold,
        inventory,
    )
    .unwrap();
    character
        .initialize_native_bag(
            NativeBagState::restore(0, stacks, locks.iter().copied(), [], NonZeroU64::MIN).unwrap(),
        )
        .unwrap();
    character
}

fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}

fn evidence<'a>(
    row: &VersionedCharacter,
    accepted: &'a [u16],
    completed: &'a [u16],
) -> NativeCollectionQuestState<'a> {
    NativeCollectionQuestState {
        version: version(row),
        accepted,
        effective_completed: completed,
    }
}

const FULL_CUBES: &[(u32, u64)] = &[
    (3033, 2000),
    (3034, 2000),
    (3035, 2000),
    (3036, 2000),
    (3037, 2000),
];

#[test]
fn exact_seven_original_gates_and_supported_native_cubes() {
    let specs = [
        (649, 60, 674, 150000, vec![(3033, 1000), (3036, 1000)]),
        (650, 65, 675, 400000, vec![(3034, 1000), (3035, 1000)]),
        (676, 60, 649, 0, vec![(3037, 100)]),
        (677, 65, 650, 0, vec![(3037, 200)]),
        (2711, 90, 2636, 0, vec![(3037, 300)]),
        (3209, 29, 3208, 0, vec![(3037, 100)]),
        (3270, 38, 3269, 0, vec![(3037, 20)]),
    ];
    assert_eq!(
        SUPPORTED_NATIVE_COLLECTION_QUESTS,
        specs
            .iter()
            .map(|spec| spec.0)
            .collect::<Vec<_>>()
            .as_slice()
    );
    let store = MemoryCharacterRepository::default();
    let svc = NativeCollectionService::new(&store);
    for (quest, level, predecessor, gold_cost, costs) in specs {
        let ready = store
            .create(role(1, u64::from(quest), level, 1000000, FULL_CUBES, &[]))
            .unwrap();
        let report = svc
            .inspect_trusted(
                owner(1),
                version(&ready),
                evidence(&ready, &[quest], &[predecessor]),
                quest,
            )
            .unwrap();
        assert_eq!(report.quest, quest);
        assert_eq!(report.version, version(&ready));
        assert_eq!(report.missing_mask, 0);
        let preview = report.cost_preview.unwrap();
        assert_eq!(preview.gold_before - preview.gold_after, gold_cost);
        assert_eq!(
            preview
                .debits
                .iter()
                .map(|d| (d.item.get(), d.quantity_before - d.quantity_after))
                .collect::<Vec<_>>(),
            costs
        );
        assert_eq!(store.load(owner(1), ready.state.id()).unwrap(), ready);

        let low = store
            .create(role(
                1,
                u64::from(quest) + 10000,
                level - 1,
                1000000,
                FULL_CUBES,
                &[],
            ))
            .unwrap();
        assert_eq!(
            svc.inspect_trusted(
                owner(1),
                version(&low),
                evidence(&low, &[quest], &[predecessor]),
                quest
            ),
            Err(ErrorCode::EligibilityRequired)
        );
        for (accepted, completed) in [
            (&[][..], &[predecessor][..]),
            (&[quest][..], &[][..]),
            (&[quest][..], &[predecessor, quest][..]),
        ] {
            assert_eq!(
                svc.inspect_trusted(
                    owner(1),
                    version(&ready),
                    evidence(&ready, accepted, completed),
                    quest
                ),
                Err(ErrorCode::EligibilityRequired)
            );
        }
        assert_eq!(store.load(owner(1), ready.state.id()).unwrap(), ready);
    }
}

#[test]
fn current_saved_wallet_quantities_and_locks_drive_native_mask() {
    let store = MemoryCharacterRepository::default();
    let row = store
        .create(role(
            1,
            1,
            60,
            149999,
            &[(3033, 1000), (3036, 1000)],
            &[366],
        ))
        .unwrap();
    let svc = NativeCollectionService::new(&store);
    let report = svc
        .inspect_trusted(owner(1), version(&row), evidence(&row, &[649], &[674]), 649)
        .unwrap();
    assert_eq!(report.missing_mask, 0b101);
    assert_eq!(report.cost_preview, None);
    assert_eq!(store.load(owner(1), id(1)).unwrap(), row);
}

#[test]
fn actual_new_lock_revision_invalidates_prior_quest_view() {
    let store = MemoryCharacterRepository::default();
    let row = store
        .create(role(1, 1, 60, 150000, &[(3033, 1000), (3036, 1000)], &[]))
        .unwrap();
    let svc = NativeCollectionService::new(&store);
    let before = svc
        .inspect_trusted(owner(1), version(&row), evidence(&row, &[649], &[674]), 649)
        .unwrap();
    assert_eq!(before.missing_mask, 0);
    let updated = store
        .set_native_slot_lock(version(&row), 363, true)
        .unwrap();
    assert_eq!(
        svc.inspect_trusted(owner(1), version(&row), evidence(&row, &[649], &[674]), 649),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(
        svc.inspect_trusted(
            owner(1),
            version(&updated),
            evidence(&row, &[649], &[674]),
            649
        ),
        Err(ErrorCode::Conflict)
    );
    let after = svc
        .inspect_trusted(
            owner(1),
            version(&updated),
            evidence(&updated, &[649], &[674]),
            649,
        )
        .unwrap();
    assert_eq!(after.missing_mask, 0b10);
    assert_eq!(after.cost_preview, None);
    assert_eq!(store.load(owner(1), id(1)).unwrap(), updated);
}

#[test]
fn report_uses_current_native_role_not_another_account_or_role() {
    let store = MemoryCharacterRepository::default();
    let row = store
        .create(role(1, 1, 60, 150000, &[(3033, 1000), (3036, 1000)], &[]))
        .unwrap();
    let other = store
        .create(role(2, 2, 99, 1000000, FULL_CUBES, &[]))
        .unwrap();
    let same_account = store
        .create(role(1, 3, 99, 1000000, FULL_CUBES, &[]))
        .unwrap();
    let svc = NativeCollectionService::new(&store);
    assert_eq!(
        svc.inspect_trusted(owner(2), version(&row), evidence(&row, &[649], &[674]), 649),
        Err(ErrorCode::CharacterUnavailable)
    );
    for wrong in [other, same_account] {
        assert_eq!(
            svc.inspect_trusted(
                owner(1),
                version(&row),
                evidence(&wrong, &[649], &[674]),
                649
            ),
            Err(ErrorCode::CharacterUnavailable)
        );
    }
    assert_eq!(store.load(owner(1), id(1)).unwrap(), row);
}

#[test]
fn missing_native_bag_and_unknown_or_unsupported_owner_never_fake_empty() {
    let store = MemoryCharacterRepository::default();
    let legacy = store
        .create(Character::restore(id(1), owner(1), "旧袋".into(), 60, 150000).unwrap())
        .unwrap();
    let svc = NativeCollectionService::new(&store);
    assert_eq!(
        svc.inspect_trusted(
            owner(1),
            version(&legacy),
            evidence(&legacy, &[649], &[674]),
            649
        ),
        Err(ErrorCode::Unavailable)
    );
    let row = store
        .create(role(1, 2, 100, 1000000, FULL_CUBES, &[]))
        .unwrap();
    for quest in [2636, 5654, 20738, 4745, 156] {
        assert_eq!(
            svc.inspect_trusted(
                owner(1),
                version(&row),
                evidence(&row, &[quest], &[]),
                quest
            ),
            Err(ErrorCode::Unavailable)
        );
    }
    assert_eq!(
        svc.inspect_trusted(
            owner(1),
            version(&row),
            evidence(&row, &[65500], &[]),
            65500
        ),
        Err(ErrorCode::InvalidCommand)
    );
    assert_eq!(store.load(owner(1), id(1)).unwrap(), legacy);
}

#[test]
fn wider_synthetic_wallet_is_not_truncated_to_original_gold() {
    let store = MemoryCharacterRepository::default();
    let row = store
        .create(role(1, 1, 60, i32::MAX as u64 + 1, FULL_CUBES, &[]))
        .unwrap();
    let svc = NativeCollectionService::new(&store);
    assert_eq!(
        svc.inspect_trusted(owner(1), version(&row), evidence(&row, &[649], &[674]), 649),
        Err(ErrorCode::Overflow)
    );
    assert_eq!(store.load(owner(1), id(1)).unwrap(), row);
}

struct ReadSpy {
    store: MemoryCharacterRepository,
    loads: AtomicUsize,
}

impl CharacterRepository for ReadSpy {
    fn create(&self, _state: Character) -> Result<VersionedCharacter, StoreError> {
        panic!("read service must not create");
    }
    fn load(&self, owner: AccountId, id: CharacterId) -> Result<VersionedCharacter, StoreError> {
        self.loads.fetch_add(1, Ordering::Relaxed);
        self.store.load(owner, id)
    }
    fn save(
        &self,
        _expected_revision: u64,
        _state: Character,
    ) -> Result<VersionedCharacter, StoreError> {
        panic!("read service must not save");
    }
}

#[test]
fn rejected_caller_does_not_read_store_and_read_preview_does_not_save() {
    let store = ReadSpy {
        store: MemoryCharacterRepository::default(),
        loads: AtomicUsize::new(0),
    };
    let row = store
        .store
        .create(role(1, 1, 60, 150000, FULL_CUBES, &[]))
        .unwrap();
    let svc = NativeCollectionService::new(&store);
    assert_eq!(
        svc.inspect_trusted(owner(2), version(&row), evidence(&row, &[649], &[674]), 649),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(store.loads.load(Ordering::Relaxed), 0);
    assert!(
        svc.inspect_trusted(owner(1), version(&row), evidence(&row, &[649], &[674]), 649)
            .unwrap()
            .cost_preview
            .is_some()
    );
    assert_eq!(store.loads.load(Ordering::Relaxed), 1);
    assert_eq!(store.store.load(owner(1), id(1)).unwrap(), row);
}

#[cfg(unix)]
#[test]
fn snapshot_repository_reopens_actual_native_bag_without_projection_writes() {
    use dof100_domain::QuestCatalog;
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    let path = std::env::temp_dir().join(format!(
        "dof100-native-collection-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let rules = rules();
    let synthetic_quests = QuestCatalog::new([]).unwrap();
    let codec = || SnapshotCodec::new(NonZeroU64::MIN, &rules, &synthetic_quests);
    let store = SnapshotFileRepository::create(&path, codec()).unwrap();
    let row = store
        .create(role(
            1,
            1,
            60,
            150000,
            &[(3033, 1000), (3036, 1000)],
            &[366],
        ))
        .unwrap();
    let before = NativeCollectionService::new(&store)
        .inspect_trusted(owner(1), version(&row), evidence(&row, &[649], &[674]), 649)
        .unwrap();
    assert_eq!(before.missing_mask, 0b100);
    assert_eq!(before.cost_preview, None);
    assert_eq!(store.load(owner(1), id(1)).unwrap(), row);
    drop(store);
    let reopened = SnapshotFileRepository::open(&path, codec()).unwrap();
    assert_eq!(reopened.load(owner(1), id(1)).unwrap(), row);
    let after = NativeCollectionService::new(&reopened)
        .inspect_trusted(owner(1), version(&row), evidence(&row, &[649], &[674]), 649)
        .unwrap();
    assert_eq!(after, before);
    assert_eq!(reopened.load(owner(1), id(1)).unwrap(), row);
    drop(reopened);
    fs::remove_dir_all(path).unwrap();
}
