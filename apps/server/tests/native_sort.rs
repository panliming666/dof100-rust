use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, FatigueDay, FatigueState, Inventory,
    InventoryRules, ItemId, NativeBagState, NativeSortCategory, NativeSortEvidence,
    NativeSortRequest, NativeStack, NativeTitleInstance, NativeWearState, SeriaOffer, TITLE_ITEM,
};
use dof100_server::{
    ErrorCode as E, NativeSortContext, NativeSortResult, NativeSortService,
    TrustedNativeSortEvidence,
};
use dof100_storage::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use std::{
    collections::BTreeMap,
    num::NonZeroU64,
    sync::{
        Barrier,
        atomic::{AtomicUsize, Ordering},
    },
};

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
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
        128,
        SeriaOffer::ITEMS
            .into_iter()
            .map(|n| (item(n), SeriaOffer::lookup(n).unwrap().stack_limit)),
    )
    .unwrap()
}
fn stack(slot: u16, n: u32, quantity: u64) -> NativeStack {
    NativeStack {
        slot,
        item: item(n),
        quantity,
    }
}
const POTIONS: NativeSortRequest = NativeSortRequest {
    list: 0,
    category: 2,
    order: 0,
};
const MATERIALS: NativeSortRequest = NativeSortRequest {
    list: 0,
    category: 3,
    order: 0,
};

