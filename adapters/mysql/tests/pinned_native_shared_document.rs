//! Actual isolated schema10 shared document and same-role lifecycle.
#![cfg(unix)]
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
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
use dof100_mysql_adapter::pinned_native_skill::{
    MysqlPinnedSkillError as E, MysqlPinnedSkillRepository, MysqlPinnedSkillSelectionError as S4,
    MysqlPinnedSkillTutorialStart, SyntheticMysqlPinnedSharedConfig,
    SyntheticSqlPinnedTownObservation,
};
use dof100_storage::{
    native_pinned_live_codec::NativePinnedLiveSelection,
    native_pinned_skill_codec::ValidatedNativePinnedSkillPayload,
    native_shared_document::{NativeSharedDocumentError, NativeSharedDocumentRevision as Rev},
};
use std::{num::NonZeroU64, path::PathBuf, sync::Barrier, thread};

const PROFILE: &str = VERIFIED_NATIVE_NAME_PROFILE_ID;
const NOW: i64 = 1766613600;
const CJK: &[u8] = &[0xbd, 0xc7, 0xc9, 0xab, 0xbc, 0xd7];
const NON_BMP: &[u8] = &[0x95, 0x32, 0x82, 0x36];
const CANONICAL:&[u8]=br#"{"NextId":1,"Listings":[],"Bids":[],"History":[],"Mails":[],"GmDeliveries":{},"StoryCardDeliveries":[],"DevilHelperDeliveries":{},"Level100Deliveries":[],"BladeSongDeliveries":{},"AssaultGiftDays":{},"Festivals":{},"BotGoldPool":5000000000,"BotDailySpent":0,"BotDailyDate":"","BotListedCount":0,"BotBoughtCount":0}"#;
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
fn config(r: u64) -> SyntheticMysqlPinnedSharedConfig {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("schema10 disposable marker");
    assert_eq!(hex.len(), 32);
    let mut marker = [0; 16];
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlPinnedSharedConfig::new(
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
    MysqlPinnedSkillRepository::open_shared(config(r)).unwrap()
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
fn birth(
    store: &MysqlPinnedSkillRepository,
    who: u64,
    name: &[u8],
    job: u8,
    branch: u32,
) -> ValidatedNativePinnedSkillPayload {
    let service = MysqlNativeCreation5Service::new(store);
    let host = service
        .observe_trusted_character_list(realm(10001), PROFILE, owner(who))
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
        panic!("actual SQL C5");
    };
    let receipt = done.receipt();
    let mut ack = vec![1];
    ack.extend(receipt.roster_index().to_le_bytes());
    ack.extend((name.len() as u32).to_le_bytes());
    ack.extend(name);
    assert_eq!(done.parts().ack().encode(), ack);
    assert_eq!(receipt.account().wallet, host.account().wallet);
    assert_eq!(receipt.role().identity().name.raw(), name);
    assert_eq!(done.parts().roster().capacity(), 50);
    assert_eq!(
        receipt.live_roster(),
        &store
            .observe_native_roster(realm(10001), PROFILE, owner(who))
            .unwrap()
    );
    assert_eq!(
        done.parts().roster().rows()[usize::from(receipt.roster_index())].raw_name(),
        name
    );
    receipt.role().clone()
}
fn town(role: &ValidatedNativePinnedSkillPayload) -> SyntheticSqlPinnedTownObservation {
    SyntheticSqlPinnedTownObservation {
        realm: realm(10001),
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
fn assert_learned(role: &ValidatedNativePinnedSkillPayload) {
    assert_eq!(role.identity().name.raw(), CJK);
    assert_eq!(
        (
            role.identity().birth_career.job(),
            role.identity().birth_career.branch()
        ),
        (9, 0)
    );
    assert_eq!(role.birth().profile().progression().total_exp(), 0);
    assert!(role.tutorial_finished());
    assert_eq!(
        (
            role.live_progression().level(),
            role.live_progression().total_exp()
        ),
        (2, 1000)
    );
    let skill = role.live_skill179().unwrap();
    assert_eq!(
        (
            skill.paid_sp(),
            skill.available_sp(),
            skill.scope().revision
        ),
        (10, 20, 1)
    );
    assert_eq!(
        skill
            .skills()
            .iter()
            .find(|row| row.id == 179)
            .unwrap()
            .rank,
        1
    );
    assert_eq!(
        (role.revision(), role.live_starter().scope().revision),
        (4, 1)
    );
    assert_eq!(
        role.live_starter().instances()[0].position,
        BirthEquipmentPosition::Bag(3)
    );
    assert!(role.raw_accepted_quests().is_empty() && role.raw_completed_quests().is_empty());
}

#[test]
#[ignore = "requires independent schema10 pristine synthetic fixture"]
fn mysql_pinned_native_shared_document_contract() {
    let store = open(10001);
    let r = realm(10001);
    let service = MysqlNativeCreation5Service::new(&store);
    let initial = store.observe_account(r, PROFILE, owner(1)).unwrap();
    let fresh = store.observe_shared_document(r, PROFILE).unwrap();
    assert_eq!(fresh.revision(), Rev::FreshAbsent);
    assert!(fresh.document().is_none());
    let host = service
        .observe_trusted_character_list(r, PROFILE, owner(1))
        .unwrap();
    assert_eq!(
        service
            .create(owner(1), &host, &c5_body(CJK, 9, 1, false), NOW)
            .err(),
        Some(C5E::Storage(E::SharedDocumentUninitialized))
    );
    assert_eq!(
        store
            .issue_ordinary_selection_list(owner(1), &host, 22)
            .err(),
        Some(S4::Storage(E::SharedDocumentUninitialized))
    );
    assert_eq!(
        store.save_closed_shared_document(&fresh).err(),
        Some(E::SharedDocumentUninitialized)
    );
    assert_eq!(
        store.observe_account(r, PROFILE, owner(1)).unwrap(),
        initial
    );
    let created = store.commit_shared_genesis(&fresh).unwrap();
    assert_eq!(created.old_revision(), Rev::FreshAbsent);
    assert_eq!(created.observation().revision(), Rev::Present(nz(1)));
    assert_eq!(
        created.observation().document().unwrap().canonical_bytes(),
        CANONICAL
    );
    assert_eq!(
        store.commit_shared_genesis(&fresh).err(),
        Some(E::SharedDocumentStale)
    );
    assert_eq!(
        store.observe_account(r, PROFILE, owner(1)).unwrap(),
        initial
    );
    // Independently opened repository handles, each with its real prior
    // observation, compete on the same actual document CAS revision.
    let other = open(10001);
    let a = store.observe_shared_document(r, PROFILE).unwrap();
    let b = other.observe_shared_document(r, PROFILE).unwrap();
    assert_eq!(
        other.save_closed_shared_document(&a).err(),
        Some(E::WrongRepository)
    );
    let gate = Barrier::new(2);
    let results = thread::scope(|scope| {
        let one = scope.spawn(|| {
            gate.wait();
            store
                .save_closed_shared_document(&a)
                .map(|v| v.observation().revision())
        });
        let two = scope.spawn(|| {
            gate.wait();
            other
                .save_closed_shared_document(&b)
                .map(|v| v.observation().revision())
        });
        [one.join().unwrap(), two.join().unwrap()]
    });
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Ok(Rev::Present(nz(2))))
            .count(),
        1
    );
    assert_eq!(
        results
            .iter()
            .filter(|r| **r == Err(E::SharedDocumentStale))
            .count(),
        1
    );
    assert_eq!(
        store
            .observe_shared_document(r, PROFILE)
            .unwrap()
            .revision(),
        Rev::Present(nz(2))
    );
    assert_eq!(
        store.observe_account(r, PROFILE, owner(1)).unwrap(),
        initial
    );

    // Real invalid, initialized-missing and explicit rollback fixtures;
    // none may manufacture an empty document or change its realm.
    for (number, error) in [
        (10002, E::SharedDocumentMissing),
        (
            10003,
            E::SharedDocument(NativeSharedDocumentError::UnsupportedCanonicalDocument),
        ),
        (
            10004,
            E::SharedDocument(NativeSharedDocumentError::UnsupportedCanonicalDocument),
        ),
        (
            10005,
            E::SharedDocument(NativeSharedDocumentError::UnsupportedCanonicalDocument),
        ),
        (10006, E::SharedDocumentInvalidState),
        (
            10009,
            E::SharedDocument(NativeSharedDocumentError::UnsupportedCanonicalDocument),
        ),
    ] {
        let invalid = open(number);
        let before = invalid
            .observe_account(realm(number), PROFILE, owner(1))
            .unwrap();
        assert_eq!(
            invalid
                .observe_shared_document(realm(number), PROFILE)
                .err(),
            Some(error)
        );
        let svc = MysqlNativeCreation5Service::new(&invalid);
        let selected = svc
            .observe_trusted_character_list(realm(number), PROFILE, owner(1))
            .unwrap();
        assert_eq!(
            invalid
                .issue_ordinary_selection_list(owner(1), &selected, 22)
                .err(),
            Some(S4::Storage(error))
        );
        assert_eq!(
            svc.create(owner(1), &selected, &c5_body(b"NoWrite", 0, 0, false), NOW)
                .err(),
            Some(C5E::Storage(error))
        );
        assert_eq!(
            invalid
                .observe_account(realm(number), PROFILE, owner(1))
                .unwrap(),
            before
        );
    }
    assert_eq!(
        MysqlPinnedSkillRepository::open_shared(config(10008)).err(),
        Some(E::ProfileMismatch)
    );
    let rollback = open(10007);
    let rollback_before = rollback
        .observe_account(realm(10007), PROFILE, owner(1))
        .unwrap();
    let rollback_fresh = rollback
        .observe_shared_document(realm(10007), PROFILE)
        .unwrap();
    assert_eq!(
        rollback.commit_shared_genesis(&rollback_fresh).err(),
        Some(E::Unavailable)
    );
    let unchanged = rollback
        .observe_shared_document(realm(10007), PROFILE)
        .unwrap();
    assert_eq!(unchanged.revision(), Rev::FreshAbsent);
    assert!(unchanged.document().is_none());
    assert_eq!(
        rollback
            .observe_account(realm(10007), PROFILE, owner(1))
            .unwrap(),
        rollback_before
    );

    let one = birth(&store, 1, CJK, 9, 1);
    let two = birth(&store, 2, NON_BMP, 10, 1);
    assert_eq!((one.identity().id, two.identity().id), (id(100), id(101)));
    assert_eq!(one.identity().birth_career.branch(), 0);
    assert_eq!(two.identity().birth_career.branch(), 0);
    let old_host = service
        .observe_trusted_character_list(r, PROFILE, owner(1))
        .unwrap();
    let old_list = store
        .issue_ordinary_selection_list(owner(1), &old_host, 22)
        .unwrap();
    assert_eq!(
        old_list.shared_document_revision(),
        Some(Rev::Present(nz(2)))
    );
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &old_list, 0)
            .unwrap()
            .role(),
        &one
    );
    let mut session = store
        .start_pinned_tutorial(
            owner(1),
            MysqlPinnedSkillTutorialStart {
                realm: r,
                profile_id: PROFILE.into(),
                character: one.identity().id,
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
    let skill_selection = store
        .select_skill179_role(owner(1), &session, town(grown))
        .unwrap();
    let skill = store
        .commit_skill179(
            owner(1),
            &mut session,
            &skill_selection,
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
                character: one.identity().id,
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
    assert_learned(moved.role());
    assert_eq!(moved.role().birth(), one.birth());
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &old_list, 0)
            .err(),
        Some(S4::StaleSelection)
    );
    let host = service
        .observe_trusted_character_list(r, PROFILE, owner(1))
        .unwrap();
    let issued = store
        .issue_ordinary_selection_list(owner(1), &host, 22)
        .unwrap();
    let admission = store
        .observe_selection_admission(owner(1), &issued, 0)
        .unwrap();
    assert!(admission.belongs_to(&issued));
    assert_eq!(admission.role(), moved.role());
    assert_eq!(
        admission.shared_document_revision(),
        Some(Rev::Present(nz(2)))
    );
    assert_eq!(issued.snapshot().rows[0].level, 2);
    assert_eq!(issued.snapshot().rows[0].worn.len(), 5);
    let before_doc = store.observe_account(r, PROFILE, owner(1)).unwrap();
    assert_eq!(before_doc.world_revision, 106);
    // Actual doc-only CAS invalidates old pending proof independently of
    // unchanged current role/account/world; a fresh issue sees revision3.
    let seen = store.observe_shared_document(r, PROFILE).unwrap();
    let saved = store.save_closed_shared_document(&seen).unwrap();
    assert_eq!(saved.old_revision(), Rev::Present(nz(2)));
    assert_eq!(saved.observation().revision(), Rev::Present(nz(3)));
    assert_eq!(
        saved.observation().document().unwrap().canonical_bytes(),
        CANONICAL
    );
    assert_eq!(
        store.observe_account(r, PROFILE, owner(1)).unwrap(),
        before_doc
    );
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &issued, 0)
            .err(),
        Some(S4::StaleSelection)
    );
    let fresh_list = store
        .issue_ordinary_selection_list(owner(1), &host, 22)
        .unwrap();
    let pending = store
        .observe_selection_admission(owner(1), &fresh_list, 0)
        .unwrap();
    assert!(pending.belongs_to(&fresh_list));
    assert_eq!(
        pending.shared_document_revision(),
        Some(Rev::Present(nz(3)))
    );
    assert_eq!(pending.role(), moved.role());

    // Real second same-account C5 includes the older Lv2's current worn rows,
    // and its prior issued list becomes stale after the role publication.
    let next = birth(&store, 1, b"AfterDoc", 0, 0);
    assert_eq!(next.identity().id, id(102));
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &fresh_list, 0)
            .err(),
        Some(S4::StaleSelection)
    );
    let new_host = service
        .observe_trusted_character_list(r, PROFILE, owner(1))
        .unwrap();
    let final_list = store
        .issue_ordinary_selection_list(owner(1), &new_host, 22)
        .unwrap();
    assert_eq!(final_list.snapshot().rows.len(), 2);
    assert_eq!(final_list.snapshot().rows[0].worn.len(), 5);
    assert_eq!(final_list.snapshot().rows[1].worn.len(), 6);
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &final_list, 0)
            .unwrap()
            .role(),
        moved.role()
    );
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &final_list, 1)
            .unwrap()
            .role(),
        &next
    );
    assert_eq!(
        store
            .observe_selection_admission(owner(2), &final_list, 0)
            .err(),
        Some(S4::WrongSelection)
    );
    assert_eq!(
        final_list.shared_document_revision(),
        Some(Rev::Present(nz(3)))
    );
    assert_eq!(
        store
            .observe_account(r, PROFILE, owner(1))
            .unwrap()
            .world_revision,
        107
    );
    println!("MYSQL84_V10_PINNED_NATIVE_SHARED_DOCUMENT_CONTRACT_PASS");
}

