//! Dedicated ordinary battle-pass v4 fixture and explicit older-schema guards.
#![cfg(unix)]
use dof100_domain::{
    AccountId, Character, CharacterId, FatigueDay, FatigueState, InventoryRules, NativeBagState,
    NativeWearState, QuestCatalog,
    battle_pass::{BattlePassContext, BattlePassError, MissionCategory},
};
use dof100_mysql_adapter::{MysqlCharacterRepository, SyntheticMysqlConfig};
use dof100_server::{BattlePassService, CommittedBattlePass, TrustedBattlePassContext};
use dof100_storage::{
    AccountBattlePassRepository, AccountCargoRepository, BattlePassOperation as Op,
    BattlePassRequest, BattlePassTransactionError as E, BattlePassVersion, CharacterRepository,
    CharacterVersion, StoreError, VersionedBattlePass, VersionedCharacter,
};
use std::{num::NonZeroU64, path::Path, sync::Barrier};

const VISIT: Op = Op::ShopVisit {
    mission_id: 2,
    visit_count: 1,
    reserved: 0,
};
const CLAIM: Op = Op::ClaimXp {
    category: MissionCategory::Daily,
    mission_id: 2,
    index: 1,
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
    let dir = std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated Unix socket");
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
        4 => SyntheticMysqlConfig::new_with_ordinary_battle_pass(
            path,
            password,
            nz(generation),
            marker,
        ),
        _ => panic!("unknown fixture schema"),
    }
    .unwrap()
}
fn role(n: u64, who: u64) -> Character {
    let mut c =
        Character::restore(id(n), owner(who), format!("synthetic pass {n}"), 60, 12345).unwrap();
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
fn context(row: &VersionedCharacter, revision: u64, day: i64) -> TrustedBattlePassContext {
    TrustedBattlePassContext {
        selected: Some(key(row)),
        pass: BattlePassVersion {
            owner: row.state.owner(),
            revision,
        },
        current_player: true,
        town: true,
        activity_2520_open: true,
        unix_seconds: day * 86400 - 7200,
    }
}
fn apply(
    store: &MysqlCharacterRepository<'_>,
    row: &VersionedCharacter,
    revision: u64,
    day: i64,
    operation: Op,
) -> Result<CommittedBattlePass, E> {
    BattlePassService::new(store).apply_trusted(
        row.state.owner(),
        context(row, revision, day),
        operation,
    )
}
fn read(store: &impl CharacterRepository, row: &VersionedCharacter) -> VersionedCharacter {
    store.load(row.state.owner(), row.state.id()).unwrap()
}
fn pass(store: &impl AccountBattlePassRepository, who: u64) -> VersionedBattlePass {
    store.load_battle_pass(owner(who)).unwrap()
}
fn visited(pass: &VersionedBattlePass) -> bool {
    pass.state
        .missions(MissionCategory::Daily)
        .iter()
        .find(|r| r.id == 2)
        .is_some_and(|r| r.ready)
}

fn old_guard(version: u8) {
    let rules = InventoryRules::new(8, []).unwrap();
    let quests = QuestCatalog::new([]).unwrap();
    let store =
        MysqlCharacterRepository::open(config(version, 1, marker()), &rules, &quests).unwrap();
    assert!(matches!(
        MysqlCharacterRepository::open(config(4, 1, marker()), &rules, &quests),
        Err(StoreError::Unavailable)
    ));
    assert_eq!(
        store.load_battle_pass(owner(300)),
        Err(StoreError::Unavailable)
    );
    assert_eq!(
        store.apply_battle_pass(BattlePassRequest {
            character: CharacterVersion {
                owner: owner(300),
                id: id(15000),
                revision: 0
            },
            pass: BattlePassVersion {
                owner: owner(300),
                revision: 0
            },
            context: BattlePassContext {
                owner: owner(300),
                unix_seconds: 7000 * 86400 - 7200,
                activity_open: true
            },
            operation: VISIT,
        }),
        Err(StoreError::Unavailable.into())
    );
}
#[test]
#[ignore = "requires existing fresh synthetic v1 fixture"]
fn mysql84_v1_rejects_battle_pass_v4() {
    old_guard(1);
    println!("MYSQL84_V1_BATTLE_PASS_V4_GUARD_PASS");
}
#[test]
#[ignore = "requires existing fresh synthetic v2 fixture"]
fn mysql84_v2_rejects_battle_pass_v4() {
    old_guard(2);
    println!("MYSQL84_V2_BATTLE_PASS_V4_GUARD_PASS");
}
#[test]
#[ignore = "requires existing fresh synthetic v3 fixture"]
fn mysql84_v3_rejects_battle_pass_v4() {
    old_guard(3);
    println!("MYSQL84_V3_BATTLE_PASS_V4_GUARD_PASS");
}

#[test]
#[ignore = "requires ninth fresh synthetic v4 fixture and admin seed from real codec"]
fn mysql84_v4_battle_pass_contract() {
    let rules = InventoryRules::new(8, []).unwrap();
    let quests = QuestCatalog::new([]).unwrap();
    let store = MysqlCharacterRepository::open(config(4, 1, marker()), &rules, &quests).unwrap();
    let other = MysqlCharacterRepository::open(config(4, 1, marker()), &rules, &quests).unwrap();
    for version in [1, 2, 3] {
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
        MysqlCharacterRepository::open(config(4, 1, wrong), &rules, &quests),
        Err(StoreError::Unavailable)
    ));
    assert!(matches!(
        MysqlCharacterRepository::open(config(4, 2, marker()), &rules, &quests),
        Err(StoreError::Unavailable)
    ));
    assert_eq!(
        store.load_account_cargo(owner(300)),
        Err(StoreError::Unavailable)
    );

    let a = store.create(role(15000, 300)).unwrap();
    let b = store.create(role(15001, 300)).unwrap();
    let empty = pass(&other, 300);
    let unrelated = pass(&other, 309);
    let context_a = context(&a, 0, 7000);
    assert_eq!(
        BattlePassService::new(&store).apply_trusted(owner(309), context_a, VISIT),
        Err(StoreError::NotFound.into())
    );
    let mut closed = context_a;
    closed.activity_2520_open = false;
    assert_eq!(
        BattlePassService::new(&store).apply_trusted(owner(300), closed, VISIT),
        Err(BattlePassError::Inactive.into())
    );
    assert_eq!(
        apply(&store, &a, 0, 7000, CLAIM),
        Err(BattlePassError::Incomplete.into())
    );
    assert_eq!(read(&other, &a), a);
    assert_eq!(pass(&other, 300), empty);
    let visit = apply(&store, &a, 0, 7000, VISIT).unwrap();
    assert!(visit.receipt().changed);
    assert_eq!(visit.receipt().pass.revision, 1);
    assert_eq!(visit.receipt().character.revision, 1);
    assert_eq!(visit.receipt().character.state, a.state);
    assert_eq!(read(&other, &a), visit.receipt().character);
    assert_eq!(pass(&other, 300), visit.receipt().pass);
    let replay = apply(&other, &b, 1, 7000, VISIT).unwrap();
    assert!(!replay.receipt().changed);
    assert_eq!(replay.receipt().character, b);
    assert_eq!(replay.receipt().pass, visit.receipt().pass);
    let claim = apply(&other, &b, 1, 7000, CLAIM).unwrap();
    assert_eq!(claim.receipt().claim.unwrap().gained, 200);
    assert_eq!(claim.receipt().character.state, b.state);
    assert_eq!(claim.receipt().character.revision, 1);
    assert_eq!(claim.receipt().pass.revision, 2);
    let projected = claim
        .plan_ordinary_projection(
            owner(300),
            key(&claim.receipt().character),
            BattlePassVersion {
                owner: owner(300),
                revision: 2,
            },
        )
        .unwrap();
    assert_eq!(&projected.status().encode()[8..12], &200_u32.to_le_bytes());
    assert_eq!(
        &projected.missions().encode()[12..24],
        &[2, 0, 0, 0, 1, 0, 0, 0, 1, 1, 0, 0]
    );
    assert_eq!(projected.missions().encode()[528], 0);
    assert_eq!(
        apply(&store, &visit.receipt().character, 2, 7000, CLAIM),
        Err(BattlePassError::AlreadyClaimed.into())
    );
    assert_eq!(
        apply(&store, &a, 2, 7000, VISIT),
        Err(StoreError::RevisionConflict.into())
    );
    assert_eq!(
        apply(&store, &visit.receipt().character, 1, 7000, VISIT),
        Err(StoreError::RevisionConflict.into())
    );
    let next = apply(&store, &visit.receipt().character, 2, 7001, Op::Refresh).unwrap();
    assert_eq!(next.receipt().pass.revision, 3);
    assert_eq!(next.receipt().pass.state.day(), Some(7001));
    assert_eq!(next.receipt().pass.state.experience(), 200);
    assert!(!visited(&next.receipt().pass));
    assert_eq!(
        apply(&other, &claim.receipt().character, 3, 7000, VISIT),
        Err(BattlePassError::FuturePeriod.into())
    );
    assert_eq!(pass(&other, 300), next.receipt().pass);
    assert_eq!(pass(&other, 309), unrelated);

    let a = store.create(role(15100, 301)).unwrap();
    let b = store.create(role(15101, 301)).unwrap();
    let barrier = Barrier::new(2);
    let results = std::thread::scope(|s| {
        let x = s.spawn(|| {
            barrier.wait();
            apply(&store, &a, 0, 7000, VISIT)
        });
        let y = s.spawn(|| {
            barrier.wait();
            apply(&other, &b, 0, 7000, VISIT)
        });
        [x.join().unwrap(), y.join().unwrap()]
    });
    assert_eq!(results.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Err(StoreError::RevisionConflict.into()))
            .count(),
        1
    );
    assert_eq!(read(&other, &a).revision + read(&other, &b).revision, 1);
    let winner = results.into_iter().find_map(Result::ok).unwrap();
    assert_eq!(pass(&other, 301), winner.receipt().pass);

    let rejected = store.create(role(15900, 302)).unwrap();
    let before = pass(&other, 302);
    assert_eq!(
        apply(&store, &rejected, 0, 7000, VISIT),
        Err(StoreError::Unavailable.into())
    );
    assert_eq!(read(&other, &rejected), rejected);
    assert_eq!(pass(&other, 302), before);
    let ok = store.create(role(15200, 302)).unwrap();
    let visit = apply(&other, &ok, 0, 7000, VISIT).unwrap();
    let no_write = apply(&store, &rejected, 1, 7000, VISIT).unwrap();
    assert!(!no_write.receipt().changed);
    assert_eq!(no_write.receipt().character, rejected);
    assert_eq!(no_write.receipt().pass, visit.receipt().pass);

    let missing = store.create(role(15300, 303)).unwrap();
    assert_eq!(
        apply(&store, &missing, 0, 7000, VISIT),
        Err(StoreError::NotFound.into())
    );
    assert_eq!(
        other.load_battle_pass(owner(303)),
        Err(StoreError::NotFound)
    );
    assert_eq!(read(&other, &missing), missing);
    let max = store.create(role(15400, 304)).unwrap();
    let exhausted = pass(&other, 304);
    assert_eq!(exhausted.revision, u64::MAX);
    assert!(
        !apply(&store, &max, u64::MAX, 7000, VISIT)
            .unwrap()
            .receipt()
            .changed
    );
    assert_eq!(
        apply(&store, &max, u64::MAX, 7000, CLAIM),
        Err(StoreError::RevisionOverflow.into())
    );
    assert_eq!(pass(&other, 304), exhausted);
    assert_eq!(read(&other, &max), max);
    for who in [305, 306, 307] {
        let row = store.create(role(15000 + who, who)).unwrap();
        assert_eq!(
            store.load_battle_pass(owner(who)),
            Err(StoreError::Unavailable)
        );
        assert_eq!(
            apply(&store, &row, 0, 7000, VISIT),
            Err(StoreError::Unavailable.into())
        );
        assert_eq!(read(&other, &row), row);
    }

    let row = store.create(role(15800, 308)).unwrap();
    let mut candidate = row.state.clone();
    candidate.credit_gold(5).unwrap();
    let barrier = Barrier::new(2);
    let (service_result, save_result) = std::thread::scope(|s| {
        let x = s.spawn(|| {
            barrier.wait();
            apply(&store, &row, 0, 7000, VISIT)
        });
        let y = s.spawn(|| {
            barrier.wait();
            other.save(row.revision, candidate)
        });
        (x.join().unwrap(), y.join().unwrap())
    });
    let actual = read(&other, &row);
    let account = pass(&other, 308);
    assert_eq!(actual.revision, 1);
    match (service_result, save_result) {
        (Ok(r), Err(StoreError::RevisionConflict)) => {
            assert_eq!(r.receipt().character, actual);
            assert_eq!(r.receipt().pass, account);
            assert_eq!(actual.state, row.state);
            assert_eq!(account.revision, 1);
        }
        (Err(E::Store(StoreError::RevisionConflict)), Ok(r)) => {
            assert_eq!(r, actual);
            assert_eq!(actual.state.gold(), 12350);
            assert_eq!(account.revision, 0);
        }
        other => panic!("unexpected concurrent result {other:?}"),
    }
    println!("MYSQL84_V4_BATTLE_PASS_PASS");
}

