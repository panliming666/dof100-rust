//! Source town C35/C623, C36 and C15 for ordinary Elvengard and tutorial returns.
use crate::{
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
    town_exit::TownExitRuntime,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};
// One production implementation without requiring a concurrent lib.rs edit.
// A root re-export may use `pub use town_movement::resume as town_resume`.
#[path = "town_resume.rs"]
pub mod resume;
#[path = "room_exit.rs"]
pub mod room_exit;

#[derive(Clone, Copy)]
pub struct ResumeAuthority<'a> {
    pub catalog: &'a resume::TownResumeCatalog,
    pub policy: resume::Policy,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RememberBoundary {
    BeforeScene,
    AfterScene,
}
pub struct RememberTransition {
    pub boundary: RememberBoundary,
    pub runtime: resume::Runtime,
}
pub struct ResumeMovementPlan {
    pub movement: TownMovementPlan,
    pub remember: Option<RememberTransition>,
    /// C1418 acknowledges only after the original area's separate save.
    /// Ordinary movement has no packets at this boundary.
    pub after_remember_packets: Vec<EntryPacket>,
    /// Source state during the two area writes. In C36 Phase becomes Town
    /// after both writes; a direct exit clears InLoginRoom only after writing.
    pub scene_runtime: Option<TownMovementRuntime>,
}
pub struct ResumeExecution<E> {
    pub state: resume::State,
    pub runtime: TownMovementRuntime,
    pub remember_outcome: Option<resume::RememberOutcome>,
    pub packets_written: usize,
    pub publish_error: Option<E>,
    pub storage_error: Option<StoreError>,
}
/// Execute precisely one movement's Source SQL/publication boundaries. A
/// failed area write retains its exact volatile/SQL prefix and never reaches
/// an AfterScene save. A disconnect's later remember hook remains separate.
pub fn execute_with_resume<P, E>(
    store: &NativeMysqlStore,
    authority: ResumeAuthority<'_>,
    mut state: resume::State,
    plan: ResumeMovementPlan,
    current_owner: bool,
    now: i64,
    mut publish: P,
) -> Result<ResumeExecution<E>, StoreError>
where
    P: FnMut(&EntryPacket, &TownMovementRuntime, &resume::State) -> Result<(), E>,
{
    let mut outcome = None;
    if let Some(transition) = plan
        .remember
        .as_ref()
        .filter(|t| t.boundary == RememberBoundary::BeforeScene)
    {
        state.runtime = transition.runtime.clone();
        outcome = Some(resume::remember(
            store,
            authority.catalog,
            &mut state,
            authority.policy,
            current_owner,
            now,
        )?);
    }
    let scene = plan
        .scene_runtime
        .as_ref()
        .unwrap_or(&plan.movement.runtime);
    for (written, packet) in plan.movement.packets.iter().enumerate() {
        if let Err(error) = publish(packet, scene, &state) {
            state.runtime = resume_view(scene);
            return Ok(ResumeExecution {
                state,
                runtime: scene.clone(),
                remember_outcome: outcome,
                packets_written: written,
                publish_error: Some(error),
                storage_error: None,
            });
        }
    }
    if let Some(transition) = plan
        .remember
        .as_ref()
        .filter(|t| t.boundary == RememberBoundary::AfterScene)
    {
        state.runtime = transition.runtime.clone();
        let remembered = if plan.after_remember_packets.is_empty() {
            resume::remember(
                store,
                authority.catalog,
                &mut state,
                authority.policy,
                current_owner,
                now,
            )
        } else {
            room_exit::remember(store, authority, &mut state, current_owner, now)
        };
        match remembered {
            Ok(remembered) => outcome = Some(remembered),
            Err(error) => {
                return Ok(ResumeExecution {
                    state,
                    runtime: plan.movement.runtime,
                    remember_outcome: outcome,
                    packets_written: plan.movement.packets.len(),
                    publish_error: None,
                    storage_error: Some(error),
                });
            }
        }
    }
    let mut runtime = plan.movement.runtime;
    if plan.remember.is_some() {
        runtime.in_login_room = state.runtime.in_login_room;
    }
    state.runtime = resume_view(&runtime);
    let written = plan.movement.packets.len();
    for (index, packet) in plan.after_remember_packets.iter().enumerate() {
        if let Err(error) = publish(packet, &runtime, &state) {
            return Ok(ResumeExecution {
                state,
                runtime,
                remember_outcome: outcome,
                packets_written: written + index,
                publish_error: Some(error),
                storage_error: None,
            });
        }
    }
    Ok(ResumeExecution {
        state,
        runtime,
        remember_outcome: outcome,
        packets_written: written + plan.after_remember_packets.len(),
        publish_error: None,
        storage_error: None,
    })
}

