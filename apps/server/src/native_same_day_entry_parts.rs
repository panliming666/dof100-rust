//! Read-only descriptive projections of the explicitly supported current-day
//! native entry state. No repository authority, C4 success or send operation.
use dof100_domain::{FatigueDay, native_entry_state::NativeEntryPhasePlan};
use dof100_wire::{PreparedAccountTutorial715, PreparedInformNotices426, ServerBody};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeSameDayEntryPartsError {
    NotSameDay,
    InvalidProjection,
}

/// Three known bodies only. Unimplemented/unknown entry authorities are
/// deliberately absent; this is not an initial publication batch.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeSameDayEntryStateParts {
    notices426: Vec<u8>,
    tutorial715: Vec<u8>,
    fatigue36: Vec<u8>,
}
impl NativeSameDayEntryStateParts {
    pub fn notices426(&self) -> &[u8] {
        &self.notices426
    }

    pub fn tutorial715(&self) -> &[u8] {
        &self.tutorial715
    }

    pub fn fatigue36(&self) -> &[u8] {
        &self.fatigue36
    }
}

/// The application can prepare already-observed facts, not establish their
/// identity or freshness. A concrete repository must retain its actual
/// sealed admission and check scope/currentness before invoking this helper.
/// The original C4 ACK precedes a daily refresh; here we permit only a known
/// same-day observation where there is no planned state change. A backwards
/// clock yielding a no-op does not become a same-day observation.
pub fn project_same_day_native_entry_state_parts(
    plan: &NativeEntryPhasePlan,
    trusted_day: FatigueDay,
) -> Result<NativeSameDayEntryStateParts, NativeSameDayEntryPartsError> {
    use NativeSameDayEntryPartsError as E;
    let pre = plan.pre_ack();
    let post = plan.post_refresh();
    if pre.fatigue().day() != Some(trusted_day)
        || post.fatigue().day() != Some(trusted_day)
        || pre != post
        || plan.refresh_changes_state()
    {
        return Err(E::NotSameDay);
    }
    let notices426 = PreparedInformNotices426::new(Some(post.second_notices()))
        .map_err(|_| E::InvalidProjection)?
        .encode_body();
    let tutorial715 = PreparedAccountTutorial715::new(Some(plan.account().tutorial_flags()))
        .map_err(|_| E::InvalidProjection)?
        .encode_body();
    let fatigue36 = ServerBody::Fatigue {
        used: post.fatigue().used(),
        limit: post.fatigue().limit(),
    }
    .encode();
    Ok(NativeSameDayEntryStateParts {
        notices426,
        tutorial715,
        fatigue36,
    })
}
