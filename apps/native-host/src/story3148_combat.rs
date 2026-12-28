//! Future ordinary 3148 combat adapter. The catalog cannot grant admission.
//! The actual fourth visit's opaque entry is a required dependency; no
//! external dispatch or independent task/reward writer is registered here.
use crate::{
    ordinary3_entry::Ordinary3Layout,
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Placement {
    map: u32,
    actor: u16,
    monster: u32,
    level: u8,
    kind: u8,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Source {
    layout: Ordinary3Layout,
    placements: Vec<Placement>,
}

struct Directory {
    monsters: BTreeSet<u32>,
}

fn directory() -> Result<&'static Directory, StoreError> {
    static DATA: OnceLock<Result<Directory, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        crate::story3148_room::validate_story3148_room_resource()?;
        let source: Source = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/story3148-combat-catalog.json"
        ))
        .map_err(|_| invalid())?;
        let mut enemies = source
            .layout
            .rooms
            .iter()
            .map(|room| (room.id, BTreeSet::new()))
            .collect::<BTreeMap<_, _>>();
        let mut monsters = BTreeSet::new();
        for actor in source.placements {
            if actor.level != 11
                || !matches!(actor.kind, 0 | 3)
                || !enemies
                    .get_mut(&actor.map)
                    .ok_or_else(invalid)?
                    .insert(u32::from(actor.actor))
            {
                return Err(invalid());
            }
            monsters.insert(actor.monster);
        }
        if enemies.values().map(BTreeSet::len).sum::<usize>() != 25
            || !enemies
                .get(&source.layout.first)
                .ok_or_else(invalid)?
                .is_empty()
            || enemies
                .get(&source.layout.target)
                .ok_or_else(invalid)?
                .len()
                != 1
            || monsters.len() != 7
        {
            return Err(invalid());
        }
        Ok(Directory { monsters })
    })
    .as_ref()
    .map_err(|error| *error)
}

pub(super) fn monster_codes(level: u8) -> Result<BTreeSet<u32>, StoreError> {
    if level != 11 {
        return Err(invalid());
    }
    Ok(directory()?.monsters.clone())
}

pub(super) fn route_supported(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
) -> Result<bool, StoreError> {
    // Required future real admission: current authenticated owner, actual
    // fourth paid entry, immutable validated previous archives and real
    // accepted/eligible physical row. A raw receipt is never that authority.
    if !current_owner
        || runtime.dungeon_id != 9
        || runtime.siroco_chain_quest != 3148
        || runtime.dungeon_difficulty != 0
        || runtime.entry_pet_serial != 0
        || runtime.pet_fatigue_paid != 0
        || runtime.player_dead
        || runtime.settlement_started
        || runtime.settlement_published
        || !crate::story3148_movement::loaded_scope(snapshot, row, runtime, current_owner)?
    {
        return Ok(false);
    }
    Ok(true)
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
        let Some(settled) = runtime.story3148_settled.as_ref() else {
            return Ok(false);
        };
        return Ok(settled
            .archive_entries(snapshot, row, runtime, current_owner)?
            .is_some());
    }
    if runtime.story3148_settled.is_some() {
        return Ok(false);
    }
    if runtime.settlement_started {
        let Some(terminal) = runtime.story3148_terminal.as_ref() else {
            return Ok(false);
        };
        return terminal.matches_current(snapshot, row, runtime, current_owner);
    }
    if runtime.story3148_terminal.is_some() {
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
        && crate::story3148_room::enemy_ids(runtime.map_id)?.contains(&actor))
}

