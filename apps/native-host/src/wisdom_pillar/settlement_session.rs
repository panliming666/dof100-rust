//! C46's fragment, account record and character progress are three separate
//! saves. N1140 can fail after the first save, before Published is installed.
use super::{invalid, session::State, settlement};
use crate::{
    ordinary3_combat::LootRandom,
    ordinary3_settlement::{CardDraw, OrdinaryCardRound, draw_round},
    ordinary3_settlement_session::SettlementClock,
    store::{NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    PieceSave,
    Piece1140,
    Published,
    AdventureSave,
    QuestSave,
    Quest561,
    Pet,
    Cards,
    GuildSave,
    GuildFeedback,
    Result34,
    Experience37,
    Reward35,
    FinalQuest561,
    Fatigue36,
}
#[derive(Clone, Copy, Debug)]
pub struct Fault {
    pub stage: Stage,
    pub error: StoreError,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct Progress {
    pub read_current: bool,
    pub saved: bool,
    pub caught_piece: bool,
    pub caught_quest: bool,
    pub caught_guild: bool,
    pub mastery: Option<u64>,
}
pub struct Publication<'a> {
    pub stage: Stage,
    pub state: &'a State,
    pub progress: Progress,
    pub packet: Option<EntryPacket>,
}
fn packet(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body,
        compressed: false,
    }
}
fn fault(stage: Stage, error: StoreError) -> Fault {
    Fault { stage, error }
}
fn quests(state: &State, now: i64) -> Result<Vec<EntryPacket>, StoreError> {
    let view = crate::inventory::runtime_row(&state.snapshot, &state.selected, now)?;
    let catalog = crate::quests::NativeQuestCatalog::pinned()?;
    let active = crate::quest_progress::NativeQuestProgressView::new(
        &view,
        catalog,
        crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
        now,
    )?
    .active561()?;
    let empty = active == [0, 0, 0, 0];
    let mut packets = vec![packet(561, active)];
    if empty {
        packets.push(EntryPacket {
            class: 0,
            opcode: 342,
            compressed: true,
            body: catalog.completed342_body(&state.selected)?,
        });
    }
    Ok(packets)
}
pub struct Context<'a> {
    pub current_owner: bool,
    pub body: &'a [u8],
    pub guild: (u32, u32),
}
/// Factory activity profile, including the original independent pet and guild
/// stages. Each source save and each packet remains a separate boundary.
pub fn execute_factory_core(
    store: &NativeMysqlStore,
    state: &mut State,
    context: &Context<'_>,
    random: &mut impl LootRandom,
    mut clock: impl FnMut() -> SettlementClock,
    mut publish: impl FnMut(Publication<'_>) -> Result<(), StoreError>,
) -> Result<Progress, Fault> {
    let Context {
        current_owner,
        body,
        guild,
    } = *context;
    let mut progress = Progress::default();
    let old_level = state.selected.level;
    if !settlement::can_settle(&state.runtime, current_owner)
        .map_err(|e| fault(Stage::PieceSave, e))?
    {
        return Ok(progress);
    }
    let mut emit = |stage, state: &State, progress, packet| {
        publish(Publication {
            stage,
            state,
            progress,
            packet,
        })
        .map_err(|e| fault(stage, e))
    };
    let at = clock();
    let Some(plan) = settlement::piece_plan(
        &state.snapshot,
        &state.selected,
        &state.runtime,
        current_owner,
        at.now,
        random,
    )
    .map_err(|e| fault(Stage::PieceSave, e))?
    else {
        return Ok(progress);
    };
    if plan.piece.is_some() {
        if !crate::ordinary3_card_session::selected_matches_current(
            &state.snapshot,
            &state.selected,
        )
        .map_err(|e| fault(Stage::PieceSave, e))?
        {
            progress.caught_piece = true;
            return Ok(progress);
        }
        match store.save_native_world_no_cera_delta_stage(
            &state.snapshot,
            &plan.character,
            &plan.globals,
            true,
        ) {
            Ok(saved) => {
                state.snapshot = saved.snapshot;
                state.selected = crate::selection_switch::source_selected_runtime(
                    &state.snapshot,
                    &saved.character,
                )
                .map_err(|e| fault(Stage::PieceSave, e))?;
                progress.saved = true;
                progress.read_current = true;
            }
            Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
                progress.caught_piece = true;
                return Ok(progress);
            }
            Err(e) => return Err(fault(Stage::PieceSave, e)),
        }
        emit(Stage::PieceSave, state, progress, None)?;
        let packet = settlement::piece_packet(&state.snapshot.globals, &state.selected.account_id)
            .map_err(|e| fault(Stage::Piece1140, e))?;
        emit(Stage::Piece1140, state, progress, Some(packet))?;
    }
    let pet_before =
        super::pet_progress::equipped(&state.selected).map_err(|e| fault(Stage::QuestSave, e))?;
    state.runtime.settlement_published = true;
    emit(Stage::Published, state, progress, None)?;
    let globals = settlement::record_adventure(
        &state.snapshot,
        &state.selected,
        &state.runtime,
        clock().now,
    )
    .map_err(|e| fault(Stage::AdventureSave, e))?;
    if globals != state.snapshot.globals {
        let physical = state
            .snapshot
            .characters
            .iter()
            .find(|r| r.id == state.selected.id)
            .ok_or_else(|| fault(Stage::AdventureSave, invalid()))?;
        let saved = store
            .save_native_world_no_cera_delta_stage(&state.snapshot, physical, &globals, true)
            .map_err(|e| fault(Stage::AdventureSave, e))?;
        state.snapshot = saved.snapshot;
        progress.saved = true;
    }
    let at = clock();
    let mut changed_quest = false;
    if let Some(candidate) = settlement::settlement_progress_candidate(
        &state.snapshot,
        &state.selected,
        &state.runtime,
        at.now,
    )
    .map_err(|e| fault(Stage::QuestSave, e))?
    {
        if crate::ordinary3_card_session::selected_matches_current(&state.snapshot, &state.selected)
            .map_err(|e| fault(Stage::QuestSave, e))?
        {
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
                    )
                    .map_err(|e| fault(Stage::QuestSave, e))?;
                    progress.saved = true;
                    progress.read_current = true;
                    changed_quest = true;
                }
                Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
                    progress.caught_quest = true
                }
                Err(e) => return Err(fault(Stage::QuestSave, e)),
            }
        } else {
            progress.caught_quest = true;
        }
    }
    if changed_quest {
        emit(Stage::QuestSave, state, progress, None)?;
        super::pet_progress::publish_growth(
            &state.snapshot,
            &state.selected,
            pet_before.as_ref(),
            at.now,
            guild,
            |packet| emit(Stage::Pet, state, progress, Some(packet)).map_err(|f| f.error),
        )
        .map_err(|e| fault(Stage::Pet, e))?;
        for packet in quests(state, at.now).map_err(|e| fault(Stage::Quest561, e))? {
            emit(Stage::Quest561, state, progress, Some(packet))?;
        }
    }
    // The original constructor consumes its ordinary free/paid/gold draws
    // before NoOrdinaryCard zeroes the same sole authoritative round.
    if state.runtime.cards.round.is_none() {
        draw_round(
            state.selected.level,
            state.runtime.cards.card_equipment,
            random,
        )
        .map_err(|e| fault(Stage::Cards, e))?;
        state.runtime.cards.card_equipment = 0;
        state.runtime.cards.round = Some(OrdinaryCardRound::solo(
            state.selected.id,
            CardDraw {
                free: 0,
                paid: 0,
                gold: 0,
            },
        ));
    }
    state.runtime.cards.free_card_claimed = true;
    state
        .runtime
        .cards
        .round
        .as_mut()
        .ok_or_else(|| fault(Stage::Cards, invalid()))?
        .rewards
        .insert(0, state.runtime.cards.card_equipment);
    emit(Stage::Cards, state, progress, None)?;
    // GuildDo(Clear) stages the guild and unchanged character in a new
    // SaveFile transaction. Its caught failure still reaches N34.
    let at = clock();
    let mut guild_plan = crate::guild::clear::wisdom(
        &state.snapshot,
        &state.selected,
        || {
            store
                .account_snapshot_with_all_characters(&state.selected.account_id)
                .map(|(_, roster)| roster)
        },
        &state.runtime,
        old_level,
        at.now,
        at.ticks,
    )
    .map_err(|e| fault(Stage::GuildSave, e))?;
    if let Some(globals) = guild_plan.globals {
        let physical = state
            .snapshot
            .characters
            .iter()
            .find(|r| r.id == state.selected.id)
            .ok_or_else(|| fault(Stage::GuildSave, invalid()))?;
        match store.save_native_world_no_cera_delta_stage(&state.snapshot, physical, &globals, true)
        {
            Ok(saved) => {
                state.snapshot = saved.snapshot;
                progress.saved = true;
                emit(Stage::GuildSave, state, progress, None)?;
            }
            Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
                progress.caught_guild = true;
                guild_plan.message = crate::guild::clear::SAVE_FAILED.to_owned();
            }
            Err(e) => return Err(fault(Stage::GuildSave, e)),
        }
    }
    if !guild_plan.message.is_empty() {
        for packet in crate::guild::create::feedback(&guild_plan.message, false)
            .map_err(|e| fault(Stage::GuildFeedback, e))?
        {
            emit(Stage::GuildFeedback, state, progress, Some(packet))?;
        }
    }
    let at = clock();
    let elapsed = if state.runtime.dungeon_entered_at_ticks == 0 {
        0
    } else {
        at.ticks
            .saturating_sub(state.runtime.dungeon_entered_at_ticks)
            .div_euclid(10_000)
            .clamp(0, i64::from(i32::MAX)) as u32
    };
    emit(
        Stage::Result34,
        state,
        progress,
        Some(packet(
            34,
            crate::ordinary3_settlement::play_result(
                state.selected.id,
                elapsed,
                body.get(10).copied().unwrap_or(0),
            ),
        )),
    )?;
    let experience =
        crate::tutorial_combat::experience_packet(&state.selected, &state.snapshot.globals)
            .map_err(|e| fault(Stage::Experience37, e))?;
    if state.selected.level >= 100 {
        progress.mastery = Some(
            crate::tutorial_combat::character_mastery(&state.snapshot.globals, &state.selected)
                .map_err(|e| fault(Stage::Experience37, e))?,
        );
    }
    emit(Stage::Experience37, state, progress, Some(experience))?;
    let clear = STANDARD
        .decode(
            settlement::metadata().map_err(|e| fault(Stage::Reward35, e))?["ClearReward"]
                .as_str()
                .ok_or_else(|| fault(Stage::Reward35, invalid()))?,
        )
        .map_err(|_| fault(Stage::Reward35, invalid()))?;
    emit(Stage::Reward35, state, progress, Some(packet(35, clear)))?;
    for packet in quests(state, at.now).map_err(|e| fault(Stage::FinalQuest561, e))? {
        emit(Stage::FinalQuest561, state, progress, Some(packet))?;
    }
    let value = state
        .selected
        .state()
        .map_err(|e| fault(Stage::Fatigue36, e))?;
    let limit = value
        .get("fatigue_limit")
        .map_or(Some(156), serde_json::Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(|| fault(Stage::Fatigue36, invalid()))?
        .clamp(0, 65535) as u16;
    let left = super::entry::fatigue(&value, at.now).clamp(0, i32::from(limit)) as u16;
    let mut fatigue = limit.saturating_sub(left).to_le_bytes().to_vec();
    fatigue.extend(limit.to_le_bytes());
    fatigue.extend([0; 6]);
    emit(Stage::Fatigue36, state, progress, Some(packet(36, fatigue)))?;
    Ok(progress)
}
