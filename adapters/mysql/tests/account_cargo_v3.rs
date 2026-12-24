//! Explicit synthetic schema v3 only, with old v1/v2 fail-closed compatibility probes.
#![cfg(unix)]
use dof100_domain::{
    AccountId, Character, CharacterId, FatigueDay, FatigueState, InventoryRules, NativeBagState,
    NativeWearState, QuestCatalog,
};
use dof100_mysql_adapter::{MysqlCharacterRepository, SyntheticMysqlConfig};
use dof100_server::{
    AccountCargoContext, AccountCargoExpansionService, AccountCargoPhase, AccountCargoService,
    ErrorCode as E, ExpansionCeraEvidence, TrustedExpansionCeraEvidence,
};
use dof100_storage::{
    AccountCargoExpansionRequest, AccountCargoFirstExpansionRepository, AccountCargoOpenRequest,
    AccountCargoRepository, AccountCargoVersion, CharacterRepository, CharacterVersion, StoreError,
    VersionedAccountCargo, VersionedCharacter,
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
fn marker() -> [u8; 16] {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("explicit synthetic marker");
    assert_eq!(hex.len(), 32);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()));
    let mut out = [0; 16];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    out
}
fn config(version: u8, generation: u64, marker: [u8; 16]) -> SyntheticMysqlConfig {
    let dir = std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR")
        .expect("explicit isolated Unix socket directory");
    let password =
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("dedicated synthetic password");
    let path = Path::new(&dir);
    match version {
        1 => SyntheticMysqlConfig::new(path, password, nz(generation), marker),
        2 => SyntheticMysqlConfig::new_with_account_cargo(path, password, nz(generation), marker),
        3 => SyntheticMysqlConfig::new_with_account_cargo_first_expansion(
            path,
            password,
            nz(generation),
            marker,
        ),
        _ => panic!("unknown fixture version"),
    }
    .unwrap()
}
fn role(n: u64, who: u64, level: u8, gold: u64) -> Character {
    let mut c = Character::restore(
        id(n),
        owner(who),
        format!("synthetic expansion {n}"),
        level,
        gold,
    )
    .unwrap();
    c.initialize_native_bag(NativeBagState::restore(0, vec![], [], [], nz(10)).unwrap())
        .unwrap();
    c.initialize_native_wear(NativeWearState::empty()).unwrap();
    c.initialize_fatigue(
        FatigueState::restore(156, 20, Some(FatigueDay::from_ordinal(1)), [nz(7)]).unwrap(),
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
fn cargo_key(cargo: VersionedAccountCargo) -> AccountCargoVersion {
    AccountCargoVersion {
        owner: cargo.state.owner(),
        revision: cargo.revision,
    }
}
fn ctx(row: &VersionedCharacter) -> AccountCargoContext {
    AccountCargoContext {
        selected: Some(key(row)),
        phase: AccountCargoPhase::Town,
    }
}
fn request(row: &VersionedCharacter, cargo: VersionedAccountCargo) -> AccountCargoExpansionRequest {
    AccountCargoExpansionRequest {
        character: key(row),
        cargo: cargo_key(cargo),
    }
}
fn proof(req: AccountCargoExpansionRequest) -> TrustedExpansionCeraEvidence {
    TrustedExpansionCeraEvidence {
        character: req.character,
        cargo: req.cargo,
        evidence: ExpansionCeraEvidence::ConfirmedNonnegativeNoMutation,
    }
}
fn read(store: &impl CharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn expand(
    store: &MysqlCharacterRepository<'_>,
    row: &VersionedCharacter,
    cargo: VersionedAccountCargo,
) -> Result<dof100_server::CommittedAccountCargoExpansion, E> {
    let req = request(row, cargo);
    AccountCargoExpansionService::new(store).expand_first_trusted(
        row.state.owner(),
        ctx(row),
        req,
        Some(proof(req)),
    )
}
fn old_guard(version: u8) {
    let rules = InventoryRules::new(8, []).unwrap();
    let quests = QuestCatalog::new([]).unwrap();
    let store =
        MysqlCharacterRepository::open(config(version, 1, marker()), &rules, &quests).unwrap();
    assert!(matches!(
        MysqlCharacterRepository::open(config(3, 1, marker()), &rules, &quests),
        Err(StoreError::Unavailable)
    ));
    let req = AccountCargoExpansionRequest {
        character: CharacterVersion {
            owner: owner(100),
            id: id(2000),
            revision: 0,
        },
        cargo: AccountCargoVersion {
            owner: owner(100),
            revision: 0,
        },
    };
    assert_eq!(
        store.expand_account_cargo_first(req),
        Err(StoreError::Unavailable.into())
    );
}
#[test]
#[ignore = "requires existing fresh synthetic v1 repository fixture"]
fn mysql84_v1_rejects_first_expansion_v3() {
    old_guard(1);
    println!("MYSQL84_V1_C306_V3_GUARD_PASS");
}
#[test]
#[ignore = "requires existing fresh synthetic v2 repository fixture"]
fn mysql84_v2_rejects_first_expansion_v3() {
    old_guard(2);
    println!("MYSQL84_V2_C306_V3_GUARD_PASS");
}
#[test]
#[ignore = "requires eighth independent fresh v3 synthetic fixture"]
fn mysql84_v3_first_cargo_expansion_contract() {
    let rules = InventoryRules::new(8, []).unwrap();
    let quests = QuestCatalog::new([]).unwrap();
    let store = MysqlCharacterRepository::open(config(3, 1, marker()), &rules, &quests).unwrap();
    let other = MysqlCharacterRepository::open(config(3, 1, marker()), &rules, &quests).unwrap();
    for version in [1, 2] {
        assert!(matches!(
            MysqlCharacterRepository::open(config(version, 1, marker()), &rules, &quests),
            Err(StoreError::Unavailable)
        ));
    }
    let mut wrong = marker();
    wrong[0] ^= 1;
    if wrong == [0; 16] {
        wrong[1] = 1;
    }
    assert!(matches!(
        MysqlCharacterRepository::open(config(3, 1, wrong), &rules, &quests),
        Err(StoreError::Unavailable)
    ));
    assert!(matches!(
        MysqlCharacterRepository::open(config(3, 2, marker()), &rules, &quests),
        Err(StoreError::Unavailable)
    ));
    let cargo = store.load_account_cargo(owner(200)).unwrap();
    assert_eq!((cargo.state.capacity(), cargo.revision), (0, 0));
    let row = store.create(role(13000, 200, 60, 2_100_000)).unwrap();
    assert_eq!(expand(&store, &row, cargo), Err(E::Conflict));
    let opened = AccountCargoService::new(&store)
        .open_trusted(
            owner(200),
            ctx(&row),
            AccountCargoOpenRequest {
                character: key(&row),
                cargo: cargo_key(cargo),
            },
        )
        .unwrap();
    assert_eq!(
        (
            opened.receipt().cargo.state.capacity(),
            opened.receipt().cargo.revision
        ),
        (1, 1)
    );
    let result = expand(&store, &opened.receipt().character, opened.receipt().cargo).unwrap();
    assert_eq!(
        (
            result.header_projection().capacity,
            result.header_projection().version.revision
        ),
        (8, 2)
    );
    let mut expected = row.state.clone();
    expected.spend_gold(2_100_000).unwrap();
    assert_eq!(
        read(&other, &row),
        VersionedCharacter {
            state: expected,
            revision: 2
        }
    );

    let cargo = store.load_account_cargo(owner(201)).unwrap();
    assert_eq!((cargo.state.capacity(), cargo.revision), (1, 17));
    let row = store
        .create(role(13100, 201, 100, i32::MAX as u64))
        .unwrap();
    let req = request(&row, cargo);
    let svc = AccountCargoExpansionService::new(&store);
    assert_eq!(
        svc.expand_first_trusted(owner(201), ctx(&row), req, None),
        Err(E::EligibilityRequired)
    );
    assert_eq!(
        svc.expand_first_trusted(owner(202), ctx(&row), req, Some(proof(req))),
        Err(E::CharacterUnavailable)
    );
    let mut stale = req;
    stale.cargo.revision += 1;
    assert_eq!(
        svc.expand_first_trusted(owner(201), ctx(&row), stale, Some(proof(stale))),
        Err(E::Conflict)
    );
    assert_eq!(read(&other, &row), row);
    assert_eq!(other.load_account_cargo(owner(201)).unwrap(), cargo);
    let result = expand(&store, &row, cargo).unwrap();
    let mut expected = row.state.clone();
    expected.spend_gold(2_000_000).unwrap();
    assert_eq!(
        result.receipt().character,
        VersionedCharacter {
            state: expected,
            revision: 1
        }
    );
    assert_eq!(read(&other, &row), result.receipt().character);
    let expanded = other.load_account_cargo(owner(201)).unwrap();
    assert_eq!((expanded.state.capacity(), expanded.revision), (8, 18));
    assert_eq!(result.receipt().cargo, expanded);
    assert_eq!(expand(&store, &row, cargo), Err(E::Conflict));
    assert_eq!(
        expand(&store, &result.receipt().character, expanded),
        Err(E::Conflict)
    );

    let cargo = store.load_account_cargo(owner(202)).unwrap();
    let row = store.create(role(13200, 202, 60, 2_100_000)).unwrap();
    assert_eq!((cargo.state.capacity(), cargo.revision), (8, 42));
    assert_eq!(expand(&store, &row, cargo), Err(E::Conflict));
    assert_eq!(
        AccountCargoService::new(&store).open_trusted(
            owner(202),
            ctx(&row),
            AccountCargoOpenRequest {
                character: key(&row),
                cargo: cargo_key(cargo)
            }
        ),
        Err(E::Conflict)
    );
    assert_eq!(read(&other, &row), row);

    let cargo = store.load_account_cargo(owner(203)).unwrap();
    let a = store.create(role(13300, 203, 60, 2_100_000)).unwrap();
    let b = store.create(role(13301, 203, 60, 2_100_000)).unwrap();
    let gate = Barrier::new(2);
    let results = std::thread::scope(|s| {
        let x = s.spawn(|| {
            gate.wait();
            expand(&store, &a, cargo)
        });
        let y = s.spawn(|| {
            gate.wait();
            expand(&other, &b, cargo)
        });
        [x.join().unwrap(), y.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results.iter().filter(|r| **r == Err(E::Conflict)).count(),
        1
    );
    let x = read(&other, &a);
    let y = read(&store, &b);
    assert_eq!(x.revision + y.revision, 1);
    assert_eq!(x.state.gold() + y.state.gold(), 2_200_000);
    let winner = results.into_iter().find_map(Result::ok).unwrap();
    assert_eq!(
        winner.receipt().cargo,
        store.load_account_cargo(owner(203)).unwrap()
    );

    let cargo = store.load_account_cargo(owner(204)).unwrap();
    let row = store.create(role(13400, 204, 60, 2_100_000)).unwrap();
    let mut candidate = row.state.clone();
    candidate.credit_gold(5).unwrap();
    let gate = Barrier::new(2);
    let (a, b) = std::thread::scope(|s| {
        let x = s.spawn(|| {
            gate.wait();
            expand(&store, &row, cargo)
        });
        let y = s.spawn(|| {
            gate.wait();
            other.save(row.revision, candidate)
        });
        (x.join().unwrap(), y.join().unwrap())
    });
    let actual = read(&other, &row);
    let header = other.load_account_cargo(owner(204)).unwrap();
    match (a, b) {
        (Ok(r), Err(StoreError::RevisionConflict)) => {
            assert_eq!(r.receipt().character, actual);
            assert_eq!(r.receipt().cargo, header);
            assert_eq!(actual.state.gold(), 100000);
            assert_eq!(header.state.capacity(), 8);
        }
        (Err(E::Conflict), Ok(r)) => {
            assert_eq!(r, actual);
            assert_eq!(actual.state.gold(), 2_100_005);
            assert_eq!(header, cargo);
        }
        other => panic!("unexpected concurrent results {other:?}"),
    }
    assert_eq!(actual.revision, 1);

    for (n, who, level, gold, error) in [
        (13500, 205, 60, 2_000_000, E::Overflow),
        (13600, 206, 59, 2_000_000, E::InvalidCommand),
        (13700, 207, 60, 1_999_999, E::InsufficientGold),
        (13800, 208, 60, i32::MAX as u64 + 1, E::InvalidCommand),
        (13900, 210, 60, 2_100_000, E::Unavailable),
    ] {
        let cargo = store.load_account_cargo(owner(who)).unwrap();
        let row = store.create(role(n, who, level, gold)).unwrap();
        assert_eq!(expand(&store, &row, cargo), Err(error));
        assert_eq!(read(&other, &row), row);
        assert_eq!(other.load_account_cargo(owner(who)).unwrap(), cargo);
    }
    let missing = store.create(role(13801, 299, 60, 2_100_000)).unwrap();
    let req = AccountCargoExpansionRequest {
        character: key(&missing),
        cargo: AccountCargoVersion {
            owner: owner(299),
            revision: 0,
        },
    };
    assert_eq!(
        AccountCargoExpansionService::new(&store).expand_first_trusted(
            owner(299),
            ctx(&missing),
            req,
            Some(proof(req))
        ),
        Err(E::CharacterUnavailable)
    );
    assert_eq!(
        other.load_account_cargo(owner(299)),
        Err(StoreError::NotFound)
    );
    assert_eq!(read(&other, &missing), missing);
    println!("MYSQL84_V3_C306_FIRST_EXPANSION_PASS");
}
#[test]
#[ignore = "requires actual stop/start of the same eighth v3 fixture"]
fn mysql84_v3_first_cargo_expansion_restart_persistence() {
    let rules = InventoryRules::new(8, []).unwrap();
    let quests = QuestCatalog::new([]).unwrap();
    let store = MysqlCharacterRepository::open(config(3, 1, marker()), &rules, &quests).unwrap();
    for (who, capacity, revision) in [
        (200, 8, 2),
        (201, 8, 18),
        (202, 8, 42),
        (203, 8, 1),
        (205, 1, u64::MAX),
        (206, 1, 0),
        (207, 1, 0),
        (208, 1, 0),
        (209, 0, 23),
        (210, 1, 0),
    ] {
        let header = store.load_account_cargo(owner(who)).unwrap();
        assert_eq!(
            (header.state.capacity(), header.revision),
            (capacity, revision)
        );
    }
    for (n, who, level, gold, revision) in [
        (13000, 200, 60, 0, 2),
        (13100, 201, 100, i32::MAX as u64 - 2_000_000, 1),
        (13200, 202, 60, 2_100_000, 0),
        (13500, 205, 60, 2_000_000, 0),
        (13600, 206, 59, 2_000_000, 0),
        (13700, 207, 60, 1_999_999, 0),
        (13800, 208, 60, i32::MAX as u64 + 1, 0),
        (13900, 210, 60, 2_100_000, 0),
        (13801, 299, 60, 2_100_000, 0),
    ] {
        let row = store.load(owner(who), id(n)).unwrap();
        assert_eq!(
            row,
            VersionedCharacter {
                state: role(n, who, level, gold),
                revision
            }
        );
    }
    let a = store.load(owner(203), id(13300)).unwrap();
    let b = store.load(owner(203), id(13301)).unwrap();
    assert_eq!(a.revision + b.revision, 1);
    assert_eq!(a.state.gold() + b.state.gold(), 2_200_000);
    let r = store.load(owner(204), id(13400)).unwrap();
    let h = store.load_account_cargo(owner(204)).unwrap();
    assert_eq!(r.revision, 1);
    assert!(
        (r.state.gold() == 100000 && h.state.capacity() == 8 && h.revision == 1)
            || (r.state.gold() == 2_100_005 && h.state.capacity() == 1 && h.revision == 0)
    );
    let r = store.load(owner(201), id(13100)).unwrap();
    let h = store.load_account_cargo(owner(201)).unwrap();
    assert_eq!(expand(&store, &r, h), Err(E::Conflict));
    assert_eq!(read(&store, &r), r);
    println!("MYSQL84_V3_C306_FIRST_EXPANSION_RESTART_PASS");
}
