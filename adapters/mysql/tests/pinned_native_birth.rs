//! Actual independent schema v6 pinned-profile birth fixture. No legacy or real account data.
#![cfg(unix)]
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, NativeRosterError,
    native_encoded_name::{
        NativeEncodedNameError, NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID,
        VerifiedNativeNameProfile,
    },
    native_pinned_birth_candidate::NativePinnedBirthCandidateError,
    native_pinned_roster::{NativePinnedRosterError, NativePinnedRosterRequest},
};
use dof100_mysql_adapter::{
    native_birth::{
        MysqlNativeBirthError, MysqlNativeBirthRepository, SyntheticMysqlNativeBirthConfig,
    },
    pinned_native_birth::{
        MysqlPinnedNativeBirthError as E, MysqlPinnedNativeBirthRepository,
        SyntheticMysqlPinnedNativeBirthConfig,
    },
};
use std::{
    num::NonZeroU64,
    path::PathBuf,
    sync::{Arc, Barrier},
    thread,
};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];
const MIXED_A: &[u8] = &[0xbc, 0xd7, 0x41];
const MIXED_B: &[u8] = &[0xbc, 0xd7, 0x61];
fn nz(value: u64) -> NonZeroU64 {
    NonZeroU64::new(value).unwrap()
}
fn realm() -> NativeRealmKey {
    NativeRealmKey::new(nz(6001))
}
fn owner(value: u64) -> AccountId {
    AccountId::new(value).unwrap()
}
fn role(value: u64) -> CharacterId {
    CharacterId::new(value).unwrap()
}
fn name(raw: &[u8]) -> NativeEncodedRoleName {
    NativeEncodedRoleName::new(VerifiedNativeNameProfile::require(PROFILE).unwrap(), raw).unwrap()
}
fn credentials() -> (PathBuf, String, [u8; 16]) {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("explicit disposable pinned marker");
    assert_eq!(hex.len(), 32);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()));
    let mut marker = [0; 16];
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    (
        PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("isolated password"),
        marker,
    )
}
fn config(
    realm: NativeRealmKey,
    profile: &str,
    wrong: bool,
) -> Result<SyntheticMysqlPinnedNativeBirthConfig, E> {
    let (path, password, mut marker) = credentials();
    if wrong {
        marker[0] ^= 1;
        if marker == [0; 16] {
            marker[0] = 2;
        }
    }
    SyntheticMysqlPinnedNativeBirthConfig::new(&path, password, nz(1), marker, realm, profile)
}
fn store() -> MysqlPinnedNativeBirthRepository {
    MysqlPinnedNativeBirthRepository::open(config(realm(), PROFILE, false).unwrap()).unwrap()
}
fn request(
    store: &MysqlPinnedNativeBirthRepository,
    who: u64,
    raw: &[u8],
    job: u8,
    branch: u8,
) -> NativePinnedRosterRequest {
    let obs = store.observe_account(realm(), PROFILE, owner(who)).unwrap();
    NativePinnedRosterRequest {
        realm: realm(),
        profile_id: PROFILE.to_owned(),
        owner: owner(who),
        expected_world_revision: obs.world_revision,
        expected_account_revision: obs.roster_revision,
        name: name(raw),
        job,
        raw_branch: branch,
    }
}
fn stale_error() -> E {
    E::Candidate(NativePinnedBirthCandidateError::Roster(
        NativePinnedRosterError::Roster(NativeRosterError::StaleVersion),
    ))
}
fn name_taken() -> E {
    E::Candidate(NativePinnedBirthCandidateError::Roster(
        NativePinnedRosterError::Roster(NativeRosterError::NameTaken),
    ))
}