pub(crate) fn resume_view(runtime: &TownMovementRuntime) -> resume::Runtime {
    resume::Runtime {
        phase: runtime.location.phase.clone(),
        position: resume::Position {
            town: runtime.location.town,
            area: runtime.location.area,
            x: runtime.location.x,
            y: runtime.location.y,
            dir: runtime.location.dir,
        },
        in_login_room: runtime.in_login_room,
        seria_entry_town: runtime.seria_entry_town,
    }
}
fn resume_position(runtime: &mut TownMovementRuntime, position: resume::Position) {
    runtime.location.town = position.town;
    runtime.location.area = position.area;
    runtime.location.x = position.x;
    runtime.location.y = position.y;
    runtime.location.dir = position.dir;
}
fn remember_transition(
    runtime: &TownMovementRuntime,
    boundary: RememberBoundary,
) -> RememberTransition {
    RememberTransition {
        boundary,
        runtime: resume_view(runtime),
    }
}
fn resume_plan(
    movement: TownMovementPlan,
    remember: Option<RememberTransition>,
) -> ResumeMovementPlan {
    let scene_runtime = remember.as_ref().map(|transition| {
        let mut scene = movement.runtime.clone();
        scene.location.phase = transition.runtime.phase.clone();
        scene.in_login_room = transition.runtime.in_login_room;
        if transition.boundary == RememberBoundary::BeforeScene
            && (scene.location.town != 38 || scene.location.area != 1)
        {
            scene.in_login_room = false;
        }
        scene
    });
    ResumeMovementPlan {
        movement,
        remember,
        after_remember_packets: Vec::new(),
        scene_runtime,
    }
}
fn supported_with_resume(town: u32, area: u32, authority: Option<ResumeAuthority<'_>>) -> bool {
    supports(town, area)
        || authority.is_some_and(|a| {
            a.policy.channel_type == 22
                && a.policy.special_run_kind == 0
                && (a.catalog.contains_public_region(town, area)
                    // Original C36 reaches this dungeon entrance without
                    // making it a resumable public town. C16 owns its real
                    // level, quest, fatigue and material admission checks.
                    || town == 78 && area == 0)
        })
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Clone, Default, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct SeriaMotion {
    pub character: u16,
    pub x: i32,
    pub y: i32,
    pub speed: i32,
    pub started: i64,
}
impl SeriaMotion {
    pub fn due(&self) -> Result<i64, StoreError> {
        if self.speed <= 0 {
            return Err(invalid());
        }
        self.started
            .checked_add(
                (i64::from(327i32.wrapping_sub(self.y).max(0)) * 2000 + 3 * i64::from(self.speed)
                    - 1)
                    / (3 * i64::from(self.speed)),
            )
            .ok_or_else(invalid)
    }
}
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct TownMovementRuntime {
    #[serde(flatten)]
    pub location: TownExitRuntime,
    pub backpack_init_sent: bool,
    pub channel_entry_area_pending: bool,
    pub in_login_room: bool,
    pub seria_entry_town: u32,
    pub seria_door_sent_until: i64,
    pub seria_motion: Option<SeriaMotion>,
    pub pending_story_walk: Option<Value>,
}
pub struct TownMovementContext<'a> {
    pub current_owner: bool,
    pub now: i64,
    pub tick: i64,
    pub runtime: &'a TownMovementRuntime,
}
pub struct TownMovementPlan {
    pub character: Option<CharacterRecord>,
    pub runtime: TownMovementRuntime,
    pub packets: Vec<EntryPacket>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BoxArea {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Region {
    walkable: Vec<BoxArea>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct MovementRegion {
    town: u32,
    area: u32,
    rule: Region,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    movement_regions: Vec<MovementRegion>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Catalog = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/town-movement-catalog.json"
        ))
        .map_err(|_| invalid())?;
        if data.schema != 1 || data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f" {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|error| *error)
}
pub fn metadata() -> Result<Value, StoreError> {
    serde_json::from_slice(include_bytes!(
        "../resources/native-entry/town-movement-catalog.json"
    ))
    .map_err(|_| invalid())
}
fn packet(class: u8, opcode: u16, body: Vec<u8>, compressed: bool) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed,
    }
}
fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}
fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(
        bytes[offset..offset + 4]
            .try_into()
            .expect("checked source packet range"),
    )
}
fn on_mat(x: i32, y: i32) -> bool {
    (363..513).contains(&x) && (327..=372).contains(&y)
}
fn outside_street(
    runtime: &TownMovementRuntime,
    x: i32,
    y: i32,
    authority: Option<ResumeAuthority<'_>>,
) -> Result<bool, StoreError> {
    let location = &runtime.location;
    if let Some(authority) = authority {
        return Ok(authority
            .catalog
            .outside_street(location.town, location.area, x, y));
    }
    let region = catalog()?
        .movement_regions
        .iter()
        .find(|entry| entry.town == location.town && entry.area == location.area);
    Ok(region.is_some_and(|entry| {
        !entry.rule.walkable.iter().any(|area| {
            x >= area.x && x <= area.x + area.width && y >= area.y && y <= area.y + area.height
        })
    }))
}
pub fn supports(town: u32, area: u32) -> bool {
    town == 38 && area <= 6 || matches!(town, 130 | 142) && area == 0
}
fn finish(
    row: Option<&CharacterRecord>,
    runtime: TownMovementRuntime,
    packets: Vec<EntryPacket>,
) -> TownMovementPlan {
    TownMovementPlan {
        character: row.cloned(),
        runtime,
        packets,
    }
}
/// Original C132 with a successfully initialized selected actor. Request
/// length and previous phase are intentionally not gates: Source sends the
/// current two area frames, and only then sets Phase=Town. No movement,
/// RememberPublicTown, inventory burst, or dungeon admission is repeated.
pub fn resend_area(
    row: Option<&CharacterRecord>,
    runtime: &mut crate::room_loading::RoomRuntime,
    current_owner: bool,
    mut send: impl FnMut(&EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let Some(row) = row else { return Ok(()) };
    // Mirror the common selected-owner denial at this direct operation's
    // boundary too; the production dispatcher invokes the same guard earlier.
    if !current_owner {
        send(&EntryPacket {
            class: 1,
            opcode: 132,
            body: vec![0, 20, 0],
            compressed: false,
        })?;
        return Ok(());
    }
    // A live selected actor cannot accept a subsequent command before its
    // serialized C4 TownBurst has initialized the backpack. C7 clears both;
    // a failed C4 send retires the entire connection. Do not fabricate the
    // unreachable full-burst fallback with an area-only packet pair.
    if !runtime.backpack_init_sent {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "C132 before serialized selection initialization",
        ));
    }
    for packet in crate::town_exit::location_packets(row, &runtime.movement_view().location) {
        send(&packet)?;
    }
    runtime.phase = "Town".to_owned();
    Ok(())
}

