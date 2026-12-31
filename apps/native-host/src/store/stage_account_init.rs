//! Private stage initialization inside the existing ordinary account insert.
//! No listener, authentication change, generic document writer, or migration.
use super::StoreError;
use crate::{
    stage_cap_account_view::{
        REALM_KEY, account_key,
        new_account::{FreshAccountPlan, plan_from_store_insert, validate_configured_realm},
    },
    stage_launch_config::LaunchConfig,
};
use mysql::{Transaction, params, prelude::Queryable};

// The private preimage is created only under the existing world lock, before
// the normal account INSERT. It is not reusable outside this store child.
pub(super) struct Prepared {
    owner: String,
    stage_key: String,
    world_before: i64,
    realm: Option<(String, i64, String)>,
}
fn realm_parts(realm: &Option<(String, i64, String)>) -> Option<(&str, i64, &str)> {
    realm
        .as_ref()
        .map(|(key, revision, payload)| (key.as_str(), *revision, payload.as_str()))
}

pub(super) fn prepare(
    tx: &mut Transaction<'_>,
    config: &LaunchConfig,
    owner: &str,
    world_before: i64,
) -> Result<Prepared, StoreError> {
    let stage_key = account_key(owner).ok_or(StoreError::InvalidRecord)?;
    let observed_world: Option<i64> = tx
        .query_first("SELECT revision FROM cn100_world WHERE singleton=1")
        .map_err(|_| StoreError::Unavailable)?;
    if observed_world != Some(world_before) {
        return Err(StoreError::RevisionConflict);
    }
    let account:Option<u8>=tx.exec_first(
        "SELECT 1 FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner FOR UPDATE",
        params!{"owner"=>owner},
    ).map_err(|_|StoreError::Unavailable)?;
    let stage:Option<u8>=tx.exec_first(
        "SELECT 1 FROM cn100_documents WHERE document_key=:key AND BINARY document_key=BINARY :key FOR UPDATE",
        params!{"key"=>&stage_key},
    ).map_err(|_|StoreError::Unavailable)?;
    if account.is_some() || stage.is_some() {
        return Err(StoreError::RevisionConflict);
    }
    // Bounded exact realm key only. Do not retrieve any other document or
    // raw account row. Oversized payload becomes NULL before transport.
    let row:Option<(String,i64,Option<String>)>=tx.exec_first(
        "SELECT document_key,revision,CASE WHEN OCTET_LENGTH(payload)<=4096 THEN payload ELSE NULL END FROM cn100_documents WHERE document_key=:key AND BINARY document_key=BINARY :key FOR UPDATE",
        params!{"key"=>REALM_KEY},
    ).map_err(|_|StoreError::Unavailable)?;
    let realm = match row {
        Some((key, revision, Some(payload))) => Some((key, revision, payload)),
        Some(_) => return Err(StoreError::InvalidRecord),
        None => None,
    };
    validate_configured_realm(config, realm_parts(&realm))
        .map_err(|_| StoreError::InvalidRecord)?;
    Ok(Prepared {
        owner: owner.to_owned(),
        stage_key,
        world_before,
        realm,
    })
}

/// Opaque metadata observation: private constructor after the actual original
/// INSERT and adjacent world UPDATE. Other modules can only read this value
/// when passed by the reviewed private transaction implementation.
pub(crate) struct FreshInsertWitness {
    prepared: Prepared,
    indexed_owner: String,
    inserted_rows: u64,
    role_count: u64,
    created: i64,
    world_after: i64,
}
pub(crate) type FreshInsertObservation<'a> = (
    &'a str,
    &'a str,
    u64,
    u64,
    i64,
    i64,
    i64,
    Option<(&'a str, i64, &'a str)>,
);
impl FreshInsertWitness {
    pub(crate) fn read_observation(&self) -> FreshInsertObservation<'_> {
        (
            &self.prepared.owner,
            &self.indexed_owner,
            self.inserted_rows,
            self.role_count,
            self.created,
            self.prepared.world_before,
            self.world_after,
            realm_parts(&self.prepared.realm),
        )
    }
}

