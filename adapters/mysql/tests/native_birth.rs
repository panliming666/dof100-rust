//! Fresh independent schema v5 socket fixture. Real MySQL, no C# or actual account.
#![cfg(unix)]
use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeRealmKey, NativeRosterError,
    NativeRosterRequest, native_birth_candidate::NativeBirthCandidateError,
};
use dof100_mysql_adapter::native_birth::{
    MysqlNativeBirthError as E, MysqlNativeBirthRepository, SyntheticMysqlNativeBirthConfig,
};
use std::{
    num::NonZeroU64,
    path::PathBuf,
    sync::{Arc, Barrier},
    thread,
};

const NOW: i64 = 1766613600;
fn realm() -> NativeRealmKey {
    NativeRealmKey::new(NonZeroU64::new(1).unwrap())
}
fn owner(id: u64) -> AccountId {
    AccountId::new(id).unwrap()
}
fn role(id: u64) -> CharacterId {
    CharacterId::new(id).unwrap()
}

fn config_with_wrong_marker(wrong: bool) -> SyntheticMysqlNativeBirthConfig {
    let hex =
        std::env::var("DOF100_MYSQL_TEST_MARKER").expect("explicit disposable native birth marker");
    assert_eq!(hex.len(), 32);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()));
    let mut marker = [0; 16];
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    if wrong {
        marker[0] ^= 1;
        if marker == [0; 16] {
            marker[0] = 2;
        }
    }
    SyntheticMysqlNativeBirthConfig::new(
        &PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("disposable password"),
        NonZeroU64::new(1).unwrap(),
        marker,
        realm(),
    )
    .unwrap()
}
fn config() -> SyntheticMysqlNativeBirthConfig {
    config_with_wrong_marker(false)
}
fn store() -> MysqlNativeBirthRepository {
    MysqlNativeBirthRepository::open(config()).unwrap()
}
fn request(
    store: &MysqlNativeBirthRepository,
    who: u64,
    name: &[u8],
    job: u8,
    branch: u8,
) -> NativeRosterRequest {
    let current = store.observe_account(realm(), owner(who)).unwrap();
    NativeRosterRequest {
        realm: realm(),
        owner: owner(who),
        expected_world_revision: current.world_revision,
        expected_account_revision: current.roster_revision,
        name: NativeAsciiRoleName::new(name).unwrap(),
        job,
        raw_branch: branch,
    }
}

#[test]
#[ignore = "requires fresh isolated authorized native birth schema v5 socket"]
fn mysql_native_birth_contract() {
    assert!(matches!(
        MysqlNativeBirthRepository::open(config_with_wrong_marker(true)),
        Err(E::Unavailable)
    ));
    let store = store();
    for (n, who, amount, job, raw_branch) in [
        (100, 1, 0, 0, 1),
        (101, 2, 1500, 11, 4),
        (102, 3, i32::MAX, 9, 1),
        (103, 1, 0, 10, 1),
    ] {
        let name = format!("Birth{n}");
        let before = store.observe_account(realm(), owner(who)).unwrap();
        let req = request(&store, who, name.as_bytes(), job, raw_branch);
        let candidate = store.plan_birth(owner(who), &req, NOW).unwrap();
        assert_eq!(store.observe_account(realm(), owner(who)).unwrap(), before);
        let receipt = store
            .commit_birth(owner(who), &candidate, before.wallet)
            .unwrap();
        assert_eq!(receipt.role.identity().id, role(n));
        assert_eq!(receipt.role.identity(), candidate.allocation().member());
        assert_eq!(receipt.role.profile(), candidate.profile());
        assert_eq!(receipt.role.items(), candidate.items());
        assert_eq!(receipt.role.revision(), 0);
        assert!(receipt.role.raw_accepted_quests().is_empty());
        assert!(receipt.role.raw_completed_quests().is_empty());
        assert_eq!(receipt.account.wallet, before.wallet);
        assert_eq!(receipt.account.wallet.unwrap().amount(), amount);
        assert_eq!(receipt.account.world_revision, before.world_revision + 1);
        assert_eq!(receipt.account.roster_revision, before.roster_revision + 1);
        assert_eq!(receipt.next_id, n as u32 + 1);
        assert_eq!(
            receipt.account.roster[usize::from(receipt.roster_index)],
            *receipt.role.identity()
        );
        assert_eq!(
            store.load_role(realm(), owner(who), role(n)).unwrap(),
            receipt.role
        );
        assert_eq!(
            store.load_role(realm(), owner(if who == 1 { 2 } else { 1 }), role(n)),
            Err(E::RoleNotFound)
        );
        assert_eq!(
            store.commit_birth(owner(who), &candidate, before.wallet),
            Err(E::Candidate(NativeBirthCandidateError::Roster(
                NativeRosterError::StaleVersion
            )))
        );
    }
    let before = store.observe_account(realm(), owner(4)).unwrap();
    let req = request(&store, 4, b"Unknown", 0, 0);
    let pending = store.plan_birth(owner(4), &req, NOW).unwrap();
    assert_eq!(
        store.commit_birth(owner(4), &pending, before.wallet),
        Err(E::UnknownWallet)
    );
    assert_eq!(store.observe_account(realm(), owner(4)).unwrap(), before);
    assert_eq!(
        store.load_role(realm(), owner(4), role(104)),
        Err(E::RoleNotFound)
    );

    let before = store.observe_account(realm(), owner(1)).unwrap();
    let req = request(&store, 1, b"Wallet", 0, 0);
    let pending = store.plan_birth(owner(1), &req, NOW).unwrap();
    let other = store.observe_account(realm(), owner(2)).unwrap().wallet;
    assert_eq!(
        store.commit_birth(owner(1), &pending, other),
        Err(E::WalletMismatch)
    );
    assert_eq!(store.observe_account(realm(), owner(1)).unwrap(), before);
    assert_eq!(
        store.commit_birth(owner(2), &pending, before.wallet),
        Err(E::Candidate(NativeBirthCandidateError::Roster(
            NativeRosterError::WrongOwner
        )))
    );
    let duplicate = request(&store, 2, b"bIRTH100", 0, 0);
    assert_eq!(
        store.plan_birth(owner(2), &duplicate, NOW),
        Err(E::Candidate(NativeBirthCandidateError::Roster(
            NativeRosterError::NameTaken
        )))
    );

    // Real trigger rejects account update AFTER role INSERT. Confirm rollback.
    let before = store.observe_account(realm(), owner(5)).unwrap();
    let req = request(&store, 5, b"Blocked", 0, 0);
    let pending = store.plan_birth(owner(5), &req, NOW).unwrap();
    assert_eq!(pending.allocation().member().id, role(104));
    assert_eq!(
        store.commit_birth(owner(5), &pending, before.wallet),
        Err(E::Unavailable)
    );
    assert_eq!(store.observe_account(realm(), owner(5)).unwrap(), before);
    assert_eq!(
        store.load_role(realm(), owner(5), role(104)),
        Err(E::RoleNotFound)
    );

    // Independent actual connections race for a realm-wide case-insensitive key.
    let barrier = Arc::new(Barrier::new(2));
    let mut handles = Vec::new();
    for (who, raw) in [(1, b"Race".as_slice()), (2, b"rACE".as_slice())] {
        let thread_store = MysqlNativeBirthRepository::open(config()).unwrap();
        let obs = thread_store.observe_account(realm(), owner(who)).unwrap();
        let req = request(&thread_store, who, raw, 0, 0);
        let candidate = thread_store.plan_birth(owner(who), &req, NOW).unwrap();
        assert_eq!(candidate.allocation().member().id, role(104));
        let barrier = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            barrier.wait();
            thread_store.commit_birth(owner(who), &candidate, obs.wallet)
        }));
    }
    let outcomes: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    let winner = outcomes.iter().find_map(|r| r.as_ref().ok()).unwrap();
    assert_eq!(winner.role.identity().id, role(104));
    assert_eq!(
        outcomes.iter().find(|r| r.is_err()).unwrap(),
        &Err(E::Candidate(NativeBirthCandidateError::Roster(
            NativeRosterError::StaleVersion
        )))
    );
    let next = request(&store, 3, b"AfterRace", 1, 0);
    let obs = store.observe_account(realm(), owner(3)).unwrap();
    let candidate = store.plan_birth(owner(3), &next, NOW).unwrap();
    assert_eq!(
        store
            .commit_birth(owner(3), &candidate, obs.wallet)
            .unwrap()
            .role
            .identity()
            .id,
        role(105)
    );
    println!("MYSQL84_V5_NATIVE_BIRTH_CONTRACT_PASS");
}

