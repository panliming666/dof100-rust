//! Typed original ordinary-shop purchasing on a dedicated, disposable MySQL v1 fixture.
#![cfg(unix)]
use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, FatigueDay, FatigueState, Inventory,
    InventoryRules, ItemId, NativeBagState, NativeBagView, NativeStack, NativeTitleInstance,
    NativeWearState, QuestCatalog, SeriaOffer, SeriaRoom, TITLE_ITEM,
    content_stage::{ContentStage, ProgressionPolicy},
    native_stage_manifest::{StageContentKey, StageManifest, StageRule},
};
use dof100_mysql_adapter::{MysqlCharacterRepository, SyntheticMysqlConfig};
use dof100_server::{ErrorCode as E, SeriaShopContext, SeriaShopService};
use dof100_storage::{
    CharacterRepository, CharacterSeriaRepository, CharacterVersion, MemoryCharacterRepository,
    SeriaPurchaseReceipt, VersionedCharacter,
};
use std::{num::NonZeroU64, path::Path, sync::Barrier};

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
            .map(|n| (item(n), SeriaOffer::lookup(n).unwrap().stack_limit))
            .chain([(item(3037), i32::MAX as u64)]),
    )
    .unwrap()
}
fn config() -> SyntheticMysqlConfig {
    let hex =
        std::env::var("DOF100_MYSQL_TEST_MARKER").expect("explicit disposable v1 fixture marker");
    assert_eq!(hex.len(), 32);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()));
    let mut marker = [0; 16];
    for (i, b) in marker.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlConfig::new(
        Path::new(
            &std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR")
                .expect("explicit isolated Unix socket directory"),
        ),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("dedicated synthetic runtime password"),
        nz(1),
        marker,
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
fn role(n: u64, lock_payment: bool, gold: u64) -> Character {
    role_at_level(n, lock_payment, gold, 100)
}
fn role_at_level(n: u64, lock_payment: bool, gold: u64, level: u8) -> Character {
    let stacks = vec![
        stack(9, TITLE_ITEM, 1),
        stack(65, 1106, 7),
        stack(367, 3037, 15),
    ];
    let mut c = Character::restore_with_inventory(
        id(n),
        owner(301),
        format!("synthetic shop {n}"),
        level,
        gold,
        Inventory::from_counts(&rules(), stacks.iter().map(|s| (s.item, s.quantity))).unwrap(),
    )
    .unwrap();
    c.initialize_native_bag(
        NativeBagState::restore(
            0,
            stacks,
            [10].into_iter().chain(lock_payment.then_some(367)),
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
fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn read(store: &impl CharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn ctx(row: &VersionedCharacter) -> SeriaShopContext {
    SeriaShopContext {
        owner: row.state.owner(),
        character: row.state.id(),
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
fn buy(
    store: &impl CharacterSeriaRepository,
    rules: &InventoryRules,
    row: &VersionedCharacter,
    item: u32,
    count: u32,
) -> Result<SeriaPurchaseReceipt, E> {
    SeriaShopService::new(store, rules).buy_native_trusted(
        row.state.owner(),
        version(row),
        ctx(row),
        item,
        count,
    )
}
fn assert_common(row: &VersionedCharacter) {
    let beg = role(row.state.id().get(), false, 1000);
    assert_eq!(row.state.quests(), beg.quests());
    assert_eq!(row.state.fatigue(), beg.fatigue());
    assert_eq!(row.state.native_wear(), beg.native_wear());
    let bag = row.state.native_bag().unwrap();
    bag.verify_inventory(row.state.inventory()).unwrap();
    row.state.native_wear().unwrap().verify_bag(bag).unwrap();
    assert_eq!(bag.locked_slots().collect::<Vec<_>>(), vec![10]);
}
fn assert_sequence(row: &VersionedCharacter) {
    assert_eq!((row.revision, row.state.gold()), (3, 799));
    assert_eq!(row.state.inventory().quantity(item(1106)), 9);
    assert_eq!(row.state.inventory().quantity(item(3037)), 0);
    assert_eq!(row.state.inventory().quantity(item(3033)), 3);
    assert_eq!(row.state.inventory().quantity(item(TITLE_ITEM)), 2);
    let bag = row.state.native_bag().unwrap();
    assert_eq!(bag.slot_identity(65).unwrap().quantity, 9);
    assert_eq!(bag.slot_identity(363).unwrap().quantity, 3);
    assert_eq!(bag.slot_identity(367), None);
    assert_eq!(bag.slot_identity(9).unwrap().instance, Some(nz(1)));
    assert_eq!(bag.slot_identity(11).unwrap().instance, Some(nz(3)));
    assert_eq!(bag.next_instance(), nz(4));
    assert_common(row);
}
fn sequence(
    store: &impl CharacterSeriaRepository,
    rules: &InventoryRules,
    row: &VersionedCharacter,
) -> VersionedCharacter {
    let a = buy(store, rules, row, 1106, 2).unwrap();
    assert_eq!(
        (a.slot_plan.gold_spent, a.slot_plan.gained),
        (200, stack(65, 1106, 9))
    );
    let b = buy(store, rules, &a.character, 3033, 3).unwrap();
    assert_eq!(
        (
            b.slot_plan.colorless_spent,
            b.slot_plan.gold_spent,
            b.slot_plan.gained
        ),
        (15, 0, stack(363, 3033, 3))
    );
    let c = buy(store, rules, &b.character, TITLE_ITEM, 1).unwrap();
    assert_eq!(
        (c.slot_plan.gold_spent, c.slot_plan.gained),
        (1, stack(11, TITLE_ITEM, 1))
    );
    assert_sequence(&c.character);
    c.character
}
#[test]
fn synthetic_shop_fixture_rules_before_database() {
    let store = MemoryCharacterRepository::default();
    let rules = rules();
    let row = store.create(role(9000, false, 1000)).unwrap();
    let result = sequence(&store, &rules, &row);
    assert_eq!(read(&store, &row), result);
}

#[test]
#[ignore = "explicit new isolated synthetic v1 instance dedicated to Seria shop services"]
fn mysql84_v1_seria_native_atomic_contract() {
    let rules = rules();
    let quests = QuestCatalog::new([]).unwrap();
    let store = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let other = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let row = store.create(role(9000, false, 1000)).unwrap();
    let svc = SeriaShopService::new(&store, &rules);
    let who = row.state.owner();
    let context = ctx(&row);
    assert_eq!(
        svc.buy_native_trusted(owner(302), version(&row), context, 1106, 1),
        Err(E::CharacterUnavailable)
    );
    let mut bad = context;
    bad.room.area = 2;
    assert_eq!(
        svc.buy_native_trusted(who, version(&row), bad, 1106, 1),
        Err(E::InvalidCommand)
    );
    assert_eq!(
        buy(&store, &rules, &row, 490711078, 1),
        Err(E::InvalidCommand)
    );
    assert_eq!(
        buy(&store, &rules, &row, TITLE_ITEM, 2),
        Err(E::InvalidCommand)
    );
    let bag = row.state.native_bag().unwrap();
    // Deliberately omit the real locked slot despite equal aggregates; no overwrite.
    let forged = NativeBagView::new(
        who,
        row.state.id(),
        row.revision,
        0,
        bag.stacks().to_vec(),
        [],
    )
    .unwrap();
    assert_eq!(
        svc.buy_trusted(who, version(&row), context, &forged, 1106, 1),
        Err(E::InvalidCommand)
    );
    assert_eq!(read(&other, &row), row);

    let result = sequence(&store, &rules, &row);
    assert_eq!(read(&other, &row), result);
    assert_eq!(buy(&store, &rules, &row, 1106, 1), Err(E::Conflict));
    assert_eq!(
        buy(&store, &rules, &result, 3034, 1),
        Err(E::InsufficientItems)
    );
    assert_eq!(read(&other, &row), result);

    // Exact trusted old view is permitted only for actual persisted native slots.
    let row = store.create(role(9001, false, 1000)).unwrap();
    let view = row
        .state
        .native_bag()
        .unwrap()
        .view(&row.state, row.revision)
        .unwrap();
    let bought = svc
        .buy_trusted(who, version(&row), ctx(&row), &view, 2680313, 2)
        .unwrap();
    assert_eq!(bought.slot_plan.gained, stack(121, 2680313, 2));
    assert_eq!(
        (bought.character.revision, bought.character.state.gold()),
        (1, 800)
    );
    assert_eq!(read(&other, &row), bought.character);
    assert_common(&bought.character);

    let row = store.create(role(9002, true, 1000)).unwrap();
    assert_eq!(buy(&store, &rules, &row, 3033, 1), Err(E::ItemLocked));
    assert_eq!(read(&other, &row), row);
    let row = store.create(role(9003, false, 99)).unwrap();
    assert_eq!(buy(&store, &rules, &row, 1106, 1), Err(E::InsufficientGold));
    assert_eq!(read(&other, &row), row);

    let row = store
        .create(
            Character::restore(id(9004), who, "unknown native slots".into(), 100, 1000).unwrap(),
        )
        .unwrap();
    assert_eq!(buy(&store, &rules, &row, 1106, 1), Err(E::Unavailable));
    let view = NativeBagView::new(who, row.state.id(), row.revision, 0, vec![], []).unwrap();
    assert_eq!(
        svc.buy_trusted(who, version(&row), ctx(&row), &view, 1106, 1),
        Err(E::Unavailable)
    );
    assert_eq!(read(&other, &row), row);

    let row = store.create(role(9100, false, 1000)).unwrap();
    let gate = Barrier::new(2);
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| {
            gate.wait();
            buy(&store, &rules, &row, 1106, 2)
        });
        let b = s.spawn(|| {
            gate.wait();
            buy(&other, &rules, &row, 3033, 3)
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results.iter().filter(|r| **r == Err(E::Conflict)).count(),
        1
    );
    let winner = results.into_iter().find_map(Result::ok).unwrap();
    let current = read(&other, &row);
    assert_eq!(winner.character, current);
    assert_eq!(current.revision, 1);
    if winner.slot_plan.gold_spent == 200 {
        assert_eq!(
            (
                current.state.gold(),
                current.state.inventory().quantity(item(1106)),
                current.state.inventory().quantity(item(3037))
            ),
            (800, 9, 15)
        );
    } else {
        assert_eq!(
            (
                current.state.gold(),
                current.state.inventory().quantity(item(3033)),
                current.state.inventory().quantity(item(3037))
            ),
            (1000, 3, 0)
        );
    }
    assert_common(&current);

    // ID900 is an existing trigger in unmodified fixture.sql. Neither rejected purchase may persist.
    let row = store.create(role(900, false, 1000)).unwrap();
    for (item, count) in [(1106, 2), (3033, 3), (TITLE_ITEM, 1)] {
        assert_eq!(buy(&store, &rules, &row, item, count), Err(E::Unavailable));
        assert_eq!(read(&other, &row), row);
    }

    // Stage tests deliberately use the same synthetic, isolated v1 warehouse
    // fixture. These temporary annotations are operator policy, not history.
    let stage_row = store.create(role_at_level(9200, false, 1000, 1)).unwrap();
    let stage_view = stage_row
        .state
        .native_bag()
        .unwrap()
        .view(&stage_row.state, stage_row.revision)
        .unwrap();
    let empty = StageManifest::default();
    for stage in [
        ContentStage::Level86,
        ContentStage::Level90,
        ContentStage::Level95,
    ] {
        let low =
            SeriaShopService::with_stage(&store, &rules, ProgressionPolicy::new(stage), &empty);
        for item in SeriaOffer::ITEMS {
            assert_eq!(
                low.buy_native_trusted(who, version(&stage_row), ctx(&stage_row), item, 1),
                Err(E::EligibilityRequired)
            );
            assert_eq!(
                low.buy_trusted(
                    who,
                    version(&stage_row),
                    ctx(&stage_row),
                    &stage_view,
                    item,
                    1
                ),
                Err(E::EligibilityRequired)
            );
        }
        assert_eq!(read(&other, &stage_row), stage_row);
    }

    let manifest = StageManifest::from_server_config(&[
        StageRule {
            key: StageContentKey::ShopOffer {
                shop: 15,
                item: 1106,
            },
            required_stage: ContentStage::Level90,
        },
        StageRule {
            key: StageContentKey::ShopOffer {
                shop: 15,
                item: 3033,
            },
            required_stage: ContentStage::Level95,
        },
    ])
    .unwrap();
    let early = SeriaShopService::with_stage(
        &store,
        &rules,
        ProgressionPolicy::new(ContentStage::Level86),
        &manifest,
    );
    assert_eq!(
        early.buy_native_trusted(who, version(&stage_row), ctx(&stage_row), 1106, 1),
        Err(E::EligibilityRequired)
    );
    let allowed = SeriaShopService::with_stage(
        &store,
        &rules,
        ProgressionPolicy::new(ContentStage::Level90),
        &manifest,
    );
    assert_eq!(
        allowed.buy_native_trusted(owner(302), version(&stage_row), ctx(&stage_row), 1106, 1),
        Err(E::CharacterUnavailable)
    );
    let mut invalid_room = ctx(&stage_row);
    invalid_room.room.area = 2;
    assert_eq!(
        allowed.buy_native_trusted(who, version(&stage_row), invalid_room, 1106, 1),
        Err(E::InvalidCommand)
    );
    assert_eq!(
        allowed.buy_native_trusted(who, version(&stage_row), ctx(&stage_row), 3033, 1),
        Err(E::EligibilityRequired)
    );
    let forged = NativeBagView::new(
        who,
        stage_row.state.id(),
        stage_row.revision,
        0,
        stage_row.state.native_bag().unwrap().stacks().to_vec(),
        [],
    )
    .unwrap();
    assert_eq!(
        allowed.buy_trusted(who, version(&stage_row), ctx(&stage_row), &forged, 1106, 1),
        Err(E::InvalidCommand)
    );
    assert_eq!(read(&other, &stage_row), stage_row);
    let purchase = allowed
        .buy_native_trusted(who, version(&stage_row), ctx(&stage_row), 1106, 2)
        .unwrap();
    assert_eq!(purchase.slot_plan.gold_spent, 200);
    assert_eq!(purchase.slot_plan.gained, stack(65, 1106, 9));
    assert_eq!(read(&other, &stage_row), purchase.character);
    assert_eq!(
        allowed.buy_trusted(
            who,
            version(&stage_row),
            ctx(&stage_row),
            &stage_view,
            1106,
            1
        ),
        Err(E::Conflict)
    );

    let later = SeriaShopService::with_stage(
        &store,
        &rules,
        ProgressionPolicy::new(ContentStage::Level95),
        &manifest,
    );
    let fresh = &purchase.character;
    let fresh_view = fresh
        .state
        .native_bag()
        .unwrap()
        .view(&fresh.state, fresh.revision)
        .unwrap();
    let cube = later
        .buy_trusted(who, version(fresh), ctx(fresh), &fresh_view, 3033, 3)
        .unwrap();
    assert_eq!(cube.slot_plan.colorless_spent, 15);
    assert_eq!(cube.slot_plan.gained, stack(363, 3033, 3));
    assert_eq!(read(&other, &stage_row), cube.character);
    assert_eq!(
        (cube.character.revision, cube.character.state.gold()),
        (2, 800)
    );
    assert_common(&cube.character);

    // The MySQL stage-aware view override must still reject aggregate-only
    // roles, even for a known permitted offer.
    let aggregate = store
        .create(Character::restore(id(9201), who, "stage aggregate".into(), 1, 1000).unwrap())
        .unwrap();
    let aggregate_view =
        NativeBagView::new(who, aggregate.state.id(), aggregate.revision, 0, vec![], []).unwrap();
    assert_eq!(
        allowed.buy_native_trusted(who, version(&aggregate), ctx(&aggregate), 1106, 1),
        Err(E::Unavailable)
    );
    assert_eq!(
        allowed.buy_trusted(
            who,
            version(&aggregate),
            ctx(&aggregate),
            &aggregate_view,
            1106,
            1
        ),
        Err(E::Unavailable)
    );
    assert_eq!(read(&other, &aggregate), aggregate);

    let locked = store.create(role_at_level(9202, true, 1000, 1)).unwrap();
    let locked_view = locked
        .state
        .native_bag()
        .unwrap()
        .view(&locked.state, locked.revision)
        .unwrap();
    assert_eq!(
        later.buy_native_trusted(who, version(&locked), ctx(&locked), 3033, 1),
        Err(E::ItemLocked)
    );
    assert_eq!(
        later.buy_trusted(who, version(&locked), ctx(&locked), &locked_view, 3033, 1),
        Err(E::ItemLocked)
    );
    assert_eq!(read(&other, &locked), locked);
    println!("MYSQL84_V1_SERIA_STAGE_CONTRACT_PASS");
    println!("MYSQL84_V1_SERIA_NATIVE_CONTRACT_PASS");
}
#[test]
#[ignore = "requires actual restart of the same dedicated Seria shop v1 datadir"]
fn mysql84_v1_seria_native_restart_persistence() {
    let rules = rules();
    let quests = QuestCatalog::new([]).unwrap();
    let store = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let row = store.load(owner(301), id(9000)).unwrap();
    assert_sequence(&row);
    let old = VersionedCharacter {
        state: role(9000, false, 1000),
        revision: 0,
    };
    assert_eq!(buy(&store, &rules, &old, 1106, 1), Err(E::Conflict));
    assert_eq!(read(&store, &row), row);
    let row = store.load(owner(301), id(9001)).unwrap();
    assert_eq!(
        (
            row.revision,
            row.state.gold(),
            row.state.inventory().quantity(item(2680313))
        ),
        (1, 800, 2)
    );
    assert_eq!(
        row.state
            .native_bag()
            .unwrap()
            .slot_identity(121)
            .unwrap()
            .quantity,
        2
    );
    assert_common(&row);
    for (n, locked, gold) in [(900, true, 1000), (9002, true, 1000), (9003, false, 99)] {
        let locked = locked && n != 900;
        assert_eq!(
            store.load(owner(301), id(n)).unwrap(),
            VersionedCharacter {
                revision: 0,
                state: role(n, locked, gold)
            }
        );
    }
    let row = store.load(owner(301), id(9004)).unwrap();
    assert_eq!(row.revision, 0);
    assert!(row.state.native_bag().is_none());
    assert_eq!(row.state.gold(), 1000);
    let row = store.load(owner(301), id(9100)).unwrap();
    assert_eq!(row.revision, 1);
    assert!(
        (row.state.gold() == 800
            && row.state.inventory().quantity(item(1106)) == 9
            && row.state.inventory().quantity(item(3037)) == 15)
            || (row.state.gold() == 1000
                && row.state.inventory().quantity(item(3033)) == 3
                && row.state.inventory().quantity(item(3037)) == 0)
    );
    assert_common(&row);

    let staged = store.load(owner(301), id(9200)).unwrap();
    assert_eq!(
        (staged.revision, staged.state.level(), staged.state.gold()),
        (2, 1, 800)
    );
    assert_eq!(staged.state.inventory().quantity(item(1106)), 9);
    assert_eq!(staged.state.inventory().quantity(item(3037)), 0);
    assert_eq!(staged.state.inventory().quantity(item(3033)), 3);
    assert_common(&staged);
    let aggregate = store.load(owner(301), id(9201)).unwrap();
    assert_eq!((aggregate.revision, aggregate.state.gold()), (0, 1000));
    assert!(aggregate.state.native_bag().is_none());
    assert_eq!(
        store.load(owner(301), id(9202)).unwrap(),
        VersionedCharacter {
            state: role_at_level(9202, true, 1000, 1),
            revision: 0,
        }
    );
    println!("MYSQL84_V1_SERIA_STAGE_RESTART_PASS");
    println!("MYSQL84_V1_SERIA_NATIVE_RESTART_PASS");
}
