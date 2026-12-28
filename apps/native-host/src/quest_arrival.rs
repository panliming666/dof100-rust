//! Original direct C33 arrival for a limited set of already-open ordinary story objectives.
//! No quest completion, reward, movement retry, or scenario admission is added.
use crate::{
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::{NativeQuestCatalog, accepted_ids, ids},
    room_loading::RoomRuntime,
    selection_session::RequestedRoster,
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
};
use serde_json::{Value, json};

// Exact approved ordinary public rectangles from the pinned Source.
#[derive(Clone, Copy)]
struct Target {
    id: u32,
    prior: u32,
    region_quest: u32,
    level: u16,
    town: u32,
    area: u32,
    rect: [i32; 4],
}

const TARGETS: [Target; 9] = [
    Target {
        id: 3218,
        prior: 3217,
        region_quest: 3156,
        level: 30,
        town: 39,
        area: 0,
        rect: [932, 159, 800, 300],
    },
    Target {
        id: 3223,
        prior: 3222,
        region_quest: 3156,
        level: 30,
        town: 39,
        area: 2,
        rect: [388, 165, 300, 300],
    },
    Target {
        id: 3256,
        prior: 3255,
        region_quest: 3248,
        level: 36,
        town: 42,
        area: 1,
        rect: [299, 259, 100, 100],
    },
    Target {
        id: 3278,
        prior: 3277,
        region_quest: 3248,
        level: 39,
        town: 42,
        area: 1,
        rect: [346, 152, 300, 300],
    },
    Target {
        id: 3332,
        prior: 3331,
        region_quest: 3156,
        level: 46,
        town: 39,
        area: 3,
        rect: [11, 175, 400, 150],
    },
    Target {
        id: 3673,
        prior: 3672,
        region_quest: 3156,
        level: 80,
        town: 40,
        area: 2,
        rect: [254, 218, 100, 145],
    },
    Target {
        id: 3677,
        prior: 3676,
        region_quest: 3156,
        level: 80,
        town: 40,
        area: 2,
        rect: [204, 215, 350, 145],
    },
    Target {
        id: 3845,
        prior: 3844,
        region_quest: 3779,
        level: 85,
        town: 22,
        area: 4,
        rect: [33, 251, 200, 200],
    },
    Target {
        id: 3860,
        prior: 3859,
        region_quest: 3779,
        level: 85,
        town: 22,
        area: 1,
        rect: [1517, 187, 700, 300],
    },
];

fn target(body: &[u8]) -> Option<Target> {
    if !matches!(body.len(), 6 | 7) || body[..2] != [33, 0] {
        return None;
    }
    let quest = u32::from(u16::from_le_bytes([body[2], body[3]]));
    TARGETS.into_iter().find(|t| t.id == quest)
}

/// Preserve other C33 requests and the source outer malformed-length silence.
pub(crate) fn request(body: &[u8]) -> bool {
    target(body).is_some()
}

pub(crate) struct Scope<'a> {
    pub row: Option<&'a CharacterRecord>,
    pub account: Option<&'a str>,
    pub current: bool,
    pub authority: Option<&'a RequestedRoster>,
    pub runtime: &'a RoomRuntime,
    pub body: &'a [u8],
    pub now: i64,
}

/// Exact direct arrival only after an ordinary C31 and actual town movement.
/// Unknown pending/retry states retain their existing closed behavior.
pub(crate) fn execute(
    store: &NativeMysqlStore,
    scope: Scope<'_>,
) -> Result<Option<PreparedSessionCommand>, StoreError> {
    let (Some(row), Some(account), Some(authority)) = (scope.row, scope.account, scope.authority)
    else {
        return Ok(None);
    };
    let Some(target) = target(scope.body) else {
        return Ok(None);
    };
    let runtime = scope.runtime;
    let [x, y, width, height] = target.rect;
    if !scope.current
        || row.account_id != account
        || scope.body.len() != 6
        || scope.body[4..] != [0, 0]
        || runtime.phase != "Town"
        || runtime.town != target.town
        || runtime.area != target.area
        || runtime.pending_story_walk.is_some()
        || !(x..x + width).contains(&runtime.x)
        || !(y..y + height).contains(&runtime.y)
        || !runtime.accepted_quests.contains(&target.id)
    {
        return Ok(None);
    }
    let catalog = NativeQuestCatalog::pinned()?;
    let logical = &authority.row;
    let state = logical.state()?;
    let completed = ids(&state, "completed_quests")?;
    if !accepted_ids(&state)?.contains(&target.id)
        || completed.contains(&target.id)
        || !completed.contains(&target.region_quest)
        || !completed.contains(&target.prior)
        || u16::from(logical.level) < target.level
        || !catalog.acceptance_character_eligible(logical, target.id)?
        || !catalog.requirements_state(target.id, &completed.into_iter().collect())
    {
        return Ok(None);
    }
    let attempt = (|| {
        let snapshot = store.account_snapshot(account)?;
        if crate::selection_session::fixed_view_revision(&snapshot, account)?
            != authority.fixed_revision
        {
            return Err(StoreError::RevisionConflict);
        }
        let before = snapshot
            .characters
            .iter()
            .find(|r| r.id == row.id && r.account_id == account)
            .ok_or(StoreError::RevisionConflict)?;
        use crate::selection_switch::{commit_projection, source_selected_physical};
        if source_selected_physical(&snapshot, logical)? != *before
            || (row != before && source_selected_physical(&snapshot, row)? != *before)
        {
            return Err(StoreError::RevisionConflict);
        }
        // Narrow durable fact only. Preserve the physical row and all existing
        // assets, account, and world globals; do not normalize unrelated data.
        let mut next = before.state()?;
        if next.get("wisdom_map_ready").is_none_or(Value::is_null) {
            next["wisdom_map_ready"] = json!({});
        }
        let Some(ready) = next["wisdom_map_ready"].as_object_mut() else {
            return Ok(None);
        };
        ready.insert(target.id.to_string(), json!(true));
        let mut candidate = before.clone();
        candidate.state_json = next.to_string();
        let candidate = commit_projection(&snapshot, before, &candidate, scope.now)?;
        if candidate.state()? != next {
            return Ok(None);
        }
        store
            .save_native_world_stage(&snapshot, &candidate, &snapshot.globals, true)
            .map(Some)
    })();
    match attempt {
        Err(StoreError::RevisionConflict | StoreError::Unavailable) => Ok(None),
        other => other,
    }
}

pub(crate) fn ack(body: &[u8]) -> [u8; 7] {
    let quest = target(body).expect("scoped direct arrival").id;
    let mut ack = [0; 7];
    ack[0] = 1;
    ack[1..3].copy_from_slice(&(quest as u16).to_le_bytes());
    ack
}

pub(crate) fn active(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let logical = crate::inventory::runtime_row(snapshot, row, now)?;
    NativeQuestProgressView::new(
        &logical,
        NativeQuestCatalog::pinned()?,
        NativeQuestProgressCatalog::pinned()?,
        now,
    )?
    .active561()
}
