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
    #[serde(default)]
    awakening: i32,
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
pub(crate) fn ids(state: &Value, field: &str) -> Result<Vec<u32>, StoreError> {
    let Some(raw) = state.get(field) else {
        return Ok(Vec::new());
    };
    Ok(raw.as_array().map_or_else(Vec::new, |rows| {
        rows.iter()
            .filter_map(|v| v.as_u64().and_then(|n| u32::try_from(n).ok()))
            .collect()
    }))
}
pub(crate) fn accepted_ids(state: &Value) -> Result<Vec<u32>, StoreError> {
    if state.get("accepted_quests").is_some_and(Value::is_array) {
        return ids(state, "accepted_quests");
    }
    let completed = ids(state, "completed_quests")?;
    Ok(
        if (state.get("level").and_then(Value::as_i64).unwrap_or(1) > 1
            || state.get("tutorial_finished").and_then(Value::as_bool) == Some(true))
            && !completed.contains(&3145)
        {
            vec![3145]
        } else {
            Vec::new()
        },
    )
}
// The job-nine route has a separate card/receipt archive. For ordinary
// starter roles use actual hand-ins, including both 3146 children.
pub(crate) fn starter_history(row: &CharacterRecord, id: u32) -> Result<bool, StoreError> {
    const ORDER: [u32; 10] = [3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875, 3149, 3150];
    let Some(book) = crate::campaign86::configured()? else {
        return Ok(false);
    };
    let Some(node) = book.nodes.get(&id) else {
        return Ok(false);
    };
    let state = row.state()?;
    let done = ids(&state, "completed_quests")?;
    let required = match id {
        3146 => 2,
        3151 => ORDER.len(),
        _ => match ORDER.iter().position(|&q| q == id) {
            Some(i) => i,
            None => return Ok(false),
        },
    };
    Ok(row.job != 9
        && (node.level..=86).contains(&row.level)
        && state["tutorial_finished"] == true
        && state.get("story_clear_entry").is_none_or(Value::is_null)
        && ["pending_story_cards", "pending_story_card_mail"]
            .iter()
            .all(|k| {
                state
                    .get(*k)
                    .is_none_or(|v| v.is_null() || v.as_object().is_some_and(|o| o.is_empty()))
            })
        && ORDER[..required].iter().all(|q| done.contains(q)))
}

