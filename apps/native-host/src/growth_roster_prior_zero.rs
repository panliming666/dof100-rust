//! A032 exact second source first-registration prior, original #714
//! a3b6424d318c96f2e597dfdcf192ccf0519abc95 / run52780790484 /
//! job163368867294. Actual source ordinary closed C4/ready, normal exit,
//! fresh C1/C8 closed roster then legal first designation with an already
//! existing own zero wallet. Pure comparator only; no writer or runtime.
//! A future caller must independently mint a nonserializable closed-ready
//! origin, preserve only the actual physical owner across normal exit and
//! fresh auth, and derive typed current metadata from exact indexed reads.
//! This data alone never authorizes a request or changes an existing gate.
#[cfg(test)]
use super::Observation;
use super::{Context, NewRegistration, OwnerView, Plan, exact_request, source_image};
use crate::{journey::service_day, store::StoreError};

fn digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Read-only exact typed projection, never from client fields or source
/// state import. The actual indexed reader must prove sole own Adventure
/// day/days and sole own typed zero Cera, exact world digest and owner row.
pub(crate) struct CurrentPrior<'a> {
    pub(crate) view: &'a OwnerView,
    pub(crate) world_digest: &'a str,
    pub(crate) actual_own_adventure_day: i32,
    pub(crate) actual_own_adventure_days: i64,
}

/// Comparison-only private origin. Future live bridge must mint from real
/// successful C4/postbinding and actual exact C1715 ACK under the already
/// verified closed profile, not convert the stored fact into authority.
#[cfg(test)]
pub(super) struct ClosedReadyOrigin {
    view: OwnerView,
    digest: String,
    day: i32,
    profile: Observation,
}
#[cfg(test)]
impl std::fmt::Debug for ClosedReadyOrigin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ClosedReadyOrigin(redacted)")
    }
}

fn exact_prior(prior: &CurrentPrior<'_>, day: i32) -> Result<bool, StoreError> {
    let view = prior.view;
    let row = &view.row;
    if day <= 0
        || !digest(prior.world_digest)
        || view.revision <= 0
        || view.revision == i64::MAX
        || view.account.is_empty()
        || row.account_id != view.account
        || row.id == 0
        || row.slot != 0
        || row.job != 2
        || !super::supported_designation_role(row)
        || view.own_registration.is_some()
        || view.own_cera != Some(0)
        || view.physical_role_cera != 0
        || prior.actual_own_adventure_day != day
        || prior.actual_own_adventure_days != 1
    {
        return Ok(false);
    }
    let state = row.state()?;
    Ok(
        state.get("grow_type").and_then(serde_json::Value::as_u64) == Some(1)
            && state.get("blade_song").is_none()
            && state.get("cera").is_none_or(|v| v.as_i64() == Some(0)),
    )
}

#[cfg(test)]
impl ClosedReadyOrigin {
    /// Pure comparison; actual origin must independently be current and
    /// admitted after the real closed-ready publication. The narrow model
    /// intentionally does not issue or store a runtime session witness.
    pub(super) fn compared_closed_ready(
        prior: &CurrentPrior<'_>,
        actual_closed_ready_profile: &Observation,
        actual_now: i64,
    ) -> Result<Option<Self>, StoreError> {
        if actual_now <= 0 || !actual_closed_ready_profile.is_closed() {
            return Ok(None);
        }
        let day = service_day(actual_now)?;
        if !exact_prior(prior, day)? {
            return Ok(None);
        }
        Ok(Some(Self {
            view: prior.view.clone(),
            digest: prior.world_digest.to_owned(),
            day,
            profile: actual_closed_ready_profile.clone(),
        }))
    }
}

