use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, ExpectedNativeSlot, Inventory,
    InventoryRules, ItemId, NATIVE_TITLE_SELL_PRICE, NativeBagState, NativeStack,
    NativeTitleInstance, NativeTitleSaleError as D, NativeTitleSaleLine, NativeWearState,
    SeriaRoom, TITLE_ITEM, TitleRecordEvidence, TrustedTitleSaleEvidence, TrustedTitleSaleRecord,
    plan_native_title_sale,
};
use dof100_server::{
    NativeTitleSaleContext, NativeTitleSaleService, NativeTitleSaleServiceError as E,
    Seria21Context, Seria21Phase, Seria21Service,
};
use dof100_storage::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_wire::Seria21Request;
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
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn item(n: u32) -> ItemId {
    ItemId::new(u64::from(n)).unwrap()
}
fn rules() -> InventoryRules {
    InventoryRules::new(128, [(item(TITLE_ITEM), 1), (item(1106), i32::MAX as u64)]).unwrap()
}
fn role(gold: u64, locks: &[u16], wear_known: bool) -> Character {
    let stacks = vec![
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
            slot: 11,
            item: item(TITLE_ITEM),
            quantity: 1,
        },
        NativeStack {
            slot: 65,
            item: item(1106),
            quantity: 2,
        },
    ];
    let mut row = Character::restore_with_inventory(
        id(1),
        owner(1),
        "合成称号出售".into(),
        1,
        gold,
        Inventory::from_counts(&rules(), [(item(TITLE_ITEM), 3), (item(1106), 2)]).unwrap(),
    )
    .unwrap();
    row.initialize_native_bag(
        NativeBagState::restore(
            0,
            stacks,
            locks.iter().copied(),
            (9..=11).map(|slot| EquipmentInstance {
                slot,
                id: nz(u64::from(slot - 8)),
            }),
            nz(5),
        )
        .unwrap(),
    )
    .unwrap();
    if wear_known {
        row.initialize_native_wear(
            NativeWearState::restore(
                Some(NativeTitleInstance {
                    item: item(TITLE_ITEM),
                    instance: nz(4),
                }),
                true,
            )
            .unwrap(),
        )
        .unwrap();
    }
    row
}
fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn context(row: &VersionedCharacter) -> NativeTitleSaleContext {
    NativeTitleSaleContext {
        selected: Some(version(row)),
        current_player: true,
        town: true,
        dead: false,
        special_run: 0,
        special_party: 0,
        raid: false,
        ordinary_shop_verified: true,
    }
}
fn line(row: &VersionedCharacter, slot: u16) -> NativeTitleSaleLine {
    NativeTitleSaleLine {
        position: ExpectedNativeSlot {
            slot,
            identity: row.state.native_bag().unwrap().slot_identity(slot),
        },
        count: 1,
    }
}
fn records(lines: &[NativeTitleSaleLine]) -> Vec<TrustedTitleSaleRecord> {
    lines
        .iter()
        .map(|line| TrustedTitleSaleRecord {
            position: line.position,
            equipment_records: TitleRecordEvidence::ConfirmedAbsent,
            skill_switch_records: TitleRecordEvidence::ConfirmedAbsent,
            fusion_records: TitleRecordEvidence::ConfirmedAbsent,
            sale_restrictions_verified_absent: true,
        })
        .collect()
}
fn evidence<'a>(
    row: &VersionedCharacter,
    records: &'a [TrustedTitleSaleRecord],
) -> TrustedTitleSaleEvidence<'a> {
    TrustedTitleSaleEvidence {
        owner: row.state.owner(),
        character: row.state.id(),
        revision: row.revision,
        worn: row.state.native_wear().and_then(NativeWearState::title),
        records,
    }
}
fn buy_context(row: &VersionedCharacter) -> Seria21Context {
    Seria21Context {
        selected: Some(version(row)),
        current_player: true,
        phase: Seria21Phase::Town,
        room: SeriaRoom {
            npc: 2,
            shop: 15,
            town: 38,
            area: 1,
            special_run: 0,
            special_party: 0,
            raid_channel: false,
        },
    }
}

