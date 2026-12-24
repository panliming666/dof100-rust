use dof100_domain::{
    AccountId, CharacterId, FatigueDay, ItemId,
    raid_admission::{
        RaidAdmission, RaidAdmissionError as E, RaidBagRow, RaidCalendar, RaidKind, RaidMemberId,
        RaidMemberView, RaidMode, RaidPhase, RaidQuota, RaidRunStatus, RaidTimer, RaidTimerError,
    },
};

const NOW: i64 = 1_798_099_200; // 2026-12-24 08:00 UTC
const SATURDAY_EDGE: i64 = 1_798_236_000; // 2026-12-25 22:00 UTC

fn calendar() -> RaidCalendar {
    RaidCalendar::from_unix_seconds(NOW)
}
fn bag(slot: u16, item: u64, quantity: u64, locked: bool) -> RaidBagRow {
    RaidBagRow {
        slot,
        item: ItemId::new(item).unwrap(),
        quantity,
        locked,
    }
}
fn member(id: u64, rows: &[RaidBagRow]) -> RaidMemberView<'_> {
    RaidMemberView {
        member: RaidMemberId {
            owner: AccountId::new(id).unwrap(),
            character: CharacterId::new(id).unwrap(),
        },
        level: 100,
        quota: RaidQuota::fresh(calendar()),
        bag: rows,
    }
}
fn prepare(kind: RaidKind, roster: &[RaidMemberView<'_>]) -> Result<RaidAdmission, E> {
    RaidAdmission::prepare(kind, roster, calendar())
}

macro_rules! original_mode {
    ($test:ident, $kind:ident, $mode:ident, $id:expr, $map:expr) => {
        #[test]
        fn $test() {
            let rows = [bag(65, $id, 2, false)];
            let roster = [member(1, &rows)];
            let admission = prepare(RaidKind::$kind, &roster).unwrap();
            let plan = admission
                .plan_first_entry(&roster, $map, calendar())
                .unwrap();
            assert!(
                admission
                    .candidate_modes()
                    .any(|mode| mode == RaidMode::$mode)
            );
            assert!(admission.initial_maps().contains(&$map));
            assert_eq!(plan.mode, RaidMode::$mode);
            assert_eq!(plan.debits.len(), 1);
            let debit = plan.debits[0];
            assert_eq!(debit.member, roster[0].member);
            assert_eq!(debit.item.get(), $id);
            assert_eq!(
                (debit.slot, debit.expected_quantity, debit.next_quantity),
                (65, 2, 1)
            );
            assert_eq!(debit.expected_quota, roster[0].quota);
            assert_eq!(debit.next_quota.daily_entries, 1);
            assert_eq!(debit.next_quota.weekly_clears, 0);
            assert_eq!(roster[0].bag[0].quantity, 2);
            assert_eq!(roster[0].quota.daily_entries, 0);
        }
    };
}
original_mode!(ozma_normal, Ozma, OzmaNormal, 490021188, 100000592);
original_mode!(ozma_guide, Ozma, OzmaGuide, 490021190, 400001551);
original_mode!(ozma_squad, Ozma, OzmaSquad, 490021190, 400001556);
original_mode!(sirocco_normal, Sirocco, SiroccoNormal, 10316036, 100000231);
original_mode!(sirocco_hard, Sirocco, SiroccoHard, 490018323, 100000343);
original_mode!(sirocco_guide, Sirocco, SiroccoGuide, 10316916, 100000387);
original_mode!(sirocco_squad, Sirocco, SiroccoSquad, 10316916, 100000447);

#[test]
fn ozma_normal_catalog_exact() {
    let rows = [bag(65, 490021188, 1, false)];
    let a = prepare(RaidKind::Ozma, &[member(1, &rows)]).unwrap();
    assert_eq!(
        a.initial_maps().into_iter().collect::<Vec<_>>(),
        [
            100000592, 100000593, 100000594, 100000595, 100000602, 100000604, 100000605, 100000606
        ]
    );
}
#[test]
fn ozma_same_price_shared_map_ambiguous() {
    let rows = [bag(65, 490021190, 1, false)];
    let roster = [member(1, &rows)];
    let a = prepare(RaidKind::Ozma, &roster).unwrap();
    assert_eq!(
        a.initial_maps().into_iter().collect::<Vec<_>>(),
        [400001551, 400001553, 400001556, 400001558]
    );
    assert_eq!(
        a.plan_first_entry(&roster, 100000593, calendar()),
        Err(E::AmbiguousMap)
    );
}
#[test]
fn ozma_different_price_shared_map_ambiguous() {
    let rows = [bag(65, 490021188, 1, false), bag(66, 490021190, 1, false)];
    let roster = [member(1, &rows)];
    let a = prepare(RaidKind::Ozma, &roster).unwrap();
    assert_eq!(
        a.plan_first_entry(&roster, 100000594, calendar()),
        Err(E::AmbiguousMap)
    );
    assert!(a.plan_first_entry(&roster, 100000592, calendar()).is_ok());
    assert!(a.plan_first_entry(&roster, 400001551, calendar()).is_ok());
}
#[test]
fn sirocco_normal_catalog_exact() {
    let rows = [bag(65, 10316036, 1, false)];
    let a = prepare(RaidKind::Sirocco, &[member(1, &rows)]).unwrap();
    assert_eq!(
        a.initial_maps().into_iter().collect::<Vec<_>>(),
        [100000231, 100000232, 100000233, 100000234]
    );
}
#[test]
fn sirocco_hard_catalog_exact() {
    let rows = [bag(65, 490018323, 1, false)];
    let a = prepare(RaidKind::Sirocco, &[member(1, &rows)]).unwrap();
    assert_eq!(
        a.initial_maps().into_iter().collect::<Vec<_>>(),
        [100000343, 100000344, 100000345, 100000346]
    );
}
#[test]
fn sirocco_single_ticket_two_unique_origins() {
    let rows = [bag(65, 10316916, 1, false)];
    let a = prepare(RaidKind::Sirocco, &[member(1, &rows)]).unwrap();
    assert_eq!(
        a.initial_maps().into_iter().collect::<Vec<_>>(),
        [100000387, 100000447]
    );
}
#[test]
fn wrong_raid_and_later_map_rejected() {
    let rows = [bag(65, 10316036, 1, false)];
    let roster = [member(1, &rows)];
    let a = prepare(RaidKind::Sirocco, &roster).unwrap();
    for map in [0, 100000592, 100000343, 100000269, 100000235] {
        assert_eq!(
            a.plan_first_entry(&roster, map, calendar()),
            Err(E::UnsupportedMap)
        );
    }
}
#[test]
fn missing_ticket_no_common_mode() {
    assert_eq!(
        prepare(RaidKind::Ozma, &[member(1, &[])]),
        Err(E::NoCommonMode)
    );
}
#[test]
fn wrong_ticket_no_common_mode() {
    let rows = [bag(65, 10316036, 1, false)];
    assert_eq!(
        prepare(RaidKind::Ozma, &[member(1, &rows)]),
        Err(E::NoCommonMode)
    );
}
#[test]
fn missing_level() {
    let rows = [bag(65, 10316036, 1, false)];
    let p = RaidMemberView {
        level: 99,
        ..member(1, &rows)
    };
    assert_eq!(prepare(RaidKind::Sirocco, &[p]), Err(E::InvalidLevel));
}
#[test]
fn invalid_high_level() {
    let rows = [bag(65, 10316036, 1, false)];
    let p = RaidMemberView {
        level: 101,
        ..member(1, &rows)
    };
    assert_eq!(prepare(RaidKind::Sirocco, &[p]), Err(E::InvalidLevel));
}
#[test]
fn locked_ticket_no_common_mode() {
    let rows = [bag(65, 10316036, 1, true)];
    assert_eq!(
        prepare(RaidKind::Sirocco, &[member(1, &rows)]),
        Err(E::NoCommonMode)
    );
}
#[test]
fn selects_lowest_unlocked_slot_not_input_order() {
    let rows = [
        bag(72, 10316036, 99, false),
        bag(65, 10316036, 1, true),
        bag(67, 10316036, 1, false),
    ];
    let roster = [member(1, &rows)];
    let a = prepare(RaidKind::Sirocco, &roster).unwrap();
    let plan = a.plan_first_entry(&roster, 100000231, calendar()).unwrap();
    assert_eq!((plan.debits[0].slot, plan.debits[0].next_quantity), (67, 0));
}
#[test]
fn invalid_reserved_slot() {
    let rows = [bag(2, 10316036, 1, false)];
    assert_eq!(
        prepare(RaidKind::Sirocco, &[member(1, &rows)]),
        Err(E::InvalidBag)
    );
}
#[test]
fn zero_quantity_rejected() {
    let rows = [bag(65, 10316036, 0, false)];
    assert_eq!(
        prepare(RaidKind::Sirocco, &[member(1, &rows)]),
        Err(E::InvalidBag)
    );
}
#[test]
fn duplicate_slots_even_with_distinct_items_rejected() {
    let rows = [bag(65, 10316036, 1, false), bag(65, 490018323, 1, false)];
    assert_eq!(
        prepare(RaidKind::Sirocco, &[member(1, &rows)]),
        Err(E::InvalidBag)
    );
}
#[test]
fn empty_roster_rejected() {
    assert_eq!(prepare(RaidKind::Sirocco, &[]), Err(E::InvalidRoster));
}
#[test]
fn duplicate_character_rejected() {
    let rows = [bag(65, 10316036, 1, false)];
    assert_eq!(
        prepare(RaidKind::Sirocco, &[member(1, &rows), member(1, &rows)]),
        Err(E::InvalidRoster)
    );
}
#[test]
fn duplicate_owner_rejected() {
    let rows = [bag(65, 10316036, 1, false)];
    let p = RaidMemberView {
        member: RaidMemberId {
            owner: AccountId::new(1).unwrap(),
            character: CharacterId::new(2).unwrap(),
        },
        ..member(2, &rows)
    };
    assert_eq!(
        prepare(RaidKind::Sirocco, &[member(1, &rows), p]),
        Err(E::InvalidRoster)
    );
}
#[test]
fn mixed_ticket_roster_rejected() {
    let normal = [bag(65, 10316036, 1, false)];
    let hard = [bag(65, 490018323, 1, false)];
    assert_eq!(
        prepare(RaidKind::Sirocco, &[member(1, &normal), member(2, &hard)]),
        Err(E::NoCommonMode)
    );
}
#[test]
fn single_player_price_rejects_two_members() {
    for (kind, item) in [(RaidKind::Sirocco, 10316916), (RaidKind::Ozma, 490021190)] {
        let rows = [bag(65, item, 1, false)];
        assert_eq!(
            prepare(kind, &[member(1, &rows), member(2, &rows)]),
            Err(E::NoCommonMode)
        );
    }
}
#[test]
fn actual_normal_member_capacity() {
    for (kind, item, max, map) in [
        (RaidKind::Ozma, 490021188, 12, 100000592),
        (RaidKind::Sirocco, 10316036, 16, 100000231),
        (RaidKind::Sirocco, 490018323, 16, 100000343),
    ] {
        let rows = [bag(65, item, 2, false)];
        let roster: Vec<_> = (1..=max).map(|id| member(id, &rows)).collect();
        let a = prepare(kind, &roster).unwrap();
        let plan = a.plan_first_entry(&roster, map, calendar()).unwrap();
        assert_eq!(plan.debits.len(), max as usize);
        assert!(plan.debits.iter().all(|debit| debit.next_quantity == 1));
        let mut over = roster;
        over.push(member(max + 1, &rows));
        assert_eq!(prepare(kind, &over), Err(E::NoCommonMode));
    }
}
#[test]
fn daily_quota_rejected() {
    let rows = [bag(65, 10316036, 1, false)];
    let mut p = member(1, &rows);
    p.quota.daily_entries = 1;
    assert_eq!(prepare(RaidKind::Sirocco, &[p]), Err(E::NoCommonMode));
}
#[test]
fn weekly_quota_rejected() {
    let rows = [bag(65, 490021188, 1, false)];
    let mut p = member(1, &rows);
    p.quota.weekly_clears = 2;
    assert_eq!(prepare(RaidKind::Ozma, &[p]), Err(E::NoCommonMode));
}
#[test]
fn hard_current_week_denied_but_normal_remains() {
    let rows = [bag(65, 490018323, 1, false), bag(66, 10316036, 1, false)];
    let mut p = member(1, &rows);
    p.quota.hard_clear_week = Some(calendar().week_start());
    let a = prepare(RaidKind::Sirocco, &[p]).unwrap();
    assert_eq!(
        a.candidate_modes().collect::<Vec<_>>(),
        [RaidMode::SiroccoNormal]
    );
}
#[test]
fn old_hard_receipt_is_not_current_week() {
    let rows = [bag(65, 490018323, 1, false)];
    let mut p = member(1, &rows);
    p.quota.hard_clear_week = Some(calendar().week_start() - 7);
    assert!(prepare(RaidKind::Sirocco, &[p]).is_ok());
}
#[test]
fn invalid_future_or_non_saturday_hard_stamp() {
    let rows = [bag(65, 490018323, 1, false)];
    for stamp in [calendar().week_start() + 7, calendar().week_start() - 1] {
        let mut p = member(1, &rows);
        p.quota.hard_clear_week = Some(stamp);
        assert_eq!(prepare(RaidKind::Sirocco, &[p]), Err(E::UnverifiedDates));
    }
}
#[test]
fn missing_dates_not_initialized_implicitly() {
    let rows = [bag(65, 490021188, 1, false)];
    let mut p = member(1, &rows);
    p.quota.day = None;
    assert_eq!(prepare(RaidKind::Ozma, &[p]), Err(E::UnverifiedDates));
    p.quota.day = Some(calendar().day());
    p.quota.week_start = None;
    assert_eq!(prepare(RaidKind::Ozma, &[p]), Err(E::UnverifiedDates));
}
#[test]
fn stale_or_future_dates_refused_not_reset() {
    let rows = [bag(65, 490021188, 1, false)];
    for delta in [-1, 1] {
        let mut p = member(1, &rows);
        p.quota.day = Some(FatigueDay::from_ordinal(calendar().day().ordinal() + delta));
        assert_eq!(prepare(RaidKind::Ozma, &[p]), Err(E::UnverifiedDates));
        p.quota.day = Some(calendar().day());
        p.quota.week_start = Some(calendar().week_start() + delta * 7);
        assert_eq!(prepare(RaidKind::Ozma, &[p]), Err(E::UnverifiedDates));
    }
}
#[test]
fn native_saturday_boundary() {
    let before = RaidCalendar::from_unix_seconds(SATURDAY_EDGE - 1);
    let exact = RaidCalendar::from_unix_seconds(SATURDAY_EDGE);
    assert_eq!(exact.day().ordinal(), before.day().ordinal() + 1);
    assert_eq!(exact.week_start(), before.week_start() + 7);
    assert_eq!(exact.week_start(), exact.day().ordinal());
}
#[test]
fn ordinary_daily_boundary_keeps_same_raid_week() {
    let before = RaidCalendar::from_unix_seconds(SATURDAY_EDGE + 86_400 - 1);
    let exact = RaidCalendar::from_unix_seconds(SATURDAY_EDGE + 86_400);
    assert_eq!(exact.day().ordinal(), before.day().ordinal() + 1);
    assert_eq!(exact.week_start(), before.week_start());
}
#[test]
fn calendar_extreme_times_safe() {
    for seconds in [i64::MIN, i64::MAX, -7200, 0] {
        let c = RaidCalendar::from_unix_seconds(seconds);
        assert_eq!(c.week_start().rem_euclid(7), 2);
        assert!((0..=6).contains(&(c.day().ordinal() - c.week_start())));
    }
}
#[test]
fn roster_revalidation_missing_or_reordered() {
    let rows = [bag(65, 10316036, 2, false)];
    let a = member(1, &rows);
    let b = member(2, &rows);
    let pass = prepare(RaidKind::Sirocco, &[a, b]).unwrap();
    assert_eq!(
        pass.plan_first_entry(&[a], 100000231, calendar()),
        Err(E::RosterChanged)
    );
    assert_eq!(
        pass.plan_first_entry(&[b, a], 100000231, calendar()),
        Err(E::RosterChanged)
    );
}
#[test]
fn roster_revalidation_replaced_owner() {
    let rows = [bag(65, 10316036, 2, false)];
    let p = member(1, &rows);
    let pass = prepare(RaidKind::Sirocco, &[p]).unwrap();
    let replaced = RaidMemberView {
        member: RaidMemberId {
            owner: AccountId::new(2).unwrap(),
            ..p.member
        },
        ..p
    };
    assert_eq!(
        pass.plan_first_entry(&[replaced], 100000231, calendar()),
        Err(E::RosterChanged)
    );
}
#[test]
fn roster_revalidation_lost_member_ticket() {
    let rows = [bag(65, 10316036, 2, false)];
    let a = member(1, &rows);
    let b = member(2, &rows);
    let pass = prepare(RaidKind::Sirocco, &[a, b]).unwrap();
    let lost = RaidMemberView { bag: &[], ..b };
    assert_eq!(
        pass.plan_first_entry(&[a, lost], 100000231, calendar()),
        Err(E::MissingTicket)
    );
    assert_eq!(rows[0].quantity, 2);
}
#[test]
fn roster_revalidation_ticket_locked() {
    let rows = [bag(65, 10316036, 2, false)];
    let p = member(1, &rows);
    let pass = prepare(RaidKind::Sirocco, &[p]).unwrap();
    let locked = [bag(65, 10316036, 2, true)];
    let changed = RaidMemberView { bag: &locked, ..p };
    assert_eq!(
        pass.plan_first_entry(&[changed], 100000231, calendar()),
        Err(E::MissingTicket)
    );
}
#[test]
fn roster_revalidation_level_changed() {
    let rows = [bag(65, 10316036, 2, false)];
    let p = member(1, &rows);
    let pass = prepare(RaidKind::Sirocco, &[p]).unwrap();
    assert_eq!(
        pass.plan_first_entry(&[RaidMemberView { level: 99, ..p }], 100000231, calendar()),
        Err(E::InvalidLevel)
    );
}
#[test]
fn replay_plan_does_not_consume_and_posted_quota_refuses() {
    let rows = [bag(65, 10316036, 2, false)];
    let p = member(1, &rows);
    let pass = prepare(RaidKind::Sirocco, &[p]).unwrap();
    let proposal = pass.plan_first_entry(&[p], 100000231, calendar()).unwrap();
    assert_eq!(
        pass.plan_first_entry(&[p], 100000231, calendar()).unwrap(),
        proposal
    );
    let after = [bag(65, 10316036, 1, false)];
    let projected = RaidMemberView {
        bag: &after,
        quota: proposal.debits[0].next_quota,
        ..p
    };
    assert_eq!(
        pass.plan_first_entry(&[projected], 100000231, calendar()),
        Err(E::QuotaExhausted)
    );
}
#[test]
fn prepared_admission_cannot_cross_date_boundary() {
    let rows = [bag(65, 10316036, 2, false)];
    let p = member(1, &rows);
    let pass = prepare(RaidKind::Sirocco, &[p]).unwrap();
    let after = RaidCalendar::from_unix_seconds(SATURDAY_EDGE);
    let refreshed = RaidMemberView {
        quota: RaidQuota::fresh(after),
        ..p
    };
    assert_eq!(
        pass.plan_first_entry(&[refreshed], 100000231, after),
        Err(E::UnverifiedDates)
    );
}

macro_rules! timer_duration {
    ($name:ident,$kind:ident,$phase:ident,$duration:expr) => {
        #[test]
        fn $name() {
            let timer =
                RaidTimer::from_trusted_phase(RaidKind::$kind, RaidPhase::$phase, NOW).unwrap();
            let start = timer.project(NOW, RaidRunStatus::Active).unwrap();
            assert_eq!(start.due_unix_seconds, (NOW + $duration) as u32);
            assert_eq!(start.remaining_seconds, $duration as u32);
            let last = timer
                .project(NOW + $duration - 1, RaidRunStatus::Active)
                .unwrap();
            assert_eq!(last.remaining_seconds, 1);
            assert_eq!(last.due_unix_seconds, start.due_unix_seconds);
            assert_eq!(
                timer
                    .project(NOW + $duration, RaidRunStatus::Active)
                    .unwrap()
                    .remaining_seconds,
                0
            );
            assert_eq!(timer.phase(), RaidPhase::$phase);
        }
    };
}
timer_duration!(ozma_first_timer, Ozma, First, 1800);
timer_duration!(ozma_rest_timer, Ozma, Rest, 300);
timer_duration!(ozma_second_timer, Ozma, Second, 1200);
timer_duration!(sirocco_first_timer, Sirocco, First, 2400);
timer_duration!(sirocco_rest_timer, Sirocco, Rest, 300);
timer_duration!(sirocco_second_timer, Sirocco, Second, 2400);

#[test]
fn timer_finished_failed_not_restarted() {
    let timer = RaidTimer::from_trusted_phase(RaidKind::Ozma, RaidPhase::First, NOW).unwrap();
    for status in [RaidRunStatus::Failed, RaidRunStatus::Finished] {
        let a = timer.project(NOW + 1, status).unwrap();
        let b = timer.project(NOW + 99, status).unwrap();
        assert_eq!(a, b);
        assert_eq!(a.remaining_seconds, 0);
        assert_eq!(a.due_unix_seconds, (NOW + 1800) as u32);
    }
}
#[test]
fn timer_clock_before_start_refused() {
    let timer = RaidTimer::from_trusted_phase(RaidKind::Ozma, RaidPhase::First, NOW).unwrap();
    assert_eq!(
        timer.project(NOW - 1, RaidRunStatus::Active),
        Err(RaidTimerError::ClockBeforeStart)
    );
}
#[test]
fn timer_invalid_time_and_overflow() {
    assert_eq!(
        RaidTimer::from_trusted_phase(RaidKind::Ozma, RaidPhase::Rest, -1),
        Err(RaidTimerError::InvalidUnixTime)
    );
    assert_eq!(
        RaidTimer::from_trusted_phase(RaidKind::Ozma, RaidPhase::Rest, i64::from(u32::MAX) + 1),
        Err(RaidTimerError::InvalidUnixTime)
    );
    assert_eq!(
        RaidTimer::from_trusted_phase(RaidKind::Ozma, RaidPhase::Rest, i64::from(u32::MAX) - 299),
        Err(RaidTimerError::DeadlineOverflow)
    );
}
#[test]
fn timer_future_observation_is_zero_not_wrap() {
    let timer = RaidTimer::from_trusted_phase(RaidKind::Sirocco, RaidPhase::Second, NOW).unwrap();
    assert_eq!(
        timer
            .project(i64::MAX, RaidRunStatus::Active)
            .unwrap()
            .remaining_seconds,
        0
    );
}
