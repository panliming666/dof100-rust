use dof100_domain::native_charm::{CharmRecordEvidence, TrustedCharmMoveEvidence};
use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, ExpectedNativeSlot, Inventory,
    InventoryRules, ItemId, NativeBagState, NativeStack, NativeWearState,
};
use dof100_server::{
    InventorySyncError, LocalMoveReply, LocalSessionError as E, LocalSessionHost,
    ProjectedBagAttributes, TrustedInventoryProjection,
};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterNativeWearRepository, CharacterRepository,
    CharacterVersion, MemoryCharacterRepository, StoreError, VersionedCharacter,
};
use dof100_wire::{
    Direction, InventoryNotification, MoveItemspaceReply, MoveItemspaceRequest, MovePosition,
    ServerBody, check_exact, encode_c19_fixture,
};
use std::{
    num::NonZeroU64,
    sync::atomic::{AtomicUsize, Ordering},
};
const CHARM: u32 = 400360007;
fn owner() -> AccountId {
    AccountId::new(1).unwrap()
}
fn id() -> CharacterId {
    CharacterId::new(1).unwrap()
}
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn item(n: u32) -> ItemId {
    ItemId::new(u64::from(n)).unwrap()
}
fn rules() -> InventoryRules {
    InventoryRules::new(128, [(item(CHARM), 1)]).unwrap()
}
fn role() -> Character {
    let mut row = Character::restore_with_inventory(
        id(),
        owner(),
        "合成".into(),
        1,
        42,
        Inventory::from_counts(&rules(), [(item(CHARM), 2)]).unwrap(),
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
            ],
            [],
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
fn ver(r: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: r.state.owner(),
        id: r.state.id(),
        revision: r.revision,
    }
}
fn pos(r: &VersionedCharacter, slot: u16) -> ExpectedNativeSlot {
    ExpectedNativeSlot {
        slot,
        identity: r.state.native_bag().unwrap().slot_identity(slot),
    }
}
fn evidence(r: &VersionedCharacter) -> TrustedCharmMoveEvidence {
    TrustedCharmMoveEvidence {
        owner: owner(),
        character: id(),
        revision: r.revision,
        source: pos(r, 9),
        destination: pos(r, 10),
        equipment_records: CharmRecordEvidence::ConfirmedAbsent,
        skill_switch_records: CharmRecordEvidence::ConfirmedAbsent,
    }
}
fn wire() -> MoveItemspaceRequest {
    MoveItemspaceRequest {
        source: MovePosition {
            list: 0,
            slot: 9,
            code: CHARM,
        },
        destination: MovePosition {
            list: 0,
            slot: 10,
            code: CHARM,
        },
        count: 1,
        destination_stack: 123,
        actor: 999,
        opaque_tail: [8, 7],
    }
}
fn frame(sequence: u16, w: MoveItemspaceRequest) -> Vec<u8> {
    encode_c19_fixture(1, sequence, w).unwrap()
}
fn projection(r: &VersionedCharacter) -> TrustedInventoryProjection {
    let bag = r.state.native_bag().unwrap();
    TrustedInventoryProjection {
        version: ver(r),
        wallet1: 88,
        wallet0_attributes: [1; 143],
        wallet1_attributes: [2; 143],
        bag: bag
            .stacks()
            .iter()
            .map(|s| ProjectedBagAttributes {
                position: pos(r, s.slot),
                opaque: [s.slot as u8; 143],
            })
            .collect(),
        worn_title: None,
    }
}
fn read(s: &impl CharacterRepository) -> VersionedCharacter {
    s.load(owner(), id()).unwrap()
}
#[test]
fn actual_fragmented_armed_swap_ack_sync_and_present_gate() {
    let store = MemoryCharacterRepository::default();
    let r = rules();
    let before = store.create(role()).unwrap();
    let mut host = LocalSessionHost::new(&store, &r);
    let h = host.open_trusted(owner(), ver(&before)).unwrap();
    assert_eq!(
        host.arm_charm_trusted(h, 0, wire(), evidence(&before)),
        Err(E::NeedsPresentation)
    );
    let presented = host.read_selected_trusted(h).unwrap();
    host.confirm_presented_trusted(h, ver(&presented)).unwrap();
    host.arm_charm_trusted(h, 0, wire(), evidence(&before))
        .unwrap();
    assert_eq!(
        host.arm_charm_trusted(h, 0, wire(), evidence(&before)),
        Err(E::CharmScopeAlreadyArmed)
    );
    let f = frame(0, wire());
    let first = host.feed(h, &f[..5]).unwrap();
    assert_eq!(first.consumed, 5);
    assert!(first.reply.is_none());
    assert_eq!(read(&store), before);
    let result = host.feed(h, &f[5..]).unwrap();
    let Some(LocalMoveReply::Committed { revision, ack }) = result.reply else {
        panic!("committed charm")
    };
    assert_eq!(revision, 1);
    let ack = check_exact(Direction::ServerToClient, &ack).unwrap().view();
    assert_eq!(ack.sequence(), 0);
    assert_eq!(
        ack.inspect_supported_server_body().unwrap(),
        ServerBody::MoveItemspace(MoveItemspaceReply::Accepted {
            source_list: 0,
            source_slot: 9,
            move_value: 0,
            destination_list: 0,
            destination_slot: 10,
        })
    );
    let after = read(&store);
    assert_eq!(pos(&after, 9).identity.unwrap().instance, Some(nz(2)));
    assert_eq!(pos(&after, 10).identity.unwrap().instance, Some(nz(1)));
    assert_eq!(host.feed(h, &frame(1, wire())), Err(E::NeedsSync));
    assert_eq!(
        host.confirm_presented_trusted(h, ver(&after)),
        Err(E::NeedsSync)
    );
    let old = projection(&before);
    assert_eq!(
        host.prepare_sync_trusted(h, &old),
        Err(E::Sync(InventorySyncError::VersionMismatch))
    );
    let mut missing = projection(&after);
    missing.bag.pop();
    assert_eq!(
        host.prepare_sync_trusted(h, &missing),
        Err(E::Sync(InventorySyncError::IncompleteProjection))
    );
    let mut wrong = projection(&after);
    wrong
        .bag
        .iter_mut()
        .find(|p| p.position.slot == 9)
        .unwrap()
        .position
        .identity = pos(&before, 9).identity;
    assert_eq!(
        host.prepare_sync_trusted(h, &wrong),
        Err(E::Sync(InventorySyncError::IdentityMismatch))
    );
    let output = host.prepare_sync_trusted(h, &projection(&after)).unwrap();
    let frame = check_exact(Direction::ServerToClient, &output)
        .unwrap()
        .view();
    assert_eq!(frame.sequence(), 1);
    let InventoryNotification::MainBag(main) = frame.inspect_inventory_notification().unwrap()
    else {
        panic!("main")
    };
    assert_eq!((main.rows()[0].quantity, main.rows()[1].quantity), (42, 88));
    assert_eq!(
        host.feed(h, &encode_c19_fixture(1, 1, wire()).unwrap()),
        Err(E::NeedsPresentation)
    );
    host.confirm_presented_trusted(h, ver(&after)).unwrap();
    host.arm_charm_trusted(h, 1, wire(), evidence(&after))
        .unwrap();
    assert!(matches!(
        host.feed(h, &encode_c19_fixture(1, 1, wire()).unwrap())
            .unwrap()
            .reply,
        Some(LocalMoveReply::Committed { revision: 2, .. })
    ));
}
#[test]
fn no_arm_remains_generic_rejection_and_never_swaps() {
    let store = MemoryCharacterRepository::default();
    let r = rules();
    let before = store.create(role()).unwrap();
    let mut host = LocalSessionHost::new(&store, &r);
    let h = host.open_trusted(owner(), ver(&before)).unwrap();
    host.read_selected_trusted(h).unwrap();
    host.confirm_presented_trusted(h, ver(&before)).unwrap();
    let result = host.feed(h, &frame(0, wire())).unwrap();
    assert!(matches!(
        result.reply,
        Some(LocalMoveReply::Rejected { .. })
    ));
    assert_eq!(read(&store), before);
}
#[test]
fn wrong_scope_version_sequence_and_exact_body_cannot_commit() {
    let store = MemoryCharacterRepository::default();
    let r = rules();
    let before = store.create(role()).unwrap();
    let mut host = LocalSessionHost::new(&store, &r);
    let h = host.open_trusted(owner(), ver(&before)).unwrap();
    host.read_selected_trusted(h).unwrap();
    host.confirm_presented_trusted(h, ver(&before)).unwrap();
    assert_eq!(
        host.arm_charm_trusted(h, 1, wire(), evidence(&before)),
        Err(E::SequenceMismatch)
    );
    for ev in [
        TrustedCharmMoveEvidence {
            revision: 1,
            ..evidence(&before)
        },
        TrustedCharmMoveEvidence {
            equipment_records: CharmRecordEvidence::Unknown,
            ..evidence(&before)
        },
        TrustedCharmMoveEvidence {
            source: pos(&before, 10),
            ..evidence(&before)
        },
    ] {
        assert_eq!(
            host.arm_charm_trusted(h, 0, wire(), ev),
            Err(E::CharmScopeMismatch)
        );
    }
    host.arm_charm_trusted(h, 0, wire(), evidence(&before))
        .unwrap();
    let bad = MoveItemspaceRequest {
        opaque_tail: [0, 0],
        ..wire()
    };
    assert_eq!(host.feed(h, &frame(0, bad)), Err(E::CharmScopeMismatch));
    assert_eq!(host.feed(h, &frame(0, wire())), Err(E::Closed));
    assert_eq!(read(&store), before);
}
#[test]
fn retired_session_and_concurrent_version_change_fail_closed() {
    let store = MemoryCharacterRepository::default();
    let r = rules();
    let before = store.create(role()).unwrap();
    let mut host = LocalSessionHost::new(&store, &r);
    let old = host.open_trusted(owner(), ver(&before)).unwrap();
    host.read_selected_trusted(old).unwrap();
    host.confirm_presented_trusted(old, ver(&before)).unwrap();
    host.arm_charm_trusted(old, 0, wire(), evidence(&before))
        .unwrap();
    let h = host.open_trusted(owner(), ver(&before)).unwrap();
    assert_eq!(host.feed(old, &frame(0, wire())), Err(E::NotCurrent));
    host.read_selected_trusted(h).unwrap();
    host.confirm_presented_trusted(h, ver(&before)).unwrap();
    host.arm_charm_trusted(h, 0, wire(), evidence(&before))
        .unwrap();
    let changed = store.save(before.revision, before.state.clone()).unwrap();
    assert_eq!(
        host.feed(h, &frame(0, wire())),
        Err(E::Store(dof100_server::ErrorCode::Conflict))
    );
    assert_eq!(host.feed(h, &frame(0, wire())), Err(E::Closed));
    assert_eq!(read(&store), changed);
}
struct Unknown {
    inner: MemoryCharacterRepository,
    saves: AtomicUsize,
}
impl CharacterRepository for Unknown {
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
impl CharacterNativeBagRepository for Unknown {}
impl CharacterNativeWearRepository for Unknown {}
#[test]
fn unknown_commit_closes_without_ack_or_retry() {
    let store = Unknown {
        inner: MemoryCharacterRepository::default(),
        saves: AtomicUsize::new(0),
    };
    let r = rules();
    let before = store.create(role()).unwrap();
    let mut host = LocalSessionHost::new(&store, &r);
    let h = host.open_trusted(owner(), ver(&before)).unwrap();
    host.read_selected_trusted(h).unwrap();
    host.confirm_presented_trusted(h, ver(&before)).unwrap();
    host.arm_charm_trusted(h, 0, wire(), evidence(&before))
        .unwrap();
    assert_eq!(
        host.feed(h, &frame(0, wire())),
        Err(E::CommitOutcomeUnknown)
    );
    assert_eq!(host.feed(h, &frame(0, wire())), Err(E::Closed));
    assert_eq!(store.saves.load(Ordering::SeqCst), 1);
    assert_eq!(read(&store).revision, 1);
}
