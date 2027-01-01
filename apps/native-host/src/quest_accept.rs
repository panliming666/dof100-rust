//! Manual C31 acceptance (ordinary epic/side/sub routes only).
//! Source special activity adapters remain closed until their side effects exist.
use crate::{
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::{NativeQuestCatalog, QuestEnvironment, accepted_ids, ids},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct History {
    source_commit: String,
    fields: Vec<String>,
    rows: Vec<HistoricalQuest>,
}
#[derive(Deserialize)]
struct HistoricalQuest(
    u32,
    i32,
    String,
    i32,
    i32,
    Vec<u32>,
    Vec<Vec<i32>>,
    Vec<Vec<i32>>,
    Vec<Vec<i32>>,
);
static HISTORY: OnceLock<Result<History, StoreError>> = OnceLock::new();
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn history() -> Result<&'static History, StoreError> {
    HISTORY
        .get_or_init(|| {
            let result: History = serde_json::from_slice(include_bytes!(
                "../resources/native-entry/quest-accept-history.json"
            ))
            .map_err(|_| invalid())?;
            if result.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                || result.fields
                    != [
                        "Id",
                        "Level",
                        "Job",
                        "Grow",
                        "Awakening",
                        "Collisions",
                        "Targets",
                        "NonTargets",
                        "Answers",
                    ]
                || result.rows.len() != 1022
            {
                return Err(invalid());
            }
            Ok(result)
        })
        .as_ref()
        .map_err(|e| *e)
}
fn historical_eligible(
    row: &CharacterRecord,
    id: u32,
    done: &BTreeSet<u32>,
) -> Result<bool, StoreError> {
    let data = history()?;
    let Some(q) = data.rows.iter().find(|q| q.0 == id) else {
        return Ok(true);
    };
    let state = row.state()?;
    let grow = state
        .get("grow_type")
        .map_or(Some(0), Value::as_i64)
        .and_then(|v| u8::try_from(v).ok())
        .ok_or_else(invalid)?;
    let mut branch = i32::from(grow & 15);
    if matches!(row.job, 9 | 10) && branch == 1 {
        branch = 0;
    }
    let stage = i32::from(grow >> 4);
    const JOBS: [&str; 16] = [
        "swordman",
        "fighter",
        "gunner",
        "mage",
        "priest",
        "at gunner",
        "thief",
        "at fighter",
        "at mage",
        "demonic swordman",
        "creator mage",
        "at swordman",
        "knight",
        "demonic lancer",
        "at priest",
        "gun blader",
    ];
    let target = |t: &Vec<i32>| {
        t.len() == 3
            && t[0] == i32::from(row.job)
            && (t[1] < 0 || t[1] == branch)
            && (t[2] < 0 || t[2] == stage)
    };
    let north = matches!(id,3357..=3424|6875..=6879|7102|7103|12462|12463|12498|12499);
    let matched = north
        || ((q.6.is_empty() || q.6.iter().any(target))
            && !q.7.iter().any(target)
            && (q.2.is_empty()
                || q.2 == "all"
                || JOBS
                    .get(usize::from(row.job))
                    .is_some_and(|job| *job == q.2))
            && (q.3 < 0 || q.3 == branch)
            && (q.4 < 0 || q.4 == stage));
    Ok(q.1 <= i32::from(row.level)
        && matched
        && !q.5.iter().any(|id| done.contains(id))
        && !q.8.iter().any(|a| {
            a.len() == 2
                && data.rows.iter().any(|d| {
                    done.contains(&d.0)
                        && d.8
                            .iter()
                            .any(|b| b.len() == 2 && a[0] == b[0] && a[1] != b[1])
                })
        }))
}
pub struct AcceptResult {
    pub ack: Vec<u8>,
    pub refresh: bool,
    pub saved: Option<PreparedSessionCommand>,
    pub reset_accepted: Option<Vec<u32>>,
}
fn fail(code: u8) -> AcceptResult {
    AcceptResult {
        ack: vec![0, code, 0],
        refresh: false,
        saved: None,
        reset_accepted: None,
    }
}
fn success(id: u32) -> Vec<u8> {
    let mut v = vec![1];
    v.extend((id as u16).to_le_bytes());
    v.extend([1, 0, 0, 0, 0]);
    v
}

