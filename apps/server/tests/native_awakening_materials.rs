use dof100_domain::{
    AccountId, Character, CharacterId, Inventory, InventoryRules, ItemId, NativeBagState,
    NativeStack,
};
use dof100_server::{
    AWAKENING_MATERIAL_GATES, AWAKENING_MATERIAL_REQUIREMENTS, AwakeningMaterialService, ErrorCode,
    TrustedAwakeningMaterialState,
};
use dof100_storage::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, VersionedCharacter,
};
use std::{collections::BTreeMap, num::NonZeroU64};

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
    InventoryRules::new(
        16,
        [3034, 3035, 3155, 3150].map(|n| (item(n), i32::MAX as u64)),
    )
    .unwrap()
}

const FULL: &[(u16, u32, u64)] = &[
    (364, 3034, 1300),
    (365, 3035, 1000),
    (141, 3155, 70),
    (121, 3150, 100),
    (153, 3155, 80),
];

fn role(which: u64, level: u8, gold: u64, rows: &[(u16, u32, u64)], locks: &[u16]) -> Character {
    let stacks: Vec<_> = rows
        .iter()
        .map(|&(slot, template, quantity)| NativeStack {
            slot,
            item: item(template),
            quantity,
        })
        .collect();
    let mut counts = BTreeMap::new();
    for stack in &stacks {
        *counts.entry(stack.item).or_insert(0_u64) += stack.quantity;
    }
    let inventory = Inventory::from_counts(&rules(), counts).unwrap();
    let mut c = Character::restore_with_inventory(
        id(which),
        owner(1),
        "合成材料".into(),
        level,
        gold,
        inventory,
    )
    .unwrap();
    c.initialize_native_bag(
        NativeBagState::restore(8, stacks, locks.iter().copied(), [], NonZeroU64::MIN).unwrap(),
    )
    .unwrap();
    c
}

fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}

fn state<'a>(
    row: &VersionedCharacter,
    job: u8,
    grow_type: u8,
    accepted: &'a [u16],
    completed: &'a [u16],
) -> TrustedAwakeningMaterialState<'a> {
    TrustedAwakeningMaterialState {
        version: version(row),
        job,
        grow_type,
        accepted,
        effective_completed: completed,
    }
}

#[test]
fn exact_sixteen_gates_and_actual_saved_materials() {
    let expected = [
        (156, 4, 4),
        (903, 1, 4),
        (909, 1, 3),
        (914, 1, 1),
        (919, 1, 2),
        (925, 2, 2),
        (930, 2, 1),
        (936, 2, 3),
        (942, 2, 4),
        (948, 3, 1),
        (957, 3, 2),
        (967, 3, 3),
        (974, 0, 1),
        (981, 0, 2),
        (988, 0, 3),
        (995, 0, 4),
    ];
    assert_eq!(AWAKENING_MATERIAL_GATES.len(), expected.len());
    assert_eq!(
        AWAKENING_MATERIAL_REQUIREMENTS,
        &[(3034, 1000), (3035, 1000), (3155, 100), (3150, 100)]
    );
    let store = MemoryCharacterRepository::default();
    let svc = AwakeningMaterialService::new(&store);
    for (gate, (quest, job, branch)) in AWAKENING_MATERIAL_GATES.iter().zip(expected) {
        assert_eq!((gate.quest, gate.job, gate.branch), (quest, job, branch));
        let row = store
            .create(role(u64::from(quest), 50, 200, FULL, &[]))
            .unwrap();
        let report = svc
            .inspect_trusted(
                owner(1),
                version(&row),
                state(&row, job, branch, &[quest], &[3427]),
                quest,
            )
            .unwrap();
        assert_eq!(report.version, version(&row));
        assert_eq!(report.missing_mask, 0);
        let preview = report.cost_preview.unwrap();
        assert_eq!((preview.gold_before, preview.gold_after), (200, 200));
        assert_eq!(
            preview
                .debits
                .iter()
                .map(|d| (d.slot, d.quantity_before - d.quantity_after))
                .collect::<Vec<_>>(),
            vec![(364, 1000), (365, 1000), (153, 80), (141, 20), (121, 100)]
        );
        assert_eq!(store.load(owner(1), row.state.id()).unwrap(), row);
    }
}

