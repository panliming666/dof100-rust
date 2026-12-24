//! Real independent schema v7 pinned live starter transaction fixture.
#![cfg(unix)]
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_birth_item_ledger::BirthEquipmentPosition as Position,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_pinned_roster::NativePinnedRosterRequest,
    native_starter_move::{StarterMoveError, StarterMoveRequest, StarterMoveTarget},
};
use dof100_mysql_adapter::pinned_native_live::{
    MysqlPinnedLiveError as E, MysqlPinnedLiveRepository, SyntheticMysqlPinnedLiveConfig,
};
use dof100_storage::native_pinned_live_codec::{
    NativePinnedLiveSelection, NativePinnedLiveTransitionError as T,
    ValidatedNativePinnedLivePayload,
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
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn realm() -> NativeRealmKey {
    NativeRealmKey::new(nz(7001))
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn config(realm: NativeRealmKey, wrong_marker: bool) -> SyntheticMysqlPinnedLiveConfig {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("disposable schema7 marker");
    assert_eq!(hex.len(), 32);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()));
    let mut marker = [0; 16];
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    if wrong_marker {
        marker[0] ^= 1;
        if marker == [0; 16] {
            marker[0] = 2;
        }
    }
    SyntheticMysqlPinnedLiveConfig::new(
        &PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("isolated password"),
        nz(1),
        marker,
        realm,
        PROFILE,
    )
    .unwrap()
}
fn store() -> MysqlPinnedLiveRepository {
    MysqlPinnedLiveRepository::open(config(realm(), false)).unwrap()
}
fn birth_request(
    store: &MysqlPinnedLiveRepository,
    who: u64,
    raw: &[u8],
    job: u8,
    branch: u8,
) -> NativePinnedRosterRequest {
    let before = store.observe_account(realm(), PROFILE, owner(who)).unwrap();
    NativePinnedRosterRequest {
        realm: realm(),
        profile_id: PROFILE.into(),
        owner: owner(who),
        expected_world_revision: before.world_revision,
        expected_account_revision: before.roster_revision,
        name: NativeEncodedRoleName::new(VerifiedNativeNameProfile::require(PROFILE).unwrap(), raw)
            .unwrap(),
        job,
        raw_branch: branch,
    }
}
fn birth(
    store: &MysqlPinnedLiveRepository,
    who: u64,
    raw: &[u8],
    job: u8,
    branch: u8,
) -> ValidatedNativePinnedLivePayload {
    let before = store.observe_account(realm(), PROFILE, owner(who)).unwrap();
    let pending = store
        .plan_birth(
            owner(who),
            &birth_request(store, who, raw, job, branch),
            NOW,
        )
        .unwrap();
    let receipt = store
        .commit_birth(owner(who), &pending, before.wallet)
        .unwrap();
    assert_eq!(receipt.role().birth().profile(), pending.profile());
    assert_eq!(receipt.role().birth().items(), pending.items());
    assert_eq!(receipt.role().revision(), 0);
    assert_eq!(receipt.role().live_starter().scope().revision, 0);
    assert_eq!(receipt.account().wallet, before.wallet);
    assert_eq!(
        receipt.account().roster_revision,
        before.roster_revision + 1
    );
    assert_eq!(receipt.account().world_revision, before.world_revision + 1);
    assert_eq!(
        receipt.account().roster[usize::from(receipt.roster_index())],
        *receipt.role().identity()
    );
    assert_eq!(
        receipt.next_id(),
        receipt.role().identity().id.get() as u32 + 1
    );
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(who), receipt.role().identity().id)
            .unwrap(),
        *receipt.role()
    );
    receipt.role().clone()
}
fn selection(role: &ValidatedNativePinnedLivePayload) -> NativePinnedLiveSelection {
    NativePinnedLiveSelection {
        realm: role.identity().realm,
        owner: role.identity().owner,
        character: role.identity().id,
        expected_role_revision: role.revision(),
    }
}
fn movement(
    role: &ValidatedNativePinnedLivePayload,
    index: usize,
    target: StarterMoveTarget,
) -> StarterMoveRequest {
    let live = role.live_starter();
    let row = live.instances()[index];
    StarterMoveRequest {
        scope: live.scope(),
        local_id: row.local_id,
        item: row.item,
        source: row.position,
        target,
    }
}