pub fn execute(
    store: &NativeMysqlStore,
    row: Option<&CharacterRecord>,
    account: Option<&str>,
    current: bool,
    phase: &str,
    body: &[u8],
    now: i64,
) -> Result<AcceptResult, StoreError> {
    let events = BTreeSet::new();
    execute_scoped(
        store,
        AcceptScope {
            row,
            account,
            current,
            phase,
            body,
            now,
            authority: None,
            session_accepted: None,
            environment: &QuestEnvironment {
                visible_events: &events,
                sanctuary_week: -1,
            },
        },
    )
}

pub struct AcceptScope<'a> {
    pub row: Option<&'a CharacterRecord>,
    pub account: Option<&'a str>,
    pub current: bool,
    pub phase: &'a str,
    pub body: &'a [u8],
    pub now: i64,
    pub authority: Option<&'a crate::selection_session::RequestedRoster>,
    pub session_accepted: Option<&'a [u32]>,
    pub environment: &'a QuestEnvironment<'a>,
}

pub(crate) fn plan_acceptance(
    logical: &CharacterRecord,
    id: u32,
    existing: &[u32],
    done: &BTreeSet<u32>,
    environment: &QuestEnvironment<'_>,
) -> Result<Option<Vec<u32>>, StoreError> {
    let catalog = NativeQuestCatalog::pinned()?;
    if !catalog.acceptance_character_eligible(logical, id)?
        || !historical_eligible(logical, id, done)?
    {
        return Ok(None);
    }
    let mut active = existing.to_vec();
    let completed = done.contains(&id);
    let repeated = active.contains(&id);
    if completed {
        if let Some(index) = active.iter().position(|&i| i == id) {
            active.remove(index);
        }
    } else {
        if !catalog.accept_conditions(logical, id, environment)?
            || (matches!(id, 4875 | 3150)
                && logical.job != 9
                && logical.level <= 86
                && crate::campaign86::configured()?.is_some()
                && !crate::quests::starter_history(logical, id)?)
        {
            return Ok(None);
        }
        if !repeated {
            active.push(id);
        }
        catalog.append_accept_steps(&mut active, done);
    }
    Ok(Some(active))
}

