//! Session adapters keep one authoritative room/run state across commands.
use crate::{
    room_loading::RoomRuntime, room_transition::RoomTransitionRuntime, store::StoreError,
    town_exit::TownExitRuntime,
};

pub fn entered_at_ticks(unix_millis: u64) -> Result<i64, StoreError> {
    i64::try_from(unix_millis)
        .ok()
        .and_then(|millis| millis.checked_mul(10_000))
        .and_then(|ticks| ticks.checked_add(621_355_968_000_000_000))
        .ok_or(StoreError::InvalidRecord)
}

pub(crate) fn combat_entropy() -> Result<crate::tutorial_combat::CombatEntropy, StoreError> {
    fn sample(bound: u8) -> Result<u8, StoreError> {
        let limit = 256 - 256 % u16::from(bound);
        loop {
            let mut draw = [0u8];
            getrandom::fill(&mut draw).map_err(|_| StoreError::Unavailable)?;
            if u16::from(draw[0]) < limit {
                return Ok(draw[0] % bound);
            }
        }
    }
    Ok(crate::tutorial_combat::CombatEntropy {
        weapon_roll: sample(crate::tutorial_combat::CombatEntropy::WEAPON_ROOMS)?,
        armor_roll: sample(crate::tutorial_combat::CombatEntropy::ARMOR_ROOMS)?,
        armor_part_roll: sample(5)?,
    })
}

impl RoomRuntime {
    pub fn apply_bootstrap(
        &mut self,
        source: &crate::tutorial_bootstrap::TutorialRuntime,
        character: &crate::store::CharacterRecord,
        entered_ticks: i64,
    ) -> Result<(), StoreError> {
        let next = Self {
            dungeon_entered_at_ticks: entered_ticks,
            paid_revival_entry_ticks: self.paid_revival_entry_ticks,
            pc_room_buff: self.pc_room_buff,
            privilege_buff_entry: self.privilege_buff_entry,
            room_load: true,
            need_town_avatar_resend: self.need_town_avatar_resend,
            town_avatar_refresh_pending: self.town_avatar_refresh_pending,
            potion_ready_at: self.potion_ready_at.clone(),
            accepted_quests: crate::quests::accepted_ids(&character.state()?)?,
            channel_entry_area_pending: self.channel_entry_area_pending,
            in_login_room: self.in_login_room,
            seria_entry_town: self.seria_entry_town,
            seria_door_sent_until: self.seria_door_sent_until,
            seria_motion: self.seria_motion.clone(),
            pending_story_walk: self.pending_story_walk.clone(),
            entry_pet_serial: crate::ordinary3_entry::pet_serial(character)?,
            ..Self::from(source)
        };
        *self = next;
        Ok(())
    }

    pub fn movement_view(&self) -> crate::town_movement::TownMovementRuntime {
        crate::town_movement::TownMovementRuntime {
            location: self.exit_view(),
            backpack_init_sent: self.backpack_init_sent,
            channel_entry_area_pending: self.channel_entry_area_pending,
            in_login_room: self.in_login_room,
            seria_entry_town: self.seria_entry_town,
            seria_door_sent_until: self.seria_door_sent_until,
            seria_motion: self.seria_motion.clone(),
            pending_story_walk: self.pending_story_walk.clone(),
        }
    }

    pub fn apply_movement(&mut self, view: crate::town_movement::TownMovementRuntime) {
        self.apply_exit(view.location);
        self.backpack_init_sent = view.backpack_init_sent;
        self.channel_entry_area_pending = view.channel_entry_area_pending;
        self.in_login_room = view.in_login_room;
        self.seria_entry_town = view.seria_entry_town;
        self.seria_door_sent_until = view.seria_door_sent_until;
        self.seria_motion = view.seria_motion;
        self.pending_story_walk = view.pending_story_walk;
    }

