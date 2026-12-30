//! F189 detached source refusal only. Fixed fd72 AradConquest.cs and
//! AradCampaign/Progress: exact empty-team start and absent-run cancel/settle.
//! No admission, state synchronization, random generation, claim or grant.
//! A future private bridge must independently prove the actual current owner
//! and a fresh exact own physical/AdventureAccount snapshot.
use crate::{
    arad_state::AradAccountState, room_loading::RoomRuntime, store::CharacterRecord,
    town_entry::EntryPacket,
};
use serde_json::Value;

pub(crate) fn exact_request(op: u16, body: &[u8]) -> bool {
    let size = match op {
        1833 => 104,
        1834 | 1835 => 8,
        _ => return false,
    };
    body.len() == size
        && body[..4] == 1i32.to_le_bytes()
        && body[4..8] == 30001i32.to_le_bytes()
        && body[8..].iter().all(|&b| b == 0)
}

fn ordinary_town(room: &RoomRuntime) -> bool {
    room.phase == "Town"
        && room.town == 38
        && room.area == 1
        && room.in_login_room
        && room.backpack_init_sent
        && !room.channel_entry_area_pending
        && room.dungeon_id == 0
        && room.map_id == 0
        && !room.player_dead
        && !room.room_load
        && room.pending_room.is_none()
        && room.pending_story_walk.is_none()
        && room.active_dungeon_route.is_none()
        && room.wisdom.is_none()
        && !room.settlement_started
        && !room.settlement_published
        && room.siroco_chain_quest == 0
}

pub(crate) fn own_empty_conquest(row: &CharacterRecord, account: &Value, now: i64) -> bool {
    if row.id == 0
        || row.account_id.is_empty()
        || row.slot != 0
        || row.level != 1
        || row.job != 9
        || !(0..=253_402_271_999).contains(&now)
    {
        return false;
    }
    let Ok(role) = row.state() else {
        return false;
    };
    if role.get("grow_type").and_then(Value::as_u64) != Some(0)
        || [
            "pending_arad_conquest_mail",
            "pending_adventure_weekly_mail",
            "pending_title_section_mail",
        ]
        .iter()
        .any(|key| row.state_json.contains(*key) || role.get(*key).is_some())
    {
        return false;
    }
    let Ok(today) = crate::journey::service_day(now) else {
        return false;
    };
    let Ok(campaign_day) = i32::try_from((now + 7200) / 86400) else {
        return false;
    };
    if today <= 0
        || account.get("LoginDay").and_then(Value::as_i64) != Some(i64::from(today))
        || account.get("Coins").and_then(Value::as_i64) != Some(0)
        || account
            .get("Materials")
            .and_then(|v| v.get("Ticket"))
            .and_then(Value::as_i64)
            != Some(10)
    {
        return false;
    }
    let Some(raw) = account.get("AradState").and_then(Value::as_str) else {
        return false;
    };
    let Ok(json) = serde_json::from_str::<Value>(raw) else {
        return false;
    };
    // Required source fields must exist. Do not interpret absent/malformed
    // fields as a default or use serde defaults to mint readiness.
    if !json.is_object()
        || json.get("TutorialGift").and_then(Value::as_bool) != Some(true)
        || json.get("Recruited").and_then(Value::as_bool) != Some(false)
        || json.get("FirstAdventure").and_then(Value::as_i64) != Some(0)
        || json.get("ActivePlayer").and_then(Value::as_i64) != Some(0)
        || !json.get("Current").is_some_and(Value::is_null)
    {
        return false;
    }
    let Some(roster) = json.get("Roster") else {
        return false;
    };
    let Some(campaign) = json.get("Campaign") else {
        return false;
    };
    if roster
        .get("Heroes")
        .and_then(Value::as_array)
        .is_none_or(|v| v.len() != 1)
        || !["Mercenaries", "Presets"].iter().all(|key| {
            roster
                .get(*key)
                .and_then(Value::as_array)
                .is_some_and(Vec::is_empty)
        })
        || campaign.get("ConquerArea").and_then(Value::as_i64) != Some(0)
        || campaign.get("Day").and_then(Value::as_i64) != Some(i64::from(campaign_day))
        || campaign.get("Week").and_then(Value::as_i64) != Some(i64::from(campaign_day / 7))
        || !["Runs", "Cleared", "SettledConquests"].iter().all(|key| {
            campaign
                .get(*key)
                .and_then(Value::as_array)
                .is_some_and(Vec::is_empty)
        })
        || !["Claims", "RestUntil", "RestCount"].iter().all(|key| {
            campaign
                .get(*key)
                .and_then(Value::as_object)
                .is_some_and(serde_json::Map::is_empty)
        })
    {
        return false;
    }
    let Ok(state) = AradAccountState::read_native(Some(raw)) else {
        return false;
    };
    matches!(state.roster.heroes.as_slice(), [hero] if hero.id == i32::from(row.id) && hero.grade == 5 && hero.job == 9 && hero.grow == 1)
        && state.tutorial_gift
        && !state.recruited
        && state.first_adventure == 0
        && state.active_player == 0
        && state.current.is_none()
        && state.roster.mercenaries.is_empty()
        && state.roster.presets.is_empty()
        && state.campaign.runs.is_empty()
        && state.campaign.cleared.is_empty()
        && state.campaign.settled_conquests.is_empty()
        && state.campaign.claims.is_empty()
        && state.campaign.rest_count.is_empty()
        && state.campaign.rest_until.is_empty()
        && state.campaign.conquer_area == 0
        && state.campaign.day == campaign_day
        && state.campaign.week == campaign_day / 7
}

