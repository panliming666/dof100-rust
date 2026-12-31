//! Original fd72 manual past quest preview only. No completion, inventory
//! transfer, scene flags, or C1449 publication is admitted here.
use crate::{
    quests::{NativeQuestCatalog, accepted_ids, blade_allows, ids, northmyre},
    store::{CharacterRecord, StoreError},
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    sync::OnceLock,
};

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Definition {
    id: u32,
    level: i32,
    job: String,
    grow: i32,
    awakening: i32,
    epic: bool,
    parent: u32,
    children: Vec<u32>,
    required: Vec<Vec<u32>>,
    collisions: Vec<u32>,
    targets: Vec<Vec<i32>>,
    non_targets: Vec<Vec<i32>>,
    answers: Vec<Vec<i32>>,
}

struct Catalog {
    rows: Vec<Definition>,
    by_id: BTreeMap<u32, usize>,
}

static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();

fn catalog() -> Result<&'static Catalog, StoreError> {
    DATA.get_or_init(|| {
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(
            &include_bytes!("../resources/native-entry/past-quests-fd72.json.gz")[..],
        )
        .take(253149)
        .read_to_end(&mut bytes)
        .map_err(|_| StoreError::InvalidRecord)?;
        if bytes.len() != 253148 {
            return Err(StoreError::InvalidRecord);
        }
        let rows: Vec<Definition> =
            serde_json::from_slice(&bytes).map_err(|_| StoreError::InvalidRecord)?;
        let by_id: BTreeMap<_, _> = rows.iter().enumerate().map(|(i, q)| (q.id, i)).collect();
        if rows.len() != 1022 || by_id.len() != rows.len() {
            return Err(StoreError::InvalidRecord);
        }
        Ok(Catalog { rows, by_id })
    })
    .as_ref()
    .map_err(|e| *e)
}

struct Planner<'a> {
    data: &'a Catalog,
    eligible: BTreeSet<u32>,
    active: BTreeSet<u32>,
    before: BTreeSet<u32>,
}

impl Planner<'_> {
    fn tree(
        &self,
        q: &Definition,
        flags: &BTreeSet<u32>,
        pending: &mut BTreeSet<u32>,
        visiting: &mut BTreeSet<u32>,
    ) -> bool {
        if northmyre(q.id)
            && (flags.iter().copied().any(northmyre)
                || pending.iter().copied().any(northmyre)
                || self
                    .active
                    .iter()
                    .copied()
                    .any(|id| id != q.id && northmyre(id)))
        {
            return false;
        }
        if (3870..=3874).contains(&q.id)
            || !self.eligible.contains(&q.id)
            || !q.answers.is_empty()
            || !visiting.insert(q.id)
            || q.collisions
                .iter()
                .any(|id| flags.contains(id) || pending.contains(id) || self.active.contains(id))
            || (!q.required.is_empty()
                && !q.required.iter().any(|g| {
                    !g.is_empty()
                        && g.iter()
                            .all(|id| flags.contains(id) || pending.contains(id))
                }))
        {
            return false;
        }
        for id in &q.children {
            if flags.contains(id) || pending.contains(id) {
                continue;
            }
            let Some(&index) = self.data.by_id.get(id) else {
                return false;
            };
            let child = &self.data.rows[index];
            if child.parent != q.id || !self.tree(child, flags, pending, visiting) {
                return false;
            }
        }
        visiting.remove(&q.id);
        pending.insert(q.id);
        true
    }

    fn plan(&self) -> Vec<u32> {
        let mut flags = self.before.clone();
        loop {
            let mut changed = false;
            // Preserve original resource order, including overlapping alternatives.
            for q in &self.data.rows {
                if flags.contains(&q.id)
                    || (q.parent != 0 && !flags.contains(&q.parent))
                    || (!q.epic && q.parent == 0)
                {
                    continue;
                }
                let mut pending = BTreeSet::new();
                if self.tree(q, &flags, &mut pending, &mut BTreeSet::new()) {
                    changed |= !pending.is_empty();
                    flags.extend(pending);
                }
            }
            if !changed {
                break;
            }
        }
        flags.difference(&self.before).copied().collect()
    }
}

