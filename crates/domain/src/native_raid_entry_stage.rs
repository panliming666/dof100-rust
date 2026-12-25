//! Original raid first-entry stage policy over a pure debit candidate.
//! No paid state, persistent stage, queue, actual entry or transport.
use crate::{
    content_stage::{ContentAdmission, ProgressionPolicy},
    native_stage_manifest::{StageContentKey, StageManifest},
    raid_admission::{
        RaidAdmission, RaidAdmissionError, RaidCalendar, RaidEntryPlan, RaidMemberView,
    },
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RaidEntryStageError {
    Original(RaidAdmissionError),
    RosterBeyondStageCap,
    StageDenied(ContentAdmission),
}

impl RaidAdmission {
    /// Original roster/level/ticket/quota/mode-map checks run first and
    /// remain unchanged. The host must independently establish the realm
    /// policy; map requirements are operator configuration, not history.
    /// No observed roster level may exceed the earlier stage's cap, even
    /// when the explicitly configured map is permitted by that policy.
    pub fn plan_first_entry_with_stage(
        &self,
        roster: &[RaidMemberView<'_>],
        map: u32,
        calendar: RaidCalendar,
        policy: ProgressionPolicy,
        manifest: &StageManifest,
    ) -> Result<RaidEntryPlan, RaidEntryStageError> {
        use RaidEntryStageError as E;
        let candidate = self
            .plan_first_entry(roster, map, calendar)
            .map_err(E::Original)?;
        if roster
            .iter()
            .any(|member| member.level > policy.max_level())
        {
            return Err(E::RosterBeyondStageCap);
        }
        let decision = manifest.admit(
            policy,
            StageContentKey::RaidFirstMap {
                mode: candidate.mode,
                map: candidate.dungeon,
            },
            true,
        );
        if decision.admission != ContentAdmission::Allowed {
            return Err(E::StageDenied(decision.admission));
        }
        Ok(candidate)
    }
}
