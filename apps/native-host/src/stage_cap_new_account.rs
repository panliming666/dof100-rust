//! CAP-STG-01 initial state plan for an actually newly inserted account.
//! Pure production component; no SQL, account creation, credential handling,
//! authorization, migration, or live stage-mode activation.
//! The only future producer is a separately reviewed exact existing store
//! create_account transaction observation. It must not fabricate evidence.
use super::{AccountState, Chain, MAX_REALM_PAYLOAD, REALM_KEY, Realm, account_key};
use crate::stage_launch_config::LaunchConfig;
use dof100_domain::{
    content_stage::ContentStage, stage_cap_progression::stage_chain_spec,
    stage_launch_policy::StageLaunch,
};
use serde_json::{Value, json};

/// Opaque future observation from one actual existing account INSERT while
/// inside the same transaction. No public constructor or deserialization.
/// The plan never treats a login, existing roster, or missing document alone
/// as evidence that the account was newly created.
pub struct FreshAccountEvidence<'a> {
    requested_owner: &'a str,
    inserted_indexed_owner: &'a str,
    prior_account_absent: bool,
    inserted_rows: u64,
    current_role_count: u64,
    prior_stage_document_absent: bool,
    created_seconds: i64,
    world_before: i64,
    world_after: i64,
    realm: Option<(&'a str, i64, &'a str)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitialPlanError {
    InvalidFreshAccount,
    InvalidConfiguredRealm,
    MissingStagedRealm,
    UnexpectedHistoricalRealm,
    InvalidRecord,
}