fn scene(
    row: &CharacterRecord,
    runtime: &mut TownMovementRuntime,
    packets: &mut Vec<EntryPacket>,
) -> Result<(), StoreError> {
    if !runtime.backpack_init_sent {
        return Err(invalid());
    }
    packets.extend(crate::town_exit::location_packets(row, &runtime.location));
    runtime.location.phase = "Town".to_owned();
    if runtime.location.town != 38 || runtime.location.area != 1 {
        runtime.in_login_room = false;
    }
    Ok(())
}
fn default_exit(
    row: &CharacterRecord,
    runtime: &mut TownMovementRuntime,
    tick: i64,
    packets: &mut Vec<EntryPacket>,
    authority: Option<ResumeAuthority<'_>>,
    remember: &mut Option<RememberTransition>,
) -> Result<(), StoreError> {
    let exit = if let Some(authority) = authority {
        resume::exit_seria(
            authority.catalog,
            row,
            &resume_view(runtime),
            authority.policy,
        )?
    } else {
        if row
            .state()?
            .get("last_public_town")
            .is_some_and(Value::is_object)
        {
            return Err(invalid());
        }
        resume::Position {
            town: 38,
            area: 0,
            x: 622,
            y: 196,
            dir: 5,
        }
    };
    resume_position(runtime, exit);
    runtime.seria_entry_town = 0;
    runtime.seria_motion = None;
    runtime.seria_door_sent_until = tick.checked_add(2000).ok_or_else(invalid)?;
    let source_in_login_room = runtime.in_login_room;
    scene(row, runtime, packets)?;
    if authority.is_some() {
        let mut transition = remember_transition(runtime, RememberBoundary::AfterScene);
        transition.runtime.in_login_room = source_in_login_room;
        *remember = Some(transition);
    }
    Ok(())
}
fn motion_valid(
    row: Option<&CharacterRecord>,
    runtime: &TownMovementRuntime,
    motion: &SeriaMotion,
    tick: i64,
) -> bool {
    row.is_some_and(|row| row.id == motion.character)
        && runtime.location.phase == "Town"
        && runtime.location.town == 38
        && runtime.location.area == 1
        && runtime.location.x == motion.x
        && runtime.location.y >= motion.y
        && runtime.location.y <= 372
        && tick
            .checked_sub(motion.started)
            .is_some_and(|elapsed| (0..=4000).contains(&elapsed))
}
/// Original idle receive-loop wakeup interval; expired motions remain recorded.
pub fn held_wait_millis(
    row: Option<&CharacterRecord>,
    runtime: &TownMovementRuntime,
    tick: i64,
) -> Result<u64, StoreError> {
    let Some(motion) = runtime
        .seria_motion
        .as_ref()
        .filter(|motion| motion_valid(row, runtime, motion, tick))
    else {
        return Ok(500);
    };
    Ok(motion.due()?.saturating_sub(tick).clamp(1, 500) as u64)
}
/// Called both after dispatch and on idle socket wakeup, before presence/readiness.
pub fn poll_held(
    row: Option<&CharacterRecord>,
    context: &TownMovementContext<'_>,
) -> Result<TownMovementPlan, StoreError> {
    poll_held_inner(row, context, None, &mut None)
}
pub fn poll_held_with_resume(
    row: Option<&CharacterRecord>,
    context: &TownMovementContext<'_>,
    authority: ResumeAuthority<'_>,
) -> Result<ResumeMovementPlan, StoreError> {
    let mut remember = None;
    let movement = poll_held_inner(row, context, Some(authority), &mut remember)?;
    Ok(resume_plan(movement, remember))
}
fn poll_held_inner(
    row: Option<&CharacterRecord>,
    context: &TownMovementContext<'_>,
    authority: Option<ResumeAuthority<'_>>,
    remember: &mut Option<RememberTransition>,
) -> Result<TownMovementPlan, StoreError> {
    let mut runtime = context.runtime.clone();
    let mut packets = Vec::new();
    let Some(motion) = runtime
        .seria_motion
        .clone()
        .filter(|motion| motion_valid(row, &runtime, motion, context.tick))
    else {
        return Ok(finish(row, runtime, packets));
    };
    if context.tick < motion.due()? {
        return Ok(finish(row, runtime, packets));
    }
    let allowed = runtime.backpack_init_sent
        && authority.is_none_or(|a| a.catalog.can_use(a.policy, 38))
        && !runtime.channel_entry_area_pending
        && runtime.pending_story_walk.is_none()
        && context.current_owner
        && row.is_some_and(|row| {
            row.state().ok().is_some_and(|state| {
                state.get("tutorial_finished").and_then(Value::as_bool) == Some(true)
            })
        });
    runtime.seria_motion = None;
    if allowed {
        runtime.location.x = motion.x;
        runtime.location.y = 327;
        default_exit(
            row.ok_or_else(invalid)?,
            &mut runtime,
            context.tick,
            &mut packets,
            authority,
            remember,
        )?;
    }
    Ok(finish(row, runtime, packets))
}
/// The owner gate mirrors DispatchCore's generic selected-character guard.
/// Local movement is otherwise allowed in the original phase, including Dungeon.
pub fn plan(
    snapshot: &NativeAccountSnapshot,
    row: Option<&CharacterRecord>,
    opcode: u16,
    body: &[u8],
    context: &TownMovementContext<'_>,
) -> Result<TownMovementPlan, StoreError> {
    plan_inner(Some(snapshot), row, opcode, body, context, None, &mut None)
}

