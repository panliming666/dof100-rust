//! Actual isolated schema7 tutorial transactions in independent realm 7003.
#![cfg(unix)]
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_birth_item_ledger::BirthEquipmentPosition as Position,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_pinned_roster::NativePinnedRosterRequest,
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
    native_tutorial::{TutorialError, TutorialScope, ordinary_tutorial},
};
use dof100_mysql_adapter::pinned_native_live::{
    MysqlPinnedLiveError as E, MysqlPinnedLiveRepository, MysqlPinnedLiveTutorialSession,
    MysqlPinnedLiveTutorialStart, SyntheticMysqlPinnedLiveConfig,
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
    NativeRealmKey::new(nz(7003))
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn config_for_current_fixture() -> SyntheticMysqlPinnedLiveConfig {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("disposable schema7 marker");
    assert_eq!(hex.len(), 32);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()));
    let mut marker = [0; 16];
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlPinnedLiveConfig::new(
        &PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("isolated password"),
        nz(1),
        marker,
        realm(),
        PROFILE,
    )
    .unwrap()
}
fn store() -> MysqlPinnedLiveRepository {
    MysqlPinnedLiveRepository::open(config_for_current_fixture()).unwrap()
}
fn birth_request(
    store: &MysqlPinnedLiveRepository,
    who: u64,
    raw: &[u8],
    job: u8,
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
        raw_branch: 0,
    }
}
fn birth(
    store: &MysqlPinnedLiveRepository,
    who: u64,
    raw: &[u8],
    job: u8,
) -> ValidatedNativePinnedLivePayload {
    let before = store.observe_account(realm(), PROFILE, owner(who)).unwrap();
    let pending = store
        .plan_birth(owner(who), &birth_request(store, who, raw, job), NOW)
        .unwrap();
    let receipt = store
        .commit_birth(owner(who), &pending, before.wallet)
        .unwrap();
    receipt.role().clone()
}
fn start_request(
    role: &ValidatedNativePinnedLivePayload,
    run: u64,
) -> MysqlPinnedLiveTutorialStart {
    MysqlPinnedLiveTutorialStart {
        realm: realm(),
        profile_id: PROFILE.into(),
        character: role.identity().id,
        expected_role_revision: role.revision(),
        run: nz(run),
        dungeon: ordinary_tutorial(role.birth().profile().career().job())
            .unwrap()
            .dungeon,
    }
}
fn settle(session: &mut MysqlPinnedLiveTutorialSession<'_>) {
    let first = session.route().rooms[0];
    session
        .observe_loaded(session.scope(), first.map, first.x, first.y)
        .unwrap();
    let boss = session
        .route()
        .rooms
        .iter()
        .find(|row| row.map == session.route().boss_map)
        .unwrap();
    session
        .observe_loaded(session.scope(), boss.map, boss.x, boss.y)
        .unwrap();
    session
        .observe_settlement(session.scope(), boss.map, boss.enemies)
        .unwrap();
}
fn selection(role: &ValidatedNativePinnedLivePayload) -> NativePinnedLiveSelection {
    NativePinnedLiveSelection {
        realm: realm(),
        owner: role.identity().owner,
        character: role.identity().id,
        expected_role_revision: role.revision(),
    }
}

