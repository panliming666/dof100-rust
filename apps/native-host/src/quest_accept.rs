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
use std::{collections::BTreeSet, sync::OnceLock};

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
}
fn fail(code: u8) -> AcceptResult {
    AcceptResult {
        ack: vec![0, code, 0],
        refresh: false,
        saved: None,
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
    let (Some(row), Some(account), Some(raw)) = (row, account, body.get(2..4)) else {
        return Ok(fail(20));
    };
    if !current || row.account_id != account {
        return Ok(fail(20));
    }
    let id = u32::from(u16::from_le_bytes(raw.try_into().expect("two bytes")));
    let catalog = NativeQuestCatalog::pinned()?;
    if !catalog.manual_acceptance_scope(id) {
        return Ok(fail(20));
    }
    let faction = (3870..=3874).contains(&id);
    if faction && phase != "Town" {
        return Ok(fail(7));
    }
    let state = row.state()?;
    let done = ids(&state, "completed_quests")?
        .into_iter()
        .collect::<BTreeSet<_>>();
    if !catalog.acceptance_character_eligible(row, id)? || !historical_eligible(row, id, &done)? {
        return Ok(fail(20));
    }
    let mut active = accepted_ids(&state)?;
    let previous = active.clone();
    let completed = done.contains(&id);
    let repeated = active.contains(&id);
    if completed {
        if let Some(index) = active.iter().position(|&i| i == id) {
            active.remove(index);
        }
    } else {
        let events = BTreeSet::new();
        let env = QuestEnvironment {
            visible_events: &events,
            sanctuary_week: -1,
        };
        if !catalog.accept_conditions(row, id, &env)? {
            return Ok(fail(20));
        }
        if !repeated {
            active.push(id);
        }
        catalog.append_accept_steps(&mut active, &done);
        // Source repeat may auto-hand-in a pending event child in town. Do not
        // present an ACK-only success before that separate transaction exists.
        if repeated
            && phase == "Town"
            && catalog.next_accept_step(id, &done).is_some_and(|s| {
                matches!(
                    s,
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
            })
        {
            return Ok(fail(20));
        }
    }
    let mut result = AcceptResult {
        ack: if completed { fail(20).ack } else { success(id) },
        refresh: completed || !repeated,
        saved: None,
    };
    if active == previous {
        return Ok(result);
    }
    let attempt = (|| {
        let snapshot = store.account_snapshot(account)?;
        if !snapshot.characters.iter().any(|r| r == row) {
            return Err(StoreError::RevisionConflict);
        }
        let mut next = state;
        next["accepted_quests"] = json!(active);
        if faction && !previous.contains(&id) && !completed {
            if row.level < 85
                || !catalog.requirements_state(id, &done)
                || active.iter().filter(|q| (3870..=3874).contains(*q)).count() != 1
            {
                return Ok(None);
            }
            next["faction_choice"] = json!(id);
        }
        let mut candidate = row.clone();
        candidate.state_json = next.to_string();
        let candidate =
            crate::selection_switch::commit_projection(&snapshot, row, &candidate, now)?;
        store
            .save_native_character_no_cera_delta_stage(&snapshot, &candidate)
            .map(Some)
    })();
    match attempt {
        Ok(Some(saved)) => {
            result.saved = Some(saved);
            Ok(result)
        }
        Ok(None) | Err(StoreError::RevisionConflict | StoreError::Unavailable) => {
            if completed {
                Ok(result)
            } else {
                Ok(fail(20))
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
    let catalog = NativeQuestCatalog::pinned()?;
    let runtime = crate::inventory::runtime_row(snapshot, row, now)?;
    let progress = NativeQuestProgressView::new(
        &runtime,
        catalog,
        NativeQuestProgressCatalog::pinned()?,
        now,
    )?;
    let events = BTreeSet::new();
    let env = QuestEnvironment {
        visible_events: &events,
        sanctuary_week: -1,
    };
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
            catalog
                .entry_view(&runtime, &env)?
                .available_quest21()
                .to_vec(),
            false,
        ),
    ])
}