pub fn plan_unselected(
    opcode: u16,
    body: &[u8],
    context: &TownMovementContext<'_>,
) -> Result<TownMovementPlan, StoreError> {
    plan_inner(None, None, opcode, body, context, None, &mut None)
}

/// C35/C36/C623 need only the selected row and the volatile session location.
pub fn plan_movement(
    row: Option<&CharacterRecord>,
    opcode: u16,
    body: &[u8],
    context: &TownMovementContext<'_>,
) -> Result<TownMovementPlan, StoreError> {
    if !matches!(opcode, 35 | 36 | 623) {
        return Err(invalid());
    }
    plan_inner(None, row, opcode, body, context, None, &mut None)
}

/// Opt-in public-town production path. Its returned transition is a separate
/// SQL boundary; the caller honors BeforeScene/AfterScene around these packets.
pub fn plan_with_resume(
    snapshot: Option<&NativeAccountSnapshot>,
    row: Option<&CharacterRecord>,
    opcode: u16,
    body: &[u8],
    context: &TownMovementContext<'_>,
    authority: ResumeAuthority<'_>,
) -> Result<ResumeMovementPlan, StoreError> {
    let mut remember = None;
    let movement = plan_inner(
        snapshot,
        row,
        opcode,
        body,
        context,
        Some(authority),
        &mut remember,
    )?;
    Ok(resume_plan(movement, remember))
}

