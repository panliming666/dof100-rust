//! Actual isolated schema8 tutorial transactions in independent realm 8001.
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
use dof100_mysql_adapter::pinned_native_progression::{
    MysqlPinnedProgressionError as E, MysqlPinnedProgressionRepository,
    MysqlPinnedProgressionTutorialSession, MysqlPinnedProgressionTutorialStart,
    SyntheticMysqlPinnedProgressionConfig,
};
use dof100_storage::native_pinned_live_codec::NativePinnedLiveSelection;
use dof100_storage::native_pinned_progression_codec::{
    NativePinnedProgressionTransitionError as T, ValidatedNativePinnedProgressionPayload,
};
use std::{num::NonZeroU64, path::PathBuf, sync::Barrier, thread};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn realm() -> NativeRealmKey {
    NativeRealmKey::new(nz(8001))
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn config_for_current_fixture() -> SyntheticMysqlPinnedProgressionConfig {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("disposable schema8 marker");
    assert_eq!(hex.len(), 32);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()));
    let mut marker = [0; 16];
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlPinnedProgressionConfig::new(
        &PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("isolated password"),
        nz(1),
        marker,
        realm(),
        PROFILE,
    )
    .unwrap()
}
fn store() -> MysqlPinnedProgressionRepository {
    MysqlPinnedProgressionRepository::open(config_for_current_fixture()).unwrap()
}
fn birth_request(
    store: &MysqlPinnedProgressionRepository,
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
    store: &MysqlPinnedProgressionRepository,
    who: u64,
    raw: &[u8],
    job: u8,
) -> ValidatedNativePinnedProgressionPayload {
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
    role: &ValidatedNativePinnedProgressionPayload,
    run: u64,
) -> MysqlPinnedProgressionTutorialStart {
    MysqlPinnedProgressionTutorialStart {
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
fn settle(session: &mut MysqlPinnedProgressionTutorialSession<'_>) {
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
fn selection(role: &ValidatedNativePinnedProgressionPayload) -> NativePinnedLiveSelection {
    NativePinnedLiveSelection {
        realm: realm(),
        owner: role.identity().owner,
        character: role.identity().id,
        expected_role_revision: role.revision(),
    }
}

fn assert_level2(row: &ValidatedNativePinnedProgressionPayload) {
    assert!(row.tutorial_finished());
    assert_eq!(row.live_progression().level(), 2);
    assert_eq!(row.live_progression().total_exp(), 1000);
    assert_eq!(row.birth().profile().progression().level(), 1);
    assert_eq!(row.birth().profile().progression().total_exp(), 0);
    let skill = row.live_skill179().unwrap();
    assert_eq!(skill.scope().revision, 0);
    assert_eq!(skill.paid_sp(), 0);
    assert_eq!(skill.available_sp(), 30);
    assert_eq!(skill.skills(), row.current_skills());
    assert!(row.raw_accepted_quests().is_empty());
    assert!(row.raw_completed_quests().is_empty());
}

#[test]
#[ignore = "requires untouched isolated schema8 realm 8001"]
fn mysql_pinned_native_progression_contract() {
    let store = store();
    let one = birth(&store, 1, CJK, 9);
    let two = birth(&store, 2, NON_BMP, 10);
    let blocked = birth(&store, 5, b"Blocked", 9);
    assert_eq!(
        (one.identity().id, two.identity().id, blocked.identity().id),
        (id(100), id(101), id(102))
    );
    assert_eq!(
        (
            one.identity().birth_career.job(),
            one.identity().birth_career.branch()
        ),
        (9, 0)
    );
    assert_eq!(
        (
            two.identity().birth_career.job(),
            two.identity().birth_career.branch()
        ),
        (10, 0)
    );
    assert_eq!(one.identity().name.raw(), CJK);
    assert_eq!(one.live_progression().total_exp(), 0);
    assert_eq!(one.live_progression().level(), 1);
    assert!(one.live_skill179().is_none());
    let before = store.observe_account(realm(), PROFILE, owner(1)).unwrap();
    assert_eq!(before.world_revision, 103);
    let request = start_request(&one, 1);
    let mut wrong = request.clone();
    wrong.profile_id = "unverified".into();
    assert_eq!(
        store.start_pinned_tutorial(owner(1), wrong).err(),
        Some(E::ProfileMismatch)
    );
    assert_eq!(
        store.start_pinned_tutorial(owner(2), request.clone()).err(),
        Some(E::RoleNotFound)
    );
    let mut session = store
        .start_pinned_tutorial(owner(1), request.clone())
        .unwrap();
    let mut duplicate = store.start_pinned_tutorial(owner(1), request).unwrap();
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
                run: nz(99),
                ..scope
            },
            first.map,
            first.x,
            first.y
        ),
        Err(E::Tutorial(TutorialError::WrongRun))
    );
    settle(&mut session);
    settle(&mut duplicate);
    let tutorial = store
        .commit_pinned_tutorial(realm(), PROFILE, owner(1), &session)
        .unwrap();
    assert!(tutorial.belongs_to(&session));
    assert!(!tutorial.belongs_to(&duplicate));
    assert_eq!(tutorial.role().revision(), 1);
    assert!(tutorial.role().tutorial_finished());
    assert_eq!(tutorial.role().live_progression().total_exp(), 0);
    assert_eq!(tutorial.account().world_revision, 104);
    assert_eq!(tutorial.account().wallet, before.wallet);
    assert_eq!(
        store
            .commit_fixed_level2(realm(), PROFILE, owner(1), &duplicate, &tutorial)
            .err(),
        Some(E::WrongTutorialReceipt)
    );
    assert_eq!(
        store
            .commit_fixed_level2(realm(), PROFILE, owner(2), &session, &tutorial)
            .err(),
        Some(E::Transition(T::WrongScope))
    );
    let other = MysqlPinnedProgressionRepository::open(config_for_current_fixture()).unwrap();
    assert_eq!(
        other
            .commit_fixed_level2(realm(), PROFILE, owner(1), &session, &tutorial)
            .err(),
        Some(E::WrongRepository)
    );
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(1), id(100))
            .unwrap(),
        *tutorial.role()
    );
    let xp = store
        .commit_fixed_level2(realm(), PROFILE, owner(1), &session, &tutorial)
        .unwrap();
    assert_level2(xp.role());
    let grown = xp.role().clone();
    assert_eq!(grown.revision(), 2);
    assert_eq!(xp.previous_role_revision(), 1);
    assert_eq!(grown.birth(), one.birth());
    assert_eq!(grown.live_starter(), one.live_starter());
    assert_eq!(grown.current_skills(), one.current_skills());
    assert_eq!(xp.account().world_revision, 105);
    assert_eq!(xp.account().wallet, before.wallet);
    assert_eq!(xp.account().roster, before.roster);
    assert_eq!(xp.account().roster_revision, before.roster_revision);
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(1), id(100))
            .unwrap(),
        grown
    );
    assert_eq!(
        store
            .commit_fixed_level2(realm(), PROFILE, owner(1), &session, &tutorial)
            .err(),
        Some(E::StaleRole)
    );
    assert_eq!(
        store
            .start_pinned_tutorial(owner(1), start_request(&grown, 3))
            .err(),
        Some(E::Transition(T::AlreadyFinished))
    );
    // The existing legal starter move remains supported on the NPL2 role.
    let item = grown.live_starter().instances()[0];
    let move_req = StarterMoveRequest {
        scope: grown.live_starter().scope(),
        local_id: item.local_id,
        item: item.item,
        source: item.position,
        target: StarterMoveTarget::EmptyBag(3),
    };
    let proposal = store
        .plan_starter_move(owner(1), PROFILE, selection(&grown), move_req)
        .unwrap();
    let moved = store
        .commit_starter_move(owner(1), PROFILE, &proposal)
        .unwrap();
    assert_level2(moved.role());
    assert_eq!(
        (
            moved.role().revision(),
            moved.role().live_starter().scope().revision
        ),
        (3, 1)
    );
    assert_eq!(
        moved.role().live_starter().instances()[0].position,
        Position::Bag(3)
    );
    assert_eq!(moved.role().birth(), one.birth());
    // One actual tutor receipt, raced twice using the same repository's
    // independent verified SQL connections and actual row/realm lock.
    let mut s2 = store
        .start_pinned_tutorial(owner(2), start_request(&two, 20))
        .unwrap();
    settle(&mut s2);
    let t2 = store
        .commit_pinned_tutorial(realm(), PROFILE, owner(2), &s2)
        .unwrap();
    let barrier = Barrier::new(2);
    let outcomes = thread::scope(|scope| {
        let work = || {
            barrier.wait();
            store
                .commit_fixed_level2(realm(), PROFILE, owner(2), &s2, &t2)
                .map(|r| r.role().clone())
        };
        let a = scope.spawn(work);
        let b = scope.spawn(work);
        [a.join().unwrap(), b.join().unwrap()]
    });
    assert_eq!(outcomes.iter().filter(|r| r.is_ok()).count(), 1);
    assert_eq!(
        outcomes.iter().find(|r| r.is_err()).unwrap(),
        &Err(E::StaleRole)
    );
    let winner = outcomes.iter().find_map(|r| r.as_ref().ok()).unwrap();
    assert_level2(winner);
    assert_eq!(winner.revision(), 2);
    assert_eq!(winner.birth(), two.birth());
    assert_eq!(winner.live_starter(), two.live_starter());
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(2), id(101))
            .unwrap(),
        *winner
    );
    // Real trigger failure happens after updating the role NPL2/revision,
    // before publishing the realm revision. Both must roll back.
    let mut s5 = store
        .start_pinned_tutorial(owner(5), start_request(&blocked, 30))
        .unwrap();
    settle(&mut s5);
    let t5 = store
        .commit_pinned_tutorial(realm(), PROFILE, owner(5), &s5)
        .unwrap();
    let blocked_before = store.observe_account(realm(), PROFILE, owner(5)).unwrap();
    assert_eq!(blocked_before.world_revision, 109);
    assert_eq!(
        store
            .commit_fixed_level2(realm(), PROFILE, owner(5), &s5, &t5)
            .err(),
        Some(E::Unavailable)
    );
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(5), id(102))
            .unwrap(),
        *t5.role()
    );
    assert_eq!(
        store.observe_account(realm(), PROFILE, owner(5)).unwrap(),
        blocked_before
    );
    let next = birth(&store, 1, b"AfterXP", 0);
    assert_eq!(next.identity().id, id(103));
    assert_eq!(
        store
            .observe_account(realm(), PROFILE, owner(1))
            .unwrap()
            .world_revision,
        110
    );
    println!("MYSQL84_V8_PINNED_NATIVE_PROGRESSION_CONTRACT_PASS");
}

