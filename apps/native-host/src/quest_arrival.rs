//! Original direct C33 arrival for a limited set of already-open ordinary story objectives.
//! Town meetings record readiness and can commit an earned campaign child
//! together with its item changes. Parent retries never create NPC readiness.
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
    TARGETS.into_iter().find(|t| t.id == quest).or_else(|| {
        let book = crate::campaign86::configured().ok().flatten()?;
        if book.has_report(quest) {
            return Some(Target {
                id: quest,
                level: book.nodes[&quest].level.into(),
                town: 0,
                area: 0,
                rect: [0; 4],
                prior: 0,
                region_quest: 0,
            });
        }
        let (level, [t, a, x, y, w, h]) = book.rectangle(quest)?;
        Some(Target {
            id: quest,
            level,
            town: t.try_into().ok()?,
            area: a.try_into().ok()?,
            rect: [x, y, w, h],
            prior: 0,
            region_quest: 0,
        })
    })
}

// Explicit ordinary destinations from GameServer.NpcQuests.cs. Only
// Ordinary meetings without automatic event-step completion or another
// specialized handler. Cost objectives below only mark the conversation;
// the independently verified hand-in path owns material consumption.
pub(crate) fn npc_locations(id: u32) -> Option<&'static [(u32, u32)]> {
    match id {
        // Ordinary first village meeting; the real 3145 hand-in is mandatory.
        4873 | 4875 => Some(&[(38, 0)]),
        // Original ordinary side meetings: NPC2's town-phase table.
        3100 | 3101 => Some(&[(38, 1), (68, 0)]),
        // NPC 45 uses the same ordinary-town fallback as 3287.
        _ if crate::campaign86::cube_gate(id) => None,
        4539 | 2002 if crate::campaign86::configured().ok().flatten().is_some() => Some(&[]),
        10100 => Some(&[(39, 0)]),
        // Original ordinary NPC58 fallback. The two distinct gunner
        // career restrictions remain in CharacterEligible.
        3568 | 3569 => Some(&[(6, 0)]),
        // Original ordinary NPC469 and NPC348 fallback locations.
        // Existing CharacterEligible owns class and branch compatibility.
        4849 => Some(&[(31, 1), (60, 1), (63, 0)]),
        12746 | 12791 => Some(&[(22, 3), (30, 1)]),
        3870 => Some(&[(22, 1)]), // Original destination NPC346, first faction only.
        3159 | 3181 | 3221 | 3222 | 3330 => Some(&[(39, 4), (45, 2)]),
        3161 | 3165 | 3167 | 3173 | 3176 => Some(&[(40, 0), (40, 3)]),
        3166 | 3184 | 3186 | 3289 | 3329 => Some(&[(39, 0)]),
        3172 | 3180 | 3195 => Some(&[(40, 0)]),
        3174 | 3175 | 3193 | 3219 | 3220 | 3253 | 3288 => Some(&[(40, 2)]),
        3192 | 3217 | 3225 | 3252 | 3279 | 3280 => Some(&[(39, 1)]),
        3194 | 3196 | 3207 | 3208 | 3216 => Some(&[(40, 1), (40, 4), (40, 6)]),
        3226 | 3234 | 3235 | 3251 | 3254 => Some(&[(41, 0)]),
        3227 | 3231 | 3250 | 3268 => Some(&[(41, 1)]),
        3255 | 3267 | 3277 => Some(&[(42, 2)]),
        3266 | 3276 => Some(&[(42, 0)]),
        3282 | 3290 | 3294 | 3298 | 3324 | 3328 => Some(&[(43, 0)]),
        3331 => Some(&[(40, 1), (40, 6)]),
        3269 | 3345 => Some(&[(40, 1), (40, 3)]),
        _ => crate::campaign86::configured().ok().flatten()?.meeting(id),
    }
}

fn npc_target(body: &[u8]) -> Option<u32> {
    if !matches!(body.len(), 6 | 7) || body[..2] != [33, 0] {
        return None;
    }
    let id = u32::from(u16::from_le_bytes([body[2], body[3]]));
    npc_locations(id).map(|_| id)
}

fn parent_request(body: &[u8]) -> Option<u32> {
    let [33, 0, low, high, 0, 0] = body else {
        return None;
    };
    let parent = u32::from(u16::from_le_bytes([*low, *high]));
    crate::quest_complete::event_parent(parent).then_some(parent)
}

/// Preserve other C33 requests and the source outer malformed-length silence.
pub(crate) fn request(body: &[u8]) -> bool {
    target(body).is_some() || npc_target(body).is_some() || parent_request(body).is_some()
}

/// The original ordinary material and direct hunt objective requests are
/// progress reads, not NPC arrivals, quest acceptance, or completion.
pub(crate) fn collection_progress_target(body: &[u8]) -> Option<u32> {
    if !matches!(body.len(), 6 | 7) || body[..2] != [33, 0] {
        return None;
    }
    let id = u32::from(u16::from_le_bytes([body[2], body[3]]));
    if crate::campaign86::cube_gate(id)
        || crate::campaign86::awakening_cost(id)
        || id == 12829 && crate::campaign86::anton_enabled()
        || crate::campaign86::configured()
            .ok()
            .flatten()
            .is_some_and(|book| book.second_collection(id))
    {
        return Some(id);
    }
    matches!(
        id,
        3229 | 3233 | 3203 | 3182 | 3209 | 3291 | 3270 | 3284 | 3293
    )
    .then_some(id)
}

fn progress_ack(quest: u32, remaining: u32) -> [u8; 7] {
    let mut ack = [0; 7];
    ack[0] = 1;
    ack[1..3].copy_from_slice(&(quest as u16).to_le_bytes());
    ack[3..7].copy_from_slice(&remaining.to_le_bytes());
    ack
}

pub(crate) fn collection_progress_rejected() -> Vec<u8> {
    vec![0, 7, 0]
}

pub(crate) fn collection_progress_response(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    quest: u32,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let supported = matches!(
        quest,
        3229 | 3233 | 3203 | 3182 | 3209 | 3291 | 3270 | 3284 | 3293
    ) || crate::campaign86::cube_gate(quest)
        || crate::campaign86::awakening_cost(quest)
        || quest == 12829 && crate::campaign86::anton_enabled()
        || crate::campaign86::configured()?.is_some_and(|book| book.second_collection(quest));
    if !supported
        || !current_owner
        || runtime.phase != "Town"
        || snapshot.account.id != selected.account_id
        || !runtime.accepted_quests.contains(&quest)
    {
        return Ok(collection_progress_rejected());
    }
    let Some(row) = snapshot
        .characters
        .iter()
        .find(|row| row.id == selected.id && row.account_id == selected.account_id)
    else {
        return Ok(collection_progress_rejected());
    };
    // C31 publishes the saved physical row. It contains no virtual cube
    // slots to strip. Require exact equality with the live owner row in
    // that case. The hand-in still validates the pool revision separately.
    if !(crate::campaign86::cube_gate(quest) && selected == row)
        && crate::selection_switch::source_selected_physical(snapshot, selected)? != *row
    {
        return Ok(collection_progress_rejected());
    }
    let state = row.state()?;
    // This newly observed ordinary hunt scope reads nonready saved counts
    // only. It is not an entry, clear, ready-state or completion handler.
    if quest == 3203
        && state
            .get("quest_hunt_ready")
            .and_then(|flags| flags.get("3203"))
            .and_then(Value::as_bool)
            == Some(true)
    {
        return Ok(collection_progress_rejected());
    }
    if !accepted_ids(&state)?.contains(&quest) || ids(&state, "completed_quests")?.contains(&quest)
    {
        return Ok(collection_progress_rejected());
    }
    let catalog = NativeQuestCatalog::pinned()?;
    let completed = catalog.effective_completed(row)?.into_iter().collect();
    if !catalog.requirements_state(quest, &completed)
        || !catalog.acceptance_character_eligible(row, quest)?
        || !catalog.effective_accepted(row, false)?.contains(&quest)
    {
        return Ok(collection_progress_rejected());
    }
    // Exact source ordinary collection objectives, not general collection
    // admission. The original 3270 fixed-pool scope stays equally strict;
    // 3284/3293 read only normal physically held non-shared materials.
    // Counts always come from the existing checked owner projection.
    if let Some((minimum, prior)) = match quest {
        12829 => Some((85, 3779)),
        3270 => Some((38, 3269)),
        3284 => Some((40, 3283)),
        3293 => Some((41, 3292)),
        _ => None,
    } {
        if row.level < minimum
            || !completed.contains(&prior)
            || !catalog.manual_acceptance_scope(quest)
            || !crate::ordinary_kept_potion::canonical_position_metadata(&state)
            // A blocked physical material archive is not an ordinary
            // current pool, even if a contradictory pool also exists.
            || snapshot
                .globals
                .get("AccountFixedMaterialBlocks")
                .filter(|value| !value.is_null())
                .is_some_and(|value| {
                    value.as_object().is_none_or(|blocks| blocks.contains_key(&row.account_id))
                })
            || crate::legacy_fixed::eligible_row(snapshot, row)?
        {
            return Ok(collection_progress_rejected());
        }
        let rows = crate::inventory::rows(&state)?;
        if state
            .get("inventory")
            .is_some_and(|raw| raw.as_array().is_none_or(|items| items.len() != rows.len()))
            || rows
                .iter()
                .map(|r| r.0)
                .collect::<std::collections::BTreeSet<_>>()
                .len()
                != rows.len()
        {
            return Ok(collection_progress_rejected());
        }
    }
    let logical = crate::inventory::runtime_row(snapshot, row, now)?;
    let remaining = NativeQuestProgressView::new(
        &logical,
        catalog,
        NativeQuestProgressCatalog::pinned()?,
        now,
    )?
    .remaining(quest)?;
    if quest == 3203 && remaining == 0 {
        return Ok(collection_progress_rejected());
    }
    Ok(progress_ack(quest, remaining).to_vec())
}