fn character_matches(q: &Definition, row: &CharacterRecord, branch: i32, stage: i32) -> bool {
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
    (q.targets.is_empty() || q.targets.iter().any(target))
        && !q.non_targets.iter().any(target)
        && (q.job.is_empty()
            || q.job == "all"
            || JOBS.get(usize::from(row.job)).is_some_and(|j| *j == q.job))
        && (q.grow < 0 || q.grow == branch)
        && (q.awakening < 0 || q.awakening == stage)
}

pub(crate) fn plan(row: &CharacterRecord) -> Result<Vec<u32>, StoreError> {
    let data = catalog()?;
    let quests = NativeQuestCatalog::pinned()?;
    let state = row.state()?;
    let completed = ids(&state, "completed_quests")?
        .into_iter()
        .collect::<BTreeSet<_>>();
    let accepted = accepted_ids(&state)?;
    let mut grow = state
        .get("grow_type")
        .map_or(Some(0), Value::as_u64)
        .and_then(|n| u8::try_from(n).ok())
        .ok_or(StoreError::InvalidRecord)?;
    if matches!(row.job, 9 | 10) && grow & 15 == 1 {
        grow &= 0xf0;
    }
    let (branch, stage) = (i32::from(grow & 15), i32::from(grow >> 4));
    let mut eligible = BTreeSet::new();
    for q in &data.rows {
        if q.level >= i32::from(row.level)
            || (4741..=4745).contains(&q.id)
            || quests.awakening(q.id) != 0
            || !blade_allows(&state, row.level, q.id)
        {
            continue;
        }
        let matches = if northmyre(q.id) {
            quests.character_eligible_state(row, &state, q.id, &accepted, &completed)?
        } else {
            character_matches(q, row, branch, stage)
        };
        if matches {
            eligible.insert(q.id);
        }
    }
    Ok(Planner {
        data,
        eligible,
        active: accepted.into_iter().collect(),
        before: completed,
    }
    .plan())
}

/// Source RetainedActive uses the original before-row character matches
/// and the resulting completed set only for collision and answer alternatives.
pub(crate) fn retained_active(
    row: &CharacterRecord,
    done: &BTreeSet<u32>,
) -> Result<Vec<u32>, StoreError> {
    let data = catalog()?;
    let quests = NativeQuestCatalog::pinned()?;
    let state = row.state()?;
    let before = ids(&state, "completed_quests")?
        .into_iter()
        .collect::<BTreeSet<_>>();
    let accepted = accepted_ids(&state)?;
    let mut grow = state
        .get("grow_type")
        .map_or(Some(0), Value::as_u64)
        .and_then(|n| u8::try_from(n).ok())
        .ok_or(StoreError::InvalidRecord)?;
    if matches!(row.job, 9 | 10) && grow & 15 == 1 {
        grow &= 0xf0;
    }
    let (branch, stage) = (i32::from(grow & 15), i32::from(grow >> 4));
    let mut result = Vec::new();
    for id in accepted.iter().copied() {
        if done.contains(&id) || result.contains(&id) {
            continue;
        }
        if let Some(&index) = data.by_id.get(&id) {
            let q = &data.rows[index];
            let matches = if northmyre(id) {
                quests.character_eligible_state(row, &state, id, &accepted, &before)?
            } else {
                character_matches(q, row, branch, stage)
            };
            if !matches
                || q.collisions.iter().any(|q| done.contains(q))
                || q.answers.iter().any(|a| {
                    a.len() == 2
                        && data.rows.iter().any(|d| {
                            done.contains(&d.id)
                                && d.answers
                                    .iter()
                                    .any(|b| b.len() == 2 && a[0] == b[0] && a[1] != b[1])
                        })
                })
            {
                continue;
            }
        }
        if !quests.parent_id(id).is_some_and(|p| done.contains(&p)) {
            result.push(id);
        }
    }
    if result.contains(&8736) && !done.contains(&8736) {
        for trial in quests.required_subs(8736) {
            if !result.contains(trial) && !done.contains(trial) {
                result.push(*trial);
            }
        }
    }
    for parent in result.clone() {
        if done.contains(&parent) {
            continue;
        }
        if let Some(step) = quests
            .all_steps(parent)
            .iter()
            .find(|step| !done.contains(step))
            && !result.contains(step)
        {
            result.push(*step);
        }
    }
    Ok(result)
}

