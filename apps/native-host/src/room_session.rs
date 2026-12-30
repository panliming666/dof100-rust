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

    // Town polling runs after the real C16 publication, even while an
    // ordinary dungeon waits for C37. Its unchanged location projection
    // is not an exit and must not erase the privately retained live entry.
    // An exact comparison cannot reconstruct any runtime witness.
    fn unchanged_loading_location(&self, location: &TownExitRuntime) -> bool {
        self.phase == "DungeonSelect"
            && self.dungeon_id != 0
            && self.dungeon_entered_at_ticks > 0
            && *location == self.exit_view()
    }

    pub fn apply_movement(&mut self, view: crate::town_movement::TownMovementRuntime) {
        if !self.unchanged_loading_location(&view.location) {
            self.apply_exit(view.location);
        }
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
        next.story3146_terminal = None;
        next.story3146_settled = None;
        next.story3146_pickup_ledger = None;
        next.story3147_entry = None;
        next.story3147_terminal = None;
        next.story3147_settled = None;
        next.story3147_pickup_ledger = None;
        next.story3148_entry = None;
        next.story3148_terminal = None;
        next.story3148_settled = None;
        next.story3148_pickup_ledger = None;
        next.story3149_entry = None;
        next.story3149_terminal = None;
        next.story3149_settled = None;
        next.story3149_pickup_ledger = None;
        next.story3151_entry = None;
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
        next.story3146_terminal = None;
        next.story3146_settled = None;
        next.story3146_pickup_ledger = None;
        next.story3147_entry = None;
        next.story3147_terminal = None;
        next.story3147_settled = None;
        next.story3147_pickup_ledger = None;
        next.story3148_entry = None;
        next.story3148_terminal = None;
        next.story3148_settled = None;
        next.story3148_pickup_ledger = None;
        next.story3149_entry = None;
        next.story3149_terminal = None;
        next.story3149_settled = None;
        next.story3149_pickup_ledger = None;
        next.story3151_entry = None;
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
        if view.phase != "Dungeon" || view.dungeon_id != self.dungeon_id {
            self.story3146_terminal = None;
            self.story3146_settled = None;
            self.story3146_pickup_ledger = None;
            self.story3147_entry = None;
            self.story3147_terminal = None;
            self.story3147_settled = None;
            self.story3147_pickup_ledger = None;
            self.story3148_entry = None;
            self.story3148_terminal = None;
            self.story3148_settled = None;
            self.story3148_pickup_ledger = None;
            self.story3149_entry = None;
            self.story3149_terminal = None;
            self.story3149_settled = None;
            self.story3149_pickup_ledger = None;
        }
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
        // A verified third visit survives only real intra-dungeon movement
        // and its normal loading phase, never a different visit or town.
        if !matches!(view.phase.as_str(), "Dungeon" | "DungeonSelect")
            || view.dungeon_id != self.dungeon_id
        {
            self.story3147_entry = None;
            self.story3147_terminal = None;
            self.story3147_settled = None;
            self.story3147_pickup_ledger = None;
            self.story3148_entry = None;
            self.story3148_terminal = None;
            self.story3148_settled = None;
            self.story3148_pickup_ledger = None;
            self.story3149_entry = None;
            self.story3149_terminal = None;
            self.story3149_settled = None;
            self.story3149_pickup_ledger = None;
        }
        if view.phase != "Dungeon"
            || view.dungeon_id != self.dungeon_id
            || view.map_id != self.map_id
        {
            self.story3146_terminal = None;
            self.story3146_settled = None;
        }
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

#[cfg(test)]
mod synthetic_ordinary_session_projection_test {
    use super::*;
    use crate::{
        ordinary3_settlement::{OrdinaryCardRound, OrdinaryCardState},
        store::CharacterRecord,
    };
    use serde_json::json;
    use std::collections::{BTreeMap, BTreeSet};

    fn synthetic_character(id: u16, state_json: String) -> CharacterRecord {
        CharacterRecord {
            id,
            account_id: "synthetic-owner".into(),
            slot: id - 1,
            name: "Synthetic".into(),
            level: 1,
            job: 0,
            state_json,
            favorite_slot: 0,
            other: BTreeMap::new(),
        }
    }

    fn synthetic_runtime() -> RoomRuntime {
        RoomRuntime {
            phase: "Dungeon".into(),
            dungeon_id: 900,
            map_id: 901,
            room: 2,
            kills: 3,
            op43_count: 1,
            op31_sent: true,
            room_load: true,
            room_kills: BTreeSet::from([6]),
            killed_by_map: BTreeMap::from([(901, BTreeSet::from([6]))]),
            picked_drops: BTreeSet::from([7]),
            loaded_rooms: vec![[1, 1, 901]],
            pending_room: Some([2, 1, 902]),
            destroyed_quest_objects: BTreeMap::from([(901, BTreeMap::from([(5, 1)]))]),
            pending_story_object: Some(json!({"synthetic": true})),
            potion_ready_at: BTreeMap::from([(1, 100)]),
            settlement_started: true,
            cards: OrdinaryCardState {
                round: Some(OrdinaryCardRound {
                    members: vec![1],
                    published_free: BTreeMap::from([(1, BTreeSet::from([0]))]),
                    published_paid: BTreeMap::from([(1, BTreeSet::from([1]))]),
                    ..OrdinaryCardRound::default()
                }),
                free_card_claimed: true,
                ..OrdinaryCardState::default()
            },
            ..RoomRuntime::default()
        }
    }

    #[test]
    fn unchanged_loading_town_poll_is_not_an_exit_or_an_entry_authority() {
        let mut runtime = RoomRuntime {
            phase: "DungeonSelect".into(),
            dungeon_id: 6,
            map_id: 51,
            dungeon_entered_at_ticks: 1,
            room_load: true,
            pending_room: Some([0, 0, 51]),
            ..RoomRuntime::default()
        };
        let before = runtime.clone();
        let view = runtime.movement_view();
        assert!(runtime.unchanged_loading_location(&view.location));
        runtime.apply_movement(view);
        assert_eq!(runtime, before);
        assert!(runtime.story3147_entry.is_none());
        assert!(runtime.story3148_entry.is_none());
        let mut altered = runtime.movement_view();
        altered.location.dungeon_id = 9;
        assert!(!runtime.unchanged_loading_location(&altered.location));
        let mut actual_exit = runtime.movement_view();
        actual_exit.location.phase = "Town".into();
        actual_exit.location.dungeon_id = 0;
        assert!(!runtime.unchanged_loading_location(&actual_exit.location));
        runtime.apply_movement(actual_exit);
        assert_eq!(runtime.phase, "Town");
        assert_eq!(runtime.dungeon_id, 0);
        assert!(runtime.story3147_entry.is_none());
        assert!(runtime.story3148_entry.is_none());
    }

    #[test]
    fn changed_loading_location_is_not_hidden_by_same_dungeon_identity() {
        let mut runtime = RoomRuntime {
            phase: "DungeonSelect".into(),
            dungeon_id: 6,
            map_id: 51,
            dungeon_entered_at_ticks: 1,
            x: 20,
            room_load: true,
            pending_room: Some([0, 0, 51]),
            ..RoomRuntime::default()
        };
        let mut changed = runtime.movement_view();
        changed.location.x = 21;
        assert!(!runtime.unchanged_loading_location(&changed.location));
        runtime.apply_movement(changed);
        assert_eq!(runtime.x, 21);
        assert_eq!(runtime.phase, "DungeonSelect");
        assert_eq!(runtime.dungeon_id, 6);
        assert!(runtime.story3147_entry.is_none());
        assert!(runtime.story3148_entry.is_none());
    }

    #[test]
    fn changed_loading_dungeon_applies_and_cannot_create_entry_authority() {
        let mut runtime = RoomRuntime {
            phase: "DungeonSelect".into(),
            dungeon_id: 6,
            map_id: 51,
            dungeon_entered_at_ticks: 1,
            room_load: true,
            pending_room: Some([0, 0, 51]),
            ..RoomRuntime::default()
        };
        let mut changed = runtime.movement_view();
        changed.location.dungeon_id = 9;
        assert!(!runtime.unchanged_loading_location(&changed.location));
        runtime.apply_movement(changed);
        assert_eq!(runtime.phase, "DungeonSelect");
        assert_eq!(runtime.dungeon_id, 9);
        assert!(runtime.story3147_entry.is_none());
        assert!(runtime.story3147_terminal.is_none());
        assert!(runtime.story3148_entry.is_none());
        assert!(runtime.story3148_terminal.is_none());
    }

    #[test]
    fn deselection_clears_active_room_state_and_preserves_card_projection() {
        let mut runtime = synthetic_runtime();
        let before = runtime.cards.clone();
        runtime.apply_ordinary_deselection(Some(1)).unwrap();
        assert_eq!(runtime.phase, "CharacterList");
        assert_eq!(
            (runtime.dungeon_id, runtime.map_id, runtime.room),
            (0, 0, 0)
        );
        assert_eq!((runtime.kills, runtime.op43_count), (0, 0));
        assert!(!runtime.op31_sent);
        assert!(!runtime.room_load);
        assert!(!runtime.settlement_started);
        assert!(runtime.room_kills.is_empty());
        assert!(runtime.killed_by_map.is_empty());
        assert!(runtime.picked_drops.is_empty());
        assert!(runtime.loaded_rooms.is_empty());
        assert!(runtime.pending_room.is_none());
        assert!(runtime.destroyed_quest_objects.is_empty());
        assert!(runtime.pending_story_object.is_none());
        assert!(runtime.potion_ready_at.is_empty());

        let old_round = before.round.as_ref().unwrap();
        let round = runtime.cards.round.as_ref().unwrap();
        assert_eq!(round.members, vec![0]);
        assert_eq!(
            round.published_free.get(&0),
            old_round.published_free.get(&1)
        );
        assert_eq!(
            round.published_paid.get(&0),
            old_round.published_paid.get(&1)
        );
        assert!(!round.published_free.contains_key(&1));
        assert!(!round.published_paid.contains_key(&1));
        assert!(runtime.cards.free_card_claimed);

        let next = synthetic_character(2, json!({"accepted_quests": []}).to_string());
        runtime
            .apply_ordinary_selection(None, &next, true, 0)
            .unwrap();
        assert_eq!(runtime.phase, "Town");
        assert!(runtime.in_login_room);
        assert!(runtime.channel_entry_area_pending);
        assert!(runtime.backpack_init_sent);
        assert!(!runtime.room_load);
        assert!(runtime.accepted_quests.is_empty());
        assert_eq!(
            (runtime.dungeon_id, runtime.map_id, runtime.room),
            (0, 0, 0)
        );
        assert!(runtime.room_kills.is_empty());
        assert!(runtime.pending_room.is_none());
        let round = runtime.cards.round.as_ref().unwrap();
        assert_eq!(round.members, vec![2]);
        assert_eq!(
            round.published_free.get(&2),
            old_round.published_free.get(&1)
        );
        assert_eq!(
            round.published_paid.get(&2),
            old_round.published_paid.get(&1)
        );
        assert!(!round.published_free.contains_key(&0));
        assert!(!round.published_paid.contains_key(&0));
        assert!(runtime.cards.free_card_claimed);
    }

    #[test]
    fn stale_projection_rejects_without_altering_the_runtime() {
        let mut runtime = synthetic_runtime();
        let before = runtime.clone();
        let next = synthetic_character(2, json!({"accepted_quests": []}).to_string());
        assert!(matches!(
            runtime.apply_ordinary_selection(Some(3), &next, false, 0),
            Err(StoreError::InvalidRecord)
        ));
        assert_eq!(runtime, before);
        assert!(matches!(
            runtime.apply_ordinary_deselection(Some(3)),
            Err(StoreError::InvalidRecord)
        ));
        assert_eq!(runtime, before);
    }

    #[test]
    fn malformed_role_state_cannot_adopt_partial_projection() {
        let mut runtime = synthetic_runtime();
        let before = runtime.clone();
        let invalid = synthetic_character(2, "[]".into());
        assert!(matches!(
            runtime.apply_ordinary_selection(Some(1), &invalid, false, 0),
            Err(StoreError::InvalidRecord)
        ));
        assert_eq!(runtime, before);
    }
}