#[test]
#[ignore = "requires same synthetic native birth fixture after actual server restart"]
fn mysql_native_birth_restart() {
    let store = store();
    for (who, id, name, job, branch) in [
        (1, 100, "Birth100", 0, 1),
        (2, 101, "Birth101", 11, 4),
        (3, 102, "Birth102", 9, 0),
        (1, 103, "Birth103", 10, 0),
        (3, 105, "AfterRace", 1, 0),
    ] {
        let row = store.load_role(realm(), owner(who), role(id)).unwrap();
        assert_eq!(row.identity().name.raw(), name);
        assert_eq!(
            (
                row.profile().career().job(),
                row.profile().career().branch()
            ),
            (job, branch)
        );
        assert_eq!(row.profile().created_utc_seconds(), NOW);
        assert_eq!(row.profile().progression().total_exp(), 0);
        assert_eq!(row.items().next_instance().get(), 7);
        assert_eq!(row.items().instances().len(), 6);
        assert!(row.raw_accepted_quests().is_empty());
        assert!(row.raw_completed_quests().is_empty());
        assert_eq!(row.revision(), 0);
    }
    let one = store.observe_account(realm(), owner(1)).unwrap();
    let two = store.observe_account(realm(), owner(2)).unwrap();
    let three = store.observe_account(realm(), owner(3)).unwrap();
    assert_eq!(
        (one.world_revision, two.world_revision, three.world_revision),
        (14, 14, 14)
    );
    assert_eq!(
        (
            one.wallet.unwrap().amount(),
            two.wallet.unwrap().amount(),
            three.wallet.unwrap().amount()
        ),
        (0, 1500, i32::MAX)
    );
    assert_eq!(
        (
            one.wallet.unwrap().revision(),
            two.wallet.unwrap().revision(),
            three.wallet.unwrap().revision()
        ),
        (7, 8, 9)
    );
    let race = one
        .roster
        .iter()
        .chain(&two.roster)
        .filter(|m| m.name.comparison_key() == "RACE")
        .collect::<Vec<_>>();
    assert_eq!(race.len(), 1);
    assert_eq!(race[0].id, role(104));
    assert_eq!(
        store.load_role(realm(), owner(5), role(104)),
        Err(E::RoleNotFound)
    );
    assert_eq!(
        store.load_role(realm(), owner(2), role(100)),
        Err(E::RoleNotFound)
    );
    let next = request(&store, 1, b"Next", 0, 0);
    assert_eq!(
        store
            .plan_birth(owner(1), &next, NOW)
            .unwrap()
            .allocation()
            .member()
            .id,
        role(106)
    );
    println!("MYSQL84_V5_NATIVE_BIRTH_RESTART_PASS");
}
