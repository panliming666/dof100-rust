use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, ExpectedNativeSlot, FatigueDay,
    FatigueState, Inventory, InventoryRules, ItemId, NativeBagState, NativeDragTripleEvidence,
    NativeMaterialDragProof, NativeMaterialDragRequest, NativeMoveRequest, NativeSortEvidence,
    NativeStack, NativeTitleInstance, NativeWearState, SeriaOffer, TITLE_ITEM,
};
use dof100_server::{
    ErrorCode as E, NativeMaterialDragContext, NativeMaterialDragResult, NativeMaterialDragService,
    NativeMoveContext, NativeMoveService, TrustedNativeMaterialDragEvidence,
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
fn role(n: u64, source: NativeStack, target: NativeStack, locks: Vec<u16>) -> Character {
    let stacks = vec![
        source,
        stack(3, 1106, 2),
        target,
        stack(9, TITLE_ITEM, 1),
        stack(125, 2680329, 4),
    ];
    let mut counts = BTreeMap::<ItemId, u64>::new();
    for row in &stacks {
        *counts.entry(row.item).or_default() += row.quantity;
    }
    let mut c = Character::restore_with_inventory(
        id(n),
        owner(1),
        format!("drag{n}"),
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
fn ctx(row: &VersionedCharacter) -> NativeMaterialDragContext {
    NativeMaterialDragContext {
        selected: Some(key(row)),
        current_player: true,
        town: true,
    }
}
fn req(row: &VersionedCharacter, from: u16, to: u16) -> NativeMaterialDragRequest {
    let bag = row.state.native_bag().unwrap();
    NativeMaterialDragRequest {
        source_list: 0,
        destination_list: 0,
        movement: NativeMoveRequest {
            source: ExpectedNativeSlot {
                slot: from,
                identity: bag.slot_identity(from),
            },
            destination: ExpectedNativeSlot {
                slot: to,
                identity: bag.slot_identity(to),
            },
            quantity: 0,
        },
    }
}
fn proof(
    row: &VersionedCharacter,
    request: NativeMaterialDragRequest,
) -> TrustedNativeMaterialDragEvidence {
    TrustedNativeMaterialDragEvidence {
        character: key(row),
        proof: NativeMaterialDragProof {
            source: request.movement.source,
            destination: request.movement.destination,
            metadata: NativeSortEvidence::ConfirmedAbsent,
            references: NativeSortEvidence::ConfirmedAbsent,
            unknown_container_fields: NativeSortEvidence::ConfirmedAbsent,
            source_triple: NativeDragTripleEvidence::ConfirmedExact,
            destination_triple: NativeDragTripleEvidence::ConfirmedExact,
        },
    }
}
fn drag(
    store: &impl CharacterRepository,
    row: &VersionedCharacter,
    from: u16,
    to: u16,
) -> Result<NativeMaterialDragResult, E> {
    let request = req(row, from, to);
    NativeMaterialDragService::new(store).drag_trusted(
        row.state.owner(),
        ctx(row),
        request,
        Some(proof(row, request)),
    )
}
fn read(store: &impl CharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn rows(row: &VersionedCharacter) -> &[NativeStack] {
    row.state.native_bag().unwrap().stacks()
}
fn conserved(a: &VersionedCharacter, b: &VersionedCharacter) {
    assert_eq!(a.state.inventory(), b.state.inventory());
    assert_eq!(a.state.gold(), b.state.gold());
    assert_eq!(a.state.quests(), b.state.quests());
    assert_eq!(a.state.fatigue(), b.state.fatigue());
    assert_eq!(a.state.native_wear(), b.state.native_wear());
    let a = a.state.native_bag().unwrap();
    let bag = b.state.native_bag().unwrap();
    assert_eq!(a.next_instance(), bag.next_instance());
    assert_eq!(
        a.locked_slots().collect::<Vec<_>>(),
        bag.locked_slots().collect::<Vec<_>>()
    );
    assert_eq!(
        a.equipment_instances().collect::<Vec<_>>(),
        bag.equipment_instances().collect::<Vec<_>>()
    );
    bag.verify_inventory(b.state.inventory()).unwrap();
}

#[test]
fn four_plain_templates_have_actual_six_to_thirty_move_value_and_keep_old_api_separate() {
    let store = MemoryCharacterRepository::default();
    for (i, template) in [2680313, 2680314, 2680328, 2680329].into_iter().enumerate() {
        let row = store
            .create(role(
                i as u64 + 1,
                stack(121, template, 6),
                stack(122, template, 24),
                vec![123],
            ))
            .unwrap();
        let result = drag(&store, &row, 121, 122).unwrap();
        assert!(result.merged());
        assert_eq!(result.outcome().move_value, 6);
        assert_eq!(result.outcome().source.identity, None);
        assert_eq!(result.outcome().destination.identity.unwrap().quantity, 30);
        assert_eq!(
            rows(result.character()),
            &[
                stack(3, 1106, 2),
                stack(9, TITLE_ITEM, 1),
                stack(125, 2680329, 4),
                stack(122, template, 30)
            ]
        );
        assert_eq!(result.character().revision, 1);
        assert_eq!(read(&store, &row), *result.character());
        conserved(&row, result.character());
        assert_eq!(drag(&store, &row, 121, 122), Err(E::Conflict));
        // The old ordinary count0 API still swaps, not implicitly the new trusted merge.
        let old = store
            .create(role(
                i as u64 + 20,
                stack(121, template, 6),
                stack(122, template, 24),
                vec![123],
            ))
            .unwrap();
        let moved = NativeMoveService::new(&store)
            .move_trusted(
                old.state.owner(),
                key(&old),
                NativeMoveContext {
                    owner: old.state.owner(),
                    character: old.state.id(),
                },
                req(&old, 121, 122).movement,
            )
            .unwrap();
        assert_eq!(moved.outcome.move_value, 0);
        assert_eq!(moved.outcome.source.identity.unwrap().quantity, 24);
        assert_eq!(moved.outcome.destination.identity.unwrap().quantity, 6);
    }
}

#[test]
fn bounded_partial_and_full_target_original_swap_fallback() {
    let store = MemoryCharacterRepository::default();
    let before = store
        .create(role(
            1,
            stack(121, 2680313, 5),
            stack(122, 2680313, 998),
            vec![123, 125],
        ))
        .unwrap();
    let partial = drag(&store, &before, 121, 122).unwrap();
    assert!(partial.merged());
    assert_eq!(partial.outcome().move_value, 2);
    assert_eq!(
        rows(partial.character()),
        &[
            stack(3, 1106, 2),
            stack(9, TITLE_ITEM, 1),
            stack(125, 2680329, 4),
            stack(121, 2680313, 3),
            stack(122, 2680313, 1000)
        ]
    );
    conserved(&before, partial.character());
    let full = drag(&store, partial.character(), 121, 122).unwrap();
    assert!(!full.merged());
    assert_eq!(full.outcome().move_value, 0);
    assert_eq!(full.outcome().source.identity.unwrap().quantity, 1000);
    assert_eq!(full.outcome().destination.identity.unwrap().quantity, 3);
    assert_eq!(full.character().revision, 2);
    assert_eq!(read(&store, &before), *full.character());
    conserved(&before, full.character());
    // Original C19 even same-count full swap still makes a valid versioned commit.
    let equal = store
        .create(role(
            2,
            stack(121, 2680314, 1000),
            stack(122, 2680314, 1000),
            vec![],
        ))
        .unwrap();
    let full = drag(&store, &equal, 121, 122).unwrap();
    assert!(!full.merged());
    assert_eq!(full.outcome().move_value, 0);
    assert_eq!(full.character().revision, 1);
}

#[test]
fn missing_or_mismatched_proof_and_bad_routes_fail_closed() {
    let store = MemoryCharacterRepository::default();
    let row = store
        .create(role(
            1,
            stack(121, 2680313, 6),
            stack(122, 2680313, 24),
            vec![],
        ))
        .unwrap();
    let req = req(&row, 121, 122);
    let proof = proof(&row, req);
    let who = row.state.owner();
    let svc = NativeMaterialDragService::new(&store);
    assert_eq!(
        svc.drag_trusted(who, ctx(&row), req, None),
        Err(E::EligibilityRequired)
    );
    assert_eq!(
        svc.drag_trusted(owner(2), ctx(&row), req, Some(proof)),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(
        svc.drag_trusted(
            who,
            NativeMaterialDragContext {
                town: false,
                ..ctx(&row)
            },
            req,
            Some(proof)
        ),
        Err(E::EligibilityRequired)
    );
    for bad in [
        NativeMaterialDragProof {
            source_triple: NativeDragTripleEvidence::Unknown,
            ..proof.proof
        },
        NativeMaterialDragProof {
            destination_triple: NativeDragTripleEvidence::ExtendedOrUnsupported,
            ..proof.proof
        },
        NativeMaterialDragProof {
            metadata: NativeSortEvidence::PresentUnsupported,
            ..proof.proof
        },
        NativeMaterialDragProof {
            references: NativeSortEvidence::Unknown,
            ..proof.proof
        },
        NativeMaterialDragProof {
            unknown_container_fields: NativeSortEvidence::Unknown,
            ..proof.proof
        },
        NativeMaterialDragProof {
            destination: proof.proof.source,
            ..proof.proof
        },
    ] {
        assert_eq!(
            svc.drag_trusted(
                who,
                ctx(&row),
                req,
                Some(TrustedNativeMaterialDragEvidence {
                    proof: bad,
                    ..proof
                })
            ),
            Err(E::EligibilityRequired)
        );
    }
    assert_eq!(
        svc.drag_trusted(
            who,
            ctx(&row),
            req,
            Some(TrustedNativeMaterialDragEvidence {
                character: CharacterVersion {
                    revision: 1,
                    ..proof.character
                },
                ..proof
            })
        ),
        Err(E::EligibilityRequired)
    );
    for bad in [
        NativeMaterialDragRequest {
            source_list: 2,
            ..req
        },
        NativeMaterialDragRequest {
            destination_list: 12,
            ..req
        },
        NativeMaterialDragRequest {
            movement: NativeMoveRequest {
                quantity: 1,
                ..req.movement
            },
            ..req
        },
        NativeMaterialDragRequest {
            movement: NativeMoveRequest {
                destination: req.movement.source,
                ..req.movement
            },
            ..req
        },
    ] {
        assert_eq!(
            svc.drag_trusted(who, ctx(&row), bad, Some(proof)),
            Err(E::InvalidCommand)
        );
    }
    let missing = NativeMaterialDragRequest {
        movement: NativeMoveRequest {
            source: ExpectedNativeSlot {
                identity: None,
                ..req.movement.source
            },
            ..req.movement
        },
        ..req
    };
    assert_eq!(
        svc.drag_trusted(who, ctx(&row), missing, Some(proof)),
        Err(E::Conflict)
    );
    assert_eq!(read(&store, &row), row);
}

#[test]
fn locked_wrong_item_and_unsupported_template_dont_commit() {
    let store = MemoryCharacterRepository::default();
    for (n, first, second, locks, error) in [
        (1, 2680313, 2680313, vec![121], E::ItemLocked),
        (2, 2680314, 2680314, vec![122], E::ItemLocked),
        (3, 2680313, 2680314, vec![], E::InvalidCommand),
        (4, 3019, 3019, vec![], E::InvalidCommand),
    ] {
        let row = store
            .create(role(n, stack(121, first, 6), stack(122, second, 24), locks))
            .unwrap();
        assert_eq!(drag(&store, &row, 121, 122), Err(error));
        assert_eq!(read(&store, &row), row);
    }
    let row = store
        .create(role(
            5,
            stack(121, 2680313, 6),
            stack(160, 2680313, 24),
            vec![],
        ))
        .unwrap();
    let mut request = req(&row, 121, 160);
    request.movement.source.identity.as_mut().unwrap().quantity += 1;
    assert_eq!(
        NativeMaterialDragService::new(&store).drag_trusted(
            row.state.owner(),
            ctx(&row),
            request,
            Some(proof(&row, request))
        ),
        Err(E::Conflict)
    );
    let actual = drag(&store, &row, 121, 160).unwrap();
    assert_eq!(actual.outcome().move_value, 6);
    assert_eq!(actual.outcome().destination.identity.unwrap().quantity, 30);
    conserved(&row, actual.character());
}

#[test]
fn concurrent_same_version_drag_has_one_actual_commit() {
    let store = MemoryCharacterRepository::default();
    let row = store
        .create(role(
            1,
            stack(121, 2680313, 6),
            stack(122, 2680313, 24),
            vec![],
        ))
        .unwrap();
    let gate = Barrier::new(2);
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| {
            gate.wait();
            drag(&store, &row, 121, 122)
        });
        let b = s.spawn(|| {
            gate.wait();
            drag(&store, &row, 121, 122)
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
fn unknown_commit_is_not_retried() {
    let fake = Uncertain {
        row: VersionedCharacter {
            state: role(1, stack(121, 2680313, 6), stack(122, 2680313, 24), vec![]),
            revision: 0,
        },
        calls: AtomicUsize::new(0),
    };
    assert_eq!(
        drag(&fake, &fake.row, 121, 122),
        Err(E::CommitOutcomeUnknown)
    );
    assert_eq!(fake.calls.load(Ordering::SeqCst), 1);
}

#[cfg(unix)]
#[test]
fn actual_file_failure_and_reopen_preserve_drag_material_state() {
    use dof100_domain::QuestCatalog;
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };
    let path = std::env::temp_dir().join(format!(
        "dof100-native-drag-{}-{}",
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
            stack(121, 2680313, 6),
            stack(122, 2680313, 24),
            vec![123],
        ))
        .unwrap();
    fs::write(path.join("characters.pending"), b"synthetic failure").unwrap();
    assert_eq!(drag(&store, &row, 121, 122), Err(E::Unavailable));
    assert_eq!(read(&store, &row), row);
    fs::remove_file(path.join("characters.pending")).unwrap();
    let saved = drag(&store, &row, 121, 122).unwrap();
    drop(store);
    let opened = SnapshotFileRepository::open(&path, codec()).unwrap();
    assert_eq!(read(&opened, &row), *saved.character());
    conserved(&row, saved.character());
    // The earlier source tuple is now absent, so no new transfer can be authorized.
    assert_eq!(drag(&opened, saved.character(), 121, 122), Err(E::Conflict));
    drop(opened);
    fs::remove_dir_all(path).unwrap();
}
