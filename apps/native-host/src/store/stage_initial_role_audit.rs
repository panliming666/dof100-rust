//! Private transaction-local stored-record audit. No gameplay caller.
//! A successful audit is not qualification, an admission, or an XP decision.
use crate::{
    stage_cap_account_view::{REALM_KEY, account_key, new_account::validate_configured_realm},
    stage_launch_config::LaunchConfig,
    store::{CharacterRecord, StoreError},
};
use mysql::{Transaction, params, prelude::Queryable};
use serde::{Deserialize, Deserializer, de::Error as _};
use serde_json::Value;

fn required_null<'de, D: Deserializer<'de>>(d: D) -> Result<(), D::Error> {
    if Option::<Value>::deserialize(d)?.is_none() {
        Ok(())
    } else {
        Err(D::Error::custom("initial stage field must be null"))
    }
}

#[derive(Default, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct InitialChain {
    #[serde(deserialize_with = "required_null")]
    fame: (),
    #[serde(deserialize_with = "required_null")]
    recovery: (),
    rounds: Vec<Value>,
    #[serde(deserialize_with = "required_null")]
    final_since: (),
    #[serde(deserialize_with = "required_null")]
    accepted: (),
    #[serde(deserialize_with = "required_null")]
    final_round: (),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InitialAccount {
    schema_version: u32,
    rule_version: u32,
    owner_id: String,
    chain86: InitialChain,
    chain90: InitialChain,
}

fn exact_initial_account(
    owner: &str,
    revision: i64,
    rule_version: u32,
    raw: &str,
) -> Result<(), StoreError> {
    if revision != 1 || raw.len() > 65_536 {
        return Err(StoreError::InvalidRecord);
    }
    let row: InitialAccount = serde_json::from_str(raw).map_err(|_| StoreError::InvalidRecord)?;
    if row.schema_version != 1
        || row.rule_version != rule_version
        || row.owner_id != owner
        || row.chain86 != InitialChain::default()
        || row.chain90 != InitialChain::default()
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok(())
}

type Document = (String, i64, String);
fn read_document(
    tx: &mut Transaction<'_>,
    requested: &str,
    bound: u32,
) -> Result<Option<Document>, StoreError> {
    // Exact returned key as well as the indexed lookup; oversized data never
    // leaves SQL. An alias or ambiguous record is not an absent document.
    let mut rows: Vec<(String, i64, Option<String>)> = tx
        .exec(
            "SELECT document_key,revision,CASE WHEN OCTET_LENGTH(payload)<=:bound THEN payload ELSE NULL END FROM cn100_documents WHERE document_key=:key LIMIT 2 FOR UPDATE",
            params! {"key"=>requested,"bound"=>bound},
        )
        .map_err(|_| StoreError::Unavailable)?;
    match rows.len() {
        0 => Ok(None),
        1 => {
            let (key, revision, payload) = rows.pop().ok_or(StoreError::InvalidRecord)?;
            if key != requested {
                return Err(StoreError::InvalidRecord);
            }
            Ok(Some((
                key,
                revision,
                payload.ok_or(StoreError::InvalidRecord)?,
            )))
        }
        _ => Err(StoreError::InvalidRecord),
    }
}
fn parts(row: &Option<Document>) -> Option<(&str, i64, &str)> {
    row.as_ref()
        .map(|(key, rev, raw)| (key.as_str(), *rev, raw.as_str()))
}

/// Audit only the stored initial stage record with an independently supplied
/// store-owned prior role. Call under a transaction's world lock. The world
/// row, indexed account identity and exact indexed role are rechecked locally.
/// No selected/current-session assertion, grant, stage enum or write is produced.
pub(super) fn audit_initial_stage_record(
    tx: &mut Transaction<'_>,
    config: &LaunchConfig,
    expected_world_revision: i64,
    expected_owner: &str,
    expected_role: &CharacterRecord,
) -> Result<(), StoreError> {
    if expected_world_revision < 0
        || expected_role.id == 0
        || expected_role.account_id != expected_owner
    {
        return Err(StoreError::RevisionConflict);
    }
    let world: Option<i64> = tx
        .query_first("SELECT revision FROM cn100_world WHERE singleton=1 FOR UPDATE")
        .map_err(|_| StoreError::Unavailable)?;
    if world != Some(expected_world_revision) {
        return Err(StoreError::RevisionConflict);
    }
    let account: Option<(String, Option<String>)> = tx
        .exec_first(
            "SELECT account_id,CASE WHEN JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' THEN JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id')) ELSE NULL END FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner FOR UPDATE",
            params! {"owner"=>expected_owner},
        )
        .map_err(|_| StoreError::Unavailable)?;
    if !account.as_ref().is_some_and(|(indexed, typed)| {
        indexed == expected_owner && typed.as_deref() == Some(expected_owner)
    }) {
        return Err(StoreError::RevisionConflict);
    }
    type RoleRow = (u16, String, u16, String, Option<String>);
    let role: Option<RoleRow> = tx
        .exec_first(
            "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=262144 THEN snapshot_json ELSE NULL END FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner FOR UPDATE",
            params! {"id"=>expected_role.id,"owner"=>expected_owner},
        )
        .map_err(|_| StoreError::Unavailable)?;
    let Some((id, owner, slot, name, Some(raw))) = role else {
        return Err(StoreError::RevisionConflict);
    };
    let stored: CharacterRecord =
        serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
    if id != stored.id
        || owner != stored.account_id
        || slot != stored.slot
        || name != stored.name
        || &stored != expected_role
    {
        return Err(StoreError::RevisionConflict);
    }
    let key = account_key(expected_owner).ok_or(StoreError::InvalidRecord)?;
    let realm = read_document(tx, REALM_KEY, 4_096)?;
    let account = read_document(tx, &key, 65_536)?;
    let configured =
        validate_configured_realm(config, parts(&realm)).map_err(|_| StoreError::InvalidRecord)?;
    match (configured, account) {
        (None, None) => Ok(()),
        (Some((_, rule_version)), Some((_, revision, raw))) => {
            exact_initial_account(expected_owner, revision, rule_version, &raw)
        }
        _ => Err(StoreError::InvalidRecord),
    }
}