#[test]
#[ignore = "requires same disposable schema8 after actual mysqld restart"]
fn mysql_pinned_native_progression_restart() {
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
    assert_eq!(
        (
            one.identity().birth_career.job(),
            one.identity().birth_career.branch()
        ),
        (9, 0)
    );
    assert_eq!(
        (
            two.identity().birth_career.job(),
            two.identity().birth_career.branch()
        ),
        (10, 0)
    );
    assert_level2(&one);
    assert_level2(&two);
    assert_eq!(
        (one.revision(), one.live_starter().scope().revision),
        (3, 1)
    );
    assert_eq!(
        (two.revision(), two.live_starter().scope().revision),
        (2, 0)
    );
    assert_eq!(one.live_starter().instances()[0].position, Position::Bag(3));
    assert!(blocked.tutorial_finished());
    assert_eq!(
        (
            blocked.revision(),
            blocked.live_progression().level(),
            blocked.live_progression().total_exp()
        ),
        (1, 1, 0)
    );
    assert!(blocked.live_skill179().is_none());
    assert!(!next.tutorial_finished());
    assert_eq!(next.revision(), 0);
    assert_eq!(next.live_progression().total_exp(), 0);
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
            (110, roster_rev)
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
    println!("MYSQL84_V8_PINNED_NATIVE_PROGRESSION_RESTART_PASS");
}
