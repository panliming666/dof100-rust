use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, ExpectedNativeSlot, Inventory,
    InventoryRules, ItemId, NativeBagState, NativeMoveRequest, NativeStack, NativeWearState,
    TITLE_ITEM,
};
use dof100_server::{
    ErrorCode, InventorySyncError, LocalMoveReply, LocalSessionError as E, LocalSessionHandle,
    LocalSessionHost, ProjectedBagAttributes, TrustedInventoryProjection,
};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterNativeWearRepository, CharacterRepository,
    CharacterVersion, MemoryCharacterRepository, StoreError, VersionedCharacter,
};
use dof100_wire::{
    Direction, InventoryNotification, MoveItemspaceReply, MoveItemspaceRequest, MovePosition,
    ServerBody, WireError, check_exact, encode_c19_fixture,
};
use std::num::NonZeroU64;

fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn item(n: u32) -> ItemId {
    ItemId::new(u64::from(n)).unwrap()
}
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn rules() -> InventoryRules {
    InventoryRules::new(128, [(item(TITLE_ITEM), 1), (item(1106), 1000)]).unwrap()
}
fn make<R: CharacterRepository>(repo: &R, who: u64, n: u64, native: bool) -> VersionedCharacter {
    let mut state = Character::restore_with_inventory(
        id(n),
        owner(who),
        "合成会话".into(),
        1,
        99,
        Inventory::from_counts(&rules(), [(item(TITLE_ITEM), 2), (item(1106), 5)]).unwrap(),
    )
    .unwrap();
    if native {
        state
            .initialize_native_bag(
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
        state
            .initialize_native_wear(NativeWearState::empty())
            .unwrap();
    }
    repo.create(state).unwrap()
}
fn key(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn read<R: CharacterRepository>(repo: &R, row: &VersionedCharacter) -> VersionedCharacter {
    repo.load(row.state.owner(), row.state.id()).unwrap()
}
fn pos(row: &VersionedCharacter, slot: u16) -> ExpectedNativeSlot {
    ExpectedNativeSlot {
        slot,
        identity: row.state.native_bag().unwrap().slot_identity(slot),
    }
}
fn display<R: CharacterNativeBagRepository + CharacterNativeWearRepository>(
    host: &mut LocalSessionHost<'_, R>,
    h: LocalSessionHandle,
) -> VersionedCharacter {
    let row = host.read_selected_trusted(h).unwrap();
    host.confirm_presented_trusted(h, key(&row)).unwrap();
    row
}
fn request(src: MovePosition, dst: MovePosition, count: u32, seq: u16) -> Vec<u8> {
    encode_c19_fixture(
        1,
        seq,
        MoveItemspaceRequest {
            source: src,
            destination: dst,
            count,
            destination_stack: 0x1234,
            actor: 0x5678,
            opaque_tail: [0xaa, 0xbb],
        },
    )
    .unwrap()
}
fn mv(s: u16, code: u32, d: u16, dcode: u32, count: u32, seq: u16) -> Vec<u8> {
    request(
        MovePosition {
            list: 0,
            slot: s,
            code,
        },
        MovePosition {
            list: 0,
            slot: d,
            code: dcode,
        },
        count,
        seq,
    )
}
fn ack(bytes: &[u8], seq: u16) -> MoveItemspaceReply {
    let frame = check_exact(Direction::ServerToClient, bytes)
        .unwrap()
        .view();
    assert_eq!(frame.sequence(), seq);
    let ServerBody::MoveItemspace(reply) = frame.inspect_supported_server_body().unwrap() else {
        panic!("only real C19 body")
    };
    reply
}
fn projection(row: &VersionedCharacter) -> TrustedInventoryProjection {
    let bag = row.state.native_bag().unwrap();
    TrustedInventoryProjection {
        version: key(row),
        wallet1: 37,
        wallet0_attributes: [0; 143],
        wallet1_attributes: [0; 143],
        bag: bag
            .stacks()
            .iter()
            .map(|s| {
                let position = pos(row, s.slot);
                let mut opaque = [0x42; 143];
                if let Some(instance) = position.identity.unwrap().instance {
                    opaque[0] = instance.get() as u8;
                }
                ProjectedBagAttributes { position, opaque }
            })
            .collect(),
        worn_title: None,
    }
}
fn sync<R: CharacterNativeBagRepository + CharacterNativeWearRepository>(
    host: &mut LocalSessionHost<'_, R>,
    handle: LocalSessionHandle,
    row: &VersionedCharacter,
    seq: u16,
) {
    let bytes = host.prepare_sync_trusted(handle, &projection(row)).unwrap();
    let frame = check_exact(Direction::ServerToClient, &bytes)
        .unwrap()
        .view();
    assert_eq!(frame.sequence(), seq);
    let InventoryNotification::MainBag(n) = frame.inspect_inventory_notification().unwrap() else {
        panic!("only N13 main")
    };
    assert_eq!(n.rows()[0].quantity, 99);
    assert_eq!(n.rows()[1].quantity, 37);
    assert_eq!(
        n.rows().len(),
        2 + row.state.native_bag().unwrap().stacks().len()
    );
}

#[test]
fn independent_owner_actual_version_selection_and_retired_handle_only_single_current() {
    let repo = MemoryCharacterRepository::default();
    let r = rules();
    let a = make(&repo, 1, 1, true);
    let b = make(&repo, 2, 2, true);
    let mut host = LocalSessionHost::new(&repo, &r);
    assert_eq!(
        host.open_trusted(owner(1), key(&b)),
        Err(E::CharacterUnavailable)
    );
    let fake = CharacterVersion {
        owner: owner(1),
        ..key(&b)
    };
    assert_eq!(
        host.open_trusted(owner(1), fake),
        Err(E::CharacterUnavailable)
    );
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    assert_eq!(host.confirm_presented_trusted(h, key(&a)), Err(E::Conflict));
    assert_eq!(display(&mut host, h), a);
    let stale = CharacterVersion {
        revision: 99,
        ..key(&a)
    };
    assert_eq!(host.open_trusted(owner(1), stale), Err(E::Conflict));
    assert_eq!(host.read_selected_trusted(h).unwrap(), a);
    let replacement = host.open_trusted(owner(1), key(&a)).unwrap();
    assert_ne!(h, replacement);
    assert_eq!(host.read_selected_trusted(h), Err(E::NotCurrent));
    assert_eq!(host.close(h), Err(E::NotCurrent));
    assert_eq!(host.feed(h, &mv(65, 1106, 66, 0, 2, 0)), Err(E::NotCurrent));
    assert_eq!(display(&mut host, replacement), a);
    // 两个独立可信host的进程内句柄不混淆。
    let mut another = LocalSessionHost::new(&repo, &r);
    let distinct = another.open_trusted(owner(1), key(&a)).unwrap();
    assert_ne!(distinct, replacement);
    assert_eq!(
        another.read_selected_trusted(replacement),
        Err(E::NotCurrent)
    );
    assert_eq!(read(&repo, &a), a);
    assert_eq!(read(&repo, &b), b);
}
#[test]
fn split_move_ack_only_from_commit_and_complete_n13_before_next_presentation() {
    let repo = MemoryCharacterRepository::default();
    let r = rules();
    let a = make(&repo, 1, 1, true);
    let mut host = LocalSessionHost::new(&repo, &r);
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    let frame = mv(65, 1106, 66, 0, 2, 0);
    assert_eq!(host.feed(h, &frame), Err(E::NeedsPresentation));
    let first = host.read_selected_trusted(h).unwrap();
    assert_eq!(host.feed(h, &frame), Err(E::NeedsPresentation));
    host.confirm_presented_trusted(h, key(&first)).unwrap();
    let progress = host.feed(h, &frame[..12]).unwrap();
    assert_eq!(progress.consumed, 12);
    assert!(progress.reply.is_none());
    assert_eq!(host.read_selected_trusted(h), Err(E::PartialFrame));
    assert_eq!(
        host.confirm_presented_trusted(h, key(&a)),
        Err(E::PartialFrame)
    );
    let result = host.feed(h, &frame[12..]).unwrap();
    assert_eq!(result.consumed, frame.len() - 12);
    let Some(LocalMoveReply::Committed {
        revision: 1,
        ack: bytes,
    }) = result.reply
    else {
        panic!("receipt")
    };
    assert_eq!(
        ack(&bytes, 0),
        MoveItemspaceReply::Accepted {
            source_list: 0,
            source_slot: 65,
            move_value: 2,
            destination_list: 0,
            destination_slot: 66
        }
    );
    let b = read(&repo, &a);
    assert_eq!(pos(&b, 65).identity.unwrap().quantity, 3);
    assert_eq!(pos(&b, 66).identity.unwrap().quantity, 2);
    let next = mv(66, 1106, 67, 0, 1, 1);
    assert_eq!(host.feed(h, &next), Err(E::NeedsSync));
    assert_eq!(host.read_selected_trusted(h).unwrap(), b);
    assert_eq!(
        host.confirm_presented_trusted(h, key(&b)),
        Err(E::NeedsSync)
    );
    let mut incomplete = projection(&b);
    incomplete.bag.pop();
    assert_eq!(
        host.prepare_sync_trusted(h, &incomplete),
        Err(E::Sync(InventorySyncError::IncompleteProjection))
    );
    assert_eq!(
        host.prepare_sync_trusted(h, &projection(&a)),
        Err(E::Sync(InventorySyncError::VersionMismatch))
    );
    assert_eq!(host.feed(h, &next), Err(E::NeedsSync));
    sync(&mut host, h, &b, 1);
    assert_eq!(host.feed(h, &next), Err(E::NeedsPresentation));
    host.confirm_presented_trusted(h, key(&b)).unwrap();
    let Some(LocalMoveReply::Committed {
        revision: 2,
        ack: bytes,
    }) = host.feed(h, &next).unwrap().reply
    else {
        panic!("second receipt")
    };
    assert_eq!(
        ack(&bytes, 2),
        MoveItemspaceReply::Accepted {
            source_list: 0,
            source_slot: 66,
            move_value: 1,
            destination_list: 0,
            destination_slot: 67
        }
    );
}
#[test]
fn stale_display_same_template_instances_not_refreshed_or_replayed() {
    let repo = MemoryCharacterRepository::default();
    let r = rules();
    let a = make(&repo, 1, 1, true);
    let mut host = LocalSessionHost::new(&repo, &r);
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    display(&mut host, h);
    let moved = repo
        .move_native_bag(
            key(&a),
            NativeMoveRequest {
                source: pos(&a, 9),
                destination: pos(&a, 10),
                quantity: 1,
            },
        )
        .unwrap()
        .character;
    assert_eq!(pos(&moved, 9).identity.unwrap().instance, Some(nz(2)));
    let wire = mv(9, TITLE_ITEM, 10, TITLE_ITEM, 1, 0);
    let Some(LocalMoveReply::Rejected {
        error: ErrorCode::Conflict,
        ack: bytes,
    }) = host.feed(h, &wire).unwrap().reply
    else {
        panic!("stale expected rejected")
    };
    assert_eq!(
        ack(&bytes, 0),
        MoveItemspaceReply::Rejected {
            error: 2,
            source_list: 0,
            destination_list: 0,
            raw_source_code: TITLE_ITEM
        }
    );
    assert_eq!(read(&repo, &a), moved);
    assert_eq!(host.feed(h, &wire), Err(E::NeedsPresentation));
    display(&mut host, h);
    assert_eq!(host.feed(h, &wire), Err(E::SequenceMismatch));
    assert_eq!(host.read_selected_trusted(h), Err(E::Closed));
    assert_eq!(read(&repo, &a), moved);
}
#[test]
fn crc_unknown_opcode_unsupported_title_and_pipelined_commands_fail_closed_precommit() {
    let repo = MemoryCharacterRepository::default();
    let r = rules();
    let a = make(&repo, 1, 1, true);
    let mut host = LocalSessionHost::new(&repo, &r);
    let mut crc = mv(65, 1106, 66, 0, 2, 0);
    crc[7] ^= 1;
    let mut other = mv(65, 1106, 66, 0, 2, 0);
    other[1] = 20;
    let title = request(
        MovePosition {
            list: 0,
            slot: 9,
            code: TITLE_ITEM,
        },
        MovePosition {
            list: 3,
            slot: 13,
            code: 0,
        },
        1,
        0,
    );
    let mut pipelined = mv(65, 1106, 66, 0, 2, 0);
    pipelined.extend(mv(66, 1106, 67, 0, 1, 1));
    for (bytes, error) in [
        (crc, E::Wire(WireError::InvalidChecksum)),
        (other, E::Wire(WireError::UnsupportedMessage)),
        (title, E::UnsupportedRoute),
        (pipelined, E::PipelinedCommand),
    ] {
        let h = host.open_trusted(owner(1), key(&a)).unwrap();
        display(&mut host, h);
        assert_eq!(host.feed(h, &bytes), Err(error));
        assert_eq!(host.read_selected_trusted(h), Err(E::Closed));
        assert_eq!(read(&repo, &a), a);
    }
}
#[test]
fn selected_legacy_missing_native_state_no_fabricated_backpack_or_ack() {
    let repo = MemoryCharacterRepository::default();
    let r = rules();
    let a = make(&repo, 1, 1, false);
    let mut host = LocalSessionHost::new(&repo, &r);
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    assert!(display(&mut host, h).state.native_bag().is_none());
    assert_eq!(
        host.feed(h, &mv(65, 1106, 66, 0, 2, 0)),
        Err(E::NativeBagUnavailable)
    );
    assert_eq!(host.read_selected_trusted(h), Err(E::Closed));
    assert_eq!(read(&repo, &a), a);
}
#[test]
fn sequence_wrong_close_eof_partial_and_locked_failure_do_not_mutate() {
    let repo = MemoryCharacterRepository::default();
    let r = rules();
    let a = make(&repo, 1, 1, true);
    let mut host = LocalSessionHost::new(&repo, &r);
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    display(&mut host, h);
    assert_eq!(
        host.feed(h, &mv(65, 1106, 66, 0, 2, 1)),
        Err(E::SequenceMismatch)
    );
    assert_eq!(host.feed(h, &mv(65, 1106, 66, 0, 2, 0)), Err(E::Closed));
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    display(&mut host, h);
    let f = mv(65, 1106, 66, 0, 2, 0);
    assert!(host.feed(h, &f[..5]).unwrap().reply.is_none());
    assert_eq!(
        host.finish(h),
        Err(E::Wire(WireError::NeedMore { total: 7 }))
    );
    assert_eq!(host.read_selected_trusted(h), Err(E::Closed));
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    display(&mut host, h);
    let Some(LocalMoveReply::Rejected {
        error: ErrorCode::ItemLocked,
        ack: bytes,
    }) = host.feed(h, &mv(9, TITLE_ITEM, 11, 0, 1, 0)).unwrap().reply
    else {
        panic!("locked")
    };
    assert_eq!(
        ack(&bytes, 0),
        MoveItemspaceReply::Rejected {
            error: 2,
            source_list: 0,
            destination_list: 0,
            raw_source_code: TITLE_ITEM
        }
    );
    assert_eq!(
        host.prepare_sync_trusted(h, &projection(&a)),
        Err(E::MissingSync)
    );
    assert_eq!(read(&repo, &a), a);
    host.close(h).unwrap();
    assert_eq!(host.feed(h, &f), Err(E::Closed));
}
#[test]
fn external_revision_after_commit_or_after_sync_cannot_send_stale_projection_as_current() {
    let repo = MemoryCharacterRepository::default();
    let r = rules();
    let a = make(&repo, 1, 1, true);
    let mut host = LocalSessionHost::new(&repo, &r);
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    display(&mut host, h);
    host.feed(h, &mv(65, 1106, 66, 0, 2, 0)).unwrap();
    let b = read(&repo, &a);
    let mut state = b.state.clone();
    state.credit_gold(1).unwrap();
    let c = repo.save(b.revision, state).unwrap();
    assert_eq!(
        host.prepare_sync_trusted(h, &projection(&b)),
        Err(E::Conflict)
    );
    assert_eq!(host.feed(h, &mv(66, 1106, 67, 0, 1, 1)), Err(E::Closed));
    let h = host.open_trusted(owner(1), key(&c)).unwrap();
    display(&mut host, h);
    host.feed(h, &mv(66, 1106, 67, 0, 1, 0)).unwrap();
    let d = read(&repo, &a);
    host.prepare_sync_trusted(h, &projection(&d)).unwrap();
    let mut state = d.state.clone();
    state.credit_gold(1).unwrap();
    repo.save(d.revision, state).unwrap();
    assert_eq!(host.confirm_presented_trusted(h, key(&d)), Err(E::Conflict));
    assert_eq!(host.read_selected_trusted(h), Err(E::Closed));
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
fn ambiguous_commit_closes_without_ack_sync_or_automatic_retry() {
    let repo = UnknownRepo(MemoryCharacterRepository::default());
    let r = rules();
    let a = make(&repo, 1, 1, true);
    let mut host = LocalSessionHost::new(&repo, &r);
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    display(&mut host, h);
    let f = mv(65, 1106, 66, 0, 2, 0);
    assert_eq!(host.feed(h, &f), Err(E::CommitOutcomeUnknown));
    let actual = read(&repo, &a);
    assert_eq!(actual.revision, 1);
    assert_eq!(pos(&actual, 66).identity.unwrap().quantity, 2);
    assert_eq!(
        host.prepare_sync_trusted(h, &projection(&actual)),
        Err(E::Closed)
    );
    assert_eq!(host.feed(h, &f), Err(E::Closed));
    assert_eq!(read(&repo, &a), actual);
}

fn title_scope(row: &VersionedCharacter, slot: u16) -> dof100_domain::TrustedTitleRecordProjection {
    use dof100_domain::{TitleRecordEvidence, TrustedTitleRecordProjection};
    TrustedTitleRecordProjection {
        owner: row.state.owner(),
        character: row.state.id(),
        revision: row.revision,
        bag: pos(row, slot),
        worn: row.state.native_wear().unwrap().title(),
        equipment_records: TitleRecordEvidence::ConfirmedAbsent,
        skill_switch_records: TitleRecordEvidence::ConfirmedAbsent,
    }
}
fn title_projection(row: &VersionedCharacter) -> TrustedInventoryProjection {
    let mut p = projection(row);
    p.wallet0_attributes = [0; 143];
    p.worn_title = row.state.native_wear().unwrap().title().map(|item| {
        dof100_server::ProjectedWornAttributes {
            item,
            opaque: [item.instance.get() as u8; 143],
        }
    });
    p
}
fn title_wire(bytes: &[u8]) -> MoveItemspaceRequest {
    check_exact(Direction::ClientToServer, bytes)
        .unwrap()
        .view()
        .inspect_move_itemspace()
        .unwrap()
}
fn arm<R: CharacterNativeBagRepository + CharacterNativeWearRepository>(
    host: &mut LocalSessionHost<'_, R>,
    h: LocalSessionHandle,
    row: &VersionedCharacter,
    slot: u16,
    frame: &[u8],
    seq: u16,
) {
    host.arm_original_title_trusted(h, seq, title_wire(frame), title_scope(row, slot))
        .unwrap();
}
fn title_notification(bytes: &[u8], seq: u16) -> InventoryNotification {
    let frame = check_exact(Direction::ServerToClient, bytes)
        .unwrap()
        .view();
    assert_eq!(frame.sequence(), seq);
    frame.inspect_inventory_notification().unwrap()
}
fn original_equipped<R: CharacterNativeBagRepository + CharacterNativeWearRepository>(
    repo: &R,
    row: &VersionedCharacter,
) -> VersionedCharacter {
    repo.exchange_original_title(
        key(row),
        &rules(),
        dof100_domain::TitleExchangeRequest {
            bag: dof100_domain::TitleBagPosition::Explicit(pos(row, 9)),
            actor_slot: 13,
            expected_worn: None,
            count: 1,
        },
        Some(title_scope(row, 9)),
    )
    .unwrap()
    .character
}
fn equip_frame(seq: u16) -> Vec<u8> {
    request(
        MovePosition {
            list: 0,
            slot: 9,
            code: TITLE_ITEM,
        },
        MovePosition {
            list: 17,
            slot: u16::MAX,
            code: 0x12345678,
        },
        1,
        seq,
    )
}
fn unequip_frame(seq: u16) -> Vec<u8> {
    request(
        MovePosition {
            list: 3,
            slot: 13,
            code: TITLE_ITEM,
        },
        MovePosition {
            list: 0,
            slot: u16::MAX,
            code: 0,
        },
        1,
        seq,
    )
}
#[test]
fn title_session_auto_equip_and_unequip_need_external_actor_refresh_before_worn_delta() {
    let repo = MemoryCharacterRepository::default();
    let r = rules();
    let a = make(&repo, 1, 1, true);
    let mut host = LocalSessionHost::new(&repo, &r);
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    display(&mut host, h);
    let f = equip_frame(0);
    arm(&mut host, h, &a, 9, &f, 0);
    let partial = host.feed(h, &f[..15]).unwrap();
    assert!(partial.reply.is_none());
    assert_eq!(
        host.arm_original_title_trusted(h, 0, title_wire(&f), title_scope(&a, 9)),
        Err(E::PartialFrame)
    );
    let Some(LocalMoveReply::Committed {
        revision: 1,
        ack: bytes,
    }) = host.feed(h, &f[15..]).unwrap().reply
    else {
        panic!("committed")
    };
    assert_eq!(
        ack(&bytes, 0),
        MoveItemspaceReply::Accepted {
            source_list: 0,
            source_slot: 9,
            move_value: 1,
            destination_list: 17,
            destination_slot: 13
        }
    );
    let b = read(&repo, &a);
    assert_eq!(
        b.state.native_wear().unwrap().title().unwrap().instance,
        nz(1)
    );
    assert_eq!(
        host.prepare_sync_trusted(h, &title_projection(&b)),
        Err(E::NeedsTitleSync)
    );
    assert_eq!(
        host.confirm_title_actor_refresh_trusted(h, key(&b)),
        Err(E::MissingSync)
    );
    let mut missing = title_projection(&b);
    missing.worn_title = None;
    assert_eq!(
        host.prepare_title_sync_trusted(h, &missing),
        Err(E::Sync(InventorySyncError::IncompleteProjection))
    );
    assert_eq!(host.feed(h, &unequip_frame(1)), Err(E::NeedsSync));
    let prelude = host
        .prepare_title_sync_trusted(h, &title_projection(&b))
        .unwrap();
    assert_eq!(prelude.version, key(&b));
    assert!(matches!(
        title_notification(&prelude.main, 1),
        InventoryNotification::MainBag(_)
    ));
    assert_eq!(
        title_notification(prelude.emptied_bag.as_ref().unwrap(), 2),
        InventoryNotification::BagDelta(dof100_wire::InventoryRow153::cleared(9))
    );
    assert_eq!(
        host.confirm_presented_trusted(h, key(&b)),
        Err(E::NeedsActorRefresh)
    );
    assert_eq!(host.feed(h, &unequip_frame(1)), Err(E::NeedsActorRefresh));
    assert_eq!(host.read_selected_trusted(h).unwrap(), b);
    assert_eq!(
        host.confirm_presented_trusted(h, key(&b)),
        Err(E::NeedsActorRefresh)
    );
    // 这里只模拟可信宿主独立证实前置传输及N2刷新完成，不生成N2、不假定真实client。
    let worn = host
        .confirm_title_actor_refresh_trusted(h, key(&b))
        .unwrap();
    let InventoryNotification::WornTitleDelta(row) = title_notification(&worn, 3) else {
        panic!("worn")
    };
    assert_eq!((row.slot, row.template, row.quantity), (13, TITLE_ITEM, 1));
    assert_eq!(row.attributes, [1; 143]);
    assert_eq!(
        host.confirm_title_actor_refresh_trusted(h, key(&b)),
        Err(E::MissingSync)
    );
    assert_eq!(host.feed(h, &unequip_frame(1)), Err(E::NeedsPresentation));
    host.confirm_presented_trusted(h, key(&b)).unwrap();
    let u = unequip_frame(1);
    arm(&mut host, h, &b, 9, &u, 1);
    let Some(LocalMoveReply::Committed {
        revision: 2,
        ack: bytes,
    }) = host.feed(h, &u).unwrap().reply
    else {
        panic!("unequip")
    };
    assert_eq!(
        ack(&bytes, 4),
        MoveItemspaceReply::Accepted {
            source_list: 3,
            source_slot: 13,
            move_value: 1,
            destination_list: 0,
            destination_slot: 9
        }
    );
    let c = read(&repo, &a);
    assert_eq!(pos(&c, 9).identity.unwrap().instance, Some(nz(1)));
    let prelude = host
        .prepare_title_sync_trusted(h, &title_projection(&c))
        .unwrap();
    assert!(matches!(
        title_notification(&prelude.main, 5),
        InventoryNotification::MainBag(_)
    ));
    assert_eq!(prelude.emptied_bag, None);
    let worn = host
        .confirm_title_actor_refresh_trusted(h, key(&c))
        .unwrap();
    assert_eq!(
        title_notification(&worn, 6),
        InventoryNotification::WornTitleDelta(dof100_wire::InventoryRow153::cleared(13))
    );
    host.confirm_presented_trusted(h, key(&c)).unwrap();
    assert_eq!(c.state.inventory(), a.state.inventory());
    assert!(matches!(
        host.feed(h, &mv(65, 1106, 66, 0, 2, 2)).unwrap().reply,
        Some(LocalMoveReply::Committed { revision: 3, .. })
    ));
}
#[test]
fn title_session_scope_exact_sequence_version_instances_and_wire_one_time() {
    use dof100_domain::{TitleRecordEvidence as S, TrustedTitleRecordProjection as P};
    let repo = MemoryCharacterRepository::default();
    let r = rules();
    let a = make(&repo, 1, 1, true);
    let mut host = LocalSessionHost::new(&repo, &r);
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    display(&mut host, h);
    let f = equip_frame(0);
    let w = title_wire(&f);
    let p = title_scope(&a, 9);
    assert_eq!(
        host.arm_original_title_trusted(h, 1, w, p),
        Err(E::SequenceMismatch)
    );
    for wrong in [
        P {
            owner: owner(2),
            ..p
        },
        P {
            character: id(2),
            ..p
        },
        P { revision: 1, ..p },
        P {
            bag: pos(&a, 10),
            ..p
        },
        P {
            bag: ExpectedNativeSlot {
                slot: 9,
                identity: pos(&a, 10).identity,
            },
            ..p
        },
        P {
            equipment_records: S::Unknown,
            ..p
        },
        P {
            skill_switch_records: S::PresentUnsupported,
            ..p
        },
    ] {
        assert_eq!(
            host.arm_original_title_trusted(h, 0, w, wrong),
            Err(E::TitleScopeMismatch)
        );
        assert_eq!(read(&repo, &a), a);
    }
    host.arm_original_title_trusted(h, 0, w, p).unwrap();
    assert_eq!(
        host.arm_original_title_trusted(h, 0, w, p),
        Err(E::TitleScopeAlreadyArmed)
    );
    let mut different = w;
    different.opaque_tail[0] ^= 1;
    let wrong = encode_c19_fixture(1, 0, different).unwrap();
    assert_eq!(host.feed(h, &wrong), Err(E::TitleScopeMismatch));
    assert_eq!(host.feed(h, &f), Err(E::Closed));
    assert_eq!(read(&repo, &a), a);
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    display(&mut host, h);
    arm(&mut host, h, &a, 9, &f, 0);
    // 再次读取/确认会撤销先前的一次性登记，不能跨显示阶段使用。
    display(&mut host, h);
    assert_eq!(host.feed(h, &f), Err(E::UnsupportedRoute));
    assert_eq!(read(&repo, &a), a);
}
#[test]
fn title_session_same_template_swap_and_locked_unequip_never_merge_instances() {
    let repo = MemoryCharacterRepository::default();
    let r = rules();
    let a = make(&repo, 1, 1, true);
    let b = original_equipped(&repo, &a);
    let mut host = LocalSessionHost::new(&repo, &r);
    let h = host.open_trusted(owner(1), key(&b)).unwrap();
    display(&mut host, h);
    let locked = request(
        MovePosition {
            list: 3,
            slot: 13,
            code: TITLE_ITEM,
        },
        MovePosition {
            list: 0,
            slot: 11,
            code: 0,
        },
        1,
        0,
    );
    arm(&mut host, h, &b, 11, &locked, 0);
    let Some(LocalMoveReply::Rejected {
        error: ErrorCode::ItemLocked,
        ack: bytes,
    }) = host.feed(h, &locked).unwrap().reply
    else {
        panic!("locked")
    };
    assert_eq!(
        ack(&bytes, 0),
        MoveItemspaceReply::Rejected {
            error: 2,
            source_list: 3,
            destination_list: 0,
            raw_source_code: TITLE_ITEM
        }
    );
    assert_eq!(read(&repo, &a), b);
    display(&mut host, h);
    let swap = request(
        MovePosition {
            list: 17,
            slot: 13,
            code: TITLE_ITEM,
        },
        MovePosition {
            list: 0,
            slot: 10,
            code: TITLE_ITEM,
        },
        1,
        1,
    );
    arm(&mut host, h, &b, 10, &swap, 1);
    let Some(LocalMoveReply::Committed {
        revision: 2,
        ack: bytes,
    }) = host.feed(h, &swap).unwrap().reply
    else {
        panic!("swap")
    };
    assert_eq!(
        ack(&bytes, 1),
        MoveItemspaceReply::Accepted {
            source_list: 17,
            source_slot: 13,
            move_value: 1,
            destination_list: 0,
            destination_slot: 10
        }
    );
    let c = read(&repo, &a);
    assert_eq!(pos(&c, 10).identity.unwrap().instance, Some(nz(1)));
    assert_eq!(
        c.state.native_wear().unwrap().title().unwrap().instance,
        nz(2)
    );
    let p = host
        .prepare_title_sync_trusted(h, &title_projection(&c))
        .unwrap();
    assert_eq!(p.emptied_bag, None);
    let worn = host
        .confirm_title_actor_refresh_trusted(h, key(&c))
        .unwrap();
    let InventoryNotification::WornTitleDelta(row) = title_notification(&worn, 3) else {
        panic!("worn")
    };
    assert_eq!(row.attributes, [2; 143]);
    host.confirm_presented_trusted(h, key(&c)).unwrap();
}
#[test]
fn title_session_stale_version_before_commit_and_after_prelude_fail_closed() {
    let repo = MemoryCharacterRepository::default();
    let r = rules();
    let a = make(&repo, 1, 1, true);
    let mut host = LocalSessionHost::new(&repo, &r);
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    display(&mut host, h);
    let f = equip_frame(0);
    arm(&mut host, h, &a, 9, &f, 0);
    let mut changed = a.state.clone();
    changed.credit_gold(1).unwrap();
    let b = repo.save(a.revision, changed).unwrap();
    let Some(LocalMoveReply::Rejected {
        error: ErrorCode::Conflict,
        ack: bytes,
    }) = host.feed(h, &f).unwrap().reply
    else {
        panic!("version")
    };
    assert_eq!(
        ack(&bytes, 0),
        MoveItemspaceReply::Rejected {
            error: 2,
            source_list: 0,
            destination_list: 17,
            raw_source_code: TITLE_ITEM
        }
    );
    assert_eq!(read(&repo, &a), b);
    let h = host.open_trusted(owner(1), key(&b)).unwrap();
    display(&mut host, h);
    arm(&mut host, h, &b, 9, &f, 0);
    host.feed(h, &f).unwrap();
    let c = read(&repo, &a);
    host.prepare_title_sync_trusted(h, &title_projection(&c))
        .unwrap();
    let mut changed = c.state.clone();
    changed.credit_gold(1).unwrap();
    let d = repo.save(c.revision, changed).unwrap();
    assert_eq!(
        host.confirm_title_actor_refresh_trusted(h, key(&c)),
        Err(E::Conflict)
    );
    assert_eq!(host.read_selected_trusted(h), Err(E::Closed));
    assert_eq!(read(&repo, &a), d);
}
#[test]
fn title_session_wrong_actor_refresh_version_and_ambiguous_commit_no_worn_or_ack() {
    let repo = MemoryCharacterRepository::default();
    let r = rules();
    let a = make(&repo, 1, 1, true);
    let mut host = LocalSessionHost::new(&repo, &r);
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    display(&mut host, h);
    let f = equip_frame(0);
    arm(&mut host, h, &a, 9, &f, 0);
    host.feed(h, &f).unwrap();
    let b = read(&repo, &a);
    host.prepare_title_sync_trusted(h, &title_projection(&b))
        .unwrap();
    assert_eq!(
        host.confirm_title_actor_refresh_trusted(
            h,
            CharacterVersion {
                owner: owner(2),
                ..key(&b)
            }
        ),
        Err(E::Conflict)
    );
    assert_eq!(
        host.confirm_title_actor_refresh_trusted(h, key(&b)),
        Err(E::Closed)
    );
    let repo = UnknownRepo(MemoryCharacterRepository::default());
    let a = make(&repo, 1, 1, true);
    let mut host = LocalSessionHost::new(&repo, &r);
    let h = host.open_trusted(owner(1), key(&a)).unwrap();
    display(&mut host, h);
    arm(&mut host, h, &a, 9, &f, 0);
    assert_eq!(host.feed(h, &f), Err(E::CommitOutcomeUnknown));
    let b = read(&repo, &a);
    assert_eq!(
        b.state.native_wear().unwrap().title().unwrap().instance,
        nz(1)
    );
    assert_eq!(
        host.prepare_title_sync_trusted(h, &title_projection(&b)),
        Err(E::Closed)
    );
}
