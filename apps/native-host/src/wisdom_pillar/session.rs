//! C16's paid world save is separate from every subsequent publication.
use super::{
    DUNGEON,
    entry::{self, CostSettings},
    invalid,
    rewards::{self, RewardSettings},
};
use crate::{
    entry_actor::ActorContext,
    ordinary3_combat::{LootRandom, TrustedLootRandom},
    ordinary3_entry::Ordinary3Context,
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};

#[derive(Clone)]
pub struct State {
    pub snapshot: NativeAccountSnapshot,
    pub selected: CharacterRecord,
    pub runtime: RoomRuntime,
}
pub struct Context<'a, 'b> {
    pub members: usize,
    pub current_owner: bool,
    pub body: &'a [u8],
    pub now: i64,
    pub entered_ticks: i64,
    pub actor: &'a ActorContext<'b>,
    pub costs: &'a CostSettings,
    pub rewards: RewardSettings,
    pub fatigue_multiplier: i32,
    pub loopback: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Check,
    Save,
    Publish,
}
pub struct Publication {
    pub saved: bool,
    pub state: State,
    pub packet: Option<EntryPacket>,
}
pub struct ResultState {
    pub saved: bool,
    pub state: State,
    pub admitted: bool,
    pub fault: Option<(Stage, StoreError)>,
}
pub struct Admission {
    difficulty: u8,
    reward: super::RewardPlan,
}
pub enum Decision {
    Rejected(Vec<EntryPacket>),
    Allowed(Admission),
}
/// Source freezes rewards after its entry checks and before RememberPublicTown.
/// The token is server-created and consumed once by the later payment stage.
pub fn prepare(
    state: &State,
    context: &Context<'_, '_>,
    random: &mut impl LootRandom,
) -> Result<Decision, StoreError> {
    if let Some(packets) = rejection(state, context)? {
        return Ok(Decision::Rejected(packets));
    }
    Ok(Decision::Allowed(Admission {
        difficulty: context.body[4],
        reward: rewards::prepare(context.body[4], context.rewards, random)?,
    }))
}
fn packet(body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 1,
        opcode: 16,
        body,
        compressed: false,
    }
}
/// Original story-gate denial order. This solo service does not admit a party
/// or a specialized channel; its host establishes those independent contexts.
fn rejection(
    state: &State,
    context: &Context<'_, '_>,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    if context.body.len() < 5 || context.body[4] > 4 {
        return Ok(Some(vec![packet(vec![0, 0, 0])]));
    }
    let row = &state.selected;
    if matches!(state.runtime.phase.as_str(), "Selected" | "TutorialPreview")
        && row.state()?["tutorial_finished"] != true
    {
        return Ok(Some(vec![packet(vec![0, 20, 0])]));
    }
    if state.runtime.phase != "Town" {
        return Ok(Some(vec![]));
    }
    if !context.current_owner {
        return Ok(Some(vec![packet(vec![0, 20, 0])]));
    }
    let done = crate::quests::NativeQuestCatalog::pinned()?.effective_completed(row)?;
    let state_json = row.state()?;
    let fatigue = entry::fatigue(&state_json, context.now);
    let reason = if state.runtime.town != 78 || state.runtime.area != 0 {
        Some("请从任务指引所示的区域入口重新选择地下城。".to_owned())
    } else if row.level < 96 {
        Some(format!("需要 96 级，当前 {} 级。", row.level))
    } else if context.members > 1 {
        Some("本图最多 1 人，可以单人进入。".to_owned())
    } else if context.fatigue_multiplier != 0 && fatigue < 1 {
        Some(format!("需要 1 点疲劳，当前 {fatigue} 点。"))
    } else if context.body[4] > 1 {
        Some("请按当前剧情可选的难度重新选图。".to_owned())
    } else if !done.contains(&12173) && !done.contains(&12196) {
        Some("请先完成「[智慧的引导]时间的呼唤」或「[风暴航路]比拉谢尔的首个目的地」。".to_owned())
    } else if !done.contains(&12177) {
        Some("请先交付任务 12177。".to_owned())
    } else {
        None
    };
    if let Some(reason) = reason {
        let mut packets = vec![packet(vec![0, 20, 0])];
        crate::ordinary3_entry::feedback(&mut packets, &format!("入场 · {reason}"))?;
        return Ok(Some(packets));
    }
    if entry::cost(&state_json, context.now, context.costs)?.is_none() {
        return Ok(Some(vec![packet(vec![0, 4, 0, 0])]));
    }
    Ok(None)
}
pub fn execute<P>(
    store: &NativeMysqlStore,
    state: State,
    context: &Context<'_, '_>,
    publisher: P,
) -> ResultState
where
    P: FnMut(Publication) -> Result<(), StoreError>,
{
    execute_with_random(store, state, context, &mut TrustedLootRandom, publisher)
}
pub fn execute_with_random<P>(
    store: &NativeMysqlStore,
    state: State,
    context: &Context<'_, '_>,
    random: &mut impl LootRandom,
    mut publisher: P,
) -> ResultState
where
    P: FnMut(Publication) -> Result<(), StoreError>,
{
    let mut result = ResultState {
        saved: false,
        state,
        admitted: false,
        fault: None,
    };
    if let Err((stage, error)) = inner(store, &mut result, context, random, None, &mut publisher) {
        result.fault = Some((stage, error));
    }
    result
}
pub fn execute_prepared<P>(
    store: &NativeMysqlStore,
    state: State,
    context: &Context<'_, '_>,
    admission: Admission,
    mut publisher: P,
) -> ResultState
where
    P: FnMut(Publication) -> Result<(), StoreError>,
{
    let mut result = ResultState {
        saved: false,
        state,
        admitted: false,
        fault: None,
    };
    if let Err(fault) = inner(
        store,
        &mut result,
        context,
        &mut TrustedLootRandom,
        Some(admission),
        &mut publisher,
    ) {
        result.fault = Some(fault);
    }
    result
}
fn emit(
    result: &ResultState,
    packet: Option<EntryPacket>,
    publisher: &mut impl FnMut(Publication) -> Result<(), StoreError>,
) -> Result<(), (Stage, StoreError)> {
    publisher(Publication {
        saved: result.saved,
        state: result.state.clone(),
        packet,
    })
    .map_err(|e| (Stage::Publish, e))
}
fn inner(
    store: &NativeMysqlStore,
    result: &mut ResultState,
    context: &Context<'_, '_>,
    random: &mut impl LootRandom,
    admission: Option<Admission>,
    publisher: &mut impl FnMut(Publication) -> Result<(), StoreError>,
) -> Result<(), (Stage, StoreError)> {
    let check = |e| (Stage::Check, e);
    if context
        .body
        .get(..4)
        .map(|b| u32::from_le_bytes(b.try_into().expect("four bytes")))
        != Some(DUNGEON)
    {
        return Err(check(invalid()));
    }
    let decision = match admission {
        Some(token) => Decision::Allowed(token),
        None => prepare(&result.state, context, random).map_err(check)?,
    };
    let reward = match decision {
        Decision::Rejected(packets) => {
            for packet in packets {
                emit(result, Some(packet), publisher)?;
            }
            return Ok(());
        }
        Decision::Allowed(token) => {
            if context.body.get(4) != Some(&token.difficulty) {
                return Err(check(invalid()));
            }
            token.reward
        }
    };
    let before = result.state.selected.clone();
    // The source assigns these before PrepareQuestDungeon and retains them on
    // a failed payment/CAS, while Map/Phase and Selected still stay unchanged.
    let runtime = &mut result.state.runtime;
    runtime.dungeon_id = DUNGEON;
    runtime.dungeon_difficulty = context.body[4];
    runtime.pre_dungeon_town = runtime.town;
    runtime.pre_dungeon_area = runtime.area;
    runtime.pre_dungeon_x = runtime.x;
    runtime.pre_dungeon_y = runtime.y;
    runtime.pre_dungeon_dir = runtime.dir;
    emit(result, None, publisher)?;
    let render_runtime = result.state.runtime.clone();
    let next = entry::debit(
        &before,
        context.body[4],
        context.now,
        context.costs,
        context.fatigue_multiplier,
    )
    .map_err(check)?;
    let current =
        crate::ordinary3_card_session::selected_matches_current(&result.state.snapshot, &before)
            .map_err(check)?;
    let Some(next) = next.filter(|_| current) else {
        emit(result, Some(packet(vec![0, 20, 0])), publisher)?;
        return Ok(());
    };
    if next != before {
        let physical =
            crate::selection_switch::source_selected_physical(&result.state.snapshot, &before)
                .map_err(check)?;
        let candidate =
            crate::selection_switch::source_selected_physical(&result.state.snapshot, &next)
                .map_err(check)?;
        let mut candidate = crate::selection_switch::commit_projection(
            &result.state.snapshot,
            &physical,
            &candidate,
            context.now,
        )
        .map_err(check)?;
        candidate.state_json =
            crate::source_state_json::state(&candidate.state().map_err(check)?).map_err(check)?;
        match store.save_native_character_no_cera_delta_stage(&result.state.snapshot, &candidate) {
            Ok(saved) => {
                result.saved = true;
                result.state.selected = crate::selection_switch::source_selected_runtime(
                    &saved.snapshot,
                    &saved.character,
                )
                .map_err(check)?;
                result.state.snapshot = saved.snapshot;
            }
            Err(StoreError::RevisionConflict | StoreError::Unavailable) => {
                emit(result, Some(packet(vec![0, 20, 0])), publisher)?;
                return Ok(());
            }
            Err(error) => return Err((Stage::Save, error)),
        }
    }
    let prefix = if result.state.selected != before {
        result.state.runtime.accepted_quests =
            crate::quests::accepted_ids(&result.state.selected.state().map_err(check)?)
                .map_err(check)?;
        emit(result, None, publisher)?;
        entry::inventory_changes(&before, &result.state.selected, context.now).map_err(check)?
    } else {
        Vec::new()
    };
    let prefix_count = prefix.len();
    for packet in prefix {
        emit(result, Some(packet), publisher)?;
    }
    let value = random
        .draw(crate::ordinary3_combat::DrawKind::NextMax, 0, 4)
        .map_err(check)?;
    let index = usize::try_from(value)
        .ok()
        .filter(|v| *v < 4)
        .ok_or_else(|| check(invalid()))?;
    let boss = super::metadata().map_err(check)?["Rooms"][index]["Map"]
        .as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or_else(|| check(invalid()))?;
    let render = entry::after_commit(
        &result.state.snapshot,
        &before,
        &result.state.selected,
        &Ordinary3Context {
            selected: true,
            current_owner: true,
            now: context.now,
            entered_ticks: context.entered_ticks,
            loopback: context.loopback,
            runtime: &render_runtime,
            actor: context.actor,
        },
        context.body[4],
        boss,
        reward,
    )
    .map_err(check)?;
    let pending = render.runtime.pending_room;
    let loaded = render.runtime.room_load;
    result.state.runtime = render.runtime;
    result.state.runtime.pending_room = None;
    result.state.runtime.room_load = render_runtime.room_load;
    result.admitted = true;
    emit(result, None, publisher)?;
    for packet in render.packets.into_iter().skip(prefix_count) {
        let map = packet.class == 0 && packet.opcode == 29;
        if map {
            result.state.runtime.pending_room = pending;
            emit(result, None, publisher)?;
        }
        emit(result, Some(packet), publisher)?;
        if map {
            result.state.runtime.room_load = loaded;
            emit(result, None, publisher)?;
        }
    }
    Ok(())
}