#[test]
#[ignore = "requires isolated schema7 untouched tutorial realm 7003"]
fn mysql_pinned_native_tutorial_contract() {
    let store = store();
    let one = birth(&store, 1, CJK, 0);
    let two = birth(&store, 2, NON_BMP, 11);
    let blocked = birth(&store, 5, b"Blocked", 0);
    assert_eq!(
        (one.identity().id, two.identity().id, blocked.identity().id),
        (id(100), id(101), id(102))
    );
    let before = store.observe_account(realm(), PROFILE, owner(1)).unwrap();
    assert_eq!(before.world_revision, 103);
    let req = start_request(&one, 1);
    assert_eq!(
        store.start_pinned_tutorial(owner(2), req.clone()).err(),
        Some(E::RoleNotFound)
    );
    let mut wrong = req.clone();
    wrong.profile_id = "unverified".into();
    assert_eq!(
        store.start_pinned_tutorial(owner(1), wrong).err(),
        Some(E::ProfileMismatch)
    );
    let mut wrong = req.clone();
    wrong.dungeon = ordinary_tutorial(1).unwrap().dungeon;
    assert_eq!(
        store.start_pinned_tutorial(owner(1), wrong).err(),
        Some(E::Tutorial(TutorialError::RouteMismatch))
    );
    let mut session = store.start_pinned_tutorial(owner(1), req.clone()).unwrap();
    let mut duplicate = store.start_pinned_tutorial(owner(1), req.clone()).unwrap();
    assert_eq!(
        store
            .commit_pinned_tutorial(realm(), PROFILE, owner(1), &session)
            .err(),
        Some(E::NotSettled)
    );
    let first = session.route().rooms[0];
    let scope = session.scope();
    assert_eq!(
        session.observe_loaded(
            TutorialScope {
                owner: owner(2),
                ..scope
            },
            first.map,
            first.x,
            first.y
        ),
        Err(E::Tutorial(TutorialError::WrongRun))
    );
    assert_eq!(
        session.observe_loaded(
            TutorialScope {
                run: nz(99),
                ..scope
            },
            first.map,
            first.x,
            first.y
        ),
        Err(E::Tutorial(TutorialError::WrongRun))
    );
    assert_eq!(
        session.observe_loaded(
            TutorialScope {
                revision: 1,
                ..scope
            },
            first.map,
            first.x,
            first.y
        ),
        Err(E::Tutorial(TutorialError::Stale))
    );
    assert_eq!(
        session.observe_settlement(scope, first.map, &[]),
        Err(E::Tutorial(TutorialError::WrongRoom))
    );
    session
        .observe_loaded(scope, first.map, first.x, first.y)
        .unwrap();
    let boss = session
        .route()
        .rooms
        .iter()
        .find(|r| r.map == session.route().boss_map)
        .unwrap();
    session
        .observe_loaded(session.scope(), boss.map, boss.x, boss.y)
        .unwrap();
    assert_eq!(
        session.observe_settlement(session.scope(), boss.map, &[]),
        Err(E::Tutorial(TutorialError::NotCleared))
    );
    assert_eq!(
        session.observe_settlement(session.scope(), boss.map, &[u16::MAX]),
        Err(E::Tutorial(TutorialError::UnknownActor))
    );
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(1), id(100))
            .unwrap(),
        one
    );
    assert_eq!(
        store.observe_account(realm(), PROFILE, owner(1)).unwrap(),
        before
    );
    session
        .observe_settlement(session.scope(), boss.map, boss.enemies)
        .unwrap();
    settle(&mut duplicate);
    let separate = MysqlPinnedLiveRepository::open(config_for_current_fixture()).unwrap();
    assert_eq!(
        separate
            .commit_pinned_tutorial(realm(), PROFILE, owner(1), &session)
            .err(),
        Some(E::WrongRepository)
    );
    assert_eq!(
        store
            .commit_pinned_tutorial(realm(), PROFILE, owner(2), &session)
            .err(),
        Some(E::Transition(T::WrongScope))
    );
    assert_eq!(
        store
            .commit_pinned_tutorial(NativeRealmKey::new(nz(7001)), PROFILE, owner(1), &session)
            .err(),
        Some(E::Transition(T::WrongScope))
    );
    let receipt = store
        .commit_pinned_tutorial(realm(), PROFILE, owner(1), &session)
        .unwrap();
    assert!(receipt.belongs_to(&session));
    assert!(!receipt.belongs_to(&duplicate));
    let after = receipt.role().clone();
    assert!(after.tutorial_finished());
    assert_eq!(
        (after.revision(), after.live_starter().scope().revision),
        (1, 0)
    );
    assert_eq!(after.birth(), one.birth());
    assert_eq!(after.live_starter(), one.live_starter());
    assert!(after.raw_accepted_quests().is_empty());
    assert!(after.raw_completed_quests().is_empty());
    assert_eq!(receipt.previous_role_revision(), 0);
    assert_eq!(receipt.account().world_revision, 104);
    assert_eq!(receipt.account().roster, before.roster);
    assert_eq!(receipt.account().roster_revision, before.roster_revision);
    assert_eq!(receipt.account().wallet, before.wallet);
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(1), id(100))
            .unwrap(),
        after
    );
    assert_eq!(
        store
            .commit_pinned_tutorial(realm(), PROFILE, owner(1), &session)
            .err(),
        Some(E::StaleRole)
    );
    assert_eq!(
        store
            .commit_pinned_tutorial(realm(), PROFILE, owner(1), &duplicate)
            .err(),
        Some(E::StaleRole)
    );
    assert_eq!(
        store
            .start_pinned_tutorial(owner(1), start_request(&after, 2))
            .err(),
        Some(E::Transition(T::AlreadyFinished))
    );

    // Actual post-tutorial equipment operation preserves independent versions;
    // no level/reward or additional quest state is invented.
    let item = after.live_starter().instances()[0];
    let move_req = StarterMoveRequest {
        scope: after.live_starter().scope(),
        local_id: item.local_id,
        item: item.item,
        source: item.position,
        target: StarterMoveTarget::EmptyBag(3),
    };
    let movement = store
        .plan_starter_move(owner(1), PROFILE, selection(&after), move_req)
        .unwrap();
    let moved = store
        .commit_starter_move(owner(1), PROFILE, &movement)
        .unwrap();
    assert_eq!(
        (
            moved.role().revision(),
            moved.role().live_starter().scope().revision
        ),
        (2, 1)
    );
    assert!(moved.role().tutorial_finished());
    assert_eq!(moved.role().birth(), one.birth());
    assert_eq!(
        moved.role().live_starter().instances()[0].position,
        Position::Bag(3)
    );

    // Actual realm trigger rejects after the SQL role UPDATE.
    let blocked_before = store.observe_account(realm(), PROFILE, owner(5)).unwrap();
    let mut bad = store
        .start_pinned_tutorial(owner(5), start_request(&blocked, 10))
        .unwrap();
    settle(&mut bad);
    assert_eq!(
        store
            .commit_pinned_tutorial(realm(), PROFILE, owner(5), &bad)
            .err(),
        Some(E::Unavailable)
    );
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(5), id(102))
            .unwrap(),
        blocked
    );
    assert_eq!(
        store.observe_account(realm(), PROFILE, owner(5)).unwrap(),
        blocked_before
    );

    // Independent real SQL connections and separate issued, fully settled
    // runs from the same role state can publish only once.
    let barrier = Arc::new(Barrier::new(2));
    let mut handles = Vec::new();
    for run in [20, 21] {
        let barrier = Arc::clone(&barrier);
        let expected = two.clone();
        handles.push(thread::spawn(move || {
            let separate = MysqlPinnedLiveRepository::open(config_for_current_fixture()).unwrap();
            let current = separate
                .load_role(realm(), PROFILE, owner(2), id(101))
                .unwrap();
            assert_eq!(current, expected);
            let mut session = separate
                .start_pinned_tutorial(owner(2), start_request(&current, run))
                .unwrap();
            settle(&mut session);
            barrier.wait();
            separate
                .commit_pinned_tutorial(realm(), PROFILE, owner(2), &session)
                .map(|receipt| receipt.role().clone())
        }));
    }
    let outcomes: Vec<_> = handles
        .into_iter()
        .map(|handle| handle.join().unwrap())
        .collect();
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        outcomes.iter().find(|r| r.is_err()).unwrap(),
        &Err(E::StaleRole)
    );
    let winner = outcomes.iter().find_map(|r| r.as_ref().ok()).unwrap();
    assert_eq!(
        (winner.revision(), winner.live_starter().scope().revision),
        (1, 0)
    );
    assert!(winner.tutorial_finished());
    assert_eq!(winner.birth(), two.birth());
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(2), id(101))
            .unwrap(),
        *winner
    );
    let next = birth(&store, 1, b"AfterTut", 9);
    assert_eq!(next.identity().id, id(103));
    assert_eq!(
        store
            .observe_account(realm(), PROFILE, owner(1))
            .unwrap()
            .world_revision,
        107
    );
    println!("MYSQL84_V7_PINNED_NATIVE_TUTORIAL_CONTRACT_PASS");
}

