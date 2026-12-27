//! C42 keeps RecordRetreat and the title-return commit as independent saves.
use crate::{
    entry_actor::ActorContext,
    ordinary3_exit::{self, Ordinary3ExitContext, Ordinary3ExitPlan},
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
    town_rest::{self, TownRestCache},
};

pub struct OrdinaryExitStep {
    pub snapshot: NativeAccountSnapshot,
    pub character: CharacterRecord,
    pub runtime: RoomRuntime,
    /// Core response only. The host's usual post dispatch publishes stamina.
    pub packets: Vec<EntryPacket>,
    pub rest_cache: Option<TownRestCache>,
    pub rest_failed: Option<StoreError>,
    pub title_failed: Option<StoreError>,
    pub reset_tick: Option<i64>,
}

fn planned(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    route: (&Ordinary3ExitContext<'_, '_>, bool),
    rest_ok: bool,
    title_ok: bool,
) -> Result<Ordinary3ExitPlan, StoreError> {
    let (context, after_card_attempt) = route;
    let planner = if after_card_attempt {
        ordinary3_exit::plan_after_card_attempt
    } else {
        ordinary3_exit::plan
    };
    planner(
        snapshot,
        row,
        body,
        &Ordinary3ExitContext {
            rest_store_ok: rest_ok,
            title_store_ok: title_ok,
            ..*context
        },
    )
}

/// The cached snapshot must describe the selected physical row, including the
/// account fixed pool. A definite rejected save does not undo a preceding save.
pub fn prepare_exit(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3ExitContext<'_, '_>,
    cache: Option<&TownRestCache>,
    monotonic: impl FnMut() -> Result<i64, StoreError>,
) -> Result<OrdinaryExitStep, StoreError> {
    prepare_exit_route(
        store,
        snapshot,
        row,
        body,
        (context, false),
        cache,
        monotonic,
    )
}

/// Continue the original C42 only after its preceding card helper has actually
/// returned. A failed free-card attempt still reaches C42; no claimed flag is
/// manufactured to bypass the ordinary plan's unprocessed-card guard.
pub fn prepare_exit_after_card_attempt(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3ExitContext<'_, '_>,
    cache: Option<&TownRestCache>,
    monotonic: impl FnMut() -> Result<i64, StoreError>,
) -> Result<OrdinaryExitStep, StoreError> {
    prepare_exit_route(
        store,
        snapshot,
        row,
        body,
        (context, true),
        cache,
        monotonic,
    )
}

fn prepare_exit_route(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    route: (&Ordinary3ExitContext<'_, '_>, bool),
    cache: Option<&TownRestCache>,
    mut monotonic: impl FnMut() -> Result<i64, StoreError>,
) -> Result<OrdinaryExitStep, StoreError> {
    if snapshot.account.id != row.account_id || !snapshot.characters.iter().any(|r| r == row) {
        return Err(StoreError::RevisionConflict);
    }
    let first = planned(snapshot, row, body, route, true, true)?;
    let mut physical = row.clone();
    let mut committed = snapshot.clone();
    let mut rest_failed = None;
    let mut title_failed = None;
    if let Some(candidate) = first.rest_candidate.as_ref() {
        match store.commit_exit_character(&physical, candidate) {
            Ok(step) => {
                physical = step.character;
                committed = step.snapshot;
            }
            Err(e @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                rest_failed = Some(e)
            }
            Err(e) => return Err(e),
        }
    }
    let after_rest = planned(snapshot, row, body, route, rest_failed.is_none(), true)?;
    // Source resets the timer here, before attempting the independent title save.
    let reset_tick = after_rest
        .town_rest_reset
        .map(|_| monotonic())
        .transpose()?;
    if let Some(candidate) = after_rest.title_candidate.as_ref() {
        match store.commit_exit_character(&physical, candidate) {
            Ok(step) => {
                physical = step.character;
                committed = step.snapshot;
            }
            Err(e @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                title_failed = Some(e)
            }
            Err(e) => return Err(e),
        }
    }
    let mut final_plan = planned(
        snapshot,
        row,
        body,
        route,
        rest_failed.is_none(),
        title_failed.is_none(),
    )?;
    if physical != final_plan.character {
        return Err(StoreError::InvalidRecord);
    }
    let rest_cache = if let Some(tick) = reset_tick {
        let packet = final_plan.packets.pop().ok_or(StoreError::InvalidRecord)?;
        if packet.class != 0 || packet.opcode != 4 || packet.body != [50] {
            return Err(StoreError::InvalidRecord);
        }
        Some(town_rest::reset(&physical, 600, true, tick))
    } else {
        cache.cloned()
    };
    Ok(OrdinaryExitStep {
        snapshot: committed,
        character: physical,
        runtime: final_plan.runtime,
        packets: final_plan.packets,
        rest_cache,
        rest_failed,
        title_failed,
        reset_tick,
    })
}

/// Resolve the same ordinary channel actor context as other session publishers.
pub fn actor<'a>(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    adventure_name: &'a str,
    adventure_level: u8,
    now: i64,
    guild: (u32, u32),
) -> Result<ActorContext<'a>, StoreError> {
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &snapshot.account.id)?;
    Ok(ActorContext {
        region: 99,
        channel: 14,
        adventure_name,
        adventure_level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: crate::social_state::standing(
            &snapshot.globals,
            &snapshot.account.id,
            i32::from(row.id),
        )?,
        guild_id: guild.0,
        guild_group: guild.1,
    })
}
