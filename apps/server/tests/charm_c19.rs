use dof100_domain::native_charm::{CharmRecordEvidence, TrustedCharmMoveEvidence};
use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, ExpectedNativeSlot, Inventory,
    InventoryRules, ItemId, NativeBagState, NativeMoveRequest, NativeStack, NativeWearState,
};
use dof100_server::{
    CharmC19Context, CharmC19Service, CommittedCharmC19, ErrorCode as E, InventorySyncError as S,
    ProjectedBagAttributes, TrustedInventoryProjection,
};
use dof100_storage::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_wire::{
    InventoryNotification, MoveItemspaceReply, MoveItemspaceRequest, MovePosition, ServerBody,
};
use std::{
    num::NonZeroU64,
    sync::atomic::{AtomicUsize, Ordering},
};

const CHARM: u32 = 400360007;
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn item(n: u32) -> ItemId {
    ItemId::new(u64::from(n)).unwrap()
}
fn role() -> Character {
    let rules =
        InventoryRules::new(128, [(item(CHARM), 1), (item(1106), i32::MAX as u64)]).unwrap();
    let mut row = Character::restore_with_inventory(
        id(1),
        owner(1),
        "合成纹章".into(),
        1,
        42,
        Inventory::from_counts(&rules, [(item(CHARM), 2), (item(1106), 7)]).unwrap(),
    )
    .unwrap();
    row.initialize_native_bag(
        NativeBagState::restore(
            0,
            vec![
                NativeStack {
                    slot: 9,
                    item: item(CHARM),
                    quantity: 1,
                },
                NativeStack {
                    slot: 10,
                    item: item(CHARM),
                    quantity: 1,
                },
                NativeStack {
                    slot: 65,
                    item: item(1106),
                    quantity: 7,
                },
            ],
            [12],
            [
                EquipmentInstance { slot: 9, id: nz(1) },
                EquipmentInstance {
                    slot: 10,
                    id: nz(2),
                },
            ],
            nz(3),
        )
        .unwrap(),
    )
    .unwrap();
    row.initialize_native_wear(NativeWearState::empty())
        .unwrap();
    row
}
fn ver(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn ctx(row: &VersionedCharacter) -> CharmC19Context {
    CharmC19Context {
        selected: Some(ver(row)),
        current_player: true,
    }
}
fn request(row: &VersionedCharacter, from: u16, to: u16, count: u32) -> NativeMoveRequest {
    let bag = row.state.native_bag().unwrap();
    NativeMoveRequest {
        source: ExpectedNativeSlot {
            slot: from,
            identity: bag.slot_identity(from),
        },
        destination: ExpectedNativeSlot {
            slot: to,
            identity: bag.slot_identity(to),
        },
        quantity: count,
    }
}
fn evidence(row: &VersionedCharacter, r: NativeMoveRequest) -> TrustedCharmMoveEvidence {
    TrustedCharmMoveEvidence {
        owner: row.state.owner(),
        character: row.state.id(),
        revision: row.revision,
        source: r.source,
        destination: r.destination,
        equipment_records: CharmRecordEvidence::ConfirmedAbsent,
        skill_switch_records: CharmRecordEvidence::ConfirmedAbsent,
    }
}
fn wire(r: NativeMoveRequest) -> MoveItemspaceRequest {
    let pos = |p: ExpectedNativeSlot| MovePosition {
        list: 0,
        slot: p.slot,
        code: p
            .identity
            .map_or(u32::MAX, |i| u32::try_from(i.item.get()).unwrap()),
    };
    MoveItemspaceRequest {
        source: pos(r.source),
        destination: pos(r.destination),
        count: r.quantity,
        destination_stack: 123,
        actor: 456,
        opaque_tail: [7, 8],
    }
}
fn run(
    s: &impl CharacterRepository,
    row: &VersionedCharacter,
    from: u16,
    to: u16,
    count: u32,
) -> Result<CommittedCharmC19, E> {
    let req = request(row, from, to, count);
    CharmC19Service::new(s).execute_trusted(
        owner(1),
        ctx(row),
        wire(req),
        req,
        Some(evidence(row, req)),
    )
}
fn read(s: &impl CharacterRepository) -> VersionedCharacter {
    s.load(owner(1), id(1)).unwrap()
}
#[test]
fn same_template_independent_instances_swap_and_exact_old_destination_ack() {
    let store = MemoryCharacterRepository::default();
    let initial = store.create(role()).unwrap();
    let first = run(&store, &initial, 9, 10, 1).unwrap();
    let r = first.receipt().character();
    assert_eq!(r.revision, 1);
    assert_eq!(
        r.state
            .native_bag()
            .unwrap()
            .slot_identity(9)
            .unwrap()
            .instance,
        Some(nz(2))
    );
    assert_eq!(
        r.state
            .native_bag()
            .unwrap()
            .slot_identity(10)
            .unwrap()
            .instance,
        Some(nz(1))
    );
    assert_eq!(r.state.inventory(), initial.state.inventory());
    assert_eq!(read(&store), *r);
    assert_eq!(first.ack().encode(), [1, 0, 9, 0, 0, 0, 0, 0, 0, 10, 0]);
    let second = run(&store, r, 9, 10, 0).unwrap();
    assert_eq!(second.ack().encode(), [1, 0, 9, 0, 0, 0, 0, 0, 0, 10, 0]);
    assert_eq!(
        ServerBody::decode(second.ack().key(), &second.ack().encode()),
        Ok(second.ack())
    );
    assert_eq!(second.receipt().character().state, initial.state);
}
#[test]
fn empty_destination_or_source_preserves_actual_individual_move_value() {
    let store = MemoryCharacterRepository::default();
    let initial = store.create(role()).unwrap();
    let first = run(&store, &initial, 9, 11, 1).unwrap();
    assert_eq!(
        first.ack(),
        ServerBody::MoveItemspace(MoveItemspaceReply::Accepted {
            source_list: 0,
            source_slot: 9,
            move_value: 1,
            destination_list: 0,
            destination_slot: 11,
        })
    );
    let row = first.receipt().character();
    assert_eq!(row.state.native_bag().unwrap().slot_identity(9), None);
    assert_eq!(
        row.state
            .native_bag()
            .unwrap()
            .slot_identity(11)
            .unwrap()
            .instance,
        Some(nz(1))
    );
    let second = run(&store, row, 9, 11, 1).unwrap();
    assert_eq!(second.ack().encode(), [1, 0, 9, 0, 0, 0, 0, 0, 0, 11, 0]);
    assert_eq!(second.receipt().character().state, initial.state);
}
#[test]
fn wrong_route_raw_fields_record_scope_and_stale_identity_rejected() {
    let store = MemoryCharacterRepository::default();
    let row = store.create(role()).unwrap();
    let req = request(&row, 9, 10, 1);
    let w = wire(req);
    let ev = evidence(&row, req);
    let svc = CharmC19Service::new(&store);
    for bad in [
        MoveItemspaceRequest {
            source: MovePosition {
                list: 3,
                ..w.source
            },
            ..w
        },
        MoveItemspaceRequest {
            source: MovePosition {
                slot: 11,
                ..w.source
            },
            ..w
        },
        MoveItemspaceRequest {
            destination: MovePosition {
                code: 0,
                ..w.destination
            },
            ..w
        },
        MoveItemspaceRequest { count: 2, ..w },
        MoveItemspaceRequest { count: 0, ..w },
    ] {
        assert_eq!(
            svc.execute_trusted(owner(1), ctx(&row), bad, req, Some(ev)),
            Err(E::InvalidCommand)
        );
    }
    assert_eq!(
        svc.execute_trusted(owner(2), ctx(&row), w, req, Some(ev)),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(
        svc.execute_trusted(
            owner(1),
            CharmC19Context {
                selected: None,
                ..ctx(&row)
            },
            w,
            req,
            Some(ev)
        ),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(
        svc.execute_trusted(owner(1), ctx(&row), w, req, None),
        Err(E::EligibilityRequired)
    );
    assert_eq!(
        svc.execute_trusted(
            owner(1),
            ctx(&row),
            w,
            req,
            Some(TrustedCharmMoveEvidence {
                equipment_records: CharmRecordEvidence::Unknown,
                ..ev
            })
        ),
        Err(E::EligibilityRequired)
    );
    assert_eq!(run(&store, &row, 9, 12, 1), Err(E::ItemLocked));
    assert_eq!(read(&store), row);
    let _committed = run(&store, &row, 9, 10, 1).unwrap();
    assert_eq!(
        svc.execute_trusted(owner(1), ctx(&row), w, req, Some(ev)),
        Err(E::Conflict)
    );
    assert_eq!(read(&store).revision, 1);
}
#[test]
fn actual_committed_main_n13_requires_complete_current_instance_projection() {
    let store = MemoryCharacterRepository::default();
    let initial = store.create(role()).unwrap();
    let result = run(&store, &initial, 9, 10, 0).unwrap();
    let row = result.receipt().character();
    let bag = row.state.native_bag().unwrap();
    let p = TrustedInventoryProjection {
        version: ver(row),
        wallet1: 123,
        wallet0_attributes: [1; 143],
        wallet1_attributes: [2; 143],
        bag: bag
            .stacks()
            .iter()
            .map(|s| ProjectedBagAttributes {
                position: ExpectedNativeSlot {
                    slot: s.slot,
                    identity: bag.slot_identity(s.slot),
                },
                opaque: [s.slot as u8; 143],
            })
            .collect(),
        worn_title: None,
    };
    let n = result.plan_main_sync(Some(&p)).unwrap();
    let InventoryNotification::MainBag(ref main) = n else {
        panic!("main only")
    };
    assert_eq!(main.rows()[0].quantity, 42);
    assert_eq!(main.rows()[1].quantity, 123);
    assert_eq!(
        (
            main.rows()[2].slot,
            main.rows()[2].template,
            main.rows()[2].attributes
        ),
        (9, CHARM, [9; 143])
    );
    assert_eq!(
        InventoryNotification::decode(n.key(), &n.encode().unwrap()),
        Ok(n)
    );
    assert_eq!(result.plan_main_sync(None), Err(S::IncompleteProjection));
    let mut old = p.clone();
    old.version = ver(&initial);
    assert_eq!(result.plan_main_sync(Some(&old)), Err(S::VersionMismatch));
    let mut swapped = p;
    swapped
        .bag
        .iter_mut()
        .find(|x| x.position.slot == 9)
        .unwrap()
        .position
        .identity = initial.state.native_bag().unwrap().slot_identity(9);
    assert_eq!(
        result.plan_main_sync(Some(&swapped)),
        Err(S::IdentityMismatch)
    );
}
struct UnknownStore {
    inner: MemoryCharacterRepository,
    saves: AtomicUsize,
}
impl CharacterRepository for UnknownStore {
    fn create(&self, state: Character) -> Result<VersionedCharacter, StoreError> {
        self.inner.create(state)
    }
    fn load(&self, owner: AccountId, id: CharacterId) -> Result<VersionedCharacter, StoreError> {
        self.inner.load(owner, id)
    }
    fn save(&self, expected: u64, state: Character) -> Result<VersionedCharacter, StoreError> {
        self.saves.fetch_add(1, Ordering::SeqCst);
        self.inner.save(expected, state)?;
        Err(StoreError::CommitOutcomeUnknown)
    }
}
#[test]
fn unknown_commit_after_real_save_not_retried_and_no_success_receipt() {
    let store = UnknownStore {
        inner: MemoryCharacterRepository::default(),
        saves: AtomicUsize::new(0),
    };
    let initial = store.create(role()).unwrap();
    assert_eq!(
        run(&store, &initial, 9, 10, 1),
        Err(E::CommitOutcomeUnknown)
    );
    assert_eq!(store.saves.load(Ordering::SeqCst), 1);
    assert_eq!(read(&store).revision, 1);
}