pub fn execute_scoped(
    store: &NativeMysqlStore,
    scope: AcceptScope<'_>,
) -> Result<AcceptResult, StoreError> {
    use crate::selection_switch::source_selected_physical;
    let AcceptScope {
        row,
        account,
        current,
        phase,
        body,
        now,
        authority,
        session_accepted,
        environment,
    } = scope;
    let (Some(row), Some(account), Some(raw)) = (row, account, body.get(2..4)) else {
        return Ok(fail(20));
    };
    if !current || row.account_id != account {
        return Ok(fail(20));
    }
    let id = u32::from(u16::from_le_bytes(raw.try_into().expect("two bytes")));
    let catalog = NativeQuestCatalog::pinned()?;
    let logical = authority.map_or(row, |a| &a.row);
    let state = logical.state()?;
    let previous = accepted_ids(&state)?;
    let done_list = ids(&state, "completed_quests")?;
    let done = done_list.iter().copied().collect::<BTreeSet<_>>();
    if !(catalog.acceptance_plain_scope(id)
        || id == 3273 && crate::campaign86::configured()?.is_some())
        && (catalog.knows_quest(id) || !previous.contains(&id) && !done.contains(&id))
    {
        return Ok(fail(20));
    }
    let faction = (3870..=3874).contains(&id);
    if faction && phase != "Town" {
        return Ok(fail(7));
    }
    let existing = session_accepted.unwrap_or(&previous);
    let completed = done.contains(&id);
    let repeated = existing.contains(&id);
    let Some(active) = plan_acceptance(logical, id, existing, &done, environment)? else {
        return Ok(fail(20));
    };
    // Without a campaign index preserve the original closed event path.
    if !completed
        && repeated
        && crate::campaign86::configured()?.is_none_or(|book| !book.nodes.contains_key(&id))
        && phase == "Town"
        && let Some(step) = catalog.next_accept_step(id, &done)
        && crate::quest_complete::event_step(step)
        && active.contains(&step)
    {
        let mut prospective = logical.clone();
        let mut root = state.clone();
        root["accepted_quests"] = json!(active);
        prospective.state_json = root.to_string();
        let progress = NativeQuestProgressView::new(
            &prospective,
            catalog,
            NativeQuestProgressCatalog::pinned()?,
            now,
        )?;
        let effective = catalog.effective_completed(logical)?.into_iter().collect();
        if catalog.requirements_state(id, &effective)
            && catalog.acceptance_character_eligible(logical, step)?
            && progress.remaining(step)? == 0
        {
            return Ok(fail(20));
        }
    }
    let mut result = AcceptResult {
        ack: if completed { fail(20).ack } else { success(id) },
        refresh: completed || !repeated,
        saved: None,
        reset_accepted: Some(previous.clone()),
    };
    let resume = phase == "Town"
        && !completed
        && (repeated || id == 3273)
        && crate::quest_complete::event_parent(id);
    if active == previous && !resume {
        return Ok(result);
    }
    let attempt = (|| {
        let snapshot = store.account_snapshot(account)?;
        if crate::selection_session::fixed_view_revision(&snapshot, account)?
            != authority.and_then(|a| a.fixed_revision)
        {
            return Err(StoreError::RevisionConflict);
        }
        let before = snapshot
            .characters
            .iter()
            .find(|p| p.id == row.id)
            .ok_or(StoreError::RevisionConflict)?;
        if source_selected_physical(&snapshot, logical)? != *before
            || (row != before && source_selected_physical(&snapshot, row)? != *before)
        {
            return Err(StoreError::RevisionConflict);
        }
        let Some(candidate) = acceptance_candidate(logical, state, &active, &previous, &done_list)?
        else {
            return Ok(None);
        };
        let candidate = source_selected_physical(&snapshot, &candidate)?;
        let candidate =
            crate::selection_switch::commit_projection(&snapshot, before, &candidate, now)?;
        let mut changes = Vec::new();
        let candidate = if resume {
            if let Some(advanced) =
                crate::quest_complete::resume_story_event(&snapshot, &candidate, id, phase, now)?
            {
                changes = crate::quest_complete::quest_item_changes(before, &advanced, now)?;
                result.refresh = true;
                advanced
            } else if active == previous {
                return Ok(None);
            } else {
                candidate
            }
        } else {
            candidate
        };
        crate::quest_shared_cube::save_event(store, &snapshot, before, &candidate, changes, now)
            .map(Some)
    })();
    match attempt {
        Ok(Some(saved)) => {
            result.reset_accepted = Some(accepted_ids(&saved.character.state()?)?);
            result.saved = Some(saved);
            Ok(result)
        }
        Ok(None) if resume && active == previous => Ok(result),
        Ok(None) | Err(StoreError::RevisionConflict | StoreError::Unavailable) => {
            if completed {
                Ok(result)
            } else {
                let mut rejected = fail(20);
                rejected.reset_accepted = Some(previous);
                Ok(rejected)
            }
        }
        Err(error) => Err(error),
    }
}