/// Match the source first-contact restriction before recording a durable
/// dialogue flag. Same already-ready meeting is a read, not another save.
/// None denotes rejection. Some(None) denotes a successful read-only retry.
#[cfg(test)]
pub(crate) fn plan_npc(
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    body: &[u8],
) -> Result<Option<Option<CharacterRecord>>, StoreError> {
    plan_npc_current(row, runtime, body, None)
}

fn plan_npc_current(
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    body: &[u8],
    snapshot: Option<&NativeAccountSnapshot>,
) -> Result<Option<Option<CharacterRecord>>, StoreError> {
    let Some(id) = npc_target(body) else {
        return Ok(None);
    };
    let in_town = runtime.phase == "Town"
        && npc_locations(id).is_some_and(|loc| {
            (matches!(id, 3287 | 4539 | 2002) && loc.is_empty())
                || loc.contains(&(runtime.town, runtime.area))
        });
    let in_story = runtime.campaign86
        && runtime.phase == "Dungeon"
        && !runtime.player_dead
        && runtime.pending_room.is_none()
        && runtime.siroco_chain_quest == id
        && matches!(
            (id, runtime.dungeon_id, runtime.map_id),
            (3516, 7163, 311192) | (3634, 71, 91798) | (3688, 517, 91865)
        )
        && crate::campaign86::configured()?.is_some();
    if body.last() != Some(&0) || !(in_town || in_story) || !runtime.accepted_quests.contains(&id) {
        return Ok(None);
    }
    if id == crate::mia_faction_prereq::QUEST && !crate::mia_faction_prereq::exact_meet(body) {
        return Ok(None);
    }
    let catalog = NativeQuestCatalog::pinned()?;
    let progress = NativeQuestProgressCatalog::pinned()?;
    let mut state = row.state()?;
    let accepted = accepted_ids(&state)?;
    let done = ids(&state, "completed_quests")?;
    // Keep this earliest meeting dependent on the actual prior task record.
    // An accepted ID alone is insufficient for the ordinary 3145→4873 chain.
    if id == 4873
        && (!done.contains(&3145)
            || !catalog.requirements_state(id, &done.iter().copied().collect()))
    {
        return Ok(None);
    }
    // Fourth ordinary story continuation: the original first contact
    // requires actual completed 3148, not a detached accepted ID.
    if id == 4875
        && (!catalog.requirements_state(id, &done.iter().copied().collect())
            || !(crate::quests::starter_history(row, id)?
                || crate::story3148_archive::meeting_current(snapshot, row, false)?))
    {
        return Ok(None);
    }
    // The original ordinary side reward slice remains the already-supported
    // below-cap C34 scope. No Town admission or task is created here.
    if matches!(id, 3100 | 3101)
        && (!(30..100).contains(&row.level)
            || !catalog.requirements_state(id, &done.iter().copied().collect()))
    {
        return Ok(None);
    }
    // These independent epic meetings are not an automatic child step.
    if !progress.is_npc_objective(id)
        || (row.level <= 86
            && crate::campaign86::configured()?.is_some_and(|b| b.nodes.contains_key(&id))
            && (!catalog.requirements_state(id, &done.iter().copied().collect())
                || !catalog.finish_step_allowed(
                    id,
                    &accepted.iter().copied().collect(),
                    &done.iter().copied().collect(),
                )
                || (runtime.town == 11
                    && ((3618..=3694).contains(&id)
                        || crate::campaign86::configured()?.is_some_and(|b| b.second_step(id)))
                    && (row.level < 75 || !done.contains(&3616)))))
        || !accepted.contains(&id)
        || done.contains(&id)
        || !catalog.character_eligible_state(
            row,
            &state,
            id,
            &accepted,
            &done.into_iter().collect(),
        )?
        || !catalog.effective_accepted(row, false)?.contains(&id)
    {
        return Ok(None);
    }
    if state
        .get("npc_quest_ready")
        .and_then(|flags| flags.get(id.to_string()))
        .and_then(Value::as_bool)
        == Some(true)
    {
        return Ok(Some(None));
    }
    if !state.get("npc_quest_ready").is_some_and(Value::is_object) {
        state["npc_quest_ready"] = json!({});
    }
    state["npc_quest_ready"][id.to_string()] = json!(true);
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(Some(Some(next)))
}

fn story_updates(
    snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    next: &CharacterRecord,
    now: i64,
) -> Result<Vec<crate::town_entry::EntryPacket>, StoreError> {
    if before.state()?["completed_quests"] == next.state()?["completed_quests"] {
        return Ok(Vec::new());
    }
    let mut changes = crate::quest_complete::quest_item_changes(before, next, now)?;
    changes.extend(
        crate::quest_accept::snapshot_packets(snapshot, next, now)?
            .into_iter()
            .filter(|p| matches!(p.opcode, 342 | 21)),
    );
    Ok(changes)
}

pub(crate) fn plan_story_arrival(
    snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    runtime: &RoomRuntime,
    body: &[u8],
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    if let Some(parent) = parent_request(body) {
        if !runtime.accepted_quests.contains(&parent) {
            return Ok(None);
        }
        return crate::quest_complete::resume_story_event(
            snapshot,
            before,
            parent,
            &runtime.phase,
            now,
        );
    }
    let Some(next) = plan_npc_current(before, runtime, body, Some(snapshot))? else {
        return Ok(None);
    };
    let candidate = if let Some(next) = next {
        crate::selection_switch::commit_projection(snapshot, before, &next, now)?
    } else {
        before.clone()
    };
    if let Some(id) = npc_target(body)
        && let Some(parent) = NativeQuestCatalog::pinned()?.parent_id(id)
        && let Some(child) =
            crate::quest_complete::advance_story_step(snapshot, &candidate, parent, now)?
    {
        return Ok(Some(child));
    }
    Ok(Some(candidate))
}

fn execute_npc(
    store: &NativeMysqlStore,
    scope: &Scope<'_>,
) -> Result<Option<PreparedSessionCommand>, StoreError> {
    let (Some(row), Some(account), Some(authority)) = (scope.row, scope.account, scope.authority)
    else {
        return Ok(None);
    };
    if !scope.current || row.account_id != account {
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
        use crate::selection_switch::source_selected_physical;
        if source_selected_physical(&snapshot, &authority.row)? != *before
            || (row != before && source_selected_physical(&snapshot, row)? != *before)
        {
            return Err(StoreError::RevisionConflict);
        }
        let Some(candidate) =
            plan_story_arrival(&snapshot, before, scope.runtime, scope.body, scope.now)?
        else {
            return Ok(None);
        };
        if candidate == *before {
            return Ok(Some(PreparedSessionCommand {
                snapshot: snapshot.clone(),
                character: before.clone(),
                packets: Vec::new(),
            }));
        }
        let changes = story_updates(&snapshot, before, &candidate, scope.now)?;
        crate::quest_shared_cube::save_event(
            store, &snapshot, before, &candidate, changes, scope.now,
        )
        .map(Some)
    })();
    match attempt {
        Err(StoreError::RevisionConflict | StoreError::Unavailable) => Ok(None),
        other => other,
    }
}