#[test]
#[ignore = "requires same schema10 fixture after actual mysqld restart"]
fn mysql_pinned_native_shared_document_restart() {
    let store = open(10001);
    let r = realm(10001);
    let doc = store.observe_shared_document(r, PROFILE).unwrap();
    assert_eq!(doc.revision(), Rev::Present(nz(3)));
    assert_eq!(doc.document().unwrap().canonical_bytes(), CANONICAL);
    let one = store.load_role(r, PROFILE, owner(1), id(100)).unwrap();
    let two = store.load_role(r, PROFILE, owner(2), id(101)).unwrap();
    let next = store.load_role(r, PROFILE, owner(1), id(102)).unwrap();
    assert_learned(&one);
    assert_eq!(two.identity().name.raw(), NON_BMP);
    assert_eq!(two.revision(), 0);
    assert_eq!(next.identity().name.raw(), b"AfterDoc");
    assert_eq!(next.revision(), 0);
    let svc = MysqlNativeCreation5Service::new(&store);
    let fresh = svc
        .observe_trusted_character_list(r, PROFILE, owner(1))
        .unwrap();
    let issued = store
        .issue_ordinary_selection_list(owner(1), &fresh, 22)
        .unwrap();
    assert_eq!(issued.shared_document_revision(), Some(Rev::Present(nz(3))));
    assert_eq!(issued.snapshot().rows[0].worn.len(), 5);
    let admission = store
        .observe_selection_admission(owner(1), &issued, 0)
        .unwrap();
    assert!(admission.belongs_to(&issued));
    assert_eq!(admission.role(), &one);
    assert_eq!(
        admission.shared_document_revision(),
        Some(Rev::Present(nz(3)))
    );
    assert_eq!(
        store
            .observe_selection_admission(owner(1), &issued, 1)
            .unwrap()
            .role(),
        &next
    );
    for (who, amount, rev, roster_rev) in [(1, 0, 7, 12), (2, i32::MAX, 8, 21), (5, 123, 10, 50)] {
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
            (amount, rev)
        );
    }
    let rollback = open(10007);
    assert_eq!(
        rollback
            .observe_shared_document(realm(10007), PROFILE)
            .unwrap()
            .revision(),
        Rev::FreshAbsent
    );
    println!("MYSQL84_V10_PINNED_NATIVE_SHARED_DOCUMENT_RESTART_PASS");
}
