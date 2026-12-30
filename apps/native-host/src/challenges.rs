//! Original challenge roster observations and owner/visitor notifications.
//! No claims, item grants, currency credit or persisted write occurs here.
use crate::{
    adventure::NativeAdventureProfile,
    adventure_account::{ChallengeLedger, normalized_account},
    arad_catalog::AradCatalog,
    arad_state::AradAccountState,
    store::{NativeAccountSnapshot, StoreError},
};
use dof100_domain::{FatigueDay, native_adventure_mastery_level_display::observe_mastery_level};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

static PINNED: OnceLock<Result<ChallengeCatalog, StoreError>> = OnceLock::new();
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ChallengeCatalog {
    schema: u32,
    source: String,
    branch: String,
    commit: String,
    rules: Vec<Rule>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Rule {
    id: i32,
    category: i32,
    kind: String,
    goal: i32,
    main: i32,
    sub: i32,
    conditions: Vec<i32>,
    requires: Vec<i32>,
    item: i32,
    emotion: i32,
}
pub struct RefreshedChallenges {
    pub account: Value,
    pub changed: bool,
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn int(value: &Value, key: &str) -> Result<i32, StoreError> {
    value
        .get(key)
        .map_or(Some(0), Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .ok_or_else(invalid)
}
fn tab(category: i32) -> Result<u8, StoreError> {
    match category {
        1001..=1018 => Ok(1),
        2001..=2026 | 10000 | 10001 => Ok(2),
        3001..=3018 => Ok(3),
        4001..=4022 => Ok(4),
        _ => Err(invalid()),
    }
}
fn ledger(data: &Value) -> Result<ChallengeLedger, StoreError> {
    ChallengeLedger::read_native(
        data.get("ChallengeState")
            .map_or(Some(""), Value::as_str)
            .ok_or_else(invalid)?,
    )
}
fn enabled(state: &ChallengeLedger, rule: &Rule) -> bool {
    !state.finished.contains_key(&rule.id)
        && rule
            .requires
            .iter()
            .all(|id| state.finished.contains_key(id))
}
fn observe(state: &mut ChallengeLedger, rule: &Rule, value: i32, at: i32) -> bool {
    enabled(state, rule) && state.observe(rule.id, rule.goal, value, at)
}
fn remember(state: &mut ChallengeLedger, rule: &Rule, key: i32, at: i32) -> bool {
    if !enabled(state, rule) {
        return false;
    }
    let distinct = state.distinct.entry(rule.id).or_default();
    if !distinct.insert(key) {
        return false;
    }
    let count = distinct.len();
    state.observe(rule.id, rule.goal, count.min(i32::MAX as usize) as i32, at);
    true
}
impl ChallengeCatalog {
    /// One kind-0 draw can add at most one distinct mercenary type. The
    /// caller does not yet implement a newly earned challenge reward, so
    /// exclude any possible completion before drawing either random number.
    /// This deliberately avoids making admission depend on the RNG result.
    pub(crate) fn single_recruit_without_new_completion(
        &self,
        data: &Value,
    ) -> Result<bool, StoreError> {
        let state = ledger(data)?;
        Ok(!self.rules.iter().any(|rule| {
            rule.kind == "arad adventure mercenary pick"
                && enabled(&state, rule)
                && state
                    .distinct
                    .get(&rule.id)
                    .map_or(0, BTreeSet::len)
                    .saturating_add(1)
                    >= rule.goal.max(0) as usize
        }))
    }

    /// Original WithAradChallenges(... mercenaries: roster.Mercenaries)
    /// runs inside the paid account write, separately from the later profile
    /// refresh. Do not credit duplicates, grade4, or the player's own heroes.
    pub(crate) fn observe_recruit_only(
        &self,
        data: &Value,
        roster: &[crate::arad_state::AradUnit],
        catalog: &AradCatalog,
        now: i64,
    ) -> Result<Value, StoreError> {
        let original = data["ChallengeState"].as_str().ok_or_else(invalid)?;
        let mut state = ledger(data)?;
        let at = i32::try_from(now).map_err(|_| invalid())?;
        let mut appends: Vec<(i32, i32)> = Vec::new();
        for rule in &self.rules {
            if rule.kind != "arad adventure mercenary pick" {
                continue;
            }
            for unit in roster {
                if unit.id > 0
                    && unit.grade == rule.main + 1
                    && (1..=3).contains(&unit.grade)
                    && let Some(actor) = catalog.template(unit)
                {
                    let key = actor.job * 16 + actor.grow;
                    if remember(&mut state, rule, key, at) {
                        appends.push((rule.id, key));
                    }
                }
            }
        }
        if appends.is_empty() {
            return Ok(data.clone());
        }
        // C# Dictionary/HashSet enumeration preserves the existing insertion
        // order and appends recruits in original roster order. The generic
        // Rust BTreeSet representation is useful for membership, but must not
        // reorder these nested persisted arrays as a side effect of a draw.
        let raw: Value = if original.is_empty() {
            json!({})
        } else {
            serde_json::from_str(original).map_err(|_| invalid())?
        };
        let ordered: Value =
            serde_json::from_str(&state.serialize_with_order(original)?).map_err(|_| invalid())?;
        let mut encoded = serde_json::to_value(&state).map_err(|_| invalid())?;
        encoded["Counts"] = ordered["Counts"].clone();
        encoded["Finished"] = ordered["Finished"].clone();
        fn ordered_set(
            raw: Option<&Value>,
            expected: &BTreeSet<i32>,
            tail: &[i32],
        ) -> Result<Value, StoreError> {
            let mut seen = BTreeSet::new();
            let mut values = Vec::new();
            if let Some(raw) = raw {
                for value in raw.as_array().ok_or_else(invalid)? {
                    let n = value
                        .as_i64()
                        .and_then(|n| i32::try_from(n).ok())
                        .ok_or_else(invalid)?;
                    if expected.contains(&n) && seen.insert(n) {
                        values.push(n);
                    }
                }
            }
            for &n in tail {
                if expected.contains(&n) && seen.insert(n) {
                    values.push(n);
                }
            }
            // Any prior value not observed in its serialized source shape is
            // malformed; do not fabricate an insertion order.
            if &seen != expected {
                return Err(invalid());
            }
            Ok(json!(values))
        }
        fn ordered_map(
            raw: Option<&Value>,
            expected: &BTreeMap<i32, BTreeSet<i32>>,
            appends: &[(i32, i32)],
        ) -> Result<Value, StoreError> {
            let mut out = serde_json::Map::new();
            if let Some(raw) = raw {
                for (key, values) in raw.as_object().ok_or_else(invalid)? {
                    let id = key.parse::<i32>().map_err(|_| invalid())?;
                    let set = expected.get(&id).ok_or_else(invalid)?;
                    let tail: Vec<_> = appends
                        .iter()
                        .filter(|(k, _)| *k == id)
                        .map(|(_, n)| *n)
                        .collect();
                    out.insert(id.to_string(), ordered_set(Some(values), set, &tail)?);
                }
            }
            for (id, _) in appends {
                let key = id.to_string();
                if out.contains_key(&key) {
                    continue;
                }
                let set = expected.get(id).ok_or_else(invalid)?;
                let tail: Vec<_> = appends
                    .iter()
                    .filter(|(k, _)| k == id)
                    .map(|(_, n)| *n)
                    .collect();
                out.insert(key, ordered_set(None, set, &tail)?);
            }
            if out.len() != expected.len() {
                return Err(invalid());
            }
            Ok(Value::Object(out))
        }
        encoded["Claimed"] = ordered_set(raw.get("Claimed"), &state.claimed, &[])?;
        encoded["Distinct"] = ordered_map(raw.get("Distinct"), &state.distinct, &appends)?;
        encoded["GatheringTeams"] =
            ordered_map(raw.get("GatheringTeams"), &state.gathering_teams, &[])?;
        let mut next = data.clone();
        next["ChallengeState"] = json!(encoded.to_string());
        Ok(next)
    }

    /// Wisdom's ordinary clear is neither a raid nor a special run. Only the
    /// original recommended/specific clear switch arms can apply here.
    pub(crate) fn wisdom_clear(
        &self,
        account: &Value,
        difficulty: u8,
        level: u8,
        now: i64,
    ) -> Result<Value, StoreError> {
        let text = account
            .get("ChallengeState")
            .filter(|v| !v.is_null())
            .map_or(Some(""), Value::as_str)
            .ok_or_else(invalid)?;
        let mut state = ChallengeLedger::read_native(text)?;
        let mut encoded: Value = if text.is_empty() {
            json!({})
        } else {
            serde_json::from_str(text).map_err(|_| invalid())?
        };
        if encoded.is_null() {
            encoded = json!({});
        }
        let mut counts = encoded
            .get("Counts")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut finished = encoded
            .get("Finished")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let recommended = (96..=100).contains(&level);
        let at = i32::try_from(now).map_err(|_| invalid())?;
        let mut ledger_changed = false;
        for rule in &self.rules {
            let applies = match rule.kind.as_str() {
                "profer dungeon clear" => recommended,
                "specific dungeon clear" => {
                    (rule.sub < 0 || rule.sub == i32::from(difficulty))
                        && rule.conditions.contains(&100000151)
                }
                _ => false,
            };
            if !applies {
                continue;
            }
            let prior = state.counts.get(&rule.id).copied().unwrap_or(0);
            let next = (i64::from(prior) + 1).min(i64::from(rule.goal)) as i32;
            if observe(&mut state, rule, next, at) {
                ledger_changed = true;
                let key = rule.id.to_string();
                if let Some(value) = state.counts.get(&rule.id) {
                    counts.insert(key.clone(), json!(value));
                } else {
                    counts.remove(&key);
                }
                if let Some(value) = state.finished.get(&rule.id) {
                    finished.insert(key, json!(value));
                }
            }
        }
        let mut next = account.clone();
        let record = next
            .get_mut("Record")
            .and_then(Value::as_object_mut)
            .ok_or_else(invalid)?;
        let old = record
            .get("Recommended")
            .map_or(Some(0), Value::as_i64)
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(invalid)?;
        if recommended && old < i32::MAX {
            record.insert("Recommended".to_owned(), json!(old + 1));
        }
        if ledger_changed {
            let defaults = serde_json::to_value(&state).map_err(|_| invalid())?;
            let fields = encoded.as_object_mut().ok_or_else(invalid)?;
            for (key, value) in defaults.as_object().ok_or_else(invalid)? {
                fields.entry(key.clone()).or_insert_with(|| value.clone());
            }
            encoded["Counts"] = Value::Object(counts);
            encoded["Finished"] = Value::Object(finished);
            next["ChallengeState"] = json!(encoded.to_string());
        }
        Ok(next)
    }
    /// Original CommitDungeonGold income fact. Credit only the newly awarded
    /// amount; a receipt replay and an existing wallet are not income.
    pub fn gain_gold(&self, account: &Value, amount: i32, now: i64) -> Result<Value, StoreError> {
        if amount <= 0 {
            return Ok(account.clone());
        }
        let text = account
            .get("ChallengeState")
            .filter(|value| !value.is_null())
            .map_or(Some(""), Value::as_str)
            .ok_or_else(invalid)?;
        let mut state = ChallengeLedger::read_native(text)?;
        let mut encoded: Value = if text.is_empty() {
            json!({})
        } else {
            serde_json::from_str(text).map_err(|_| invalid())?
        };
        if encoded.is_null() {
            encoded = json!({});
        }
        let mut counts = encoded
            .get("Counts")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let mut finished = encoded
            .get("Finished")
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let at = i32::try_from(now).map_err(|_| invalid())?;
        let mut changed = false;
        for rule in self.rules.iter().filter(|rule| rule.kind == "gain gold") {
            let previous = state.counts.get(&rule.id).copied().unwrap_or(0);
            let next = (i64::from(previous) + i64::from(amount)).min(i64::from(rule.goal)) as i32;
            if observe(&mut state, rule, next, at) {
                changed = true;
                let key = rule.id.to_string();
                if let Some(value) = state.counts.get(&rule.id) {
                    counts.insert(key.clone(), json!(value));
                } else {
                    counts.remove(&key);
                }
                if let Some(value) = state.finished.get(&rule.id) {
                    finished.insert(key, json!(value));
                }
            }
        }
        let mut next = account.clone();
        if changed {
            // Dictionary updates retain insertion order in the original JSON
            // string. Keep unrelated saved maps/arrays byte-order stable too.
            let defaults = serde_json::to_value(&state).map_err(|_| invalid())?;
            let fields = encoded.as_object_mut().ok_or_else(invalid)?;
            for (key, value) in defaults.as_object().ok_or_else(invalid)? {
                fields.entry(key.clone()).or_insert_with(|| value.clone());
            }
            encoded["Counts"] = Value::Object(counts);
            encoded["Finished"] = Value::Object(finished);
            next["ChallengeState"] = json!(encoded.to_string());
        }
        Ok(next)
    }
    pub fn pinned() -> Result<&'static Self, StoreError> {
        PINNED
            .get_or_init(|| {
                Self::from_source_json(include_bytes!(
                    "../resources/native-entry/challenge-rules.json"
                ))
            })
            .as_ref()
            .map_err(|e| *e)
    }
    pub fn from_source_json(bytes: &[u8]) -> Result<Self, StoreError> {
        if bytes.len() > 1_048_576 {
            return Err(invalid());
        }
        let value: Self = serde_json::from_slice(bytes).map_err(|_| invalid())?;
        if value.schema != 1
            || value.source != "panliming666/dof100"
            || value.branch != "dev"
            || value.commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || value.rules.len() != 178
            || value
                .rules
                .iter()
                .map(|r| r.id)
                .collect::<BTreeSet<_>>()
                .len()
                != value.rules.len()
            || value.rules.iter().any(|r| {
                r.id <= 0 || r.id > i32::from(i16::MAX) || r.goal < 1 || tab(r.category).is_err()
            })
        {
            return Err(invalid());
        }
        Ok(value)
    }
    pub fn notification1763(&self, data: &Value, visitor: bool) -> Result<Vec<u8>, StoreError> {
        let state = ledger(data)?;
        let mut out = vec![5];
        for current_tab in 1..5 {
            let rules = self
                .rules
                .iter()
                .filter(|r| tab(r.category) == Ok(current_tab))
                .collect::<Vec<_>>();
            out.push(current_tab);
            out.extend(
                i16::try_from(rules.len())
                    .map_err(|_| invalid())?
                    .to_le_bytes(),
            );
            for rule in rules {
                out.extend((rule.id as i16).to_le_bytes());
                if !visitor {
                    out.extend(
                        state
                            .counts
                            .get(&rule.id)
                            .copied()
                            .unwrap_or(0)
                            .to_le_bytes(),
                    );
                }
                out.push(u8::from(state.finished.contains_key(&rule.id)));
            }
        }
        let mut recent = BTreeMap::new();
        for rule in &self.rules {
            if let Some(&date) = state.finished.get(&rule.id) {
                recent
                    .entry(rule.category)
                    .and_modify(|old: &mut i32| *old = (*old).max(date))
                    .or_insert(date);
            }
        }
        let mut recent = recent.into_iter().collect::<Vec<_>>();
        recent.sort_by_key(|&(category, date)| (date, category));
        out.extend(
            i16::try_from(recent.len())
                .map_err(|_| invalid())?
                .to_le_bytes(),
        );
        for (category, _) in recent {
            out.extend(
                i16::try_from(category)
                    .map_err(|_| invalid())?
                    .to_le_bytes(),
            );
        }
        out.extend(int(data, "FeaturedChallenge")?.to_le_bytes());
        Ok(out)
    }
    /// An overview restricted to already claimed challenges cannot assume an
    /// award-free completed row has no persisted claim or runtime effect.
    pub(crate) fn has_unclaimed_completed(&self, data: &Value) -> Result<bool, StoreError> {
        let state = ledger(data)?;
        Ok(self
            .rules
            .iter()
            .any(|rule| state.finished.contains_key(&rule.id) && !state.claimed.contains(&rule.id)))
    }
    /// The five source honor-stone income milestones are display-only:
    /// their original item and emotion are both zero, and source
    /// ChallengeLedger.View treats them as already claimed on completion.
    /// Scope this exception to verified coin operations, not other rewards.
    pub(crate) fn has_unclaimed_outside_coin_milestones(
        &self,
        data: &Value,
    ) -> Result<bool, StoreError> {
        let state = ledger(data)?;
        Ok(self.rules.iter().any(|rule| {
            let expected = match rule.id {
                66 => Some((1000, 1000)),
                67 => Some((2000, 2000)),
                68 => Some((5000, 5000)),
                69 => Some((10000, 10000)),
                70 => Some((20000, 25000)),
                _ => None,
            };
            let known_display_only = expected == Some((rule.goal, rule.main))
                && rule.category == 3007
                && rule.kind == "get honor stone"
                && rule.item == 0
                && rule.emotion == 0
                && rule.sub == -1
                && rule.conditions.is_empty()
                && rule.requires.is_empty();
            state.finished.contains_key(&rule.id)
                && !state.claimed.contains(&rule.id)
                && !known_display_only
        }))
    }
    pub fn has_unclaimed_awards(&self, data: &Value) -> Result<bool, StoreError> {
        let state = ledger(data)?;
        Ok(self.rules.iter().any(|rule| {
            state.finished.contains_key(&rule.id)
                && !state.claimed.contains(&rule.id)
                && (rule.item != 0 || rule.emotion != 0)
        }))
    }
    /// Only the original capsule-cap challenge is admitted by the staged
    /// source emotion-only claim. Other item/emotion grants retain their
    /// existing conservative guard; this is not a generic reward bypass.
    fn capsule_emotion57(rule: &Rule) -> bool {
        rule.id == 57
            && rule.kind == "adventure capsule"
            && rule.goal == 10
            && rule.item == 0
            && rule.emotion == 38
    }
    pub(crate) fn has_unsupported_unclaimed_awards(
        &self,
        data: &Value,
    ) -> Result<bool, StoreError> {
        let state = ledger(data)?;
        Ok(self.rules.iter().any(|rule| {
            state.finished.contains_key(&rule.id)
                && !state.claimed.contains(&rule.id)
                && (rule.item != 0 || rule.emotion != 0)
                && !Self::capsule_emotion57(rule)
        }))
    }

    /// Original CharStore.ClaimAdventureChallenge emotion branch:
    /// completed/unclaimed ledger entry -> independent SaveAdventureData,
    /// no character inventory, no item grant, no Emotes-column rewrite.
    pub(crate) fn claim_capsule_emotion57(
        &self,
        data: &Value,
    ) -> Result<Option<Value>, StoreError> {
        if !self.rules.iter().any(Self::capsule_emotion57) {
            return Err(invalid());
        }
        let mut state = ledger(data)?;
        if !state.finished.contains_key(&57) || !state.claimed.insert(57) {
            return Ok(None);
        }
        let text = data["ChallengeState"].as_str().ok_or_else(invalid)?;
        let mut encoded: Value =
            serde_json::from_str(&state.serialize_with_order(text)?).map_err(|_| invalid())?;
        let claimed = encoded["Claimed"].as_array_mut().ok_or_else(invalid)?;
        // Source HashSet preserves the insertion order of existing distinct
        // claims. Append only the verified 57; never sort/claim other rewards.
        let mut seen = BTreeSet::new();
        claimed.retain(|value| value.as_i64().is_some_and(|id| seen.insert(id)));
        if !claimed.contains(&json!(57)) {
            claimed.push(json!(57));
        }
        let mut next = data.clone();
        next["ChallengeState"] = json!(encoded.to_string());
        Ok(Some(next))
    }

    /// Source AdventureEmotions is a projection of claimed challenge rules,
    /// not an independently persisted Emotes array.
    pub fn claimed_emotions(&self, data: &Value) -> Result<Vec<i32>, StoreError> {
        let state = ledger(data)?;
        let mut emotions = self
            .rules
            .iter()
            .filter(|rule| rule.emotion > 0 && state.claimed.contains(&rule.id))
            .map(|rule| rule.emotion)
            .collect::<Vec<_>>();
        emotions.sort_unstable();
        Ok(emotions)
    }

    pub fn refresh_roster(
        &self,
        snapshot: &NativeAccountSnapshot,
        now: i64,
        arad_catalog: &AradCatalog,
    ) -> Result<RefreshedChallenges, StoreError> {
        if snapshot
            .characters
            .iter()
            .any(|r| r.account_id != snapshot.account.id)
        {
            return Err(invalid());
        }
        let old = snapshot
            .globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&snapshot.account.id));
        let mut data = normalized_account(old, now)?;
        let mut state = ledger(&data)?;
        let at = i32::try_from(now).map_err(|_| invalid())?;
        let today = i32::try_from(FatigueDay::from_unix_seconds(now).ordinal() + 719_162)
            .map_err(|_| invalid())?;
        let profile = NativeAdventureProfile::from_snapshot(snapshot, now)?;
        let arad = data
            .get("AradState")
            .and_then(Value::as_str)
            .filter(|v| !v.is_empty())
            .and_then(|v| AradAccountState::read_native(Some(v)).ok());
        let mut changed = false;
        if let Some(arad) = &arad {
            let campaign = &arad.campaign;
            let settled =
                |id: &i32| campaign.settled_conquests.contains(id) || campaign.cleared.contains(id);
            for rule in &self.rules {
                if state.finished.contains_key(&rule.id) {
                    continue;
                }
                if rule.category == 3014 && rule.kind == "arad adventure multi conquer clear" {
                    for id in &rule.conditions {
                        if settled(id) {
                            changed |= remember(&mut state, rule, *id, at);
                        }
                    }
                } else if matches!(rule.category, 3014 | 3017)
                    && rule.kind == "arad adventure conquer clear"
                    && rule.goal == 1
                    && settled(&rule.main)
                {
                    changed |= observe(&mut state, rule, 1, at);
                } else if rule.kind == "arad adventure dungeon clear"
                    && rule.goal == 1
                    && rule.conditions.len() == 3
                {
                    let (area, floor, mode) =
                        (rule.conditions[0], rule.conditions[1], rule.conditions[2]);
                    if matches!(mode, 0 | 1) {
                        let best = campaign
                            .best
                            .get(&(area + if mode == 1 { 10000 } else { 0 }))
                            .copied()
                            .unwrap_or(0);
                        if floor > 0
                            && best >= floor
                            && arad_catalog.campaign.areas.iter().any(|a| {
                                a.region == area
                                    && a.mode == mode
                                    && best > 0
                                    && (best as usize) <= a.powers.len()
                            })
                        {
                            changed |= observe(&mut state, rule, 1, at);
                        }
                    }
                }
            }
        }
        let rows = &snapshot.characters;
        let capped = rows.iter().filter(|r| r.level == 100).count() as i32;
        let mut mastery = Vec::new();
        let mut raw_states = Vec::new();
        let mut done = Vec::new();
        const COUNTS: [u8; 16] = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];
        for row in rows {
            let raw = row.state()?;
            let grow = raw
                .get("grow_type")
                .map_or(Some(0), Value::as_u64)
                .and_then(|n| u8::try_from(n).ok())
                .ok_or_else(invalid)?;
            let branch = if matches!(row.job, 9 | 10) {
                1
            } else {
                grow & 15
            };
            let eligible = row.level == 100
                && if matches!(row.job, 9 | 10) {
                    grow >> 4 & 7 >= 1
                } else {
                    branch > 0
                        && COUNTS
                            .get(usize::from(row.job))
                            .is_some_and(|&n| branch < n)
                };
            if eligible {
                let exp = data
                    .get("MasteryByCharacter")
                    .filter(|v| !v.is_null())
                    .and_then(|v| v.get(row.id.to_string()))
                    .map_or(Some(0), Value::as_u64)
                    .ok_or_else(invalid)?;
                let level = observe_mastery_level(Some(exp))
                    .map_err(|_| invalid())?
                    .displayed_level;
                mastery.push((i32::from(row.job), i32::from(branch), level as i32));
            }
            let completed = raw
                .get("completed_quests")
                .map(|v| v.as_array().ok_or_else(invalid))
                .transpose()?
                .map(|v| {
                    v.iter()
                        .map(|n| {
                            n.as_u64()
                                .and_then(|n| u32::try_from(n).ok())
                                .ok_or_else(invalid)
                        })
                        .collect::<Result<BTreeSet<_>, _>>()
                })
                .transpose()?
                .unwrap_or_default();
            done.push(completed);
            raw_states.push(raw);
        }
        for rule in &self.rules {
            if state.finished.contains_key(&rule.id) {
                continue;
            }
            let value = match rule.kind.as_str() {
                "evildom war clear" if rule.category == 2008 && rule.main == 3 => Some(
                    if state.gathering_week > 0 && state.gathering_week >= (today - 3) / 7 - 1 {
                        state.gathering_streak
                    } else {
                        0
                    },
                ),
                "arad adventure continuous limit dungeon clear" => {
                    Some(if state.daily_day > 0 && state.daily_day >= today - 1 {
                        state.daily_streak
                    } else {
                        0
                    })
                }
                "arad adventure mercenary pick" => {
                    if let Some(arad) = &arad {
                        for unit in &arad.roster.mercenaries {
                            if unit.id > 0
                                && unit.grade == rule.main + 1
                                && (1..=3).contains(&unit.grade)
                                && let Some(actor) = arad_catalog.template(unit)
                            {
                                changed |=
                                    remember(&mut state, rule, actor.job * 16 + actor.grow, at);
                            }
                        }
                    }
                    None
                }
                "quest clear" => {
                    let mut count = 0;
                    for raw in &raw_states {
                        if let Some(value) = raw
                            .get("challenge_handins")
                            .and_then(|v| v.get(rule.sub.to_string()))
                            && value.as_bool().ok_or_else(invalid)?
                        {
                            count += 1;
                        }
                    }
                    Some(count)
                }
                "create character" => Some(capped),
                "job master" => Some(
                    rule.conditions
                        .iter()
                        .filter(|&&branch| {
                            mastery.iter().any(|&(job, b, level)| {
                                job == rule.main && b == branch && level >= rule.sub
                            })
                        })
                        .count() as i32,
                ),
                "multi job master" => Some(
                    rule.conditions
                        .iter()
                        .filter(|&&job| {
                            mastery
                                .iter()
                                .any(|&(j, _, level)| j == job && level >= rule.sub)
                        })
                        .count() as i32,
                ),
                "charac honor level" => Some(
                    mastery
                        .iter()
                        .filter(|&&(_, _, level)| level >= rule.main)
                        .count() as i32,
                ),
                "get title" => Some(
                    rows.iter()
                        .zip(&done)
                        .filter(|(row, done)| {
                            (rule.category != 2001 || row.level == 100)
                                && rule
                                    .conditions
                                    .iter()
                                    .all(|&id| done.contains(&(id as u32)))
                        })
                        .count() as i32,
                ),
                "expert job master" => {
                    for (row, raw) in rows.iter().zip(&raw_states) {
                        if let Some(job) = raw.get("expert_job").filter(|v| v.is_object())
                            && int(job, "level")? >= rule.main
                        {
                            let generation = int(job, "giveups")?.clamp(0, 255);
                            changed |= remember(
                                &mut state,
                                rule,
                                (i32::from(row.id) << 8) | generation,
                                at,
                            );
                        }
                    }
                    None
                }
                "adventure level" => Some(i32::from(profile.level)),
                "adventure capsule" => Some((profile.capsule / 11_691_495) as i32),
                "continuous login" => Some(int(&data, "LoginDays")?),
                _ => None,
            };
            if let Some(value) = value {
                changed |= observe(&mut state, rule, value, at);
            }
        }
        if changed {
            let original = data
                .get("ChallengeState")
                .map_or(Some(""), Value::as_str)
                .ok_or_else(invalid)?;
            let ordered: Value = serde_json::from_str(&state.serialize_with_order(original)?)
                .map_err(|_| invalid())?;
            let mut encoded = serde_json::to_value(&state).map_err(|_| invalid())?;
            // Keep old Dictionary keys ahead of newly observed rule IDs, while
            // retaining this refresh's complete Distinct and other mutations.
            for name in ["Counts", "Finished"] {
                encoded[name] = ordered[name].clone();
            }
            data["ChallengeState"] = json!(encoded.to_string());
        }
        Ok(RefreshedChallenges {
            account: data,
            changed,
        })
    }
}

#[cfg(test)]
mod coin_display_milestone_tests {
    use super::*;

    #[test]
    fn only_source_display_only_income_milestones_are_exempt() {
        let catalog = ChallengeCatalog::pinned().unwrap();
        let mut state = json!({"Finished":{"66":1,"67":1,"68":1,"69":1,"70":1}});
        let data = json!({"ChallengeState":state.to_string()});
        assert!(catalog.has_unclaimed_completed(&data).unwrap());
        assert!(
            !catalog
                .has_unclaimed_outside_coin_milestones(&data)
                .unwrap()
        );
        state["Finished"]["1"] = json!(1); // unrelated display-only milestone
        let data = json!({"ChallengeState":state.to_string()});
        assert!(
            catalog
                .has_unclaimed_outside_coin_milestones(&data)
                .unwrap()
        );
        state["Finished"].as_object_mut().unwrap().shift_remove("1");
        state["Finished"]["57"] = json!(1); // source capsule emotion reward
        let data = json!({"ChallengeState":state.to_string()});
        assert!(
            catalog
                .has_unclaimed_outside_coin_milestones(&data)
                .unwrap()
        );
    }
}