#[test]
#[ignore = "requires same untouched tutorial realm after real mysqld restart"]
fn mysql_pinned_native_tutorial_restart() {
    let store = store();
    let one = store
        .load_role(realm(), PROFILE, owner(1), id(100))
        .unwrap();
    let two = store
        .load_role(realm(), PROFILE, owner(2), id(101))
        .unwrap();
    let blocked = store
        .load_role(realm(), PROFILE, owner(5), id(102))
        .unwrap();
    let next = store
        .load_role(realm(), PROFILE, owner(1), id(103))
        .unwrap();
    assert_eq!(one.identity().name.raw(), CJK);
    assert_eq!(two.identity().name.raw(), NON_BMP);
    assert!(one.tutorial_finished() && two.tutorial_finished());
    assert_eq!(
        (one.revision(), one.live_starter().scope().revision),
        (2, 1)
    );
    assert_eq!(
        (two.revision(), two.live_starter().scope().revision),
        (1, 0)
    );
    assert_eq!(one.live_starter().instances()[0].position, Position::Bag(3));
    assert!(!blocked.tutorial_finished() && !next.tutorial_finished());
    assert_eq!(
        (blocked.revision(), blocked.live_starter().scope().revision),
        (0, 0)
    );
    assert_eq!(
        (next.revision(), next.live_starter().scope().revision),
        (0, 0)
    );
    for row in [&one, &two, &blocked, &next] {
        assert_eq!(row.birth().profile().created_utc_seconds(), NOW);
        assert_eq!(row.birth().profile().progression().total_exp(), 0);
        assert_eq!(row.live_starter().next_instance().get(), 7);
        assert!(row.raw_accepted_quests().is_empty());
        assert!(row.raw_completed_quests().is_empty());
    }
    assert_eq!(
        store
            .start_pinned_tutorial(owner(1), start_request(&one, 999))
            .err(),
        Some(E::Transition(T::AlreadyFinished))
    );
    assert_eq!(
        store.load_role(realm(), PROFILE, owner(2), id(100)),
        Err(E::RoleNotFound)
    );
    for (who, amount, revision, roster_rev) in
        [(1, 0, 7, 12), (2, i32::MAX, 8, 21), (5, 123, 10, 51)]
    {
        let account = store.observe_account(realm(), PROFILE, owner(who)).unwrap();
        assert_eq!(
            (account.world_revision, account.roster_revision),
            (107, roster_rev)
        );
        assert_eq!(
            (
                account.wallet.unwrap().amount(),
                account.wallet.unwrap().revision()
            ),
            (amount, revision)
        );
    }
    assert_eq!(
        store
            .plan_birth(owner(1), &birth_request(&store, 1, b"Next", 0), NOW)
            .unwrap()
            .allocation()
            .member()
            .id,
        id(104)
    );
    println!("MYSQL84_V7_PINNED_NATIVE_TUTORIAL_RESTART_PASS");
}
