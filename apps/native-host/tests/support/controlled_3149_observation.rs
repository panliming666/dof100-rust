//! Test-only observation of genuine post-controlled ordinary gameplay.
//! Does not construct a role, archive, request, entry or authority.
use dof100_native_host::store::CharacterRecord;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const PARENT: u32 = 3149;
const PRIOR_DONE: [u32; 8] = [3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875];

fn no_pending(state: &Value, key: &str) -> bool {
    state
        .get(key)
        .is_none_or(|v| v.is_null() || v.as_object().is_some_and(|m| m.is_empty()))
}
fn marker(state: &Value) -> i64 {
    state["story_clear_entry"].as_i64().unwrap_or(0)
}
fn receipts(state: &Value) -> BTreeSet<String> {
    state["dungeon_reward_receipts"]
        .as_object()
        .expect("actual receipt object")
        .iter()
        .map(|(key, value)| {
            assert!(value == &Value::Bool(true), "actual canonical truth");
            key.clone()
        })
        .collect()
}
fn canonical_positive<T: std::str::FromStr + ToString>(raw: &str) -> Option<T> {
    let value = raw.parse::<T>().ok()?;
    (!raw.is_empty()
        && raw.bytes().all(|b| b.is_ascii_digit())
        && value.to_string() == raw
        && raw != "0")
        .then_some(value)
}
fn pickup_visit(raw: &str) -> Option<i64> {
    let (visit, ground) = raw.strip_prefix("pickup:")?.split_once(':')?;
    canonical_positive::<u32>(ground)?;
    canonical_positive::<i64>(visit)
}
fn card(entry: i64) -> String {
    format!("card:{entry}")
}
fn active(state: &Value) {
    assert!(state["accepted_quests"] == json!([PARENT]));
    assert!(state["completed_quests"] == json!(PRIOR_DONE));
}
fn ready(state: &Value) -> bool {
    state["wisdom_map_ready"]["3149"] == true
}