    /// Successful C4 on the ordinary default channel, after persistent
    /// character preparation. This changes the same GameSession in place.
    pub fn apply_ordinary_selection(
        &mut self,
        previous_selected: Option<u16>,
        character: &crate::store::CharacterRecord,
        channel_reconnect: bool,
        room_type: u8,
    ) -> Result<(), StoreError> {
        let mut next = self.clone();
        next.cards
            .selection_changed(previous_selected, Some(character.id))?;
        // DispatchAsync/serialized wrapper and UnregisterOnline apply these
        // even though the retained dungeon/card data belongs to an older run.
        next.room_load = false;
        next.seria_entry_town = 0;
        next.seria_door_sent_until = 0;
        next.seria_motion = None;
        next.potion_ready_at.clear();
        next.accepted_quests = crate::quests::accepted_ids(&character.state()?)?;
        next.town = 38;
        next.area = 1;
        next.x = 450;
        next.y = 234;
        next.dir = 5;
        next.in_login_room = true;
        next.phase = "Town".to_owned();
        next.channel_entry_area_pending = channel_reconnect;
        next.backpack_init_sent = true;
        next.town_avatar_refresh_pending = false;
        next.pc_room_buff = match room_type {
            128 => 1249,
            129 => 1250,
            _ => 0,
        };
        next.privilege_buff_entry = 0;
        *self = next;
        Ok(())
    }

    /// C7's explicit ordinary-channel fields. RememberPublicTown's SQL save
    /// remains outside this pure adapter; only its login-room flag is applied.
    pub fn apply_ordinary_deselection(
        &mut self,
        previous_selected: Option<u16>,
    ) -> Result<(), StoreError> {
        let mut next = self.clone();
        next.cards.selection_changed(previous_selected, None)?;
        next.room_load = false;
        next.seria_entry_town = 0;
        next.seria_door_sent_until = 0;
        next.seria_motion = None;
        next.potion_ready_at.clear();
        next.channel_entry_area_pending = false;
        if next.town != 38 || next.area != 1 {
            next.in_login_room = false;
        }
        next.town_avatar_refresh_pending = false;
        next.backpack_init_sent = false;
        next.dungeon_id = 0;
        next.map_id = 0;
        next.room = 0;
        next.kills = 0;
        next.op43_count = 0;
        next.op31_sent = false;
        next.picked_drops.clear();
        next.room_kills.clear();
        next.killed_by_map.clear();
        next.loaded_rooms.clear();
        next.pending_room = None;
        next.destroyed_quest_objects.clear();
        next.pending_story_object = None;
        next.settlement_started = false;
        next.phase = "CharacterList".to_owned();
        // C7 finishes with SendRosterAsync -> PublishPrivilegeRosterAsync,
        // which clears this connection-local entry before publishing N1631.
        next.privilege_buff_entry = 0;
        *self = next;
        Ok(())
    }

    pub fn exit_view(&self) -> TownExitRuntime {
        TownExitRuntime {
            phase: self.phase.clone(),
            dungeon_id: self.dungeon_id,
            town: self.town,
            area: self.area,
            x: self.x,
            y: self.y,
            dir: self.dir,
            pre_dungeon_town: self.pre_dungeon_town,
            pre_dungeon_area: self.pre_dungeon_area,
            pre_dungeon_x: self.pre_dungeon_x,
            pre_dungeon_y: self.pre_dungeon_y,
            pre_dungeon_dir: self.pre_dungeon_dir,
            player_dead: self.player_dead,
            need_town_avatar_resend: self.need_town_avatar_resend,
            town_avatar_refresh_pending: self.town_avatar_refresh_pending,
            privilege_buff_entry: self.privilege_buff_entry,
            potion_ready_at: self.potion_ready_at.clone(),
            pending_story_object: self.pending_story_object.clone(),
            accepted_quests: self.accepted_quests.clone(),
        }
    }
    pub fn apply_exit(&mut self, view: TownExitRuntime) {
        self.phase = view.phase;
        self.dungeon_id = view.dungeon_id;
        self.town = view.town;
        self.area = view.area;
        self.x = view.x;
        self.y = view.y;
        self.dir = view.dir;
        self.pre_dungeon_town = view.pre_dungeon_town;
        self.pre_dungeon_area = view.pre_dungeon_area;
        self.pre_dungeon_x = view.pre_dungeon_x;
        self.pre_dungeon_y = view.pre_dungeon_y;
        self.pre_dungeon_dir = view.pre_dungeon_dir;
        self.player_dead = view.player_dead;
        self.need_town_avatar_resend = view.need_town_avatar_resend;
        self.town_avatar_refresh_pending = view.town_avatar_refresh_pending;
        self.privilege_buff_entry = view.privilege_buff_entry;
        self.potion_ready_at = view.potion_ready_at;
        self.pending_story_object = view.pending_story_object;
        self.accepted_quests = view.accepted_quests;
    }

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
