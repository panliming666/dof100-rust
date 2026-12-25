//! Actual isolated schema11 entry data authority and readonly phase plan.
#![cfg(unix)]
use dof100_domain::{
    AccountId, CharacterId, FatigueDay, NativeRealmKey,
    native_birth_item_ledger::BirthEquipmentPosition,
    native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    native_skill179::{Skill179Direction, Skill179Request, Skill179Scene},
    native_starter_move::{StarterMoveRequest, StarterMoveTarget},
    native_tutorial::ordinary_tutorial,
};
use dof100_mysql_adapter::pinned_native_creation5::{
    MysqlNativeCreation5Error as C5E, MysqlNativeCreation5Outcome as C5,
    MysqlNativeCreation5Service,
};
use dof100_mysql_adapter::pinned_native_pending_entry::{
    SqlPendingEntryError as LE, SqlPendingEntryHost,
};
use dof100_mysql_adapter::pinned_native_skill::{
    MysqlPinnedCurrentEntryState, MysqlPinnedPreparedEntrySubset,
    MysqlPinnedPreparedEntrySubsetError as PE, MysqlPinnedSkillError as E,
    MysqlPinnedSkillRepository, MysqlPinnedSkillSelectionError as S4,
    MysqlPinnedSkillSelectionList, MysqlPinnedSkillTutorialStart, SyntheticMysqlPinnedEntryConfig,
    SyntheticSqlPinnedTownObservation,
};
use dof100_storage::{
    native_pinned_live_codec::NativePinnedLiveSelection,
    native_pinned_skill_codec::ValidatedNativePinnedSkillPayload,
    native_shared_document::NativeSharedDocumentRevision as Rev,
};
use std::{num::NonZeroU64, path::PathBuf};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];
fn nz(n: u64) -> NonZeroU64 {
    NonZeroU64::new(n).unwrap()
}
fn realm(n: u64) -> NativeRealmKey {
    NativeRealmKey::new(nz(n))
}
fn owner(n: u64) -> AccountId {
    AccountId::new(n).unwrap()
}
fn id(n: u64) -> CharacterId {
    CharacterId::new(n).unwrap()
}
fn config(r: u64) -> SyntheticMysqlPinnedEntryConfig {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("schema11 disposable marker");
    assert_eq!(hex.len(), 32);
    let mut marker = [0; 16];
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlPinnedEntryConfig::new(
        &PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("isolated password"),
        nz(1),
        marker,
        realm(r),
        PROFILE,
    )
    .unwrap()
}
fn open(r: u64) -> MysqlPinnedSkillRepository {
    MysqlPinnedSkillRepository::open_entry(config(r)).unwrap()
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
fn assert_entry(state: &MysqlPinnedCurrentEntryState) {
    assert_eq!(state.role_revision(), 0);
    assert_eq!(state.role().refresh_count(), 0);
    assert_eq!(state.role().fatigue().limit(), 156);
    assert_eq!(state.role().fatigue().remaining(), 156);
    assert_eq!(
        state.role().fatigue().day(),
        Some(FatigueDay::from_unix_seconds(NOW))
    );
    assert!(state.role().second_notices().is_empty());
    assert_eq!(state.account_revision(), 0);
    assert!(state.account().tutorial_flags().is_empty());
    assert_eq!(state.perks().pc_room(), 2);
    assert!(!state.perks().black_diamond());
    assert_eq!(state.perks().room_extra_fatigue(), 0);
    assert_eq!(
        (
            state.perks().premium_type(),
            state.perks().premium_remaining()
        ),
        (128, u64::from(u32::MAX))
    );
}
fn assert_prepared_subset(
    subset: &MysqlPinnedPreparedEntrySubset<'_>,
    role: &ValidatedNativePinnedSkillPayload,
) {
    assert_eq!(subset.phase().pending().role(), role);
    assert_entry(subset.phase().pending().entry_state().unwrap());
    assert_eq!(
        subset.phase().plan().pre_ack(),
        subset.phase().plan().post_refresh()
    );
    assert_eq!(subset.parts().notices426(), &[0]);
    assert_eq!(subset.parts().tutorial715(), &[0]);
    assert_eq!(
        subset.parts().fatigue36(),
        &[0, 0, 156, 0, 0, 0, 0, 0, 0, 0]
    );
}

fn exercise_host_local_pending_lease<'repo>(
    store: &'repo MysqlPinnedSkillRepository,
    issued: &MysqlPinnedSkillSelectionList<'repo>,
    prepared: &MysqlPinnedPreparedEntrySubset<'repo>,
    issued2: &MysqlPinnedSkillSelectionList<'repo>,
    prepared2: &MysqlPinnedPreparedEntrySubset<'repo>,
) {
    let host = SqlPendingEntryHost::new(store);
    let before_account = store
        .observe_account(realm(11001), PROFILE, owner(1))
        .unwrap();
    let before_doc = store
        .observe_shared_document(realm(11001), PROFILE)
        .unwrap();
    assert_eq!(
        host.open_pending_entry_connection(owner(2), issued).err(),
        Some(LE::WrongOwner)
    );
    let mut one = host
        .open_pending_entry_connection(owner(1), issued)
        .unwrap();
    let mut two = host
        .open_pending_entry_connection(owner(1), issued)
        .unwrap();
    let barrier = std::sync::Barrier::new(2);
    // The connections remain alive until both results are inspected; the
    // winner cannot Drop before the losing reservation observes BusyRole.
    let (first, second) = std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            barrier.wait();
            host.reserve_pending_entry(owner(1), &mut one, issued, prepared, NOW)
        });
        let b = scope.spawn(|| {
            barrier.wait();
            host.reserve_pending_entry(owner(1), &mut two, issued, prepared, NOW)
        });
        (a.join().unwrap(), b.join().unwrap())
    });
    let (winner, loser, reservation) = match (first, second) {
        (Ok(receipt), Err(LE::BusyRole)) => (&mut one, &mut two, receipt),
        (Err(LE::BusyRole), Ok(receipt)) => (&mut two, &mut one, receipt),
        _ => panic!("exactly one actual same-host reservation"),
    };
    assert_prepared_subset(reservation.proof(), prepared.phase().pending().role());
    let repeat = host
        .reserve_pending_entry(owner(1), winner, issued, prepared, NOW)
        .unwrap();
    assert!(reservation.same_reservation(&repeat));
    assert_eq!(
        host.return_pending_entry_to_list(owner(1), loser, &reservation)
            .err(),
        Some(LE::StaleReservation)
    );
    for wrong_day in [NOW - 86400, NOW + 86400] {
        assert_eq!(
            host.reserve_pending_entry(owner(1), loser, issued, prepared, wrong_day)
                .err(),
            Some(LE::Storage(PE::Projection(
                dof100_server::NativeSameDayEntryPartsError::NotSameDay
            )))
        );
    }

    let mut another_owner = host
        .open_pending_entry_connection(owner(2), issued2)
        .unwrap();
    assert_eq!(
        host.reserve_pending_entry(owner(2), &mut another_owner, issued2, prepared, NOW)
            .err(),
        Some(LE::WrongAdmission)
    );
    let separate_role = host
        .reserve_pending_entry(owner(2), &mut another_owner, issued2, prepared2, NOW)
        .unwrap();
    assert_prepared_subset(separate_role.proof(), prepared2.phase().pending().role());
    host.close_pending_entry_connection(owner(2), &mut another_owner)
        .unwrap();

    // This is deliberately host-local, NOT a multi-host/database lease.
    // A separate wrapper even on the same repository has a separate registry.
    let separate_host = SqlPendingEntryHost::new(store);
    let mut local = separate_host
        .open_pending_entry_connection(owner(1), issued)
        .unwrap();
    let independent = separate_host
        .reserve_pending_entry(owner(1), &mut local, issued, prepared, NOW)
        .unwrap();
    assert_prepared_subset(independent.proof(), prepared.phase().pending().role());
    assert_eq!(
        separate_host
            .return_pending_entry_to_list(owner(1), &mut local, &reservation)
            .err(),
        Some(LE::WrongHost)
    );
    separate_host
        .close_pending_entry_connection(owner(1), &mut local)
        .unwrap();

    // An actual separate repository cannot consume the first repository's
    // issued/projection proof. It can create its own independent host-local
    // registry only using a new actual read, not using this lease globally.
    let other_repository = open(11001);
    let other_host = SqlPendingEntryHost::new(&other_repository);
    let mut wrong = other_host
        .open_pending_entry_connection(owner(1), issued)
        .unwrap();
    assert_eq!(
        other_host
            .reserve_pending_entry(owner(1), &mut wrong, issued, prepared, NOW)
            .err(),
        Some(LE::Storage(PE::Selection(S4::WrongSelection)))
    );
    let service = MysqlNativeCreation5Service::new(&other_repository);
    let other_selection = service
        .observe_trusted_character_list(realm(11001), PROFILE, owner(1))
        .unwrap();
    let other_issued = other_repository
        .issue_ordinary_selection_list(owner(1), &other_selection, 22)
        .unwrap();
    let other_prepared = other_repository
        .observe_prepared_entry_subset(owner(1), &other_issued, 0, NOW)
        .unwrap();
    let mut other_connection = other_host
        .open_pending_entry_connection(owner(1), &other_issued)
        .unwrap();
    let independent_repo = other_host
        .reserve_pending_entry(
            owner(1),
            &mut other_connection,
            &other_issued,
            &other_prepared,
            NOW,
        )
        .unwrap();
    assert_prepared_subset(independent_repo.proof(), prepared.phase().pending().role());
    other_host
        .close_pending_entry_connection(owner(1), &mut other_connection)
        .unwrap();

    // A newly issued equivalent list is still a different capability.
    let current_selection = MysqlNativeCreation5Service::new(store)
        .observe_trusted_character_list(realm(11001), PROFILE, owner(1))
        .unwrap();
    let new_issued = store
        .issue_ordinary_selection_list(owner(1), &current_selection, 22)
        .unwrap();
    let new_prepared = store
        .observe_prepared_entry_subset(owner(1), &new_issued, 0, NOW)
        .unwrap();
    assert_eq!(
        host.reserve_pending_entry(owner(1), winner, &new_issued, &new_prepared, NOW)
            .err(),
        Some(LE::ReturnToListRequired)
    );
    host.return_pending_entry_to_list(owner(1), winner, &reservation)
        .unwrap();
    let again = host
        .reserve_pending_entry(owner(1), winner, &new_issued, &new_prepared, NOW)
        .unwrap();
    assert!(!reservation.same_reservation(&again));
    assert_eq!(
        host.return_pending_entry_to_list(owner(1), winner, &reservation)
            .err(),
        Some(LE::StaleReservation)
    );
    drop(reservation);
    assert_eq!(
        host.reserve_pending_entry(owner(1), loser, &new_issued, &new_prepared, NOW)
            .err(),
        Some(LE::BusyRole)
    );
    host.close_pending_entry_connection(owner(1), winner)
        .unwrap();
    assert_eq!(
        host.reserve_pending_entry(owner(1), winner, &new_issued, &new_prepared, NOW)
            .err(),
        Some(LE::Closed)
    );
    let mut dropped = host
        .open_pending_entry_connection(owner(1), &new_issued)
        .unwrap();
    let old = host
        .reserve_pending_entry(owner(1), &mut dropped, &new_issued, &new_prepared, NOW)
        .unwrap();
    drop(dropped);
    let fresh = host
        .reserve_pending_entry(owner(1), loser, &new_issued, &new_prepared, NOW)
        .unwrap();
    assert!(!old.same_reservation(&fresh));
    drop(old);
    host.close_pending_entry_connection(owner(1), loser)
        .unwrap();
    assert_eq!(
        store
            .observe_account(realm(11001), PROFILE, owner(1))
            .unwrap(),
        before_account
    );
    let after_doc = store
        .observe_shared_document(realm(11001), PROFILE)
        .unwrap();
    assert_eq!(after_doc.revision(), before_doc.revision());
    let still = store
        .observe_prepared_entry_subset(owner(1), issued, 0, NOW)
        .unwrap();
    assert_prepared_subset(&still, prepared.phase().pending().role());
}