fn role(n: u64, duplicate_material: bool) -> Character {
    let mut stacks = vec![
        stack(72, 1112, 2),
        stack(67, 1113, 8),
        stack(104, 1106, 7),
        stack(70, 1106, 3),
        stack(3, 1114, 4),
        stack(9, TITLE_ITEM, 1),
        stack(123, 2680314, 10),
        stack(124, 2680313, 4),
        stack(128, 2680313, 9),
    ];
    if duplicate_material {
        stacks.push(stack(129, 2680313, 1));
    }
    let mut counts = BTreeMap::<ItemId, u64>::new();
    for row in &stacks {
        *counts.entry(row.item).or_default() += row.quantity;
    }
    let mut state = Character::restore_with_inventory(
        id(n),
        owner(1),
        format!("sort{n}"),
        60,
        99,
        Inventory::from_counts(&rules(), counts).unwrap(),
    )
    .unwrap();
    state
        .initialize_native_bag(
            NativeBagState::restore(
                8,
                stacks,
                [65, 67, 121, 124],
                [EquipmentInstance { slot: 9, id: nz(1) }],
                nz(3),
            )
            .unwrap(),
        )
        .unwrap();
    state
        .initialize_native_wear(
            NativeWearState::restore(
                Some(NativeTitleInstance {
                    item: item(TITLE_ITEM),
                    instance: nz(2),
                }),
                false,
            )
            .unwrap(),
        )
        .unwrap();
    state
        .initialize_fatigue(
            FatigueState::restore(156, 20, Some(FatigueDay::from_ordinal(1)), [nz(5)]).unwrap(),
        )
        .unwrap();
    state
}
fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn ctx(row: &VersionedCharacter) -> NativeSortContext {
    NativeSortContext {
        selected: Some(version(row)),
        current_player: true,
        town: true,
    }
}
fn proof(row: &VersionedCharacter, request: NativeSortRequest) -> TrustedNativeSortEvidence {
    TrustedNativeSortEvidence {
        character: version(row),
        category: request.supported_category().unwrap(),
        metadata: NativeSortEvidence::ConfirmedAbsent,
        references: NativeSortEvidence::ConfirmedAbsent,
    }
}
fn sort(
    store: &impl CharacterRepository,
    row: &VersionedCharacter,
    request: NativeSortRequest,
) -> Result<NativeSortResult, E> {
    NativeSortService::new(store).sort_trusted(
        row.state.owner(),
        ctx(row),
        request,
        Some(proof(row, request)),
    )
}
fn read(store: &impl CharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn at(row: &VersionedCharacter, slot: u16) -> Option<(ItemId, u64)> {
    row.state
        .native_bag()
        .unwrap()
        .slot_identity(slot)
        .map(|s| (s.item, s.quantity))
}
fn conserved(a: &VersionedCharacter, b: &VersionedCharacter) {
    assert_eq!(a.state.gold(), b.state.gold());
    assert_eq!(a.state.inventory(), b.state.inventory());
    assert_eq!(a.state.quests(), b.state.quests());
    assert_eq!(a.state.fatigue(), b.state.fatigue());
    assert_eq!(a.state.native_wear(), b.state.native_wear());
    let old = a.state.native_bag().unwrap();
    let new = b.state.native_bag().unwrap();
    assert_eq!(old.next_instance(), new.next_instance());
    assert_eq!(
        old.locked_slots().collect::<Vec<_>>(),
        new.locked_slots().collect::<Vec<_>>()
    );
    assert_eq!(
        old.equipment_instances().collect::<Vec<_>>(),
        new.equipment_instances().collect::<Vec<_>>()
    );
    assert_eq!(
        old.stacks()
            .iter()
            .map(|s| (s.item, s.quantity))
            .collect::<Vec<_>>(),
        new.stacks()
            .iter()
            .map(|s| (s.item, s.quantity))
            .collect::<Vec<_>>()
    );
    new.verify_inventory(b.state.inventory()).unwrap();
}

#[test]
fn original_consumable_order_stable_for_duplicate_template_and_skips_locked_slots() {
    let store = MemoryCharacterRepository::default();
    let before = store.create(role(1, false)).unwrap();
    let result = sort(&store, &before, POTIONS).unwrap();
    let after = result.character();
    assert!(result.changed());
    assert_eq!(result.category(), NativeSortCategory::Consumables);
    assert_eq!(
        result
            .moves()
            .iter()
            .map(|m| (m.before.slot, m.destination))
            .collect::<Vec<_>>(),
        vec![(70, 66), (104, 68), (72, 69)]
    );
    assert_eq!(at(after, 66), Some((item(1106), 3)));
    assert_eq!(at(after, 68), Some((item(1106), 7)));
    assert_eq!(at(after, 69), Some((item(1112), 2)));
    assert_eq!(at(after, 65), None);
    for slot in [3, 9, 67, 123, 124, 128] {
        assert_eq!(at(after, slot), at(&before, slot));
    }
    assert_eq!(after.revision, 1);
    conserved(&before, after);
    assert_eq!(read(&store, &before), *after);
    let repeat = sort(&store, after, POTIONS).unwrap();
    assert!(!repeat.changed());
    assert_eq!(repeat.character(), after);
    assert_eq!(sort(&store, &before, POTIONS), Err(E::Conflict));
}

#[test]
fn material_sort_only_when_no_possible_merge_and_keeps_locked_duplicate() {
    let store = MemoryCharacterRepository::default();
    let initial = store.create(role(1, false)).unwrap();
    let sorted = sort(&store, &initial, MATERIALS).unwrap();
    assert_eq!(sorted.moves().len(), 1);
    assert_eq!(at(sorted.character(), 122), Some((item(2680313), 9)));
    assert_eq!(at(sorted.character(), 124), Some((item(2680313), 4)));
    assert_eq!(at(sorted.character(), 123), Some((item(2680314), 10)));
    assert!(
        !sort(&store, sorted.character(), MATERIALS)
            .unwrap()
            .changed()
    );
    conserved(&initial, sorted.character());
    let duplicate = store.create(role(2, true)).unwrap();
    assert_eq!(sort(&store, &duplicate, MATERIALS), Err(E::InvalidCommand));
    assert_eq!(read(&store, &duplicate), duplicate);
}

#[test]
fn scope_unsupported_routes_and_unknown_records_fail_closed() {
    let store = MemoryCharacterRepository::default();
    let row = store.create(role(1, false)).unwrap();
    let svc = NativeSortService::new(&store);
    let who = row.state.owner();
    let ok = proof(&row, POTIONS);
    assert_eq!(
        svc.sort_trusted(owner(2), ctx(&row), POTIONS, Some(ok)),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(
        svc.sort_trusted(
            who,
            NativeSortContext {
                town: false,
                ..ctx(&row)
            },
            POTIONS,
            Some(ok)
        ),
        Err(E::EligibilityRequired)
    );
    assert_eq!(
        svc.sort_trusted(who, ctx(&row), POTIONS, None),
        Err(E::EligibilityRequired)
    );
    for bad in [
        TrustedNativeSortEvidence {
            metadata: NativeSortEvidence::Unknown,
            ..ok
        },
        TrustedNativeSortEvidence {
            references: NativeSortEvidence::PresentUnsupported,
            ..ok
        },
        TrustedNativeSortEvidence {
            category: NativeSortCategory::Materials,
            ..ok
        },
        TrustedNativeSortEvidence {
            character: CharacterVersion {
                revision: 1,
                ..ok.character
            },
            ..ok
        },
    ] {
        assert_eq!(
            svc.sort_trusted(who, ctx(&row), POTIONS, Some(bad)),
            Err(E::EligibilityRequired)
        );
    }
    for bad in [
        NativeSortRequest { list: 2, ..POTIONS },
        NativeSortRequest {
            category: 1,
            ..POTIONS
        },
        NativeSortRequest {
            order: 1,
            ..POTIONS
        },
        NativeSortRequest {
            category: 10,
            ..POTIONS
        },
    ] {
        assert_eq!(
            svc.sort_trusted(who, ctx(&row), bad, Some(ok)),
            Err(E::InvalidCommand)
        );
    }
    assert_eq!(read(&store, &row), row);
    let legacy = store
        .create(Character::new(id(2), who, "legacy".into()).unwrap())
        .unwrap();
    assert_eq!(sort(&store, &legacy, POTIONS), Err(E::Unavailable));
}

#[test]
fn competing_changed_sorts_commit_exactly_one() {
    let store = MemoryCharacterRepository::default();
    let row = store.create(role(1, false)).unwrap();
    let gate = Barrier::new(2);
    let results = std::thread::scope(|s| {
        let one = s.spawn(|| {
            gate.wait();
            sort(&store, &row, POTIONS)
        });
        let two = s.spawn(|| {
            gate.wait();
            sort(&store, &row, MATERIALS)
        });
        [one.join().unwrap(), two.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results.iter().filter(|r| **r == Err(E::Conflict)).count(),
        1
    );
    let actual = read(&store, &row);
    assert_eq!(actual.revision, 1);
    conserved(&row, &actual);
}

struct UnknownSave {
    row: VersionedCharacter,
    saves: AtomicUsize,
}
impl CharacterRepository for UnknownSave {
    fn create(&self, _: Character) -> Result<VersionedCharacter, StoreError> {
        panic!("not called")
    }
    fn load(&self, _: AccountId, _: CharacterId) -> Result<VersionedCharacter, StoreError> {
        Ok(self.row.clone())
    }
    fn save(&self, _: u64, _: Character) -> Result<VersionedCharacter, StoreError> {
        self.saves.fetch_add(1, Ordering::SeqCst);
        Err(StoreError::CommitOutcomeUnknown)
    }
}

#[test]
fn uncertain_save_is_not_replayed_or_reported_success() {
    let fake = UnknownSave {
        row: VersionedCharacter {
            state: role(1, false),
            revision: 0,
        },
        saves: AtomicUsize::new(0),
    };
    assert_eq!(
        sort(&fake, &fake.row, POTIONS),
        Err(E::CommitOutcomeUnknown)
    );
    assert_eq!(fake.saves.load(Ordering::SeqCst), 1);
}

#[cfg(unix)]
#[test]
fn actual_file_reopen_and_failed_second_write_preserve_prior_sort() {
    use dof100_domain::QuestCatalog;
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let path = std::env::temp_dir().join(format!(
        "dof100-native-sort-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let rules = rules();
    let quests = QuestCatalog::new([]).unwrap();
    let codec = || SnapshotCodec::new(nz(1), &rules, &quests);
    let store = SnapshotFileRepository::create(&path, codec()).unwrap();
    let initial = store.create(role(1, false)).unwrap();
    let sorted = sort(&store, &initial, POTIONS).unwrap();
    let after = sorted.character();
    fs::write(path.join("characters.pending"), b"synthetic failure").unwrap();
    assert_eq!(sort(&store, after, MATERIALS), Err(E::Unavailable));
    assert_eq!(read(&store, after), *after);
    fs::remove_file(path.join("characters.pending")).unwrap();
    drop(store);
    let store = SnapshotFileRepository::open(&path, codec()).unwrap();
    assert_eq!(read(&store, after), *after);
    assert!(!sort(&store, after, POTIONS).unwrap().changed());
    drop(store);
    fs::remove_dir_all(path).unwrap();
}