pub struct Controlled3149Observation {
    role: u16,
    owner: String,
    prior: i64,
    baseline: BTreeSet<String>,
    observed: BTreeSet<String>,
    current: Option<i64>,
    accepted: bool,
    entered: bool,
    settled: bool,
    claimed: bool,
    handed_in: bool,
}
impl Controlled3149Observation {
    /// Initial state only: isolated synthetic previous archive, explicitly
    /// not natural progression, with no new visit or task progress.
    pub fn controlled_initial(row: &CharacterRecord) -> Self {
        let state = row.state().expect("actual controlled role state");
        assert!(row.job == 9 && row.level >= 11);
        assert!(state["tutorial_finished"] == true);
        assert!(state["accepted_quests"] == json!([]));
        assert!(state["completed_quests"] == json!(PRIOR_DONE));
        assert!(no_pending(&state, "wisdom_map_ready") && no_pending(&state, "npc_quest_ready"));
        assert!(
            no_pending(&state, "pending_story_cards")
                && no_pending(&state, "pending_story_card_mail")
        );
        let prior = marker(&state);
        let baseline = receipts(&state);
        assert!(prior > 0 && baseline.contains(&card(prior)));
        let older = baseline
            .iter()
            .filter_map(|k| k.strip_prefix("card:"))
            .filter_map(canonical_positive::<i64>)
            .filter(|v| *v != prior)
            .collect::<BTreeSet<_>>();
        assert!(older.len() == 3 && older.iter().all(|v| *v < prior));
        let first = *older.first().unwrap();
        assert!(baseline.iter().all(|k| {
            k == &card(prior)
                || older.iter().any(|v| k == &card(*v))
                || pickup_visit(k).is_some_and(|v| v != first && (v == prior || older.contains(&v)))
        }));
        Self {
            role: row.id,
            owner: row.account_id.clone(),
            prior,
            observed: baseline.clone(),
            baseline,
            current: None,
            accepted: false,
            entered: false,
            settled: false,
            claimed: false,
            handed_in: false,
        }
    }
    fn own(&self, row: &CharacterRecord) -> Value {
        assert!(row.id == self.role && row.account_id == self.owner);
        row.state().expect("actual same-role state")
    }
    pub fn accepted(&mut self, row: &CharacterRecord) {
        assert!(!self.accepted && !self.entered);
        let state = self.own(row);
        active(&state);
        assert!(marker(&state) == self.prior && !ready(&state));
        assert!(receipts(&state) == self.baseline);
        assert!(
            no_pending(&state, "pending_story_cards")
                && no_pending(&state, "pending_story_card_mail")
        );
        self.accepted = true;
    }
    /// Only call after actual original successful admission and verified
    /// fatigue/state persistence. The native visit tick is not synthesized.
    pub fn entered(&mut self, row: &CharacterRecord) {
        assert!(self.accepted && !self.entered);
        let state = self.own(row);
        active(&state);
        assert!(marker(&state) == self.prior && !ready(&state));
        assert!(receipts(&state) == self.baseline);
        assert!(
            no_pending(&state, "pending_story_cards")
                && no_pending(&state, "pending_story_card_mail")
        );
        self.entered = true;
    }
    fn observe_current(&mut self, actual: i64) {
        assert!(actual > self.prior);
        if let Some(previous) = self.current {
            assert!(actual == previous);
        }
        self.current = Some(actual);
    }
    /// One successful normal ground claim adds one actual receipt and
    /// reveals the new visit tick from that persisted receipt only.
    pub fn pickup(&mut self, row: &CharacterRecord) {
        assert!(self.entered && !self.settled);
        let state = self.own(row);
        active(&state);
        let next = receipts(&state);
        assert!(self.observed.is_subset(&next) && next.len() == self.observed.len() + 1);
        let one = next
            .difference(&self.observed)
            .next()
            .expect("one actual new pickup fact");
        self.observe_current(pickup_visit(one).expect("actual pickup visit"));
        assert!(
            no_pending(&state, "pending_story_cards")
                && no_pending(&state, "pending_story_card_mail")
        );
        self.observed = next;
    }
    pub fn rejected_or_duplicate(&self, row: &CharacterRecord) {
        assert!(receipts(&self.own(row)) == self.observed);
    }
    pub fn settled(&mut self, row: &CharacterRecord) {
        assert!(self.entered && !self.settled);
        let state = self.own(row);
        active(&state);
        self.observe_current(marker(&state));
        let current = self.current.unwrap();
        assert!(ready(&state) && receipts(&state) == self.observed);
        let pending = state["pending_story_cards"]
            .as_object()
            .expect("one actual reservation");
        assert!(pending.len() == 1 && pending.contains_key(&card(current)));
        assert!(no_pending(&state, "pending_story_card_mail"));
        self.settled = true;
    }
    pub fn card_and_return(&mut self, row: &CharacterRecord) {
        assert!(self.settled && !self.claimed);
        let state = self.own(row);
        active(&state);
        let current = self.current.unwrap();
        assert!(marker(&state) == current && ready(&state));
        let mut expected = self.observed.clone();
        assert!(expected.insert(card(current)));
        assert!(receipts(&state) == expected);
        assert!(
            no_pending(&state, "pending_story_cards")
                && no_pending(&state, "pending_story_card_mail")
        );
        self.observed = expected;
        self.claimed = true;
    }
    pub fn handed_in(&mut self, row: &CharacterRecord) {
        assert!(self.claimed && !self.handed_in);
        let state = self.own(row);
        assert!(state["accepted_quests"] == json!([]));
        assert!(
            state["completed_quests"]
                == json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875, 3149])
        );
        assert!(marker(&state) == self.current.unwrap() && receipts(&state) == self.observed);
        assert!(no_pending(&state, "wisdom_map_ready") && no_pending(&state, "npc_quest_ready"));
        assert!(
            no_pending(&state, "pending_story_cards")
                && no_pending(&state, "pending_story_card_mail")
        );
        self.handed_in = true;
    }
    /// Observe only actual ordinary 3150 acceptance and subsequent reselect
    /// after this same owner had physically claimed and handed in 3149.
    /// This cannot produce a new entry or a current receipt.
    pub fn next_accepted(&self, row: &CharacterRecord) {
        assert!(self.claimed && self.handed_in && row.level >= 13);
        let state = self.own(row);
        assert!(state["accepted_quests"] == json!([3150]));
        assert!(
            state["completed_quests"]
                == json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875, 3149])
        );
        assert!(marker(&state) == self.current.unwrap() && receipts(&state) == self.observed);
        for field in [
            "wisdom_map_ready",
            "npc_quest_ready",
            "pending_story_cards",
            "pending_story_card_mail",
        ] {
            assert!(no_pending(&state, field));
        }
    }
    pub fn reselected(&self, row: &CharacterRecord) {
        assert!(self.claimed);
        let state = self.own(row);
        assert!(marker(&state) == self.current.unwrap() && receipts(&state) == self.observed);
        assert!(
            no_pending(&state, "pending_story_cards")
                && no_pending(&state, "pending_story_card_mail")
        );
        if self.handed_in {
            assert!(state["accepted_quests"] == json!([]));
            assert!(
                state["completed_quests"]
                    == json!([3145, 4873, 3157, 3054, 3146, 3147, 3148, 4875, 3149])
            );
            assert!(no_pending(&state, "wisdom_map_ready"));
        } else {
            active(&state);
            assert!(ready(&state));
        }
    }
}