fn birth(
    store: &MysqlPinnedSkillRepository,
    who: u64,
    name: &[u8],
    job: u8,
    branch: u32,
) -> ValidatedNativePinnedSkillPayload {
    let service = MysqlNativeCreation5Service::new(store);
    let host = service
        .observe_trusted_character_list(realm(11001), PROFILE, owner(who))
        .unwrap();
    let C5::Committed(done) = service
        .create(
            owner(who),
            &host,
            &c5_body(name, job, branch, who == 2),
            NOW,
        )
        .unwrap()
    else {
        panic!("actual C5 commit");
    };
    let receipt = done.receipt();
    assert_entry(receipt.entry_state().unwrap());
    assert_eq!(receipt.account().wallet, host.account().wallet);
    let mut ack = vec![1];
    ack.extend(receipt.roster_index().to_le_bytes());
    ack.extend((name.len() as u32).to_le_bytes());
    ack.extend(name);
    assert_eq!(done.parts().ack().encode(), ack);
    assert_eq!(
        receipt.live_roster(),
        &store
            .observe_native_roster(realm(11001), PROFILE, owner(who))
            .unwrap()
    );
    assert_eq!(receipt.role().identity().name.raw(), name);
    receipt.role().clone()
}
fn town(role: &ValidatedNativePinnedSkillPayload) -> SyntheticSqlPinnedTownObservation {
    SyntheticSqlPinnedTownObservation {
        realm: realm(11001),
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
#[test]
#[ignore = "requires new independent schema11 entry fixture"]
fn mysql_pinned_native_entry_state_contract() {
    let store = open(11001);
    let r = realm(11001);
    let service = MysqlNativeCreation5Service::new(&store);
    let fresh = store.observe_shared_document(r, PROFILE).unwrap();
    // No issued proof on an actual uninitialized shared document; the
    // new prepared API cannot be called with descriptive/fabricated rows.
    let before_genesis = service
        .observe_trusted_character_list(r, PROFILE, owner(1))
        .unwrap();
    assert_eq!(
        store
            .issue_ordinary_selection_list(owner(1), &before_genesis, 22)
            .err(),
        Some(S4::Storage(E::SharedDocumentUninitialized))
    );
    store.commit_shared_genesis(&fresh).unwrap();
    let original = store.observe_account(r, PROFILE, owner(1)).unwrap();
    assert_eq!(original.world_revision, 100);
    // Actual C5 failure after writes and actual malformed entry payload
    // injected by fixture trigger must both roll back role+entry+account/world.
    for (who, error) in [(6, E::Unavailable), (7, E::EntryStateInvalid)] {
        let before = store.observe_account(r, PROFILE, owner(who)).unwrap();
        let selected = service
            .observe_trusted_character_list(r, PROFILE, owner(who))
            .unwrap();
        assert_eq!(
            service
                .create(
                    owner(who),
                    &selected,
                    &c5_body(b"Rollback", 0, 0, false),
                    NOW
                )
                .err(),
            Some(C5E::Storage(error))
        );
        assert_eq!(
            store.observe_account(r, PROFILE, owner(who)).unwrap(),
            before
        );
        assert!(
            store
                .observe_native_roster(r, PROFILE, owner(who))
                .unwrap()
                .rows
                .is_empty()
        );
    }
    assert_eq!(
        store.observe_account(r, PROFILE, owner(1)).unwrap(),
        original
    );
    // Explicit unknown policy/corrupt account genesis/nonzero unsupported flags
    // revision/unknown room-control marker. No fallback to absence or zero.
    for (number, error) in [
        (11002, E::EntryStateUnsupported),
        (11003, E::EntryStateInvalid),
        (11004, E::EntryStateUnsupported),
        (11005, E::EntryStateInvalid),
    ] {
        let bad = open(number);
        let svc = MysqlNativeCreation5Service::new(&bad);
        assert_eq!(
            svc.observe_trusted_character_list(realm(number), PROFILE, owner(1))
                .err(),
            Some(C5E::Storage(error))
        );
    }
    let one = birth(&store, 1, CJK, 9, 1);
    let two = birth(&store, 2, NON_BMP, 10, 1);
    assert_eq!((one.identity().id, two.identity().id), (id(100), id(101)));
    assert_eq!(one.identity().birth_career.branch(), 0);
    assert_eq!(two.identity().birth_career.branch(), 0);
    let host = service
        .observe_trusted_character_list(r, PROFILE, owner(1))
        .unwrap();
    let issued = store
        .issue_ordinary_selection_list(owner(1), &host, 22)
        .unwrap();
    let before = store.observe_account(r, PROFILE, owner(1)).unwrap();
    let same = store
        .observe_selection_entry_phase(owner(1), &issued, 0, NOW)
        .unwrap();
    assert!(same.pending().belongs_to(&issued));
    assert_eq!(same.pending().role(), &one);
    assert_entry(same.pending().entry_state().unwrap());
    assert_eq!(same.plan().pre_ack(), same.plan().post_refresh());
    assert!(!same.plan().refresh_changes_state());
    assert_eq!(same.plan().pre_ack().fatigue().remaining(), 156);
    assert_eq!(same.plan().post_refresh().fatigue().remaining(), 156);
    let prepared = store
        .observe_prepared_entry_subset(owner(1), &issued, 0, NOW)
        .unwrap();
    assert_prepared_subset(&prepared, &one);
    assert!(prepared.phase().pending().belongs_to(&issued));
    assert_eq!(prepared.phase().pending().account(), &before);
    for wrong_day in [NOW - 86400, NOW + 86400] {
        assert_eq!(
            store
                .observe_prepared_entry_subset(owner(1), &issued, 0, wrong_day)
                .err(),
            Some(PE::Projection(
                dof100_server::NativeSameDayEntryPartsError::NotSameDay
            ))
        );
    }
    for (caller, index, when, error) in [
        (owner(1), 0, -1, S4::Storage(E::EntryStateClock)),
        (owner(2), 0, NOW, S4::WrongSelection),
        (owner(1), 100, NOW, S4::InvalidIndex),
    ] {
        assert_eq!(
            store
                .observe_prepared_entry_subset(caller, &issued, index, when)
                .err(),
            Some(PE::Selection(error))
        );
    }
    let other_repository = open(11001);
    assert_eq!(
        other_repository
            .observe_prepared_entry_subset(owner(1), &issued, 0, NOW)
            .err(),
        Some(PE::Selection(S4::WrongSelection))
    );
    assert_eq!(store.observe_account(r, PROFILE, owner(1)).unwrap(), before);
    let next_day = store
        .observe_selection_entry_phase(owner(1), &issued, 0, NOW + 86400)
        .unwrap();
    assert_eq!(next_day.plan().pre_ack(), same.plan().pre_ack());
    assert!(next_day.plan().refresh_changes_state());
    assert_eq!(
        next_day.plan().post_refresh().fatigue().day(),
        Some(FatigueDay::from_unix_seconds(NOW + 86400))
    );
    assert_eq!(next_day.plan().post_refresh().refresh_count(), 1);
    assert_eq!(next_day.plan().post_refresh().fatigue().remaining(), 156);
    assert_eq!(
        store
            .observe_selection_entry_phase(owner(1), &issued, 0, -1)
            .err(),
        Some(S4::Storage(E::EntryStateClock))
    );
    assert_eq!(
        store
            .observe_selection_entry_phase(owner(2), &issued, 0, NOW)
            .err(),
        Some(S4::WrongSelection)
    );
    assert_eq!(
        store
            .observe_selection_entry_phase(owner(1), &issued, 100, NOW)
            .err(),
        Some(S4::InvalidIndex)
    );
    // Pure post-refresh did NOT write current day or revision.
    let repeated = store
        .observe_selection_entry_phase(owner(1), &issued, 0, NOW)
        .unwrap();
    assert_entry(repeated.pending().entry_state().unwrap());
    assert_eq!(store.observe_account(r, PROFILE, owner(1)).unwrap(), before);
    let host2 = service
        .observe_trusted_character_list(r, PROFILE, owner(2))
        .unwrap();
    let issued2 = store
        .issue_ordinary_selection_list(owner(2), &host2, 22)
        .unwrap();
    let pending2 = store
        .observe_selection_entry_phase(owner(2), &issued2, 0, NOW)
        .unwrap();
    assert_eq!(pending2.pending().role(), &two);
    assert_entry(pending2.pending().entry_state().unwrap());
    let prepared2 = store
        .observe_prepared_entry_subset(owner(2), &issued2, 0, NOW)
        .unwrap();
    assert_prepared_subset(&prepared2, &two);
    assert!(prepared2.phase().pending().belongs_to(&issued2));
    exercise_host_local_pending_lease(&store, &issued, &prepared, &issued2, &prepared2);
    let stale_host = SqlPendingEntryHost::new(&store);
    let mut stale_connection = stale_host
        .open_pending_entry_connection(owner(1), &issued)
        .unwrap();
    let stale_role_lease = stale_host
        .reserve_pending_entry(owner(1), &mut stale_connection, &issued, &prepared, NOW)
        .unwrap();

    // Preserve the existing restricted tutorial/fixed-level2/skill/move
    // lifecycle in the same actual row; this is NOT the full job9 per-kill
    // EXP oracle (the latter earns 16*78 and needs a separate source port).
    let mut session = store
        .start_pinned_tutorial(
            owner(1),
            MysqlPinnedSkillTutorialStart {
                realm: r,
                profile_id: PROFILE.into(),
                character: id(100),
                expected_role_revision: 0,
                run: nz(1),
                dungeon: ordinary_tutorial(9).unwrap().dungeon,
            },
        )
        .unwrap();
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
    let tutorial = store
        .commit_pinned_tutorial(r, PROFILE, owner(1), &session)
        .unwrap();
    let xp = store
        .commit_fixed_level2(r, PROFILE, owner(1), &session, &tutorial)
        .unwrap();
    store
        .plan_pinned_return(owner(1), &mut session, &tutorial, &xp)
        .unwrap();
    let grown = xp.role();
    let selected = store
        .select_skill179_role(owner(1), &session, town(grown))
        .unwrap();
    let skill = store
        .commit_skill179(
            owner(1),
            &mut session,
            &selected,
            town(grown),
            Skill179Request {
                scope: grown.live_skill179().unwrap().scope(),
                skill: 179,
                scene: Skill179Scene::Town,
                direction: Skill179Direction::Learn,
                count: 1,
                expected_rank: 0,
                expected_slot: None,
            },
        )
        .unwrap();
    let learned = skill.role();
    let weapon = learned.live_starter().instances()[0];
    let movement = store
        .plan_starter_move(
            owner(1),
            PROFILE,
            NativePinnedLiveSelection {
                realm: r,
                owner: owner(1),
                character: id(100),
                expected_role_revision: learned.revision(),
            },
            StarterMoveRequest {
                scope: learned.live_starter().scope(),
                local_id: weapon.local_id,
                item: weapon.item,
                source: weapon.position,
                target: StarterMoveTarget::EmptyBag(3),
            },
        )
        .unwrap();
    let moved = store
        .commit_starter_move(owner(1), PROFILE, &movement)
        .unwrap();
    assert_eq!(moved.role().revision(), 4);
    assert!(moved.role().tutorial_finished());
    assert_eq!(moved.role().live_progression().total_exp(), 1000);
    assert_eq!(
        moved.role().live_starter().instances()[0].position,
        BirthEquipmentPosition::Bag(3)
    );
    assert_eq!(
        store
            .observe_selection_entry_phase(owner(1), &issued, 0, NOW)
            .err(),
        Some(S4::StaleSelection)
    );
    assert_eq!(
        store
            .observe_prepared_entry_subset(owner(1), &issued, 0, NOW)
            .err(),
        Some(PE::Selection(S4::StaleSelection))
    );
    assert_eq!(
        stale_host
            .reserve_pending_entry(owner(1), &mut stale_connection, &issued, &prepared, NOW)
            .err(),
        Some(LE::Storage(PE::Selection(S4::StaleSelection)))
    );
    stale_host
        .return_pending_entry_to_list(owner(1), &mut stale_connection, &stale_role_lease)
        .unwrap();
    let fresh_host = service
        .observe_trusted_character_list(r, PROFILE, owner(1))
        .unwrap();
    let fresh_list = store
        .issue_ordinary_selection_list(owner(1), &fresh_host, 22)
        .unwrap();
    let progressed = store
        .observe_selection_entry_phase(owner(1), &fresh_list, 0, NOW)
        .unwrap();
    assert_eq!(progressed.pending().role(), moved.role());
    assert_entry(progressed.pending().entry_state().unwrap());
    let prepared_progressed = store
        .observe_prepared_entry_subset(owner(1), &fresh_list, 0, NOW)
        .unwrap();
    assert_prepared_subset(&prepared_progressed, moved.role());
    // Account tutorial flags remain ACTUAL account state; role tutorial=true
    // never creates a guessed account N715 flag.
    assert!(progressed.plan().account().tutorial_flags().is_empty());
    let stale_doc_lease = stale_host
        .reserve_pending_entry(
            owner(1),
            &mut stale_connection,
            &fresh_list,
            &prepared_progressed,
            NOW,
        )
        .unwrap();
    let before_doc = store.observe_account(r, PROFILE, owner(1)).unwrap();
    assert_eq!(before_doc.world_revision, 106);
    let doc = store.observe_shared_document(r, PROFILE).unwrap();
    let saved = store.save_closed_shared_document(&doc).unwrap();
    assert_eq!(saved.observation().revision(), Rev::Present(nz(2)));
    assert_eq!(
        store
            .observe_selection_entry_phase(owner(1), &fresh_list, 0, NOW)
            .err(),
        Some(S4::StaleSelection)
    );
    assert_eq!(
        store.observe_account(r, PROFILE, owner(1)).unwrap(),
        before_doc
    );
    assert_eq!(
        store
            .observe_prepared_entry_subset(owner(1), &fresh_list, 0, NOW)
            .err(),
        Some(PE::Selection(S4::StaleSelection))
    );
    assert_eq!(
        stale_host
            .reserve_pending_entry(
                owner(1),
                &mut stale_connection,
                &fresh_list,
                &prepared_progressed,
                NOW
            )
            .err(),
        Some(LE::Storage(PE::Selection(S4::StaleSelection)))
    );
    stale_host
        .return_pending_entry_to_list(owner(1), &mut stale_connection, &stale_doc_lease)
        .unwrap();
    let next = birth(&store, 1, b"AfterEntry", 0, 0);
    assert_eq!(next.identity().id, id(102));
    let final_host = service
        .observe_trusted_character_list(r, PROFILE, owner(1))
        .unwrap();
    let final_list = store
        .issue_ordinary_selection_list(owner(1), &final_host, 22)
        .unwrap();
    let a = store
        .observe_selection_entry_phase(owner(1), &final_list, 0, NOW)
        .unwrap();
    let b = store
        .observe_selection_entry_phase(owner(1), &final_list, 1, NOW)
        .unwrap();
    assert_eq!(a.pending().role(), moved.role());
    assert_eq!(b.pending().role(), &next);
    assert_entry(a.pending().entry_state().unwrap());
    assert_entry(b.pending().entry_state().unwrap());
    assert_eq!(
        a.pending().shared_document_revision(),
        Some(Rev::Present(nz(2)))
    );
    assert_eq!(
        store
            .observe_account(r, PROFILE, owner(1))
            .unwrap()
            .world_revision,
        107
    );
    let final_prepared = store
        .observe_prepared_entry_subset(owner(1), &final_list, 1, NOW)
        .unwrap();
    assert_prepared_subset(&final_prepared, &next);
    assert_eq!(
        final_prepared.phase().pending().shared_document_revision(),
        Some(Rev::Present(nz(2)))
    );
    assert_eq!(
        final_prepared.phase().pending().account().world_revision,
        107
    );
    let final_first = store
        .observe_prepared_entry_subset(owner(1), &final_list, 0, NOW)
        .unwrap();
    // Two independent current connections of the SAME account race for
    // different legitimate roster entries. Only one pending lease may win.
    let account_host = SqlPendingEntryHost::new(&store);
    let mut one = account_host
        .open_pending_entry_connection(owner(1), &final_list)
        .unwrap();
    let mut two = account_host
        .open_pending_entry_connection(owner(1), &final_list)
        .unwrap();
    let barrier = std::sync::Barrier::new(2);
    let (first, second) = std::thread::scope(|scope| {
        let a = scope.spawn(|| {
            barrier.wait();
            account_host.reserve_pending_entry(
                owner(1),
                &mut one,
                &final_list,
                &final_first,
                NOW,
            )
        });
        let b = scope.spawn(|| {
            barrier.wait();
            account_host.reserve_pending_entry(
                owner(1),
                &mut two,
                &final_list,
                &final_prepared,
                NOW,
            )
        });
        (a.join().unwrap(), b.join().unwrap())
    });
    let (winner, loser, reservation, winner_proof, loser_proof) = match (first, second) {
        (Ok(receipt), Err(LE::BusyAccount)) => (
            &mut one,
            &mut two,
            receipt,
            &final_first,
            &final_prepared,
        ),
        (Err(LE::BusyAccount), Ok(receipt)) => (
            &mut two,
            &mut one,
            receipt,
            &final_prepared,
            &final_first,
        ),
        _ => panic!("same account must not reserve two distinct roles"),
    };
    assert!(reservation.same_reservation(
        &account_host
            .reserve_pending_entry(owner(1), winner, &final_list, winner_proof, NOW)
            .unwrap()
    ));
    assert_eq!(
        account_host
            .reserve_pending_entry(owner(1), loser, &final_list, winner_proof, NOW)
            .err(),
        Some(LE::BusyRole)
    );
    assert_eq!(
        account_host
            .reserve_pending_entry(owner(1), loser, &final_list, loser_proof, NOW)
            .err(),
        Some(LE::BusyAccount)
    );
    assert_eq!(
        account_host
            .reserve_pending_entry(owner(1), winner, &final_list, loser_proof, NOW)
            .err(),
        Some(LE::ReturnToListRequired)
    );
    account_host
        .return_pending_entry_to_list(owner(1), winner, &reservation)
        .unwrap();
    let next_account_role = account_host
        .reserve_pending_entry(owner(1), loser, &final_list, loser_proof, NOW)
        .unwrap();
    assert!(!reservation.same_reservation(&next_account_role));
    assert_eq!(
        account_host
            .return_pending_entry_to_list(owner(1), winner, &reservation)
            .err(),
        Some(LE::StaleReservation)
    );
    account_host
        .close_pending_entry_connection(owner(1), winner)
        .unwrap();
    assert!(next_account_role.same_reservation(
        &account_host
            .reserve_pending_entry(owner(1), loser, &final_list, loser_proof, NOW)
            .unwrap()
    ));
    account_host
        .close_pending_entry_connection(owner(1), loser)
        .unwrap();
    println!("MYSQL84_V11_SQL_PENDING_ENTRY_ACCOUNT_EXCLUSIVITY_PASS");
    let first_lease = stale_host
        .reserve_pending_entry(
            owner(1),
            &mut stale_connection,
            &final_list,
            &final_first,
            NOW,
        )
        .unwrap();
    assert_eq!(
        stale_host
            .reserve_pending_entry(
                owner(1),
                &mut stale_connection,
                &final_list,
                &final_prepared,
                NOW
            )
            .err(),
        Some(LE::ReturnToListRequired)
    );
    stale_host
        .return_pending_entry_to_list(owner(1), &mut stale_connection, &first_lease)
        .unwrap();
    let switched = stale_host
        .reserve_pending_entry(
            owner(1),
            &mut stale_connection,
            &final_list,
            &final_prepared,
            NOW,
        )
        .unwrap();
    assert_prepared_subset(switched.proof(), &next);
    assert_eq!(
        stale_host
            .return_pending_entry_to_list(owner(1), &mut stale_connection, &first_lease)
            .err(),
        Some(LE::StaleReservation)
    );
    stale_host
        .close_pending_entry_connection(owner(1), &mut stale_connection)
        .unwrap();
    assert_eq!(
        store
            .observe_account(r, PROFILE, owner(1))
            .unwrap()
            .world_revision,
        107
    );
    println!("MYSQL84_V11_SQL_PENDING_ENTRY_LEASE_CONTRACT_PASS");
    println!("MYSQL84_V11_PINNED_NATIVE_ENTRY_PREPARED_SUBSET_PASS");
    println!("MYSQL84_V11_PINNED_NATIVE_ENTRY_STATE_CONTRACT_PASS");
}
#[test]
#[ignore = "requires same schema11 fixture after actual mysqld restart"]
fn mysql_pinned_native_entry_state_restart() {
    let store = open(11001);
    let r = realm(11001);
    let svc = MysqlNativeCreation5Service::new(&store);
    let host = svc
        .observe_trusted_character_list(r, PROFILE, owner(1))
        .unwrap();
    let issued = store
        .issue_ordinary_selection_list(owner(1), &host, 22)
        .unwrap();
    let one = store
        .observe_selection_entry_phase(owner(1), &issued, 0, NOW)
        .unwrap();
    let next = store
        .observe_selection_entry_phase(owner(1), &issued, 1, NOW)
        .unwrap();
    assert_eq!(one.pending().role().identity().name.raw(), CJK);
    assert_eq!(one.pending().role().revision(), 4);
    assert!(one.pending().role().tutorial_finished());
    assert_eq!(
        one.pending().role().live_starter().instances()[0].position,
        BirthEquipmentPosition::Bag(3)
    );
    assert_eq!(next.pending().role().identity().name.raw(), b"AfterEntry");
    assert_entry(one.pending().entry_state().unwrap());
    assert_entry(next.pending().entry_state().unwrap());
    assert_eq!(
        one.pending().shared_document_revision(),
        Some(Rev::Present(nz(2)))
    );
    let host2 = svc
        .observe_trusted_character_list(r, PROFILE, owner(2))
        .unwrap();
    let issued2 = store
        .issue_ordinary_selection_list(owner(2), &host2, 22)
        .unwrap();
    let two = store
        .observe_selection_entry_phase(owner(2), &issued2, 0, NOW)
        .unwrap();
    assert_eq!(two.pending().role().identity().name.raw(), NON_BMP);
    assert_entry(two.pending().entry_state().unwrap());
    let one_prepared = store
        .observe_prepared_entry_subset(owner(1), &issued, 0, NOW)
        .unwrap();
    let next_prepared = store
        .observe_prepared_entry_subset(owner(1), &issued, 1, NOW)
        .unwrap();
    let two_prepared = store
        .observe_prepared_entry_subset(owner(2), &issued2, 0, NOW)
        .unwrap();
    assert_prepared_subset(&one_prepared, one.pending().role());
    assert_prepared_subset(&next_prepared, next.pending().role());
    assert_prepared_subset(&two_prepared, two.pending().role());
    assert_eq!(
        one_prepared.phase().pending().shared_document_revision(),
        Some(Rev::Present(nz(2)))
    );
    for (who, amount, wallet_rev, roster_rev) in [
        (1, 0, 7, 12),
        (2, i32::MAX, 8, 21),
        (5, 123, 10, 50),
        (6, 77, 11, 60),
        (7, 88, 12, 70),
    ] {
        let account = store.observe_account(r, PROFILE, owner(who)).unwrap();
        assert_eq!(
            (account.world_revision, account.roster_revision),
            (107, roster_rev)
        );
        assert_eq!(
            (
                account.wallet.unwrap().amount(),
                account.wallet.unwrap().revision()
            ),
            (amount, wallet_rev)
        );
    }
    // New actual process/store after mysqld restart: the ephemeral host
    // registry is empty and re-observes actual durable role/document state.
    let host = SqlPendingEntryHost::new(&store);
    let mut connection = host
        .open_pending_entry_connection(owner(1), &issued)
        .unwrap();
    let lease = host
        .reserve_pending_entry(owner(1), &mut connection, &issued, &one_prepared, NOW)
        .unwrap();
    assert_prepared_subset(lease.proof(), one.pending().role());
    host.close_pending_entry_connection(owner(1), &mut connection)
        .unwrap();
    assert_eq!(
        store
            .observe_account(r, PROFILE, owner(1))
            .unwrap()
            .world_revision,
        107
    );
    println!("MYSQL84_V11_SQL_PENDING_ENTRY_LEASE_RESTART_PASS");
    println!("MYSQL84_V11_PINNED_NATIVE_ENTRY_PREPARED_SUBSET_RESTART_PASS");
    println!("MYSQL84_V11_PINNED_NATIVE_ENTRY_STATE_RESTART_PASS");
}
