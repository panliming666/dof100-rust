use dof100_domain::{
    FatigueDay,
    native_entry_state::{
        NativeEntryAccountState, NativeEntryPhasePlan, NativeEntryRoleState,
        NativeEntryStateError as E, NativeLegacyEntryPerks,
    },
    native_fresh_role::plan_native_fresh_role,
};

#[test]
fn all_77_original_births_start_current_fatigue_and_separate_account_flags() {
    let counts = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
    let account = NativeEntryAccountState::fresh();
    let mut verified = 0;
    for (job, count) in counts.into_iter().enumerate() {
        for branch in 0..count {
            let profile = plan_native_fresh_role(job as u8, branch, 1798169115).unwrap();
            let state = NativeEntryRoleState::from_birth(&profile);
            let fatigue = state.fatigue();
            assert_eq!(
                (fatigue.limit(), fatigue.remaining(), fatigue.used()),
                (156, 156, 0)
            );
            assert_eq!(fatigue.day(), Some(profile.fatigue_day()));
            assert_eq!(fatigue.consumed_entries().count(), 0);
            assert_eq!(state.refresh_count(), 0);
            assert!(state.second_notices().is_empty());
            assert!(account.tutorial_flags().is_empty());
            assert_eq!(account.revision(), 0);
            assert_eq!(
                NativeEntryRoleState::validate_closed(
                    &profile,
                    profile.fatigue_day(),
                    156,
                    156,
                    0,
                    &[]
                )
                .unwrap(),
                state
            );
            verified += 1;
        }
    }
    assert_eq!(verified, 77);
}

#[test]
fn original_06_china_anchor_and_pre_post_refresh_are_not_conflated() {
    let profile = plan_native_fresh_role(9, 0, 79_199).unwrap();
    let state = NativeEntryRoleState::from_birth(&profile);
    let account = NativeEntryAccountState::fresh();
    let perks = NativeLegacyEntryPerks::closed_absent_launcher();
    let same = NativeEntryPhasePlan::prepare(
        &state,
        account,
        perks,
        FatigueDay::from_unix_seconds(79_199),
    )
    .unwrap();
    assert!(!same.refresh_changes_state());
    let next = NativeEntryPhasePlan::prepare(
        &state,
        account,
        perks,
        FatigueDay::from_unix_seconds(79_200),
    )
    .unwrap();
    assert!(next.refresh_changes_state());
    assert_eq!(next.pre_ack(), &state);
    assert_eq!(
        next.pre_ack().fatigue().day(),
        Some(FatigueDay::from_ordinal(0))
    );
    assert_eq!(
        next.post_refresh().fatigue().day(),
        Some(FatigueDay::from_ordinal(1))
    );
    assert_eq!(next.post_refresh().refresh_count(), 1);
    assert_eq!(next.post_refresh().fatigue().remaining(), 156);
    assert_eq!(
        next.post_refresh()
            .plan_daily_refresh(FatigueDay::from_ordinal(0))
            .unwrap(),
        *next.post_refresh()
    );
    let skipped = next
        .post_refresh()
        .plan_daily_refresh(FatigueDay::from_ordinal(10))
        .unwrap();
    assert_eq!(skipped.refresh_count(), 2);
    assert_eq!(
        NativeEntryRoleState::validate_closed(
            &profile,
            FatigueDay::from_ordinal(10),
            156,
            156,
            2,
            &[]
        )
        .unwrap(),
        skipped
    );
    assert_eq!(next.account(), account);
    assert_eq!(next.perks(), perks);
    assert_eq!(state.refresh_count(), 0);
}

#[test]
fn unknown_non_pristine_values_and_inconsistent_day_counters_are_not_migrated() {
    let profile = plan_native_fresh_role(10, 0, 79_199).unwrap();
    let birth = profile.fatigue_day();
    let day = FatigueDay::from_ordinal(1);
    assert_eq!(
        NativeEntryRoleState::validate_closed(&profile, birth, 156, 155, 0, &[]),
        Err(E::UnsupportedClosedRole)
    );
    assert_eq!(
        NativeEntryRoleState::validate_closed(&profile, birth, 188, 188, 0, &[]),
        Err(E::UnsupportedClosedRole)
    );
    assert_eq!(
        NativeEntryRoleState::validate_closed(&profile, birth, 156, 156, 0, &[1]),
        Err(E::UnsupportedClosedRole)
    );
    assert_eq!(
        NativeEntryRoleState::validate_closed(&profile, birth, 156, 156, 1, &[]),
        Err(E::InvalidRevision)
    );
    assert_eq!(
        NativeEntryRoleState::validate_closed(&profile, day, 156, 156, 0, &[]),
        Err(E::InvalidRevision)
    );
    assert_eq!(
        NativeEntryRoleState::validate_closed(&profile, day, 156, 156, 2, &[]),
        Err(E::InvalidRevision)
    );
    assert_eq!(
        NativeEntryRoleState::validate_closed(
            &profile,
            FatigueDay::from_ordinal(i64::MAX),
            156,
            156,
            1,
            &[]
        ),
        Err(E::InvalidDay)
    );
    assert_eq!(
        NativeEntryAccountState::validate_closed(&[0], 0),
        Err(E::UnsupportedClosedAccount)
    );
    assert_eq!(
        NativeEntryAccountState::validate_closed(&[], 1),
        Err(E::UnsupportedClosedAccount)
    );
    let role = NativeEntryRoleState::from_birth(&profile);
    assert_eq!(
        role.plan_daily_refresh(FatigueDay::from_ordinal(i64::MIN)),
        Err(E::InvalidDay)
    );
    assert_eq!(role.refresh_count(), 0);
}
