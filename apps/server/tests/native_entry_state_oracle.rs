use dof100_domain::{
    native_entry_state::{
        NativeEntryAccountState, NativeEntryPhasePlan, NativeEntryRoleState, NativeLegacyEntryPerks,
    },
    native_fresh_role::plan_native_fresh_role,
};
use dof100_wire::{PreparedAccountTutorial715, PreparedInformNotices426, ServerBody};

/// Actual C# isolated MySQL entry oracle job159872911173 (both job9 and job10).
/// Gzip chunks decoded, CRC32/ISIZE verified; the four raw frame bytes match both jobs.
/// This is only a projection comparison, not a real selection or a full client initial burst.
#[test]
fn source_oracle_same_day_ordinary_legacy_entry_fatigue_flags_and_perk_row() {
    for job in [9, 10] {
        let birth = plan_native_fresh_role(job, 0, 1798169115).unwrap();
        let role = NativeEntryRoleState::from_birth(&birth);
        let plan = NativeEntryPhasePlan::prepare(
            &role,
            NativeEntryAccountState::fresh(),
            NativeLegacyEntryPerks::closed_absent_launcher(),
            birth.fatigue_day(),
        )
        .unwrap();
        assert!(!plan.refresh_changes_state());
        let pre = plan.pre_ack().fatigue();
        let post = plan.post_refresh().fatigue();
        assert_eq!((pre.used(), pre.limit()), (0, 156));
        assert_eq!(
            ServerBody::Fatigue {
                used: post.used(),
                limit: post.limit()
            }
            .encode(),
            [0, 0, 156, 0, 0, 0, 0, 0, 0, 0]
        );
        assert_eq!(
            PreparedInformNotices426::new(Some(plan.post_refresh().second_notices()))
                .unwrap()
                .encode_body(),
            [0]
        );
        assert_eq!(
            PreparedAccountTutorial715::new(Some(plan.account().tutorial_flags()))
                .unwrap()
                .encode_body(),
            [0]
        );
        let perks = plan.perks();
        assert_eq!(
            (
                perks.pc_room(),
                perks.black_diamond(),
                perks.room_extra_fatigue()
            ),
            (2, false, 0)
        );
        let mut premium1755 = vec![1, perks.premium_type()];
        premium1755.extend(perks.premium_remaining().to_le_bytes());
        assert_eq!(premium1755, [1, 128, 255, 255, 255, 255, 0, 0, 0, 0]);
    }
}
