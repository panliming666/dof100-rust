use dof100_domain::{
    FatigueDay,
    native_entry_state::{
        NativeEntryAccountState, NativeEntryPhasePlan, NativeEntryRoleState, NativeLegacyEntryPerks,
    },
    native_fresh_role::plan_native_fresh_role,
};
use dof100_server::{NativeSameDayEntryPartsError, project_same_day_native_entry_state_parts};

#[test]
fn same_day_projection_matches_actual_csharp_oracle_rows() {
    // Pure description only, not actual role/account persistence. Both
    // actual C# job9/10 Entry oracle observations have these three bodies.
    for job in [9, 10] {
        let birth = plan_native_fresh_role(job, 0, 1798169115).unwrap();
        let current = NativeEntryRoleState::from_birth(&birth);
        let plan = NativeEntryPhasePlan::prepare(
            &current,
            NativeEntryAccountState::fresh(),
            NativeLegacyEntryPerks::closed_absent_launcher(),
            birth.fatigue_day(),
        )
        .unwrap();
        let prepared =
            project_same_day_native_entry_state_parts(&plan, birth.fatigue_day()).unwrap();
        assert_eq!(prepared.notices426(), &[0]);
        assert_eq!(prepared.tutorial715(), &[0]);
        assert_eq!(prepared.fatigue36(), &[0, 0, 156, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(plan.pre_ack(), &current);
        assert_eq!(plan.post_refresh(), &current);
    }
}

#[test]
fn later_day_plan_and_backward_noop_cannot_be_misrepresented_as_current() {
    let birth = plan_native_fresh_role(9, 0, 1798169115).unwrap();
    let current = NativeEntryRoleState::from_birth(&birth);
    let day = birth.fatigue_day();
    let account = NativeEntryAccountState::fresh();
    let perks = NativeLegacyEntryPerks::closed_absent_launcher();
    let past = FatigueDay::from_ordinal(day.ordinal() - 1);
    let future = FatigueDay::from_ordinal(day.ordinal() + 1);
    let backward = NativeEntryPhasePlan::prepare(&current, account, perks, past).unwrap();
    assert!(!backward.refresh_changes_state());
    assert_eq!(
        project_same_day_native_entry_state_parts(&backward, past),
        Err(NativeSameDayEntryPartsError::NotSameDay)
    );
    let changed = NativeEntryPhasePlan::prepare(&current, account, perks, future).unwrap();
    assert!(changed.refresh_changes_state());
    assert_eq!(
        project_same_day_native_entry_state_parts(&changed, future),
        Err(NativeSameDayEntryPartsError::NotSameDay)
    );
    assert_eq!(
        project_same_day_native_entry_state_parts(&changed, day),
        Err(NativeSameDayEntryPartsError::NotSameDay)
    );
    let same = NativeEntryPhasePlan::prepare(&current, account, perks, day).unwrap();
    assert_eq!(
        project_same_day_native_entry_state_parts(&same, future),
        Err(NativeSameDayEntryPartsError::NotSameDay)
    );
}