/// Only original-proven first already-present own-zero case. Existing
/// missing-own-zero path, existing registered path and the actual store
/// remain untouched. Current C1/C8 and actual fresh closed roster profile
/// must independently match the retained exact closed-ready origin, then
/// actual current operator profile determines the original reply.
#[cfg(test)]
pub(super) fn plan_existing_zero(
    request: &[u8],
    context: &Context<'_>,
    current: &CurrentPrior<'_>,
    origin: &ClosedReadyOrigin,
    actual_closed_roster_profile: &Observation,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    let Some(index) = exact_request(request) else {
        return Ok(None);
    };
    if now <= 0
        || !context.actual_character_list
        || !context.actual_roster_sent
        || !context.selected_none
        || context.verified_account != current.view.account
        || context.roster != std::slice::from_ref(&current.view.row)
        || context.view != current.view
        || !actual_closed_roster_profile.is_closed()
        || actual_closed_roster_profile != &origin.profile
        || current.view != &origin.view
        || current.world_digest != origin.digest
    {
        return Ok(None);
    }
    let day = service_day(now)?;
    if origin.day != day || !exact_prior(current, day)? {
        return Ok(None);
    }
    if context.observation.is_closed() || index != 0 {
        return Ok(Some(Plan::Rejected));
    }
    Ok(Some(Plan::First(Box::new(NewRegistration {
        prior: current.view.clone(),
        image: source_image(
            &current.view.account,
            current.view.row.id,
            current.view.row.level,
            now,
        ),
    }))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        journey_schedule::JourneySchedule, live_activity_schedule::LiveActivityView,
        store::CharacterRecord,
    };
    use serde_json::json;
    const NOW: i64 = 1_800_000_000;
    const DIGEST: &str = "1111111111111111111111111111111111111111111111111111111111111111";
    fn fixture() -> OwnerView {
        OwnerView {
            revision: 8,
            account: "fixture_owner".into(),
            row: CharacterRecord {
                id: 1,
                account_id: "fixture_owner".into(),
                slot: 0,
                name: "fixture".into(),
                level: 1,
                job: 2,
                state_json: json!({"grow_type":1,"cera":0}).to_string(),
                favorite_slot: 0,
                other: Default::default(),
            },
            own_registration: None,
            own_cera: Some(0),
            physical_role_cera: 0,
        }
    }
    fn observation(active: bool, revision: u64) -> Observation {
        let raw = json!({"Revision":revision,"MasterEnabled":active,"Events":[
            {"Id":2107,"Name":"成长加速作战","Enabled":active},
            {"Id":2403,"Name":"其他","Enabled":false}
        ]})
        .to_string();
        let live = LiveActivityView {
            schedule: JourneySchedule::from_shared_json(&raw).unwrap(),
            generation: revision,
            rejected: false,
        };
        Observation::checked(&raw, &live).unwrap()
    }
    fn prior(view: &OwnerView) -> CurrentPrior<'_> {
        CurrentPrior {
            view,
            world_digest: DIGEST,
            actual_own_adventure_day: service_day(NOW).unwrap(),
            actual_own_adventure_days: 1,
        }
    }
    fn context<'a>(view: &'a OwnerView, observation: &'a Observation) -> Context<'a> {
        Context {
            view,
            roster: std::slice::from_ref(&view.row),
            verified_account: &view.account,
            observation,
            actual_character_list: true,
            actual_roster_sent: true,
            selected_none: true,
        }
    }
    fn request(index: u32) -> [u8; 16] {
        let mut body = [0; 16];
        body[..4].copy_from_slice(&368u32.to_le_bytes());
        body[4..8].copy_from_slice(&1u32.to_le_bytes());
        body[8..12].copy_from_slice(&index.to_le_bytes());
        body
    }

    #[test]
    fn exact_prior_zero_source_first_and_original_denials() {
        let view = fixture();
        let p = prior(&view);
        let closed = observation(false, 1);
        let active = observation(true, 2);
        let origin = ClosedReadyOrigin::compared_closed_ready(&p, &closed, NOW)
            .unwrap()
            .unwrap();
        assert!(
            super::super::plan(&request(0), &context(&view, &active), NOW)
                .unwrap()
                .is_none()
        );
        let result = plan_existing_zero(
            &request(0),
            &context(&view, &active),
            &p,
            &origin,
            &closed,
            NOW,
        )
        .unwrap()
        .unwrap();
        let Plan::First(planned) = result else {
            panic!("sole first source expected image")
        };
        assert!(planned.prior().own_cera == Some(0));
        assert_eq!(
            planned.image(),
            &source_image(&view.account, view.row.id, view.row.level, NOW)
        );
        assert_eq!(
            plan_existing_zero(
                &request(0),
                &context(&view, &closed),
                &p,
                &origin,
                &closed,
                NOW
            )
            .unwrap(),
            Some(Plan::Rejected)
        );
        assert_eq!(
            plan_existing_zero(
                &request(1),
                &context(&view, &active),
                &p,
                &origin,
                &closed,
                NOW
            )
            .unwrap(),
            Some(Plan::Rejected)
        );
    }
    #[test]
    fn no_unproved_closed_origin_current_owner_day_or_wallet() {
        let view = fixture();
        let p = prior(&view);
        let closed = observation(false, 1);
        let active = observation(true, 2);
        let origin = ClosedReadyOrigin::compared_closed_ready(&p, &closed, NOW)
            .unwrap()
            .unwrap();
        assert!(
            ClosedReadyOrigin::compared_closed_ready(&p, &active, NOW)
                .unwrap()
                .is_none()
        );
        let mut bad = prior(&view);
        bad.actual_own_adventure_days = 2;
        assert!(
            plan_existing_zero(
                &request(0),
                &context(&view, &active),
                &bad,
                &origin,
                &closed,
                NOW
            )
            .unwrap()
            .is_none()
        );
        assert!(
            plan_existing_zero(
                &request(0),
                &context(&view, &active),
                &p,
                &origin,
                &observation(false, 3),
                NOW
            )
            .unwrap()
            .is_none()
        );
        let mut bad = prior(&view);
        bad.world_digest = "2222222222222222222222222222222222222222222222222222222222222222";
        assert!(
            plan_existing_zero(
                &request(0),
                &context(&view, &active),
                &bad,
                &origin,
                &closed,
                NOW
            )
            .unwrap()
            .is_none()
        );
        let mut other = view.clone();
        other.own_cera = Some(1);
        assert!(
            ClosedReadyOrigin::compared_closed_ready(&prior(&other), &closed, NOW)
                .unwrap()
                .is_none()
        );
        assert!(
            plan_existing_zero(
                &request(0),
                &context(&view, &active),
                &p,
                &origin,
                &closed,
                NOW + 86400
            )
            .unwrap()
            .is_none()
        );
    }
}

/// Current authenticated ordinary C8 business evidence, not a previous session token.
pub(crate) fn plan_current_prior_zero(
    request: &[u8],
    context: &Context<'_>,
    current: &CurrentPrior<'_>,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    let Some(index) = exact_request(request) else {
        return Ok(None);
    };
    if now <= 0
        || !context.actual_character_list
        || !context.actual_roster_sent
        || !context.selected_none
        || context.verified_account != current.view.account
        || context.roster != std::slice::from_ref(&current.view.row)
        || context.view != current.view
        || !exact_prior(current, service_day(now)?)?
    {
        return Ok(None);
    }
    if context.observation.is_closed() || index != 0 {
        return Ok(Some(Plan::Rejected));
    }
    Ok(Some(Plan::First(Box::new(NewRegistration {
        prior: current.view.clone(),
        image: source_image(
            &current.view.account,
            current.view.row.id,
            current.view.row.level,
            now,
        ),
    }))))
}