#[test]
#[ignore = "requires fresh explicit isolated schema v6 pinned birth fixture"]
fn mysql_pinned_native_birth_contract() {
    assert!(matches!(
        config(realm(), "unverified", false),
        Err(E::Profile(NativeEncodedNameError::UnsupportedProfile))
    ));
    assert!(matches!(
        MysqlPinnedNativeBirthRepository::open(config(realm(), PROFILE, true).unwrap()),
        Err(E::Unavailable)
    ));
    // Admin-seeded malformed profile realm must fail even with the correct
    // socket credentials and schema marker. No writable ASCII mode here.
    assert!(matches!(
        MysqlPinnedNativeBirthRepository::open(
            config(NativeRealmKey::new(nz(6002)), PROFILE, false).unwrap()
        ),
        Err(E::ProfileMismatch)
    ));
    let (path, password, marker) = credentials();
    // The separate fixed ASCII-schema repository cannot open the pinned-only database.
    assert!(matches!(
        MysqlNativeBirthRepository::open(
            SyntheticMysqlNativeBirthConfig::new(&path, password, nz(1), marker, realm()).unwrap()
        ),
        Err(MysqlNativeBirthError::Unavailable)
    ));

    let store = store();
    assert_eq!(
        store.observe_account(realm(), "unverified", owner(1)),
        Err(E::ProfileMismatch)
    );
    let mut invalid = request(&store, 1, b"WrongProfile", 0, 0);
    invalid.profile_id = "unverified".to_owned();
    assert_eq!(
        store.plan_birth(owner(1), &invalid, NOW),
        Err(E::ProfileMismatch)
    );
    for (n, who, cera, raw, job, branch) in [
        (100, 1, 0, CJK, 0, 1),
        (101, 2, i32::MAX, NON_BMP, 11, 4),
        (102, 3, 1500, b"AbC".as_slice(), 9, 1),
        (103, 1, 0, b"Next".as_slice(), 10, 1),
    ] {
        let before = store.observe_account(realm(), PROFILE, owner(who)).unwrap();
        let req = request(&store, who, raw, job, branch);
        let candidate = store.plan_birth(owner(who), &req, NOW).unwrap();
        let receipt = store
            .commit_birth(owner(who), &candidate, before.wallet)
            .unwrap();
        let identity = receipt.role.identity();
        assert_eq!(identity.id, role(n));
        assert_eq!(identity, candidate.allocation().member());
        assert_eq!(identity.name, name(raw));
        assert_eq!(receipt.role.name_profile().id(), PROFILE);
        assert_eq!(receipt.role.profile(), candidate.profile());
        assert_eq!(receipt.role.items(), candidate.items());
        assert_eq!(receipt.role.revision(), 0);
        assert!(receipt.role.raw_accepted_quests().is_empty());
        assert!(receipt.role.raw_completed_quests().is_empty());
        assert_eq!(receipt.account.wallet, before.wallet);
        let wallet = receipt.account.wallet.unwrap();
        assert_eq!(
            (
                wallet.profile().id(),
                wallet.realm(),
                wallet.owner(),
                wallet.amount()
            ),
            (PROFILE, realm(), owner(who), cera)
        );
        assert_eq!(
            (
                receipt.account.world_revision,
                receipt.account.roster_revision
            ),
            (before.world_revision + 1, before.roster_revision + 1)
        );
        assert_eq!(
            receipt.account.roster[usize::from(receipt.roster_index)],
            *identity
        );
        assert_eq!(receipt.next_id, n as u32 + 1);
        assert_eq!(
            store
                .load_role(realm(), PROFILE, owner(who), role(n))
                .unwrap(),
            receipt.role
        );
        assert_eq!(
            store.load_role(
                realm(),
                PROFILE,
                owner(if who == 1 { 2 } else { 1 }),
                role(n)
            ),
            Err(E::RoleNotFound)
        );
        assert_eq!(
            store.commit_birth(owner(who), &candidate, before.wallet),
            Err(stale_error())
        );
    }
    // Exact raw GB18030 and supplementary CJK duplicates are global
    // across owners. ASCII case aliases use pinned ordinal equality.
    for raw in [CJK, NON_BMP, b"aBc".as_slice()] {
        assert_eq!(
            store.plan_birth(owner(5), &request(&store, 5, raw, 0, 0), NOW),
            Err(name_taken())
        );
    }
    let before = store.observe_account(realm(), PROFILE, owner(4)).unwrap();
    let pending = store
        .plan_birth(owner(4), &request(&store, 4, b"Unknown", 0, 0), NOW)
        .unwrap();
    assert_eq!(
        store.commit_birth(owner(4), &pending, before.wallet),
        Err(E::UnknownWallet)
    );
    assert_eq!(
        store.observe_account(realm(), PROFILE, owner(4)).unwrap(),
        before
    );
    assert_eq!(
        store.load_role(realm(), PROFILE, owner(4), role(104)),
        Err(E::RoleNotFound)
    );
    let before = store.observe_account(realm(), PROFILE, owner(1)).unwrap();
    let pending = store
        .plan_birth(owner(1), &request(&store, 1, b"Wallet", 0, 0), NOW)
        .unwrap();
    let other = store
        .observe_account(realm(), PROFILE, owner(2))
        .unwrap()
        .wallet;
    assert_eq!(
        store.commit_birth(owner(1), &pending, other),
        Err(E::WalletMismatch)
    );
    assert_eq!(
        store.observe_account(realm(), PROFILE, owner(1)).unwrap(),
        before
    );
    assert_eq!(
        store.commit_birth(owner(2), &pending, before.wallet),
        Err(E::Candidate(NativePinnedBirthCandidateError::Roster(
            NativePinnedRosterError::Roster(NativeRosterError::WrongOwner)
        )))
    );
    assert_eq!(
        store.load_role(realm(), "unverified", owner(1), role(100)),
        Err(E::ProfileMismatch)
    );

    // Real trigger AFTER INSERT, no partial publication or consumed ID.
    let before = store.observe_account(realm(), PROFILE, owner(5)).unwrap();
    let pending = store
        .plan_birth(owner(5), &request(&store, 5, b"Blocked", 0, 0), NOW)
        .unwrap();
    assert_eq!(pending.allocation().member().id, role(104));
    assert_eq!(
        store.commit_birth(owner(5), &pending, before.wallet),
        Err(E::Unavailable)
    );
    assert_eq!(
        store.observe_account(realm(), PROFILE, owner(5)).unwrap(),
        before
    );
    assert_eq!(
        store.load_role(realm(), PROFILE, owner(5), role(104)),
        Err(E::RoleNotFound)
    );

    // Different raw spellings, the same CJK+Latin ordinal case key.
    assert_ne!(name(MIXED_A), name(MIXED_B));
    assert!(name(MIXED_A).ordinal_ignore_case_eq(&name(MIXED_B)));
    let barrier = Arc::new(Barrier::new(2));
    let mut handles = Vec::new();
    for (who, raw) in [(1, MIXED_A), (2, MIXED_B)] {
        let separate =
            MysqlPinnedNativeBirthRepository::open(config(realm(), PROFILE, false).unwrap())
                .unwrap();
        let obs = separate
            .observe_account(realm(), PROFILE, owner(who))
            .unwrap();
        let pending = separate
            .plan_birth(owner(who), &request(&separate, who, raw, 0, 0), NOW)
            .unwrap();
        assert_eq!(pending.allocation().member().id, role(104));
        let barrier = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            barrier.wait();
            separate.commit_birth(owner(who), &pending, obs.wallet)
        }));
    }
    let outcomes: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(outcomes.iter().filter(|q| q.is_ok()).count(), 1);
    let winner = outcomes.iter().find_map(|r| r.as_ref().ok()).unwrap();
    assert_eq!(winner.role.identity().id, role(104));
    assert_eq!(
        outcomes.iter().find(|q| q.is_err()).unwrap(),
        &Err(stale_error())
    );
    for raw in [MIXED_A, MIXED_B] {
        assert_eq!(
            store.plan_birth(owner(3), &request(&store, 3, raw, 0, 0), NOW),
            Err(name_taken())
        );
    }
    let before = store.observe_account(realm(), PROFILE, owner(3)).unwrap();
    let next = store
        .plan_birth(owner(3), &request(&store, 3, b"AfterRace", 1, 0), NOW)
        .unwrap();
    assert_eq!(
        store
            .commit_birth(owner(3), &next, before.wallet)
            .unwrap()
            .role
            .identity()
            .id,
        role(105)
    );
    println!("MYSQL84_V6_PINNED_NATIVE_BIRTH_CONTRACT_PASS");
}

