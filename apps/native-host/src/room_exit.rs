//! Native C1418, sharing the exact movement and RememberPublicTown boundary.
//! A recent successful exit is replayed without moving or saving a character.
use super::{
    RememberTransition, ResumeAuthority, ResumeMovementPlan, TownMovementContext, default_exit,
    finish, packet, resume_plan,
};
use crate::store::{CharacterRecord, NativeMysqlStore, StoreError};
use serde_json::Value;

pub fn plan(
    row: Option<&CharacterRecord>,
    body: &[u8],
    context: &TownMovementContext<'_>,
    authority: ResumeAuthority<'_>,
) -> Result<ResumeMovementPlan, StoreError> {
    let mut runtime = context.runtime.clone();
    let location = &runtime.location;
    let current = row.is_some() && context.current_owner;
    let inside = current
        && location.town == 38
        && location.area == 1
        && location.phase == "Town"
        && runtime.backpack_init_sent
        && !runtime.channel_entry_area_pending
        && runtime.pending_story_walk.is_none()
        && authority.catalog.can_use(authority.policy, 38)
        && row.is_some_and(|row| {
            row.state().ok().is_some_and(|state| {
                state.get("tutorial_finished").and_then(Value::as_bool) == Some(true)
            })
        });
    let recent = location.phase == "Town"
        && !(location.town == 38 && location.area == 1)
        && runtime.seria_door_sent_until > context.tick;
    if !body.is_empty() || !current || !(inside || recent) {
        return Ok(resume_plan(
            finish(row, runtime, vec![packet(1, 1418, vec![0, 20, 0], false)]),
            None,
        ));
    }
    let mut packets = Vec::new();
    let mut remember: Option<RememberTransition> = None;
    if inside {
        default_exit(
            row.expect("current selected owner"),
            &mut runtime,
            context.tick,
            &mut packets,
            Some(authority),
            &mut remember,
        )?;
    }
    let mut reply = vec![1];
    reply.extend(runtime.location.town.to_le_bytes());
    let reply = packet(1, 1418, reply, false);
    let mut plan = resume_plan(finish(row, runtime, packets), remember);
    if plan.remember.is_some() {
        plan.after_remember_packets.push(reply);
    } else {
        plan.movement.packets.push(reply);
    }
    Ok(plan)
}

/// CommitCharacterState catches a rejected MySQL save and returns null.
/// RememberPublicTown keeps Selected, and the room transition still ACKs.
pub(super) fn remember(
    store: &NativeMysqlStore,
    authority: ResumeAuthority<'_>,
    state: &mut super::resume::State,
    current_owner: bool,
    now: i64,
) -> Result<super::resume::RememberOutcome, StoreError> {
    super::resume::remember(
        store,
        authority.catalog,
        state,
        authority.policy,
        current_owner,
        now,
    )
}
