use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, ExpectedNativeSlot, Inventory,
    InventoryRules, ItemId, NativeBagState, NativeMoveRequest, NativeStack, NativeWearState,
    TITLE_ITEM, TitleBagPosition, TitleExchangeRequest, VerifiedTitleEligibility,
};
use dof100_server::{C19Intent, C19Result, C19Service, ErrorCode, NativeMoveContext};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterNativeWearRepository, CharacterRepository,
    CharacterVersion, MemoryCharacterRepository, StoreError, VersionedCharacter,
};
use dof100_wire::{MoveItemspaceReply, MoveItemspaceRequest, MovePosition, ServerBody};
use std::num::NonZeroU64;
fn item(i: u32) -> ItemId {
    ItemId::new(u64::from(i)).unwrap()
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn rules() -> InventoryRules {
    InventoryRules::new(128, [(item(TITLE_ITEM), 1), (item(1106), 1000)]).unwrap()
}
fn setup<R: CharacterRepository>(repo: &R) -> VersionedCharacter {
    let mut c = Character::restore_with_inventory(
        CharacterId::new(1).unwrap(),
        owner(1),
        "合成C19".into(),
        1,
        99,
        Inventory::from_counts(&rules(), [(item(TITLE_ITEM), 2), (item(1106), 5)]).unwrap(),
    )
    .unwrap();
    c.initialize_native_bag(
        NativeBagState::restore(
            0,
            vec![
                NativeStack {
                    slot: 9,
                    item: item(TITLE_ITEM),
                    quantity: 1,
                },
                NativeStack {
                    slot: 10,
                    item: item(TITLE_ITEM),
                    quantity: 1,
                },
                NativeStack {
                    slot: 65,
                    item: item(1106),
                    quantity: 5,
                },
            ],
            [11],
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
    c.initialize_native_wear(NativeWearState::empty()).unwrap();
    repo.create(c).unwrap()
}
fn key(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn context(row: &VersionedCharacter) -> NativeMoveContext {
    NativeMoveContext {
        owner: row.state.owner(),
        character: row.state.id(),
    }
}
fn read<R: CharacterRepository>(repo: &R, row: &VersionedCharacter) -> VersionedCharacter {
    repo.load(row.state.owner(), row.state.id()).unwrap()
}
fn pos(list: u8, slot: u16, code: u32) -> MovePosition {
    MovePosition { list, slot, code }
}
fn wire(source: MovePosition, destination: MovePosition, count: u32) -> MoveItemspaceRequest {
    let v = MoveItemspaceRequest {
        source,
        count,
        destination,
        destination_stack: 0x22334455,
        actor: 0x12345678,
        opaque_tail: [0x77, 0x88],
    };
    MoveItemspaceRequest::decode(&v.encode()).unwrap()
}
fn exp(row: &VersionedCharacter, slot: u16) -> ExpectedNativeSlot {
    ExpectedNativeSlot {
        slot,
        identity: row.state.native_bag().unwrap().slot_identity(slot),
    }
}
fn bag(row: &VersionedCharacter, s: u16, d: u16, count: u32) -> C19Intent {
    C19Intent::Bag(NativeMoveRequest {
        source: exp(row, s),
        destination: exp(row, d),
        quantity: count,
    })
}
fn title(
    row: &VersionedCharacter,
    bag: TitleBagPosition,
    count: u32,
    approval: Option<VerifiedTitleEligibility>,
) -> C19Intent {
    C19Intent::Title {
        request: TitleExchangeRequest {
            bag,
            actor_slot: 13,
            expected_worn: row.state.native_wear().unwrap().title(),
            count,
        },
        approval,
    }
}
fn approve(row: &VersionedCharacter, instance: u64) -> VerifiedTitleEligibility {
    VerifiedTitleEligibility {
        owner: row.state.owner(),
        character: row.state.id(),
        revision: row.revision,
        item: item(TITLE_ITEM),
        instance: nz(instance),
    }
}
fn run<R: CharacterNativeBagRepository + CharacterNativeWearRepository>(
    repo: &R,
    row: &VersionedCharacter,
    wire: MoveItemspaceRequest,
    intent: C19Intent,
) -> C19Result {
    C19Service::new(repo, &rules()).execute_trusted(owner(1), key(row), context(row), wire, intent)
}
fn yes(wire: MoveItemspaceRequest, revision: u64, value: u32, slot: u16) -> C19Result {
    C19Result::Accepted {
        revision,
        body: ServerBody::MoveItemspace(MoveItemspaceReply::Accepted {
            source_list: wire.source.list,
            source_slot: wire.source.slot,
            move_value: value,
            destination_list: wire.destination.list,
            destination_slot: slot,
        }),
    }
}
fn no(wire: MoveItemspaceRequest, error: ErrorCode) -> C19Result {
    C19Result::Rejected {
        error,
        body: ServerBody::MoveItemspace(MoveItemspaceReply::Rejected {
            error: 2,
            source_list: wire.source.list,
            destination_list: wire.destination.list,
            raw_source_code: wire.source.code,
        }),
    }
}

#[test]
fn bag_split_success_requires_saved_receipt_and_old_version_replay_rejected() {
    let repo = MemoryCharacterRepository::default();
    let a = setup(&repo);
    let w = wire(pos(0, 65, 1106), pos(0, 66, 0), 2);
    let intent = bag(&a, 65, 66, 2);
    assert_eq!(run(&repo, &a, w, intent), yes(w, 1, 2, 66));
    let b = read(&repo, &a);
    assert_eq!(exp(&b, 65).identity.unwrap().quantity, 3);
    assert_eq!(exp(&b, 66).identity.unwrap().quantity, 2);
    assert_eq!(run(&repo, &a, w, intent), no(w, ErrorCode::Conflict));
    assert_eq!(read(&repo, &a), b);
}
#[test]
fn same_template_two_instances_require_trusted_exact_position_and_revision() {
    let repo = MemoryCharacterRepository::default();
    let a = setup(&repo);
    let w = wire(pos(0, 9, TITLE_ITEM), pos(0, 10, TITLE_ITEM), 1);
    let intent = bag(&a, 9, 10, 1);
    assert_eq!(run(&repo, &a, w, intent), yes(w, 1, 0, 10));
    let b = read(&repo, &a);
    assert_eq!(exp(&b, 9).identity.unwrap().instance, Some(nz(2)));
    assert_eq!(exp(&b, 10).identity.unwrap().instance, Some(nz(1)));
    assert_eq!(run(&repo, &a, w, intent), no(w, ErrorCode::Conflict));
    assert_eq!(run(&repo, &b, w, intent), no(w, ErrorCode::Conflict));
    assert_eq!(read(&repo, &a), b);
}
#[test]
fn bag_identity_count_and_owner_failure_echo_raw_code_without_mutation() {
    let repo = MemoryCharacterRepository::default();
    let a = setup(&repo);
    let w = wire(pos(0, 66, u32::MAX), pos(0, 65, 1106), 0);
    let intent = bag(&a, 66, 65, 0);
    assert_eq!(
        run(&repo, &a, w, bag(&a, 65, 66, 0)),
        no(w, ErrorCode::Conflict)
    );
    assert_eq!(
        C19Service::new(&repo, &rules()).execute_trusted(owner(2), key(&a), context(&a), w, intent),
        no(w, ErrorCode::CharacterUnavailable)
    );
    assert_eq!(
        run(&repo, &a, w, bag(&a, 66, 65, 1)),
        no(w, ErrorCode::Conflict)
    );
    assert_eq!(read(&repo, &a), a);
    assert_eq!(run(&repo, &a, w, intent), yes(w, 1, 0, 65));
}
#[test]
fn auto_equip_and_auto_unequip_echo_resolved_destination_and_preserve_instance() {
    let repo = MemoryCharacterRepository::default();
    let a = setup(&repo);
    let e = wire(pos(0, 9, TITLE_ITEM), pos(17, u16::MAX, 0xdeadbeef), 1);
    let intent = title(&a, TitleBagPosition::Explicit(exp(&a, 9)), 1, None);
    assert_eq!(
        run(&repo, &a, e, intent),
        no(e, ErrorCode::EligibilityRequired)
    );
    assert_eq!(read(&repo, &a), a);
    assert_eq!(
        run(
            &repo,
            &a,
            e,
            title(
                &a,
                TitleBagPosition::Explicit(exp(&a, 9)),
                1,
                Some(approve(&a, 1))
            )
        ),
        yes(e, 1, 1, 13)
    );
    let b = read(&repo, &a);
    assert_eq!(
        b.state.native_wear().unwrap().title().unwrap().instance,
        nz(1)
    );
    let u = wire(pos(3, 13, TITLE_ITEM), pos(0, u16::MAX, 0xfeed0000), 1);
    assert_eq!(
        run(
            &repo,
            &b,
            u,
            title(&b, TitleBagPosition::AutoUnequip, 1, None)
        ),
        yes(u, 2, 1, 9)
    );
    let c = read(&repo, &a);
    assert_eq!(exp(&c, 9).identity.unwrap().instance, Some(nz(1)));
    assert_eq!(c.state.native_wear().unwrap().title(), None);
    assert_eq!(c.state.inventory(), a.state.inventory());
}
#[test]
fn explicit_reversed_unequip_title_swap_and_stale_approval() {
    let repo = MemoryCharacterRepository::default();
    let a = setup(&repo);
    let w = wire(pos(0, 9, TITLE_ITEM), pos(3, 13, 0), 1);
    assert_eq!(
        run(
            &repo,
            &a,
            w,
            title(
                &a,
                TitleBagPosition::Explicit(exp(&a, 9)),
                1,
                Some(approve(&a, 1))
            )
        ),
        yes(w, 1, 1, 13)
    );
    let b = read(&repo, &a);
    let s = wire(pos(17, 13, TITLE_ITEM), pos(0, 10, TITLE_ITEM), 1);
    assert_eq!(
        run(
            &repo,
            &b,
            s,
            title(
                &b,
                TitleBagPosition::Explicit(exp(&b, 10)),
                1,
                Some(approve(&a, 2))
            )
        ),
        no(s, ErrorCode::EligibilityRequired)
    );
    assert_eq!(
        run(
            &repo,
            &b,
            s,
            title(
                &b,
                TitleBagPosition::Explicit(exp(&b, 10)),
                1,
                Some(approve(&b, 2))
            )
        ),
        yes(s, 2, 1, 10)
    );
    let c = read(&repo, &a);
    assert_eq!(exp(&c, 10).identity.unwrap().instance, Some(nz(1)));
    let u = wire(pos(0, 3, u32::MAX), pos(17, 13, TITLE_ITEM), 0);
    assert_eq!(
        run(
            &repo,
            &c,
            u,
            title(&c, TitleBagPosition::Explicit(exp(&c, 3)), 0, None)
        ),
        yes(u, 3, 1, 13)
    );
    let d = read(&repo, &a);
    assert_eq!(exp(&d, 3).identity.unwrap().instance, Some(nz(2)));
    assert_eq!(d.state.inventory(), a.state.inventory());
}
#[test]
fn unsupported_aliases_wrong_actor_locked_slots_and_sentinel_first_fail_closed() {
    let repo = MemoryCharacterRepository::default();
    let a = setup(&repo);
    for list in [1, 2, 7, 12, 36, 37, 38, 46, 47, 48, 255] {
        let w = wire(pos(list, 9, TITLE_ITEM), pos(0, 10, TITLE_ITEM), 1);
        assert_eq!(run(&repo, &a, w, bag(&a, 9, 10, 1)), C19Result::Unsupported);
    }
    let w = wire(pos(0, 9, TITLE_ITEM), pos(3, 17, 0), 1);
    let t = title(
        &a,
        TitleBagPosition::Explicit(exp(&a, 9)),
        1,
        Some(approve(&a, 1)),
    );
    assert_eq!(run(&repo, &a, w, t), no(w, ErrorCode::Conflict));
    let w = wire(pos(0, 9, TITLE_ITEM), pos(0, 11, 0), 1);
    assert_eq!(
        run(&repo, &a, w, bag(&a, 9, 11, 1)),
        no(w, ErrorCode::ItemLocked)
    );
    let w = wire(pos(0, u16::MAX, TITLE_ITEM), pos(3, 13, 0), 1);
    assert_eq!(run(&repo, &a, w, t), no(w, ErrorCode::InvalidCommand));
    assert_eq!(read(&repo, &a), a);
}
struct UnknownRepo(MemoryCharacterRepository);
impl CharacterRepository for UnknownRepo {
    fn create(&self, state: Character) -> Result<VersionedCharacter, StoreError> {
        self.0.create(state)
    }
    fn load(&self, owner: AccountId, id: CharacterId) -> Result<VersionedCharacter, StoreError> {
        self.0.load(owner, id)
    }
    fn save(&self, revision: u64, state: Character) -> Result<VersionedCharacter, StoreError> {
        self.0.save(revision, state)?;
        Err(StoreError::CommitOutcomeUnknown)
    }
}
impl CharacterNativeBagRepository for UnknownRepo {}
impl CharacterNativeWearRepository for UnknownRepo {}
#[test]
fn ambiguous_commit_produces_neither_ack_nor_fail_even_if_saved() {
    let repo = UnknownRepo(MemoryCharacterRepository::default());
    let a = setup(&repo);
    let w = wire(pos(0, 65, 1106), pos(0, 66, 0), 2);
    assert_eq!(
        run(&repo, &a, w, bag(&a, 65, 66, 2)),
        C19Result::CommitUnknown
    );
    assert_eq!(read(&repo, &a).revision, 1);
}
