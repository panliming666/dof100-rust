//! The first source-verified ordinary faction branch following actual
//! manual-past partial completion. Existing owner quest and town authorities
//! remain mandatory. No other faction, item, entry or quest progression here.
use crate::{
    quests::{NativeQuestCatalog, accepted_ids, faction_visible, ids},
    room_loading::RoomRuntime,
    store::{CharacterRecord, StoreError},
};
use serde_json::Value;
use std::collections::BTreeSet;

pub(crate) const QUEST: u32 = 3870;
const COMMUNICATOR: i64 = 10312154;

pub(crate) fn targets(body: &[u8]) -> bool {
    body.get(2..4) == Some(&(QUEST as u16).to_le_bytes()[..])
}
pub(crate) fn exact_meet(body: &[u8]) -> bool {
    body == [33, 0, 0x1e, 0x0f, 0, 0]
}
pub(crate) fn exact_finish(body: &[u8]) -> bool {
    body == [0, 0, 0x1e, 0x0f, 255, 255]
}
pub(crate) fn warm_location(runtime: &RoomRuntime, entry_pending: bool) -> bool {
    crate::ordinary_kept_potion::legal_room(runtime, entry_pending)
        && !runtime.in_login_room
        && !runtime.channel_entry_area_pending
        && runtime.dungeon_id == 0
        && runtime.wisdom.is_none()
        && runtime.town == 22
        && runtime.area == 1
}

pub(crate) fn eligible(
    row: &CharacterRecord,
    now: i64,
    ready_required: bool,
) -> Result<bool, StoreError> {
    // Ordinary levelling retains the actual C33 answer. The old level-96
    // manual-past witness has an empty answer map and stays separate.
    let natural = (85..=86).contains(&row.level) && crate::campaign86::configured()?.is_some();
    if !natural && (row.level != 96 || row.job != 0) {
        return Ok(false);
    }
    let state = row.state()?;
    let answer_ok = if natural {
        state["faction_question_answers"] == serde_json::json!({"3868":0})
    } else {
        state
            .get("faction_question_answers")
            .is_none_or(|v| v.is_null() || v.as_object().is_some_and(|o| o.is_empty()))
    };
    if (!natural && state.get("grow_type").map_or(Some(0), Value::as_u64) != Some(0))
        || state.get("blade_song").is_some_and(|v| !v.is_null())
        || state.get("faction_choice").and_then(Value::as_u64) != Some(u64::from(QUEST))
        || !answer_ok
        || state
            .get("quest_airship_used")
            .is_some_and(|v| !v.is_null())
        || state
            .get("airship_used_at_ms")
            .is_some_and(|v| !v.is_null())
        || crate::tutorial_flags::inventory(&state, now)
            .iter()
            .any(|r| r.1 == COMMUNICATOR)
        || !["accepted_quests", "completed_quests"].iter().all(|name| {
            state.get(*name).and_then(Value::as_array).is_some_and(|a| {
                a.iter()
                    .all(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()).is_some())
            })
        })
        || !state.get("npc_quest_ready").is_none_or(|v| {
            v.is_null()
                || v.as_object().is_some_and(|m| {
                    m.keys()
                        .all(|k| k.parse::<u32>().is_ok_and(|q| q.to_string() == *k))
                })
        })
    {
        return Ok(false);
    }
    let active = accepted_ids(&state)?;
    let completed = ids(&state, "completed_quests")?;
    if !active
        .iter()
        .filter(|q| (3870..=3874).contains(*q))
        .copied()
        .eq([QUEST])
        || !completed.contains(&3868)
        || !completed.contains(&3779)
        || active
            .iter()
            .any(|q| matches!(q, 3868 | 3869 | 12121 | 12122))
        || completed
            .iter()
            .any(|q| matches!(q, 3869 | 12121 | 12122) || (3870..=3874).contains(q))
        || (ready_required && state["npc_quest_ready"][QUEST.to_string()].as_bool() != Some(true))
    {
        return Ok(false);
    }
    let catalog = NativeQuestCatalog::pinned()?;
    let done = completed.iter().copied().collect::<BTreeSet<_>>();
    Ok(catalog.requirements_state(QUEST, &done)
        && faction_visible(&state, QUEST, &active, &completed)
        && catalog.character_eligible_state(row, &state, QUEST, &active, &done)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_branch_shape_rejects_unaccepted_and_wrong_body() {
        let row=CharacterRecord{id:1,account_id:"synthetic-owner".into(),slot:0,name:"initial".into(),level:96,job:0,state_json:serde_json::json!({"level":96,"grow_type":0,"inventory":[],"accepted_quests":[],"completed_quests":[]}).to_string(),favorite_slot:0,other:Default::default()};
        assert!(!eligible(&row, 1, false).unwrap());
        assert!(exact_meet(&[33, 0, 0x1e, 0x0f, 0, 0]));
        assert!(!exact_meet(&[33, 0, 0x1f, 0x0f, 0, 0]));
        assert!(!exact_meet(&[33, 0, 0x1e, 0x0f, 1, 0]));
        assert!(exact_finish(&[0, 0, 0x1e, 0x0f, 255, 255]));
        assert!(!exact_finish(&[0, 0, 0x1e, 0x0f, 0, 0]));
    }
    #[test]
    #[ignore = "actual original source generated same-owner phase states, read-only gate proof"]
    fn original_actual_source_faction_gates() {
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_MIA_FACTION_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
        assert_eq!(source["Complete"], true);
        for (label, side, expected, ready) in [
            ("partial-skip", "After", false, false),
            ("faction-accept", "After", true, false),
            ("faction-meet", "Before", true, false),
            ("faction-meet", "After", true, true),
            ("faction-hand-in", "After", false, false),
        ] {
            let c = source["Cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["Label"] == label)
                .unwrap();
            let row: CharacterRecord =
                serde_json::from_str(c[side]["Characters"][0].as_str().unwrap()).unwrap();
            assert_eq!(row.account_id, source["Owner"].as_str().unwrap());
            let now = (c["Now"].as_u64().unwrap() / 1000) as i64;
            assert_eq!(eligible(&row, now, false).unwrap(), expected);
            assert_eq!(eligible(&row, now, true).unwrap(), ready);
        }
        println!("MIA_SOURCE_GATE_PASS cases=5 writes=0");
    }
}
