//! Ordinary 3147 combat scope and opaque actual terminal witnesses.
//! The fixed source directory alone is not current admission or actor
//! authority. Only the actual server's existing staged C39 path can
//! confirm a kill and later sign its successful physical ready transition.
use crate::{
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use std::collections::{BTreeMap, BTreeSet};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

pub(super) fn route_supported(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    Ok(runtime.dungeon_id == 6
        && runtime.siroco_chain_quest == 3147
        && runtime.dungeon_difficulty == 0
        && runtime.entry_pet_serial == 0
        && runtime.pet_fatigue_paid == 0
        && !runtime.player_dead
        && !runtime.settlement_started
        && !runtime.settlement_published
        && crate::story3147_movement::loaded_scope(snapshot, row, runtime, current_owner)?)
}

/// Only the established live room, actual pre-publication terminal, or
/// actual pending settled visit can feed the ordinary tracked-ground
/// pickup planner. A closed archive or an already claimed card cannot.
pub(super) fn pickup_route_supported(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    if runtime.cards.free_card_claimed {
        return Ok(false);
    }
    if runtime.settlement_published {
        let Some(settled) = runtime.story3147_settled.as_ref() else {
            return Ok(false);
        };
        return Ok(settled
            .archive_entries(snapshot, row, runtime, current_owner)?
            .is_some());
    }
    if runtime.story3147_settled.is_some() {
        return Ok(false);
    }
    if runtime.settlement_started {
        let Some(terminal) = runtime.story3147_terminal.as_ref() else {
            return Ok(false);
        };
        return terminal.matches_current(snapshot, row, runtime, current_owner);
    }
    if runtime.story3147_terminal.is_some() {
        return Ok(false);
    }
    route_supported(snapshot, row, runtime, current_owner)
}

pub(super) fn actor_supported(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    actor: u32,
) -> Result<bool, StoreError> {
    Ok(route_supported(snapshot, row, runtime, current_owner)?
        && crate::story3147_room::enemy_ids(runtime.map_id)?.contains(&actor))
}

/// A replay after the genuine terminal clear is not a new combat action.
/// This is restricted to a retained private current terminal, the actual
/// current map's already-confirmed original enemy, and the original pre-
/// settlement interval. Raw killed flags alone can never authorize it.
fn retained_terminal_replay(
    runtime: &RoomRuntime,
    actor: u32,
) -> Result<Option<&VerifiedStory3147PostTerminal>, StoreError> {
    let Some(terminal) = runtime.story3147_terminal.as_ref() else {
        return Ok(None);
    };
    if runtime.phase != "Dungeon"
        || runtime.dungeon_id != 6
        || runtime.siroco_chain_quest != 3147
        || !runtime.settlement_started
        || runtime.settlement_published
        || runtime.story3147_settled.is_some()
        || actor > u32::from(u16::MAX)
        || !runtime
            .killed_by_map
            .get(&runtime.map_id)
            .is_some_and(|dead| dead.contains(&actor))
        || !crate::story3147_room::enemy_ids(runtime.map_id)?.contains(&actor)
    {
        return Ok(None);
    }
    Ok(Some(terminal))
}

pub(super) fn terminal_replay_supported(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    actor: u32,
) -> Result<bool, StoreError> {
    if !current_owner {
        return Ok(false);
    }
    let Some(terminal) = retained_terminal_replay(runtime, actor)? else {
        return Ok(false);
    };
    terminal.matches_current(snapshot, row, runtime, current_owner)
}

fn full_target(runtime: &RoomRuntime) -> Result<bool, StoreError> {
    let layout = crate::story3147_room::layout()?;
    if layout.target != layout.boss
        || runtime.map_id != layout.target
        || runtime.pending_room.is_some()
        || runtime.room_load
        || runtime.phase != "Dungeon"
        || !crate::story3147_movement::room_history_consistent(runtime)?
    {
        return Ok(false);
    }
    let enemies = crate::story3147_room::enemy_ids(layout.target)?;
    Ok(!enemies.is_empty() && runtime.killed_by_map.get(&layout.target) == Some(enemies))
}

/// Opaque proof of the real current target's full original enemy set. Not
/// serializable, not constructible by the ready planner, no asset rights.
pub(crate) struct VerifiedStory3147Clear {
    account: String,
    character: u16,
    revision: i64,
    entry: i64,
    map: u32,
}

pub(super) fn verify_target_clear(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<Option<VerifiedStory3147Clear>, StoreError> {
    if !route_supported(snapshot, row, runtime, current_owner)? || !full_target(runtime)? {
        return Ok(None);
    }
    Ok(Some(VerifiedStory3147Clear {
        account: row.account_id.clone(),
        character: row.id,
        revision: snapshot.revision,
        entry: runtime.dungeon_entered_at_ticks,
        map: runtime.map_id,
    }))
}

impl VerifiedStory3147Clear {
    pub(super) fn matches_current(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        Ok(self.account == row.account_id
            && self.character == row.id
            && self.revision == snapshot.revision
            && self.entry == runtime.dungeon_entered_at_ticks
            && self.map == runtime.map_id
            && route_supported(snapshot, row, runtime, current_owner)?
            && full_target(runtime)?)
    }

    /// Consume only after the real independent ready CAS and original
    /// readiness/clear publications. No external ready claim is accepted.
    pub(super) fn into_post_terminal(
        self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<VerifiedStory3147PostTerminal, StoreError> {
        if snapshot.revision != self.revision.checked_add(1).ok_or_else(invalid)?
            || runtime.story3147_terminal.is_some()
        {
            return Err(invalid());
        }
        let proof = VerifiedStory3147PostTerminal {
            account: self.account,
            character: self.character,
            revision: snapshot.revision,
            entry: self.entry,
            map: self.map,
            loaded: runtime.loaded_rooms.clone(),
            killed: runtime.killed_by_map.clone(),
        };
        if !proof.matches_current(snapshot, row, runtime, current_owner)? {
            return Err(invalid());
        }
        Ok(proof)
    }
}

/// Connection-local actual post-ready witness, removed on route changes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedStory3147PostTerminal {
    account: String,
    character: u16,
    revision: i64,
    entry: i64,
    map: u32,
    loaded: Vec<[u32; 3]>,
    killed: BTreeMap<u32, BTreeSet<u32>>,
}

impl VerifiedStory3147PostTerminal {
    pub(super) fn matches_current(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        Ok(!runtime.settlement_published
            && self.same_current_terminal(snapshot, row, runtime, current_owner)?
            && crate::story3147_entry::terminal_scope(snapshot, row, runtime, current_owner)?)
    }

    /// Preserve actual terminal identity and enemy/room evidence across
    /// the independent clear and card saves. This read predicate alone
    /// does not validate a reservation, receipt or claim.
    pub(super) fn same_current_terminal(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        let Some(entry) = runtime.story3147_entry.as_ref() else {
            return Ok(false);
        };
        Ok(self.account == row.account_id
            && self.character == row.id
            && snapshot.revision >= self.revision
            && self.entry == runtime.dungeon_entered_at_ticks
            && self.map == runtime.map_id
            && runtime.settlement_started
            && runtime.loaded_rooms == self.loaded
            && runtime.killed_by_map == self.killed
            && entry.current_route_matches(snapshot, row, runtime, current_owner)?
            && full_target(runtime)?)
    }
}

#[cfg(test)]
mod terminal_replay_tests {
    use super::*;
    #[test]
    fn detached_killed_flag_cannot_authorize_postterminal_replay() {
        let source = crate::story3147_room::layout().unwrap();
        let actor = *crate::story3147_room::enemy_ids(source.target)
            .unwrap()
            .iter()
            .next()
            .unwrap();
        // Detached source-shaped fields only, no private witness, owner,
        // real kill, request, store result or new authority.
        let runtime = RoomRuntime {
            phase: "Dungeon".into(),
            dungeon_id: 6,
            siroco_chain_quest: 3147,
            map_id: source.target,
            settlement_started: true,
            killed_by_map: BTreeMap::from([(source.target, BTreeSet::from([actor]))]),
            ..RoomRuntime::default()
        };
        assert!(retained_terminal_replay(&runtime, actor).unwrap().is_none());
    }
}