fn plan_inner(
    snapshot: Option<&NativeAccountSnapshot>,
    row: Option<&CharacterRecord>,
    opcode: u16,
    body: &[u8],
    context: &TownMovementContext<'_>,
    authority: Option<ResumeAuthority<'_>>,
    remember: &mut Option<RememberTransition>,
) -> Result<TownMovementPlan, StoreError> {
    let mut runtime = context.runtime.clone();
    let mut packets = Vec::new();
    if row.is_some() && !context.current_owner {
        packets.push(packet(1, opcode, vec![0, 20, 0], false));
        return Ok(finish(row, runtime, packets));
    }
    if !matches!(opcode, 35 | 623 | 36 | 15) {
        return Err(invalid());
    }
    if row.is_some()
        && !supported_with_resume(runtime.location.town, runtime.location.area, authority)
    {
        return Err(invalid());
    }
    if matches!(opcode, 35 | 623) {
        if body.len() != if opcode == 35 { 7 } else { 13 } {
            return Ok(finish(row, runtime, packets));
        }
        if opcode == 623 {
            runtime.seria_motion = row
                .filter(|_| {
                    runtime.location.phase == "Town"
                        && runtime.location.town == 38
                        && runtime.location.area == 1
                        && body[4] == 2
                        && body[7] == 3
                        && body[8..].iter().all(|byte| *byte == 0)
                })
                .and_then(|row| {
                    let x = i32::from(u16_at(body, 0));
                    let y = i32::from(u16_at(body, 2));
                    let speed = i32::from(u16_at(body, 5));
                    ((363..513).contains(&x)
                        && (200..=372).contains(&y)
                        && (1..=1000).contains(&speed))
                    .then_some(SeriaMotion {
                        character: row.id,
                        x,
                        y,
                        speed,
                        started: context.tick,
                    })
                });
        } else if body[4] != 2 {
            runtime.seria_motion = None;
        }
        if runtime.channel_entry_area_pending && runtime.location.phase == "Town" {
            runtime.channel_entry_area_pending = false;
        }
        let x = i32::from(u16_at(body, 0));
        let y = i32::from(u16_at(body, 2));
        if runtime.seria_door_sent_until != 0
            && runtime.seria_door_sent_until > context.tick
            && runtime.location.phase == "Town"
            && !(runtime.location.town == 38 && runtime.location.area == 1)
            && on_mat(x, y)
            && outside_street(&runtime, x, y, authority)?
        {
            return Ok(finish(row, runtime, packets));
        }
        if runtime.pending_story_walk.is_some() {
            return Err(invalid());
        }
        runtime.location.x = x;
        runtime.location.y = y;
        runtime.location.dir = body[4];
        if let Some(row) = row.filter(|row| {
            runtime.location.town == 38
                && runtime.location.area == 1
                && runtime.location.phase == "Town"
                && runtime.backpack_init_sent
                && on_mat(x, y)
                && !runtime.channel_entry_area_pending
                && context.current_owner
                && authority.is_none_or(|a| a.catalog.can_use(a.policy, 38))
                && row.state().ok().is_some_and(|state| {
                    state.get("tutorial_finished").and_then(Value::as_bool) == Some(true)
                })
        }) {
            default_exit(
                row,
                &mut runtime,
                context.tick,
                &mut packets,
                authority,
                remember,
            )?;
        }
        return Ok(finish(row, runtime, packets));
    }
    if opcode == 36 {
        if body.len() >= 9
            && u32_at(body, 0) == u32::MAX - 1
            && body[4] == 254
            && u16_at(body, 5) == 0
            && u16_at(body, 7) == 0
        {
            let mut fail = vec![0, 20, 0];
            fail.extend(&body[..5]);
            packets.push(packet(1, 36, fail, false));
            return Ok(finish(row, runtime, packets));
        }
        runtime.seria_motion = None;
        runtime.pending_story_walk = None;
        let Some(row) = row else {
            let mut fail = vec![0, 20, 0];
            fail.extend(if body.len() >= 5 {
                body[..5].to_vec()
            } else {
                vec![0; 5]
            });
            packets.push(packet(1, 36, fail, false));
            return Ok(finish(None, runtime, packets));
        };
        if body.len() < 9 {
            return Ok(finish(Some(row), runtime, packets));
        }
        if runtime.seria_door_sent_until > context.tick
            && body.len() == 21
            && u32_at(body, 10) == 38
            && body[14] == 1
            && matches!(u32_at(body, 16), 0 | u32::MAX)
            && u32_at(body, 0) == 38
            && body[4] == 0
            && (570..=781).contains(&u16_at(body, 5))
            && (171..=252).contains(&u16_at(body, 7))
        {
            return Ok(finish(Some(row), runtime, packets));
        }
        runtime.seria_door_sent_until = 0;
        if runtime.channel_entry_area_pending {
            runtime.channel_entry_area_pending = false;
            runtime.location.town = 38;
            runtime.location.area = 1;
            runtime.location.x = 450;
            runtime.location.y = 234;
            runtime.location.dir = 5;
        } else {
            let target = u32_at(body, 0);
            let area = u32::from(body[4]);
            if target == 54 && crate::campaign86::j_profile() && !resume::market_allowed(row, area)?
            {
                let mut fail = vec![0, 20, 0];
                fail.extend(&body[..5]);
                packets.push(packet(1, 36, fail, false));
                return Ok(finish(Some(row), runtime, packets));
            }
            if !supported_with_resume(target, area, authority) {
                return Err(invalid());
            }
            if authority.is_none()
                && row
                    .state()?
                    .get("last_public_town")
                    .is_some_and(Value::is_object)
            {
                return Err(invalid());
            }
            let prior = runtime.location.town;
            let prior_area = runtime.location.area;
            let prior_x = runtime.location.x;
            let prior_y = runtime.location.y;
            runtime.location.town = target;
            runtime.location.area = area;
            runtime.location.x = i32::from(u16_at(body, 5));
            runtime.location.y = i32::from(u16_at(body, 7));
            if body.len() > 9 {
                runtime.location.dir = body[9];
            }
            if let Some(authority) = authority {
                let mut view = resume_view(&runtime);
                resume::resolve_login_room_exit(
                    authority.catalog,
                    Some(row),
                    &mut view,
                    authority.policy,
                    context.current_owner,
                    prior,
                    prior_area,
                    body,
                )?;
                resume_position(&mut runtime, view.position);
                if authority.policy.blade_restricted
                    && !authority.catalog.blade_town_allowed(runtime.location.town)
                {
                    // Source corrects town/area/X/Y while retaining incoming Dir.
                    runtime.location.town = prior;
                    runtime.location.area = prior_area;
                    runtime.location.x = prior_x;
                    runtime.location.y = prior_y;
                }
            }
            runtime.seria_entry_town = if runtime.location.town == 38 && runtime.location.area == 1
            {
                prior
            } else {
                0
            };
        }
        if authority.is_some() {
            *remember = Some(remember_transition(&runtime, RememberBoundary::BeforeScene));
        }
        scene(row, &mut runtime, &mut packets)?;
        return Ok(finish(Some(row), runtime, packets));
    }
    if let Some(row) = row {
        if runtime.location.phase == "Selected"
            && row
                .state()?
                .get("tutorial_finished")
                .and_then(Value::as_bool)
                != Some(true)
        {
            runtime.location.phase = "TutorialPreview".to_owned();
        }
        if runtime.location.phase == "Town"
            && crate::ordinary_catalog::native_gate_location(
                runtime.location.town,
                runtime.location.area,
            )
        {
            runtime.location.accepted_quests = crate::quests::accepted_ids(&row.state()?)?;
            let source =
                crate::inventory::runtime_row(snapshot.ok_or_else(invalid)?, row, context.now)?;
            let quests = crate::quests::NativeQuestCatalog::pinned()?;
            packets.push(packet(
                0,
                561,
                crate::quest_progress::NativeQuestProgressView::new(
                    &source,
                    quests,
                    crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
                    context.now,
                )?
                .active561()?,
                false,
            ));
            packets.push(packet(0, 342, quests.completed342_body(row)?, true));
            let events = BTreeSet::new();
            let environment = crate::quests::QuestEnvironment {
                visible_events: &events,
                sanctuary_week: -1,
            };
            packets.push(packet(
                0,
                21,
                quests
                    .entry_view(&source, &environment)?
                    .available_quest21()
                    .to_vec(),
                false,
            ));
        }
    }
    if runtime.location.town == 20
        && matches!(runtime.location.area, 1 | 2)
        && let Some(row) = row
        && let Some(info) = crate::ordinary_catalog::anton_progress::info(
            row,
            if runtime.location.area == 2 { 28 } else { 41 },
            context.now,
        )?
    {
        packets.push(packet(0, 589, info, false));
    }
    packets.push(packet(1, 15, vec![1, 1, 0], false));
    packets.push(packet(0, 27, vec![0; 47], false));
    Ok(finish(row, runtime, packets))
}

