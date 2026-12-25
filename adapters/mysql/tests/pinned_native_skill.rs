//! Actual isolated schema9 tutorial transactions in independent realm 9001.
#![cfg(unix)]
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_pinned_roster::NativePinnedRosterRequest,
    native_skill179::{Skill179Direction, Skill179Error, Skill179Request, Skill179Scene},
    native_tutorial::{TutorialError, TutorialScope, ordinary_tutorial},
};
use dof100_mysql_adapter::pinned_native_skill::{
    MysqlPinnedSkillError as E, MysqlPinnedSkillRepository, MysqlPinnedSkillTutorialSession,
    MysqlPinnedSkillTutorialStart, SyntheticMysqlPinnedSkillConfig,
    SyntheticSqlPinnedTownObservation,
};
use dof100_storage::native_pinned_skill_codec::{
    NativePinnedSkillTransitionError as T, ValidatedNativePinnedSkillPayload,
};
use std::{num::NonZeroU64, path::PathBuf};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn realm() -> NativeRealmKey {
    NativeRealmKey::new(nz(9001))
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn config_for_current_fixture() -> SyntheticMysqlPinnedSkillConfig {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("disposable schema9 marker");
    assert_eq!(hex.len(), 32);
    assert!(hex.bytes().all(|b| b.is_ascii_hexdigit()));
    let mut marker = [0; 16];
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlPinnedSkillConfig::new(
        &PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("isolated password"),
        nz(1),
        marker,
        realm(),
        PROFILE,
    )
    .unwrap()
}
fn store() -> MysqlPinnedSkillRepository {
    MysqlPinnedSkillRepository::open(config_for_current_fixture()).unwrap()
}
fn birth_request(
    store: &MysqlPinnedSkillRepository,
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
    store: &MysqlPinnedSkillRepository,
    who: u64,
    raw: &[u8],
    job: u8,
) -> ValidatedNativePinnedSkillPayload {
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
    role: &ValidatedNativePinnedSkillPayload,
    run: u64,
) -> MysqlPinnedSkillTutorialStart {
    MysqlPinnedSkillTutorialStart {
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
fn settle(session: &mut MysqlPinnedSkillTutorialSession<'_>) {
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

fn town(role: &ValidatedNativePinnedSkillPayload) -> SyntheticSqlPinnedTownObservation {
    SyntheticSqlPinnedTownObservation {
        realm: realm(),
        profile_id: PROFILE,
        owner: role.identity().owner,
        character: role.identity().id,
        role_revision: role.revision(),
        town: 38,
        area: 0,
        x: 1677,
        y: 222,
        direction: 5,
    }
}
fn request(
    role: &ValidatedNativePinnedSkillPayload,
    direction: Skill179Direction,
) -> Skill179Request {
    let state = role.live_skill179().unwrap();
    let row = state.skills().iter().find(|r| r.id == 179);
    Skill179Request {
        scope: state.scope(),
        skill: 179,
        scene: Skill179Scene::Town,
        direction,
        count: 1,
        expected_rank: row.map_or(0, |r| r.rank),
        expected_slot: row.map(|r| r.slot),
    }
}
fn expected_slot(role: &ValidatedNativePinnedSkillPayload) -> u8 {
    (102..=254)
        .find(|slot| {
            !role
                .birth()
                .profile()
                .career()
                .skills()
                .iter()
                .any(|row| row.slot == *slot)
        })
        .unwrap()
}
fn assert_lv2(role: &ValidatedNativePinnedSkillPayload) {
    assert!(role.tutorial_finished());
    assert_eq!(
        (
            role.live_progression().level(),
            role.live_progression().total_exp()
        ),
        (2, 1000)
    );
    assert_eq!(
        (
            role.birth().profile().progression().level(),
            role.birth().profile().progression().total_exp()
        ),
        (1, 0)
    );
    assert_eq!(role.birth().profile().created_utc_seconds(), NOW);
    assert!(role.raw_accepted_quests().is_empty() && role.raw_completed_quests().is_empty());
    assert_eq!(role.live_starter().scope().revision, 0);
    assert_eq!(role.live_starter().next_instance().get(), 7);
}
fn assert_skill(role: &ValidatedNativePinnedSkillPayload, rank: u8, revision: u64) {
    assert_lv2(role);
    let state = role.live_skill179().unwrap();
    assert_eq!(state.scope().revision, revision);
    assert_eq!(state.floor(), 0);
    assert_eq!(state.paid_sp(), u16::from(rank) * 10);
    assert_eq!(state.available_sp(), 30 - u16::from(rank) * 10);
    let row = state.skills().iter().find(|row| row.id == 179);
    if rank == 0 {
        assert!(row.is_none());
        assert_eq!(state.skills(), role.birth().profile().career().skills());
    } else {
        let row = row.unwrap();
        assert_eq!((row.rank, row.slot), (rank, expected_slot(role)));
        let remaining: Vec<_> = state
            .skills()
            .iter()
            .copied()
            .filter(|s| s.id != 179)
            .collect();
        assert_eq!(
            remaining.as_slice(),
            role.birth().profile().career().skills()
        );
    }
    assert_eq!(state.skills(), role.current_skills());
}

#[test]
#[ignore = "requires fresh isolated schema9 realm 9001"]
fn mysql_pinned_native_skill_contract() {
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
    assert_eq!(one.live_progression().total_exp(), 0);
    assert!(one.live_skill179().is_none());
    let before = store.observe_account(realm(), PROFILE, owner(1)).unwrap();
    assert_eq!(before.world_revision, 103);
    let mut session = store
        .start_pinned_tutorial(owner(1), start_request(&one, 1))
        .unwrap();
    let mut duplicate = store
        .start_pinned_tutorial(owner(1), start_request(&one, 2))
        .unwrap();
    let scope = session.scope();
    let first = session.route().rooms[0];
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
    let xp = store
        .commit_fixed_level2(realm(), PROFILE, owner(1), &session, &tutorial)
        .unwrap();
    let lvl2 = xp.role().clone();
    assert_skill(&lvl2, 0, 0);
    assert_eq!(lvl2.revision(), 2);
    assert_eq!(
        store
            .select_skill179_role(owner(1), &session, town(&lvl2))
            .err(),
        Some(E::MissingReturn)
    );
    assert_eq!(
        store
            .plan_pinned_return(owner(1), &mut duplicate, &tutorial, &xp)
            .err(),
        Some(E::WrongTutorialReceipt)
    );
    let plan = store
        .plan_pinned_return(owner(1), &mut session, &tutorial, &xp)
        .unwrap();
    assert_eq!(
        (plan.town, plan.area, plan.x, plan.y, plan.direction),
        (38, 0, 1677, 222, 5)
    );
    assert_eq!(
        store
            .plan_pinned_return(owner(1), &mut session, &tutorial, &xp)
            .err(),
        Some(E::WrongTutorialReceipt)
    );
    let observed = town(&lvl2);
    let mut wrong = observed;
    wrong.town = 5;
    assert_eq!(
        store.select_skill179_role(owner(1), &session, wrong).err(),
        Some(E::WrongTown)
    );
    let mut wrong = observed;
    wrong.profile_id = "unverified";
    assert_eq!(
        store.select_skill179_role(owner(1), &session, wrong).err(),
        Some(E::ProfileMismatch)
    );
    assert_eq!(
        store
            .select_skill179_role(owner(2), &session, observed)
            .err(),
        Some(E::Transition(T::WrongScope))
    );
    let separate = MysqlPinnedSkillRepository::open(config_for_current_fixture()).unwrap();
    assert_eq!(
        separate
            .select_skill179_role(owner(1), &session, observed)
            .err(),
        Some(E::WrongRepository)
    );
    let selected = store
        .select_skill179_role(owner(1), &session, observed)
        .unwrap();
    let competing = store
        .select_skill179_role(owner(1), &session, observed)
        .unwrap();
    let learn = request(&lvl2, Skill179Direction::Learn);
    assert_eq!(
        store
            .commit_skill179(owner(1), &mut duplicate, &selected, observed, learn)
            .err(),
        Some(E::WrongTutorialReceipt)
    );
    let mut wrong = observed;
    wrong.y = 223;
    assert_eq!(
        store
            .commit_skill179(owner(1), &mut session, &selected, wrong, learn)
            .err(),
        Some(E::WrongTown)
    );
    let mut invalid = learn;
    invalid.skill = 178;
    assert_eq!(
        store
            .commit_skill179(owner(1), &mut session, &selected, observed, invalid)
            .err(),
        Some(E::Transition(T::Skill(Skill179Error::UnknownSkill)))
    );
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(1), id(100))
            .unwrap(),
        lvl2
    );
    let receipt = store
        .commit_skill179(owner(1), &mut session, &selected, observed, learn)
        .unwrap();
    let learned = receipt.role().clone();
    assert_skill(&learned, 1, 1);
    assert_eq!(learned.revision(), 3);
    assert_eq!(receipt.change().paid_sp_after, 10);
    assert_eq!(receipt.change().available_sp_after, 20);
    assert_eq!(learned.birth(), one.birth());
    assert_eq!(learned.live_starter(), one.live_starter());
    assert_eq!(receipt.account().world_revision, 106);
    assert_eq!(receipt.account().wallet, before.wallet);
    assert_eq!(receipt.account().roster, before.roster);
    assert_eq!(receipt.account().roster_revision, before.roster_revision);
    assert_eq!(
        store
            .commit_skill179(owner(1), &mut session, &competing, observed, learn)
            .err(),
        Some(E::StaleRole)
    );
    let fresh = store
        .select_skill179_role(owner(1), &session, town(&learned))
        .unwrap();
    assert_eq!(
        store
            .commit_skill179(owner(1), &mut session, &fresh, town(&learned), learn)
            .err(),
        Some(E::Transition(T::Skill(Skill179Error::Stale)))
    );
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(1), id(100))
            .unwrap(),
        learned
    );

    // Separate nonBMP role earns and refunds the same skill using genuinely
    // fresh selection and trusted Town observation in its own session.
    let mut s2 = store
        .start_pinned_tutorial(owner(2), start_request(&two, 20))
        .unwrap();
    settle(&mut s2);
    let t2 = store
        .commit_pinned_tutorial(realm(), PROFILE, owner(2), &s2)
        .unwrap();
    let xp2 = store
        .commit_fixed_level2(realm(), PROFILE, owner(2), &s2, &t2)
        .unwrap();
    store
        .plan_pinned_return(owner(2), &mut s2, &t2, &xp2)
        .unwrap();
    let before2 = xp2.role().clone();
    let selected2 = store
        .select_skill179_role(owner(2), &s2, town(&before2))
        .unwrap();
    let change2 = store
        .commit_skill179(
            owner(2),
            &mut s2,
            &selected2,
            town(&before2),
            request(&before2, Skill179Direction::Learn),
        )
        .unwrap();
    let learned2 = change2.role().clone();
    assert_skill(&learned2, 1, 1);
    let refund_scope = store
        .select_skill179_role(owner(2), &s2, town(&learned2))
        .unwrap();
    let refund = store
        .commit_skill179(
            owner(2),
            &mut s2,
            &refund_scope,
            town(&learned2),
            request(&learned2, Skill179Direction::Refund),
        )
        .unwrap();
    assert_skill(refund.role(), 0, 2);
    assert_eq!(refund.role().revision(), 4);
    assert_eq!(refund.change().paid_sp_after, 0);
    assert_eq!(refund.change().available_sp_after, 30);
    assert_eq!(refund.role().birth(), two.birth());
    assert_eq!(refund.role().live_starter(), two.live_starter());
    assert_eq!(refund.account().world_revision, 110);
    assert_eq!(refund.account().wallet.unwrap().amount(), i32::MAX);

    // Actual trigger after role update refuses the realm update; no new
    // live skill, version, wallet or identity can leak from that transaction.
    let mut s5 = store
        .start_pinned_tutorial(owner(5), start_request(&blocked, 30))
        .unwrap();
    settle(&mut s5);
    let t5 = store
        .commit_pinned_tutorial(realm(), PROFILE, owner(5), &s5)
        .unwrap();
    let xp5 = store
        .commit_fixed_level2(realm(), PROFILE, owner(5), &s5, &t5)
        .unwrap();
    store
        .plan_pinned_return(owner(5), &mut s5, &t5, &xp5)
        .unwrap();
    let before5 = xp5.role().clone();
    let account5 = store.observe_account(realm(), PROFILE, owner(5)).unwrap();
    assert_eq!(account5.world_revision, 112);
    let selected5 = store
        .select_skill179_role(owner(5), &s5, town(&before5))
        .unwrap();
    assert_eq!(
        store
            .commit_skill179(
                owner(5),
                &mut s5,
                &selected5,
                town(&before5),
                request(&before5, Skill179Direction::Learn)
            )
            .err(),
        Some(E::Unavailable)
    );
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(5), id(102))
            .unwrap(),
        before5
    );
    assert_eq!(
        store.observe_account(realm(), PROFILE, owner(5)).unwrap(),
        account5
    );
    // Known rollback did not advance the in-process anchor.
    assert_eq!(
        store
            .select_skill179_role(owner(5), &s5, town(&before5))
            .unwrap()
            .role(),
        &before5
    );
    let next = birth(&store, 1, b"AfterSP", 0);
    assert_eq!(next.identity().id, id(103));
    assert_eq!(
        store
            .observe_account(realm(), PROFILE, owner(1))
            .unwrap()
            .world_revision,
        113
    );
    println!("MYSQL84_V9_PINNED_NATIVE_SKILL_CONTRACT_PASS");
}
#[test]
#[ignore = "requires same schema9 after actual mysqld restart"]
fn mysql_pinned_native_skill_restart() {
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
    assert_skill(&one, 1, 1);
    assert_skill(&two, 0, 2);
    assert_skill(&blocked, 0, 0);
    assert_eq!(
        (one.revision(), two.revision(), blocked.revision()),
        (3, 4, 2)
    );
    assert_eq!(next.revision(), 0);
    assert!(!next.tutorial_finished());
    assert_eq!(next.live_progression().total_exp(), 0);
    assert!(next.live_skill179().is_none());
    assert_eq!(
        store.load_role(realm(), PROFILE, owner(2), id(100)),
        Err(E::RoleNotFound)
    );
    // Readback only; no old return/Town receipt can be reconstructed on restart.
    assert_eq!(
        store
            .start_pinned_tutorial(owner(1), start_request(&one, 999))
            .err(),
        Some(E::Transition(T::AlreadyFinished))
    );
    for (who, amount, rev, roster_rev) in [(1, 0, 7, 12), (2, i32::MAX, 8, 21), (5, 123, 10, 51)] {
        let account = store.observe_account(realm(), PROFILE, owner(who)).unwrap();
        assert_eq!(
            (account.world_revision, account.roster_revision),
            (113, roster_rev)
        );
        assert_eq!(
            (
                account.wallet.unwrap().amount(),
                account.wallet.unwrap().revision()
            ),
            (amount, rev)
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
    println!("MYSQL84_V9_PINNED_NATIVE_SKILL_RESTART_PASS");
}
