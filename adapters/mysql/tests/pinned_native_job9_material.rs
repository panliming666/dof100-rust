//! Actual isolated fresh schema15 account material authority and C5/reopen.
#![cfg(unix)]
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    native_shared_materials::{SharedMaterialKind, SharedMaterialScope},
};
use dof100_mysql_adapter::pinned_native_skill::{
    MysqlPinnedJob9CreationOutcome as C5, MysqlPinnedJob9QuestRepository as Repo,
    MysqlPinnedSkillError as E, SyntheticMysqlPinnedMaterialConfig,
};
use dof100_server::HostContentStageConfig;
use std::{ffi::OsStr, num::NonZeroU64, path::PathBuf};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;

fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn realm() -> NativeRealmKey {
    NativeRealmKey::new(nz(15001))
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn config(
    stage: Option<&str>,
    wrong_marker: bool,
) -> Result<SyntheticMysqlPinnedMaterialConfig, E> {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("schema15 disposable marker");
    let mut marker = [0; 16];
    assert_eq!(hex.len(), 32);
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    if wrong_marker {
        marker[0] ^= 1;
        if marker == [0; 16] {
            marker[1] = 1;
        }
    }
    SyntheticMysqlPinnedMaterialConfig::new(
        &PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("isolated password"),
        nz(1),
        marker,
        realm(),
        PROFILE,
        HostContentStageConfig::parse(stage.map(OsStr::new)).unwrap(),
    )
}
fn open() -> Repo {
    Repo::open_materials(config(None, false).unwrap()).unwrap()
}
fn body(name: &[u8]) -> Vec<u8> {
    let mut b = vec![9];
    b.extend((name.len() as u32).to_le_bytes());
    b.extend(name);
    b.extend([0, 0, 255, 0]);
    b.extend(1u32.to_le_bytes());
    b
}
fn create(repo: &Repo, who: AccountId, name: &[u8], expected: CharacterId, slot: u8) {
    let host = repo.observe_trusted_creation_list(who).unwrap();
    let C5::Committed(done) = repo.create(who, &host, &body(name), NOW).unwrap() else {
        panic!("actual C5");
    };
    assert_eq!(done.current().role().identity().id, expected);
    assert_eq!(done.current().role().identity().name.raw(), name);
    assert_eq!(done.current().role().identity().slot, slot);
    assert_eq!(done.current().role().revision(), 0);
}

#[test]
#[ignore = "requires isolated schema15 original account material fixture"]
fn mysql_pinned_job9_material_contract() {
    assert_eq!(
        config(Some("86"), false).err(),
        Some(E::StageUnsupportedScope)
    );
    assert!(Repo::open_materials(config(None, true).unwrap()).is_err());
    let repo = open();
    let genesis = repo.observe_shared_document().unwrap();
    repo.commit_shared_genesis(&genesis).unwrap();

    let a = owner(1);
    let b = owner(5);
    let pool = repo.observe_account_materials(a).unwrap();
    let outsider = repo.observe_account_materials(b).unwrap();
    for (who, value) in [(a, &pool), (b, &outsider)] {
        assert_eq!(
            value.scope(),
            SharedMaterialScope {
                realm: realm(),
                owner: who,
                revision: 0,
            }
        );
        assert_eq!(
            value.rows().map(|row| (row.item, row.quantity)),
            SharedMaterialKind::ALL.map(|kind| (kind.item(), 0))
        );
        assert!(repo.observe_account(who).unwrap().roster.is_empty());
    }
    assert_ne!(pool.scope(), outsider.scope());
    assert_eq!(
        repo.observe_account_materials(owner(9)),
        Err(E::UnknownAccount)
    );

    let wallet_a = repo.observe_account(a).unwrap().wallet.unwrap();
    let wallet_b = repo.observe_account(b).unwrap().wallet.unwrap();
    assert_eq!((wallet_a.amount(), wallet_a.revision()), (0, 7));
    assert_eq!((wallet_b.amount(), wallet_b.revision()), (i32::MAX, 10));
    create(&repo, a, b"First", id(100), 0);
    create(&repo, b, b"Other", id(101), 0);
    create(&repo, a, b"Second", id(102), 1);
    let account_a = repo.observe_account(a).unwrap();
    let account_b = repo.observe_account(b).unwrap();
    assert_eq!(account_a.roster.len(), 2);
    assert_eq!(account_b.roster.len(), 1);
    assert_eq!(account_a.wallet, Some(wallet_a));
    assert_eq!(account_b.wallet, Some(wallet_b));
    let first = repo.load_role(a, id(100)).unwrap();
    let second = repo.load_role(a, id(102)).unwrap();
    let other = repo.load_role(b, id(101)).unwrap();
    for (who, role_id, expected) in [
        (a, id(100), &pool),
        (a, id(102), &pool),
        (b, id(101), &outsider),
    ] {
        let row = repo.observe_role_materials(who, role_id).unwrap();
        assert_eq!(row.role(), role_id);
        assert_eq!(row.role_revision(), 0);
        assert_eq!(row.balances(), expected);
        assert_eq!(repo.observe_account_materials(who).unwrap(), *expected);
    }
    assert_eq!(
        repo.observe_role_materials(a, id(101)),
        Err(E::RoleNotFound)
    );
    assert_eq!(
        repo.observe_role_materials(b, id(100)),
        Err(E::RoleNotFound)
    );
    assert_eq!(
        repo.observe_role_materials(a, id(999)),
        Err(E::RoleNotFound)
    );
    assert_eq!(
        repo.observe_role_materials(owner(9), id(100)),
        Err(E::UnknownAccount)
    );
    assert_eq!(repo.observe_account(a).unwrap(), account_a);
    assert_eq!(repo.observe_account(b).unwrap(), account_b);
    assert_eq!(repo.load_role(a, id(100)).unwrap(), first);
    assert_eq!(repo.load_role(a, id(102)).unwrap(), second);
    assert_eq!(repo.load_role(b, id(101)).unwrap(), other);
    drop(repo);

    let restarted = open();
    assert_eq!(restarted.observe_account_materials(a).unwrap(), pool);
    assert_eq!(restarted.observe_account_materials(b).unwrap(), outsider);
    assert_eq!(
        restarted
            .observe_role_materials(a, id(100))
            .unwrap()
            .balances(),
        &pool
    );
    assert_eq!(
        restarted
            .observe_role_materials(a, id(102))
            .unwrap()
            .balances(),
        &pool
    );
    assert_eq!(restarted.observe_account(a).unwrap(), account_a);
    assert_eq!(restarted.observe_account(b).unwrap(), account_b);
    assert_eq!(restarted.load_role(a, id(100)).unwrap(), first);
    assert_eq!(restarted.load_role(a, id(102)).unwrap(), second);
    assert_eq!(restarted.load_role(b, id(101)).unwrap(), other);
    println!(
        "MATERIAL15_ACCOUNT_AUTHORITY: 2 accounts, 3 actual C5 roles, complete 12-slot same-account scopes, restart unchanged"
    );
}

// Runner must stop and restart the same disposable mysqld/data directory
// after the contract test, and invoke only this exact test in a new process.
#[test]
#[ignore = "requires completed schema15 fixture and restarted isolated mysqld"]
fn mysql_pinned_job9_material_restart() {
    let repo = open();
    let a = owner(1);
    let b = owner(5);
    for (who, roster_revision, cera, wallet_revision, size) in
        [(a, 12, 0, 7, 2), (b, 51, i32::MAX, 10, 1)]
    {
        let account = repo.observe_account(who).unwrap();
        assert_eq!(account.world_revision, 103);
        assert_eq!(account.roster_revision, roster_revision);
        assert_eq!(account.roster.len(), size);
        let wallet = account.wallet.unwrap();
        assert_eq!(
            (wallet.amount(), wallet.revision()),
            (cera, wallet_revision)
        );
        let materials = repo.observe_account_materials(who).unwrap();
        assert_eq!(
            materials.scope(),
            SharedMaterialScope {
                realm: realm(),
                owner: who,
                revision: 0,
            }
        );
        assert_eq!(
            materials.rows().map(|row| (row.item, row.quantity)),
            SharedMaterialKind::ALL.map(|kind| (kind.item(), 0))
        );
        assert_eq!(repo.observe_account(who).unwrap(), account);
    }
    for (who, role_id, raw, slot) in [
        (a, id(100), &b"First"[..], 0),
        (a, id(102), &b"Second"[..], 1),
        (b, id(101), &b"Other"[..], 0),
    ] {
        let role = repo.load_role(who, role_id).unwrap();
        assert_eq!(role.identity().id, role_id);
        assert_eq!(role.identity().name.raw(), raw);
        assert_eq!(role.identity().slot, slot);
        assert_eq!(role.revision(), 0);
        assert_eq!(role.live_progression().level(), 1);
        assert_eq!(role.live_progression().total_exp(), 0);
        assert_eq!(role.live_gold(), 0);
        assert!(role.raw_accepted_quests().is_empty());
        assert!(role.raw_completed_quests().is_empty());
        assert_eq!(role.live_starter().instances().len(), 6);
        let materials = repo.observe_role_materials(who, role_id).unwrap();
        assert_eq!(materials.role_revision(), role.revision());
        assert_eq!(
            materials.balances(),
            &repo.observe_account_materials(who).unwrap()
        );
        assert_eq!(repo.load_role(who, role_id).unwrap(), role);
    }
    assert_eq!(
        repo.observe_role_materials(a, id(101)),
        Err(E::RoleNotFound)
    );
    println!("MYSQL84_V15_PINNED_ACCOUNT_MATERIAL_RESTART_PASS");
}