/// No method to execute or authorize the proposed document. The future store
/// must independently recheck actual fresh evidence and realm identity before
/// atomically inserting this one document with the existing creation commit.
#[derive(Clone, PartialEq, Eq)]
pub struct InitialAccountDocument {
    key: String,
    revision: i64,
    realm_revision: i64,
    expected_world_revision: i64,
    payload: Value,
}
impl std::fmt::Debug for InitialAccountDocument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InitialAccountDocument")
            .field("revision", &self.revision)
            .field("realm_revision", &self.realm_revision)
            .field("expected_world_revision", &self.expected_world_revision)
            .finish_non_exhaustive()
    }
}
impl InitialAccountDocument {
    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn revision(&self) -> i64 {
        self.revision
    }
    pub fn realm_revision(&self) -> i64 {
        self.realm_revision
    }
    pub fn expected_world_revision(&self) -> i64 {
        self.expected_world_revision
    }
    pub fn payload(&self) -> &Value {
        &self.payload
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FreshAccountPlan {
    HistoricalUnchanged,
    StagedInitialDocument(InitialAccountDocument),
}

fn valid_fresh(fresh: &FreshAccountEvidence<'_>) -> bool {
    // Exact existing store registration shape (not a new eligibility or
    // authentication rule). These metadata observations must be produced by
    // the future actual transaction, not by a request or caller assertion.
    !fresh.requested_owner.is_empty()
        && fresh.requested_owner.len() <= 30
        && fresh
            .requested_owner
            .bytes()
            .all(|b| (b'!'..=b'~').contains(&b))
        && fresh.requested_owner == fresh.inserted_indexed_owner
        && fresh.prior_account_absent
        && fresh.inserted_rows == 1
        && fresh.current_role_count == 0
        && fresh.prior_stage_document_absent
        && fresh.created_seconds >= 0
        && fresh.world_before >= 0
        && fresh.world_before.checked_add(1) == Some(fresh.world_after)
}

/// Validate only explicitly configured persisted realm metadata, before any
/// account write. This is not a realm initialization or migration API.
pub(crate) fn validate_configured_realm(
    config: &LaunchConfig,
    observation: Option<(&str, i64, &str)>,
) -> Result<Option<(i64, u32)>, InitialPlanError> {
    let release = match config.launch() {
        StageLaunch::Legacy => {
            if config.rule_version().is_some() || observation.is_some() {
                return Err(InitialPlanError::UnexpectedHistoricalRealm);
            }
            return Ok(None);
        }
        StageLaunch::Staged { release_highest } => release_highest,
    };
    let rule86 =
        stage_chain_spec(ContentStage::Level86).ok_or(InitialPlanError::InvalidConfiguredRealm)?;
    let rule90 =
        stage_chain_spec(ContentStage::Level90).ok_or(InitialPlanError::InvalidConfiguredRealm)?;
    if !matches!(release, ContentStage::Level86 | ContentStage::Level90)
        || config.rule_version() != Some(rule86.rule_version())
        || config.rule_version() != Some(rule90.rule_version())
    {
        return Err(InitialPlanError::InvalidConfiguredRealm);
    }
    let Some((key, realm_revision, raw)) = observation else {
        return Err(InitialPlanError::MissingStagedRealm);
    };
    if key != REALM_KEY || realm_revision < 0 || raw.len() > MAX_REALM_PAYLOAD {
        return Err(InitialPlanError::InvalidConfiguredRealm);
    }
    let realm: Realm =
        serde_json::from_str(raw).map_err(|_| InitialPlanError::InvalidConfiguredRealm)?;
    if realm.schema_version != 1
        || Some(realm.rule_version) != config.rule_version()
        || ContentStage::try_from(realm.release_highest).ok() != Some(release)
    {
        return Err(InitialPlanError::InvalidConfiguredRealm);
    }
    Ok(Some((realm_revision, realm.rule_version)))
}

/// Pure expected product document only. A configured staged plan demands
/// separately persisted matching explicit realm metadata. Absent realm is
/// not an invitation to migrate or reinterpret existing historical accounts.
/// Account chain state starts empty (qualified display 86 after actual
/// persistence), regardless of realm release 86 or 90. Native document version
/// is 1 for first insert, distinct from the rule/schema versions and initial
/// domain progression revision zero.
pub fn plan_new_account(
    config: &LaunchConfig,
    fresh: &FreshAccountEvidence<'_>,
) -> Result<FreshAccountPlan, InitialPlanError> {
    if !valid_fresh(fresh) {
        return Err(InitialPlanError::InvalidFreshAccount);
    }
    let Some((realm_revision, rule_version)) = validate_configured_realm(config, fresh.realm)?
    else {
        return Ok(FreshAccountPlan::HistoricalUnchanged);
    };
    let key = account_key(fresh.requested_owner).ok_or(InitialPlanError::InvalidRecord)?;
    let empty = json!({
        "fame":null,"recovery":null,"rounds":[],
        "final_since":null,"accepted":null,"final_round":null
    });
    let payload = json!({
        "schema_version":1,"rule_version":rule_version,
        "owner_id":fresh.requested_owner,
        "chain86":empty.clone(),"chain90":empty
    });
    // Exact existing codec contract, no second account model or migration.
    let decoded: AccountState =
        serde_json::from_value(payload.clone()).map_err(|_| InitialPlanError::InvalidRecord)?;
    if decoded.schema_version != 1
        || decoded.rule_version != rule_version
        || decoded.owner_id != fresh.requested_owner
        || decoded.chain86 != Chain::default()
        || decoded.chain90 != Chain::default()
    {
        return Err(InitialPlanError::InvalidRecord);
    }
    Ok(FreshAccountPlan::StagedInitialDocument(
        InitialAccountDocument {
            key,
            revision: 1,
            realm_revision,
            expected_world_revision: fresh.world_after,
            payload,
        },
    ))
}

/// This only accepts an opaque observation minted by the exact store child
/// after its real INSERT+adjacent world update. There is no raw-data constructor.
pub(crate) fn plan_from_store_insert(
    config: &LaunchConfig,
    observed: &crate::store::FreshStageInsertWitness,
) -> Result<FreshAccountPlan, InitialPlanError> {
    let (
        requested_owner,
        inserted_indexed_owner,
        inserted_rows,
        current_role_count,
        created_seconds,
        world_before,
        world_after,
        realm,
    ) = observed.read_observation();
    let evidence = FreshAccountEvidence {
        requested_owner,
        inserted_indexed_owner,
        prior_account_absent: true,
        inserted_rows,
        current_role_count,
        prior_stage_document_absent: true,
        created_seconds,
        world_before,
        world_after,
        realm,
    };
    plan_new_account(config, &evidence)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage_launch_config::parse_local_launch_config;
    const STAGED90:&[u8]=br#"{"mode":"staged","schema_version":1,"rule_version":1,"catalog_version":1,"release_highest":90,"rules":[]}"#;
    const STAGED86:&[u8]=br#"{"mode":"staged","schema_version":1,"rule_version":1,"catalog_version":1,"release_highest":86,"rules":[]}"#;
    const REALM90: &str = r#"{"schema_version":1,"rule_version":1,"release_highest":90}"#;
    const REALM86: &str = r#"{"schema_version":1,"rule_version":1,"release_highest":86}"#;
    fn observed_fresh<'a>(realm: Option<(&'a str, i64, &'a str)>) -> FreshAccountEvidence<'a> {
        FreshAccountEvidence {
            requested_owner: "fixture_owner",
            inserted_indexed_owner: "fixture_owner",
            prior_account_absent: true,
            inserted_rows: 1,
            current_role_count: 0,
            prior_stage_document_absent: true,
            created_seconds: 1_800_000_000,
            world_before: 5,
            world_after: 6,
            realm,
        }
    }
    #[test]
    fn historical_unchanged_and_two_explicit_release_modes_initial86() {
        let historical = parse_local_launch_config(None).unwrap();
        assert_eq!(
            plan_new_account(&historical, &observed_fresh(None)).unwrap(),
            FreshAccountPlan::HistoricalUnchanged
        );
        for (config_raw, realm_raw) in [(STAGED86, REALM86), (STAGED90, REALM90)] {
            let config = parse_local_launch_config(Some(config_raw)).unwrap();
            let actual = observed_fresh(Some((REALM_KEY, 2, realm_raw)));
            let plan = plan_new_account(&config, &actual).unwrap();
            let FreshAccountPlan::StagedInitialDocument(doc) = plan else {
                panic!("expected product document")
            };
            assert_eq!(doc.key(), account_key("fixture_owner").unwrap());
            assert_eq!(doc.revision(), 1);
            assert_eq!(doc.realm_revision(), 2);
            assert_eq!(doc.expected_world_revision(), 6);
            let state: AccountState = serde_json::from_value(doc.payload().clone()).unwrap();
            assert_eq!(state.chain86, Chain::default());
            assert_eq!(state.chain90, Chain::default());
            // Pure read-only display of the initial plan, with a synthetic role
            // solely to exercise the codec; real account creation has no role.
            let payload = doc.payload().to_string();
            let view = super::super::decode_display(
                "fixture_owner",
                1,
                "fixture_owner",
                actual.realm,
                Some((doc.key(), doc.revision(), &payload)),
            )
            .unwrap();
            let super::super::View::Product(page) = view else {
                panic!("expected display")
            };
            assert_eq!(page.qualified_display(), ContentStage::Level86);
        }
    }
    #[test]
    fn existing_missing_mismatched_or_nonadjacent_is_not_migration() {
        let historical = parse_local_launch_config(None).unwrap();
        let staged = parse_local_launch_config(Some(STAGED90)).unwrap();
        assert_eq!(
            plan_new_account(&staged, &observed_fresh(None)),
            Err(InitialPlanError::MissingStagedRealm)
        );
        assert_eq!(
            plan_new_account(&historical, &observed_fresh(Some((REALM_KEY, 2, REALM90)))),
            Err(InitialPlanError::UnexpectedHistoricalRealm)
        );
        for realm in [
            (REALM_KEY, 2, REALM86),
            ("wrong", 2, REALM90),
            (REALM_KEY, -1, REALM90),
            (
                REALM_KEY,
                2,
                r#"{"schema_version":2,"rule_version":1,"release_highest":90}"#,
            ),
        ] {
            assert_eq!(
                plan_new_account(&staged, &observed_fresh(Some(realm))),
                Err(InitialPlanError::InvalidConfiguredRealm)
            );
        }
        for case in 0..6 {
            let mut f = observed_fresh(Some((REALM_KEY, 2, REALM90)));
            match case {
                0 => f.prior_account_absent = false,
                1 => f.inserted_rows = 0,
                2 => f.current_role_count = 1,
                3 => f.prior_stage_document_absent = false,
                4 => f.inserted_indexed_owner = "foreign",
                _ => f.world_after = 7,
            }
            assert_eq!(
                plan_new_account(&staged, &f),
                Err(InitialPlanError::InvalidFreshAccount)
            );
        }
    }
}