/// Source GameServer.Wuling.cs C745 is a pre-check, not an area transition.
/// It has its own Wuling level table rather than the public-town movement
/// catalog; a positive result cannot authorize or enter an unsupported C36.
pub fn precheck_area(
    row: Option<&CharacterRecord>,
    owner: bool,
    runtime: &mut crate::room_loading::RoomRuntime,
    body: &[u8],
    mut publish: impl FnMut(&EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let valid =
        body.len() == 17 && body[16] == 3 && owner && row.is_some() && runtime.phase == "Town";
    let mut denial = None;
    if valid {
        let town = u32::from_le_bytes(body[..4].try_into().expect("checked precheck shape"));
        let area = body[4];
        let level = match (town, area) {
            (117, 0) => 0,
            (117, 1 | 2 | 4) | (121 | 122, 0) => 17,
            (117, 3) => 95,
            (117 | 121 | 122, _) => -1,
            _ => 0,
        };
        if level < 0 {
            denial = Some("五陵没有这个区域，请从原入口重新移动。");
        } else if i32::from(row.expect("valid owner").level) < level {
            denial = Some(if level == 95 {
                "五陵的选图房间需要95级，子午街可从五陵街道进入。"
            } else {
                "达到17级后可前往五陵街道、星罗馆和司天鉴。"
            });
        }
        // This volatile bit changes before the ACK. Position, phase, saved
        // public location and all balances are untouched.
        if denial.is_none() && runtime.in_login_room && town == 38 && area == 0 {
            runtime.in_login_room = false;
        }
    }
    publish(&EntryPacket {
        class: 1,
        opcode: 745,
        body: if valid && denial.is_none() {
            vec![1]
        } else {
            vec![0, 19, 0]
        },
        compressed: false,
    })?;
    if let Some(denial) = denial {
        let mut feedback = Vec::new();
        crate::mailbox_commands::activity(&mut feedback, denial, true)
            .map_err(|_| std::io::Error::other("town area precheck feedback"))?;
        for frame in feedback {
            publish(&frame)?;
        }
    }
    Ok(())
}
