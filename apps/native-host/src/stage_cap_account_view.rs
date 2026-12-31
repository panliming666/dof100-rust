//! Product-owned CAP-STG-01/08 stored-document display codec.
//! No database, writer, grant, current-owner proof, or migration authority.
//! Decoding a record is not reconstructing a ReviewedReceipt or AccountProgress.
use dof100_domain::content_stage::ContentStage as Stage;
use dof100_domain::stage_cap_progression::{
    OrdinaryRaid, StageChainSpec, StagePhase, stage_chain_spec,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub const REALM_KEY: &str = "cap/realm/v1";
const KEY_PREFIX: &str = "cap/account/v1/";
const MAX_ACCOUNT_PAYLOAD: usize = 65_536;
const MAX_REALM_PAYLOAD: usize = 4_096;

/// Exact nonsecret indexed account identity, used only as a document locator.
pub fn account_key(owner: &str) -> Option<String> {
    if owner.is_empty() || owner.chars().count() > 128 {
        return None;
    }
    let digest = Sha256::digest(owner.as_bytes());
    Some(format!("{KEY_PREFIX}{digest:x}"))
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct Point {
    seq: u64,
    unix: i64,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct Realm {
    schema_version: u32,
    rule_version: u32,
    release_highest: u8,
}

// Current native account identity is an exact indexed UTF-8 String and role
// identity is u16. The digest is a document locator only, not an identity or secret.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct FameAudit {
    role_id: u16,
    actual: u32,
    at: Point,
    receipt_id: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct InstanceAudit {
    instance_id: String,
    item_id: u32,
    crafting_audit_ref: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct RecoveryAudit {
    role_id: u16,
    at: Point,
    tx_id: String,
    before_inventory_revision: u64,
    after_inventory_revision: u64,
    items: [InstanceAudit; 5],
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct RoundAudit {
    round_id: String,
    raid: String,
    role_id: u16,
    started: Point,
    settled: Point,
    receipt_id: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct FinalAudit {
    round: RoundAudit,
    accepted_receipt_id: String,
    opening_fame: FameAudit,
    settlement_fame: FameAudit,
    participant_history_ref: String,
}

// Option values are explicitly null or present in the v1 document; a missing
// key is not silently interpreted as a canonical empty chain.
fn required_option<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct Chain {
    #[serde(deserialize_with = "required_option")]
    fame: Option<FameAudit>,
    #[serde(deserialize_with = "required_option")]
    recovery: Option<RecoveryAudit>,
    rounds: Vec<RoundAudit>,
    #[serde(deserialize_with = "required_option")]
    final_since: Option<Point>,
    #[serde(deserialize_with = "required_option")]
    accepted: Option<FameAudit>,
    #[serde(deserialize_with = "required_option")]
    final_round: Option<FinalAudit>,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize))]
#[serde(deny_unknown_fields)]
struct AccountState {
    schema_version: u32,
    rule_version: u32,
    owner_id: String,
    chain86: Chain,
    chain90: Chain,
}

fn raid_name(rule: StageChainSpec) -> &'static str {
    match rule.ordinary_raid() {
        OrdinaryRaid::Anton => "anton_normal",
        OrdinaryRaid::Luke => "luke_normal",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainView {
    stage: Stage,
    task_ids: [u32; 5],
    phase: StagePhase,
    recovered: bool,
    completed_rounds: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub struct AccountView {
    revision: i64,
    realm_revision: i64,
    // Qualification/open values are display only. No authorization API.
    qualified_display: Stage,
    release_display: Stage,
    effective_display: Stage,
    chains: [ChainView; 2],
}

#[derive(Debug, PartialEq, Eq)]
pub enum View {
    // Historical original CN100 with no explicit product document.
    Historical,
    // Explicit product mode and no account document: migration pending,
    // never silently bootstrap eligibility from role level or old quests.
    Unmigrated,
    Product(AccountView),
}

#[derive(Debug, PartialEq, Eq)]
pub enum ViewError {
    Owner,
    Version,
    Record,
    Inconsistent,
}

// Test-only structural audit. Receipt IDs must be interpreted by a separately
// reviewed actual producer; this never turns a decoded JSON record into a grant.
fn marker(id: &str) -> bool {
    !id.is_empty() && id.len() <= 128
}

fn point_ok(p: Point) -> bool {
    p.seq > 0 && p.unix >= 0
}

fn after(a: Point, b: Point) -> bool {
    point_ok(a) && point_ok(b) && a.seq > b.seq && a.unix >= b.unix
}

fn fame_ok(f: &FameAudit, rule: StageChainSpec) -> bool {
    f.role_id != 0 && f.actual >= rule.fame_threshold() && point_ok(f.at) && marker(&f.receipt_id)
}

fn round_ok(r: &RoundAudit, rule: StageChainSpec) -> bool {
    r.role_id != 0
        && marker(&r.round_id)
        && marker(&r.receipt_id)
        && r.raid == raid_name(rule)
        && after(r.settled, r.started)
}

fn chain_ok(c: &Chain, rule: StageChainSpec, predecessor: Option<Point>) -> bool {
    let Some(fame) = &c.fame else {
        return c == &Chain::default();
    };
    if !fame_ok(fame, rule) || predecessor.is_some_and(|p| !after(fame.at, p)) {
        return false;
    }
    let mut seen = BTreeSet::new();
    let mut order = BTreeSet::new();
    if c.rounds.len() > rule.required_rounds()
        || !c.rounds.iter().all(|r| {
            round_ok(r, rule)
                && after(r.settled, fame.at)
                && seen.insert(r.round_id.as_str())
                && order.insert(r.settled.seq)
        })
    {
        return false;
    }
    if let Some(g) = &c.recovery {
        let ids = g.items.iter().map(|i| i.item_id).collect::<BTreeSet<_>>();
        let instances = g
            .items
            .iter()
            .map(|i| &i.instance_id)
            .collect::<BTreeSet<_>>();
        if g.role_id == 0
            || !after(g.at, fame.at)
            || !marker(&g.tx_id)
            || !order.insert(g.at.seq)
            || g.before_inventory_revision.checked_add(1) != Some(g.after_inventory_revision)
            || ids != rule.set_items().into_iter().collect()
            || instances.len() != 5
            || !g
                .items
                .iter()
                .all(|i| marker(&i.instance_id) && marker(&i.crafting_audit_ref))
        {
            return false;
        }
    }
    // Final start is derived from the last of the two parallel goals. Do
    // not independently trust a persisted mutable phase flag.
    let final_expected = c.recovery.as_ref().and_then(|g| {
        if c.rounds.len() != rule.required_rounds() {
            return None;
        }
        let r = c.rounds.iter().max_by_key(|r| r.settled.seq)?;
        Some(if g.at.seq > r.settled.seq {
            g.at
        } else {
            r.settled
        })
    });
    if c.final_since != final_expected {
        return false;
    }
    let Some(final_since) = c.final_since else {
        return c.accepted.is_none() && c.final_round.is_none();
    };
    let Some(accepted) = &c.accepted else {
        return c.final_round.is_none();
    };
    if !fame_ok(accepted, rule) || !after(accepted.at, final_since) {
        return false;
    }
    let Some(f) = &c.final_round else {
        return true;
    };
    round_ok(&f.round, rule)
        && after(f.round.started, accepted.at)
        && !seen.contains(f.round.round_id.as_str())
        && f.accepted_receipt_id == accepted.receipt_id
        && f.round.role_id == accepted.role_id
        && fame_ok(&f.opening_fame, rule)
        && fame_ok(&f.settlement_fame, rule)
        && f.opening_fame.role_id == accepted.role_id
        && f.settlement_fame.role_id == accepted.role_id
        && f.opening_fame.at == f.round.started
        && f.settlement_fame.at == f.round.settled
        && marker(&f.participant_history_ref)
}

fn chain_view(c: &Chain, stage: Stage, rule: StageChainSpec, qualified: Stage) -> ChainView {
    let phase = if c.final_round.is_some() {
        StagePhase::Unlocked
    } else if stage > qualified {
        StagePhase::Locked
    } else if c.final_since.is_some() {
        StagePhase::Final
    } else if c.fame.is_some() {
        StagePhase::Parallel
    } else {
        StagePhase::Fame
    };
    ChainView {
        stage,
        task_ids: rule.task_ids(),
        phase,
        recovered: c.recovery.is_some(),
        completed_rounds: c.rounds.len(),
    }
}

/// Pure document display decoding. Inputs are observations, not trusted game
/// authorization. A future separately reviewed adapter must consume the existing
/// verified current role, query indexed metadata plus exact doc key in one
/// consistent read and recheck owner/role/revisions before displaying.
/// Never turn the returned projection into a receipt, grant or live admission.
pub fn decode_display(
    current_owner: &str,
    selected_role: u16,
    indexed_role_owner: &str,
    realm: Option<(&str, i64, &str)>,
    document: Option<(&str, i64, &str)>,
) -> Result<View, ViewError> {
    if selected_role == 0 || current_owner != indexed_role_owner {
        return Err(ViewError::Owner);
    }
    let key = account_key(current_owner).ok_or(ViewError::Owner)?;
    let Some((realm_key, realm_rev, raw_realm)) = realm else {
        return if document.is_none() {
            Ok(View::Historical)
        } else {
            Err(ViewError::Inconsistent)
        };
    };
    if realm_key != REALM_KEY || realm_rev < 0 || raw_realm.len() > MAX_REALM_PAYLOAD {
        return Err(ViewError::Record);
    }
    let realm: Realm = serde_json::from_str(raw_realm).map_err(|_| ViewError::Record)?;
    let rule86 = stage_chain_spec(Stage::Level86).ok_or(ViewError::Version)?;
    let rule90 = stage_chain_spec(Stage::Level90).ok_or(ViewError::Version)?;
    if realm.schema_version != 1
        || realm.rule_version != rule86.rule_version()
        || realm.rule_version != rule90.rule_version()
    {
        return Err(ViewError::Version);
    }
    let release = Stage::try_from(realm.release_highest).map_err(|_| ViewError::Version)?;
    let Some((stored_key, revision, payload)) = document else {
        return Ok(View::Unmigrated);
    };
    if stored_key != key || revision < 0 || payload.len() > MAX_ACCOUNT_PAYLOAD {
        return Err(ViewError::Record);
    }
    let state: AccountState = serde_json::from_str(payload).map_err(|_| ViewError::Record)?;
    if state.owner_id != current_owner {
        return Err(ViewError::Owner);
    }
    if state.schema_version != 1 || state.rule_version != realm.rule_version {
        return Err(ViewError::Version);
    }
    if !chain_ok(&state.chain86, rule86, None) {
        return Err(ViewError::Inconsistent);
    }
    let predecessor = state.chain86.final_round.as_ref().map(|f| f.round.settled);
    if predecessor.is_none() && state.chain90 != Chain::default()
        || !chain_ok(&state.chain90, rule90, predecessor)
    {
        return Err(ViewError::Inconsistent);
    }
    let qualified = if predecessor.is_none() {
        Stage::Level86
    } else if state.chain90.final_round.is_some() {
        rule90.next_stage()
    } else {
        rule86.next_stage()
    };
    Ok(View::Product(AccountView {
        revision,
        realm_revision: realm_rev,
        qualified_display: qualified,
        release_display: release,
        effective_display: qualified.min(release),
        chains: [
            chain_view(&state.chain86, Stage::Level86, rule86, qualified),
            chain_view(&state.chain90, Stage::Level90, rule90, qualified),
        ],
    }))
}

impl ChainView {
    pub fn stage(&self) -> Stage {
        self.stage
    }
    pub fn task_ids(&self) -> [u32; 5] {
        self.task_ids
    }
    pub fn phase(&self) -> StagePhase {
        self.phase
    }
    pub fn recovered(&self) -> bool {
        self.recovered
    }
    pub fn completed_rounds(&self) -> usize {
        self.completed_rounds
    }
}

impl AccountView {
    pub fn revision(&self) -> i64 {
        self.revision
    }
    pub fn realm_revision(&self) -> i64 {
        self.realm_revision
    }
    pub fn qualified_display(&self) -> Stage {
        self.qualified_display
    }
    pub fn release_display(&self) -> Stage {
        self.release_display
    }
    pub fn effective_display(&self) -> Stage {
        self.effective_display
    }
    pub fn chains(&self) -> &[ChainView; 2] {
        &self.chains
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(seq: u64) -> Point {
        Point {
            seq,
            unix: 1_700_000_000 + seq as i64,
        }
    }
    fn realm() -> String {
        serde_json::to_string(&Realm {
            schema_version: 1,
            rule_version: 1,
            release_highest: 90,
        })
        .unwrap()
    }
    fn initial(owner: &str) -> AccountState {
        AccountState {
            schema_version: 1,
            rule_version: 1,
            owner_id: owner.into(),
            chain86: Chain::default(),
            chain90: Chain::default(),
        }
    }
    fn f(role_id: u16, actual: u32, seq: u64) -> FameAudit {
        FameAudit {
            role_id,
            actual,
            at: p(seq),
            receipt_id: format!("f-{seq}"),
        }
    }
    fn r(rule: StageChainSpec, id: usize, seq: u64) -> RoundAudit {
        RoundAudit {
            round_id: format!("r-{id}"),
            raid: raid_name(rule).into(),
            role_id: 3,
            started: p(seq - 1),
            settled: p(seq),
            receipt_id: format!("settle-{id}"),
        }
    }
    fn complete(rule: StageChainSpec, base: u64) -> Chain {
        let rounds = (0..rule.required_rounds())
            .map(|i| r(rule, i, base + 3 + i as u64 * 2))
            .collect();
        let accepted = f(3, rule.fame_threshold(), base + 47);
        let final_round = FinalAudit {
            round: r(rule, 99, base + 49),
            accepted_receipt_id: accepted.receipt_id.clone(),
            opening_fame: f(3, rule.fame_threshold(), base + 48),
            settlement_fame: f(3, rule.fame_threshold(), base + 49),
            participant_history_ref: "reviewed-synthetic-history".into(),
        };
        Chain {
            fame: Some(f(1, rule.fame_threshold(), base)),
            recovery: Some(RecoveryAudit {
                role_id: 2,
                at: p(base + 44),
                tx_id: "synthetic-commit".into(),
                before_inventory_revision: 7,
                after_inventory_revision: 8,
                items: rule.set_items().map(|item_id| InstanceAudit {
                    instance_id: format!("instance-{item_id}"),
                    item_id,
                    crafting_audit_ref: format!("craft-{item_id}"),
                }),
            }),
            rounds,
            final_since: Some(p(base + 44)),
            accepted: Some(accepted),
            final_round: Some(final_round),
        }
    }

    #[test]
    fn historical_and_unmigrated_are_distinct_and_keys_are_exact() {
        let owner = "账号-a";
        let key = account_key(owner).unwrap();
        assert_eq!(key.len(), KEY_PREFIX.len() + 64);
        assert_ne!(key, account_key("账号-A").unwrap());
        assert_ne!(key, account_key("账号-a ").unwrap());
        assert!(account_key("").is_none());
        let realm_raw = realm();
        assert_eq!(
            decode_display(owner, 1, owner, None, None),
            Ok(View::Historical)
        );
        assert_eq!(
            decode_display(owner, 1, owner, Some((REALM_KEY, 1, &realm_raw)), None),
            Ok(View::Unmigrated)
        );
        assert_eq!(
            decode_display(owner, 1, "other", Some((REALM_KEY, 1, &realm_raw)), None),
            Err(ViewError::Owner)
        );
        let state = serde_json::to_string(&initial(owner)).unwrap();
        assert_eq!(
            decode_display(owner, 1, owner, None, Some((&key, 1, &state))),
            Err(ViewError::Inconsistent)
        );
    }

    #[test]
    fn same_owner_cross_role_display_and_release_are_derived() {
        let owner = "owner";
        let key = account_key(owner).unwrap();
        let realm_raw = realm();
        let realm_row = Some((REALM_KEY, 2, realm_raw.as_str()));
        let mut state = initial(owner);
        state.chain86 = complete(stage_chain_spec(Stage::Level86).unwrap(), 10);
        state.chain90 = complete(stage_chain_spec(Stage::Level90).unwrap(), 100);
        let raw = serde_json::to_string(&state).unwrap();
        let first = decode_display(owner, 1, owner, realm_row, Some((&key, 7, &raw))).unwrap();
        let other = decode_display(owner, 2, owner, realm_row, Some((&key, 7, &raw))).unwrap();
        assert_eq!(first, other);
        let View::Product(page) = first else {
            panic!("product view required")
        };
        assert_eq!(page.qualified_display, Stage::Level95);
        assert_eq!(page.effective_display, Stage::Level90);
        assert_eq!(page.release_display, Stage::Level90);
        assert_eq!(page.revision, 7);
        assert_eq!(page.realm_revision, 2);
        assert_eq!(page.chains[0].task_ids, [60005, 60006, 60007, 60008, 60001]);
        assert_eq!(page.chains[1].completed_rounds, 20);
        assert_eq!(page.chains[1].phase, StagePhase::Unlocked);
    }

    #[test]
    fn malformed_wrong_owner_version_and_legacy_completion_are_not_migrated() {
        let owner = "owner";
        let key = account_key(owner).unwrap();
        let realm_raw = realm();
        let realm_row = Some((REALM_KEY, 2, realm_raw.as_str()));
        let raw = serde_json::to_string(&initial("other")).unwrap();
        assert_eq!(
            decode_display(owner, 1, owner, realm_row, Some((&key, 7, &raw))),
            Err(ViewError::Owner)
        );
        assert_eq!(
            decode_display(
                owner,
                1,
                owner,
                realm_row,
                Some((&key, 7, &"x".repeat(MAX_ACCOUNT_PAYLOAD + 1)))
            ),
            Err(ViewError::Record)
        );
        let mut state = initial(owner);
        state.schema_version = 2;
        let raw = serde_json::to_string(&state).unwrap();
        assert_eq!(
            decode_display(owner, 1, owner, realm_row, Some((&key, 7, &raw))),
            Err(ViewError::Version)
        );
        let mut missing = serde_json::to_value(initial(owner)).unwrap();
        missing["chain86"].as_object_mut().unwrap().remove("fame");
        assert_eq!(
            decode_display(
                owner,
                1,
                owner,
                realm_row,
                Some((&key, 7, &missing.to_string()))
            ),
            Err(ViewError::Record)
        );
        let state = initial(owner);
        let mut raw = serde_json::to_value(state).unwrap();
        raw["completed_quests"] = serde_json::json!([60001, 60002]);
        let raw = raw.to_string();
        assert_eq!(
            decode_display(owner, 1, owner, realm_row, Some((&key, 7, &raw))),
            Err(ViewError::Record)
        );
        let mut state = initial(owner);
        state.chain90 = complete(stage_chain_spec(Stage::Level90).unwrap(), 100);
        let raw = serde_json::to_string(&state).unwrap();
        assert_eq!(
            decode_display(owner, 1, owner, realm_row, Some((&key, 7, &raw))),
            Err(ViewError::Inconsistent)
        );
        let mut state = initial(owner);
        state.chain86 = complete(stage_chain_spec(Stage::Level86).unwrap(), 10);
        state.chain86.rounds[0] = state.chain86.rounds[1].clone();
        let raw = serde_json::to_string(&state).unwrap();
        assert_eq!(
            decode_display(owner, 1, owner, realm_row, Some((&key, 7, &raw))),
            Err(ViewError::Inconsistent)
        );
    }
}

#[path = "stage_cap_new_account.rs"]
pub mod new_account;
