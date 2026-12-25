//! Actual isolated schema9 tutorial transactions in independent realm 9001.
#![cfg(unix)]
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_birth_item_ledger::BirthEquipmentPosition,
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_pinned_roster::NativePinnedRosterRequest,
    native_skill179::{Skill179Direction, Skill179Error, Skill179Request, Skill179Scene},
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
    native_tutorial::{TutorialError, TutorialScope, ordinary_tutorial},
};
use dof100_mysql_adapter::pinned_native_creation5::{
    MysqlNativeCreation5Error as C5E, MysqlNativeCreation5Outcome as C5,
    MysqlNativeCreation5Service,
};
use dof100_mysql_adapter::pinned_native_skill::{
    MysqlPinnedSkillError as E, MysqlPinnedSkillRepository, MysqlPinnedSkillSelectionError as S4,
    MysqlPinnedSkillTutorialSession, MysqlPinnedSkillTutorialStart,
    SyntheticMysqlPinnedSkillConfig, SyntheticSqlPinnedTownObservation,
};
use dof100_storage::native_live_roster::{NativeLiveRosterRow, NativeLiveRosterSnapshot};
use dof100_storage::native_pinned_live_codec::NativePinnedLiveSelection;
use dof100_storage::native_pinned_skill_codec::{
    NativePinnedSkillTransitionError as T, ValidatedNativePinnedSkillPayload,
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
    let roster = receipt.live_roster();
    assert_eq!(
        roster.rows[usize::from(receipt.roster_index())].identity,
        *receipt.role().identity()
    );
    assert_eq!(roster.world_revision, receipt.account().world_revision);
    assert_eq!(roster.roster_revision, receipt.account().roster_revision);
    assert_eq!(
        store
            .observe_native_roster(realm(), PROFILE, owner(who))
            .unwrap(),
        *roster
    );
    receipt.role().clone()
}
fn c5_body(name: &[u8], job: u8, branch: u32, extended: bool) -> Vec<u8> {
    let mut body = vec![job];
    body.extend((name.len() as u32).to_le_bytes());
    body.extend(name);
    body.extend(vec![0; if extended { 6 } else { 2 }]);
    body.extend([255, 0]);
    body.extend(branch.to_le_bytes());
    body
}
fn expected_ack(index: u16, name: &[u8]) -> Vec<u8> {
    let mut body = vec![1];
    body.extend(index.to_le_bytes());
    body.extend((name.len() as u32).to_le_bytes());
    body.extend(name);
    body
}
fn expected_n2(snapshot: &NativeLiveRosterSnapshot) -> Vec<u8> {
    let count = snapshot.rows.len() as u16;
    let cap = u16::from(snapshot.configured_slots).max(count);
    let mut bytes = vec![2, count as u8, 5];
    bytes.extend(cap.to_le_bytes());
    bytes.extend(cap.to_le_bytes());
    bytes.extend(count.to_le_bytes());
    bytes.extend([0; 4]);
    bytes.extend(count.to_le_bytes());
    for (index, row) in snapshot.rows.iter().enumerate() {
        bytes.extend((index as u16).to_le_bytes());
        bytes.extend((row.identity.name.raw().len() as u32).to_le_bytes());
        bytes.extend(row.identity.name.raw());
        bytes.extend([
            0,
            0,
            row.identity.birth_career.job(),
            row.grow,
            row.level,
            0,
            0,
            row.worn.len() as u8,
        ]);
        for &(slot, template) in &row.worn {
            bytes.push(slot);
            bytes.extend(template.to_le_bytes());
            bytes.extend([0; 20]);
        }
        let mut tail = [0; 68];
        tail[36] = 4;
        tail[63] = 1;
        bytes.extend(tail);
    }
    bytes.extend([1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    bytes
}
fn birth_c5(
    store: &MysqlPinnedSkillRepository,
    who: u64,
    name: &[u8],
    job: u8,
    extended: bool,
) -> ValidatedNativePinnedSkillPayload {
    let svc = MysqlNativeCreation5Service::new(store);
    let selected = svc
        .observe_trusted_character_list(realm(), PROFILE, owner(who))
        .unwrap();
    let before = selected.account();
    let C5::Committed(done) = svc
        .create(owner(who), &selected, &c5_body(name, job, 1, extended), NOW)
        .unwrap()
    else {
        panic!("real C5 commit");
    };
    let receipt = done.receipt();
    assert_eq!(receipt.account().world_revision, before.world_revision + 1);
    assert_eq!(
        receipt.account().roster_revision,
        before.roster_revision + 1
    );
    assert_eq!(receipt.account().wallet, before.wallet);
    assert_eq!(receipt.role().identity().birth_career.branch(), 0); // original 9/10 alias
    assert_eq!(
        done.parts().ack().encode(),
        expected_ack(receipt.roster_index(), name)
    );
    assert_eq!(
        done.parts().roster().encode_body(),
        expected_n2(receipt.live_roster())
    );
    assert_eq!(receipt.live_roster(), &roster(store, who));
    assert_eq!(receipt.role().identity().name.raw(), name);
    assert_eq!(
        store
            .load_role(realm(), PROFILE, owner(who), receipt.role().identity().id)
            .unwrap(),
        *receipt.role()
    );
    assert_eq!(
        svc.create(
            owner(who),
            &selected,
            &c5_body(b"Stale", job, 1, false),
            NOW
        )
        .err(),
        Some(C5E::StaleSelection)
    );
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

fn roster(store: &MysqlPinnedSkillRepository, who: u64) -> NativeLiveRosterSnapshot {
    let view = store
        .observe_native_roster(realm(), PROFILE, owner(who))
        .unwrap();
    assert_eq!(view.realm, realm());
    assert_eq!(view.owner, owner(who));
    assert_eq!(view.profile.id(), PROFILE);
    assert_eq!(view.configured_slots, 50);
    assert!(usize::from(view.configured_slots) > view.rows.len());
    assert!(
        view.rows
            .windows(2)
            .all(|rows| rows[0].identity.slot < rows[1].identity.slot)
    );
    assert!(view.rows.iter().all(|row| row.identity.owner == owner(who)));
    view
}

fn assert_row(
    row: &NativeLiveRosterRow,
    role: &ValidatedNativePinnedSkillPayload,
    keep_weapon: bool,
) {
    assert_eq!(&row.identity, role.identity());
    assert_eq!(row.role_revision, role.revision());
    assert_eq!(row.level, role.live_progression().level());
    assert_eq!(row.grow, role.identity().birth_career.branch());
    // Explicit original actor mapping, independent of adapter's conversion.
    let mut expected = Vec::new();
    for (i, actor) in [12, 15, 14, 18, 16, 17].into_iter().enumerate() {
        if i == 0 && !keep_weapon {
            continue;
        }
        expected.push((
            actor,
            u32::try_from(role.birth().items().instances()[i].item.get()).unwrap(),
        ));
    }
    expected.sort_unstable_by_key(|row| row.0);
    assert_eq!(row.worn, expected);
}

#[test]
#[ignore = "requires fresh isolated schema9 realm 9001"]
fn mysql_pinned_native_skill_contract() {
    let store = store();
    let empty = roster(&store, 1);
    assert!(empty.rows.is_empty());
    assert_eq!(empty.world_revision, 100);
    assert_eq!(empty.roster_revision, 10);
    assert_eq!(
        store.observe_native_roster(realm(), "unverified", owner(1)),
        Err(E::ProfileMismatch)
    );
    assert_eq!(
        store.observe_native_roster(realm(), PROFILE, owner(99)),
        Err(E::UnknownAccount)
    );
    let service = MysqlNativeCreation5Service::new(&store);
    let selected = service
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    let empty_issued = store
        .issue_ordinary_selection_list(owner(1), &selected, 22)
        .unwrap();
    assert_eq!(empty_issued.snapshot(), &empty);
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &empty_issued, 0)
            .err(),
        Some(S4::InvalidIndex)
    );
    assert_eq!(
        store
            .issue_ordinary_selection_list(owner(1), &selected, 21)
            .err(),
        Some(S4::WrongChannel)
    );
    assert_eq!(
        store
            .issue_ordinary_selection_list(owner(2), &selected, 22)
            .err(),
        Some(S4::WrongSelection)
    );
    let valid = c5_body(CJK, 9, 1, false);
    assert_eq!(
        service.create(owner(2), &selected, &valid, NOW).err(),
        Some(C5E::WrongSelection)
    );
    let other = MysqlPinnedSkillRepository::open(config_for_current_fixture()).unwrap();
    assert_eq!(
        MysqlNativeCreation5Service::new(&other)
            .create(owner(1), &selected, &valid, NOW)
            .err(),
        Some(C5E::WrongSelection)
    );
    for raw in [
        vec![],
        c5_body(b" ", 9, 0, false),
        c5_body(&[0x81], 9, 0, false),
        c5_body(CJK, 9, 2, false),
    ] {
        assert_eq!(
            service.create(owner(1), &selected, &raw, NOW),
            Ok(C5::Rejected20)
        );
        assert_eq!(roster(&store, 1), empty);
    }
    assert!(matches!(
        service.create(owner(1), &selected, &valid, i64::MIN),
        Err(C5E::Storage(_))
    ));
    assert_eq!(roster(&store, 1), empty);
    let one = birth_c5(&store, 1, CJK, 9, false);
    let two = birth_c5(&store, 2, NON_BMP, 10, true);
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &empty_issued, 0)
            .err(),
        Some(S4::StaleSelection)
    );
    assert_eq!(
        store
            .issue_ordinary_selection_list(owner(1), &selected, 22)
            .err(),
        Some(S4::StaleSelection)
    );
    let duplicate_name = service
        .observe_trusted_character_list(realm(), PROFILE, owner(2))
        .unwrap();
    let before_duplicate = roster(&store, 2);
    assert_eq!(
        service.create(owner(2), &duplicate_name, &valid, NOW),
        Ok(C5::Rejected20)
    );
    assert_eq!(roster(&store, 2), before_duplicate);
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
    let old = roster(&store, 1);
    assert_eq!(old.rows.len(), 1);
    assert_row(&old.rows[0], &one, true);
    let other = roster(&store, 2);
    assert_eq!(other.rows.len(), 1);
    assert_row(&other.rows[0], &two, true);
    let host = service
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    let issued = store
        .issue_ordinary_selection_list(owner(1), &host, 22)
        .unwrap();
    let another = store
        .issue_ordinary_selection_list(owner(1), &host, 22)
        .unwrap();
    assert_eq!(issued.snapshot(), &old);
    let admitted = store
        .observe_selection_admission(owner(1), &issued, 0)
        .unwrap();
    assert!(admitted.belongs_to(&issued));
    assert!(!admitted.belongs_to(&another));
    assert_eq!(admitted.role(), &one);
    assert_eq!(admitted.account(), &before);
    assert_eq!(admitted.roster_index(), 0);
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &issued, 100)
            .err(),
        Some(S4::InvalidIndex)
    );
    assert_eq!(
        store
            .observe_selection_admission(owner(2), &issued, 0)
            .err(),
        Some(S4::WrongSelection)
    );
    let separate_admission_store =
        MysqlPinnedSkillRepository::open(config_for_current_fixture()).unwrap();
    assert_eq!(
        separate_admission_store
            .issue_ordinary_selection_list(owner(1), &host, 22)
            .err(),
        Some(S4::WrongSelection)
    );
    assert_eq!(
        separate_admission_store
            .observe_selection_admission(owner(1), &issued, 0)
            .err(),
        Some(S4::WrongSelection)
    );
    let host2 = service
        .observe_trusted_character_list(realm(), PROFILE, owner(2))
        .unwrap();
    let issued2 = store
        .issue_ordinary_selection_list(owner(2), &host2, 22)
        .unwrap();
    assert_eq!(
        store
            .observe_selection_admission(owner(2), &issued2, 0)
            .unwrap()
            .role(),
        &two
    );
    assert_eq!(
        store
            .observe_selection_admission(owner(2), &issued2, 1)
            .err(),
        Some(S4::InvalidIndex)
    );
    assert_eq!(roster(&store, 1), old);
    assert_eq!(
        store.observe_account(realm(), PROFILE, owner(1)).unwrap(),
        before
    );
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
    // Historical list cannot authorize the same role after real XP/tutorial updates.
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &issued, 0)
            .err(),
        Some(S4::StaleSelection)
    );
    assert_eq!(
        store
            .issue_ordinary_selection_list(owner(1), &host, 22)
            .err(),
        Some(S4::StaleSelection)
    );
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
    assert_eq!(learned.live_starter().scope().revision, 0);
    let learned_roster = roster(&store, 1);
    assert_row(&learned_roster.rows[0], &learned, true);
    assert_eq!(learned_roster.rows[0].level, 2);
    assert_eq!(learned_roster.world_revision, 106);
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
    assert_eq!(refund.role().live_starter().scope().revision, 0);
    assert_row(&roster(&store, 2).rows[0], refund.role(), true);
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
    let rollback_roster = roster(&store, 5);
    let host5 = service
        .observe_trusted_character_list(realm(), PROFILE, owner(5))
        .unwrap();
    let issued5 = store
        .issue_ordinary_selection_list(owner(5), &host5, 22)
        .unwrap();
    assert_row(&rollback_roster.rows[0], &before5, true);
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
    assert_eq!(roster(&store, 5), rollback_roster);
    let retained = store
        .observe_selection_admission(owner(5), &issued5, 0)
        .unwrap();
    assert!(retained.belongs_to(&issued5));
    assert_eq!(retained.role(), &before5);
    assert_eq!(retained.account(), &account5);
    // Known rollback did not advance the in-process anchor.
    assert_eq!(
        store
            .select_skill179_role(owner(5), &s5, town(&before5))
            .unwrap()
            .role(),
        &before5
    );
    // Actual older live role: move the weapon into the bag, then create a
    // second same-account role. Birth receipt must show both CURRENT rows.
    let pre_move_host = service
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    let pre_move_issued = store
        .issue_ordinary_selection_list(owner(1), &pre_move_host, 22)
        .unwrap();
    let current_learned = store
        .observe_selection_admission(owner(1), &pre_move_issued, 0)
        .unwrap();
    assert_eq!(current_learned.role(), &learned);
    let item = learned.live_starter().instances()[0];
    let move_request = StarterMoveRequest {
        scope: learned.live_starter().scope(),
        local_id: item.local_id,
        item: item.item,
        source: item.position,
        target: StarterMoveTarget::EmptyBag(3),
    };
    let selected_move = NativePinnedLiveSelection {
        realm: realm(),
        owner: owner(1),
        character: id(100),
        expected_role_revision: learned.revision(),
    };
    let proposal = store
        .plan_starter_move(owner(1), PROFILE, selected_move, move_request)
        .unwrap();
    let moved = store
        .commit_starter_move(owner(1), PROFILE, &proposal)
        .unwrap();
    assert_eq!(
        moved.role().live_starter().instances()[0].position,
        BirthEquipmentPosition::Bag(3)
    );
    assert_eq!(
        (
            moved.role().revision(),
            moved.role().live_starter().scope().revision
        ),
        (4, 1)
    );
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &pre_move_issued, 0)
            .err(),
        Some(S4::StaleSelection)
    );
    let before_birth = roster(&store, 1);
    assert_eq!(before_birth.world_revision, 113);
    assert_eq!(before_birth.roster_revision, 11);
    assert_eq!(before_birth.rows.len(), 1);
    assert_row(&before_birth.rows[0], moved.role(), false);
    let wallet = store
        .observe_account(realm(), PROFILE, owner(1))
        .unwrap()
        .wallet;
    let candidate = store
        .plan_birth(owner(1), &birth_request(&store, 1, b"AfterSP", 0), NOW)
        .unwrap();
    assert_eq!(
        store.commit_birth(owner(1), &candidate, None).err(),
        Some(E::WalletMismatch)
    );
    assert_eq!(roster(&store, 1), before_birth);
    // True independent SQL read concurrent with the actual creation commit:
    // its full projection may be entirely before or entirely after, never mixed.
    let start = Barrier::new(2);
    let selected_new = service
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    let pre_birth_issued = store
        .issue_ordinary_selection_list(owner(1), &selected_new, 22)
        .unwrap();
    assert_eq!(pre_birth_issued.snapshot(), &before_birth);
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &pre_birth_issued, 0)
            .unwrap()
            .role(),
        moved.role()
    );
    let (observed, committed) = thread::scope(|scope| {
        let reader = scope.spawn(|| {
            start.wait();
            roster(&store, 1)
        });
        start.wait();
        let C5::Committed(committed) = service
            .create(
                owner(1),
                &selected_new,
                &c5_body(b"AfterSP", 0, 0, false),
                NOW,
            )
            .unwrap()
        else {
            panic!("real C5 commit");
        };
        (reader.join().unwrap(), committed)
    });
    let receipt = committed.receipt();
    let after_birth = roster(&store, 1);
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &pre_birth_issued, 0)
            .err(),
        Some(S4::StaleSelection)
    );
    assert_eq!(receipt.live_roster(), &after_birth);
    assert_eq!(
        committed.parts().ack().encode(),
        expected_ack(1, b"AfterSP")
    );
    assert_eq!(
        committed.parts().roster().encode_body(),
        expected_n2(&after_birth)
    );
    let rows = committed.parts().roster().rows();
    assert_eq!(committed.parts().roster().capacity(), 50);
    assert_eq!(
        (
            rows[0].raw_name(),
            rows[0].job(),
            rows[0].grow(),
            rows[0].level(),
            rows[0].worn().len()
        ),
        (CJK, 9, 0, 2, 5)
    );
    assert_eq!(
        (rows[1].raw_name(), rows[1].level(), rows[1].worn().len()),
        (b"AfterSP".as_slice(), 1, 6)
    );
    assert_eq!(
        service
            .create(
                owner(1),
                &selected_new,
                &c5_body(b"Again", 0, 0, false),
                NOW
            )
            .err(),
        Some(C5E::StaleSelection)
    );
    assert!(observed == before_birth || observed == after_birth);
    assert_eq!(receipt.roster_index(), 1);
    assert_eq!(receipt.role().identity().id, id(103));
    assert_eq!(after_birth.rows.len(), 2);
    let newest_host = service
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    let newest = store
        .issue_ordinary_selection_list(owner(1), &newest_host, 22)
        .unwrap();
    assert_eq!(newest.snapshot(), &after_birth);
    let a = store
        .observe_selection_admission(owner(1), &newest, 0)
        .unwrap();
    let b = store
        .observe_selection_admission(owner(1), &newest, 1)
        .unwrap();
    assert!(a.belongs_to(&newest) && b.belongs_to(&newest));
    assert_eq!(a.role(), moved.role());
    assert_eq!(b.role(), receipt.role());
    assert_eq!((a.roster_index(), b.roster_index()), (0, 1));
    assert_eq!(
        (a.role().identity().id, b.role().identity().id),
        (id(100), id(103))
    );
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &newest, 103)
            .err(),
        Some(S4::InvalidIndex)
    );
    assert_eq!(
        store.observe_account(realm(), PROFILE, owner(1)).unwrap(),
        *newest.account()
    );
    assert_eq!(after_birth.world_revision, 114);
    assert_eq!(after_birth.roster_revision, 12);
    assert_row(&after_birth.rows[0], moved.role(), false);
    assert_row(&after_birth.rows[1], receipt.role(), true);
    assert_eq!(
        (
            after_birth.rows[0].identity.slot,
            after_birth.rows[1].identity.slot
        ),
        (0, 1)
    );
    assert_eq!(
        (
            after_birth.rows[0].identity.id,
            after_birth.rows[1].identity.id
        ),
        (id(100), id(103))
    );
    assert!(store.commit_birth(owner(1), &candidate, wallet).is_err());
    assert_eq!(roster(&store, 1), after_birth);
    assert_eq!(roster(&store, 2).rows.len(), 1);
    assert_eq!(
        store
            .observe_account(realm(), PROFILE, owner(1))
            .unwrap()
            .world_revision,
        114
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
        (4, 4, 2)
    );
    assert_eq!(
        (
            one.live_starter().scope().revision,
            two.live_starter().scope().revision,
            blocked.live_starter().scope().revision
        ),
        (1, 0, 0)
    );
    assert_eq!(
        one.live_starter().instances()[0].position,
        BirthEquipmentPosition::Bag(3)
    );
    let owner1 = roster(&store, 1);
    assert_eq!(owner1.rows.len(), 2);
    assert_eq!(owner1.world_revision, 114);
    assert_eq!(owner1.roster_revision, 12);
    let service = MysqlNativeCreation5Service::new(&store);
    let host = service
        .observe_trusted_character_list(realm(), PROFILE, owner(1))
        .unwrap();
    let issued = store
        .issue_ordinary_selection_list(owner(1), &host, 22)
        .unwrap();
    assert_eq!(issued.snapshot(), &owner1);
    let a = store
        .observe_selection_admission(owner(1), &issued, 0)
        .unwrap();
    let b = store
        .observe_selection_admission(owner(1), &issued, 1)
        .unwrap();
    assert_eq!((a.role(), b.role()), (&one, &next));
    assert!(a.belongs_to(&issued) && b.belongs_to(&issued));
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &issued, 2)
            .err(),
        Some(S4::InvalidIndex)
    );
    let host2 = service
        .observe_trusted_character_list(realm(), PROFILE, owner(2))
        .unwrap();
    let issued2 = store
        .issue_ordinary_selection_list(owner(2), &host2, 22)
        .unwrap();
    assert_eq!(
        store
            .observe_selection_admission(owner(2), &issued2, 0)
            .unwrap()
            .role(),
        &two
    );
    assert_eq!(
        store.observe_account(realm(), PROFILE, owner(1)).unwrap(),
        *issued.account()
    );
    // Actual restart produces a fresh explicit host observation, never reconstructed from an old token.
    assert_row(&owner1.rows[0], &one, false);
    assert_row(&owner1.rows[1], &next, true);
    assert_row(&roster(&store, 2).rows[0], &two, true);
    assert_row(&roster(&store, 5).rows[0], &blocked, true);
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
            (114, roster_rev)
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