#[test]
#[ignore = "requires fresh independent authorized schema7 pinned live fixture"]
fn mysql_pinned_native_live_contract() {
    assert!(matches!(
        MysqlPinnedLiveRepository::open(config(realm(), true)),
        Err(E::Unavailable)
    ));
    assert!(matches!(
        MysqlPinnedLiveRepository::open(config(NativeRealmKey::new(nz(7002)), false)),
        Err(E::ProfileMismatch)
    ));
    let store = store();
    let one = birth(&store, 1, CJK, 0, 1);
    let two = birth(&store, 2, NON_BMP, 11, 4);
    let blocked = birth(&store, 5, b"Blocked", 0, 0);
    assert_eq!(
        (one.identity().id, two.identity().id, blocked.identity().id),
        (id(100), id(101), id(102))
    );
    let one_account = store.observe_account(realm(), PROFILE, owner(1)).unwrap();
    let two_account = store.observe_account(realm(), PROFILE, owner(2)).unwrap();
    let blocked_account = store.observe_account(realm(), PROFILE, owner(5)).unwrap();
    assert_eq!(
        (
            one_account.world_revision,
            one_account.wallet.unwrap().amount(),
            two_account.wallet.unwrap().amount()
        ),
        (11, 0, i32::MAX)
    );
    assert_eq!(
        store.load_role(realm(), PROFILE, owner(2), id(100)),
        Err(E::RoleNotFound)
    );
    assert_eq!(
        store.load_role(realm(), "unknown", owner(1), id(100)),
        Err(E::ProfileMismatch)
    );

    let req = movement(&one, 0, StarterMoveTarget::EmptyBag(3));
    let proposal = store
        .plan_starter_move(owner(1), PROFILE, selection(&one), req)
        .unwrap();
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(1), id(100))
            .unwrap(),
        one
    );
    assert_eq!(
        store.commit_starter_move(owner(2), PROFILE, &proposal),
        Err(E::Transition(T::WrongScope))
    );
    assert_eq!(
        store.commit_starter_move(owner(1), "unknown", &proposal),
        Err(E::ProfileMismatch)
    );
    let mut wrong = req;
    wrong.scope.revision = 1;
    assert_eq!(
        store.plan_starter_move(owner(1), PROFILE, selection(&one), wrong),
        Err(E::Transition(T::Move(StarterMoveError::Stale)))
    );
    let receipt = store
        .commit_starter_move(owner(1), PROFILE, &proposal)
        .unwrap();
    assert_eq!(receipt.previous_role_revision(), 0);
    assert_eq!(receipt.movement().to, Position::Bag(3));
    let moved = receipt.role().clone();
    assert_eq!(&moved, proposal.pending().after());
    assert_eq!(
        (moved.revision(), moved.live_starter().scope().revision),
        (1, 1)
    );
    assert_eq!(moved.birth(), one.birth());
    assert_eq!(receipt.account().wallet, one_account.wallet);
    assert_eq!(receipt.account().roster, one_account.roster);
    assert_eq!(
        receipt.account().roster_revision,
        one_account.roster_revision
    );
    assert_eq!(receipt.account().world_revision, 12);
    assert_eq!(
        store.commit_starter_move(owner(1), PROFILE, &proposal),
        Err(E::StaleRole)
    );
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(1), id(100))
            .unwrap(),
        moved
    );
    let before = store.observe_account(realm(), PROFILE, owner(1)).unwrap();
    assert_eq!(
        store.plan_starter_move(
            owner(1),
            PROFILE,
            selection(&moved),
            movement(&moved, 1, StarterMoveTarget::EmptyBag(3))
        ),
        Err(E::Transition(T::Move(
            StarterMoveError::OccupiedDestination
        )))
    );
    assert_eq!(
        store.observe_account(realm(), PROFILE, owner(1)).unwrap(),
        before
    );
    let ret = store
        .plan_starter_move(
            owner(1),
            PROFILE,
            selection(&moved),
            movement(&moved, 0, StarterMoveTarget::AutoWear),
        )
        .unwrap();
    let receipt = store.commit_starter_move(owner(1), PROFILE, &ret).unwrap();
    let returned = receipt.role().clone();
    assert_eq!(
        (
            returned.revision(),
            returned.live_starter().scope().revision
        ),
        (2, 2)
    );
    assert_eq!(
        returned.live_starter().instances(),
        one.live_starter().instances()
    );
    assert_eq!(returned.birth(), one.birth());
    assert_eq!(receipt.account().world_revision, 13);
    assert_eq!(receipt.account().wallet, one_account.wallet);

    // Actual trigger rejects realm update *after* successful role UPDATE.
    let before = store.observe_account(realm(), PROFILE, owner(5)).unwrap();
    let rejected = store
        .plan_starter_move(
            owner(5),
            PROFILE,
            selection(&blocked),
            movement(&blocked, 0, StarterMoveTarget::AutoBag),
        )
        .unwrap();
    assert_eq!(rejected.pending().after().revision(), 1);
    assert_eq!(
        store.commit_starter_move(owner(5), PROFILE, &rejected),
        Err(E::Unavailable)
    );
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(5), id(102))
            .unwrap(),
        blocked
    );
    assert_eq!(
        store.observe_account(realm(), PROFILE, owner(5)).unwrap(),
        before
    );
    assert_eq!(
        (before.roster_revision, before.wallet),
        (blocked_account.roster_revision, blocked_account.wallet)
    );

    // Both separate actual DB connections see the same role/version. They
    // request different legal destinations for the same item; only one wins.
    let barrier = Arc::new(Barrier::new(2));
    let mut handles = Vec::new();
    for slot in [4, 5] {
        let separate = MysqlPinnedLiveRepository::open(config(realm(), false)).unwrap();
        let current = separate
            .load_role(realm(), PROFILE, owner(2), id(101))
            .unwrap();
        assert_eq!(current, two);
        let proposal = separate
            .plan_starter_move(
                owner(2),
                PROFILE,
                selection(&current),
                movement(&current, 0, StarterMoveTarget::EmptyBag(slot)),
            )
            .unwrap();
        assert_eq!(proposal.account().world_revision, 13);
        let barrier = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            barrier.wait();
            separate.commit_starter_move(owner(2), PROFILE, &proposal)
        }));
    }
    let outcomes: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        outcomes.iter().find(|r| r.is_err()).unwrap(),
        &Err(E::StaleRole)
    );
    let winner = outcomes.iter().find_map(|r| r.as_ref().ok()).unwrap();
    assert_eq!(winner.account().world_revision, 14);
    assert_eq!(winner.account().wallet, two_account.wallet);
    assert_eq!(
        winner.account().roster_revision,
        two_account.roster_revision
    );
    assert_eq!(winner.role().revision(), 1);
    assert_eq!(winner.role().live_starter().scope().revision, 1);
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(2), id(101))
            .unwrap(),
        *winner.role()
    );

    // No movement, including failed publication, can advance birth IDs.
    let next = birth(&store, 1, b"AfterMove", 9, 1);
    assert_eq!(next.identity().id, id(103));
    let observed = store.observe_account(realm(), PROFILE, owner(1)).unwrap();
    assert_eq!(
        (observed.world_revision, observed.roster_revision),
        (15, 12)
    );
    assert_eq!(observed.wallet, one_account.wallet);
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(1), id(100))
            .unwrap(),
        returned
    );
    println!("MYSQL84_V7_PINNED_NATIVE_LIVE_CONTRACT_PASS");
}