/// A replay after the genuine terminal clear is not a new combat action.
/// This is restricted to a retained private current terminal, the actual
/// current map's already-confirmed original enemy, and the original pre-
/// settlement interval. Raw killed flags alone can never authorize it.
fn retained_terminal_replay(
    runtime: &RoomRuntime,
    actor: u32,
) -> Result<Option<&VerifiedStory3148PostTerminal>, StoreError> {
    let Some(terminal) = runtime.story3148_terminal.as_ref() else {
        return Ok(None);
    };
    if runtime.phase != "Dungeon"
        || runtime.dungeon_id != 9
        || runtime.siroco_chain_quest != 3148
        || !runtime.settlement_started
        || runtime.settlement_published
        || runtime.story3148_settled.is_some()
        || actor > u32::from(u16::MAX)
        || !runtime
            .killed_by_map
            .get(&runtime.map_id)
            .is_some_and(|dead| dead.contains(&actor))
        || !crate::story3148_room::enemy_ids(runtime.map_id)?.contains(&actor)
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
    let layout = crate::story3148_room::layout()?;
    if layout.target != layout.boss
        || runtime.map_id != layout.target
        || runtime.pending_room.is_some()
        || runtime.room_load
        || runtime.phase != "Dungeon"
        || !crate::story3148_movement::room_history_consistent(runtime)?
    {
        return Ok(false);
    }
    let enemies = crate::story3148_room::enemy_ids(layout.target)?;
    Ok(!enemies.is_empty() && runtime.killed_by_map.get(&layout.target) == Some(enemies))
}

/// Opaque proof of the real current target's full original enemy set. Not
/// serializable, not constructible by the ready planner, no asset rights.
pub(crate) struct VerifiedStory3148Clear {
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
) -> Result<Option<VerifiedStory3148Clear>, StoreError> {
    if !route_supported(snapshot, row, runtime, current_owner)? || !full_target(runtime)? {
        return Ok(None);
    }
    Ok(Some(VerifiedStory3148Clear {
        account: row.account_id.clone(),
        character: row.id,
        revision: snapshot.revision,
        entry: runtime.dungeon_entered_at_ticks,
        map: runtime.map_id,
    }))
}

impl VerifiedStory3148Clear {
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
    ) -> Result<VerifiedStory3148PostTerminal, StoreError> {
        if snapshot.revision != self.revision.checked_add(1).ok_or_else(invalid)?
            || runtime.story3148_terminal.is_some()
        {
            return Err(invalid());
        }
        let proof = VerifiedStory3148PostTerminal {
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
pub struct VerifiedStory3148PostTerminal {
    account: String,
    character: u16,
    revision: i64,
    entry: i64,
    map: u32,
    loaded: Vec<[u32; 3]>,
    killed: BTreeMap<u32, BTreeSet<u32>>,
}

impl VerifiedStory3148PostTerminal {
    pub(super) fn matches_current(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        Ok(!runtime.settlement_published
            && self.same_current_terminal(snapshot, row, runtime, current_owner)?
            && crate::story3148_entry::terminal_scope(snapshot, row, runtime, current_owner)?)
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
        let Some(entry) = runtime.story3148_entry.as_ref() else {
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
mod tests {
    use super::*;
    #[test]
    fn exact_source_friend_cannot_become_a_combat_actor() {
        let source = crate::story3148_room::layout().unwrap();
        assert!(
            crate::story3148_room::enemy_ids(source.first)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            crate::story3148_room::enemy_ids(source.target)
                .unwrap()
                .len(),
            1
        );
        assert_eq!(monster_codes(11).unwrap().len(), 7);
        assert!(monster_codes(8).is_err());
        let room = &source.rooms[0];
        let mut detached = RoomRuntime {
            loaded_rooms: vec![[u32::from(room.x), u32::from(room.y), room.id]],
            ..RoomRuntime::default()
        };
        assert!(crate::story3148_movement::room_history_consistent(&detached).unwrap());
        detached.kills = 1;
        assert!(!crate::story3148_movement::room_history_consistent(&detached).unwrap());
        assert!(!full_target(&detached).unwrap());
    }
}

#[cfg(test)]
mod terminal_replay_tests {
    use super::*;
    #[test]
    fn detached_killed_flag_cannot_authorize_postterminal_replay() {
        let source = crate::story3148_room::layout().unwrap();
        let actor = *crate::story3148_room::enemy_ids(source.target)
            .unwrap()
            .iter()
            .next()
            .unwrap();
        // Detached source-shaped fields only, no private witness, owner,
        // real kill, request, store result or new authority.
        let runtime = RoomRuntime {
            phase: "Dungeon".into(),
            dungeon_id: 9,
            siroco_chain_quest: 3148,
            map_id: source.target,
            settlement_started: true,
            killed_by_map: BTreeMap::from([(source.target, BTreeSet::from([actor]))]),
            ..RoomRuntime::default()
        };
        assert!(retained_terminal_replay(&runtime, actor).unwrap().is_none());
    }
}
