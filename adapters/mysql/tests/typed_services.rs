//! External application-service contract against an explicitly authorized disposable v2 server.
#![cfg(unix)]

use dof100_domain::{
    AccountId, Character, CharacterId, FatigueDay, FatigueState, Inventory, InventoryRules, ItemId,
    NativeBagState, NativeStack, NativeWearState, QuestCatalog, QuestDefinition, QuestId,
    QuestJournal, QuestProgress, QuestSignal, QuestStep, ROGER_MATERIAL_IDS,
    ROGER_MATERIAL_STACK_LIMIT,
};
use dof100_mysql_adapter::{MysqlCharacterRepository, SyntheticMysqlConfig};
use dof100_server::{
    AccountCargoContext, AccountCargoPhase, AccountCargoService, ErrorCode, RogerProductionContext,
    RogerProductionPhase, RogerProductionRequest, RogerProductionService,
};
use dof100_storage::{
    AccountCargoOpenRequest, AccountCargoRepository, AccountCargoVersion, CharacterRepository,
    CharacterVersion, VersionedCharacter,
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
        ROGER_MATERIAL_IDS
            .into_iter()
            .map(|n| (item(n), ROGER_MATERIAL_STACK_LIMIT)),
    )
    .unwrap()
}
fn quests() -> QuestCatalog {
    // Synthetic definition for persistence of completion only, not original quest content.
    QuestCatalog::new([QuestDefinition {
        id: QuestId::new(3515).unwrap(),
        prerequisites: vec![],
        steps: vec![QuestStep {
            signal: QuestSignal::NpcDialogue(nz(1)),
            materials: vec![],
            rewards: vec![],
            reward_gold: 0,
        }],
    }])
    .unwrap()
}
fn config() -> SyntheticMysqlConfig {
    let hex =
        std::env::var("DOF100_MYSQL_TEST_MARKER").expect("explicit disposable v2 fixture marker");
    assert_eq!(hex.len(), 32);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()));
    let mut marker = [0; 16];
    for (i, b) in marker.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlConfig::new_with_account_cargo(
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
fn role(n: u64, who: u64, gold: u64, materials: u64, completed: bool) -> Character {
    let stacks = vec![stack(121, 3030, materials), stack(122, 3134, 2)];
    let counts = stacks.iter().map(|s| (s.item, s.quantity));
    let mut row = Character::restore_with_inventory(
        id(n),
        owner(who),
        format!("synthetic {n}"),
        63,
        gold,
        Inventory::from_counts(&rules(), counts).unwrap(),
    )
    .unwrap();
    row.initialize_native_bag(NativeBagState::restore(0, stacks, [], [], nz(100)).unwrap())
        .unwrap();
    row.initialize_native_wear(NativeWearState::empty())
        .unwrap();
    row.initialize_fatigue(
        FatigueState::restore(156, 20, Some(FatigueDay::from_ordinal(1)), [nz(5)]).unwrap(),
    )
    .unwrap();
    let records = completed.then(|| (QuestId::new(3515).unwrap(), QuestProgress::Completed));
    row.with_restored_quests(
        QuestJournal::restore(&quests(), records, completed.then(|| nz(6))).unwrap(),
    )
}
fn version(row: &VersionedCharacter) -> CharacterVersion {
    CharacterVersion {
        owner: row.state.owner(),
        id: row.state.id(),
        revision: row.revision,
    }
}
fn cargo_context(row: &VersionedCharacter) -> AccountCargoContext {
    AccountCargoContext {
        selected: Some(version(row)),
        phase: AccountCargoPhase::Town,
    }
}
fn cargo_request(row: &VersionedCharacter, revision: u64) -> AccountCargoOpenRequest {
    AccountCargoOpenRequest {
        character: version(row),
        cargo: AccountCargoVersion {
            owner: row.state.owner(),
            revision,
        },
    }
}
fn production_context(row: &VersionedCharacter) -> RogerProductionContext {
    RogerProductionContext {
        selected: Some(version(row)),
        current_player: true,
        phase: RogerProductionPhase::Town,
        dead: false,
        special_run: 0,
        special_party: 0,
        raid: false,
        town: 6,
        area: 0,
        job: Some(0),
    }
}
fn request() -> RogerProductionRequest {
    RogerProductionRequest {
        recipe: 5057,
        quantity: 2,
    }
}
fn read(store: &impl CharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn assert_production(
    row: &VersionedCharacter,
    initial: &Character,
    revision: u64,
    times: u64,
    cargo_paid: bool,
) {
    assert_eq!(row.revision, revision);
    assert_eq!(
        row.state.gold(),
        initial.gold() - times * 100 - u64::from(cargo_paid) * 100000
    );
    assert_eq!(
        row.state.inventory().quantity(item(3030)),
        initial.inventory().quantity(item(3030)) - times * 2
    );
    assert_eq!(row.state.inventory().quantity(item(3134)), 2 + times * 2);
    assert_eq!(row.state.quests(), initial.quests());
    assert_eq!(row.state.fatigue(), initial.fatigue());
    assert_eq!(row.state.native_wear(), initial.native_wear());
    assert_eq!(
        row.state.native_bag().unwrap().clone(),
        NativeBagState::restore(
            0,
            vec![
                stack(
                    121,
                    3030,
                    initial.inventory().quantity(item(3030)) - times * 2
                ),
                stack(122, 3134, 2 + times * 2)
            ],
            [],
            [],
            nz(100),
        )
        .unwrap()
    );
}

#[test]
#[ignore = "requires a separate fresh authorized synthetic v2 MySQL datadir, not the repository-test fixture instance"]
fn mysql84_v2_typed_services_atomic_contract() {
    let rules = rules();
    let quests = quests();
    let store = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let other = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let cargo = AccountCargoService::new(&store);
    let produce = RogerProductionService::new(&store, &rules);

    let row = store.create(role(3000, 110, 130000, 5, true)).unwrap();
    let who = row.state.owner();
    let ctx = cargo_context(&row);
    let req = cargo_request(&row, 0);
    let header = cargo.read_header_trusted(who, ctx).unwrap();
    assert_eq!(
        (header.header.capacity, header.header.version.revision),
        (0, 0)
    );
    assert_eq!(header.character, version(&row));
    assert_eq!(
        cargo.open_trusted(owner(111), ctx, req),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(
        cargo.open_trusted(
            who,
            AccountCargoContext {
                selected: None,
                ..ctx
            },
            req
        ),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(
        cargo.open_trusted(
            who,
            AccountCargoContext {
                phase: AccountCargoPhase::Other,
                ..ctx
            },
            req
        ),
        Err(ErrorCode::InvalidCommand)
    );
    assert_eq!(
        cargo.open_trusted(who, ctx, cargo_request(&row, 1)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(read(&other, &row), row);
    let committed = cargo.open_trusted(who, ctx, req).unwrap();
    let paid = read(&other, &row);
    let mut expected = row.state.clone();
    expected.spend_gold(100000).unwrap();
    assert_eq!(
        paid,
        VersionedCharacter {
            state: expected,
            revision: 1
        }
    );
    assert_eq!(committed.receipt().character, paid);
    assert_eq!(
        committed.receipt().cargo,
        other.load_account_cargo(who).unwrap()
    );
    assert_eq!(
        (
            committed.header_projection().capacity,
            committed.header_projection().version.revision
        ),
        (1, 1)
    );
    assert_eq!(cargo.open_trusted(who, ctx, req), Err(ErrorCode::Conflict));
    assert_eq!(
        cargo.open_trusted(who, cargo_context(&paid), cargo_request(&paid, 1)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(read(&other, &row), paid);

    let first = store.create(role(3100, 111, 130000, 5, true)).unwrap();
    let second = store.create(role(3101, 111, 130000, 5, true)).unwrap();
    let gate = Barrier::new(2);
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| {
            gate.wait();
            cargo.open_trusted(owner(111), cargo_context(&first), cargo_request(&first, 0))
        });
        let b = s.spawn(|| {
            gate.wait();
            AccountCargoService::new(&other).open_trusted(
                owner(111),
                cargo_context(&second),
                cargo_request(&second, 0),
            )
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Err(ErrorCode::Conflict))
            .count(),
        1
    );
    let a = read(&other, &first);
    let b = read(&store, &second);
    assert_eq!(a.revision + b.revision, 1);
    assert_eq!(a.state.gold() + b.state.gold(), 160000);
    let winner = results.into_iter().find_map(Result::ok).unwrap();
    assert_eq!(
        winner.receipt().cargo,
        store.load_account_cargo(owner(111)).unwrap()
    );

    let rejected = store.create(role(3900, 112, 130000, 5, true)).unwrap();
    let before = store.load_account_cargo(owner(112)).unwrap();
    assert_eq!(
        cargo.open_trusted(
            owner(112),
            cargo_context(&rejected),
            cargo_request(&rejected, 0)
        ),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(read(&other, &rejected), rejected);
    assert_eq!(other.load_account_cargo(owner(112)).unwrap(), before);

    let row = store.create(role(4000, 113, 1000, 5, true)).unwrap();
    let who = row.state.owner();
    let ctx = production_context(&row);
    assert_eq!(
        produce.produce_trusted(owner(114), ctx, request()),
        Err(ErrorCode::CharacterUnavailable)
    );
    assert_eq!(
        produce.produce_trusted(who, RogerProductionContext { job: None, ..ctx }, request()),
        Err(ErrorCode::EligibilityRequired)
    );
    assert_eq!(
        produce.produce_trusted(who, RogerProductionContext { area: 1, ..ctx }, request()),
        Err(ErrorCode::EligibilityRequired)
    );
    assert_eq!(read(&other, &row), row);
    let gate = Barrier::new(2);
    let results = std::thread::scope(|s| {
        let a = s.spawn(|| {
            gate.wait();
            produce.produce_trusted(who, ctx, request())
        });
        let b = s.spawn(|| {
            gate.wait();
            RogerProductionService::new(&other, &rules).produce_trusted(who, ctx, request())
        });
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Err(ErrorCode::Conflict))
            .count(),
        1
    );
    let won = results.into_iter().find_map(Result::ok).unwrap();
    let observed = read(&other, &row);
    assert_eq!(won.character(), &observed);
    assert_eq!(won.gold_cost(), 100);
    assert_eq!(won.debits().len(), 1);
    assert_eq!((won.debits()[0].slot, won.debits()[0].quantity), (121, 2));
    assert_eq!(won.gained(), stack(122, 3134, 2));
    assert_eq!(won.resulting_stack(), stack(122, 3134, 4));
    assert_production(&observed, &row.state, 1, 1, false);
    assert_eq!(
        produce.produce_trusted(who, ctx, request()),
        Err(ErrorCode::Conflict)
    );
    let second = produce
        .produce_trusted(who, production_context(&observed), request())
        .unwrap();
    let done = read(&other, &row);
    assert_eq!(second.character(), &done);
    assert_production(&done, &row.state, 2, 2, false);
    assert_eq!(
        produce.produce_trusted(who, production_context(&done), request()),
        Err(ErrorCode::InsufficientItems)
    );
    assert_eq!(read(&other, &row), done);

    let noquest = store.create(role(4001, 113, 1000, 5, false)).unwrap();
    assert_eq!(
        produce.produce_trusted(who, production_context(&noquest), request()),
        Err(ErrorCode::EligibilityRequired)
    );
    assert_eq!(read(&other, &noquest), noquest);
    let rejected = store.create(role(4900, 113, 1000, 5, true)).unwrap();
    assert_eq!(
        produce.produce_trusted(who, production_context(&rejected), request()),
        Err(ErrorCode::Unavailable)
    );
    assert_eq!(read(&other, &rejected), rejected);

    // C305 and C25 contend on one role version. A losing C305 must roll back its header.
    let row = store.create(role(5000, 114, 130000, 5, true)).unwrap();
    let who = row.state.owner();
    let gate = Barrier::new(2);
    let (opened, produced) = std::thread::scope(|s| {
        let a = s.spawn(|| {
            gate.wait();
            cargo.open_trusted(who, cargo_context(&row), cargo_request(&row, 0))
        });
        let b = s.spawn(|| {
            gate.wait();
            RogerProductionService::new(&other, &rules).produce_trusted(
                who,
                production_context(&row),
                request(),
            )
        });
        (a.join().unwrap(), b.join().unwrap())
    });
    let mid = read(&other, &row);
    let header = other.load_account_cargo(who).unwrap();
    match (opened, produced) {
        (Ok(receipt), Err(ErrorCode::Conflict)) => {
            assert_eq!(receipt.receipt().character, mid);
            assert_eq!(receipt.receipt().cargo, header);
            assert_eq!((header.revision, header.state.capacity()), (1, 1));
            assert_production(&mid, &row.state, 1, 0, true);
            produce
                .produce_trusted(who, production_context(&mid), request())
                .unwrap();
        }
        (Err(ErrorCode::Conflict), Ok(receipt)) => {
            assert_eq!(receipt.character(), &mid);
            assert_eq!((header.revision, header.state.capacity()), (0, 0));
            assert_production(&mid, &row.state, 1, 1, false);
            cargo
                .open_trusted(who, cargo_context(&mid), cargo_request(&mid, 0))
                .unwrap();
        }
        unexpected => panic!("unexpected service outcome: {unexpected:?}"),
    }
    let done = read(&other, &row);
    assert_production(&done, &row.state, 2, 1, true);
    let header = other.load_account_cargo(who).unwrap();
    assert_eq!((header.revision, header.state.capacity()), (1, 1));
    println!("MYSQL84_V2_TYPED_SERVICES_CONTRACT_PASS");
}

#[test]
#[ignore = "requires actual restart of the same dedicated disposable typed-service v2 datadir"]
fn mysql84_v2_typed_services_restart_persistence() {
    let rules = rules();
    let quests = quests();
    let store = MysqlCharacterRepository::open(config(), &rules, &quests).unwrap();
    let cargo = AccountCargoService::new(&store);
    let produce = RogerProductionService::new(&store, &rules);
    for (n, who, gold, revision, times, paid) in [
        (3000, 110, 130000, 1, 0, true),
        (3900, 112, 130000, 0, 0, false),
        (4000, 113, 1000, 2, 2, false),
        (4900, 113, 1000, 0, 0, false),
        (5000, 114, 130000, 2, 1, true),
    ] {
        let initial = role(n, who, gold, 5, true);
        let row = store.load(owner(who), id(n)).unwrap();
        assert_production(&row, &initial, revision, times, paid);
        if revision > 0 {
            let old = VersionedCharacter {
                state: initial,
                revision: 0,
            };
            assert_eq!(
                produce.produce_trusted(owner(who), production_context(&old), request()),
                Err(ErrorCode::Conflict)
            );
            assert_eq!(read(&store, &row), row);
        }
    }
    let a = store.load(owner(111), id(3100)).unwrap();
    let b = store.load(owner(111), id(3101)).unwrap();
    assert_eq!(a.revision + b.revision, 1);
    for row in [&a, &b] {
        assert_production(
            row,
            &role(row.state.id().get(), 111, 130000, 5, true),
            row.revision,
            0,
            row.revision == 1,
        );
    }
    for (who, capacity, revision) in [
        (110, 1, 1),
        (111, 1, 1),
        (112, 0, 0),
        (113, 0, 0),
        (114, 1, 1),
    ] {
        let header = store.load_account_cargo(owner(who)).unwrap();
        assert_eq!(
            (header.state.capacity(), header.revision),
            (capacity, revision)
        );
    }
    let row = store.load(owner(110), id(3000)).unwrap();
    assert_eq!(
        cargo.open_trusted(owner(110), cargo_context(&row), cargo_request(&row, 1)),
        Err(ErrorCode::Conflict)
    );
    assert_eq!(read(&store, &row), row);
    println!("MYSQL84_V2_TYPED_SERVICES_RESTART_PASS");
}