#[test]
fn actual_batch_removes_only_selected_instances_credits_exact_gold_and_never_reuses_ids() {
    assert_eq!(NATIVE_TITLE_SELL_PRICE, 1);
    let store = MemoryCharacterRepository::default();
    let before = store.create(role(100, &[11, 65], true)).unwrap();
    let lines = [line(&before, 10), line(&before, 9)];
    let records = records(&lines);
    let rules = rules();
    let service = NativeTitleSaleService::new(&store, &rules);
    let sold = service
        .sell_trusted(
            owner(1),
            context(&before),
            &lines,
            Some(evidence(&before, &records)),
        )
        .unwrap();
    let after = sold.character();
    assert_eq!(sold.sold(), &[lines[0].position, lines[1].position]);
    assert_eq!(
        (sold.gold_before(), sold.gold_after(), after.revision),
        (100, 102, 1)
    );
    let bag = after.state.native_bag().unwrap();
    assert_eq!((bag.slot_identity(9), bag.slot_identity(10)), (None, None));
    assert_eq!(
        bag.slot_identity(11),
        before.state.native_bag().unwrap().slot_identity(11)
    );
    assert_eq!(
        bag.slot_identity(65),
        before.state.native_bag().unwrap().slot_identity(65)
    );
    assert_eq!(bag.next_instance(), nz(5));
    assert_eq!(bag.locked_slots().collect::<Vec<_>>(), [11, 65]);
    assert_eq!(after.state.inventory().quantity(item(TITLE_ITEM)), 1);
    assert_eq!(after.state.native_wear(), before.state.native_wear());
    assert_eq!(after.state.fatigue(), before.state.fatigue());
    assert_eq!(after.state.quests(), before.state.quests());
    assert_eq!(&store.load(owner(1), id(1)).unwrap(), after);
    assert_eq!(
        service.sell_trusted(
            owner(1),
            context(&before),
            &lines,
            Some(evidence(&before, &records))
        ),
        Err(E::Store(StoreError::RevisionConflict))
    );
    let bought = Seria21Service::new(&store, &rules)
        .buy_trusted(
            owner(1),
            buy_context(after),
            Seria21Request {
                item: TITLE_ITEM,
                quantity: 1,
            },
        )
        .unwrap();
    assert_eq!(
        bought
            .character()
            .state
            .native_bag()
            .unwrap()
            .slot_identity(9)
            .unwrap()
            .instance,
        Some(nz(5))
    );
    assert_eq!(
        bought
            .character()
            .state
            .native_bag()
            .unwrap()
            .next_instance(),
        nz(6)
    );
}

#[test]
fn full_batch_fails_on_duplicate_wrong_instance_locks_other_template_and_bad_count() {
    let store = MemoryCharacterRepository::default();
    let before = store.create(role(100, &[10], true)).unwrap();
    let rules = rules();
    let service = NativeTitleSaleService::new(&store, &rules);
    let good = line(&before, 9);
    let wrong_instance = NativeTitleSaleLine {
        position: ExpectedNativeSlot {
            slot: 11,
            identity: good.position.identity,
        },
        count: 1,
    };
    let bad_count = NativeTitleSaleLine { count: 2, ..good };
    for (lines, error) in [
        (vec![good, line(&before, 10)], D::LockedSlot),
        (vec![good, wrong_instance], D::IdentityMismatch),
        (vec![good, line(&before, 65)], D::InvalidLine),
        (vec![good, line(&before, 9)], D::EvidenceMismatch),
        (vec![bad_count], D::InvalidLine),
        (vec![], D::InvalidLine),
    ] {
        let proof = records(&lines);
        assert_eq!(
            service.sell_trusted(
                owner(1),
                context(&before),
                &lines,
                Some(evidence(&before, &proof))
            ),
            Err(E::Domain(error))
        );
        assert_eq!(store.load(owner(1), id(1)).unwrap(), before);
    }
}

#[test]
fn missing_or_stale_original_records_and_wear_never_convert_assets() {
    let store = MemoryCharacterRepository::default();
    let before = store.create(role(100, &[], true)).unwrap();
    let rules = rules();
    let service = NativeTitleSaleService::new(&store, &rules);
    let lines = [line(&before, 9)];
    let proof = records(&lines);
    let e = evidence(&before, &proof);
    assert_eq!(
        service.sell_trusted(owner(1), context(&before), &lines, None),
        Err(E::Domain(D::EvidenceRequired))
    );
    for bad in [
        TrustedTitleSaleEvidence { revision: 1, ..e },
        TrustedTitleSaleEvidence {
            character: id(2),
            ..e
        },
        TrustedTitleSaleEvidence {
            owner: owner(2),
            ..e
        },
        TrustedTitleSaleEvidence { worn: None, ..e },
    ] {
        assert_eq!(
            service.sell_trusted(owner(1), context(&before), &lines, Some(bad)),
            Err(E::Domain(D::EvidenceMismatch))
        );
    }
    for record in [
        TrustedTitleSaleRecord {
            equipment_records: TitleRecordEvidence::Unknown,
            ..proof[0]
        },
        TrustedTitleSaleRecord {
            skill_switch_records: TitleRecordEvidence::PresentUnsupported,
            ..proof[0]
        },
        TrustedTitleSaleRecord {
            fusion_records: TitleRecordEvidence::PresentUnsupported,
            ..proof[0]
        },
        TrustedTitleSaleRecord {
            sale_restrictions_verified_absent: false,
            ..proof[0]
        },
    ] {
        assert_eq!(
            service.sell_trusted(
                owner(1),
                context(&before),
                &lines,
                Some(TrustedTitleSaleEvidence {
                    records: &[record],
                    ..e
                })
            ),
            Err(E::Domain(D::EvidenceRequired))
        );
    }
    assert_eq!(
        service.sell_trusted(owner(2), context(&before), &lines, Some(e)),
        Err(E::Store(StoreError::NotFound))
    );
    assert_eq!(
        service.sell_trusted(
            owner(1),
            NativeTitleSaleContext {
                ordinary_shop_verified: false,
                ..context(&before)
            },
            &lines,
            Some(e)
        ),
        Err(E::EligibilityRequired)
    );
    assert_eq!(store.load(owner(1), id(1)).unwrap(), before);

    let unknown = MemoryCharacterRepository::default();
    let row = unknown.create(role(100, &[], false)).unwrap();
    let lines = [line(&row, 9)];
    let proof = records(&lines);
    assert_eq!(
        NativeTitleSaleService::new(&unknown, &rules).sell_trusted(
            owner(1),
            context(&row),
            &lines,
            Some(evidence(&row, &proof))
        ),
        Err(E::Domain(D::MissingState))
    );
    assert_eq!(unknown.load(owner(1), id(1)).unwrap(), row);
}