pub(crate) fn northmyre(id: u32) -> bool {
    matches!(id, 3357..=3424 | 6875..=6879 | 7102 | 7103 | 12462 | 12463 | 12498 | 12499)
}
fn blade(id: u32) -> bool {
    matches!(id, 12443..=12446 | 12450..=12461 | 12486..=12497)
}
pub(crate) fn blade_allows(state: &Value, level: u8, id: u32) -> bool {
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
pub(crate) fn faction_visible(state: &Value, id: u32, accepted: &[u32], completed: &[u32]) -> bool {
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
    pub(crate) fn awakening_steps(&self) -> impl Iterator<Item = (u32, i32)> + '_ {
        self.rows
            .iter()
            .filter(|q| matches!(q.awakening, 1 | 2))
            .map(|q| (q.id, q.awakening))
    }
    pub(crate) fn awakening(&self, id: u32) -> i32 {
        self.rows
            .iter()
            .find(|q| q.id == id)
            .map_or(0, |q| q.awakening)
    }
    pub(crate) fn children_complete(&self, id: u32, completed: &BTreeSet<u32>) -> bool {
        self.clears.iter().find(|q| q.quest == id).is_some_and(|q| {
            !q.required.is_empty() && q.required.iter().all(|id| completed.contains(id))
        })
    }
    pub fn pinned() -> Result<&'static Self, StoreError> {
        PINNED
            .get_or_init(|| {
                let mut catalog = Self::from_source_json(include_bytes!(
                    "../resources/native-entry/quest-catalog.json"
                ))?;
                if crate::campaign86::single_awakening() {
                    for q in &mut catalog.rows {
                        if crate::campaign86::cube_gate(q.id) {
                            if q.id == 6170 {
                                q.min = 86;
                            }
                            q.previous.clear();
                        }
                        match q.awakening {
                            1 if !northmyre(q.id) => q.previous = vec![3427],
                            2 => q.previous.clear(),
                            _ => (),
                        }
                    }
                }
                Ok(catalog)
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
    pub(crate) fn parent_id(&self, id: u32) -> Option<u32> {
        self.parent(id).map(|parent| parent.quest)
    }
    pub(crate) fn all_step_parent(&self, id: u32) -> bool {
        self.parent(id).is_some_and(|parent| parent.sub_type == 2)
    }
    pub(crate) fn required_subs(&self, id: u32) -> &[u32] {
        self.clears
            .iter()
            .find(|clear| clear.quest == id)
            .map_or(&[], |clear| clear.required.as_slice())
    }
    pub(crate) fn all_steps(&self, id: u32) -> &[u32] {
        self.clears
            .iter()
            .find(|clear| clear.quest == id && clear.sub_type == 2)
            .map_or(&[], |clear| clear.required.as_slice())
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
        let state = row.state()?;
        let mut result = ids(&state, "completed_quests")?;
        // Older starter tickets persisted only the two unlock quests. Leave an
        // already accepted optional hand-in alone so its progress is preserved.
        if crate::starter86::enabled() {
            let slots = crate::growth_equip_ticket::slot_stat(&state);
            for (bit, first, last, follow) in [(1, 674, 649, 676), (2, 675, 650, 677)] {
                if slots & bit != 0
                    && result.contains(&first)
                    && result.contains(&last)
                    && !result.contains(&follow)
                    && !accepted_ids(&state)?.contains(&follow)
                {
                    result.push(follow);
                }
            }
        }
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
        if crate::campaign86::single_awakening() {
            if q.awakening > 0 && (stage + 1 != q.awakening || i32::from(row.level) < q.min) {
                return Ok(false);
            }
            if q.awakening == 0 && matches!((q.chain, q.min), (2, 50) | (3, 75)) && !northmyre(q.id)
            {
                return Ok(false);
            }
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
            10 => crate::quest_progress::NativeQuestProgressCatalog::pinned()?
                .pet_eligible(row, state, q.id)?,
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
    pub(crate) fn character_eligible_state(
        &self,
        row: &CharacterRecord,
        state: &Value,
        id: u32,
        accepted: &[u32],
        completed: &BTreeSet<u32>,
    ) -> Result<bool, StoreError> {
        if (12486..=12497).contains(&id)
            || blade(id) && !state.get("blade_song").is_some_and(Value::is_object)
        {
            return Ok(false);
        }
        let Some(quest) = self.rows.iter().find(|q| q.id == id) else {
            return Ok(true);
        };
        self.eligible(row, state, quest, accepted, completed)
    }
    pub(crate) fn requirements_state(&self, id: u32, completed: &BTreeSet<u32>) -> bool {
        let Some(q) = self.rows.iter().find(|q| q.id == id) else {
            return true;
        };
        if q.grade == "`[title]`"
            && self
                .title_history
                .get(&id)
                .is_some_and(|h| !completed.contains(&h.prior))
            || matches!(id, 4873 | 4875) && completed.contains(&3156)
            || q.answer_parent != 0 && !completed.contains(&q.answer_parent)
            || q.excluded.iter().any(|id| completed.contains(id))
            || northmyre(id) && completed.iter().copied().any(northmyre)
        {
            return false;
        }
        q.previous.iter().all(|id| completed.contains(id))
            || q.other_previous.as_ref().is_some_and(|groups| {
                groups
                    .iter()
                    .any(|g| !g.is_empty() && g.iter().all(|id| completed.contains(id)))
            })
    }
    pub fn effective_accepted(
        &self,
        row: &CharacterRecord,
        retain_unequipped_pet: bool,
    ) -> Result<Vec<u32>, StoreError> {
        let state = row.state()?;
        let accepted = accepted_ids(&state)?;
        let active = accepted.iter().copied().collect::<BTreeSet<_>>();
        let completed = self
            .effective_completed(row)?
            .into_iter()
            .collect::<BTreeSet<_>>();
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for id in accepted.iter().copied() {
            if completed.contains(&id) || !self.step(id, &active, &completed) || !seen.insert(id) {
                continue;
            }
            if retain_unequipped_pet
                && crate::quest_progress::NativeQuestProgressCatalog::pinned()?.is_pet_step(id)
                || self.character_eligible_state(row, &state, id, &accepted, &completed)?
            {
                out.push(id);
            }
        }
        Ok(out)
    }
    pub fn reconcile_accepted(&self, row: &CharacterRecord) -> Result<CharacterRecord, StoreError> {
        let mut state = row.state()?;
        let original = accepted_ids(&state)?;
        let mut accepted = original.clone();
        let completed = ids(&state, "completed_quests")?
            .into_iter()
            .collect::<BTreeSet<_>>();
        if accepted.contains(&8736)
            && !completed.contains(&8736)
            && let Some(parent) = self.clears.iter().find(|q| q.quest == 8736)
        {
            for id in &parent.required {
                if !accepted.contains(id) && !completed.contains(id) {
                    accepted.push(*id);
                }
            }
        }
        let parents = accepted.clone();
        for id in parents {
            if completed.contains(&id) {
                continue;
            }
            if let Some(parent) = self
                .clears
                .iter()
                .find(|q| q.quest == id && q.sub_type == 2)
                && let Some(&next) = parent.required.iter().find(|q| !completed.contains(q))
                && next != 0
                && !accepted.contains(&next)
            {
                accepted.push(next);
            }
        }
        let mut candidate = row.clone();
        if accepted != original {
            state["accepted_quests"] = serde_json::json!(accepted);
            candidate.state_json = state.to_string();
        }
        let retained = self.effective_accepted(&candidate, true)?;
        if retained != accepted {
            state["accepted_quests"] = serde_json::json!(retained);
            candidate.state_json = state.to_string();
        }
        Ok(candidate)
    }
    pub fn available(
        &self,
        row: &CharacterRecord,
        environment: &QuestEnvironment<'_>,
    ) -> Result<Vec<u32>, StoreError> {
        let state = row.state()?;
        let completed_list = self.effective_completed(row)?;
        let completed = completed_list.iter().copied().collect::<BTreeSet<_>>();
        let accepted_list = accepted_ids(&state)?;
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

impl NativeQuestCatalog {
    /// C31 is not a dungeon-entry assignment. Only verified ordinary manual
    /// grades with no additional session/asset side effects are opened here.
    pub(crate) fn manual_acceptance_scope(&self, id: u32) -> bool {
        // Exact ordinary town-stay title, not generic TitleBook admission.
        if id == 6595 || crate::campaign86::awakening_cost(id) {
            return true;
        }
        self.rows.iter().find(|q|q.id==id).is_some_and(|q|
            matches!(q.grade.as_str(),"`[epic]`"|"`[side]`"|"`[sub]`"|"`[common unique]`")
            && !matches!(q.chain,10|20)
            && q.event==0 && !q.event_only
            && !matches!(id,5654|2636|2941|3273|20737|20738|17000..=17004|8891..=8893|8736..=8746|16001|12435|2670..=2679|4740..=4745|6592..=6594|20698..=20701|12443..=12461|12486..=12497)
        )
    }
    /// C31's ordinary persistence path has no grade restriction. Keep only
    /// handlers with their own unimplemented receipt or location guard closed.
    pub(crate) fn acceptance_plain_scope(&self, id: u32) -> bool {
        self.rows.iter().find(|q|q.id==id).is_some_and(|q|
            q.chain != 10
            && q.event==0 && !q.event_only
            && !matches!(id,5654|2636|2941|3273|20737|20738|17000..=17004|8891..=8893|8736|8744|8746|16001|12435|2670..=2679|4740..=4745|6592..=6594|20698..=20701|12443..=12461|12486..=12497)
        )
    }
    pub(crate) fn knows_quest(&self, id: u32) -> bool {
        self.rows.iter().any(|q| q.id == id)
    }
    pub(crate) fn acceptance_character_eligible(
        &self,
        row: &CharacterRecord,
        id: u32,
    ) -> Result<bool, StoreError> {
        let state = row.state()?;
        let active = accepted_ids(&state)?;
        let done = self.effective_completed(row)?.into_iter().collect();
        Ok(blade_allows(&state, row.level, id)
            && self.character_eligible_state(row, &state, id, &active, &done)?)
    }
    pub(crate) fn accept_conditions(
        &self,
        row: &CharacterRecord,
        id: u32,
        env: &QuestEnvironment<'_>,
    ) -> Result<bool, StoreError> {
        // CanAccept is not the displayed Available list: the original also
        // accepts legal hidden/system tasks, and retains an unknown old active
        // ID. Known active tasks bypass the new offer gates only.
        let state = row.state()?;
        let active_list = accepted_ids(&state)?;
        let active = active_list.iter().copied().collect::<BTreeSet<_>>();
        let done_list = self.effective_completed(row)?;
        let done = done_list.iter().copied().collect::<BTreeSet<_>>();
        if !faction_visible(&state, id, &active_list, &done_list) {
            return Ok(false);
        }
        if (17000..=17004).contains(&id)
            && !(env.sanctuary_week >= 0
                && env.sanctuary_week < 3
                && (!matches!(id, 17001..=17003) || id - 17001 <= env.sanctuary_week as u32))
        {
            return Ok(false);
        }
        let Some(q) = self.rows.iter().find(|q| q.id == id) else {
            return Ok(active.contains(&id));
        };
        if done.contains(&id) || !self.step(id, &active, &done) {
            return Ok(false);
        }
        if active.contains(&id) {
            return Ok(true);
        }
        let title_hidden = q.grade == "`[title]`"
            && matches!(id,6600..=6648|6546..=6548|6555..=6562|6649|6650|6754..=6759|8907..=8912|6713..=6718|6741..=6753|6760|8913|7009|8918|8727|7027|6511|6514|6538);
        let books = ids(&state, "story_books")?;
        if title_hidden
            || q.grade == "`[sub]`" && self.parent(id).is_none()
            || q.event_only
            || q.event != 0 && !env.visible_events.contains(&q.event)
            || q.book_item != 0 && !books.contains(&id)
            || matches!(
                q.grade.as_str(),
                "`[automission]`" | "`[auto daily mission]`"
            )
            || self.daily.contains_key(&id)
            || q.excluded.iter().any(|q| active.contains(q))
            || northmyre(id) && active.iter().copied().any(northmyre)
        {
            return Ok(false);
        }
        let level = i32::from(row.level);
        Ok(level >= q.min
            && (level <= q.max || id == 6250 && done.contains(&3944) && !done.contains(&3989))
            && self.requirements_state(id, &done))
    }
    pub(crate) fn append_accept_steps(&self, active: &mut Vec<u32>, done: &BTreeSet<u32>) {
        if active.contains(&8736)
            && !done.contains(&8736)
            && let Some(parent) = self.clears.iter().find(|q| q.quest == 8736)
        {
            for id in &parent.required {
                if !active.contains(id) && !done.contains(id) {
                    active.push(*id);
                }
            }
        }
        for id in active.clone() {
            if done.contains(&id) {
                continue;
            }
            if let Some(parent) = self
                .clears
                .iter()
                .find(|q| q.quest == id && q.sub_type == 2)
                && let Some(&next) = parent.required.iter().find(|q| !done.contains(q))
                && next != 0
                && !active.contains(&next)
            {
                active.push(next);
            }
        }
    }
    pub(crate) fn next_accept_step(&self, parent: u32, done: &BTreeSet<u32>) -> Option<u32> {
        self.clears
            .iter()
            .find(|q| q.quest == parent && q.sub_type == 2)?
            .required
            .iter()
            .copied()
            .find(|q| !done.contains(q))
    }
}

impl NativeQuestCatalog {
    pub(crate) fn finish_step_allowed(
        &self,
        id: u32,
        active: &BTreeSet<u32>,
        done: &BTreeSet<u32>,
    ) -> bool {
        self.step(id, active, done)
    }
    pub(crate) fn finish_children(&self, id: u32) -> &[u32] {
        self.clears
            .iter()
            .find(|q| q.quest == id)
            .map_or(&[], |q| q.required.as_slice())
    }
    pub(crate) fn story_catch_up_floor(
        &self,
        row: &CharacterRecord,
        id: u32,
    ) -> Result<u8, StoreError> {
        let Some(source) = self.rows.iter().find(|q| q.id == id) else {
            return Ok(0);
        };
        if self.parent(id).is_some()
            || source.grade != "`[epic]`"
            || row.level >= 100
            || (4740..=4745).contains(&id)
        {
            return Ok(0);
        }
        let state = row.state()?;
        let done_list = ids(&state, "completed_quests")?;
        let done = done_list.iter().copied().collect::<BTreeSet<_>>();
        if !done.contains(&id) {
            return Ok(0);
        }
        let active = accepted_ids(&state)?;
        let level = i32::from(row.level);
        let follows = |g: &Vec<u32>| g.contains(&id) && g.iter().all(|q| done.contains(q));
        let mut best = i32::MAX;
        for q in &self.rows {
            if q.grade != "`[epic]`"
                || q.min > 100
                || (4740..=4745).contains(&q.id)
                || done.contains(&q.id)
                || q.max < level
                || q.min > level + 5
                || (!follows(&q.previous)
                    && !q
                        .other_previous
                        .as_ref()
                        .is_some_and(|groups| groups.iter().any(follows)))
                || !self.requirements_state(q.id, &done)
                || q.excluded.iter().any(|i| active.contains(i))
                || !self.eligible(row, &state, q, &active, &done)?
                || !faction_visible(&state, q.id, &active, &done_list)
                || !blade_allows(&state, row.level, q.id)
            {
                continue;
            }
            let floor = match q.id {
                12122 => q.min.max(96),
                3188 => q.min.max(23),
                3524 => q.min.max(65),
                3851 | 3858 | 3859 | 3861 | 3864 | 3875 | 3876 | 3877 | 3881 => q.min.max(86),
                _ => q.min,
            };
            best = best.min(floor);
        }
        Ok(if best > level && best <= 100 {
            best as u8
        } else {
            0
        })
    }
}

mod auto_13050;
