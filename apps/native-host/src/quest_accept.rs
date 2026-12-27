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
    if !catalog.manual_acceptance_scope(id)
        && (catalog.knows_quest(id) || !previous.contains(&id) && !done.contains(&id))
    {
        return Ok(fail(20));
    }
    let faction = (3870..=3874).contains(&id);
    if faction && phase != "Town" {
        return Ok(fail(7));
    }
    if !catalog.acceptance_character_eligible(logical, id)?
        || !historical_eligible(logical, id, &done)?
    {
        return Ok(fail(20));
    }
    let mut active = session_accepted.unwrap_or(&previous).to_vec();
    let completed = done.contains(&id);
    let repeated = active.contains(&id);
    if completed {
        if let Some(index) = active.iter().position(|&i| i == id) {
            active.remove(index);
        }
    } else {
        if !catalog.accept_conditions(logical, id, environment)? {
            return Ok(fail(20));
        }
        if !repeated {
            active.push(id);
        }
        catalog.append_accept_steps(&mut active, &done);
        // A not-yet-earned story event remains an ordinary repeat ACK;
        // the actually ready auto-hand-in is still a distinct unsupported
        // transaction and must not be represented as an ACK-only completion.
        if repeated
            && phase == "Town"
            && let Some(step) = catalog.next_accept_step(id, &done)
            && matches!(
                step,
                3609 | 3610
                    | 5149
                    | 3613
                    | 3472
                    | 3474
                    | 3817
                    | 3680
                    | 3687
                    | 3688
                    | 3689
                    | 3693
                    | 3763
                    | 3767
            )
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
    }
    let mut result = AcceptResult {
        ack: if completed { fail(20).ack } else { success(id) },
        refresh: completed || !repeated,
        saved: None,
        reset_accepted: Some(previous.clone()),
    };
    if active == previous {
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
        let mut next = state;
        next["accepted_quests"] = json!(active);
        for added in active.iter().copied().filter(|q| !previous.contains(q)) {
            if added == 5654
                || dof100_domain::native_pet_quest_step_metadata::pet_quest_source_step(added)
                    .is_some()
            {
                return Ok(None);
            }
            if (3870..=3874).contains(&added) {
                let effective = catalog.effective_completed(logical)?.into_iter().collect();
                if row.level < 85
                    || !catalog.acceptance_character_eligible(logical, added)?
                    || !catalog.requirements_state(added, &effective)
                    || !crate::quests::faction_visible(
                        &logical.state()?,
                        added,
                        &previous,
                        &done_list,
                    )
                    || active.iter().filter(|q| (3870..=3874).contains(*q)).count() != 1
                {
                    return Ok(None);
                }
                next["faction_choice"] = json!(added);
            }
        }
        let mut candidate = logical.clone();
        candidate.state_json = next.to_string();
        let candidate = source_selected_physical(&snapshot, &candidate)?;
        let candidate =
            crate::selection_switch::commit_projection(&snapshot, before, &candidate, now)?;
        store
            .save_native_character_no_cera_delta_stage(&snapshot, &candidate)
            .map(Some)
    })();
    match attempt {
        Ok(Some(saved)) => {
            result.reset_accepted = Some(accepted_ids(&saved.character.state()?)?);
            result.saved = Some(saved);
            Ok(result)
        }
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
        if let Some(accepted) = self.reset_accepted {
            *publication.accepted = accepted;
        }
        if let Some(saved) = self.saved {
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
        if self.refresh
            && let Some(row) = publication.selected.as_ref()
        {
            let logical = publication.authority.get(&row.id).map_or(row, |a| &a.row);
            for packet in
                snapshot_packets_logical(logical, publication.now, publication.environment)
                    .map_err(io)?
            {
                send(packet)?;
            }
        }
        Ok(())
    }
}