pub(crate) fn acceptance_candidate(
    logical: &CharacterRecord,
    state: Value,
    active: &[u32],
    previous: &[u32],
    done_list: &[u32],
) -> Result<Option<CharacterRecord>, StoreError> {
    let catalog = NativeQuestCatalog::pinned()?;
    let mut next = state;
    next["accepted_quests"] = json!(active);
    for added in active.iter().copied().filter(|q| !previous.contains(q)) {
        if added == 5654
            || dof100_domain::native_pet_quest_step_metadata::pet_quest_source_step(added).is_some()
        {
            return Ok(None);
        }
        if (3870..=3874).contains(&added) {
            let effective = catalog.effective_completed(logical)?.into_iter().collect();
            if logical.level < 85
                || !catalog.acceptance_character_eligible(logical, added)?
                || !catalog.requirements_state(added, &effective)
                || !crate::quests::faction_visible(&logical.state()?, added, previous, done_list)
                || active.iter().filter(|q| (3870..=3874).contains(*q)).count() != 1
            {
                return Ok(None);
            }
            next["faction_choice"] = json!(added);
        }
    }
    let mut candidate = logical.clone();
    candidate.state_json = next.to_string();
    Ok(Some(candidate))
}
pub fn snapshot_packets(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let runtime = crate::inventory::runtime_row(snapshot, row, now)?;
    let events = BTreeSet::new();
    snapshot_packets_logical(
        &runtime,
        now,
        &QuestEnvironment {
            visible_events: &events,
            sanctuary_week: -1,
        },
    )
}

fn snapshot_packets_logical(
    row: &CharacterRecord,
    now: i64,
    env: &QuestEnvironment<'_>,
) -> Result<Vec<EntryPacket>, StoreError> {
    let catalog = NativeQuestCatalog::pinned()?;
    let progress =
        NativeQuestProgressView::new(row, catalog, NativeQuestProgressCatalog::pinned()?, now)?;
    let packet = |opcode, body, compressed| EntryPacket {
        class: 0,
        opcode,
        body,
        compressed,
    };
    Ok(vec![
        packet(345, vec![0; 20], false),
        packet(561, progress.active561()?, false),
        packet(342, catalog.completed342_body(row)?, true),
        packet(
            21,
            catalog.entry_view(row, env)?.available_quest21().to_vec(),
            false,
        ),
    ])
}

// Fixed fd72 source C31 ordinary 3151 acceptance (#617 actual) refreshes
// ACK, N561, N342, N21, not historical N345. This recognizes only an
// already committed same-owner physical transition, never admission.
fn source3151_committed_refresh(
    ack: &[u8],
    refresh: bool,
    previous: &CharacterRecord,
    committed: &CharacterRecord,
) -> bool {
    if !refresh || ack != success(3151).as_slice() {
        return false;
    }
    let (Ok(mut before), Ok(after)) = (previous.state(), committed.state()) else {
        return false;
    };
    if before["accepted_quests"] != json!([])
        || !crate::story3150_archive::next_3151_reselect_archive_observed(
            &after,
            committed.job,
            committed.level,
        )
    {
        return false;
    }
    before["accepted_quests"] = json!([3151]);
    let mut expected = previous.clone();
    expected.state_json = committed.state_json.clone();
    expected == *committed && before == after
}

pub struct AcceptPublication<'a> {
    pub selected: &'a mut Option<CharacterRecord>,
    pub owner_snapshot: &'a mut Option<NativeAccountSnapshot>,
    pub roster: &'a mut [CharacterRecord],
    pub authority: &'a mut BTreeMap<u16, crate::selection_session::RequestedRoster>,
    pub accepted: &'a mut Vec<u32>,
    pub now: i64,
    pub environment: &'a QuestEnvironment<'a>,
}

