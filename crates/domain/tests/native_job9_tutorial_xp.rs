use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_fresh_role::plan_native_fresh_role,
    native_job9_tutorial_xp::{
        NATIVE_JOB9_TUTORIAL_LEDGER_BYTES, NativeJob9TutorialScope, NativeJob9TutorialXpError as E,
        NativeJob9TutorialXpLedger, TrustedJob9TutorialDeath,
    },
    native_level_progression::OriginalLevelXp,
    native_tutorial::ordinary_tutorial,
};
use std::num::NonZeroU64;

fn scope() -> NativeJob9TutorialScope {
    NativeJob9TutorialScope {
        realm: NativeRealmKey::new(NonZeroU64::MIN),
        owner: AccountId::new(3).unwrap(),
        character: CharacterId::new(19).unwrap(),
        run: NonZeroU64::new(52).unwrap(),
    }
}
fn evidence(ledger: &NativeJob9TutorialXpLedger, map: u32, actor: u16) -> TrustedJob9TutorialDeath {
    TrustedJob9TutorialDeath {
        scope: ledger.scope(),
        expected_revision: ledger.revision(),
        map,
        actor,
    }
}

/// Values from the actual isolated MySQL C# job159872911429 tutorial trace, not assumed
/// from the fixed floor. Every current map/actor is scoped, and current XP is external.
#[test]
fn actual_16_kill_oracle_experience_level_natural_sp_and_terminal_candidate() {
    let birth = plan_native_fresh_role(9, 0, 1798169115).unwrap();
    let mut current = OriginalLevelXp::level_one();
    let mut ledger = NativeJob9TutorialXpLedger::start(scope(), &birth, current, false).unwrap();
    let route = ordinary_tutorial(9).unwrap();
    let expected_xp = [
        78, 156, 234, 312, 390, 468, 546, 624, 702, 780, 858, 936, 1014, 1092, 1170, 1248,
    ];
    let mut completed = 0;
    let mut count = 0;
    for (index, room) in route.rooms.iter().enumerate() {
        ledger = ledger
            .plan_loaded(
                scope(),
                ledger.revision(),
                current,
                room.map,
                room.x,
                room.y,
            )
            .unwrap();
        assert_eq!(ledger.loaded_room(), Some(*room));
        assert_eq!(ledger.revision(), (index + 1 + count) as u64);
        verify_same_room_replay(&ledger, current, room);
        for &actor in room.enemies {
            let plan = ledger
                .plan_observed_death(evidence(&ledger, room.map, actor), current)
                .unwrap();
            let progress = plan.progression().unwrap();
            assert_eq!(progress.before, current);
            assert_eq!(progress.applied_character_exp, 78);
            current = progress.after;
            assert_eq!(current.total_exp(), expected_xp[count]);
            let level = if count < 12 { 1 } else { 2 };
            assert_eq!(current.level(), level);
            assert_eq!(current.natural_points().sp, if level == 1 { 0 } else { 30 });
            assert_eq!(current.natural_points().tp, 0);
            assert_eq!(
                progress.natural_points_increase.sp,
                if count == 12 { 30 } else { 0 }
            );
            if let Some(candidate) = plan.completion() {
                completed += 1;
                assert_eq!(count, 15);
                assert_eq!(candidate.scope(), scope());
                assert_eq!(candidate.revision(), 23);
            } else {
                assert_ne!(count, 15);
            }
            ledger = plan.next().clone();
            count += 1;
            let encoded = ledger.encode_canonical();
            assert_eq!(encoded.len(), NATIVE_JOB9_TUTORIAL_LEDGER_BYTES);
            assert_eq!(
                NativeJob9TutorialXpLedger::decode_canonical(&encoded, scope(), &birth, current)
                    .unwrap(),
                ledger
            );
            // Re-observed duplicate at current revision produces no new XP or terminal marker.
            let replay = ledger
                .plan_observed_death(evidence(&ledger, room.map, actor), current)
                .unwrap();
            assert_eq!(replay.next(), &ledger);
            assert_eq!(replay.progression(), None);
            assert_eq!(replay.completion(), None);
            verify_same_room_replay(&ledger, current, room);
        }
    }
    assert_eq!(count, 16);
    assert_eq!(completed, 1);
    assert_eq!(ledger.credited_count(), 16);
    assert_eq!(ledger.killed_mask(), u16::MAX);
    assert!(ledger.is_complete());
    let floor = ledger
        .plan_c475_after_complete(scope(), ledger.revision(), current)
        .unwrap();
    assert_eq!(floor.applied_character_exp, 0);
    assert_eq!(floor.before, floor.after);
    assert_eq!(floor.after.total_exp(), 1248);
    assert_eq!(ledger.revision(), 23);
    assert_eq!(
        NativeJob9TutorialXpLedger::start(scope(), &birth, current, true),
        Err(E::AlreadyComplete)
    );
}

