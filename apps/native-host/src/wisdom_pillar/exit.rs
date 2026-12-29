//! Direct C42 never substitutes the explicit Wisdom fragment settlement.
use super::{DUNGEON, invalid, session::State};
use crate::{
    entry_actor::ActorContext,
    store::{NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
    town_exit::{TownExitContext, TownExitRuntime},
    town_movement::resume::{self as town_resume, Policy, Position, TownResumeCatalog},
};
pub struct Publication<'a> {
    pub state: &'a State,
    pub read_current: bool,
    pub packet: Option<EntryPacket>,
}
pub struct Context<'a, 'b> {
    pub current_owner: bool,
    pub now: i64,
    pub actor: &'a ActorContext<'b>,
    pub resume_policy: Policy,
}
pub fn execute_factory_core(
    store: &NativeMysqlStore,
    state: &mut State,
    context: &Context<'_, '_>,
    mut publish: impl FnMut(Publication<'_>) -> Result<(), StoreError>,
) -> Result<bool, StoreError> {
    let mut read_current = false;
    if state.runtime.dungeon_id != DUNGEON {
        return Err(invalid());
    }
    if !context.current_owner
        || !matches!(
            state.runtime.phase.as_str(),
            "Town" | "Dungeon" | "DungeonSelect"
        )
    {
        publish(Publication {
            state,
            read_current,
            packet: Some(EntryPacket {
                class: 1,
                opcode: 42,
                body: vec![0, 20, 0],
                compressed: false,
            }),
        })?;
        return Ok(false);
    }
    let was_dungeon = state.runtime.phase == "Dungeon";
    // RetreatBeforeClear explicitly excludes Wisdom: no 600-second rest.
    // Its pre-entry position is installed before any title-return save.
    state.runtime.town = state.runtime.pre_dungeon_town;
    state.runtime.area = state.runtime.pre_dungeon_area;
    state.runtime.x = state.runtime.pre_dungeon_x;
    state.runtime.y = state.runtime.pre_dungeon_y;
    state.runtime.dir = state.runtime.pre_dungeon_dir;
    state.runtime.potion_ready_at.clear();
    state.runtime.pending_story_object = None;
    if was_dungeon
        && let Some(next) = crate::ordinary3_exit::title_return(&state.selected)?
        && crate::ordinary3_card_session::selected_matches_current(
            &state.snapshot,
            &state.selected,
        )?
    {
        let mut candidate = crate::ordinary3_pickup::commit_candidate(
            &state.snapshot,
            &state.selected,
            next,
            context.now,
        )?;
        candidate.state_json = crate::source_state_json::state(&candidate.state()?)?;
        match store.save_native_world_no_cera_delta_stage(
            &state.snapshot,
            &candidate,
            &state.snapshot.globals,
            true,
        ) {
            Ok(saved) => {
                state.snapshot = saved.snapshot;
                state.selected = crate::selection_switch::source_selected_runtime(
                    &state.snapshot,
                    &saved.character,
                )?;
                state.runtime.accepted_quests =
                    crate::quests::accepted_ids(&state.selected.state()?)?;
                read_current = true;
                publish(Publication {
                    state,
                    read_current,
                    packet: None,
                })?;
            }
            Err(StoreError::Unavailable | StoreError::RevisionConflict) => (),
            Err(e) => return Err(e),
        }
    }
    state.runtime.phase = "Town".to_owned();
    state.runtime.player_dead = false;
    let mut remembered = town_resume::State {
        snapshot: state.snapshot.clone(),
        selected: Some(state.selected.clone()),
        runtime: town_resume::Runtime {
            phase: "Town".to_owned(),
            in_login_room: state.runtime.in_login_room,
            seria_entry_town: state.runtime.seria_entry_town,
            position: Position {
                town: state.runtime.town,
                area: state.runtime.area,
                x: state.runtime.x,
                y: state.runtime.y,
                dir: state.runtime.dir,
            },
        },
    };
    let outcome = town_resume::remember(
        store,
        TownResumeCatalog::pinned()?,
        &mut remembered,
        context.resume_policy,
        context.current_owner,
        context.now,
    )?;
    if outcome == town_resume::RememberOutcome::CommitOutcomeUnknown {
        return Err(StoreError::CommitOutcomeUnknown);
    }
    if outcome == town_resume::RememberOutcome::Saved {
        read_current = true;
        state.snapshot = remembered.snapshot;
        state.selected = remembered.selected.ok_or_else(invalid)?;
        state.runtime.accepted_quests = crate::quests::accepted_ids(&state.selected.state()?)?;
    }
    state.runtime.in_login_room = remembered.runtime.in_login_room;
    publish(Publication {
        state,
        read_current,
        packet: None,
    })?;
    let mut location: TownExitRuntime =
        serde_json::from_value(serde_json::to_value(&state.runtime).map_err(|_| invalid())?)
            .map_err(|_| invalid())?;
    location.dungeon_id = 0;
    let plan = crate::town_exit::plan_source_selected(
        &state.snapshot,
        &state.selected,
        &[],
        &TownExitContext {
            selected: true,
            current_owner: true,
            now: context.now,
            runtime: &location,
            actor: context.actor,
        },
    )?;
    for mut packet in plan.packets {
        // The old tutorial publisher includes legacy ExitOp345. The pinned
        // fd72 C42 sends its active/completed snapshot directly, without it.
        if packet.opcode == 345 {
            continue;
        }
        if packet.opcode == 1734 {
            if let Some(physical) = state
                .snapshot
                .characters
                .iter()
                .find(|r| r.id == state.selected.id)
            {
                let fresh =
                    crate::selection_switch::source_selected_runtime(&state.snapshot, physical)?;
                packet.body =
                    crate::town_exit::reward_counts_body(&state.snapshot, &fresh, context.now)?;
            }
        }
        let clears_buff = packet.opcode == 474 && state.runtime.privilege_buff_entry != 0;
        let is_actor = packet.opcode == 2;
        publish(Publication {
            state,
            read_current,
            packet: Some(packet),
        })?;
        if clears_buff {
            state.runtime.privilege_buff_entry = 0;
        }
        if is_actor {
            state.runtime.need_town_avatar_resend = true;
            state.runtime.town_avatar_refresh_pending = true;
        }
    }
    Ok(read_current)
}
