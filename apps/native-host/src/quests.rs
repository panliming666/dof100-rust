//! Native offer and completion views from original numeric quest metadata.
use crate::store::{CharacterRecord, StoreError};
use dof100_wire::{OrdinaryEntryQuestFacts, PreparedOrdinaryEntryQuestView};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::sync::OnceLock;

static PINNED: OnceLock<Result<NativeQuestCatalog, StoreError>> = OnceLock::new();

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct NativeQuestCatalog {
    schema: u32,
    source: String,
    branch: String,
    commit: String,
    rows: Vec<Quest>,
    clears: Vec<QuestClear>,
    daily: BTreeMap<u32, Vec<u32>>,
    title_history: BTreeMap<u32, PastTitle>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Quest {
    id: u32,
    min: i32,
    max: i32,
    job: String,
    grade: String,
    previous: Vec<u32>,
    excluded: Vec<u32>,
    grow: i32,
    chain: i32,
    targets: Option<Vec<Vec<i32>>>,
    non_targets: Option<Vec<Vec<i32>>>,
    other_previous: Option<Vec<Vec<u32>>>,
    answer_parent: u32,
    event: u16,
    event_only: bool,
    book_item: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct QuestClear {
    quest: u32,
    sub_type: i32,
    required: Vec<u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PastTitle {
    prior: u32,
}

pub struct QuestEnvironment<'a> {
    pub visible_events: &'a BTreeSet<u16>,
    /// Original MayWeek result, -1 while Sanctuary is hidden.
    pub sanctuary_week: i32,
}
fn ids(state: &Value, field: &str) -> Result<Vec<u32>, StoreError> {
    let Some(raw) = state.get(field) else {
        return Ok(Vec::new());
    };
    raw.as_array()
        .ok_or_else(invalid)?
        .iter()
        .map(|v| {
            v.as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .ok_or_else(invalid)
        })
        .collect()
}
fn northmyre(id: u32) -> bool {
    matches!(id, 3357..=3424 | 6875..=6879 | 7102 | 7103 | 12462 | 12463 | 12498 | 12499)
}
fn blade(id: u32) -> bool {
    matches!(id, 12443..=12446 | 12450..=12461 | 12486..=12497)
}
fn blade_allows(state: &Value, level: u8, id: u32) -> bool {
    if (12486..=12497).contains(&id) {
        return false;
    }
    let info = state.get("blade_song").filter(|v| v.is_object());
    if blade(id) && info.is_none() {
        return false;
    }
    if level < 100
        && info.is_some_and(|b| b.get("converted").and_then(Value::as_bool) != Some(true))
    {
        matches!(id, 12443..=12446 | 12450..=12461 | 649 | 650 | 674 | 675 | 2635 | 2636)
    } else {
        true
    }
}
fn expert(state: &Value, level: u8, quest: u32) -> bool {
    if level < 20 {
        return false;
    }
    const PATHS: [&[u32]; 4] = [
        &[2702, 11007, 11019, 11009],
        &[2708, 11013, 11014, 11015],
        &[2710, 10020, 10021],
        &[2712, 11016, 11017, 11018],
    ];
    let current = state
        .get("expert_job")
        .and_then(|v| v.get("id"))
        .and_then(Value::as_i64)
        .filter(|n| (1..=4).contains(n))
        .unwrap_or(0);
    PATHS.iter().enumerate().any(|(i, path)| {
        path.contains(&quest)
            && if path[0] == quest {
                current == 0
            } else {
                current == i as i64 + 1
            }
    })
}
fn faction_choice(question: u32, answer: u64) -> u32 {
    match (question, answer) {
        (3868, 0) => 3870,
        (3868, 1) => 3871,
        (3868, 2) => 3873,
        (3869, 0) => 3872,
        (3869, 1) => 3874,
        _ => 0,
    }
}
fn faction_visible(state: &Value, id: u32, accepted: &[u32], completed: &[u32]) -> bool {
    let handles = |n: &&u32| (3870..=3874).contains(*n);
    if !(3870..=3874).contains(&id) {
        return true;
    }
    if let Some(&earlier) = completed.iter().find(handles) {
        return earlier == id;
    }
    let choice = state
        .get("faction_choice")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    if (3870..=3874).contains(&choice) {
        return choice == u64::from(id);
    }
    if let Some(&earlier) = accepted.iter().find(handles) {
        return earlier == id;
    }
    for question in [3868, 3869] {
        if !completed.contains(&question) {
            continue;
        }
        let Some(answers) = state
            .get("faction_question_answers")
            .filter(|v| !v.is_null())
        else {
            continue;
        };
        let Some(answers) = answers.as_object() else {
            return false;
        };
        let Some(value) = answers.get(&question.to_string()) else {
            continue;
        };
        let Some(answer) = value.as_u64() else {
            return false;
        };
        let branch = faction_choice(question, answer);
        return branch != 0 && branch == id;
    }
    true
}
impl NativeQuestCatalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        PINNED
            .get_or_init(|| {
                Self::from_source_json(include_bytes!(
                    "../resources/native-entry/quest-catalog.json"
                ))
            })
            .as_ref()
            .map_err(|error| *error)
    }
    pub fn from_source_json(bytes: &[u8]) -> Result<Self, StoreError> {
        if bytes.len() > 4_194_304 {
            return Err(invalid());
        }
        let result: Self = serde_json::from_slice(bytes).map_err(|_| invalid())?;
        if result.schema != 1
            || result.source != "panliming666/dof100"
            || result.branch != "dev"
            || result.commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || result.rows.len() < 1000
            || result
                .rows
                .iter()
                .map(|q| q.id)
                .collect::<BTreeSet<_>>()
                .len()
                != result.rows.len()
        {
            return Err(invalid());
        }
        Ok(result)
    }
    fn parent(&self, id: u32) -> Option<&QuestClear> {
        // Original dictionary assignments keep the last parent for a shared child.
        self.clears.iter().rev().find(|p| p.required.contains(&id))
    }
    fn step(&self, id: u32, active: &BTreeSet<u32>, completed: &BTreeSet<u32>) -> bool {
        self.parent(id).is_none_or(|p| {
            !completed.contains(&p.quest)
                && active.contains(&p.quest)
                && (p.sub_type != 2
                    || p.required.iter().find(|q| !completed.contains(*q)) == Some(&id))
        })
    }
    pub fn effective_completed(&self, row: &CharacterRecord) -> Result<Vec<u32>, StoreError> {
        let mut result = ids(&row.state()?, "completed_quests")?;
        for (parent, flag) in [(6211, 6218), (6308, 6315), (6352, 6380)] {
            if result.contains(&parent) && !result.contains(&flag) {
                result.push(flag);
            }
        }
        let ordinary = result.contains(&12384);
        if ordinary || result.contains(&12401) {
            if !result.contains(&12372) {
                result.push(12372);
            }
            if ordinary && !result.contains(&12373) {
                result.push(12373);
            }
        }
        Ok(result)
    }
    pub fn completed342_plain(&self, row: &CharacterRecord) -> Result<Vec<u8>, StoreError> {
        let state = row.state()?;
        let mut out = vec![0; 30004];
        out[..4].copy_from_slice(&30000u32.to_le_bytes());
        for id in self.effective_completed(row)? {
            if id == 0 || id >= 30000 {
                continue;
            }
            let answer = if matches!(id, 3868 | 3869) {
                state
                    .get("faction_question_answers")
                    .and_then(|v| v.get(id.to_string()))
                    .and_then(Value::as_u64)
                    .filter(|&a| faction_choice(id, a) != 0)
                    .map_or(1, |a| a as u8 + 1)
            } else {
                1
            };
            out[4 + id as usize] = answer;
        }
        Ok(out)
    }
    pub fn completed342_body(&self, row: &CharacterRecord) -> Result<Vec<u8>, StoreError> {
        let mut encoder =
            flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        encoder
            .write_all(&self.completed342_plain(row)?)
            .map_err(|_| StoreError::Unavailable)?;
        encoder.finish().map_err(|_| StoreError::Unavailable)
    }
    fn eligible(
        &self,
        row: &CharacterRecord,
        state: &Value,
        q: &Quest,
        accepted: &[u32],
        completed: &BTreeSet<u32>,
    ) -> Result<bool, StoreError> {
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
        let mut grow = state
            .get("grow_type")
            .map_or(Some(0), Value::as_i64)
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(invalid)?;
        if matches!(row.job, 9 | 10) && grow & 15 == 1 {
            grow &= 0xf0;
        }
        let (branch, stage) = (i32::from(grow & 15), i32::from(grow >> 4));
        let job = JOBS
            .get(usize::from(row.job))
            .map(|name| format!("`[{name}]`"))
            .unwrap_or_default();
        if (6171..=6179).contains(&q.id) && !(row.level >= 95 && completed.contains(&6170)) {
            return Ok(false);
        }
        if (6592..=6594).contains(&q.id)
            && let Some(prior) = self.rows.iter().find(|q| q.id == 4742)
            && !self.eligible(row, state, prior, accepted, completed)?
        {
            return Ok(false);
        }
        if northmyre(q.id) {
            if q.grow >= 0 && q.grow != branch || !q.job.is_empty() && q.job != job {
                return Ok(false);
            }
            if q.chain == 2 {
                return Ok(matches!(q.id, 12462 | 12499)
                    || stage == 0 && !matches!(q.id, 12463 | 12498)
                    || accepted.contains(&q.id));
            }
            return Ok(q.targets.as_ref().is_some_and(|targets| {
                targets.iter().any(|t| {
                    t.len() == 3
                        && t[0] == i32::from(row.job)
                        && (t[1] == branch && (t[2] == -1 || t[2] == stage.min(1))
                            || t[1] == 0 && t[2] == -1 && accepted.contains(&q.id))
                })
            }));
        }
        if !q.job.is_empty() && q.job != "`[all]`" && q.job != job
            || q.grow >= 0 && q.grow != branch
        {
            return Ok(false);
        }
        let chain = match q.chain {
            10 => {
                // Actual pet eligibility needs its original form and unique serial.
                // A nonempty imported pet bag is never guessed to be unequipped.
                if state
                    .get("pet_inventory")
                    .is_some_and(|v| v.as_array().is_some_and(|a| !a.is_empty()))
                {
                    return Err(invalid());
                }
                false
            }
            20 => expert(state, row.level, q.id),
            _ => q.chain < 2 || q.chain - 2 == stage,
        };
        let target = |t: &Vec<i32>| {
            t.len() == 3
                && (t[0] < 0 || t[0] == i32::from(row.job))
                && (t[1] < 0 || t[1] == branch)
                && (t[2] < 0 || t[2] == stage)
        };
        Ok(chain
            && q.targets
                .as_ref()
                .is_none_or(|v| v.is_empty() || v.iter().any(target))
            && !q.non_targets.as_ref().is_some_and(|v| v.iter().any(target)))
    }
    pub fn available(
        &self,
        row: &CharacterRecord,
        environment: &QuestEnvironment<'_>,
    ) -> Result<Vec<u32>, StoreError> {
        let state = row.state()?;
        let completed_list = self.effective_completed(row)?;
        let completed = completed_list.iter().copied().collect::<BTreeSet<_>>();
        let accepted_list = ids(&state, "accepted_quests")?;
        let accepted = accepted_list.iter().copied().collect::<BTreeSet<_>>();
        let books = ids(&state, "story_books")?
            .into_iter()
            .collect::<BTreeSet<_>>();
        let mut result = BTreeSet::new();
        for q in &self.rows {
            if completed.contains(&q.id)
                || self
                    .parent(q.id)
                    .is_some_and(|p| completed.contains(&p.quest))
                || !self.step(q.id, &accepted, &completed)
            {
                continue;
            }
            if (17000..=17004).contains(&q.id)
                && !(environment.sanctuary_week >= 0
                    && environment.sanctuary_week < 3
                    && (!matches!(q.id, 17001..=17003)
                        || q.id - 17001 <= environment.sanctuary_week as u32))
            {
                continue;
            }
            if !accepted.contains(&q.id) {
                if self.daily.get(&q.id).is_some_and(|group| {
                    group
                        .iter()
                        .any(|id| accepted.contains(id) || completed.contains(id))
                }) {
                    continue;
                }
                let level = i32::from(row.level);
                if level < q.min
                    || (level > q.max
                        && !(q.id == 6250
                            && completed.contains(&3944)
                            && !completed.contains(&3989)))
                {
                    continue;
                }
                if q.grade == "`[sub]`" && self.parent(q.id).is_none()
                    || q.event_only
                    || q.event != 0 && !environment.visible_events.contains(&q.event)
                    || q.book_item != 0 && !books.contains(&q.id)
                {
                    continue;
                }
                if matches!(
                    q.grade.as_str(),
                    "`[automission]`" | "`[auto daily mission]`" | "`[invisible]`" | "`[system]`"
                ) || self.daily.contains_key(&q.id)
                {
                    continue;
                }
                if q.grade == "`[title]`"
                    && (matches!(q.id,6600..=6648|6546..=6548|6555..=6562|6649|6650|6754..=6759|8907..=8912|6713..=6718|6741..=6753|6760|8913|7009|8918|8727|7027|6511|6514|6538)
                        || self
                            .title_history
                            .get(&q.id)
                            .is_some_and(|history| !completed.contains(&history.prior)))
                {
                    continue;
                }
                if q.excluded
                    .iter()
                    .any(|id| accepted.contains(id) || completed.contains(id))
                    || northmyre(q.id)
                        && (accepted.iter().copied().any(northmyre)
                            || completed.iter().copied().any(northmyre))
                {
                    continue;
                }
                if matches!(q.id, 4873 | 4875) && completed.contains(&3156)
                    || q.answer_parent != 0 && !completed.contains(&q.answer_parent)
                {
                    continue;
                }
                if !q.previous.iter().all(|id| completed.contains(id))
                    && !q.other_previous.as_ref().is_some_and(|groups| {
                        groups
                            .iter()
                            .any(|g| !g.is_empty() && g.iter().all(|id| completed.contains(id)))
                    })
                {
                    continue;
                }
            }
            if self.eligible(row, &state, q, &accepted_list, &completed)?
                && faction_visible(&state, q.id, &accepted_list, &completed_list)
                && blade_allows(&state, row.level, q.id)
            {
                result.insert(q.id);
            }
        }
        Ok(result.into_iter().collect())
    }
    pub fn entry_view(
        &self,
        row: &CharacterRecord,
        environment: &QuestEnvironment<'_>,
    ) -> Result<PreparedOrdinaryEntryQuestView, StoreError> {
        let available = self.available(row, environment)?;
        PreparedOrdinaryEntryQuestView::new(Some(OrdinaryEntryQuestFacts {
            role_id: u64::from(row.id),
            current_level: row.level,
            available_quest_ids: Some(&available),
        }))
        .map_err(|_| invalid())
    }
}
