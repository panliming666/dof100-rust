use dof100_domain::{
    AccountId, Character, CharacterId, Inventory, InventoryRules, ItemId, NativeBagView,
    NativeBagState, NativeStack, SeriaOffer, SeriaPrice, SeriaRoom, SeriaShopError, SeriaTab,
    content_stage::{ContentStage, ProgressionPolicy},
    native_stage_manifest::{StageContentKey, StageManifest, StageRule},
};
use dof100_server::{ErrorCode, SeriaShopContext, SeriaShopService};
use dof100_storage::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, SeriaPurchaseReceipt,
    VersionedCharacter,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Barrier},
    thread,
};

fn owner(id: u64) -> AccountId {
    AccountId::new(id).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn item(n: u32) -> ItemId {
    ItemId::new(u64::from(n)).unwrap()
}
fn rules(capacity: u32) -> InventoryRules {
    InventoryRules::new(
        capacity,
        SeriaOffer::ITEMS
            .into_iter()
            .map(|n| (item(n), SeriaOffer::lookup(n).unwrap().stack_limit))
            .chain([(item(3037), i32::MAX as u64)]),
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
fn character(
    n: u64,
    who: u64,
    gold: u64,
    stacks: &[NativeStack],
    rules: &InventoryRules,
) -> Character {
    let mut map = BTreeMap::<ItemId, u64>::new();
    for row in stacks {
        *map.entry(row.item).or_default() += row.quantity;
    }
    let inventory = Inventory::from_counts(rules, map).unwrap();
    Character::restore_with_inventory(id(n), owner(who), format!("合成{n}"), 1, gold, inventory)
        .unwrap()
}
fn k(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn room() -> SeriaRoom {
    SeriaRoom {
        npc: 2,
        shop: 15,
        town: 38,
        area: 1,
        special_run: 0,
        special_party: 0,
        raid_channel: false,
    }
}
fn context(row: &VersionedCharacter) -> SeriaShopContext {
    SeriaShopContext {
        owner: row.state.owner(),
        character: row.state.id(),
        room: room(),
    }
}
fn view(
    row: &VersionedCharacter,
    stacks: Vec<NativeStack>,
    locks: Vec<u16>,
    extra: u16,
) -> NativeBagView {
    NativeBagView::new(
        row.state.owner(),
        row.state.id(),
        row.revision,
        extra,
        stacks,
        locks,
    )
    .unwrap()
}
fn read<R: CharacterRepository>(store: &R, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn purchase(
    gold: u64,
    stacks: Vec<NativeStack>,
    locks: Vec<u16>,
    n: u32,
    count: u32,
) -> Result<SeriaPurchaseReceipt, ErrorCode> {
    let store = MemoryCharacterRepository::default();
    let rules = rules(128);
    let initial = store
        .create(character(1, 1, gold, &stacks, &rules))
        .unwrap();
    let result = SeriaShopService::new(&store, &rules).buy_trusted(
        owner(1),
        k(&initial),
        context(&initial),
        &view(&initial, stacks, locks, 0),
        n,
        count,
    );
    match &result {
        Ok(receipt) => assert_eq!(read(&store, &initial), receipt.character),
        Err(_) => assert_eq!(read(&store, &initial), initial),
    }
    result
}

#[test]
fn verified_offers_are_exactly_15_and_activity_is_distinct() {
    assert_eq!(SeriaOffer::ITEMS.len(), 15);
    for (n, slot) in [(3033, 363), (3034, 364), (3035, 365), (3036, 366)] {
        let offer = SeriaOffer::lookup(n).unwrap();
        assert_eq!(
            (
                offer.price,
                offer.tab,
                offer.stack_limit,
                offer.account_cargo_allowed
            ),
            (
                SeriaPrice::Colorless(5),
                SeriaTab::FixedCube(slot),
                i32::MAX as u64,
                true
            )
        );
    }
    for (n, p) in [
        (1106, 100),
        (1107, 200),
        (1108, 400),
        (1112, 100),
        (1113, 200),
        (1114, 400),
    ] {
        let offer = SeriaOffer::lookup(n).unwrap();
        assert_eq!(
            (offer.price, offer.tab),
            (SeriaPrice::Gold(p), SeriaTab::Consumable)
        );
    }
    for n in [2680313, 2680314, 2680328, 2680329] {
        let offer = SeriaOffer::lookup(n).unwrap();
        assert_eq!(
            (offer.price, offer.tab, offer.stack_limit),
            (SeriaPrice::Gold(100), SeriaTab::Material, 1000)
        );
    }
    let title = SeriaOffer::lookup(400330062).unwrap();
    assert_eq!(
        (
            title.price,
            title.tab,
            title.stack_limit,
            title.account_cargo_allowed
        ),
        (SeriaPrice::Gold(1), SeriaTab::Equipment, 1, false)
    );
    for n in [490711078, 490711079, 490711080] {
        assert_eq!(SeriaOffer::lookup(n), Err(SeriaShopError::SeparateActivity));
    }
    for n in [10149519, 490709560, 123] {
        assert_eq!(SeriaOffer::lookup(n), Err(SeriaShopError::UnknownItem));
    }
}

#[test]
fn each_cube_costs_five_colorless_and_preserves_fixed_target_plan() {
    for (n, slot) in [(3033, 363), (3034, 364), (3035, 365), (3036, 366)] {
        let receipt = purchase(
            100,
            vec![stack(367, 3037, 15), stack(slot, n, 2)],
            vec![],
            n,
            3,
        )
        .unwrap();
        assert_eq!(
            (
                receipt.slot_plan.colorless_spent,
                receipt.slot_plan.gold_spent,
                receipt.slot_plan.gained
            ),
            (15, 0, stack(slot, n, 5))
        );
        assert_eq!(
            (
                receipt.character.state.gold(),
                receipt.character.state.inventory().quantity(item(3037)),
                receipt.character.state.inventory().quantity(item(n))
            ),
            (100, 0, 5)
        );
        assert!(
            !receipt
                .slot_plan
                .projected_stacks
                .iter()
                .any(|s| s.slot == 367)
        );
    }
}
#[test]
fn cube_rejects_wrong_source_locked_positions_and_full_target() {
    for (stacks, locks, error) in [
        (
            vec![stack(367, 3037, 4)],
            vec![],
            ErrorCode::InsufficientItems,
        ),
        (
            vec![stack(121, 3037, 5)],
            vec![],
            ErrorCode::InsufficientItems,
        ),
        (vec![stack(367, 3037, 5)], vec![367], ErrorCode::ItemLocked),
        (vec![stack(367, 3037, 5)], vec![363], ErrorCode::ItemLocked),
        (
            vec![stack(367, 3037, 5), stack(363, 3033, 1)],
            vec![363],
            ErrorCode::ItemLocked,
        ),
        (
            vec![stack(367, 3037, 5), stack(363, 3033, i32::MAX as u64)],
            vec![],
            ErrorCode::CapacityExceeded,
        ),
        (
            vec![stack(367, 3037, 5), stack(363, 3034, 1)],
            vec![],
            ErrorCode::CapacityExceeded,
        ),
    ] {
        assert_eq!(purchase(100, stacks, locks, 3033, 1), Err(error));
    }
    let max = purchase(0, vec![stack(367, 3037, 327675)], vec![], 3036, 65535).unwrap();
    assert_eq!(max.slot_plan.gained, stack(366, 3036, 65535));
}

#[test]
fn six_potions_charge_original_prices_without_invented_use_level_check() {
    for (n, price) in [
        (1106, 100),
        (1107, 200),
        (1108, 400),
        (1112, 100),
        (1113, 200),
        (1114, 400),
    ] {
        let receipt = purchase(price * 3, vec![stack(65, n, 1)], vec![], n, 3).unwrap();
        assert_eq!(
            (
                receipt.character.state.gold(),
                receipt.slot_plan.gold_spent,
                receipt.slot_plan.gained
            ),
            (0, price * 3, stack(65, n, 4))
        );
        assert_eq!(
            purchase(price - 1, vec![], vec![], n, 1),
            Err(ErrorCode::InsufficientGold)
        );
    }
}
#[test]
fn four_materials_require_whole_stack_capacity_and_do_not_split_order() {
    for n in [2680313, 2680314, 2680328, 2680329] {
        let receipt = purchase(100000, vec![stack(121, n, 999)], vec![], n, 2).unwrap();
        assert_eq!(
            (
                receipt.slot_plan.gained,
                receipt.character.state.gold(),
                receipt.character.state.inventory().quantity(item(n))
            ),
            (stack(122, n, 2), 99800, 1001)
        );
        assert_eq!(
            purchase(100000, vec![], vec![], n, 1000)
                .unwrap()
                .slot_plan
                .gained,
            stack(121, n, 1000)
        );
        assert_eq!(
            purchase(200000, vec![], vec![], n, 1001),
            Err(ErrorCode::InvalidCommand)
        );
    }
    let full = (121..=152).map(|slot| stack(slot, 2680313, 1000)).collect();
    assert_eq!(
        purchase(100000, full, vec![], 2680313, 1),
        Err(ErrorCode::CapacityExceeded)
    );
    let locked = purchase(200, vec![stack(121, 2680313, 1)], vec![121], 2680313, 2).unwrap();
    assert_eq!(locked.slot_plan.gained, stack(122, 2680313, 2));
    let empty_locked = purchase(200, vec![], vec![121], 2680313, 2).unwrap();
    assert_eq!(empty_locked.slot_plan.gained, stack(122, 2680313, 2));
    let fragmented = (121..=152).map(|slot| stack(slot, 2680313, 999)).collect();
    assert_eq!(
        purchase(200, fragmented, vec![], 2680313, 2),
        Err(ErrorCode::CapacityExceeded)
    );
}
#[test]
fn consumable_quickbar_and_single_title_equipment_rules() {
    let full_tab: Vec<_> = (65..=96).map(|s| stack(s, 1107, i32::MAX as u64)).collect();
    let quick = purchase(200, full_tab.clone(), vec![], 1107, 1).unwrap();
    assert_eq!(quick.slot_plan.gained, stack(3, 1107, 1));
    let mut full = full_tab;
    full.extend((3..=8).map(|s| stack(s, 1107, i32::MAX as u64)));
    assert_eq!(
        purchase(200, full, vec![], 1107, 1),
        Err(ErrorCode::CapacityExceeded)
    );
    assert_eq!(
        purchase(1, vec![], vec![], 400330062, 1)
            .unwrap()
            .slot_plan
            .gained,
        stack(9, 400330062, 1)
    );
    assert_eq!(
        purchase(10, vec![stack(9, 400330062, 1)], vec![], 400330062, 1)
            .unwrap()
            .slot_plan
            .gained,
        stack(10, 400330062, 1)
    );
    assert_eq!(
        purchase(100, vec![], vec![], 400330062, 2),
        Err(ErrorCode::InvalidCommand)
    );
    assert_eq!(
        purchase(0, vec![], vec![], 400330062, 1),
        Err(ErrorCode::InsufficientGold)
    );
    let full_title = (9..=40).map(|s| stack(s, 400330062, 1)).collect();
    assert_eq!(
        purchase(1, full_title, vec![], 400330062, 1),
        Err(ErrorCode::CapacityExceeded)
    );
}
#[test]
fn expanded_slots_apply_to_native_projection_and_bad_expansion_or_duplicates_rejected() {
    let store = MemoryCharacterRepository::default();
    let rules = rules(128);
    let stacks: Vec<_> = (121..=152).map(|s| stack(s, 2680313, 1000)).collect();
    let initial = store.create(character(1, 1, 100, &stacks, &rules)).unwrap();
    assert!(NativeBagView::new(owner(1), id(1), 0, 1, stacks.clone(), []).is_err());
    assert!(NativeBagView::new(owner(1), id(1), 0, 0, vec![stacks[0], stacks[0]], []).is_err());
    let result = SeriaShopService::new(&store, &rules)
        .buy_trusted(
            owner(1),
            k(&initial),
            context(&initial),
            &view(&initial, stacks, vec![], 8),
            2680313,
            1,
        )
        .unwrap();
    assert_eq!(result.slot_plan.gained, stack(153, 2680313, 1));
}
#[test]
fn reject_wrong_room_account_view_projection_quantity_and_unknown_without_mutation() {
    let store = MemoryCharacterRepository::default();
    let rules = rules(128);
    let initial = store.create(character(1, 1, 100000, &[], &rules)).unwrap();
    let svc = SeriaShopService::new(&store, &rules);
    let view = view(&initial, vec![], vec![], 0);
    for bad in [
        SeriaRoom { npc: 3, ..room() },
        SeriaRoom { shop: 16, ..room() },
        SeriaRoom { town: 39, ..room() },
        SeriaRoom { area: 0, ..room() },
        SeriaRoom {
            special_run: 1,
            ..room()
        },
        SeriaRoom {
            special_party: 1,
            ..room()
        },
        SeriaRoom {
            raid_channel: true,
            ..room()
        },
    ] {
        assert_eq!(
            svc.buy_trusted(
                owner(1),
                k(&initial),
                SeriaShopContext {
                    room: bad,
                    ..context(&initial)
                },
                &view,
                1106,
                1
            ),
            Err(ErrorCode::InvalidCommand)
        );
    }
    assert_eq!(
        svc.buy_trusted(owner(2), k(&initial), context(&initial), &view, 1106, 1),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(
        svc.buy_trusted(
            owner(1),
            k(&initial),
            SeriaShopContext {
                character: id(2),
                ..context(&initial)
            },
            &view,
            1106,
            1
        ),
        Err(ErrorCode::CharacterUnavailable)
    );
    for n in [10149519, 490709560, 490711078, 490711079, 490711080, 123] {
        assert_eq!(
            svc.buy_trusted(owner(1), k(&initial), context(&initial), &view, n, 1),
            Err(ErrorCode::InvalidCommand)
        );
    }
    for qty in [0, 65536, u32::MAX] {
        assert_eq!(
            svc.buy_trusted(owner(1), k(&initial), context(&initial), &view, 1106, qty),
            Err(ErrorCode::InvalidCommand)
        );
    }
    let forged = NativeBagView::new(owner(1), id(1), 0, 0, vec![stack(367, 3037, 5)], []).unwrap();
    assert_eq!(
        svc.buy_trusted(owner(1), k(&initial), context(&initial), &forged, 3033, 1),
        Err(ErrorCode::InvalidCommand)
    );
    let wrong_owner = NativeBagView::new(owner(2), id(1), 0, 0, vec![], []).unwrap();
    assert_eq!(
        svc.buy_trusted(
            owner(1),
            k(&initial),
            context(&initial),
            &wrong_owner,
            1106,
            1
        ),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(read(&store, &initial), initial);
}
#[test]
fn repeat_with_current_revision_charges_again_old_revision_and_concurrent_duplicate_only_once() {
    let rules = rules(128);
    let store = Arc::new(MemoryCharacterRepository::default());
    let initial = store.create(character(1, 1, 1000, &[], &rules)).unwrap();
    let barrier = Arc::new(Barrier::new(3));
    let workers: Vec<_> = (0..2)
        .map(|_| {
            let store = Arc::clone(&store);
            let barrier = Arc::clone(&barrier);
            let initial = initial.clone();
            thread::spawn(move || {
                let rules = crate::rules(128);
                let svc = SeriaShopService::new(&*store, &rules);
                barrier.wait();
                svc.buy_trusted(
                    owner(1),
                    k(&initial),
                    context(&initial),
                    &view(&initial, vec![], vec![], 0),
                    1106,
                    1,
                )
            })
        })
        .collect();
    barrier.wait();
    let outcomes: Vec<_> = workers.into_iter().map(|w| w.join().unwrap()).collect();
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        outcomes
            .iter()
            .filter(|r| **r == Err(ErrorCode::Conflict))
            .count(),
        1
    );
    let first = outcomes.into_iter().find_map(Result::ok).unwrap();
    let svc = SeriaShopService::new(&*store, &rules);
    assert_eq!(first.character.state.gold(), 900);
    let next = svc
        .buy_trusted(
            owner(1),
            k(&first.character),
            context(&first.character),
            &view(
                &first.character,
                first.slot_plan.projected_stacks,
                vec![],
                0,
            ),
            1106,
            2,
        )
        .unwrap();
    assert_eq!(
        (
            next.character.revision,
            next.character.state.gold(),
            next.character.state.inventory().quantity(item(1106))
        ),
        (2, 700, 3)
    );
}
#[cfg(unix)]
#[test]
fn real_file_reopen_preserves_quantity_payment_and_revision_but_not_slots() {
    use dof100_domain::QuestCatalog;
    use dof100_storage::{SnapshotCodec, SnapshotFileRepository};
    use std::{
        fs,
        num::NonZeroU64,
        time::{SystemTime, UNIX_EPOCH},
    };
    let path = std::env::temp_dir().join(format!(
        "dof100-seria-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&path).unwrap();
    let rules = rules(128);
    let quests = QuestCatalog::new([]).unwrap();
    let codec = || SnapshotCodec::new(NonZeroU64::new(1).unwrap(), &rules, &quests);
    let store = SnapshotFileRepository::create(&path, codec()).unwrap();
    let stacks = vec![stack(367, 3037, 10)];
    let initial = store
        .create(character(1, 1, 1000, &stacks, &rules))
        .unwrap();
    let svc = SeriaShopService::new(&store, &rules);
    let bought = svc
        .buy_trusted(
            owner(1),
            k(&initial),
            context(&initial),
            &view(&initial, stacks, vec![], 0),
            3033,
            1,
        )
        .unwrap();
    let new_view = view(
        &bought.character,
        bought.slot_plan.projected_stacks.clone(),
        vec![],
        0,
    );
    fs::write(path.join("characters.pending"), b"synthetic failure").unwrap();
    assert_eq!(
        svc.buy_trusted(
            owner(1),
            k(&bought.character),
            context(&bought.character),
            &new_view,
            1106,
            1
        ),
        Err(ErrorCode::Unavailable)
    );
    fs::remove_file(path.join("characters.pending")).unwrap();
    drop(store);
    let reopened = SnapshotFileRepository::open(&path, codec()).unwrap();
    assert_eq!(read(&reopened, &bought.character), bought.character);
    let svc = SeriaShopService::new(&reopened, &rules);
    assert_eq!(
        svc.buy_trusted(owner(1), k(&initial), context(&initial), &new_view, 1106, 1),
        Err(ErrorCode::Conflict)
    );
    // Slot view supplied again by trusted test fixture: not read from disk.
    let purchased = svc
        .buy_trusted(
            owner(1),
            k(&bought.character),
            context(&bought.character),
            &new_view,
            1106,
            1,
        )
        .unwrap();
    assert_eq!(
        (
            purchased.character.state.gold(),
            purchased.character.state.inventory().quantity(item(3037)),
            purchased.character.state.inventory().quantity(item(3033)),
            purchased.character.state.inventory().quantity(item(1106))
        ),
        (900, 5, 1, 1)
    );
    drop(reopened);
    fs::remove_dir_all(path).unwrap();
}

#[test]
fn staged_repository_requires_native_state_but_legacy_cn100_view_stays_supported() {
    let store = MemoryCharacterRepository::default();
    let rules = rules(128);
    let before = store.create(character(1, 1, 1000, &[], &rules)).unwrap();
    let v = view(&before, vec![], vec![], 0);
    let manifest = StageManifest::from_server_config(&[StageRule {
        key: StageContentKey::ShopOffer {
            shop: 15,
            item: 1106,
        },
        required_stage: ContentStage::Level86,
    }])
    .unwrap();
    let low = SeriaShopService::with_stage(
        &store,
        &rules,
        ProgressionPolicy::new(ContentStage::Level86),
        &manifest,
    );
    assert_eq!(
        low.buy_native_trusted(owner(1), k(&before), context(&before), 1106, 1),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(
        low.buy_trusted(owner(1), k(&before), context(&before), &v, 1106, 1),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(read(&store, &before), before);
    let original = SeriaShopService::new(&store, &rules)
        .buy_trusted(owner(1), k(&before), context(&before), &v, 1106, 1)
        .unwrap();
    assert_eq!(
        (
            original.character.revision,
            original.character.state.gold()
        ),
        (1, 900)
    );
}

#[test]
fn staged_repository_both_entrypoints_share_real_native_bag_and_stage_checks() {
    let store = MemoryCharacterRepository::default();
    let rules = rules(128);
    let stacks = vec![stack(367, 3037, 15)];
    let mut c = character(1, 1, 1000, &stacks, &rules);
    c.initialize_native_bag(
        NativeBagState::restore(
            0,
            stacks,
            [],
            [],
            std::num::NonZeroU64::new(1).unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    let before = store.create(c).unwrap();
    let v = before
        .state
        .native_bag()
        .unwrap()
        .view(&before.state, before.revision)
        .unwrap();
    let empty = StageManifest::default();
    let low = SeriaShopService::with_stage(
        &store,
        &rules,
        ProgressionPolicy::new(ContentStage::Level95),
        &empty,
    );
    for item in SeriaOffer::ITEMS {
        assert_eq!(
            low.buy_native_trusted(owner(1), k(&before), context(&before), item, 1),
            Err(ErrorCode::EligibilityRequired)
        );
        assert_eq!(
            low.buy_trusted(owner(1), k(&before), context(&before), &v, item, 1),
            Err(ErrorCode::EligibilityRequired)
        );
    }
    assert_eq!(read(&store, &before), before);
    let configured = StageManifest::from_server_config(&[StageRule {
        key: StageContentKey::ShopOffer {
            shop: 15,
            item: 3033,
        },
        required_stage: ContentStage::Level95,
    }])
    .unwrap();
    let allowed = SeriaShopService::with_stage(
        &store,
        &rules,
        ProgressionPolicy::new(ContentStage::Level95),
        &configured,
    );
    assert_eq!(
        allowed.buy_trusted(owner(2), k(&before), context(&before), &v, 3033, 1),
        Err(ErrorCode::CharacterUnavailable)
    );
    let receipt = allowed
        .buy_trusted(owner(1), k(&before), context(&before), &v, 3033, 2)
        .unwrap();
    assert_eq!(receipt.slot_plan.colorless_spent, 10);
    assert_eq!(receipt.character.state.inventory().quantity(item(3037)), 5);
    assert_eq!(read(&store, &before), receipt.character);
    assert_eq!(
        allowed.buy_native_trusted(owner(1), k(&before), context(&before), 3033, 1),
        Err(ErrorCode::Conflict)
    );
}
