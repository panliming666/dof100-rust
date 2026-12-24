use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, FatigueDay, FatigueState, Inventory,
    InventoryRules, ItemId, NATIVE_SORT_MERGE_MATERIALS, NativeBagState,
    NativeMaterialTripleEvidence, NativeSortCategory, NativeSortEvidence, NativeSortRequest,
    NativeStack, NativeTitleInstance, NativeWearState, SeriaOffer, TITLE_ITEM,
};
use dof100_server::{
    ErrorCode as E, NativeMaterialSortResult, NativeMaterialSortService, NativeSortContext,
    NativeSortService, TrustedNativeMaterialMergeEvidence, TrustedNativeSortEvidence,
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

const MATERIALS: NativeSortRequest = NativeSortRequest {
    list: 0,
    category: 3,
    order: 0,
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
fn stack(slot: u16, n: u32, quantity: u64) -> NativeStack {
    NativeStack {
        slot,
        item: item(n),
        quantity,
    }
}
fn rules() -> InventoryRules {
    InventoryRules::new(
        128,
        SeriaOffer::ITEMS
            .into_iter()
            .map(|n| (item(n), SeriaOffer::lookup(n).unwrap().stack_limit))
            .chain([(item(3019), i32::MAX as u64)]),
    )
    .unwrap()
}
fn role(n: u64, mut stacks: Vec<NativeStack>, locks: Vec<u16>) -> Character {
    stacks.insert(1.min(stacks.len()), stack(3, 1106, 2));
    stacks.push(stack(9, TITLE_ITEM, 1));
    let mut counts = BTreeMap::<ItemId, u64>::new();
    for s in &stacks {
        *counts.entry(s.item).or_default() += s.quantity;
    }
    let mut c = Character::restore_with_inventory(
        id(n),
        owner(1),
        format!("merge{n}"),
        60,
        99,
        Inventory::from_counts(&rules(), counts).unwrap(),
    )
    .unwrap();
    c.initialize_native_bag(
        NativeBagState::restore(
            8,
            stacks,
            locks,
            [EquipmentInstance { slot: 9, id: nz(1) }],
            nz(3),
        )
        .unwrap(),
    )
    .unwrap();
    c.initialize_native_wear(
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
    c.initialize_fatigue(
        FatigueState::restore(156, 20, Some(FatigueDay::from_ordinal(1)), [nz(5)]).unwrap(),
    )
    .unwrap();
    c
}
fn key(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn ctx(row: &VersionedCharacter) -> NativeSortContext {
    NativeSortContext {
        selected: Some(key(row)),
        current_player: true,
        town: true,
    }
}
fn evidence(row: &VersionedCharacter) -> TrustedNativeMaterialMergeEvidence {
    TrustedNativeMaterialMergeEvidence {
        scope: TrustedNativeSortEvidence {
            character: key(row),
            category: NativeSortCategory::Materials,
            metadata: NativeSortEvidence::ConfirmedAbsent,
            references: NativeSortEvidence::ConfirmedAbsent,
        },
        triples: NativeMaterialTripleEvidence::ConfirmedExact,
    }
}
fn merge(
    store: &impl CharacterRepository,
    row: &VersionedCharacter,
) -> Result<NativeMaterialSortResult, E> {
    NativeMaterialSortService::new(store).sort_merge_trusted(
        row.state.owner(),
        ctx(row),
        MATERIALS,
        Some(evidence(row)),
    )
}
fn read(store: &impl CharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn rows(row: &VersionedCharacter) -> &[NativeStack] {
    row.state.native_bag().unwrap().stacks()
}
fn conserved(before: &VersionedCharacter, after: &VersionedCharacter) {
    assert_eq!(before.state.inventory(), after.state.inventory());
    assert_eq!(before.state.gold(), after.state.gold());
    assert_eq!(before.state.quests(), after.state.quests());
    assert_eq!(before.state.fatigue(), after.state.fatigue());
    assert_eq!(before.state.native_wear(), after.state.native_wear());
    let a = before.state.native_bag().unwrap();
    let b = after.state.native_bag().unwrap();
    assert_eq!(a.next_instance(), b.next_instance());
    assert_eq!(
        a.locked_slots().collect::<Vec<_>>(),
        b.locked_slots().collect::<Vec<_>>()
    );
    assert_eq!(
        a.equipment_instances().collect::<Vec<_>>(),
        b.equipment_instances().collect::<Vec<_>>()
    );
    b.verify_inventory(after.state.inventory()).unwrap();
}

#[test]
fn all_four_oracle_verified_templates_merge_six_twenty_four_without_losing_quantity() {
    let store = MemoryCharacterRepository::default();
    for (n, template) in NATIVE_SORT_MERGE_MATERIALS.into_iter().enumerate() {
        let before = store
            .create(role(
                n as u64 + 1,
                vec![stack(121, template, 6), stack(122, template, 24)],
                vec![],
            ))
            .unwrap();
        // Old strict API remains unchanged: repeated material was and is rejected here.
        assert_eq!(
            NativeSortService::new(&store).sort_trusted(
                before.state.owner(),
                ctx(&before),
                MATERIALS,
                Some(evidence(&before).scope)
            ),
            Err(E::InvalidCommand)
        );
        let result = merge(&store, &before).unwrap();
        assert!(result.merged() && result.changed());
        assert_eq!(result.character().revision, 1);
        assert_eq!(result.changes().len(), 2);
        assert_eq!(result.changes()[0].before, stack(121, template, 6));
        assert_eq!(result.changes()[0].after, Some(stack(121, template, 30)));
        assert_eq!(result.changes()[1].after, None);
        assert_eq!(
            rows(result.character()),
            &[
                stack(3, 1106, 2),
                stack(9, TITLE_ITEM, 1),
                stack(121, template, 30)
            ]
        );
        conserved(&before, result.character());
        assert_eq!(read(&store, &before), *result.character());
        let again = merge(&store, result.character()).unwrap();
        assert!(!again.changed() && !again.merged());
        assert_eq!(again.character(), result.character());
        assert_eq!(merge(&store, &before), Err(E::Conflict));
    }
}

#[test]
fn partial_cap_remainder_stable_vec_order_locks_and_repeat_equal_original() {
    let store = MemoryCharacterRepository::default();
    let before = store
        .create(role(
            1,
            vec![
                stack(129, 2680314, 5),
                stack(126, 2680313, 24),
                stack(121, 2680313, 6),
                stack(124, 2680313, 10),
                stack(130, 2680314, 998),
            ],
            vec![122, 124],
        ))
        .unwrap();
    let result = merge(&store, &before).unwrap();
    let after = result.character();
    assert!(result.changed() && result.merged());
    assert_eq!(
        rows(after),
        &[
            stack(3, 1106, 2),
            stack(124, 2680313, 10),
            stack(9, TITLE_ITEM, 1),
            stack(121, 2680313, 30),
            stack(123, 2680314, 1000),
            stack(125, 2680314, 3),
        ]
    );
    assert_eq!(result.changes()[0].after, Some(stack(121, 2680313, 30)));
    assert_eq!(result.changes()[1].after, None);
    assert_eq!(result.changes()[2].after, Some(stack(123, 2680314, 1000)));
    assert_eq!(result.changes()[3].after, Some(stack(125, 2680314, 3)));
    conserved(&before, after);
    let replay = merge(&store, after).unwrap();
    assert!(!replay.changed() && !replay.merged());
    assert_eq!(replay.character(), after);
}

#[test]
fn full_stacks_and_locked_copy_do_not_force_commit_or_merge() {
    let store = MemoryCharacterRepository::default();
    let before = store
        .create(role(
            1,
            vec![
                stack(121, 2680328, 1000),
                stack(122, 2680328, 1000),
                stack(123, 2680328, 6),
            ],
            vec![123],
        ))
        .unwrap();
    let result = merge(&store, &before).unwrap();
    assert!(!result.changed() && !result.merged());
    assert_eq!(result.character(), &before);
    assert!(result.changes().is_empty());
    assert_eq!(read(&store, &before), before);
    // With no quantity merge, original Vec order is preserved while applying plain destination map.
    let other = store
        .create(role(
            2,
            vec![stack(124, 2680329, 1000), stack(126, 2680329, 1000)],
            vec![],
        ))
        .unwrap();
    let moved = merge(&store, &other).unwrap();
    assert!(moved.changed() && !moved.merged());
    assert_eq!(
        rows(moved.character()),
        &[
            stack(121, 2680329, 1000),
            stack(3, 1106, 2),
            stack(122, 2680329, 1000),
            stack(9, TITLE_ITEM, 1)
        ]
    );
    conserved(&other, moved.character());
}

#[test]
fn absent_proof_not_inferred_and_unknown_duplicate_template_rejected() {
    let store = MemoryCharacterRepository::default();
    let row = store
        .create(role(
            1,
            vec![stack(121, 2680313, 6), stack(122, 2680313, 24)],
            vec![],
        ))
        .unwrap();
    let other = store
        .create(role(
            2,
            vec![stack(121, 3019, 6), stack(122, 3019, 24)],
            vec![],
        ))
        .unwrap();
    let svc = NativeMaterialSortService::new(&store);
    let who = row.state.owner();
    let proof = evidence(&row);
    assert_eq!(
        svc.sort_merge_trusted(who, ctx(&row), MATERIALS, None),
        Err(E::EligibilityRequired)
    );
    for bad in [
        TrustedNativeMaterialMergeEvidence {
            triples: NativeMaterialTripleEvidence::Unknown,
            ..proof
        },
        TrustedNativeMaterialMergeEvidence {
            triples: NativeMaterialTripleEvidence::ExtendedOrUnsupported,
            ..proof
        },
        TrustedNativeMaterialMergeEvidence {
            scope: TrustedNativeSortEvidence {
                metadata: NativeSortEvidence::PresentUnsupported,
                ..proof.scope
            },
            ..proof
        },
        TrustedNativeMaterialMergeEvidence {
            scope: TrustedNativeSortEvidence {
                references: NativeSortEvidence::Unknown,
                ..proof.scope
            },
            ..proof
        },
        TrustedNativeMaterialMergeEvidence {
            scope: TrustedNativeSortEvidence {
                character: CharacterVersion {
                    revision: 1,
                    ..proof.scope.character
                },
                ..proof.scope
            },
            ..proof
        },
    ] {
        assert_eq!(
            svc.sort_merge_trusted(who, ctx(&row), MATERIALS, Some(bad)),
            Err(E::EligibilityRequired)
        );
    }
    assert_eq!(
        svc.sort_merge_trusted(owner(2), ctx(&row), MATERIALS, Some(proof)),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(
        svc.sort_merge_trusted(
            who,
            NativeSortContext {
                town: false,
                ..ctx(&row)
            },
            MATERIALS,
            Some(proof)
        ),
        Err(E::EligibilityRequired)
    );
    for request in [
        NativeSortRequest {
            list: 2,
            ..MATERIALS
        },
        NativeSortRequest {
            category: 2,
            ..MATERIALS
        },
        NativeSortRequest {
            order: 1,
            ..MATERIALS
        },
    ] {
        assert_eq!(
            svc.sort_merge_trusted(who, ctx(&row), request, Some(proof)),
            Err(E::InvalidCommand)
        );
    }
    assert_eq!(merge(&store, &other), Err(E::InvalidCommand));
    assert_eq!(read(&store, &row), row);
    assert_eq!(read(&store, &other), other);
}

#[test]
fn concurrent_changed_merges_commit_only_one_and_preserve_full_state() {
    let store = MemoryCharacterRepository::default();
    let row = store
        .create(role(
            1,
            vec![stack(121, 2680314, 998), stack(122, 2680314, 5)],
            vec![],
        ))
        .unwrap();
    let gate = Barrier::new(2);
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| {
            gate.wait();
            merge(&store, &row)
        });
        let b = s.spawn(|| {
            gate.wait();
            merge(&store, &row)
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results.iter().filter(|r| **r == Err(E::Conflict)).count(),
        1
    );
    let actual = read(&store, &row);
    assert_eq!(actual.revision, 1);
    assert_eq!(
        results
            .into_iter()
            .find_map(Result::ok)
            .unwrap()
            .character(),
        &actual
    );
    conserved(&row, &actual);
}

struct Uncertain {
    row: VersionedCharacter,
    calls: AtomicUsize,
}
impl CharacterRepository for Uncertain {
    fn create(&self, _: Character) -> Result<VersionedCharacter, StoreError> {
        panic!("not called")
    }
    fn load(&self, _: AccountId, _: CharacterId) -> Result<VersionedCharacter, StoreError> {
        Ok(self.row.clone())
    }
    fn save(&self, _: u64, _: Character) -> Result<VersionedCharacter, StoreError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Err(StoreError::CommitOutcomeUnknown)
    }
}
#[test]
fn unknown_commit_no_receipt_and_no_retry() {
    let fake = Uncertain {
        row: VersionedCharacter {
            state: role(
                1,
                vec![stack(121, 2680313, 6), stack(122, 2680313, 24)],
                vec![],
            ),
            revision: 0,
        },
        calls: AtomicUsize::new(0),
    };
    assert_eq!(merge(&fake, &fake.row), Err(E::CommitOutcomeUnknown));
    assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
}

#[cfg(unix)]
#[test]
fn actual_file_failure_retry_and_reopen_preserve_exact_compacted_vec() {
    use dof100_domain::QuestCatalog;
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let path = std::env::temp_dir().join(format!(
        "dof100-native-material-sort-{}-{}",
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
    let row = store
        .create(role(
            1,
            vec![stack(121, 2680314, 998), stack(122, 2680314, 5)],
            vec![],
        ))
        .unwrap();
    fs::write(path.join("characters.pending"), b"synthetic failure").unwrap();
    assert_eq!(merge(&store, &row), Err(E::Unavailable));
    assert_eq!(read(&store, &row), row);
    fs::remove_file(path.join("characters.pending")).unwrap();
    let saved = merge(&store, &row).unwrap();
    assert!(saved.merged());
    drop(store);
    let reopened = SnapshotFileRepository::open(&path, codec()).unwrap();
    assert_eq!(read(&reopened, &row), *saved.character());
    assert!(!merge(&reopened, saved.character()).unwrap().changed());
    conserved(&row, saved.character());
    drop(reopened);
    fs::remove_dir_all(path).unwrap();
}