#[test]
#[ignore = "requires actual stop/start same ninth v4 data directory"]
fn mysql84_v4_battle_pass_restart_persistence() {
    let rules = InventoryRules::new(8, []).unwrap();
    let quests = QuestCatalog::new([]).unwrap();
    let store = MysqlCharacterRepository::open(config(4, 1, marker()), &rules, &quests).unwrap();
    let first = pass(&store, 300);
    assert_eq!(first.revision, 3);
    assert_eq!(first.state.day(), Some(7001));
    assert_eq!(first.state.experience(), 200);
    assert!(!visited(&first));
    let a = store.load(owner(300), id(15000)).unwrap();
    assert_eq!(
        a,
        VersionedCharacter {
            state: role(15000, 300),
            revision: 2
        }
    );
    assert_eq!(
        store.load(owner(300), id(15001)).unwrap(),
        VersionedCharacter {
            state: role(15001, 300),
            revision: 1
        }
    );
    assert_eq!(
        apply(&store, &a, 3, 7000, VISIT),
        Err(BattlePassError::FuturePeriod.into())
    );
    assert_eq!(pass(&store, 300), first);
    let reread = apply(&store, &a, 3, 7001, Op::Refresh).unwrap();
    assert!(!reread.receipt().changed);
    let projected = reread
        .plan_ordinary_projection(
            owner(300),
            key(&a),
            BattlePassVersion {
                owner: owner(300),
                revision: 3,
            },
        )
        .unwrap();
    assert_eq!(&projected.status().encode()[8..12], &200_u32.to_le_bytes());
    assert_eq!(
        &projected.missions().encode()[12..24],
        &[2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
    );
    assert_eq!(pass(&store, 300), first);
    assert_eq!(store.load(owner(300), id(15000)).unwrap(), a);

    let raced = pass(&store, 301);
    assert_eq!(raced.revision, 1);
    assert!(visited(&raced));
    let a = store.load(owner(301), id(15100)).unwrap();
    let b = store.load(owner(301), id(15101)).unwrap();
    assert_eq!(a.revision + b.revision, 1);
    assert_eq!(a.state, role(15100, 301));
    assert_eq!(b.state, role(15101, 301));

    let persisted = pass(&store, 302);
    assert_eq!(persisted.revision, 1);
    assert!(visited(&persisted));
    assert_eq!(
        store.load(owner(302), id(15900)).unwrap(),
        VersionedCharacter {
            state: role(15900, 302),
            revision: 0
        }
    );
    assert_eq!(
        store.load(owner(302), id(15200)).unwrap(),
        VersionedCharacter {
            state: role(15200, 302),
            revision: 1
        }
    );
    assert_eq!(
        store.load_battle_pass(owner(303)),
        Err(StoreError::NotFound)
    );
    assert_eq!(pass(&store, 304).revision, u64::MAX);
    for who in [305, 306, 307] {
        assert_eq!(
            store.load_battle_pass(owner(who)),
            Err(StoreError::Unavailable)
        );
        assert_eq!(
            store.load(owner(who), id(15000 + who)).unwrap(),
            VersionedCharacter {
                state: role(15000 + who, who),
                revision: 0
            }
        );
    }
    let raced_role = store.load(owner(308), id(15800)).unwrap();
    let raced_pass = pass(&store, 308);
    assert_eq!(raced_role.revision, 1);
    assert!(
        (raced_pass.revision == 1 && raced_role.state.gold() == 12345)
            || (raced_pass.revision == 0 && raced_role.state.gold() == 12350)
    );
    assert_eq!(pass(&store, 309).revision, 0);
    println!("MYSQL84_V4_BATTLE_PASS_RESTART_PASS");
}