#[test]
fn wrong_career_scope_stale_actor_and_room_progress_never_change_ledger() {
    let birth = plan_native_fresh_role(9, 0, 1798169115).unwrap();
    let current = OriginalLevelXp::level_one();
    let wrong = plan_native_fresh_role(10, 0, 1798169115).unwrap();
    assert_eq!(
        NativeJob9TutorialXpLedger::start(scope(), &wrong, current, false),
        Err(E::WrongCareer)
    );
    let ledger = NativeJob9TutorialXpLedger::start(scope(), &birth, current, false).unwrap();
    assert_eq!(
        ledger.plan_observed_death(evidence(&ledger, 61008, 401), current),
        Err(E::WrongRoom)
    );
    assert_eq!(
        ledger.plan_loaded(scope(), 0, current, 61008, 1, 0),
        Err(E::WrongRoom)
    );
    assert_eq!(
        ledger.plan_loaded(scope(), 0, current, 61007, 1, 0),
        Err(E::WrongRoom)
    );
    let ledger = ledger
        .plan_loaded(scope(), 0, current, 61007, 0, 0)
        .unwrap();
    let ledger = ledger
        .plan_loaded(scope(), 1, current, 61008, 1, 0)
        .unwrap();
    assert_eq!(
        ledger.plan_loaded(scope(), 2, current, 61009, 2, 0),
        Err(E::RoomNotCleared)
    );
    assert_eq!(
        ledger.plan_observed_death(evidence(&ledger, 61009, 401), current),
        Err(E::WrongRoom)
    );
    assert_eq!(
        ledger.plan_observed_death(evidence(&ledger, 61008, 403), current),
        Err(E::UnknownActor)
    );
    let mut bad = evidence(&ledger, 61008, 401);
    bad.scope.run = NonZeroU64::new(53).unwrap();
    assert_eq!(ledger.plan_observed_death(bad, current), Err(E::WrongScope));
    let saved = evidence(&ledger, 61008, 401);
    let plan = ledger.plan_observed_death(saved, current).unwrap();
    let after = plan.progression().unwrap().after;
    let next = plan.next();
    assert_eq!(next.plan_observed_death(saved, after), Err(E::Stale));
    assert_eq!(
        next.plan_observed_death(evidence(next, 61008, 402), current),
        Err(E::InconsistentExperience)
    );
    assert_eq!(
        next.plan_c475_after_complete(scope(), next.revision(), after),
        Err(E::NotComplete)
    );
    assert_eq!(ledger.credited_count(), 0);
    assert_eq!(next.credited_count(), 1);
}

