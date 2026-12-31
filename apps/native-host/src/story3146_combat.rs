//! Strict current-owner combat scope for the original ordinary 3146 story.
//! No entry creation, object report, quest completion, or settlement.
use crate::{
    ordinary3_combat::{story3146_enemy_ids, story3146_layout},
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use dof100_domain::native_ordinary_pickup_receipt::{CardReceiptPhase, GroundReceiptKey};
use serde_json::Value;
use std::collections::BTreeSet;

const QUEST: u32 = 3146;
const DUNGEON: u32 = 3;
const SCENE_STEP: u32 = 3157;
const MAP_STEP: u32 = 3054;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn no_pending(state: &Value, key: &str) -> bool {
    state.get(key).is_none_or(|value| {
        value.is_null() || value.as_object().is_some_and(|items| items.is_empty())
    })
}

/// Keep the previously completed natural 3145 archive as an independent
/// prior receipt. It must never be adopted as a receipt for this current run.
fn original_archive(
    state: &Value,
    entry_ticks: i64,
    confirmed: &BTreeSet<GroundReceiptKey>,
) -> bool {
    let Some(previous) = state.get("story_clear_entry").and_then(Value::as_i64) else {
        return false;
    };
    previous > 0
        && previous < entry_ticks
        && crate::story3146_archive::live_receipts(
            state,
            previous,
            entry_ticks,
            CardReceiptPhase::BeforeCurrentClaim,
            confirmed,
        )
        && no_pending(state, "pending_story_cards")
        && no_pending(state, "pending_story_card_mail")
}

/// Only an already admitted, physically current, same-visit ordinary route
/// with the original scene step completed may use this normal combat path.
/// Recovery/re-entry without the actual scene observation is not inferred.
pub(crate) fn route_supported(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    if !current_owner
        || snapshot.account.id != row.account_id
        || !snapshot.characters.iter().any(|physical| physical == row)
        || row.job != 9
        || !(3..100).contains(&row.level)
        || runtime.phase != "Dungeon"
        || runtime.dungeon_id != DUNGEON
        || runtime.dungeon_difficulty != 0
        || runtime.siroco_chain_quest != QUEST
        || runtime.pre_dungeon_town != 38
        || runtime.pre_dungeon_area != 2
        || !runtime.material_run_paid
        || runtime.dungeon_entered_at_ticks <= 0
        || runtime.entry_pet_serial != 0
        || runtime.pet_fatigue_paid != 0
        || runtime.player_dead
        || runtime.settlement_started
        || runtime.settlement_published
        || runtime.pending_room.is_some()
        || runtime.room_load
        || runtime.pending_story_object.is_some()
        || runtime.pending_story_walk.is_some()
        || runtime.accepted_quests.as_slice() != [QUEST, MAP_STEP]
        || snapshot
            .globals
            .get("DevilServices")
            .and_then(|services| services.get(&row.account_id))
            .is_some_and(|value| !value.is_null())
    {
        return Ok(false);
    }
    let Some(confirmed) =
        crate::story3146_pickup::confirmed_keys(snapshot, row, runtime, current_owner)?
    else {
        return Ok(false);
    };
    let state = row.state()?;
    let done = crate::quests::ids(&state, "completed_quests")?;
    let active = crate::quests::accepted_ids(&state)?;
    if state.get("tutorial_finished").and_then(Value::as_bool) != Some(true)
        || !state.get("accepted_quests").is_some_and(Value::is_array)
        || !state.get("completed_quests").is_some_and(Value::is_array)
        || active.as_slice() != [QUEST, MAP_STEP]
        || done.len() != 3
        || done.iter().copied().collect::<BTreeSet<_>>() != BTreeSet::from([3145, 4873, SCENE_STEP])
        || !original_archive(&state, runtime.dungeon_entered_at_ticks, &confirmed)
    {
        return Ok(false);
    }
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    let active = active.into_iter().collect::<BTreeSet<_>>();
    let done = done.into_iter().collect::<BTreeSet<_>>();
    if !quests.acceptance_character_eligible(row, QUEST)?
        || !quests.acceptance_character_eligible(row, MAP_STEP)?
        || !quests.finish_step_allowed(MAP_STEP, &active, &done)
        || quests.next_accept_step(QUEST, &done) != Some(MAP_STEP)
    {
        return Ok(false);
    }

    let layout = story3146_layout()?;
    if runtime.active_dungeon_route.as_ref()
        != Some(&serde_json::to_value(layout).map_err(|_| invalid())?)
        || runtime.map_id == layout.first
        || runtime.destroyed_quest_objects.len() != 1
        || !runtime
            .destroyed_quest_objects
            .get(&layout.first)
            .is_some_and(|objects| objects.len() == 1 && objects.get(&13099) == Some(&1))
    {
        return Ok(false);
    }

    let Some((index, cell)) = layout
        .rooms
        .iter()
        .enumerate()
        .find(|(_, cell)| cell.id == runtime.map_id)
    else {
        return Ok(false);
    };
    if i32::try_from(index).map_err(|_| invalid())? != runtime.room
        || !runtime
            .loaded_rooms
            .contains(&[u32::from(cell.x), u32::from(cell.y), cell.id])
    {
        return Ok(false);
    }

    let mut visited = BTreeSet::new();
    if runtime.loaded_rooms.iter().any(|loaded| {
        !visited.insert(loaded[2])
            || !layout
                .rooms
                .iter()
                .any(|room| *loaded == [u32::from(room.x), u32::from(room.y), room.id])
    }) || !visited.contains(&layout.first)
    {
        return Ok(false);
    }
    let mut killed = 0usize;
    for (map, dead) in &runtime.killed_by_map {
        if !visited.contains(map) || !story3146_enemy_ids(*map)?.is_superset(dead) {
            return Ok(false);
        }
        killed = killed.checked_add(dead.len()).ok_or_else(invalid)?;
    }
    Ok(i32::try_from(killed).map_err(|_| invalid())? == runtime.kills)
}

/// Preserve the existing live route/terminal/settled authority. Pickup may
/// consume only original tracked ground in the current run, before its
/// current free card is claimed; a closed archive is never an entry proof.
pub(crate) fn pickup_route_supported(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    if runtime.cards.free_card_claimed {
        return Ok(false);
    }
    if runtime.settlement_published {
        let Some(settled) = runtime.story3146_settled.as_ref() else {
            return Ok(false);
        };
        return Ok(settled
            .archive_entries(snapshot, row, runtime, current_owner)?
            .is_some());
    }
    if runtime.story3146_settled.is_some() {
        return Ok(false);
    }
    if runtime.settlement_started {
        let Some(terminal) = runtime.story3146_terminal.as_ref() else {
            return Ok(false);
        };
        return terminal.matches_current(snapshot, row, runtime, current_owner);
    }
    if runtime.story3146_terminal.is_some() {
        return Ok(false);
    }
    route_supported(snapshot, row, runtime, current_owner)
}

/// The original already-confirmed terminal death is a read-only replay,
/// not another kill or permission to enter the completed story.
pub(super) fn terminal_replay_supported(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    actor: u32,
) -> Result<bool, StoreError> {
    if !current_owner || runtime.story3146_settled.is_some() || actor > u32::from(u16::MAX) {
        return Ok(false);
    }
    let Some(terminal) = runtime.story3146_terminal.as_ref() else {
        return Ok(false);
    };
    if !terminal.matches_current(snapshot, row, runtime, current_owner)? {
        return Ok(false);
    }
    Ok(runtime
        .killed_by_map
        .get(&runtime.map_id)
        .is_some_and(|dead| dead.contains(&actor))
        && story3146_enemy_ids(runtime.map_id)?.contains(&actor))
}

/// The ordinary combat planner selects only an existing eligible enemy from
/// the actual current loaded source room. Its verified event is still
/// processed by the existing physical save / production random path.
pub(crate) fn actor_supported(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    actor: u32,
) -> Result<bool, StoreError> {
    if !route_supported(snapshot, row, runtime, current_owner)? {
        return Ok(false);
    }
    Ok(story3146_enemy_ids(runtime.map_id)?.contains(&actor))
}

/// Private actual terminal witness. A route ID, client action, or an externally
/// supplied domain projection is not sufficient to create this token.
pub(crate) struct VerifiedStory3146Clear {
    account: String,
    character: u16,
    revision: i64,
    entry_ticks: i64,
    prior_entry_ticks: i64,
    map: u32,
    maze: u8,
}

fn terminal_scope(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    if !route_supported(snapshot, row, runtime, current_owner)? {
        return Ok(false);
    }
    let layout = story3146_layout()?;
    let state = row.state()?;
    // The source's normal accepted/completed order is preserved. Do not
    // filter invalid raw fields into a convincing terminal projection.
    if state["accepted_quests"] != serde_json::json!([QUEST, MAP_STEP])
        || state["completed_quests"] != serde_json::json!([3145, 4873, SCENE_STEP])
        || runtime.map_id != layout.boss
    {
        return Ok(false);
    }
    let enemies = story3146_enemy_ids(layout.boss)?;
    let Some(confirmed) = runtime.killed_by_map.get(&layout.boss) else {
        return Ok(false);
    };
    // The original route's map step is a terminal-room proof; it is not
    // the preceding story's WisdomReady marker or a global kill count.
    Ok(!enemies.is_empty() && *confirmed == enemies)
}

/// Called only after the existing ordinary combat stages have adopted the
/// real confirmed enemy and its independent physical prefix. No caller can
/// provide a claimed clear boolean or construct the token itself.
pub(crate) fn verify_target_clear(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<Option<VerifiedStory3146Clear>, StoreError> {
    if !terminal_scope(snapshot, row, runtime, current_owner)? {
        return Ok(None);
    }
    Ok(Some(VerifiedStory3146Clear {
        account: row.account_id.clone(),
        character: row.id,
        revision: snapshot.revision,
        entry_ticks: runtime.dungeon_entered_at_ticks,
        prior_entry_ticks: row.state()?["story_clear_entry"]
            .as_i64()
            .ok_or_else(invalid)?,
        map: runtime.map_id,
        maze: story3146_layout()?.maze,
    }))
}

// Connection-local evidence only. The opaque representation cannot be
// deserialized or constructed by other modules, and never grants assets.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedStory3146PostTerminal {
    account: String,
    character: u16,
    revision: i64,
    entry_ticks: i64,
    prior_entry_ticks: i64,
    map: u32,
    maze: u8,
    loaded_rooms: Vec<[u32; 3]>,
    killed_by_map: std::collections::BTreeMap<u32, BTreeSet<u32>>,
}

impl VerifiedStory3146PostTerminal {
    pub(crate) fn archive_entries(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<Option<(i64, i64)>, StoreError> {
        Ok(self
            .matches_current(snapshot, row, runtime, current_owner)?
            .then_some((self.prior_entry_ticks, self.entry_ticks)))
    }

    pub(crate) fn matches_current(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if runtime.settlement_published
            || !self.same_current_terminal(snapshot, row, runtime, current_owner)?
        {
            return Ok(false);
        }
        let Some(confirmed) =
            crate::story3146_pickup::confirmed_keys(snapshot, row, runtime, current_owner)?
        else {
            return Ok(false);
        };
        let state = row.state()?;
        Ok(
            state["story_clear_entry"].as_i64() == Some(self.prior_entry_ticks)
                && original_archive(&state, self.entry_ticks, &confirmed),
        )
    }

    fn same_current_terminal(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if !current_owner
            || snapshot.account.id != self.account
            || row.account_id != self.account
            || row.id != self.character
            || row.job != 9
            || !(3..100).contains(&row.level)
            || snapshot.revision < self.revision
            || !snapshot.characters.iter().any(|physical| physical == row)
            || runtime.phase != "Dungeon"
            || runtime.dungeon_id != DUNGEON
            || runtime.dungeon_difficulty != 0
            || runtime.siroco_chain_quest != QUEST
            || runtime.dungeon_entered_at_ticks != self.entry_ticks
            || runtime.map_id != self.map
            || !runtime.material_run_paid
            || runtime.entry_pet_serial != 0
            || runtime.pet_fatigue_paid != 0
            || runtime.player_dead
            || !runtime.settlement_started
            || runtime.pending_room.is_some()
            || runtime.room_load
            || runtime.pending_story_object.is_some()
            || runtime.pending_story_walk.is_some()
            || runtime.accepted_quests.as_slice() != [QUEST]
            || runtime.loaded_rooms != self.loaded_rooms
            || runtime.killed_by_map != self.killed_by_map
        {
            return Ok(false);
        }
        let layout = story3146_layout()?;
        let enemies = story3146_enemy_ids(layout.boss)?;
        let state = row.state()?;
        Ok(self.maze == layout.maze
            && self.map == layout.boss
            && runtime.active_dungeon_route.as_ref()
                == Some(&serde_json::to_value(layout).map_err(|_| invalid())?)
            && !enemies.is_empty()
            && runtime.killed_by_map.get(&layout.boss) == Some(&enemies)
            && state["tutorial_finished"].as_bool() == Some(true)
            && state["accepted_quests"] == serde_json::json!([QUEST])
            && state["completed_quests"] == serde_json::json!([3145, 4873, SCENE_STEP, MAP_STEP]))
    }

    /// Called only with the actual original frozen draw after the independent save.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn after_clear_save(
        &self,
        before_snapshot: &NativeAccountSnapshot,
        before: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
        saved_snapshot: &NativeAccountSnapshot,
        candidate: &CharacterRecord,
        draw: crate::ordinary3_settlement::CardDraw,
    ) -> Result<Option<VerifiedStory3146Settled>, StoreError> {
        let Some(confirmed) = crate::story3146_pickup::confirmed_keys(
            before_snapshot,
            before,
            runtime,
            current_owner,
        )?
        else {
            return Ok(None);
        };
        if !self.matches_current(before_snapshot, before, runtime, current_owner)?
            || crate::story3146_pickup::confirmed_keys(
                saved_snapshot,
                candidate,
                runtime,
                current_owner,
            )?
            .as_ref()
                != Some(&confirmed)
            || runtime.story3146_settled.is_some()
            || saved_snapshot.revision <= before_snapshot.revision
            || !self.same_current_terminal(saved_snapshot, candidate, runtime, current_owner)?
            || !crate::story3146_archive::after_clear_save(
                &before.state()?,
                &candidate.state()?,
                self.prior_entry_ticks,
                self.entry_ticks,
                Some(&draw),
                &confirmed,
            )
        {
            return Ok(None);
        }
        Ok(Some(VerifiedStory3146Settled {
            terminal: self.clone(),
            revision: saved_snapshot.revision,
            draw,
        }))
    }
}

/// A live receipt of the actual original C46 save, containing the frozen
/// server draw. The historical previous visit is not a current reward receipt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedStory3146Settled {
    terminal: VerifiedStory3146PostTerminal,
    revision: i64,
    draw: crate::ordinary3_settlement::CardDraw,
}