#[test]
fn gold_int32_limit_and_pure_plan_no_input_mutation() {
    let store = MemoryCharacterRepository::default();
    let before = store.create(role(i32::MAX as u64 - 1, &[], true)).unwrap();
    let one = [line(&before, 9)];
    let proof = records(&one);
    let plan = plan_native_title_sale(
        &before.state,
        before.revision,
        &rules(),
        &one,
        Some(evidence(&before, &proof)),
    )
    .unwrap();
    assert_eq!(plan.gold_after(), i32::MAX as u64);
    assert_eq!(plan.replacement().gold(), i32::MAX as u64);
    assert_eq!(store.load(owner(1), id(1)).unwrap(), before);
    let two = [line(&before, 9), line(&before, 10)];
    let proof = records(&two);
    assert_eq!(
        NativeTitleSaleService::new(&store, &rules()).sell_trusted(
            owner(1),
            context(&before),
            &two,
            Some(evidence(&before, &proof))
        ),
        Err(E::Domain(D::GoldOverflow))
    );
    assert_eq!(store.load(owner(1), id(1)).unwrap(), before);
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
    fn save(&self, _: u64, _: Character) -> Result<VersionedCharacter, StoreError> {
        self.saves.fetch_add(1, Ordering::SeqCst);
        Err(StoreError::CommitOutcomeUnknown)
    }
}
#[test]
fn unknown_save_no_retry_or_sealed_receipt() {
    let store = Unknown {
        inner: MemoryCharacterRepository::default(),
        saves: AtomicUsize::new(0),
    };
    let before = store.create(role(100, &[], true)).unwrap();
    let lines = [line(&before, 9)];
    let proof = records(&lines);
    assert_eq!(
        NativeTitleSaleService::new(&store, &rules()).sell_trusted(
            owner(1),
            context(&before),
            &lines,
            Some(evidence(&before, &proof))
        ),
        Err(E::Store(StoreError::CommitOutcomeUnknown))
    );
    assert_eq!(store.saves.load(Ordering::SeqCst), 1);
}

#[cfg(unix)]
#[test]
fn actual_file_reopen_preserves_sale_and_next_instance() {
    use dof100_domain::QuestCatalog;
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        time::{SystemTime, UNIX_EPOCH},
    };

    let path = std::env::temp_dir().join(format!(
        "dof100-native-title-sale-{}-{}",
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
    let before = store.create(role(500, &[11], true)).unwrap();
    let lines = [line(&before, 9), line(&before, 10)];
    let proof = records(&lines);
    let sold = NativeTitleSaleService::new(&store, &rules)
        .sell_trusted(
            owner(1),
            context(&before),
            &lines,
            Some(evidence(&before, &proof)),
        )
        .unwrap();
    drop(store);
    let reopened = SnapshotFileRepository::open(&path, codec()).unwrap();
    assert_eq!(&reopened.load(owner(1), id(1)).unwrap(), sold.character());
    assert_eq!(
        sold.character().state.native_bag().unwrap().next_instance(),
        nz(5)
    );
    assert_eq!(sold.character().state.gold(), 502);
    assert_eq!(
        NativeTitleSaleService::new(&reopened, &rules).sell_trusted(
            owner(1),
            context(&before),
            &lines,
            Some(evidence(&before, &proof))
        ),
        Err(E::Store(StoreError::RevisionConflict))
    );
    drop(reopened);
    fs::remove_dir_all(path).unwrap();
}