#[test]
fn canonical_j9t1_scope_mask_cursor_and_external_xp_are_strict() {
    let birth = plan_native_fresh_role(9, 0, 1798169115).unwrap();
    let current = OriginalLevelXp::level_one();
    let ledger = NativeJob9TutorialXpLedger::start(scope(), &birth, current, false)
        .unwrap()
        .plan_loaded(scope(), 0, current, 61007, 0, 0)
        .unwrap()
        .plan_loaded(scope(), 1, current, 61008, 1, 0)
        .unwrap();
    let plan = ledger
        .plan_observed_death(evidence(&ledger, 61008, 401), current)
        .unwrap();
    let current = plan.progression().unwrap().after;
    let valid = plan.next().encode_canonical();
    assert_eq!(&valid[..4], b"J9T1");
    assert_eq!(valid[36], 1);
    assert_eq!(&valid[37..39], &[1, 0]);
    assert_eq!(&valid[39..47], &3_u64.to_le_bytes());
    assert_eq!(
        NativeJob9TutorialXpLedger::decode_canonical(&valid, scope(), &birth, current).unwrap(),
        *plan.next()
    );
    for end in 0..valid.len() {
        assert!(
            NativeJob9TutorialXpLedger::decode_canonical(&valid[..end], scope(), &birth, current)
                .is_err()
        );
    }
    let mut too_long = valid.to_vec();
    too_long.push(0);
    assert!(
        NativeJob9TutorialXpLedger::decode_canonical(&too_long, scope(), &birth, current).is_err()
    );
    let mut wrong_scope = scope();
    wrong_scope.owner = AccountId::new(4).unwrap();
    assert_eq!(
        NativeJob9TutorialXpLedger::decode_canonical(&valid, wrong_scope, &birth, current),
        Err(E::WrongScope)
    );
    let mut bad = valid;
    bad[36] = 7;
    assert_eq!(
        NativeJob9TutorialXpLedger::decode_canonical(&bad, scope(), &birth, current),
        Err(E::InvalidLedger)
    );
    let mut bad = valid;
    bad[37] = 4; // future-room bit
    assert_eq!(
        NativeJob9TutorialXpLedger::decode_canonical(&bad, scope(), &birth, current),
        Err(E::InvalidLedger)
    );
    let mut bad = valid;
    bad[36] = 2; // earlier room not fully cleared
    assert_eq!(
        NativeJob9TutorialXpLedger::decode_canonical(&bad, scope(), &birth, current),
        Err(E::InvalidLedger)
    );
    let mut bad = valid;
    bad[39] = 9;
    assert_eq!(
        NativeJob9TutorialXpLedger::decode_canonical(&bad, scope(), &birth, current),
        Err(E::InvalidLedger)
    );
    assert_eq!(
        NativeJob9TutorialXpLedger::decode_canonical(
            &valid,
            scope(),
            &birth,
            OriginalLevelXp::level_one()
        ),
        Err(E::InconsistentExperience)
    );
}

fn verify_same_room_replay(
    ledger: &NativeJob9TutorialXpLedger,
    actual_xp: OriginalLevelXp,
    room: &dof100_domain::native_tutorial::TutorialRoom,
) {
    assert_eq!(
        ledger
            .plan_loaded(
                scope(),
                ledger.revision(),
                actual_xp,
                room.map,
                room.x,
                room.y,
            )
            .unwrap(),
        *ledger
    );
    assert_eq!(
        ledger.plan_loaded(
            scope(),
            ledger.revision() - 1,
            actual_xp,
            room.map,
            room.x,
            room.y,
        ),
        Err(E::Stale)
    );
    assert_eq!(
        ledger.plan_loaded(
            scope(),
            ledger.revision(),
            actual_xp,
            room.map,
            room.x,
            room.y + 1,
        ),
        Err(E::WrongRoom)
    );
    let mut wrong = scope();
    wrong.run = NonZeroU64::new(53).unwrap();
    assert_eq!(
        ledger.plan_loaded(
            wrong,
            ledger.revision(),
            actual_xp,
            room.map,
            room.x,
            room.y,
        ),
        Err(E::WrongScope)
    );
    if actual_xp != OriginalLevelXp::level_one() {
        assert_eq!(
            ledger.plan_loaded(
                scope(),
                ledger.revision(),
                OriginalLevelXp::level_one(),
                room.map,
                room.x,
                room.y,
            ),
            Err(E::InconsistentExperience)
        );
    }
}