pub(crate) fn preview(
    row: Option<&CharacterRecord>,
    current: bool,
    phase: &str,
    body: &[u8],
) -> &'static [u8] {
    const DENIED: &[u8] = &[0, 7, 0];
    let Some(row) = row.filter(|r| current && phase == "Town" && r.level >= 17 && body == [0; 4])
    else {
        return DENIED;
    };
    // Do not publish plan contents; original only acknowledges preview.
    if plan(row).is_ok() { &[1] } else { DENIED }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn owner(level: u8) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "synthetic-owner".into(),
            slot: 0,
            name: "preview".into(),
            level,
            job: 0,
            state_json: serde_json::json!({"level":level,"grow_type":0,"accepted_quests":[],"completed_quests":[]}).to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        }
    }
    #[test]
    fn source_rule_partial_plan_never_completes_faction_or_communicator() {
        let row = owner(96);
        let before = row.clone();
        let planned = plan(&row).unwrap();
        assert!(planned.contains(&3868));
        assert!(
            !planned
                .iter()
                .any(|id| (3870..=3874).contains(id) || matches!(id, 12121 | 12122))
        );
        assert!(planned.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(row, before);
    }
    // The exact source actual #512 oracle computes both plans on its
    // genuinely selected original role; its second snapshot is read-only
    // evidence, not a native grant/entry fixture.
    #[test]
    #[ignore = "private exact original generated source preview plans"]
    fn original_source_preview_plan_vectors() {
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
        assert_eq!(source["ControlledLevelOnly"], true);
        let observations = source["PreviewPlans"].as_array().unwrap();
        assert_eq!(observations.len(), 2);
        for (observation, label) in observations.iter().zip(["partial-preview", "past-preview"]) {
            assert_eq!(observation["Label"], label);
            let case = source["Cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["Label"] == label)
                .unwrap();
            assert_eq!(case["Opcode"], 1422);
            assert_eq!(case["Saved"], false);
            assert!(case["Before"] == case["After"], "source read-only preview");
            let row: CharacterRecord =
                serde_json::from_str(case["Before"]["Characters"][0].as_str().unwrap()).unwrap();
            assert_eq!(row.account_id, source["Owner"].as_str().unwrap());
            let expected: Vec<u32> = serde_json::from_value(observation["Ids"].clone()).unwrap();
            let actual = plan(&row).unwrap();
            assert!(actual == expected, "original exact sorted plan mismatch");
        }
        println!("MANUAL_PAST_PLAN_PASS vectors=2 exact=1 mutable=0");
    }
    #[test]
    fn exact_preview_admission_is_read_only() {
        let row = owner(96);
        assert_eq!(preview(Some(&row), true, "Town", &[0; 4]), &[1]);
        assert_eq!(preview(Some(&row), false, "Town", &[0; 4]), &[0, 7, 0]);
        assert_eq!(preview(Some(&row), true, "Dungeon", &[0; 4]), &[0, 7, 0]);
        assert_eq!(preview(None, true, "Town", &[0; 4]), &[0, 7, 0]);
        assert_eq!(preview(Some(&owner(16)), true, "Town", &[0; 4]), &[0, 7, 0]);
        assert_eq!(preview(Some(&row), true, "Town", &[0, 0, 0, 1]), &[0, 7, 0]);
        assert_eq!(preview(Some(&row), true, "Town", &[]), &[0, 7, 0]);
    }

    // Runs only after the real normal Lv18 same-owner C1422 test, against
    // its unique generated isolated schema. No source or native row is imported.
    #[test]
    #[ignore = "requires successful actual natural Lv18 preview on isolated database"]
    fn actual_natural18_preview_plan_readonly() {
        use mysql::{Conn, OptsBuilder, prelude::Queryable};
        let required = |name| std::env::var(name).expect("missing isolated environment");
        let temporary = |value: &str, prefix: &str, length: usize| {
            value.strip_prefix(prefix).is_some_and(|v| {
                v.len() == length
                    && v.bytes()
                        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            })
        };
        let database = required("NATURAL_PREFLIGHT_RUST_DATABASE");
        let user = required("NATURAL_PREFLIGHT_SQL_USER");
        let password = required("NATURAL_PREFLIGHT_SQL_PASSWORD");
        let owner = required("NATURAL_PREFLIGHT_OWNER");
        assert!(
            database
                .strip_prefix("dnf100_natural_rust_")
                .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        );
        assert!(
            temporary(&user, "cn100_audit_", 12)
                && temporary(&password, "", 48)
                && temporary(&owner, "natural_", 8)
        );
        let source: Value = serde_json::from_slice(
            &std::fs::read(required("NATURAL_PREFLIGHT_SOURCE_JSON")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        assert_eq!(source["RustCommit"], required("RUST_COMMIT"));
        let summary = &source["Natural18"];
        assert_eq!(summary["ActualRounds"], 5);
        assert_eq!(summary["ReachedNatural18"], true);
        assert_eq!(summary["FinalLevel"], 18);
        assert_eq!(summary["FinalExp"], 733385);
        assert_eq!(summary["FinalFatigue"], 145);
        let source_preview = &source["Preview"];
        assert_eq!(source_preview["ActualPreview"], true);
        assert_eq!(source_preview["ActualRepeat"], true);
        assert_eq!(source_preview["ZeroWrite"], true);
        assert_eq!(source_preview["PlanCount"], 25);
        assert_eq!(source_preview["SkyPrerequisitesPlanned"], true);
        let expected: Vec<u32> = source_preview["Plan"]
            .as_array()
            .expect("actual source plan")
            .iter()
            .map(|id| u32::try_from(id.as_u64().unwrap()).unwrap())
            .collect();
        assert!(expected.len() == 25 && expected.windows(2).all(|p| p[0] < p[1]));
        let mut sql = Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(database))
                .user(Some(user))
                .pass(Some(password)),
        )
        .unwrap_or_else(|_| panic!("isolated database unavailable"));
        sql.query_drop("START TRANSACTION READ ONLY")
            .unwrap_or_else(|_| panic!("read-only transaction unavailable"));
        let account_count: Option<u64> = sql
            .query_first("SELECT COUNT(*) FROM cn100_accounts")
            .unwrap_or_else(|_| panic!("isolated account count unavailable"));
        let own_count: Option<u64> = sql
            .exec_first(
                "SELECT COUNT(*) FROM cn100_accounts WHERE account_id=?",
                (&owner,),
            )
            .unwrap_or_else(|_| panic!("isolated owner count unavailable"));
        let character_count: Option<u64> = sql
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .unwrap_or_else(|_| panic!("isolated character count unavailable"));
        assert!(account_count == Some(1) && own_count == Some(1) && character_count == Some(1));
        let rows: Vec<(u16, String)> = sql
            .exec(
                "SELECT character_id,snapshot_json FROM cn100_characters WHERE account_id=? ORDER BY ordinal_value,character_id",
                (&owner,),
            )
            .unwrap_or_else(|_| panic!("isolated owner row unavailable"));
        assert_eq!(rows.len(), 1);
        let row: CharacterRecord = serde_json::from_str(&rows[0].1)
            .unwrap_or_else(|_| panic!("invalid isolated owner row"));
        assert!(row.account_id == owner && row.id == rows[0].0 && row.job == 9 && row.level == 18);
        let state = row.state().expect("actual row state");
        assert_eq!(state["exp"], summary["FinalExp"]);
        assert_eq!(state["tutorial_finished"], true);
        assert_eq!(state.get("grow_type").map_or(0, |v| v.as_u64().unwrap()), 0);
        assert!(
            state["accepted_quests"]
                .as_array()
                .is_some_and(Vec::is_empty)
        );
        assert!(state["completed_quests"] == serde_json::json!([3145]));
        let now = i64::try_from(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        )
        .unwrap();
        let normalized =
            crate::daily_fatigue::normalize_fatigue(&state, now).expect("actual readable fatigue");
        assert_eq!(normalized["fatigue"], summary["FinalFatigue"]);
        let observed = plan(&row).expect("actual native read-only plan");
        assert!(
            observed == expected,
            "exact native/source plan set mismatch"
        );
        sql.query_drop("ROLLBACK")
            .unwrap_or_else(|_| panic!("read-only transaction close failed"));
        println!(
            "NATIVE_NATURAL18_PAST_PLAN_PASS plan-count=25 exact-source-set=1 read-only=1 no-task-submit=true"
        );
    }
}