/// A restriction only, tied to the transaction's exclusive borrow.
/// No session proof, qualification, route requirement or permission.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) struct Initial86Ceiling<'locked> {
    _locked: std::marker::PhantomData<&'locked mut ()>,
}

impl Initial86Ceiling<'_> {
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn max_level(&self) -> u8 {
        86
    }
}

/// Still requires the existing independent genuine current-session proof at
/// any future gameplay caller. The stored row is not an authentication proof.
/// This is never called by a listener, a client dispatch or an XP writer.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) fn restrict_initial86<'locked>(
    tx: &'locked mut Transaction<'_>,
    config: &LaunchConfig,
    expected_world_revision: i64,
    expected_owner: &str,
    expected_role: &CharacterRecord,
) -> Result<Initial86Ceiling<'locked>, StoreError> {
    // Original exact world/account/role/initial-document audit obtains the
    // world lock first; both durable realm records are then locked and
    // checked before a restrictive value can be produced.
    audit_initial_stage_record(
        tx,
        config,
        expected_world_revision,
        expected_owner,
        expected_role,
    )?;
    if expected_role.level > 86 {
        return Err(StoreError::InvalidRecord);
    }
    let realm = read_document(tx, REALM_KEY, 4_096)?;
    let manifest = read_document(
        tx,
        crate::stage_launch_config::continuity::COMPANION_KEY,
        4_096,
    )?;
    crate::stage_launch_config::continuity::verify_new_realm_continuity(
        config,
        parts(&realm),
        parts(&manifest),
    )
    .map_err(|_| StoreError::InvalidConfig)?;
    Ok(Initial86Ceiling {
        _locked: std::marker::PhantomData,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_exact_canonical_initial_account_is_valid() {
        let empty = json!({"fame":null,"recovery":null,"rounds":[],"final_since":null,"accepted":null,"final_round":null});
        let raw = json!({"schema_version":1,"rule_version":1,"owner_id":"fixture-owner","chain86":empty.clone(),"chain90":empty});
        assert_eq!(
            exact_initial_account("fixture-owner", 1, 1, &raw.to_string()),
            Ok(())
        );
        assert_eq!(
            exact_initial_account("other", 1, 1, &raw.to_string()),
            Err(StoreError::InvalidRecord)
        );
        assert_eq!(
            exact_initial_account("fixture-owner", 0, 1, &raw.to_string()),
            Err(StoreError::InvalidRecord)
        );
        assert_eq!(
            exact_initial_account("fixture-owner", 1, 2, &raw.to_string()),
            Err(StoreError::InvalidRecord)
        );
        let mut altered = raw.clone();
        altered["chain86"].as_object_mut().unwrap().remove("fame");
        assert!(exact_initial_account("fixture-owner", 1, 1, &altered.to_string()).is_err());
        let mut altered = raw.clone();
        altered["chain86"]["fame"] = json!({});
        assert!(exact_initial_account("fixture-owner", 1, 1, &altered.to_string()).is_err());
        let mut altered = raw.clone();
        altered["chain90"]["rounds"] = json!([{}]);
        assert!(exact_initial_account("fixture-owner", 1, 1, &altered.to_string()).is_err());
        let duplicate = raw.to_string().replacen(
            "\"schema_version\":1",
            "\"schema_version\":1,\"schema_version\":1",
            1,
        );
        assert!(exact_initial_account("fixture-owner", 1, 1, &duplicate).is_err());
    }
}