#[test]
#[ignore = "requires same fresh schema v6 pinned fixture after actual mysqld restart"]
fn mysql_pinned_native_birth_restart() {
    let store = store();
    for (who, id, raw, job, branch) in [
        (1, 100, CJK, 0, 1),
        (2, 101, NON_BMP, 11, 4),
        (3, 102, b"AbC".as_slice(), 9, 0),
        (1, 103, b"Next".as_slice(), 10, 0),
        (3, 105, b"AfterRace".as_slice(), 1, 0),
    ] {
        let row = store
            .load_role(realm(), PROFILE, owner(who), role(id))
            .unwrap();
        assert_eq!(row.identity().name, name(raw));
        assert_eq!(row.name_profile().id(), PROFILE);
        assert_eq!(
            (
                row.profile().career().job(),
                row.profile().career().branch()
            ),
            (job, branch)
        );
        assert_eq!(row.profile().created_utc_seconds(), NOW);
        assert_eq!(row.profile().progression().total_exp(), 0);
        assert_eq!(row.items().instances().len(), 6);
        assert_eq!(row.items().next_instance().get(), 7);
        assert_eq!(row.revision(), 0);
        assert!(row.raw_accepted_quests().is_empty());
        assert!(row.raw_completed_quests().is_empty());
    }
    let one = store.observe_account(realm(), PROFILE, owner(1)).unwrap();
    let two = store.observe_account(realm(), PROFILE, owner(2)).unwrap();
    let three = store.observe_account(realm(), PROFILE, owner(3)).unwrap();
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
        (0, i32::MAX, 1500)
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
        .filter(|m| m.name.ordinal_ignore_case_eq(&name(MIXED_A)))
        .collect::<Vec<_>>();
    assert_eq!(race.len(), 1);
    assert_eq!(race[0].id, role(104));
    let actual = store
        .load_role(realm(), PROFILE, race[0].owner, role(104))
        .unwrap();
    assert_eq!(actual.identity(), race[0]);
    assert!([MIXED_A, MIXED_B].contains(&actual.identity().name.raw()));
    assert_eq!(
        store.load_role(realm(), PROFILE, owner(5), role(104)),
        Err(E::RoleNotFound)
    );
    assert_eq!(
        store.load_role(realm(), PROFILE, owner(2), role(100)),
        Err(E::RoleNotFound)
    );
    let proposal = store
        .plan_birth(owner(1), &request(&store, 1, b"Fresh", 0, 0), NOW)
        .unwrap();
    assert_eq!(proposal.allocation().member().id, role(106));
    println!("MYSQL84_V6_PINNED_NATIVE_BIRTH_RESTART_PASS");
}