pub(crate) fn plan_exact_refusal(
    row: &CharacterRecord,
    account: &Value,
    room: &RoomRuntime,
    op: u16,
    body: &[u8],
    now: i64,
) -> Option<EntryPacket> {
    if !exact_request(op, body) || !ordinary_town(room) || !own_empty_conquest(row, account, now) {
        return None;
    }
    // The only source result is Fail(1). No N1969/1970, asset or mail
    // publication, no generic rejection for unverified modes or callers.
    Some(EntryPacket {
        class: 1,
        opcode: op,
        body: vec![0, 1, 0],
        compressed: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    const NOW: i64 = 1_700_000_000;
    fn fixture() -> (CharacterRecord, Value, RoomRuntime) {
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            name: "fixture".into(),
            level: 1,
            job: 9,
            state_json: json!({"grow_type":0}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let day = i32::try_from((NOW + 7200) / 86400).unwrap();
        // Pure structural observations only; this is not an earned account
        // or owner authority and never enters a database or runtime.
        let arad = json!({"TutorialGift":true,"Recruited":false,"FirstAdventure":0,"ActivePlayer":0,"Current":null,
            "Roster":{"Heroes":[{"Id":1,"Grade":5,"Job":9,"Grow":1}],"Mercenaries":[],"Presets":[]},
            "Campaign":{"Day":day,"Week":day/7,"ConquerArea":0,"Runs":[],"Cleared":[],"SettledConquests":[],"Claims":{},"RestUntil":{},"RestCount":{}}});
        let account = json!({"LoginDay":crate::journey::service_day(NOW).unwrap(),"Coins":0,"Materials":{"Ticket":10},"AradState":arad.to_string()});
        let room = RoomRuntime {
            phase: "Town".into(),
            town: 38,
            area: 1,
            in_login_room: true,
            backpack_init_sent: true,
            ..Default::default()
        };
        (row, account, room)
    }
    fn request(op: u16) -> Vec<u8> {
        let mut body = vec![0; if op == 1833 { 104 } else { 8 }];
        body[..4].copy_from_slice(&1i32.to_le_bytes());
        body[4..8].copy_from_slice(&30001i32.to_le_bytes());
        body
    }
    #[test]
    fn exact_three_source_no_team_run_refusals() {
        let (row, account, room) = fixture();
        for op in [1833, 1834, 1835] {
            let body = request(op);
            let p = plan_exact_refusal(&row, &account, &room, op, &body, NOW).unwrap();
            assert_eq!((p.class, p.opcode, p.compressed), (1, op, false));
            assert_eq!(p.body, [0, 1, 0]);
            let mut bad = body.clone();
            bad[4] = 0;
            assert!(plan_exact_refusal(&row, &account, &room, op, &bad, NOW).is_none());
            assert!(plan_exact_refusal(&row, &account, &room, op, &body[..7], NOW).is_none());
        }
        let mut team = request(1833);
        team[8] = 1;
        assert!(plan_exact_refusal(&row, &account, &room, 1833, &team, NOW).is_none());
    }
    #[test]
    fn rejects_other_owner_run_team_period_and_malformed_observation() {
        let (row, account, room) = fixture();
        let body = request(1835);
        let rejects =
            |a: &Value| assert!(plan_exact_refusal(&row, a, &room, 1835, &body, NOW).is_none());
        let mut other = account.clone();
        other["Materials"]["Ticket"] = json!(0);
        rejects(&other);
        for (path, v) in [
            ("Current", json!({})),
            ("TutorialGift", json!(false)),
            ("ActivePlayer", json!(2)),
        ] {
            let mut other = account.clone();
            let mut raw: Value =
                serde_json::from_str(other["AradState"].as_str().unwrap()).unwrap();
            raw[path] = v;
            other["AradState"] = json!(raw.to_string());
            rejects(&other);
        }
        for (path, v) in [
            ("Runs", json!([{}])),
            ("Claims", json!({"30001":1})),
            ("Day", json!(0)),
        ] {
            let mut other = account.clone();
            let mut raw: Value =
                serde_json::from_str(other["AradState"].as_str().unwrap()).unwrap();
            raw["Campaign"][path] = v;
            other["AradState"] = json!(raw.to_string());
            rejects(&other);
        }
        let mut other = account.clone();
        let mut raw: Value = serde_json::from_str(other["AradState"].as_str().unwrap()).unwrap();
        raw["Roster"]["Heroes"][0]["Id"] = json!(2);
        other["AradState"] = json!(raw.to_string());
        rejects(&other);
        assert!(plan_exact_refusal(&row, &account, &room, 1835, &body, NOW + 86400).is_none());
        let mut room = room;
        room.phase = "Dungeon".into();
        assert!(plan_exact_refusal(&row, &account, &room, 1835, &body, NOW).is_none());
    }
}