impl AcceptResult {
    /// PersistAcceptedQuests resets the active list to Selected on failure,
    /// replaces only the selected roster entry on success, then sends C31.
    /// Completed-task refresh must retain the stale Selected if save failed.
    pub fn publish(
        self,
        publication: AcceptPublication<'_>,
        mut send: impl FnMut(EntryPacket) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let io = std::io::Error::other;
        // Bind the source-specific display to the actual saved owner row and
        // prior physical world snapshot from this successful C31. This does
        // not affect selection, persistence, ACK or other quest snapshots.
        let source3151 = if let (Some(saved), Some(selected), Some(prior)) = (
            self.saved.as_ref(),
            publication.selected.as_ref(),
            publication.owner_snapshot.as_ref(),
        ) {
            prior.account.id == selected.account_id
                && saved.snapshot.account.id == selected.account_id
                && saved.character.id == selected.id
                && saved.character.account_id == selected.account_id
                && prior.revision.checked_add(1) == Some(saved.snapshot.revision)
                && saved
                    .snapshot
                    .characters
                    .iter()
                    .any(|row| row == &saved.character)
                && prior.characters.iter().any(|row| {
                    row.id == selected.id
                        && row.account_id == selected.account_id
                        && source3151_committed_refresh(
                            &self.ack,
                            self.refresh,
                            row,
                            &saved.character,
                        )
                })
        } else {
            false
        };
        if let Some(accepted) = self.reset_accepted {
            *publication.accepted = accepted;
        }
        let mut changes = Vec::new();
        if let Some(saved) = self.saved {
            changes = saved.packets;
            let row = saved.character;
            let view =
                crate::selection_session::RequestedRoster::from_physical(&saved.snapshot, &row)
                    .map_err(io)?;
            if let Some(cached) = publication.roster.iter_mut().find(|r| r.id == row.id) {
                *cached = row.clone();
            }
            publication.authority.insert(row.id, view);
            *publication.selected = Some(row);
            *publication.owner_snapshot = Some(saved.snapshot);
        }
        send(EntryPacket {
            class: 1,
            opcode: 31,
            body: self.ack,
            compressed: false,
        })?;
        for item in changes {
            send(item)?;
        }
        if self.refresh
            && let Some(row) = publication.selected.as_ref()
        {
            let logical = publication.authority.get(&row.id).map_or(row, |a| &a.row);
            for packet in
                snapshot_packets_logical(logical, publication.now, publication.environment)
                    .map_err(io)?
            {
                if source3151 && packet.opcode == 345 {
                    continue;
                }
                send(packet)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source3151_committed_refresh_requires_exact_same_owner_accept() {
        let state = json!({
            "tutorial_finished":true,"accepted_quests":[],
            "completed_quests":[3145,4873,3157,3054,3146,3147,3148,4875,3149,3150],
            "wisdom_map_ready":{},"npc_quest_ready":{},
            "story_clear_entry":60,
            "dungeon_reward_receipts":{"card:10":true,"card:20":true,"pickup:20:1":true,
                "card:30":true,"pickup:30:2":true,"card:40":true,"pickup:40:3":true,
                "card:50":true,"pickup:50:1":true,"card:60":true}
        });
        let prior = CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "fixture".into(),
            level: 15,
            job: 9,
            state_json: state.to_string(),
            other: Default::default(),
        };
        let mut accepted = prior.clone();
        let mut next = state.clone();
        next["accepted_quests"] = json!([3151]);
        accepted.state_json = next.to_string();
        assert!(source3151_committed_refresh(
            &success(3151),
            true,
            &prior,
            &accepted,
        ));
        for (ack, refresh) in [
            (success(3152), true),
            (fail(20).ack, true),
            (success(3151), false),
        ] {
            assert!(!source3151_committed_refresh(
                &ack, refresh, &prior, &accepted
            ));
        }
        assert!(!source3151_committed_refresh(
            &success(3151),
            true,
            &accepted,
            &accepted,
        ));
        let mut other = accepted.clone();
        other.account_id = "other".into();
        assert!(!source3151_committed_refresh(
            &success(3151),
            true,
            &prior,
            &other,
        ));
        for (field, value) in [
            ("accepted_quests", json!([3151, 3152])),
            ("wisdom_map_ready", json!({"3151":true})),
            (
                "pending_story_cards",
                json!({"card:60":{"item":20008,"gold":2800}}),
            ),
            ("story_clear_entry", json!(50)),
        ] {
            let mut invalid = next.clone();
            invalid[field] = value;
            other = accepted.clone();
            other.state_json = invalid.to_string();
            assert!(!source3151_committed_refresh(
                &success(3151),
                true,
                &prior,
                &other,
            ));
        }
    }
}