impl VerifiedStory3146Settled {
    pub(crate) fn draw(&self) -> &crate::ordinary3_settlement::CardDraw {
        &self.draw
    }

    fn same_current(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if !runtime.settlement_published
            || snapshot.revision < self.revision
            || runtime.story3146_terminal.as_ref() != Some(&self.terminal)
            || !self
                .terminal
                .same_current_terminal(snapshot, row, runtime, current_owner)?
        {
            return Ok(false);
        }
        let cards = &runtime.cards;
        let Some(round) = cards.round.as_ref() else {
            return Ok(false);
        };
        Ok(cards.card_equipment == self.draw.free
            && round.members == [row.id]
            && round.rewards == std::collections::BTreeMap::from([(0, self.draw.free)])
            && round.paid_rewards == std::collections::BTreeMap::from([(0, self.draw.paid)])
            && round.gold == std::collections::BTreeMap::from([(0, self.draw.gold)])
            && round.paid_owners.is_empty()
            && cards.paid_card_index < 0
            && !cards.paid_card_revealed
            && round.daybreak_counts.is_empty()
            && round.hope_counts.is_empty()
            && round.field_card_mail.is_empty()
            && round.published_raid_loot.is_empty())
    }

    pub(crate) fn archive_entries(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<Option<(i64, i64)>, StoreError> {
        let Some(confirmed) =
            crate::story3146_pickup::confirmed_keys(snapshot, row, runtime, current_owner)?
        else {
            return Ok(None);
        };
        let cards = &runtime.cards;
        if !self.same_current(snapshot, row, runtime, current_owner)?
            || cards.free_card_claimed
            || cards.free_card_index >= 0
            || cards
                .round
                .as_ref()
                .is_none_or(|round| !round.free_owners.is_empty())
            || !crate::story3146_archive::pending_current_card_observed(
                &row.state()?,
                self.terminal.prior_entry_ticks,
                self.terminal.entry_ticks,
                Some(self.draw()),
                &confirmed,
            )
        {
            return Ok(None);
        }
        Ok(Some((
            self.terminal.prior_entry_ticks,
            self.terminal.entry_ticks,
        )))
    }

    pub(crate) fn claimed_entries(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<Option<(i64, i64)>, StoreError> {
        let Some(confirmed) =
            crate::story3146_pickup::confirmed_keys(snapshot, row, runtime, current_owner)?
        else {
            return Ok(None);
        };
        let cards = &runtime.cards;
        if !self.same_current(snapshot, row, runtime, current_owner)?
            || snapshot.revision <= self.revision
            || !cards.free_card_claimed
            || !cards.card_layout_ready
            || !(0..4).contains(&cards.free_card_index)
            || cards.round.as_ref().is_none_or(|round| {
                round.free_owners != std::collections::BTreeMap::from([(cards.free_card_index, 0)])
            })
            || !crate::story3146_archive::return_archive_observed(
                &row.state()?,
                self.terminal.prior_entry_ticks,
                self.terminal.entry_ticks,
                &confirmed,
            )
        {
            return Ok(None);
        }
        Ok(Some((
            self.terminal.prior_entry_ticks,
            self.terminal.entry_ticks,
        )))
    }
}

impl VerifiedStory3146Clear {
    /// Consume the original pre-save terminal witness only after the existing
    /// host has adopted the real successful 3054 save and published clear.
    pub(crate) fn into_post_terminal(
        self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<VerifiedStory3146PostTerminal, StoreError> {
        if snapshot.revision <= self.revision || runtime.story3146_terminal.is_some() {
            return Err(invalid());
        }
        let proof = VerifiedStory3146PostTerminal {
            account: self.account,
            character: self.character,
            revision: snapshot.revision,
            entry_ticks: self.entry_ticks,
            prior_entry_ticks: self.prior_entry_ticks,
            map: self.map,
            maze: self.maze,
            loaded_rooms: runtime.loaded_rooms.clone(),
            killed_by_map: runtime.killed_by_map.clone(),
        };
        if !proof.matches_current(snapshot, row, runtime, current_owner)? {
            return Err(invalid());
        }
        Ok(proof)
    }

    pub(super) fn matches_current(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        if self.account != row.account_id
            || self.character != row.id
            || self.revision != snapshot.revision
            || self.entry_ticks != runtime.dungeon_entered_at_ticks
            || self.map != runtime.map_id
            || self.maze != story3146_layout()?.maze
        {
            return Ok(false);
        }
        terminal_scope(snapshot, row, runtime, current_owner)
    }

    /// Translate this private, revalidated actual proof into the existing
    /// pure quest-step projection, using the exact native account and role
    /// identity (never a surrogate or externally supplied proof flag).
    pub(crate) fn domain_projection(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
        active: &[u16],
        done: &[u16],
    ) -> Result<Option<dof100_domain::native_quest_steps::MapStep3054Projection>, StoreError> {
        use dof100_domain::native_quest_steps::{
            MapStepEntry, MapStepSnapshot, VerifiedMapStepClear, plan_3054_projection,
        };
        if !self.matches_current(snapshot, row, runtime, current_owner)? {
            return Ok(None);
        }
        let state = row.state()?;
        if state["accepted_quests"] != serde_json::json!(active)
            || state["completed_quests"] != serde_json::json!(done)
        {
            return Ok(None);
        }
        let stamp = u64::try_from(self.entry_ticks)
            .ok()
            .and_then(std::num::NonZeroU64::new)
            .ok_or_else(invalid)?;
        let entry = MapStepEntry {
            account: self.account.as_str(),
            character: self.character,
            stamp,
        };
        let current = MapStepSnapshot {
            entry,
            chain: QUEST as u16,
            dungeon: DUNGEON,
            maze: self.maze,
            map: self.map,
            current_player: true,
            loaded: true,
            admitted_route_matches: true,
        };
        let proof = VerifiedMapStepClear {
            entry,
            chain: current.chain,
            dungeon: current.dungeon,
            maze: current.maze,
            map: current.map,
            original_clear_validated: true,
        };
        Ok(plan_3054_projection(current, proof, active, done))
    }
}

#[cfg(test)]
mod scope_tests {
    use super::*;
    use crate::store::AccountRecord;
    use serde_json::json;
    use std::collections::BTreeMap;

    #[test]
    fn external_room_view_cannot_restore_terminal_authority() {
        let runtime = RoomRuntime::default();
        let mut value = serde_json::to_value(runtime).unwrap();
        assert!(value.get("Story3146Terminal").is_none());
        value["Story3146Terminal"] = serde_json::json!({"untrusted": true});
        let restored: RoomRuntime = serde_json::from_value(value).unwrap();
        assert!(restored.story3146_terminal.is_none());
    }

    // Detached in-memory values for the pure validator only. The admitted
    // layout and enemy IDs are read from the actual fixed-source catalog.
    // No live session, database, client action or manufactured clear token.
    fn detached_scope(map: u32) -> (NativeAccountSnapshot, CharacterRecord, RoomRuntime) {
        let layout = story3146_layout().unwrap();
        let (index, cell) = layout
            .rooms
            .iter()
            .enumerate()
            .find(|(_, cell)| cell.id == map)
            .unwrap();
        let row = CharacterRecord {
            id: 7,
            account_id: "detached-scope".into(),
            slot: 0,
            name: "detached".into(),
            level: 3,
            job: 9,
            favorite_slot: 0,
            state_json: json!({
                "tutorial_finished": true,
                "accepted_quests": [QUEST, MAP_STEP],
                "completed_quests": [3145, 4873, SCENE_STEP],
                "story_clear_entry": 1,
                "dungeon_reward_receipts": {"card:1": true},
                "wisdom_map_ready": {},
                "npc_quest_ready": {}
            })
            .to_string(),
            other: BTreeMap::new(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 3,
            globals: json!({}),
            account: AccountRecord {
                id: row.account_id.clone(),
                created: 0,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![row.clone()],
        };
        let runtime = RoomRuntime {
            phase: "Dungeon".into(),
            dungeon_id: DUNGEON,
            dungeon_difficulty: 0,
            siroco_chain_quest: QUEST,
            pre_dungeon_town: 38,
            pre_dungeon_area: 2,
            material_run_paid: true,
            dungeon_entered_at_ticks: 2,
            accepted_quests: vec![QUEST, MAP_STEP],
            active_dungeon_route: Some(serde_json::to_value(layout).unwrap()),
            map_id: cell.id,
            room: i32::try_from(index).unwrap(),
            loaded_rooms: layout
                .rooms
                .iter()
                .take(index + 1)
                .map(|room| [u32::from(room.x), u32::from(room.y), room.id])
                .collect(),
            destroyed_quest_objects: BTreeMap::from([(layout.first, BTreeMap::from([(13099, 1)]))]),
            ..RoomRuntime::default()
        };
        (snapshot, row, runtime)
    }

    #[test]
    fn detached_end_flags_do_not_create_pickup_authority() {
        let layout = story3146_layout().unwrap();
        let (snapshot, row, mut runtime) = detached_scope(layout.boss);
        runtime.settlement_started = true;
        assert!(!pickup_route_supported(&snapshot, &row, &runtime, true).unwrap());
        runtime.settlement_published = true;
        assert!(!pickup_route_supported(&snapshot, &row, &runtime, true).unwrap());
    }

    #[test]
    fn prior_archive_requires_one_actual_previous_receipt_and_no_pending_records() {
        for invalid in [
            json!({}),
            json!({"story_clear_entry": 0, "dungeon_reward_receipts": {"card:0": true}}),
            json!({"story_clear_entry": 2, "dungeon_reward_receipts": {"card:2": true}}),
            json!({"story_clear_entry": 3, "dungeon_reward_receipts": {"card:3": true}}),
            json!({"story_clear_entry": 1, "dungeon_reward_receipts": {"card:2": true}}),
            json!({"story_clear_entry": 1, "dungeon_reward_receipts": {"card:1": false}}),
            json!({"story_clear_entry": 1, "dungeon_reward_receipts": {"card:1": true, "card:0": true}}),
            json!({"story_clear_entry": 1, "dungeon_reward_receipts": {"card:1": true}, "pending_story_cards": {"old": true}}),
            json!({"story_clear_entry": 1, "dungeon_reward_receipts": {"card:1": true}, "pending_story_card_mail": {"old": true}}),
        ] {
            assert!(!original_archive(&invalid, 2, &BTreeSet::new()));
        }
    }

    #[test]
    fn detached_route_requires_exact_current_owner_loaded_room_and_source_actor() {
        let layout = story3146_layout().unwrap();
        let map = layout
            .rooms
            .iter()
            .find(|room| {
                room.id != layout.first
                    && room.id != layout.boss
                    && !story3146_enemy_ids(room.id).unwrap().is_empty()
            })
            .unwrap()
            .id;
        let actor = *story3146_enemy_ids(map).unwrap().iter().next().unwrap();
        let (snapshot, row, runtime) = detached_scope(map);
        assert!(route_supported(&snapshot, &row, &runtime, true).unwrap());
        assert!(actor_supported(&snapshot, &row, &runtime, true, actor).unwrap());
        assert!(!actor_supported(&snapshot, &row, &runtime, true, u32::MAX).unwrap());
        assert!(
            verify_target_clear(&snapshot, &row, &runtime, true)
                .unwrap()
                .is_none()
        );
        assert!(!route_supported(&snapshot, &row, &runtime, false).unwrap());
        assert!(!actor_supported(&snapshot, &row, &runtime, false, actor).unwrap());
        assert!(
            verify_target_clear(&snapshot, &row, &runtime, false)
                .unwrap()
                .is_none()
        );

        let mut changed = row.clone();
        changed.level += 1;
        assert!(!route_supported(&snapshot, &changed, &runtime, true).unwrap());

        let mut incomplete_row = row.clone();
        let mut state = row.state().unwrap();
        state["accepted_quests"] = json!([QUEST, SCENE_STEP]);
        state["completed_quests"] = json!([3145, 4873]);
        incomplete_row.state_json = state.to_string();
        let mut incomplete = snapshot.clone();
        incomplete.characters = vec![incomplete_row.clone()];
        let mut pending = runtime.clone();
        pending.accepted_quests = vec![QUEST, SCENE_STEP];
        pending.destroyed_quest_objects.clear();
        assert!(!route_supported(&incomplete, &incomplete_row, &pending, true).unwrap());

        let mut wrong = runtime.clone();
        wrong.map_id = u32::MAX;
        assert!(!route_supported(&snapshot, &row, &wrong, true).unwrap());

        let mut wrong = runtime.clone();
        wrong.loaded_rooms.retain(|loaded| loaded[2] != map);
        assert!(!route_supported(&snapshot, &row, &wrong, true).unwrap());

        let mut wrong = runtime.clone();
        wrong.room += 1;
        assert!(!route_supported(&snapshot, &row, &wrong, true).unwrap());

        let mut wrong = runtime.clone();
        wrong.loaded_rooms.push(wrong.loaded_rooms[0]);
        assert!(!route_supported(&snapshot, &row, &wrong, true).unwrap());

        let mut wrong = runtime.clone();
        wrong.killed_by_map.insert(map, BTreeSet::from([u32::MAX]));
        wrong.kills = 1;
        assert!(!route_supported(&snapshot, &row, &wrong, true).unwrap());

        // A count that includes the same enemy twice cannot be established
        // from the set of individually confirmed actual source actors.
        let mut wrong = runtime.clone();
        wrong.killed_by_map.insert(map, BTreeSet::from([actor]));
        wrong.kills = 2;
        assert!(!route_supported(&snapshot, &row, &wrong, true).unwrap());
    }

    #[test]
    fn detached_terminal_room_without_every_source_actor_has_no_clear_proof() {
        let layout = story3146_layout().unwrap();
        let (snapshot, row, mut runtime) = detached_scope(layout.boss);
        let enemies = story3146_enemy_ids(layout.boss).unwrap();
        assert!(!enemies.is_empty());
        let incomplete: BTreeSet<_> = enemies.iter().skip(1).copied().collect();
        runtime.kills = i32::try_from(incomplete.len()).unwrap();
        runtime.killed_by_map.insert(layout.boss, incomplete);
        assert!(route_supported(&snapshot, &row, &runtime, true).unwrap());
        assert!(
            verify_target_clear(&snapshot, &row, &runtime, true)
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn detached_complete_source_terminal_projects_only_the_child_lists() {
        // This is a detached validator contract, not a live completion:
        // the fixed original catalog supplies the complete terminal actor set.
        let layout = story3146_layout().unwrap();
        let (snapshot, row, mut runtime) = detached_scope(layout.boss);
        let enemies = story3146_enemy_ids(layout.boss).unwrap();
        assert!(!enemies.is_empty());
        runtime.kills = i32::try_from(enemies.len()).unwrap();
        runtime.killed_by_map.insert(layout.boss, enemies);
        assert!(route_supported(&snapshot, &row, &runtime, true).unwrap());

        // Only the existing verifier can return the private candidate.
        let verified = verify_target_clear(&snapshot, &row, &runtime, true)
            .unwrap()
            .expect("complete detached original terminal scope");
        let active = [QUEST as u16, MAP_STEP as u16];
        let completed = [3145, 4873, SCENE_STEP as u16];
        let projection = verified
            .domain_projection(&snapshot, &row, &runtime, true, &active, &completed)
            .unwrap()
            .expect("exact detached source parent and child projection");
        assert_eq!(projection.expected_active(), &active);
        assert_eq!(projection.expected_completed(), &completed);
        assert_eq!(projection.next_active(), &[3146]);
        assert_eq!(projection.next_completed(), &[3145, 4873, 3157, 3054]);
        assert_eq!(snapshot.characters, vec![row]);
    }

    #[test]
    fn detached_post_terminal_remains_bound_to_the_validated_owner_and_entry() {
        // Pure in-memory source-shaped validation, not a performed database
        // save, actual room clear, client event, or granted quest state.
        let layout = story3146_layout().unwrap();
        let (before, row, mut runtime) = detached_scope(layout.boss);
        let enemies = story3146_enemy_ids(layout.boss).unwrap();
        assert!(!enemies.is_empty());
        runtime.kills = i32::try_from(enemies.len()).unwrap();
        runtime.killed_by_map.insert(layout.boss, enemies);
        let unadopted = verify_target_clear(&before, &row, &runtime, true)
            .unwrap()
            .unwrap();
        assert!(
            unadopted
                .into_post_terminal(&before, &row, &runtime, true)
                .is_err()
        );
        let verified = verify_target_clear(&before, &row, &runtime, true)
            .unwrap()
            .unwrap();
        let active = [QUEST as u16, MAP_STEP as u16];
        let done = [3145, 4873, SCENE_STEP as u16];
        let projection = verified
            .domain_projection(&before, &row, &runtime, true, &active, &done)
            .unwrap()
            .unwrap();

        // Represent the expected successful source projection in detached
        // values only. The actual verifier, never a token constructor,
        // must distinguish this adjacent revision from the pre-save input.
        let mut projected_row = row.clone();
        let mut state = row.state().unwrap();
        state["accepted_quests"] = json!(projection.next_active());
        state["completed_quests"] = json!(projection.next_completed());
        projected_row.state_json = state.to_string();
        let mut adopted = before.clone();
        adopted.revision = before.revision.checked_add(1).unwrap();
        adopted.characters = vec![projected_row.clone()];
        runtime.accepted_quests = projection
            .next_active()
            .iter()
            .copied()
            .map(u32::from)
            .collect();
        runtime.settlement_started = true;
        let witness = verified
            .into_post_terminal(&adopted, &projected_row, &runtime, true)
            .expect("detached projected source state");
        runtime.story3146_terminal = Some(witness);
        let witness = runtime.story3146_terminal.as_ref().unwrap();
        // The existing detached terminal verifier is also required for a
        // zero-loot duplicate, never a fresh opponent or foreign current role.
        let actor = *runtime.killed_by_map[&layout.boss].iter().next().unwrap();
        assert!(
            terminal_replay_supported(&adopted, &projected_row, &runtime, true, actor).unwrap()
        );
        assert!(
            !terminal_replay_supported(&adopted, &projected_row, &runtime, false, actor).unwrap()
        );
        assert!(
            !terminal_replay_supported(&adopted, &projected_row, &runtime, true, u32::MAX).unwrap()
        );
        assert!(!terminal_replay_supported(&adopted, &projected_row, &runtime, true, 0).unwrap());
        let mut silent = runtime.clone();
        silent.story3146_terminal = None;
        assert!(
            !terminal_replay_supported(&adopted, &projected_row, &silent, true, actor).unwrap()
        );
        assert!(
            witness
                .matches_current(&adopted, &projected_row, &runtime, true)
                .unwrap()
        );
        assert!(
            !witness
                .matches_current(&adopted, &projected_row, &runtime, false)
                .unwrap()
        );

        let mut wrong = adopted.clone();
        wrong.account.id = "detached-other".into();
        assert!(
            !witness
                .matches_current(&wrong, &projected_row, &runtime, true)
                .unwrap()
        );

        let mut wrong_row = projected_row.clone();
        wrong_row.level += 1;
        assert!(
            !witness
                .matches_current(&adopted, &wrong_row, &runtime, true)
                .unwrap()
        );

        let mut wrong = adopted.clone();
        wrong.revision = before.revision;
        assert!(
            !witness
                .matches_current(&wrong, &projected_row, &runtime, true)
                .unwrap()
        );

        let mut wrong = runtime.clone();
        wrong.dungeon_entered_at_ticks += 1;
        assert!(
            !witness
                .matches_current(&adopted, &projected_row, &wrong, true)
                .unwrap()
        );

        let mut wrong = runtime.clone();
        wrong.loaded_rooms.clear();
        assert!(
            !witness
                .matches_current(&adopted, &projected_row, &wrong, true)
                .unwrap()
        );

        let mut wrong = runtime.clone();
        wrong.killed_by_map.clear();
        assert!(
            !witness
                .matches_current(&adopted, &projected_row, &wrong, true)
                .unwrap()
        );

        let mut wrong = runtime.clone();
        wrong.settlement_published = true;
        assert!(
            !witness
                .matches_current(&adopted, &projected_row, &wrong, true)
                .unwrap()
        );

        let mut wrong_row = projected_row.clone();
        let mut wrong_state = wrong_row.state().unwrap();
        wrong_state["dungeon_reward_receipts"]["card:1"] = json!(false);
        wrong_row.state_json = wrong_state.to_string();
        let mut wrong = adopted.clone();
        wrong.characters = vec![wrong_row.clone()];
        assert!(
            !witness
                .matches_current(&wrong, &wrong_row, &runtime, true)
                .unwrap()
        );

        // Even the genuinely returned validator object in this local unit
        // test cannot be serialized into, or recovered from, runtime data.
        let encoded = serde_json::to_value(&runtime).unwrap();
        assert!(encoded.get("Story3146Terminal").is_none());
        let restored: RoomRuntime = serde_json::from_value(encoded).unwrap();
        assert!(restored.story3146_terminal.is_none());
    }
}
