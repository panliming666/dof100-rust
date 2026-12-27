//! Session adapters keep one authoritative room/run state across commands.
use crate::{room_loading::RoomRuntime, room_transition::RoomTransitionRuntime, store::StoreError};

pub fn entered_at_ticks(unix_millis: u64) -> Result<i64, StoreError> {
    i64::try_from(unix_millis)
        .ok()
        .and_then(|millis| millis.checked_mul(10_000))
        .and_then(|ticks| ticks.checked_add(621_355_968_000_000_000))
        .ok_or(StoreError::InvalidRecord)
}

impl RoomRuntime {
    pub fn transition_view(&self) -> RoomTransitionRuntime {
        RoomTransitionRuntime {
            phase: self.phase.clone(),
            dungeon_id: self.dungeon_id,
            dungeon_difficulty: self.dungeon_difficulty,
            map_id: self.map_id,
            room: self.room,
            room_kills: self.room_kills.clone(),
            killed_by_map: self.killed_by_map.clone(),
            loaded_rooms: self.loaded_rooms.clone(),
            pending_room: self.pending_room,
            special_peer_ready_map: self.special_peer_ready_map,
            special_peer_published_map: self.special_peer_published_map,
            settlement_started: self.settlement_started,
            player_dead: self.player_dead,
        }
    }

    pub fn apply_transition(&mut self, view: RoomTransitionRuntime) {
        self.phase = view.phase;
        self.dungeon_id = view.dungeon_id;
        self.dungeon_difficulty = view.dungeon_difficulty;
        self.map_id = view.map_id;
        self.room = view.room;
        self.room_kills = view.room_kills;
        self.killed_by_map = view.killed_by_map;
        self.loaded_rooms = view.loaded_rooms;
        self.pending_room = view.pending_room;
        self.special_peer_ready_map = view.special_peer_ready_map;
        self.special_peer_published_map = view.special_peer_published_map;
        self.settlement_started = view.settlement_started;
        self.player_dead = view.player_dead;
    }
}