#[test]
#[ignore = "requires same schema7 after real mysqld restart"]
fn mysql_pinned_native_live_restart() {
    let store = store();
    let one = store
        .load_role(realm(), PROFILE, owner(1), id(100))
        .unwrap();
    assert_eq!(one.identity().name.raw(), CJK);
    assert_eq!(
        (one.revision(), one.live_starter().scope().revision),
        (2, 2)
    );
    assert_eq!(
        one.live_starter().instances(),
        one.birth().items().instances()
    );
    assert!(!one.tutorial_finished());
    let two = store
        .load_role(realm(), PROFILE, owner(2), id(101))
        .unwrap();
    assert_eq!(two.identity().name.raw(), NON_BMP);
    assert_eq!(
        (two.revision(), two.live_starter().scope().revision),
        (1, 1)
    );
    assert!(matches!(
        two.live_starter().instances()[0].position,
        Position::Bag(4) | Position::Bag(5)
    ));
    assert_eq!(
        two.live_starter().instances()[1..],
        two.birth().items().instances()[1..]
    );
    let blocked = store
        .load_role(realm(), PROFILE, owner(5), id(102))
        .unwrap();
    assert_eq!(
        (blocked.revision(), blocked.live_starter().scope().revision),
        (0, 0)
    );
    assert_eq!(
        blocked.live_starter().instances(),
        blocked.birth().items().instances()
    );
    let next = store
        .load_role(realm(), PROFILE, owner(1), id(103))
        .unwrap();
    assert_eq!(next.identity().name.raw(), b"AfterMove");
    assert_eq!(next.revision(), 0);
    for role in [&one, &two, &blocked, &next] {
        assert_eq!(role.birth().profile().created_utc_seconds(), NOW);
        assert_eq!(role.live_starter().next_instance().get(), 7);
        assert!(role.raw_accepted_quests().is_empty());
        assert!(role.raw_completed_quests().is_empty());
    }
    let one = store.observe_account(realm(), PROFILE, owner(1)).unwrap();
    let two = store.observe_account(realm(), PROFILE, owner(2)).unwrap();
    let blocked = store.observe_account(realm(), PROFILE, owner(5)).unwrap();
    assert_eq!(
        (
            one.world_revision,
            two.world_revision,
            blocked.world_revision
        ),
        (15, 15, 15)
    );
    assert_eq!(
        (
            one.roster_revision,
            two.roster_revision,
            blocked.roster_revision
        ),
        (12, 21, 50 + 1)
    );
    assert_eq!(
        (
            one.wallet.unwrap().amount(),
            two.wallet.unwrap().amount(),
            blocked.wallet.unwrap().amount()
        ),
        (0, i32::MAX, 123)
    );
    assert_eq!(
        (
            one.wallet.unwrap().revision(),
            two.wallet.unwrap().revision(),
            blocked.wallet.unwrap().revision()
        ),
        (7, 8, 10)
    );
    assert_eq!(
        store.load_role(realm(), PROFILE, owner(2), id(100)),
        Err(E::RoleNotFound)
    );
    assert_eq!(
        store
            .plan_birth(owner(1), &birth_request(&store, 1, b"Next", 0, 0), NOW)
            .unwrap()
            .allocation()
            .member()
            .id,
        id(104)
    );
    println!("MYSQL84_V7_PINNED_NATIVE_LIVE_RESTART_PASS");
}
