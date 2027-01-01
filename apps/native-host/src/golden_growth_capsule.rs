//! Original monthly 490710140 level action. Rejection feedback and earlier
//! generic C44 reader failures remain in the independently verified fd72 path.
use crate::{
    monthly_capsule_feedback::CAPSULE,
    period_inventory,
    store::{CharacterRecord, StoreError},
    tutorial_flags,
};
pub mod adventure;
pub mod challenge_claims;
mod service;
pub use service::{Context, Outcome, execute, publish_before_adventure};

#[derive(Clone, Debug)]
pub struct Request {
    pub slot: i32,
    pub instance: u32,
    pub original: Vec<u8>,
}

/// Only a held, unambiguous capsule with the source's ordinary-list request
/// shape reaches the monthly service. This is not a fresh inventory lookup.
pub fn recognize(
    selected: &CharacterRecord,
    body: &[u8],
    now: i64,
) -> Result<Option<Request>, StoreError> {
    let compact = body.len() == 10;
    if !compact && body.len() < 15 {
        return Ok(None);
    }
    let slot = i32::from(u16::from_le_bytes(body[..2].try_into().unwrap()));
    let (list, instance, code) = if compact {
        (
            0,
            u32::from_le_bytes(body[2..6].try_into().unwrap()),
            u32::from_le_bytes(body[6..10].try_into().unwrap()),
        )
    } else {
        (
            body[2],
            u32::from_le_bytes(body[3..7].try_into().unwrap()),
            u32::from_le_bytes(body[7..11].try_into().unwrap()),
        )
    };
    if list != 0 || compact && code == 0 {
        return Ok(None);
    }
    let state = selected.state()?;
    if compact && tutorial_flags::locked(&state, slot) {
        return Ok(None);
    }
    let items = period_inventory::effective_inventory(&state, now);
    let Some(held) = items.iter().find(|item| item.0 == slot && item.2 > 0) else {
        return Ok(None);
    };
    if !(held.1 == CAPSULE || held.1 == crate::starter86::CAPSULE && crate::starter86::enabled())
        || code != 0 && i64::from(code) != held.1
        || items.iter().filter(|item| item.0 == slot).count() != 1
    {
        return Ok(None);
    }
    Ok(Some(Request {
        slot,
        instance,
        original: body.to_vec(),
    }))
}

pub(super) fn starter(
    row: &CharacterRecord,
    request: &Request,
    now: i64,
) -> Result<bool, StoreError> {
    Ok(crate::starter86::enabled()
        && period_inventory::effective_inventory(&row.state()?, now)
            .iter()
            .any(|i| i.0 == request.slot && i.1 == crate::starter86::CAPSULE))
}

/// UseMonthlySupply's PrepareBagRemoval -> WithInventory -> WithExpAndLevel.
/// Record level and JSON level intentionally remain separate source inputs.
/// The caller owns place/current-player/month-race and the actual commit.
pub fn consume(
    selected: &CharacterRecord,
    request: &Request,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let state = selected.state()?;
    let starter = starter(selected, request, now)?;
    let (id, level) = if starter {
        (crate::starter86::CAPSULE, 86)
    } else {
        (CAPSULE, 95)
    };
    let experience = dof100_domain::native_level_progression::experience_for_level(level)
        .map_err(|_| StoreError::InvalidRecord)?;
    if selected.level < 1
        || selected.level > 85
        || !starter && crate::campaign86::configured()?.is_some()
        || selected.effective_experience()? >= experience
        || !((3..=8).contains(&request.slot)
            || (65..=96 + tutorial_flags::expansion(&state)).contains(&request.slot))
        || tutorial_flags::locked(&state, request.slot)
    {
        return Ok(None);
    }
    let mut items = period_inventory::effective_inventory(&state, now);
    if items.iter().filter(|item| item.0 == request.slot).count() != 1 {
        return Ok(None);
    }
    let Some(at) = items
        .iter()
        .position(|item| item.0 == request.slot && item.1 == id && item.2 >= 1)
    else {
        return Ok(None);
    };
    let mut root = state.clone();
    items[at].2 -= 1;
    if items[at].2 == 0 {
        items.remove(at);
        if !tutorial_flags::clear_position(&mut root, &state, request.slot, false, now) {
            return Ok(None);
        }
    }
    // Retain WithInventory's original local rollback on malformed expiry.
    // Its returned state still flows into the original level action.
    let Some(written) = crate::starter86::write_spend(&root, &items, now)? else {
        return Ok(None);
    };
    let mut intermediate = selected.clone();
    intermediate.state_json = crate::source_state_json::state(&written)?;
    crate::premium_reconcile::grant_growth_experience(&intermediate, experience, level).map(Some)
}

pub fn commit_candidate(
    before: &CharacterRecord,
    candidate: &CharacterRecord,
    now: i64,
) -> Result<CharacterRecord, StoreError> {
    let next =
        crate::skill_switch_projection::prune_missing_on_commit(before, &candidate.state()?, now)?;
    let mut result = candidate.clone();
    result.state_json = crate::source_state_json::state(&next)?;
    Ok(result)
}