#[test]
fn original_class_stage_level_prerequisite_and_acceptance() {
    let store = MemoryCharacterRepository::default();
    let svc = AwakeningMaterialService::new(&store);
    let row = store.create(role(1, 50, 100, FULL, &[])).unwrap();
    for bad in [
        state(&row, 1, 1, &[974], &[3427]),
        state(&row, 0, 2, &[974], &[3427]),
        state(&row, 0, 17, &[974], &[3427]),
        state(&row, 0, 1, &[], &[3427]),
        state(&row, 0, 1, &[974], &[]),
        state(&row, 0, 1, &[974], &[3427, 974]),
    ] {
        assert_eq!(
            svc.inspect_trusted(owner(1), version(&row), bad, 974),
            Err(ErrorCode::EligibilityRequired)
        );
    }
    let low = store.create(role(2, 49, 100, FULL, &[])).unwrap();
    assert_eq!(
        svc.inspect_trusted(
            owner(1),
            version(&low),
            state(&low, 0, 1, &[974], &[3427]),
            974
        ),
        Err(ErrorCode::EligibilityRequired)
    );
    for unsupported in [649, 6420, 12313, 999] {
        assert_eq!(
            svc.inspect_trusted(
                owner(1),
                version(&row),
                state(&row, 0, 1, &[unsupported], &[3427]),
                unsupported
            ),
            Err(ErrorCode::Unavailable)
        );
    }
}

#[test]
fn lock_aware_missing_mask_never_proposes_partial_debit() {
    let store = MemoryCharacterRepository::default();
    let row = store.create(role(1, 50, 200, FULL, &[153, 365])).unwrap();
    let report = AwakeningMaterialService::new(&store)
        .inspect_trusted(
            owner(1),
            version(&row),
            state(&row, 0, 1, &[974], &[3427]),
            974,
        )
        .unwrap();
    assert_eq!(report.missing_mask, 0b0110);
    assert_eq!(report.cost_preview, None);
    assert_eq!(store.load(owner(1), id(1)).unwrap(), row);
}

#[test]
fn wrong_identity_stale_version_legacy_bag_and_wallet_overflow() {
    let store = MemoryCharacterRepository::default();
    let svc = AwakeningMaterialService::new(&store);
    let row = store.create(role(1, 50, 200, FULL, &[])).unwrap();
    let proof = state(&row, 0, 1, &[974], &[3427]);
    assert_eq!(
        svc.inspect_trusted(owner(2), version(&row), proof, 974),
        Err(ErrorCode::CharacterUnavailable)
    );
    let wrong = TrustedAwakeningMaterialState {
        version: CharacterVersion {
            id: id(2),
            ..version(&row)
        },
        ..proof
    };
    assert_eq!(
        svc.inspect_trusted(owner(1), version(&row), wrong, 974),
        Err(ErrorCode::CharacterUnavailable)
    );
    let updated = store.save(row.revision, row.state.clone()).unwrap();
    assert_eq!(
        svc.inspect_trusted(owner(1), version(&row), proof, 974),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(store.load(owner(1), id(1)).unwrap(), updated);
    let legacy = store
        .create(Character::restore(id(2), owner(1), "旧角色".into(), 50, 0).unwrap())
        .unwrap();
    assert_eq!(
        svc.inspect_trusted(
            owner(1),
            version(&legacy),
            state(&legacy, 0, 1, &[974], &[3427]),
            974
        ),
        Err(ErrorCode::Unavailable)
    );
    let wide = store
        .create(role(3, 50, i32::MAX as u64 + 1, FULL, &[]))
        .unwrap();
    assert_eq!(
        svc.inspect_trusted(
            owner(1),
            version(&wide),
            state(&wide, 0, 1, &[974], &[3427]),
            974
        ),
        Err(ErrorCode::Overflow)
    );
}

#[cfg(unix)]
#[test]
fn snapshot_reopen_retains_actual_slots_locks_and_read_only_projection() {
    use dof100_domain::QuestCatalog;
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let path = std::env::temp_dir().join(format!(
        "dof100-awakening-materials-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let rules = rules();
    let quests = QuestCatalog::new([]).unwrap();
    let codec = || SnapshotCodec::new(NonZeroU64::MIN, &rules, &quests);
    let store = SnapshotFileRepository::create(&path, codec()).unwrap();
    let row = store.create(role(1, 50, 200, FULL, &[153])).unwrap();
    let s = state(&row, 0, 1, &[974], &[3427]);
    let before = AwakeningMaterialService::new(&store)
        .inspect_trusted(owner(1), version(&row), s, 974)
        .unwrap();
    assert_eq!(before.missing_mask, 0b0100);
    assert_eq!(store.load(owner(1), id(1)).unwrap(), row);
    drop(store);
    let reopened = SnapshotFileRepository::open(&path, codec()).unwrap();
    let after = AwakeningMaterialService::new(&reopened)
        .inspect_trusted(owner(1), version(&row), s, 974)
        .unwrap();
    assert_eq!(after, before);
    assert_eq!(reopened.load(owner(1), id(1)).unwrap(), row);
    drop(reopened);
    fs::remove_dir_all(path).unwrap();
}
