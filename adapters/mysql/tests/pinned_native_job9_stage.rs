//! Actual isolated MySQL schema12 authority, not production combat or live login.
#![cfg(unix)]
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    content_stage::{ContentStage, ContentStageError},
    native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    native_job9_tutorial_xp::TrustedJob9TutorialDeath,
    native_tutorial::{TutorialRoom, ordinary_tutorial},
};
use dof100_mysql_adapter::pinned_native_skill::{
    MysqlPinnedJob9CreationOutcome as C5, MysqlPinnedJob9CurrentRole,
    MysqlPinnedJob9StageRepository as Repo, MysqlPinnedSkillError as E,
    SyntheticMysqlPinnedStageConfig, SyntheticSqlJob9TutorialSession,
};
use dof100_server::HostContentStageConfig;
use dof100_storage::{
    native_pinned_job9_tutorial_codec::TrustedJob9TutorialLoad,
    native_shared_document::NativeSharedDocumentRevision,
};
use std::{ffi::OsStr, num::NonZeroU64, path::PathBuf, sync::Barrier, thread};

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
fn stage(value: Option<&str>) -> HostContentStageConfig {
    HostContentStageConfig::parse(value.map(OsStr::new)).unwrap()
}
fn config(r: u64, value: Option<&str>) -> SyntheticMysqlPinnedStageConfig {
    let hex = std::env::var("DOF100_MYSQL_TEST_MARKER").expect("schema12 disposable marker");
    assert_eq!(hex.len(), 32);
    let mut marker = [0; 16];
    for (i, byte) in marker.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap();
    }
    SyntheticMysqlPinnedStageConfig::new(
        &PathBuf::from(std::env::var("DOF100_MYSQL_TEST_SOCKET_DIR").expect("isolated socket")),
        std::env::var("DOF100_MYSQL_TEST_PASSWORD").expect("isolated password"),
        nz(1),
        marker,
        realm(r),
        PROFILE,
        stage(value),
    )
    .unwrap()
}
fn open(r: u64, value: Option<&str>) -> Repo {
    Repo::open(config(r, value)).unwrap()
}
fn body(name: &[u8], job: u8) -> Vec<u8> {
    let mut body = vec![job];
    body.extend((name.len() as u32).to_le_bytes());
    body.extend(name);
    body.extend([0, 0, 255, 0]);
    body.extend(1u32.to_le_bytes());
    body
}
fn assert_entry(current: &MysqlPinnedJob9CurrentRole) {
    assert_eq!(current.entry_state().role_revision(), 0);
    assert_eq!(current.entry_state().role().fatigue().remaining(), 156);
    assert_eq!(current.entry_state().role().fatigue().limit(), 156);
    assert_eq!(current.entry_state().account_revision(), 0);
    assert!(current.entry_state().account().tutorial_flags().is_empty());
    assert!(current.entry_state().role().second_notices().is_empty());
    assert_eq!(
        current.shared_document_revision(),
        NativeSharedDocumentRevision::Present(nz(1))
    );
    assert_eq!(
        current.role().birth().profile().progression().total_exp(),
        0
    );
    assert_eq!(current.role().live_starter().scope().revision, 0);
    assert_eq!(
        current.role().live_starter().instances(),
        current.role().birth().items().instances()
    );
    assert_eq!(
        current.role().current_skills(),
        current.role().birth().profile().career().skills()
    );
    assert_eq!(current.role().current_skills().len(), 22);
    assert_eq!(current.role().current_skill_paid_sp(), 0);
    assert!(current.role().raw_accepted_quests().is_empty());
    assert!(current.role().raw_completed_quests().is_empty());
}
fn birth(store: &Repo, who: u64, name: &[u8]) -> MysqlPinnedJob9CurrentRole {
    let selected = store.observe_trusted_creation_list(owner(who)).unwrap();
    let C5::Committed(receipt) = store
        .create(owner(who), &selected, &body(name, 9), NOW)
        .unwrap()
    else {
        panic!("known C5");
    };
    let role = receipt.current().role();
    assert_eq!(role.identity().name.raw(), name);
    assert_eq!(role.identity().birth_career.branch(), 0);
    assert_eq!(role.revision(), 0);
    assert_eq!(role.live_progression().total_exp(), 0);
    assert!(role.ledger().is_none());
    let mut ack = vec![1, 0, 0];
    ack.extend((name.len() as u32).to_le_bytes());
    ack.extend(name);
    assert_eq!(receipt.parts().ack().encode(), ack);
    assert_eq!(
        receipt.live_roster(),
        &store.observe_native_roster(owner(who)).unwrap()
    );
    assert_eq!(
        receipt.current().account().wallet,
        selected.account().wallet
    );
    assert_entry(receipt.current());
    receipt.current().clone()
}
fn start(store: &Repo, who: u64, run: u64) -> SyntheticSqlJob9TutorialSession<'_> {
    let host = store.observe_trusted_creation_list(owner(who)).unwrap();
    let selection = store
        .observe_tutorial_selection(owner(who), &host, 0)
        .unwrap();
    let (session, receipt) = store
        .start_synthetic_tutorial(owner(who), &selection, nz(run))
        .unwrap();
    assert!(receipt.changes_state());
    assert_eq!(receipt.current().role().revision(), 1);
    assert_eq!(receipt.current().role().ledger().unwrap().revision(), 0);
    assert_eq!(receipt.progression(), None);
    session
}
fn load(store: &Repo, session: &mut SyntheticSqlJob9TutorialSession<'_>, room: &TutorialRoom) {
    let observation = TrustedJob9TutorialLoad {
        scope: session.scope(),
        expected_revision: session.local_revision(),
        map: room.map,
        x: room.x,
        y: room.y,
    };
    let r = store
        .observe_synthetic_loaded(session, observation)
        .unwrap();
    assert!(r.changes_state());
    assert_eq!(r.progression(), None);
    assert_eq!(r.completion(), None);
}
fn death(
    session: &SyntheticSqlJob9TutorialSession<'_>,
    map: u32,
    actor: u16,
) -> TrustedJob9TutorialDeath {
    TrustedJob9TutorialDeath {
        scope: session.scope(),
        expected_revision: session.local_revision(),
        map,
        actor,
    }
}
#[test]
#[ignore = "requires independent schema12 actual fixture"]
fn mysql_pinned_job9_stage_contract() {
    assert_eq!(
        Repo::open(config(12001, None)).err(),
        Some(E::StageMismatch)
    );
    let store = open(12001, Some("86"));
    let peer = open(12001, Some("86"));
    assert_eq!(
        store.observe_stage().unwrap().stage(),
        ContentStage::Level86
    );
    assert_eq!(store.observe_stage().unwrap().world_revision(), 100);
    assert_eq!(
        store.observe_trusted_creation_list(owner(1)).err(),
        Some(E::SharedDocumentUninitialized)
    );
    let doc = store.observe_shared_document().unwrap();
    assert_eq!(doc.revision(), NativeSharedDocumentRevision::FreshAbsent);
    store.commit_shared_genesis(&doc).unwrap();
    let selected = store.observe_trusted_creation_list(owner(1)).unwrap();
    assert_eq!(
        store
            .create(owner(1), &selected, &body(b"WrongJob", 10), NOW)
            .err(),
        Some(E::StageUnsupportedScope)
    );
    assert_eq!(
        store.observe_account(owner(1)).unwrap(),
        *selected.account()
    );
    // A different owner's real creation changes the realm version even
    // when this owner's wallet and roster were untouched.
    let stale_other_owner = peer.observe_trusted_creation_list(owner(2)).unwrap();
    let stale_stage = store.observe_stage().unwrap();
    let a = birth(&store, 1, CJK);
    let other_before = peer.observe_account(owner(2)).unwrap();
    assert_eq!(
        other_before.roster_revision,
        stale_other_owner.account().roster_revision
    );
    assert_eq!(other_before.wallet, stale_other_owner.account().wallet);
    assert_eq!(
        other_before.world_revision,
        stale_other_owner.account().world_revision + 1
    );
    assert_eq!(
        peer.create(owner(2), &stale_other_owner, &body(b"StaleCreate", 9), NOW)
            .err(),
        Some(E::StaleRole)
    );
    assert_eq!(peer.observe_account(owner(2)).unwrap(), other_before);
    assert_eq!(
        store.upgrade_stage(&stale_stage, stage(Some("86"))).err(),
        Some(E::StaleRole)
    );
    assert_eq!(store.observe_stage().unwrap().world_revision(), 101);
    let b = birth(&store, 2, NON_BMP);
    let c = birth(&store, 5, b"Rollback9");
    assert_eq!(
        (
            a.role().identity().id,
            b.role().identity().id,
            c.role().identity().id
        ),
        (id(100), id(101), id(102))
    );
    let original_birth = a.role().birth_bytes().to_vec();
    let route = ordinary_tutorial(9).unwrap();
    let mut session = start(&store, 1, 7);
    let mut count = 0;
    let mut first_observation = None;
    for room in route.rooms {
        load(&store, &mut session, room);
        for &actor in room.enemies {
            let event = death(&session, room.map, actor);
            if count == 0 {
                first_observation = Some(event);
            }
            let before = store.load_role(owner(1), id(100)).unwrap();
            let r = store.observe_synthetic_death(&mut session, event).unwrap();
            count += 1;
            let p = r.progression().unwrap();
            assert!(r.changes_state());
            assert_eq!(p.applied_character_exp, 78);
            assert_eq!(p.after.total_exp(), count * 78);
            assert_eq!(r.current().role().live_progression(), p.after);
            assert_eq!(
                r.current().account().world_revision,
                before.account().world_revision + 1
            );
            assert_eq!(r.current().role().revision(), before.role().revision() + 1);
            assert_eq!(r.current().role().tutorial_finished(), count == 16);
            assert_eq!(r.completion().is_some(), count == 16);
            assert_eq!(r.current().role().birth_bytes(), original_birth.as_slice());
            assert_entry(r.current());
            assert_eq!(store.load_role(owner(1), id(100)).unwrap(), *r.current());
            if count == 13 {
                assert_eq!((p.before.total_exp(), p.before.level()), (936, 1));
                assert_eq!((p.after.total_exp(), p.after.level()), (1014, 2));
                assert_eq!(p.natural_points_increase.sp, 30);
            }
            let current_event = death(&session, room.map, actor);
            let repeated = store
                .observe_synthetic_death(&mut session, current_event)
                .unwrap();
            assert!(!repeated.changes_state());
            assert_eq!(repeated.progression(), None);
            assert_eq!(repeated.completion(), None);
            assert_eq!(repeated.current(), r.current());
            assert!(store.observe_synthetic_death(&mut session, event).is_err());
            assert_eq!(store.load_role(owner(1), id(100)).unwrap(), *r.current());
        }
    }
    assert_eq!(count, 16);
    let complete = store.load_role(owner(1), id(100)).unwrap();
    assert_eq!(
        (
            complete.role().revision(),
            complete.role().live_progression().total_exp()
        ),
        (24, 1248)
    );
    assert_eq!(complete.role().live_progression().natural_points().sp, 30);
    assert_eq!(
        store
            .observe_c475_after_complete(&session)
            .unwrap()
            .applied_character_exp,
        0
    );
    assert_eq!(store.load_role(owner(1), id(100)).unwrap(), complete);
    assert!(
        store
            .observe_synthetic_death(&mut session, first_observation.unwrap())
            .is_err()
    );
    assert_eq!(store.load_role(owner(1), id(100)).unwrap(), complete);
    // Hold a still-fresh selection for another owner before independent
    // realm writes, to prove that a role revision alone is insufficient.
    let stale_host5 = store.observe_trusted_creation_list(owner(5)).unwrap();
    let stale_pick5 = store
        .observe_tutorial_selection(owner(5), &stale_host5, 0)
        .unwrap();
    // Independent repository handles cannot both start the same actual role.
    let host1 = store.observe_trusted_creation_list(owner(2)).unwrap();
    let host2 = peer.observe_trusted_creation_list(owner(2)).unwrap();
    let pick1 = store
        .observe_tutorial_selection(owner(2), &host1, 0)
        .unwrap();
    let pick2 = peer
        .observe_tutorial_selection(owner(2), &host2, 0)
        .unwrap();
    let gate = Barrier::new(2);
    let (one, two) = thread::scope(|s| {
        let a = s.spawn(|| {
            gate.wait();
            store.start_synthetic_tutorial(owner(2), &pick1, nz(8))
        });
        let b = s.spawn(|| {
            gate.wait();
            peer.start_synthetic_tutorial(owner(2), &pick2, nz(9))
        });
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_ne!(one.is_ok(), two.is_ok());
    let (active, mut partial) = match (one, two) {
        (Ok((session, _)), Err(E::StaleRole)) => (&store, session),
        (Err(E::StaleRole), Ok((session, _))) => (&peer, session),
        _ => panic!("one actual start only"),
    };
    load(active, &mut partial, &route.rooms[0]);
    load(active, &mut partial, &route.rooms[1]);
    let event = death(&partial, 61008, 401);
    let partial_result = active.observe_synthetic_death(&mut partial, event).unwrap();
    assert_eq!(
        partial_result
            .current()
            .role()
            .live_progression()
            .total_exp(),
        78
    );
    let mut bad = death(&partial, 61008, 402);
    bad.scope.run = nz(999);
    assert_eq!(
        active.observe_synthetic_death(&mut partial, bad).err(),
        Some(E::Job9WrongSession)
    );
    assert_eq!(
        active.load_role(owner(2), id(101)).unwrap(),
        *partial_result.current()
    );
    // The old completed session has a locally valid terminal actor/revision,
    // but another actual owner has since advanced the world. No old receipt
    // may be treated as current even for a purely idempotent event or C475.
    let current_one = store.load_role(owner(1), id(100)).unwrap();
    assert_eq!(current_one.role(), complete.role());
    assert_eq!(
        current_one.account().world_revision,
        complete.account().world_revision + 4
    );
    let old_terminal = death(&session, 61013, 401);
    assert_eq!(
        store
            .observe_synthetic_death(&mut session, old_terminal)
            .err(),
        Some(E::StaleRole)
    );
    assert_eq!(
        store.observe_c475_after_complete(&session).err(),
        Some(E::StaleRole)
    );
    assert_eq!(store.load_role(owner(1), id(100)).unwrap(), current_one);
    let before_five = store.load_role(owner(5), id(102)).unwrap();
    assert_eq!(before_five.role(), stale_pick5.current().role());
    assert_eq!(
        store
            .start_synthetic_tutorial(owner(5), &stale_pick5, nz(10))
            .err(),
        Some(E::StaleRole)
    );
    assert_eq!(store.load_role(owner(5), id(102)).unwrap(), before_five);
    // Real SQL trigger after role UPDATE rejects the world CAS at kill13.
    let mut rollback = start(&store, 5, 10);
    let mut count = 0;
    'rooms: for room in route.rooms {
        load(&store, &mut rollback, room);
        for &actor in room.enemies {
            let event = death(&rollback, room.map, actor);
            if count == 12 {
                let before = store.load_role(owner(5), id(102)).unwrap();
                assert_eq!(
                    (
                        before.role().revision(),
                        before.role().live_progression().total_exp(),
                        before.role().live_progression().level()
                    ),
                    (19, 936, 1)
                );
                let local = rollback.local_revision();
                assert_eq!(
                    store.observe_synthetic_death(&mut rollback, event).err(),
                    Some(E::Unavailable)
                );
                assert_eq!(rollback.local_revision(), local);
                assert_eq!(store.load_role(owner(5), id(102)).unwrap(), before);
                break 'rooms;
            }
            store.observe_synthetic_death(&mut rollback, event).unwrap();
            count += 1;
        }
    }
    assert_eq!(count, 12);
    assert_eq!(store.observe_stage().unwrap().world_revision(), 150);
    let observed = store.observe_stage().unwrap();
    let pre_upgrade_creation = store.observe_trusted_creation_list(owner(1)).unwrap();
    let pre_upgrade_role = store.load_role(owner(5), id(102)).unwrap();
    let same = store.upgrade_stage(&observed, stage(Some("86"))).unwrap();
    assert!(!same.changes_state());
    assert_eq!((same.stage_revision(), same.world_revision()), (0, 150));
    // Actual rollback of explicit stage upgrade in isolated other realm.
    let bad = open(12002, Some("90"));
    let bad_before = bad.observe_stage().unwrap();
    assert_eq!(
        bad.upgrade_stage(&bad_before, stage(Some("95"))).err(),
        Some(E::Unavailable)
    );
    let bad_after = bad.observe_stage().unwrap();
    assert_eq!(
        (
            bad_after.stage(),
            bad_after.stage_revision(),
            bad_after.world_revision()
        ),
        (ContentStage::Level90, 0, 1)
    );
    assert_eq!(
        bad.upgrade_stage(&bad_after, stage(Some("86"))).err(),
        Some(E::StagePolicy(ContentStageError::Downgrade))
    );
    assert_eq!(
        open(12003, Some("95")).observe_stage().unwrap().stage(),
        ContentStage::Level95
    );
    assert_eq!(
        open(12004, None).observe_stage().unwrap().stage(),
        ContentStage::Level100
    );
    // Two separate connections have the same actual stage observation; only
    // one monotonic upgrade commits. Old stage handles become unusable.
    let other = peer.observe_stage().unwrap();
    let gate = Barrier::new(2);
    let (up1, up2) = thread::scope(|s| {
        let a = s.spawn(|| {
            gate.wait();
            store.upgrade_stage(&observed, stage(Some("90")))
        });
        let b = s.spawn(|| {
            gate.wait();
            peer.upgrade_stage(&other, stage(Some("90")))
        });
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_ne!(up1.is_ok(), up2.is_ok());
    let changed = up1.or(up2).unwrap();
    assert!(changed.changes_state());
    assert_eq!(
        (
            changed.stage(),
            changed.stage_revision(),
            changed.world_revision()
        ),
        (ContentStage::Level90, 1, 151)
    );
    assert_eq!(
        store.observe_account(owner(1)).err(),
        Some(E::StageMismatch)
    );
    // A successful stage CAS invalidates actual pre-upgrade creation and
    // run anchors, even when the old event itself has valid actor/local rev.
    assert_eq!(
        store
            .create(
                owner(1),
                &pre_upgrade_creation,
                &body(b"StaleStage", 9),
                NOW
            )
            .err(),
        Some(E::StageMismatch)
    );
    let pending_death = death(&rollback, 61012, 402);
    assert_eq!(
        store
            .observe_synthetic_death(&mut rollback, pending_death)
            .err(),
        Some(E::StageMismatch)
    );
    let ninety = open(12001, Some("90"));
    let still_current = ninety.load_role(owner(5), id(102)).unwrap();
    assert_eq!(still_current.role(), pre_upgrade_role.role());
    assert_eq!(still_current.entry_state(), pre_upgrade_role.entry_state());
    assert_eq!(
        still_current.account().world_revision,
        pre_upgrade_role.account().world_revision + 1
    );
    assert_eq!(
        ninety
            .create(
                owner(1),
                &pre_upgrade_creation,
                &body(b"StaleStage", 9),
                NOW
            )
            .err(),
        Some(E::WrongRepository)
    );
    assert_eq!(ninety.load_role(owner(5), id(102)).unwrap(), still_current);
    let observed = ninety.observe_stage().unwrap();
    assert_eq!(
        ninety.upgrade_stage(&observed, stage(Some("86"))).err(),
        Some(E::StagePolicy(ContentStageError::Downgrade))
    );
    assert_eq!(
        ninety
            .upgrade_stage(&observed, stage(Some("95")))
            .unwrap()
            .world_revision(),
        152
    );
    let ninety_five = open(12001, Some("95"));
    assert_eq!(
        ninety_five
            .upgrade_stage(&ninety_five.observe_stage().unwrap(), stage(None))
            .unwrap()
            .world_revision(),
        153
    );
    let hundred = open(12001, None);
    assert_eq!(hundred.observe_stage().unwrap().stage_revision(), 3);
    assert_eq!(
        hundred.load_role(owner(1), id(100)).unwrap().role(),
        complete.role()
    );
    println!("MYSQL84_V12_PINNED_JOB9_STAGE_CONTRACT_PASS");
}

#[test]
#[ignore = "requires actual same schema12 fixture after MySQL restart"]
fn mysql_pinned_job9_stage_restart() {
    assert_eq!(
        Repo::open(config(12001, Some("86"))).err(),
        Some(E::StageMismatch)
    );
    let store = open(12001, None);
    let observed = store.observe_stage().unwrap();
    assert_eq!(
        (
            observed.stage(),
            observed.stage_revision(),
            observed.world_revision()
        ),
        (ContentStage::Level100, 3, 153)
    );
    for (who, role_id, exp, rev, done, name, wallet, wallet_rev, roster_rev) in [
        (1, 100, 1248, 24, true, CJK, 0, 7, 11),
        (2, 101, 78, 4, false, NON_BMP, i32::MAX, 8, 21),
        (5, 102, 936, 19, false, &b"Rollback9"[..], 123, 10, 51),
    ] {
        let current = store.load_role(owner(who), id(role_id)).unwrap();
        assert_eq!(current.role().identity().name.raw(), name);
        assert_eq!(
            (
                current.role().live_progression().total_exp(),
                current.role().revision(),
                current.role().tutorial_finished()
            ),
            (exp, rev, done)
        );
        assert_eq!(current.account().world_revision, 153);
        assert_eq!(current.account().roster_revision, roster_rev);
        assert_eq!(
            (
                current.account().wallet.unwrap().amount(),
                current.account().wallet.unwrap().revision()
            ),
            (wallet, wallet_rev)
        );
        assert_entry(&current);
        let host = store.observe_trusted_creation_list(owner(who)).unwrap();
        let selected = store
            .observe_tutorial_selection(owner(who), &host, 0)
            .unwrap();
        // Decoded historical run data cannot resume or mint a second run.
        assert!(
            store
                .start_synthetic_tutorial(owner(who), &selected, nz(99))
                .is_err()
        );
        assert_eq!(store.load_role(owner(who), id(role_id)).unwrap(), current);
    }
    assert_eq!(
        store.load_role(owner(2), id(100)).err(),
        Some(E::RoleNotFound)
    );
    println!("MYSQL84_V12_PINNED_JOB9_STAGE_RESTART_PASS");
}