/// Actual first ordinary faction meeting uses an independent fresh owner
/// physical/fixed-material check. Generic callers cannot bypass it.
pub(crate) fn execute_mia(
    store: &NativeMysqlStore,
    scope: Scope<'_>,
    expected: Option<&NativeAccountSnapshot>,
    entry_pending: bool,
) -> Result<Option<PreparedSessionCommand>, StoreError> {
    use crate::mia_faction_prereq::{eligible, exact_meet, warm_location};
    let (Some(row), Some(account), Some(expected), Some(authority)) =
        (scope.row, scope.account, expected, scope.authority)
    else {
        return Ok(None);
    };
    if !scope.current
        || row.account_id != account
        || expected.account.id != account
        || !exact_meet(scope.body)
        || !warm_location(scope.runtime, entry_pending)
    {
        return Ok(None);
    }
    let attempt = (|| {
        let live = store.account_snapshot(account)?;
        let before = expected
            .characters
            .iter()
            .find(|r| r.id == row.id && r.account_id == account)
            .ok_or(StoreError::RevisionConflict)?;
        if !crate::manual_past_skip::same_physical_authority(expected, &live, before)
            || crate::selection_session::fixed_view_revision(&live, account)?
                != authority.fixed_revision
            || crate::selection_switch::source_selected_physical(&live, &authority.row)? != *before
            || (row != before
                && crate::selection_switch::source_selected_physical(&live, row)? != *before)
            || !eligible(before, scope.now, false)?
        {
            return Ok(None);
        }
        let pos = crate::town_movement::resume::Position {
            town: scope.runtime.town,
            area: scope.runtime.area,
            x: scope.runtime.x,
            y: scope.runtime.y,
            dir: scope.runtime.dir,
        };
        if !crate::town_movement::resume::TownResumeCatalog::pinned()?.allowed(before, pos)? {
            return Ok(None);
        }
        let logical = crate::selection_switch::source_selected_runtime(&live, before)?;
        match plan_npc_current(&logical, scope.runtime, scope.body, Some(&live))? {
            None => Ok(None),
            Some(None) => Ok(Some(PreparedSessionCommand {
                snapshot: live.clone(),
                character: before.clone(),
                packets: Vec::new(),
            })),
            Some(Some(next)) => {
                let Some(candidate) = crate::ordinary_kept_potion::unchanged_commit_projection(
                    &live, before, &next, scope.now,
                )?
                else {
                    return Ok(None);
                };
                store
                    .save_native_character_no_cera_delta_stage(&live, &candidate)
                    .map(Some)
            }
        }
    })();
    match attempt {
        Err(StoreError::RevisionConflict | StoreError::Unavailable | StoreError::InvalidRecord) => {
            Ok(None)
        }
        other => other,
    }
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

fn plan_report(
    snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    runtime: &RoomRuntime,
    body: &[u8],
    target: Target,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    use crate::selection_switch::commit_projection;
    let logical = before;
    let [x, y, width, height] = target.rect;
    if body.len() != 6
        || runtime.pending_story_walk.is_some()
        || (if target.rect == [0; 4] {
            !crate::campaign86::configured()?
                .is_some_and(|book| book.report_here(target.id, runtime, body))
        } else {
            body[4..] != [0, 0]
                || runtime.phase != "Town"
                || runtime.town != target.town
                || runtime.area != target.area
                || !(x..x + width).contains(&runtime.x)
                || !(y..y + height).contains(&runtime.y)
        })
        || !runtime.accepted_quests.contains(&target.id)
    {
        return Ok(None);
    }
    let catalog = NativeQuestCatalog::pinned()?;
    let state = logical.state()?;
    let completed = ids(&state, "completed_quests")?;
    if !accepted_ids(&state)?.contains(&target.id)
        || completed.contains(&target.id)
        || (target.region_quest != 0 && !completed.contains(&target.region_quest))
        || (target.prior != 0 && !completed.contains(&target.prior))
        || u16::from(logical.level) < target.level
        || !catalog.acceptance_character_eligible(logical, target.id)?
        || !catalog.requirements_state(target.id, &completed.into_iter().collect())
    {
        return Ok(None);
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
    if matches!(target.id, 3868 | 3869) {
        if !next["faction_question_answers"].is_null()
            && !next["faction_question_answers"].is_object()
        {
            return Ok(None);
        }
        let old = &mut next["faction_question_answers"][target.id.to_string()];
        if !old.is_null() && old.as_u64() != Some(u64::from(body[5])) {
            return Ok(None);
        }
        *old = json!(body[5]);
    }
    let mut candidate = before.clone();
    candidate.state_json = next.to_string();
    if matches!(target.id, 3868 | 3869)
        && NativeQuestProgressView::new(
            &candidate,
            catalog,
            NativeQuestProgressCatalog::pinned()?,
            now,
        )?
        .remaining(target.id)?
            != 0
    {
        return Ok(None);
    }
    let candidate = commit_projection(snapshot, before, &candidate, now)?;
    if candidate.state()? != next {
        return Ok(None);
    }
    let candidate = if let Some(parent) = catalog.parent_id(target.id) {
        crate::quest_complete::advance_story_step(snapshot, &candidate, parent, now)?
            .unwrap_or(candidate)
    } else {
        candidate
    };
    Ok(Some(candidate))
}
#[cfg(test)]
pub(crate) fn campaign_report(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    mut runtime: RoomRuntime,
    body: &[u8],
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let t = target(body).ok_or(StoreError::InvalidRecord)?;
    if t.rect != [0; 4] {
        runtime.town = t.town;
        runtime.area = t.area;
        runtime.x = t.rect[0];
        runtime.y = t.rect[1];
    }
    plan_report(snapshot, row, &runtime, body, t, now)
}

/// Exact direct arrival only after an ordinary C31 and actual town movement.
/// Unknown pending/retry states retain their existing closed behavior.
pub(crate) fn execute(
    store: &NativeMysqlStore,
    scope: Scope<'_>,
) -> Result<Option<PreparedSessionCommand>, StoreError> {
    if let Some(id) = npc_target(scope.body).or_else(|| parent_request(scope.body)) {
        if id == crate::mia_faction_prereq::QUEST {
            return Ok(None);
        }
        return execute_npc(store, &scope);
    }
    let (Some(row), Some(account), Some(authority)) = (scope.row, scope.account, scope.authority)
    else {
        return Ok(None);
    };
    let Some(target) = target(scope.body) else {
        return Ok(None);
    };
    let logical = &authority.row;
    if !scope.current || row.account_id != account {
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
        use crate::selection_switch::source_selected_physical;
        if source_selected_physical(&snapshot, logical)? != *before
            || (row != before && source_selected_physical(&snapshot, row)? != *before)
        {
            return Err(StoreError::RevisionConflict);
        }
        let Some(candidate) = plan_report(
            &snapshot,
            before,
            scope.runtime,
            scope.body,
            target,
            scope.now,
        )?
        else {
            return Ok(None);
        };
        let changes = story_updates(&snapshot, before, &candidate, scope.now)?;
        let mut saved =
            store.save_native_world_stage(&snapshot, &candidate, &snapshot.globals, true)?;
        saved.packets = changes;
        Ok(Some(saved))
    })();
    match attempt {
        Err(StoreError::RevisionConflict | StoreError::Unavailable) => Ok(None),
        other => other,
    }
}

pub(crate) fn ack(
    body: &[u8],
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<[u8; 7], StoreError> {
    let quest = target(body)
        .map(|t| t.id)
        .or_else(|| npc_target(body))
        .or_else(|| parent_request(body))
        .expect("scoped ordinary quest dialogue or arrival");
    let mut remaining = 0;
    // Preserve the existing direct arrival and plain meeting acknowledgments.
    // Material meetings report the source remaining count from authoritative
    // inventory (locked/expired instances do not count). They do not consume.
    if ids(&row.state()?, "completed_quests")?.contains(&quest) {
        return Ok(progress_ack(quest, 0));
    }
    if parent_request(body).is_some()
        || matches!(quest, 3173 | 3193 | 3269 | 3345)
        || crate::campaign86::configured()?
            .and_then(|b| b.nodes.get(&quest))
            .is_some_and(|n| n.kind == "[seek n meet npc]")
    {
        let logical = crate::inventory::runtime_row(snapshot, row, now)?;
        remaining = NativeQuestProgressView::new(
            &logical,
            NativeQuestCatalog::pinned()?,
            NativeQuestProgressCatalog::pinned()?,
            now,
        )?
        .remaining(quest)?;
    }
    Ok(progress_ack(quest, remaining))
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

#[cfg(test)]
mod npc_tests {
    use super::*;
    use std::collections::BTreeMap;

    fn character(id: u32) -> CharacterRecord {
        CharacterRecord {
            id: 7,
            account_id: "npc-test".to_owned(),
            slot: 0,
            name: "role".to_owned(),
            level: 100,
            job: 0,
            state_json: json!({
                "accepted_quests": [id],
                "completed_quests": [],
                "npc_quest_ready": {"123": true},
                "gold": 42,
                "unknown": {"preserve": [1, 2]}
            })
            .to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        }
    }
    fn meeting(id: u32, final_flag: u8) -> Vec<u8> {
        let mut body = vec![33, 0];
        body.extend((id as u16).to_le_bytes());
        body.extend([0, final_flag]);
        body
    }

    #[test]
    fn ordinary_collection_query_read_only_response_and_owner_scope() {
        use crate::store::AccountRecord;
        use sha2::{Digest, Sha256};

        let mut digest = Sha256::new();
        let mut cases = 0;
        let mut rejects = 0;
        for (level, quest, previous, item, required) in [
            (30, 3229, 3228, 10164820, 25),
            (31, 3233, 3232, 10164861, 30),
        ] {
            let body = meeting(quest, 0);
            assert_eq!(collection_progress_target(&body), Some(quest));
            assert!(!request(&body));
            assert_eq!(collection_progress_target(&body[..5]), None);
            assert_eq!(collection_progress_target(&meeting(quest, 1)), Some(quest));
            let runtime = RoomRuntime {
                phase: "Town".into(),
                accepted_quests: vec![quest],
                ..RoomRuntime::default()
            };
            let mut row = character(quest);
            row.level = level;
            row.job = 9;
            // The actual ordinary account record always starts with the
            // canonical empty shared-material pool. No shares are held.
            let globals = json!({"AccountFixedMaterials": {
                (row.account_id.clone()): {"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}
            }});
            for (first, second, locked, expected) in [
                (required - 1, 1, false, 0),
                (required - 1, 1, true, 1),
                (required, 1, true, 0),
            ] {
                row.state_json = json!({
                    "level": level, "grow_type": 0,
                    "accepted_quests": [quest], "completed_quests": [previous],
                    "inventory": [[177, item, first], [178, item, second]],
                    "inventory_locks": if locked { json!({"178": true}) } else { json!({}) }
                })
                .to_string();
                let snapshot = NativeAccountSnapshot {
                    revision: 1,
                    globals: globals.clone(),
                    account: AccountRecord {
                        id: row.account_id.clone(),
                        created: 1,
                        password_hash: None,
                        other: BTreeMap::new(),
                    },
                    characters: vec![row.clone()],
                };
                let response = |selected: &CharacterRecord, view: &RoomRuntime, owner| {
                    collection_progress_response(
                        &snapshot,
                        selected,
                        view,
                        owner,
                        quest,
                        1_800_000_000,
                    )
                    .unwrap()
                };
                let actual = response(&row, &runtime, true);
                assert_eq!(actual.as_slice(), &progress_ack(quest, expected));
                digest.update(actual);
                assert_eq!(
                    response(&row, &runtime, false),
                    collection_progress_rejected()
                );
                let mut not_town = runtime.clone();
                not_town.phase = "Dungeon".into();
                assert_eq!(
                    response(&row, &not_town, true),
                    collection_progress_rejected()
                );
                let mut stale = row.clone();
                stale.name = "stale".into();
                assert_eq!(
                    response(&stale, &runtime, true),
                    collection_progress_rejected()
                );
                assert_eq!(snapshot.characters, vec![row.clone()]);
                assert_eq!(snapshot.revision, 1);
                assert_eq!(snapshot.globals, globals);
                cases += 1;
            }
            // Actual original missing-accepted rejection, not a quest accept.
            let mut missing = runtime.clone();
            missing.accepted_quests.clear();
            let snapshot = NativeAccountSnapshot {
                revision: 1,
                globals: globals.clone(),
                account: AccountRecord {
                    id: row.account_id.clone(),
                    created: 1,
                    password_hash: None,
                    other: BTreeMap::new(),
                },
                characters: vec![row.clone()],
            };
            let mut not_accepted = row.clone();
            let mut state = not_accepted.state().unwrap();
            state["accepted_quests"] = json!([]);
            not_accepted.state_json = state.to_string();
            let mut absent_snapshot = snapshot.clone();
            absent_snapshot.characters = vec![not_accepted.clone()];
            let reject = collection_progress_response(
                &absent_snapshot,
                &not_accepted,
                &missing,
                true,
                quest,
                1_800_000_000,
            )
            .unwrap();
            assert_eq!(reject, collection_progress_rejected());
            digest.update(reject);
            assert_eq!(absent_snapshot.characters, vec![not_accepted]);
            rejects += 1;
        }
        assert_eq!((cases, rejects), (6, 2));
        println!(
            "NATIVE_ORDINARY_COLLECTION_TRIGGER_PROGRESS_PASS cases={cases} rejects={rejects} sha256={:x} read-only=true no-db=true no-drop=true",
            digest.finalize(),
        );
    }

    #[test]
    fn ordinary_known_collection_query_observed_batch_response() {
        use crate::store::AccountRecord;
        use sha2::{Digest, Sha256};

        // Detached observations of the exact previously source-verified
        // fixtures, not new assets or a current quest acceptance.
        type Observation = (i64, bool, bool, u32);
        let observations: [(u32, u16, u32, &[Observation]); 3] = [
            (
                3182,
                21,
                3181,
                &[
                    (30, true, false, 0),
                    (29, true, false, 1),
                    (30, false, false, 2),
                    (30, true, true, 2),
                    (0, false, false, 3),
                ],
            ),
            (
                3209,
                29,
                3208,
                &[
                    (100, false, false, 0),
                    (99, false, false, 1),
                    (200, false, false, 0),
                ],
            ),
            (3291, 41, 3290, &[(0, false, false, 0)]),
        ];
        let mut digest = Sha256::new();
        let mut cases = 0;
        let mut rejects = 0;
        let mut shared = 0;
        let mut multi = 0;
        let mut locked = 0;
        for (quest, level, previous, inputs) in observations {
            assert_eq!(collection_progress_target(&meeting(quest, 0)), Some(quest));
            assert!(!request(&meeting(quest, 0)));
            assert_eq!(collection_progress_target(&meeting(quest, 0)[..5]), None);
            let runtime = RoomRuntime {
                phase: "Town".into(),
                accepted_quests: vec![quest],
                ..RoomRuntime::default()
            };
            let mut row = character(quest);
            row.level = u8::try_from(level).unwrap();
            row.job = 9;
            let mut final_snapshot = None;
            for &(cube, token, token_locked, expected) in inputs {
                // Shared rows are absent from the physical character; the
                // historical canonical same-owner pool is observed read-only.
                let inventory: Vec<Value> = if quest == 3291 {
                    (0..6).map(|i| json!([177 + i, 10165048 + i, 1])).collect()
                } else if token {
                    vec![json!([177, 10165043, 1])]
                } else {
                    vec![]
                };
                row.state_json = json!({
                    "level": level, "grow_type": 0,
                    "accepted_quests": [quest], "completed_quests": [previous],
                    "inventory": inventory,
                    "inventory_locks": if token_locked { json!({"177": true}) } else { json!({}) },
                })
                .to_string();
                let counts = if quest == 3291 {
                    [0_i64; 12]
                } else {
                    [7, 0, 0, 0, cube, 0, 3, 0, 0, 0, 0, 0]
                };
                let globals = json!({"AccountFixedMaterials":{
                    (row.account_id.clone()): {"Version":1,
                        "Revision": if quest == 3291 {0} else {1}, "Counts": counts}
                }});
                let snapshot = NativeAccountSnapshot {
                    revision: 1,
                    globals: globals.clone(),
                    account: AccountRecord {
                        id: row.account_id.clone(),
                        created: 1,
                        password_hash: None,
                        other: BTreeMap::new(),
                    },
                    characters: vec![row.clone()],
                };
                let selected =
                    crate::selection_switch::source_selected_runtime(&snapshot, &row).unwrap();
                assert_eq!(
                    crate::selection_switch::source_selected_physical(&snapshot, &selected)
                        .unwrap(),
                    row
                );
                let selected_before = selected.clone();
                let response = |selected: &CharacterRecord, view: &RoomRuntime, owner| {
                    collection_progress_response(
                        &snapshot,
                        selected,
                        view,
                        owner,
                        quest,
                        1_800_000_000,
                    )
                    .unwrap()
                };
                let actual = response(&selected, &runtime, true);
                assert_eq!(actual.as_slice(), &progress_ack(quest, expected));
                digest.update(actual);
                assert_eq!(
                    response(&selected, &runtime, false),
                    collection_progress_rejected()
                );
                let mut not_town = runtime.clone();
                not_town.phase = "Dungeon".into();
                assert_eq!(
                    response(&selected, &not_town, true),
                    collection_progress_rejected()
                );
                let mut stale = selected.clone();
                stale.name = "stale".into();
                assert_eq!(
                    response(&stale, &runtime, true),
                    collection_progress_rejected()
                );
                let mut foreign = selected.clone();
                foreign.account_id = "foreign".into();
                assert_eq!(
                    response(&foreign, &runtime, true),
                    collection_progress_rejected()
                );
                assert_eq!(selected, selected_before);
                assert_eq!(snapshot.characters, vec![row.clone()]);
                assert_eq!(snapshot.revision, 1);
                assert_eq!(snapshot.globals, globals);
                cases += 1;
                shared += usize::from(quest != 3291);
                multi += usize::from(quest == 3291);
                locked += usize::from(token_locked);
                final_snapshot = Some(snapshot);
            }
            let mut snapshot = final_snapshot.unwrap();
            let mut absent = row.clone();
            let mut state = absent.state().unwrap();
            state["accepted_quests"] = json!([]);
            absent.state_json = state.to_string();
            snapshot.characters = vec![absent.clone()];
            let selected =
                crate::selection_switch::source_selected_runtime(&snapshot, &absent).unwrap();
            let mut inactive = runtime.clone();
            inactive.accepted_quests.clear();
            let globals = snapshot.globals.clone();
            let reject = collection_progress_response(
                &snapshot,
                &selected,
                &inactive,
                true,
                quest,
                1_800_000_000,
            )
            .unwrap();
            assert_eq!(reject, collection_progress_rejected());
            digest.update(reject);
            // An in-memory accepted observation alone is not sufficient.
            assert_eq!(
                collection_progress_response(
                    &snapshot,
                    &selected,
                    &runtime,
                    true,
                    quest,
                    1_800_000_000
                )
                .unwrap(),
                collection_progress_rejected()
            );
            assert_eq!(snapshot.characters, vec![absent]);
            assert_eq!(snapshot.globals, globals);
            assert_eq!(snapshot.revision, 1);
            rejects += 1;
        }
        assert_eq!((cases, rejects, shared, multi, locked), (9, 3, 8, 1, 1));
        println!(
            "NATIVE_ORDINARY_KNOWN_COLLECTION_TRIGGER_BATCH_PASS cases={cases} rejects={rejects} quests=3 shared={shared} multi={multi} locked={locked} sha256={:x} read-only=true no-db=true no-grant=true",
            digest.finalize()
        );
    }

    #[test]
    fn ordinary_3270_source_collection_read_only_existing_pool_and_scope() {
        use crate::store::AccountRecord;

        // Detached read-only fixture values, not an observed real role or
        // a grant, acceptance, quest completion, or lifecycle receipt.
        let quest = 3270;
        assert_eq!(
            dof100_domain::native_collection_quests::definition(3270)
                .unwrap()
                .requirements,
            &[(3037, 20)]
        );
        let runtime = RoomRuntime {
            phase: "Town".into(),
            accepted_quests: vec![quest],
            ..RoomRuntime::default()
        };
        let mut row = character(quest);
        row.level = 38;
        row.job = 9;
        row.state_json = json!({
            "level":38,"grow_type":0,"accepted_quests":[3270],
            "completed_quests":[3269],"inventory":[]
        })
        .to_string();
        let now = 1_750_000_000;
        for (amount, remaining) in [(19, 1), (20, 0), (21, 0)] {
            let globals = json!({"AccountFixedMaterials":{
                (row.account_id.clone()): {"Version":1,"Revision":1,
                    "Counts":[0,0,0,0,amount,0,0,0,0,0,0,0]}
            }});
            let snapshot = NativeAccountSnapshot {
                revision: 1,
                globals: globals.clone(),
                account: AccountRecord {
                    id: row.account_id.clone(),
                    created: 1,
                    password_hash: None,
                    other: BTreeMap::new(),
                },
                characters: vec![row.clone()],
            };
            let selected =
                crate::selection_switch::source_selected_runtime(&snapshot, &row).unwrap();
            let selected_before = selected.clone();
            assert_eq!(
                collection_progress_response(&snapshot, &selected, &runtime, true, quest, now)
                    .unwrap(),
                progress_ack(quest, remaining).to_vec()
            );
            assert_eq!(
                collection_progress_response(&snapshot, &selected, &runtime, false, quest, now)
                    .unwrap(),
                collection_progress_rejected()
            );
            assert_eq!(
                collection_progress_response(&snapshot, &selected, &runtime, true, 3271, now)
                    .unwrap(),
                collection_progress_rejected()
            );
            let no_current_task = RoomRuntime {
                accepted_quests: vec![],
                phase: "Town".into(),
                ..RoomRuntime::default()
            };
            assert_eq!(
                collection_progress_response(
                    &snapshot,
                    &selected,
                    &no_current_task,
                    true,
                    quest,
                    now
                )
                .unwrap(),
                collection_progress_rejected()
            );
            for (level, accepted, done) in [
                (37, json!([3270]), json!([3269])),
                (38, json!([3270]), json!([])),
                (38, json!([]), json!([3269])),
                (38, json!([3270]), json!([3269, 3270])),
            ] {
                let mut outside = snapshot.clone();
                let mut physical = row.clone();
                physical.level = level;
                let mut state = physical.state().unwrap();
                state["level"] = json!(level);
                state["accepted_quests"] = accepted;
                state["completed_quests"] = done;
                physical.state_json = state.to_string();
                outside.characters[0] = physical.clone();
                let selected =
                    crate::selection_switch::source_selected_runtime(&outside, &physical).unwrap();
                assert_eq!(
                    collection_progress_response(&outside, &selected, &runtime, true, quest, now)
                        .unwrap(),
                    collection_progress_rejected()
                );
            }
            let reader_rejects = |result: Result<Vec<u8>, StoreError>| match result {
                Ok(value) => value == collection_progress_rejected(),
                Err(StoreError::InvalidRecord | StoreError::RevisionConflict) => true,
                Err(_) => false,
            };
            for blocked_value in [
                json!({(row.account_id.clone()):true}),
                json!({(row.account_id.clone()):null}),
                json!("malformed"),
            ] {
                let mut blocked = snapshot.clone();
                blocked.globals["AccountFixedMaterialBlocks"] = blocked_value;
                // A legitimate selected view of the blocked record, if
                // available, still cannot render a contradictory pool.
                if let Ok(blocked_selected) =
                    crate::selection_switch::source_selected_runtime(&blocked, &row)
                {
                    assert!(reader_rejects(collection_progress_response(
                        &blocked,
                        &blocked_selected,
                        &runtime,
                        true,
                        quest,
                        now
                    )));
                }
                assert!(reader_rejects(collection_progress_response(
                    &blocked, &selected, &runtime, true, quest, now
                )));
            }
            let mut malformed = snapshot.clone();
            malformed.globals["AccountFixedMaterials"][&row.account_id]["Counts"][4] =
                json!("unknown");
            assert!(crate::inventory::runtime_row(&malformed, &row, now).is_err());
            assert!(reader_rejects(collection_progress_response(
                &malformed, &selected, &runtime, true, quest, now
            )));
            // 3037 is in the existing fixed account pool. Locked physical
            // fixed-cell metadata is invalid, not a second source balance.
            let mut locked = snapshot.clone();
            let mut state = row.state().unwrap();
            state["inventory_locks"] = json!({"367":true});
            locked.characters[0].state_json = state.to_string();
            assert!(crate::inventory::runtime_row(&locked, &locked.characters[0], now).is_err());
            assert!(reader_rejects(collection_progress_response(
                &locked, &selected, &runtime, true, quest, now
            )));
            assert_eq!(snapshot.characters, vec![row.clone()]);
            assert_eq!(snapshot.globals, globals);
            assert_eq!(snapshot.revision, 1);
            assert_eq!(selected, selected_before);
        }
    }

    #[test]
    fn ordinary_3284_3293_source_collections_read_only_physical_bag_and_scope() {
        use crate::store::AccountRecord;

        // Detached source-defined current-view examples only. No actual
        // acceptance, task progression, acquisition, or completion.
        for (quest, level, prior, item, goal) in [
            (3284u32, 40u8, 3283u32, 10164781u32, 30u32),
            (3293, 41, 3292, 10164819, 1),
        ] {
            assert_eq!(
                dof100_domain::native_collection_quests::definition(quest as u16)
                    .unwrap()
                    .requirements,
                &[(item, goal)]
            );
            let runtime = RoomRuntime {
                phase: "Town".into(),
                accepted_quests: vec![quest],
                ..RoomRuntime::default()
            };
            let mut row = character(quest);
            row.level = level;
            row.job = 9;
            let now = 1_750_000_000;
            let rejected = |result: Result<Vec<u8>, StoreError>| match result {
                Ok(value) => value == collection_progress_rejected(),
                Err(StoreError::InvalidRecord | StoreError::RevisionConflict) => true,
                Err(_) => false,
            };
            for (amount, locked, remaining) in [
                (goal - 1, false, 1),
                (goal, false, 0),
                (goal + 1, false, 0),
                (goal + 1, true, 1),
            ] {
                let bag = if amount == 0 {
                    json!([])
                } else {
                    json!([[177, item, amount]])
                };
                row.state_json = json!({
                    "level":level,"grow_type":0,
                    "accepted_quests":[quest],"completed_quests":[prior],
                    "inventory":bag,
                    "inventory_locks": if locked {json!({"177":true})} else {json!({})}
                })
                .to_string();
                let globals = json!({"AccountFixedMaterials":{
                    (row.account_id.clone()): {"Version":1,"Revision":0,
                        "Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}
                }});
                let snapshot = NativeAccountSnapshot {
                    revision: 1,
                    globals: globals.clone(),
                    account: AccountRecord {
                        id: row.account_id.clone(),
                        created: 1,
                        password_hash: None,
                        other: BTreeMap::new(),
                    },
                    characters: vec![row.clone()],
                };
                let selected =
                    crate::selection_switch::source_selected_runtime(&snapshot, &row).unwrap();
                let selected_before = selected.clone();
                assert_eq!(
                    collection_progress_response(&snapshot, &selected, &runtime, true, quest, now)
                        .unwrap(),
                    progress_ack(quest, remaining).to_vec()
                );
                assert!(rejected(collection_progress_response(
                    &snapshot, &selected, &runtime, false, quest, now
                )));
                assert!(rejected(collection_progress_response(
                    &snapshot, &selected, &runtime, true, 3297, now
                )));
                let no_current_task = RoomRuntime {
                    phase: "Town".into(),
                    accepted_quests: vec![],
                    ..RoomRuntime::default()
                };
                assert!(rejected(collection_progress_response(
                    &snapshot,
                    &selected,
                    &no_current_task,
                    true,
                    quest,
                    now
                )));
                for (bad_level, accepted, completed) in [
                    (level - 1, json!([quest]), json!([prior])),
                    (level, json!([quest]), json!([])),
                    (level, json!([]), json!([prior])),
                    (level, json!([quest]), json!([prior, quest])),
                ] {
                    let mut outside = snapshot.clone();
                    let mut physical = row.clone();
                    physical.level = bad_level;
                    let mut state = physical.state().unwrap();
                    state["level"] = json!(bad_level);
                    state["accepted_quests"] = accepted;
                    state["completed_quests"] = completed;
                    physical.state_json = state.to_string();
                    outside.characters[0] = physical.clone();
                    let observed =
                        crate::selection_switch::source_selected_runtime(&outside, &physical)
                            .unwrap();
                    assert!(rejected(collection_progress_response(
                        &outside, &observed, &runtime, true, quest, now
                    )));
                }
                for invalid_bag in [
                    json!([[177, item, "unknown"]]),
                    json!([[177, item, 1], [177, item, 2]]),
                    json!([[177, item, -1]]),
                ] {
                    let mut malformed = snapshot.clone();
                    let mut physical = row.clone();
                    let mut state = physical.state().unwrap();
                    state["inventory"] = invalid_bag;
                    physical.state_json = state.to_string();
                    malformed.characters[0] = physical.clone();
                    assert!(rejected(collection_progress_response(
                        &malformed, &selected, &runtime, true, quest, now
                    )));
                    if let Ok(observed) =
                        crate::selection_switch::source_selected_runtime(&malformed, &physical)
                    {
                        assert!(rejected(collection_progress_response(
                            &malformed, &observed, &runtime, true, quest, now
                        )));
                    }
                }
                let mut malformed_lock = snapshot.clone();
                let mut physical = row.clone();
                let mut state = physical.state().unwrap();
                state["inventory_locks"] = json!("unknown");
                physical.state_json = state.to_string();
                malformed_lock.characters[0] = physical.clone();
                assert!(rejected(collection_progress_response(
                    &malformed_lock,
                    &selected,
                    &runtime,
                    true,
                    quest,
                    now
                )));
                if let Ok(observed) =
                    crate::selection_switch::source_selected_runtime(&malformed_lock, &physical)
                {
                    assert!(rejected(collection_progress_response(
                        &malformed_lock,
                        &observed,
                        &runtime,
                        true,
                        quest,
                        now
                    )));
                }
                let mut blocked = snapshot.clone();
                blocked.globals["AccountFixedMaterialBlocks"] =
                    json!({(row.account_id.clone()):true});
                if let Ok(observed) =
                    crate::selection_switch::source_selected_runtime(&blocked, &row)
                {
                    assert!(rejected(collection_progress_response(
                        &blocked, &observed, &runtime, true, quest, now
                    )));
                }
                assert!(rejected(collection_progress_response(
                    &blocked, &selected, &runtime, true, quest, now
                )));
                assert_eq!(snapshot.characters, vec![row.clone()]);
                assert_eq!(snapshot.globals, globals);
                assert_eq!(snapshot.revision, 1);
                assert_eq!(selected, selected_before);
            }
        }
    }

    #[test]
    fn ordinary_hunt_query_nonready_three_lane_response() {
        use crate::store::AccountRecord;
        use sha2::{Digest, Sha256};

        let quest = 3203;
        let body = meeting(quest, 0);
        assert_eq!(collection_progress_target(&body), Some(quest));
        assert!(!request(&body));
        assert_eq!(collection_progress_target(&body[..5]), None);
        assert_eq!(collection_progress_target(&meeting(quest, 1)), Some(quest));
        let runtime = RoomRuntime {
            phase: "Town".into(),
            accepted_quests: vec![quest],
            ..RoomRuntime::default()
        };
        let mut row = character(quest);
        row.level = 27;
        row.job = 9;
        // Actual ordinary account default, with no shared material holdings.
        let globals = json!({"AccountFixedMaterials": {
            (row.account_id.clone()): {"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}
        }});
        let mut digest = Sha256::new();
        let mut cases = 0;
        let mut rejects = 0;

        for partial in [false, true] {
            // Original detached zero/partial saved observations from the
            // fixed source; no kill, clear, ready or reward is produced.
            let mut state = json!({
                "level": 27, "grow_type": 0,
                "accepted_quests": [quest], "completed_quests": [3202],
            });
            if partial {
                state["epic_hunt_counts"] = json!({"3203": [3,5,6]});
            }
            row.state_json = state.to_string();
            let snapshot = NativeAccountSnapshot {
                revision: 1,
                globals: globals.clone(),
                account: AccountRecord {
                    id: row.account_id.clone(),
                    created: 1,
                    password_hash: None,
                    other: BTreeMap::new(),
                },
                characters: vec![row.clone()],
            };
            let response = |selected: &CharacterRecord, view: &RoomRuntime, owner| {
                collection_progress_response(&snapshot, selected, view, owner, quest, 1_800_000_000)
                    .unwrap()
            };
            let remaining = if partial {
                1 | (1 << 9) | (1 << 18)
            } else {
                4 | (6 << 9) | (7 << 18)
            };
            let actual = response(&row, &runtime, true);
            assert_ne!(remaining, 0);
            assert_eq!(actual.as_slice(), &progress_ack(quest, remaining));
            digest.update(actual);
            assert_eq!(
                response(&row, &runtime, false),
                collection_progress_rejected()
            );
            let mut not_town = runtime.clone();
            not_town.phase = "Dungeon".into();
            assert_eq!(
                response(&row, &not_town, true),
                collection_progress_rejected()
            );
            let mut stale = row.clone();
            stale.name = "stale".into();
            assert_eq!(
                response(&stale, &runtime, true),
                collection_progress_rejected()
            );
            assert_eq!(snapshot.characters, vec![row.clone()]);
            assert_eq!(snapshot.revision, 1);
            assert_eq!(snapshot.globals, globals);
            cases += 1;
        }
        let mut absent = row.clone();
        let mut state = absent.state().unwrap();
        state["accepted_quests"] = json!([]);
        absent.state_json = state.to_string();
        let snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: globals.clone(),
            account: AccountRecord {
                id: absent.account_id.clone(),
                created: 1,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![absent.clone()],
        };
        let mut inactive = runtime.clone();
        inactive.accepted_quests.clear();
        let reject =
            collection_progress_response(&snapshot, &absent, &inactive, true, quest, 1_800_000_000)
                .unwrap();
        assert_eq!(reject, collection_progress_rejected());
        digest.update(reject);
        assert_eq!(snapshot.characters, vec![absent]);
        rejects += 1;
        assert_eq!((cases, rejects), (2, 1));
        println!(
            "NATIVE_ORDINARY_HUNT_TRIGGER_PROGRESS_PASS cases={cases} rejects={rejects} lanes=3 sha256={:x} read-only=true no-db=true no-kill=true",
            digest.finalize()
        );
    }

    #[test]
    fn every_plain_meeting_records_only_its_flag_and_retries_without_mutation() {
        for id in [
            3159, 3181, 3221, 3222, 3330, 3161, 3165, 3167, 3176, 3166, 3184, 3186, 3289, 3329,
            3172, 3180, 3195, 3174, 3175, 3219, 3220, 3253, 3288, 3192, 3217, 3225, 3252, 3279,
            3280, 3194, 3196, 3207, 3208, 3216, 3226, 3234, 3235, 3251, 3254, 3227, 3231, 3250,
            3268, 3255, 3267, 3277, 3266, 3276, 3282, 3290, 3294, 3298, 3324, 3328, 3331, 3173,
            3193, 3269, 3345,
        ] {
            let row = character(id);
            let body = meeting(id, 0);
            assert!(request(&body));
            for &(town, area) in npc_locations(id).unwrap() {
                let runtime = RoomRuntime {
                    phase: "Town".to_owned(),
                    town,
                    area,
                    accepted_quests: vec![id],
                    ..RoomRuntime::default()
                };
                let saved = plan_npc(&row, &runtime, &body).unwrap().unwrap().unwrap();
                let mut expected = row.state().unwrap();
                expected["npc_quest_ready"][id.to_string()] = json!(true);
                assert_eq!(saved.state().unwrap(), expected);
                assert!(
                    plan_npc(&saved, &runtime, &body)
                        .unwrap()
                        .unwrap()
                        .is_none()
                );
                let mut wrong_location = runtime.clone();
                wrong_location.town = 999;
                assert!(plan_npc(&row, &wrong_location, &body).unwrap().is_none());
                assert!(plan_npc(&row, &runtime, &meeting(id, 1)).unwrap().is_none());
                let mut wrong_phase = runtime.clone();
                wrong_phase.phase = "Dungeon".to_owned();
                assert!(plan_npc(&row, &wrong_phase, &body).unwrap().is_none());
                let mut not_active = runtime.clone();
                not_active.accepted_quests.clear();
                assert!(plan_npc(&row, &not_active, &body).unwrap().is_none());
                let mut completed = row.clone();
                let mut state = row.state().unwrap();
                state["completed_quests"] = json!([id]);
                completed.state_json = state.to_string();
                assert!(plan_npc(&completed, &runtime, &body).unwrap().is_none());
            }
        }
    }

    #[test]
    fn ordinary_side_dialogue_10100_uses_original_location_and_readiness_only() {
        // Detached task-rule observations. The actual dispatcher still
        // requires current selected ownership and the original physical save.
        let id = 10100;
        let mut row = character(id);
        row.level = 17;
        let body = meeting(id, 0);
        let runtime = RoomRuntime {
            phase: "Town".into(),
            town: 39,
            area: 0,
            accepted_quests: vec![id],
            ..RoomRuntime::default()
        };
        let original = row.state().unwrap();
        assert!(request(&body));

        let saved = plan_npc(&row, &runtime, &body).unwrap().unwrap().unwrap();
        let mut expected = original.clone();
        expected["npc_quest_ready"]["10100"] = json!(true);
        assert_eq!(saved.state().unwrap(), expected);
        assert!(
            plan_npc(&saved, &runtime, &body)
                .unwrap()
                .unwrap()
                .is_none()
        );
        assert_eq!(row.state().unwrap(), original);

        let mut invalid_runtime = runtime.clone();
        invalid_runtime.area = 1;
        assert!(plan_npc(&row, &invalid_runtime, &body).unwrap().is_none());
        invalid_runtime = runtime.clone();
        invalid_runtime.town = 40;
        assert!(plan_npc(&row, &invalid_runtime, &body).unwrap().is_none());
        invalid_runtime = runtime.clone();
        invalid_runtime.phase = "Dungeon".into();
        assert!(plan_npc(&row, &invalid_runtime, &body).unwrap().is_none());
        invalid_runtime = runtime.clone();
        invalid_runtime.accepted_quests.clear();
        assert!(plan_npc(&row, &invalid_runtime, &body).unwrap().is_none());
        assert!(plan_npc(&row, &runtime, &meeting(id, 1)).unwrap().is_none());

        let mut under_level = row.clone();
        under_level.level = 16;
        // Original CharacterEligible and NpcQuests.Eligible do not apply
        // the offer Minimum. An already accepted ordinary task stays usable.
        assert!(plan_npc(&under_level, &runtime, &body).unwrap().is_some());
        let mut stale = row.clone();
        let mut state = original.clone();
        state["accepted_quests"] = json!([]);
        stale.state_json = state.to_string();
        assert!(plan_npc(&stale, &runtime, &body).unwrap().is_none());
        let mut completed = row.clone();
        state = original.clone();
        state["completed_quests"] = json!([id]);
        completed.state_json = state.to_string();
        assert!(plan_npc(&completed, &runtime, &body).unwrap().is_none());
        assert_eq!(row.state().unwrap(), original);
    }

    #[test]
    fn ordinary_gunner_side_meetings_use_original_job_and_npc58_location() {
        for (quest, job, other_job) in [(3568, 2, 5), (3569, 5, 2)] {
            let mut row = character(quest);
            row.level = 63;
            row.job = job;
            let runtime = RoomRuntime {
                phase: "Town".into(),
                town: 6,
                area: 0,
                accepted_quests: vec![quest],
                ..RoomRuntime::default()
            };
            let body = meeting(quest, 0);
            assert!(request(&body));
            let original = row.state().unwrap();
            let saved = plan_npc(&row, &runtime, &body).unwrap().unwrap().unwrap();
            let mut expected = original.clone();
            expected["npc_quest_ready"][quest.to_string()] = json!(true);
            assert_eq!(saved.state().unwrap(), expected);
            assert!(
                plan_npc(&saved, &runtime, &body)
                    .unwrap()
                    .unwrap()
                    .is_none()
            );
            assert_eq!(row.state().unwrap(), original);

            let mut wrong_job = row.clone();
            wrong_job.job = other_job;
            assert!(plan_npc(&wrong_job, &runtime, &body).unwrap().is_none());
            wrong_job.job = 0;
            assert!(plan_npc(&wrong_job, &runtime, &body).unwrap().is_none());

            let mut wrong = runtime.clone();
            wrong.area = 3;
            assert!(plan_npc(&row, &wrong, &body).unwrap().is_none());
            wrong = runtime.clone();
            wrong.town = 40;
            assert!(plan_npc(&row, &wrong, &body).unwrap().is_none());
            wrong = runtime.clone();
            wrong.phase = "Dungeon".into();
            assert!(plan_npc(&row, &wrong, &body).unwrap().is_none());
            wrong = runtime.clone();
            wrong.accepted_quests.clear();
            assert!(plan_npc(&row, &wrong, &body).unwrap().is_none());
            assert!(
                plan_npc(&row, &runtime, &meeting(quest, 1))
                    .unwrap()
                    .is_none()
            );

            let mut stale = row.clone();
            let mut state = original.clone();
            state["accepted_quests"] = json!([]);
            stale.state_json = state.to_string();
            assert!(plan_npc(&stale, &runtime, &body).unwrap().is_none());
            state = original.clone();
            state["completed_quests"] = json!([quest]);
            stale.state_json = state.to_string();
            assert!(plan_npc(&stale, &runtime, &body).unwrap().is_none());

            // Source minimum applies to the initial offer, not a retained
            // accepted normal task. No new offer is created by this read.
            let mut prior = row.clone();
            prior.level = 62;
            assert!(plan_npc(&prior, &runtime, &body).unwrap().is_some());
        }
    }

    #[test]
    fn ordinary_mage_and_knight_meetings_keep_original_class_branch_and_locations() {
        for (quest, level, job, branch) in
            [(4849, 89, 3, 0), (12746, 86, 12, 1), (12791, 86, 12, 2)]
        {
            let mut row = character(quest);
            row.level = level;
            row.job = job;
            let mut initial = row.state().unwrap();
            initial["grow_type"] = json!(branch);
            row.state_json = initial.to_string();
            let body = meeting(quest, 0);
            assert!(request(&body));
            for &(town, area) in npc_locations(quest).unwrap() {
                let runtime = RoomRuntime {
                    phase: "Town".into(),
                    town,
                    area,
                    accepted_quests: vec![quest],
                    ..RoomRuntime::default()
                };
                let saved = plan_npc(&row, &runtime, &body).unwrap().unwrap().unwrap();
                let mut expected = initial.clone();
                expected["npc_quest_ready"][quest.to_string()] = json!(true);
                assert_eq!(saved.state().unwrap(), expected);
                assert!(
                    plan_npc(&saved, &runtime, &body)
                        .unwrap()
                        .unwrap()
                        .is_none()
                );
                assert_eq!(row.state().unwrap(), initial);

                let mut incorrect = row.clone();
                incorrect.job = if job == 3 { 4 } else { 3 };
                assert!(plan_npc(&incorrect, &runtime, &body).unwrap().is_none());
                if job == 12 {
                    incorrect = row.clone();
                    let mut state = initial.clone();
                    state["grow_type"] = json!(if branch == 1 { 2 } else { 1 });
                    incorrect.state_json = state.to_string();
                    assert!(plan_npc(&incorrect, &runtime, &body).unwrap().is_none());
                }
                let mut wrong = runtime.clone();
                wrong.area = 9;
                assert!(plan_npc(&row, &wrong, &body).unwrap().is_none());
                wrong = runtime.clone();
                wrong.town = 6;
                assert!(plan_npc(&row, &wrong, &body).unwrap().is_none());
                wrong = runtime.clone();
                wrong.phase = "Dungeon".into();
                assert!(plan_npc(&row, &wrong, &body).unwrap().is_none());
                wrong = runtime.clone();
                wrong.accepted_quests.clear();
                assert!(plan_npc(&row, &wrong, &body).unwrap().is_none());
                assert!(
                    plan_npc(&row, &runtime, &meeting(quest, 1))
                        .unwrap()
                        .is_none()
                );
                let mut stale = row.clone();
                let mut state = initial.clone();
                state["accepted_quests"] = json!([]);
                stale.state_json = state.to_string();
                assert!(plan_npc(&stale, &runtime, &body).unwrap().is_none());
                state = initial.clone();
                state["completed_quests"] = json!([quest]);
                stale.state_json = state.to_string();
                assert!(plan_npc(&stale, &runtime, &body).unwrap().is_none());

                // Original minimum level is required for a new offer, but
                // not imposed again on an already accepted ordinary task.
                let mut retained = row.clone();
                retained.level -= 1;
                assert!(plan_npc(&retained, &runtime, &body).unwrap().is_some());
            }
        }
    }

    #[test]
    fn unknown_and_unimplemented_cost_or_event_meetings_stay_outside_scope() {
        // The optional directory recognises the 3609 NPC, but a detached
        // subtask must never become ready without its active parent.
        if crate::campaign86::configured().unwrap().is_some() {
            let body = meeting(3609, 0);
            assert!(request(&body));
            let room = RoomRuntime {
                phase: "Town".into(),
                town: 42,
                area: 2,
                accepted_quests: vec![3609],
                ..Default::default()
            };
            let mut row = character(3609);
            row.level = 35;
            assert!(plan_npc(&row, &room, &body).unwrap().is_none());
        } else {
            assert!(!request(&meeting(3609, 0)));
        }
        for id in [0, 3182, 3209, 3270, 3346, 6420, 8925, 30000] {
            assert!(!request(&meeting(id, 0)));
        }
    }

    #[test]
    #[ignore = "isolated MySQL transaction and retry; Actions only"]
    fn durable_plain_meeting_rejects_wrong_owner_and_old_revision() {
        use crate::store::{AccountRecord, NativeMysqlConfig};
        use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
        let database = std::env::var("RUST_NPC_MEET_DATABASE").unwrap();
        assert!(database.starts_with("dnf100_npc_meet_"));
        let password = std::env::var("RUST_NPC_MEET_PASSWORD").unwrap();
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database.clone()))
                .user(Some("cn100_audit"))
                .pass(Some(password.clone())),
        )
        .unwrap();
        let store = NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                "cn100_audit",
                password,
            )
            .unwrap(),
        )
        .unwrap();
        let row = character(3159);
        let account = AccountRecord {
            id: row.account_id.clone(),
            created: 1798300000,
            password_hash: None,
            other: BTreeMap::new(),
        };
        sql.exec_drop(
            "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:row)",
            params! {"id"=>&account.id,"row"=>serde_json::to_string(&account).unwrap()},
        )
        .unwrap();
        sql.exec_drop(
            "INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,0,:row)",
            params! {"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"row"=>serde_json::to_string(&row).unwrap()},
        )
        .unwrap();
        let before = store.account_snapshot(&account.id).unwrap();
        let authority = RequestedRoster::from_physical(&before, &row).unwrap();
        let runtime = RoomRuntime {
            phase: "Town".to_owned(),
            town: 39,
            area: 4,
            accepted_quests: vec![3159],
            ..RoomRuntime::default()
        };
        let body = meeting(3159, 0);
        let run = |row: &CharacterRecord, view: &RequestedRoster, current: bool| {
            execute(
                &store,
                Scope {
                    row: Some(row),
                    account: Some(&account.id),
                    current,
                    authority: Some(view),
                    runtime: &runtime,
                    body: &body,
                    now: 1798300000,
                },
            )
            .unwrap()
        };
        assert!(run(&row, &authority, false).is_none());
        assert_eq!(store.world_revision().unwrap(), before.revision);
        sql.query_drop("CREATE TRIGGER npc_meet_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='npc-test-only'").unwrap();
        assert!(run(&row, &authority, true).is_none());
        sql.query_drop("DROP TRIGGER npc_meet_fault").unwrap();
        let fault = store.account_snapshot(&account.id).unwrap();
        assert_eq!(fault.revision, before.revision);
        assert_eq!(fault.characters, before.characters);
        assert_eq!(fault.globals, before.globals);

        let saved = run(&row, &authority, true).unwrap();
        let after = store.account_snapshot(&account.id).unwrap();
        assert_eq!(after.revision, before.revision + 1);
        assert_eq!(after.characters, vec![saved.character.clone()]);
        let mut want = row.state().unwrap();
        want["npc_quest_ready"]["3159"] = json!(true);
        assert_eq!(saved.character.state().unwrap(), want);
        assert!(run(&row, &authority, true).is_none());
        assert_eq!(store.world_revision().unwrap(), after.revision);

        let fresh = RequestedRoster::from_physical(&after, &saved.character).unwrap();
        assert!(run(&saved.character, &fresh, true).is_some());
        let retried = store.account_snapshot(&account.id).unwrap();
        assert_eq!(retried.revision, after.revision);
        assert_eq!(retried.characters, after.characters);
        assert_eq!(retried.globals, after.globals);
        println!("NPC_MEETING_SQL_PASS good=1 rejected=2 save_fault=1 retry=1");
    }
}

#[cfg(test)]
mod early_4873_negative {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn early_dialogue_requires_actual_prior_task_record() {
        // Detached invalid query state, never stored and never given completion.
        let row = CharacterRecord {
            id: 1,
            account_id: "synthetic".into(),
            slot: 0,
            favorite_slot: 0,
            name: "Local".into(),
            level: 1,
            job: 9,
            state_json: json!({
                "level": 1,
                "grow_type": 0,
                "accepted_quests": [],
                "completed_quests": []
            })
            .to_string(),
            other: BTreeMap::new(),
        };
        let mut body = vec![33, 0];
        body.extend(4873u16.to_le_bytes());
        body.extend([0, 0]);
        assert!(request(&body), "ordinary first meeting route only");
        let mut runtime = RoomRuntime {
            phase: "Town".into(),
            town: 38,
            area: 0,
            ..RoomRuntime::default()
        };
        let unchanged = row.state_json.clone();
        assert!(plan_npc(&row, &runtime, &body).unwrap().is_none());
        // A stale accepted request without the actual predecessor must
        // still fail, even when both detached views contain its ID.
        let mut stale = row.clone();
        let mut state = stale.state().unwrap();
        state["accepted_quests"] = json!([4873]);
        stale.state_json = state.to_string();
        runtime.accepted_quests = vec![4873];
        let stale_before = stale.state_json.clone();
        assert!(plan_npc(&stale, &runtime, &body).unwrap().is_none());
        runtime.area = 1;
        assert!(plan_npc(&stale, &runtime, &body).unwrap().is_none());
        assert_eq!(row.state_json, unchanged);
        assert_eq!(stale.state_json, stale_before);
    }
    #[test]
    fn original_two_side_meetings_use_npc2_source_locations() {
        for id in [3100u32, 3101] {
            assert_eq!(npc_locations(id), Some(&[(38, 1), (68, 0)][..]));
        }
        // Detached unaccepted request only: never a live role or actual
        // successful meeting. No destination grants task eligibility.
        let row = CharacterRecord {
            id: 1,
            account_id: "detached".into(),
            slot: 0,
            favorite_slot: 0,
            name: "Detached".into(),
            level: 1,
            job: 9,
            state_json: json!({"accepted_quests":[],"completed_quests":[]}).to_string(),
            other: BTreeMap::new(),
        };
        for id in [3100u16, 3101] {
            let mut body = vec![33, 0];
            body.extend(id.to_le_bytes());
            body.extend([0, 0]);
            let runtime = RoomRuntime {
                phase: "Town".into(),
                town: 38,
                area: 1,
                accepted_quests: vec![u32::from(id)],
                ..Default::default()
            };
            assert!(request(&body));
            assert!(plan_npc(&row, &runtime, &body).unwrap().is_none());
        }
    }
    #[test]
    fn fourth_story_meeting_does_not_admit_a_detached_accepted_id() {
        let row = CharacterRecord {
            id: 1,
            account_id: "detached".into(),
            slot: 0,
            favorite_slot: 0,
            name: "Detached".into(),
            level: 1,
            job: 9,
            state_json: json!({"accepted_quests":[4875],"completed_quests":[]}).to_string(),
            other: BTreeMap::new(),
        };
        let mut body = vec![33, 0];
        body.extend(4875u16.to_le_bytes());
        body.extend([0, 0]);
        assert!(request(&body));
        let mut runtime = RoomRuntime {
            phase: "Town".into(),
            town: 38,
            area: 0,
            accepted_quests: vec![4875],
            ..Default::default()
        };
        assert!(plan_npc(&row, &runtime, &body).unwrap().is_none());
        runtime.area = 2;
        assert!(plan_npc(&row, &runtime, &body).unwrap().is_none());
        runtime.area = 0;
        runtime.phase = "Dungeon".into();
        assert!(plan_npc(&row, &runtime, &body).unwrap().is_none());
    }
}