/// Called once from the existing create_account transaction after its real
/// one-row insert and ordinary world revision update. No standalone caller.
/// Only the newly inserted account's exact one stage document can be written.
pub(super) fn complete(
    tx: &mut Transaction<'_>,
    config: &LaunchConfig,
    prepared: Prepared,
    inserted_rows: u64,
    expected_ordinal: i32,
    created: i64,
    expected_world_after: i64,
) -> Result<(), StoreError> {
    if inserted_rows != 1 || prepared.world_before.checked_add(1) != Some(expected_world_after) {
        return Err(StoreError::RevisionConflict);
    }
    let owner = &prepared.owner;
    // Exact indexed account and nonsecret identity/Created projection only.
    // Never transport snapshot_json or credential-related fields.
    let row:Option<(String,i32,Option<String>,Option<i64>)>=tx.exec_first(
        "SELECT account_id,ordinal_value,JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id')),CAST(JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Created')) AS SIGNED) FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner",
        params!{"owner"=>owner},
    ).map_err(|_|StoreError::Unavailable)?;
    let Some((indexed_owner, ordinal, Some(json_owner), Some(created_actual))) = row else {
        return Err(StoreError::RevisionConflict);
    };
    if indexed_owner != *owner
        || json_owner != *owner
        || ordinal != expected_ordinal
        || created_actual != created
    {
        return Err(StoreError::RevisionConflict);
    }
    let roles:Option<u64>=tx.exec_first(
        "SELECT COUNT(*) FROM cn100_characters WHERE account_id=:owner AND BINARY account_id=BINARY :owner",
        params!{"owner"=>owner},
    ).map_err(|_|StoreError::Unavailable)?;
    let observed_world: Option<i64> = tx
        .query_first("SELECT revision FROM cn100_world WHERE singleton=1")
        .map_err(|_| StoreError::Unavailable)?;
    if roles != Some(0) || observed_world != Some(expected_world_after) {
        return Err(StoreError::RevisionConflict);
    }
    let witness = FreshInsertWitness {
        prepared,
        indexed_owner,
        inserted_rows,
        role_count: 0,
        created: created_actual,
        world_after: expected_world_after,
    };
    let plan = plan_from_store_insert(config, &witness).map_err(|_| StoreError::InvalidRecord)?;
    let FreshAccountPlan::StagedInitialDocument(doc) = plan else {
        return Ok(());
    };
    if doc.key() != witness.prepared.stage_key
        || doc.revision() != 1
        || doc.expected_world_revision() != expected_world_after
        || Some(doc.realm_revision())
            != witness
                .prepared
                .realm
                .as_ref()
                .map(|(_, revision, _)| *revision)
    {
        return Err(StoreError::InvalidRecord);
    }
    // Recheck the exact own key immediately before the sole INSERT (never
    // upsert). The preflight used an indexed locking read under world lock.
    let existing:Option<u8>=tx.exec_first(
        "SELECT 1 FROM cn100_documents WHERE document_key=:key AND BINARY document_key=BINARY :key FOR UPDATE",
        params!{"key"=>doc.key()},
    ).map_err(|_|StoreError::Unavailable)?;
    if existing.is_some() {
        return Err(StoreError::RevisionConflict);
    }
    let payload = serde_json::to_string(doc.payload()).map_err(|_| StoreError::InvalidRecord)?;
    tx.exec_drop(
        "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",
        params!{"key"=>doc.key(),"revision"=>doc.revision(),"payload"=>&payload},
    ).map_err(|_|StoreError::Unavailable)?;
    if tx.affected_rows() != 1 {
        return Err(StoreError::RevisionConflict);
    }
    let check:Option<(i64,bool)>=tx.exec_first(
        "SELECT revision,BINARY payload=BINARY :payload FROM cn100_documents WHERE document_key=:key AND BINARY document_key=BINARY :key",
        params!{"key"=>doc.key(),"payload"=>&payload},
    ).map_err(|_|StoreError::Unavailable)?;
    if check != Some((1, true)) {
        return Err(StoreError::RevisionConflict);
    }
    Ok(())
}
