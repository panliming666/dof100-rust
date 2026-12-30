//! A127 detached bounded current-own source evidence read, unregistered.
//! No writer, generic account lookup, credential hash read, raw world/role
//! transport, arbitrary document read, event permission, or game dispatch.
//! Physical scope is exactly the prior genuine ordinary singleton selected
//! row. All evidence is observed in one repeatable-read SQL transaction.
//! A future writer must independently recheck these tokens under locks;
//! this read proof alone cannot create or authorize a mutation.
use super::{JourneyDocument, NativeAccountSnapshot, NativeMysqlStore, StoreError};
use crate::{festival::NativeFestivalCatalog, journey::NativeJourneyCatalog, source_state_json};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const RECORD_LIMIT: usize = 33_554_432;

fn digest(raw: &str) -> String {
    format!("{:x}", Sha256::digest(raw.as_bytes()))
}
fn good_digest(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

#[derive(Clone, PartialEq)]
pub(crate) struct ForestEvidence {
    owner: String,
    selected: u16,
    world_revision: i64,
    world_digest: String,
    role_digest: String,
    role_name: String,
    account_created: i64,
    document: JourneyDocument,
    document_digest: Option<String>,
}

impl ForestEvidence {
    pub(crate) fn owner(&self) -> &str {
        &self.owner
    }

    pub(crate) fn document(&self) -> &JourneyDocument {
        &self.document
    }

    // Only nonsecret physical proof. The source ordinary account identity
    // is current indexed Id/Created, sole row and world revision; credential
    // bytes/hashes are never read or compared. Any uncertain current owner
    // or indexed physical mismatch stops the dedicated path.
    pub(crate) fn same_physical(&self, other: &Self) -> bool {
        self.owner == other.owner
            && self.selected == other.selected
            && self.world_revision == other.world_revision
            && self.world_digest == other.world_digest
            && self.role_digest == other.role_digest
            && self.role_name == other.role_name
            && self.account_created == other.account_created
    }
}

// Both legitimate native canonical serializer forms are exact byte strings.
// No raw arbitrary document crosses SQL boundary; all candidate images are
// locally derived from the fixed source catalogue.
fn canonical_forms(value: &Value) -> Result<(String, String), StoreError> {
    let native = serde_json::to_string(value).map_err(|_| StoreError::InvalidRecord)?;
    let source = source_state_json::state(value)?;
    if native.len() > RECORD_LIMIT || source.len() > RECORD_LIMIT {
        return Err(StoreError::InvalidRecord);
    }
    Ok((native, source))
}

fn canonical_documents(owner: &str, day: i32) -> Result<[Value; 3], StoreError> {
    if owner.is_empty() || day <= 0 {
        return Err(StoreError::InvalidRecord);
    }
    let empty = NativeJourneyCatalog::pinned()?.document(None)?;
    let own = NativeFestivalCatalog::pinned()?.normalize_account(None)?;
    let mut owned = empty.clone();
    owned["Festivals"][owner] = own;
    let mut first = owned.clone();
    first["Festivals"][owner]["Forest"]["Day"] = json!(day);
    first["Festivals"][owner]["Forest"]["Chances"] = json!(1);
    Ok([empty, owned, first])
}

impl NativeMysqlStore {
    /// Exact current cached physical C4 scope only, not an arbitrary account
    /// read. Credentials and raw world/account/role JSON never cross SQL.
    pub(crate) fn forest_display_evidence(
        &self,
        cached: &NativeAccountSnapshot,
        owner: &str,
        selected: u16,
        day: i32,
    ) -> Result<ForestEvidence, StoreError> {
        if cached.revision <= 0
            || owner.is_empty()
            || owner != cached.account.id
            || cached.account.created <= 0
            || !cached.account.other.is_empty()
            || selected == 0
            || cached.characters.len() != 1
        {
            return Err(StoreError::RevisionConflict);
        }
        let row = &cached.characters[0];
        if row.id != selected
            || row.account_id != owner
            || row.slot != 0
            || row.level != 1
            || row.job != 2
            || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
            || !cached.globals.is_object()
        {
            return Err(StoreError::RevisionConflict);
        }
        let world_raw =
            serde_json::to_string(&cached.globals).map_err(|_| StoreError::InvalidRecord)?;
        let role_raw = serde_json::to_string(row).map_err(|_| StoreError::InvalidRecord)?;
        if world_raw.len() > RECORD_LIMIT || role_raw.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let expected_world = digest(&world_raw);
        let expected_role = digest(&role_raw);
        // Only typed nonsecret account id/creation date. Do not serialize,
        // read, compare or transport the cached/stored password hash.
        let expected_account = json!({"Id":owner,"Created":cached.account.created}).to_string();
        let mut connection = Self::connection(&self.config)?;
        Self::require_schema(&mut connection)?;
        let mut tx = connection
            .start_transaction(
                TxOpts::default()
                    .set_isolation_level(Some(IsolationLevel::RepeatableRead))
                    .set_access_mode(Some(AccessMode::ReadOnly))
                    .set_with_consistent_snapshot(true),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let accounts: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_accounts")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let roles: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if accounts != 1 || roles != 1 {
            return Err(StoreError::RevisionConflict);
        }
        let (world_revision, world_digest): (i64, Option<String>) = tx.query_first(
            "SELECT revision,CASE WHEN OCTET_LENGTH(globals_json)<=33554432 AND JSON_TYPE(globals_json)='OBJECT' THEN LOWER(SHA2(CAST(globals_json AS BINARY),256)) ELSE NULL END FROM cn100_world WHERE singleton=1",
        ).map_err(|_| StoreError::Unavailable)?.ok_or(StoreError::InvalidRecord)?;
        let world_digest = world_digest.ok_or(StoreError::InvalidRecord)?;
        if world_revision != cached.revision
            || world_digest != expected_world
            || !good_digest(&world_digest)
        {
            return Err(StoreError::RevisionConflict);
        }
        let indexed_account: Option<String> = tx.exec_first(
            "SELECT account_id FROM cn100_accounts WHERE BINARY account_id=BINARY :owner AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_REMOVE(snapshot_json,'$.PasswordHash')=CAST(:metadata AS JSON)",
            params! {"owner"=>owner,"metadata"=>expected_account},
        ).map_err(|_| StoreError::Unavailable)?;
        if indexed_account.as_deref() != Some(owner) {
            return Err(StoreError::RevisionConflict);
        }
        type IndexedRole = (u16, String, u16, String, Option<String>);
        let (id, indexed_owner, slot, name, role_digest): IndexedRole = tx.exec_first(
            "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' THEN LOWER(SHA2(CAST(snapshot_json AS BINARY),256)) ELSE NULL END FROM cn100_characters WHERE character_id=:id AND BINARY account_id=BINARY :owner AND slot_value=0",
            params! {"id"=>selected,"owner"=>owner},
        ).map_err(|_| StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        let role_digest = role_digest.ok_or(StoreError::InvalidRecord)?;
        if id != selected
            || indexed_owner != owner
            || slot != row.slot
            || name != row.name
            || role_digest != expected_role
            || !good_digest(&role_digest)
        {
            return Err(StoreError::RevisionConflict);
        }

        // Only after successful indexed physical equality do we ask for the
        // exact canonical owner-only document shape. Return revision, source
        // image index, and raw digest only; never the stored payload.
        let known = canonical_documents(owner, day)?;
        let (a, b) = canonical_forms(&known[0])?;
        let (c, d) = canonical_forms(&known[1])?;
        let (e, f) = canonical_forms(&known[2])?;
        let stored: Option<(i64, Option<u8>, Option<String>)> = tx
            .exec_first(
                r#"SELECT revision,
                CASE WHEN OCTET_LENGTH(payload)<=33554432 THEN
                    CASE
                        WHEN BINARY payload=BINARY :a OR BINARY payload=BINARY :b THEN 0
                        WHEN BINARY payload=BINARY :c OR BINARY payload=BINARY :d THEN 1
                        WHEN BINARY payload=BINARY :e OR BINARY payload=BINARY :f THEN 2
                        ELSE NULL
                    END ELSE NULL END,
                CASE WHEN OCTET_LENGTH(payload)<=33554432 AND (
                    BINARY payload=BINARY :a OR BINARY payload=BINARY :b
                    OR BINARY payload=BINARY :c OR BINARY payload=BINARY :d
                    OR BINARY payload=BINARY :e OR BINARY payload=BINARY :f)
                    THEN LOWER(SHA2(CAST(payload AS BINARY),256)) ELSE NULL END
                FROM cn100_documents WHERE document_key='auction-mailbox'"#,
                params! {"a"=>a,"b"=>b,"c"=>c,"d"=>d,"e"=>e,"f"=>f},
            )
            .map_err(|_| StoreError::Unavailable)?;
        let (document, document_digest) = match stored {
            None => (
                JourneyDocument {
                    revision: 0,
                    document: None,
                },
                None,
            ),
            Some((revision, Some(index), Some(digest)))
                if revision > 0 && good_digest(&digest) && usize::from(index) < known.len() =>
            {
                (
                    JourneyDocument {
                        revision,
                        document: Some(known[usize::from(index)].clone()),
                    },
                    Some(digest),
                )
            }
            _ => return Err(StoreError::RevisionConflict),
        };
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(ForestEvidence {
            owner: owner.to_owned(),
            selected,
            world_revision,
            world_digest,
            role_digest,
            role_name: name,
            account_created: cached.account.created,
            document,
            document_digest,
        })
    }

    /// Detached, unregistered opaque current-own first-display CAS only.
    /// The existing serialized game caller must independently recheck the
    /// exact real owner/profile/source-observed phase immediately before
    /// this call while holding its current command/auction locks. This
    /// method cannot be called with arbitrary owner/row/document values.
    /// One known doc commit only: no world/account/role/entry/reward write.
    pub(crate) fn commit_forest_first_display_current(
        &self,
        opaque: crate::game::forest_first_display_delivery::ForestDisplayWrite<'_>,
    ) -> Result<JourneyDocument, StoreError> {
        let parts = opaque.into_parts();
        let proof = &parts.evidence;
        let expected = &proof.document;
        let known = canonical_documents(&proof.owner, parts.day)?;
        if proof.world_revision <= 0
            || proof.owner.is_empty()
            || proof.selected == 0
            || proof.role_name.is_empty()
            || proof.account_created <= 0
            || !good_digest(&proof.world_digest)
            || !good_digest(&proof.role_digest)
            || parts.next != known[2]
        {
            return Err(StoreError::InvalidRecord);
        }
        let prior_forms = match (&expected.document, &proof.document_digest) {
            (None, None) if expected.revision == 0 => None,
            (Some(prior), Some(raw_digest))
                if expected.revision > 0
                    && good_digest(raw_digest)
                    && (prior == &known[0] || prior == &known[1]) =>
            {
                Some(canonical_forms(prior)?)
            }
            _ => return Err(StoreError::RevisionConflict),
        };
        let next_revision = expected
            .revision
            .checked_add(1)
            .filter(|r| *r > 0)
            .ok_or(StoreError::InvalidRecord)?;
        let payload = source_state_json::state(&parts.next)?;
        if payload.len() > RECORD_LIMIT {
            return Err(StoreError::InvalidRecord);
        }
        let mut connection = Self::connection(&self.config)?;
        Self::require_schema(&mut connection)?;
        let mut tx = connection
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;

        // Maintain established ordinary world -> document -> exact indexed
        // owner/role lock order. The opaque proposal already contains exact
        // fresh physical proof; locked document probes transfer only scalar
        // revision/digest of its exact canonical expected image.
        let (world_revision, world_digest): (i64, Option<String>) = tx.query_first(
            "SELECT revision,CASE WHEN OCTET_LENGTH(globals_json)<=33554432 AND JSON_TYPE(globals_json)='OBJECT' THEN LOWER(SHA2(CAST(globals_json AS BINARY),256)) ELSE NULL END FROM cn100_world WHERE singleton=1 FOR UPDATE",
        ).map_err(|_| StoreError::Unavailable)?.ok_or(StoreError::InvalidRecord)?;
        if world_revision != proof.world_revision
            || world_digest.as_deref() != Some(proof.world_digest.as_str())
        {
            return Err(StoreError::RevisionConflict);
        }
        let accounts: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_accounts")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let roles: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        if accounts != 1 || roles != 1 {
            return Err(StoreError::RevisionConflict);
        }
        if let Some((native, source)) = &prior_forms {
            let locked: Option<(i64, Option<String>)> = tx
                .exec_first(
                    r#"SELECT revision,CASE WHEN OCTET_LENGTH(payload)<=33554432 AND
                    (BINARY payload=BINARY :native OR BINARY payload=BINARY :source)
                    THEN LOWER(SHA2(CAST(payload AS BINARY),256)) ELSE NULL END
                    FROM cn100_documents WHERE document_key='auction-mailbox' FOR UPDATE"#,
                    params! {"native"=>native,"source"=>source},
                )
                .map_err(|_| StoreError::Unavailable)?;
            if !matches!(locked,
                Some((revision, Some(digest)))
                    if revision == expected.revision && Some(&digest) == proof.document_digest.as_ref()
            ) {
                return Err(StoreError::RevisionConflict);
            }
        } else {
            let locked: Option<i64> = tx.query_first(
                "SELECT revision FROM cn100_documents WHERE document_key='auction-mailbox' FOR UPDATE",
            ).map_err(|_| StoreError::Unavailable)?;
            if locked.is_some() {
                return Err(StoreError::RevisionConflict);
            }
        }
        let metadata = json!({"Id":&proof.owner,"Created":proof.account_created}).to_string();
        let indexed_account: Option<String> = tx.exec_first(
            "SELECT account_id FROM cn100_accounts WHERE BINARY account_id=BINARY :owner AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_REMOVE(snapshot_json,'$.PasswordHash')=CAST(:metadata AS JSON) FOR UPDATE",
            params! {"owner"=>&proof.owner,"metadata"=>metadata},
        ).map_err(|_| StoreError::Unavailable)?;
        if indexed_account.as_deref() != Some(proof.owner.as_str()) {
            return Err(StoreError::RevisionConflict);
        }
        type IndexedRole = (u16, String, u16, String, Option<String>);
        let (id, indexed_owner, slot, name, role_digest): IndexedRole = tx.exec_first(
            "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' THEN LOWER(SHA2(CAST(snapshot_json AS BINARY),256)) ELSE NULL END FROM cn100_characters WHERE character_id=:id AND BINARY account_id=BINARY :owner AND slot_value=0 FOR UPDATE",
            params! {"id"=>proof.selected,"owner"=>&proof.owner},
        ).map_err(|_| StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        if id != proof.selected
            || indexed_owner != proof.owner
            || slot != 0
            || name != proof.role_name
            || role_digest.as_deref() != Some(proof.role_digest.as_str())
        {
            return Err(StoreError::RevisionConflict);
        }
        // Actual selected endpoint, observed source phase, profile generation
        // and service day may change while waiting for SQL locks.
        if !parts.still_current() {
            tx.rollback().map_err(|_| StoreError::Unavailable)?;
            return Err(StoreError::RevisionConflict);
        }
        match prior_forms {
            None => {
                tx.exec_drop(
                    "INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',1,:payload)",
                    params! {"payload"=>&payload},
                ).map_err(|error| match error {
                    mysql::Error::MySqlError(error) if error.code == 1062 => StoreError::RevisionConflict,
                    _ => StoreError::Unavailable,
                })?;
                if tx.affected_rows() != 1 {
                    return Err(StoreError::RevisionConflict);
                }
            }
            Some((native, source)) => {
                let prior_digest = proof
                    .document_digest
                    .as_ref()
                    .ok_or(StoreError::InvalidRecord)?;
                tx.exec_drop(
                    r#"UPDATE cn100_documents SET revision=revision+1,payload=:payload
                    WHERE document_key='auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)<=33554432
                    AND (BINARY payload=BINARY :native OR BINARY payload=BINARY :source)
                    AND LOWER(SHA2(CAST(payload AS BINARY),256))=BINARY :digest"#,
                    params! {"payload"=>&payload,"revision"=>expected.revision,
                        "native"=>native,"source"=>source,"digest"=>prior_digest},
                ).map_err(|_| StoreError::Unavailable)?;
                if tx.affected_rows() != 1 {
                    return Err(StoreError::RevisionConflict);
                }
            }
        }
        let locked_next: Option<(i64, bool)> = match tx.exec_first(
            "SELECT revision,BINARY payload=BINARY :payload FROM cn100_documents WHERE document_key='auction-mailbox' FOR UPDATE",
            params! {"payload"=>&payload},
        ) {
            Ok(row) => row,
            Err(_) => {
                tx.rollback().map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(StoreError::Unavailable);
            }
        };
        if locked_next != Some((next_revision, true)) || !parts.still_current() {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        // Never retry an uncertain commit or report a positive observation
        // from it. Future caller adopts known actual commit then rechecks.
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(JourneyDocument {
            revision: next_revision,
            document: Some(parts.next),
        })
    }
}
