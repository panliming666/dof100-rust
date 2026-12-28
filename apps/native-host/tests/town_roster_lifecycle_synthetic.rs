//! R121 pure in-memory lifecycle invariants. All fixture IDs, records and
//! timestamps below are arbitrary synthetic values; no external resources,
//! connection, identity provisioning or storage I/O is used.
use dof100_native_host::{
    ordinary3_settlement::{OrdinaryCardRound, OrdinaryCardState},
    room_loading::RoomRuntime,
    store::CharacterRecord,
    town_movement::SeriaMotion,
};
use std::collections::{BTreeMap, BTreeSet};

const FIRST: u16 = 7;
const NEXT: u16 = 19;

fn role(id: u16, state_json: &str) -> CharacterRecord {
    CharacterRecord {
        id,
        account_id: "synthetic-owner".into(),
        name: format!("Synthetic{id}"),
        slot: id,
        level: 1,
        job: 0,
        favorite_slot: 0,
        state_json: state_json.into(),
        other: BTreeMap::new(),
    }
}

fn dirty() -> RoomRuntime {
    let round = OrdinaryCardRound {
        members: vec![FIRST],
        rewards: BTreeMap::from([(0, 11)]),
        paid_rewards: BTreeMap::from([(0, 22)]),
        gold: BTreeMap::from([(0, 33)]),
        free_owners: BTreeMap::from([(2, 0)]),
        paid_owners: BTreeMap::from([(3, 0)]),
        published_free: BTreeMap::from([(FIRST, BTreeSet::from([2]))]),
        published_paid: BTreeMap::from([(FIRST, BTreeSet::from([3]))]),
        deadline_ticks: 51,
        ..Default::default()
    };
    RoomRuntime {
        phase: "Dungeon".into(),
        town: 8,
        area: 9,
        x: 23,
        y: 29,
        dir: 3,
        dungeon_id: 41,
        map_id: 43,
        room: 47,
        room_load: true,
        backpack_init_sent: true,
        channel_entry_area_pending: true,
        in_login_room: true,
        town_avatar_refresh_pending: true,
        seria_entry_town: 53,
        seria_door_sent_until: 59,
        seria_motion: Some(SeriaMotion {
            character: FIRST,
            x: 61,
            y: 67,
            speed: 71,
            started: 73,
        }),
        potion_ready_at: BTreeMap::from([(79, 83)]),
        pending_room: Some([1, 2, 3]),
        loaded_rooms: vec![[4, 5, 6]],
        room_kills: BTreeSet::from([89]),
        picked_drops: BTreeSet::from([97]),
        killed_by_map: BTreeMap::from([(101, BTreeSet::from([103]))]),
        destroyed_quest_objects: BTreeMap::from([(107, BTreeMap::from([(109, 1)]))]),
        pending_story_object: Some(serde_json::json!({"synthetic": true})),
        kills: 1,
        op43_count: 2,
        op31_sent: true,
        settlement_started: true,
        privilege_buff_entry: 113,
        cards: OrdinaryCardState {
            free_card_index: 2,
            paid_card_index: 3,
            free_card_claimed: true,
            round: Some(round),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[test]
fn deselection_clears_transient_room_state_without_moving_the_actor() {
    let mut rt = dirty();
    let location = (rt.town, rt.area, rt.x, rt.y, rt.dir);
    rt.apply_ordinary_deselection(Some(FIRST)).unwrap();
    assert_eq!(rt.phase, "CharacterList");
    assert_eq!((rt.town, rt.area, rt.x, rt.y, rt.dir), location);
    assert_eq!((rt.dungeon_id, rt.map_id, rt.room), (0, 0, 0));
    assert!(!rt.room_load && !rt.backpack_init_sent && !rt.channel_entry_area_pending);
    assert!(!rt.in_login_room && !rt.town_avatar_refresh_pending);
    assert_eq!((rt.seria_entry_town, rt.seria_door_sent_until), (0, 0));
    assert!(rt.seria_motion.is_none() && rt.potion_ready_at.is_empty());
    assert!(rt.pending_room.is_none() && rt.loaded_rooms.is_empty());
    assert!(rt.room_kills.is_empty() && rt.picked_drops.is_empty());
    assert!(rt.killed_by_map.is_empty() && rt.destroyed_quest_objects.is_empty());
    assert!(rt.pending_story_object.is_none());
    assert_eq!((rt.kills, rt.op43_count), (0, 0));
    assert!(!rt.op31_sent && !rt.settlement_started);
    assert_eq!(rt.privilege_buff_entry, 0);
}

#[test]
fn return_and_reselect_keep_one_round_projection_and_do_not_edit_role_record() {
    let mut rt = dirty();
    let original = rt.cards.round.clone().unwrap();
    rt.apply_ordinary_deselection(Some(FIRST)).unwrap();
    let after = rt.cards.round.as_ref().unwrap();
    assert_eq!(after.members, vec![0]);
    assert_eq!(after.published_free[&0], BTreeSet::from([2]));
    assert_eq!(after.published_paid[&0], BTreeSet::from([3]));
    assert!(!after.published_free.contains_key(&FIRST));
    assert!(!after.published_paid.contains_key(&FIRST));
    assert_eq!(after.rewards, original.rewards);
    assert_eq!(after.paid_rewards, original.paid_rewards);
    assert_eq!(after.gold, original.gold);
    assert_eq!(after.deadline_ticks, original.deadline_ticks);
    assert_eq!(after.free_owners, original.free_owners);
    assert_eq!(after.paid_owners, original.paid_owners);

    let deselected = rt.clone();
    rt.apply_ordinary_deselection(None).unwrap();
    assert_eq!(rt, deselected);
    // The in-memory representation round-trips without silently changing
    // the retained round identity or regenerating its contents.
    let encoded = serde_json::to_vec(&rt).unwrap();
    let mut rt: RoomRuntime = serde_json::from_slice(&encoded).unwrap();
    assert_eq!(rt, deselected);

    let selected = role(NEXT, r#"{"accepted_quests":[101,202]}"#);
    let original_row = selected.clone();
    rt.apply_ordinary_selection(None, &selected, false, 0)
        .unwrap();
    assert_eq!(rt.phase, "Town");
    assert!(rt.backpack_init_sent && rt.in_login_room);
    assert_eq!(rt.accepted_quests, vec![101, 202]);
    let after = rt.cards.round.as_ref().unwrap();
    assert_eq!(after.members, vec![NEXT]);
    assert_eq!(after.published_free[&NEXT], BTreeSet::from([2]));
    assert_eq!(after.published_paid[&NEXT], BTreeSet::from([3]));
    assert!(!after.published_free.contains_key(&0));
    assert!(!after.published_paid.contains_key(&0));
    assert_eq!(after.rewards, original.rewards);
    assert_eq!(after.paid_rewards, original.paid_rewards);
    assert_eq!(after.gold, original.gold);
    assert_eq!(selected, original_row);

    // Applying the same final projection again after the earlier identity
    // assignment must not create a second retained round or viewer bucket.
    let once = rt.clone();
    rt.apply_ordinary_selection(None, &selected, false, 0)
        .unwrap();
    assert_eq!(rt, once);
}

#[test]
fn unknown_round_identity_and_duplicate_viewer_projection_fail_atomically() {
    for mode in 0..3 {
        let mut rt = dirty();
        let round = rt.cards.round.as_mut().unwrap();
        match mode {
            0 => round.members = vec![NEXT],
            1 => {
                round.published_free.insert(0, BTreeSet::from([4]));
            }
            _ => {
                // The earlier free-bucket transfer would otherwise already
                // have run before this paid-bucket collision.
                round.published_paid.insert(0, BTreeSet::from([5]));
            }
        }
        let before = rt.clone();
        assert!(rt.apply_ordinary_deselection(Some(FIRST)).is_err());
        assert_eq!(rt, before, "entire runtime must remain unchanged");
    }
}

#[test]
fn invalid_new_role_state_does_not_partially_reselect() {
    let mut rt = dirty();
    rt.apply_ordinary_deselection(Some(FIRST)).unwrap();
    let before = rt.clone();
    for malformed in ["not json", "[]", "null"] {
        let candidate = role(NEXT, malformed);
        let original = candidate.clone();
        assert!(
            rt.apply_ordinary_selection(None, &candidate, false, 0)
                .is_err()
        );
        assert_eq!(rt, before);
        assert_eq!(candidate, original);
    }
}
