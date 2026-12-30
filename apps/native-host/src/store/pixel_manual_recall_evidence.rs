//! A096 private same-owner source trip fingerprint and exact one-document CAS.
//! Actual own current selected endpoint is separately proven by future
//! private caller. No credential/hash transport, raw database payload,
//! arbitrary account lookup or archive permission.
use super::{JourneyDocument, NativeAccountSnapshot, NativeMysqlStore, StoreError};
use crate::pixel_entry::manual_recall::{self, SameLiveStage};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::Value;
use sha2::{Digest, Sha256};

const LIMIT: usize = 33_554_432;
fn digest(raw: &str) -> Result<String, StoreError> {
    if raw.len() > LIMIT {
        return Err(StoreError::InvalidRecord);
    }
    Ok(format!("{:x}", Sha256::digest(raw.as_bytes())))
}

#[derive(Clone, PartialEq)]
pub(crate) struct TripEvidence {
    owner: String,
    day: i32,
    role: u16,
    role_name: String,
    ordinal: i32,
    world_revision: i64,
    world_digest: String,
    role_digest: String,
    document_digest: String,
    document: JourneyDocument,
    stage: SameLiveStage,
}

impl TripEvidence {
    pub(crate) fn document(&self) -> &JourneyDocument {
        &self.document
    }
    pub(crate) fn stage(&self) -> SameLiveStage {
        self.stage
    }
    pub(crate) fn same_physical(&self, other: &Self) -> bool {
        self.owner == other.owner
            && self.day == other.day
            && self.role == other.role
            && self.role_name == other.role_name
            && self.ordinal == other.ordinal
            && self.world_revision == other.world_revision
            && self.world_digest == other.world_digest
            && self.role_digest == other.role_digest
    }
}

impl NativeMysqlStore {
    /// Only exact known source canonical image for the selected same
    /// ordinary physical owner, in a consistent read-only transaction.
    /// SQL returns no raw document/world/account/role payload. The exact
    /// document is locally derived from fixed source metadata and SQL
    /// accepts only its precise byte representation and revision.
    pub(crate) fn trip_evidence(
        &self,
        cached: &NativeAccountSnapshot,
        owner: &str,
        selected: u16,
        day: i32,
        stage: SameLiveStage,
    ) -> Result<TripEvidence, StoreError> {
        let [row] = cached.characters.as_slice() else {
            return Err(StoreError::RevisionConflict);
        };
        if owner.is_empty()
            || owner != cached.account.id
            || cached.revision <= 0
            || !cached.globals.is_object()
            || selected == 0
            || day <= 0
            || row.id != selected
            || row.account_id != owner
            || row.slot != 0
            || row.level != 1
            || row.job != 2
            || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        {
            return Err(StoreError::RevisionConflict);
        }
        let expected_world = digest(
            &serde_json::to_string(&cached.globals).map_err(|_| StoreError::InvalidRecord)?,
        )?;
        let expected_role =
            digest(&serde_json::to_string(row).map_err(|_| StoreError::InvalidRecord)?)?;
        let known = manual_recall::exact_document(owner, day, selected, stage)?;
        let expected_raw = crate::source_state_json::state(&known)?;
        let expected_document_digest = digest(&expected_raw)?;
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
        let world: Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_world WHERE singleton=1 AND revision=:revision AND OCTET_LENGTH(globals_json)<=33554432 AND JSON_TYPE(globals_json)='OBJECT' AND LOWER(SHA2(CAST(globals_json AS BINARY),256))=BINARY :digest",
            params!{"revision"=>cached.revision,"digest"=>&expected_world},
        ).map_err(|_|StoreError::Unavailable)?;
        if world != Some(1) {
            return Err(StoreError::RevisionConflict);
        }
        let (indexed, ordinal): (String, i32) = tx.exec_first(
            "SELECT account_id,ordinal_value FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner",
            params!{"owner"=>owner},
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        if indexed != owner || ordinal < 0 {
            return Err(StoreError::RevisionConflict);
        }
        let role: Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND BINARY character_name=BINARY :name AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND LOWER(SHA2(CAST(snapshot_json AS BINARY),256))=BINARY :digest",
            params!{"id"=>selected,"owner"=>owner,"name"=>&row.name,"digest"=>&expected_role},
        ).map_err(|_|StoreError::Unavailable)?;
        if role != Some(1) {
            return Err(StoreError::RevisionConflict);
        }
        let (revision, document_digest): (i64, String) = tx.exec_first(
            "SELECT revision,LOWER(SHA2(CAST(payload AS BINARY),256)) FROM cn100_documents WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox' AND OCTET_LENGTH(payload)<=33554432 AND BINARY payload=BINARY :raw",
            params!{"raw"=>expected_raw},
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        if revision <= 0 || document_digest != expected_document_digest {
            return Err(StoreError::RevisionConflict);
        }
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(TripEvidence {
            owner: owner.to_owned(),
            day,
            role: selected,
            role_name: row.name.clone(),
            ordinal,
            world_revision: cached.revision,
            world_digest: expected_world,
            role_digest: expected_role,
            document_digest,
            document: JourneyDocument {
                revision,
                document: Some(known),
            },
            stage,
        })
    }
    /// Exact next source stage through the private actual live/fresh seal.
    /// No insert, account/world/role mutation, generic document write or
    /// retry after uncertain commit. All indexed evidence is nonsecret.
    pub(crate) fn commit_trip_current(
        &self,
        mut opaque: crate::game::TripWrite<'_>,
    ) -> Result<KnownTrip, StoreError> {
        let prior = opaque.prior().clone();
        let expected = if opaque.projected() {
            manual_recall::expected_interrupted_action(
                prior.document(),
                &prior.owner,
                prior.day,
                prior.role,
                opaque.request(),
            )?
        } else {
            manual_recall::expected_same_live_action(
                prior.document(),
                &prior.owner,
                prior.day,
                prior.role,
                opaque.request(),
            )?
        }
        .ok_or(StoreError::RevisionConflict)?;
        let (next, value) = expected.next_document.ok_or(StoreError::RevisionConflict)?;
        let panel = expected.panel.ok_or(StoreError::RevisionConflict)?;
        let revision = prior.document.revision;
        if revision <= 0 || revision.checked_add(1) != Some(next) || !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let next_stage = match (opaque.projected(), prior.stage) {
            (false, SameLiveStage::Active2) => SameLiveStage::Repeated3,
            (_, SameLiveStage::Repeated3) => SameLiveStage::Returned4,
            _ => return Err(StoreError::RevisionConflict),
        };
        if value != manual_recall::exact_document(&prior.owner, prior.day, prior.role, next_stage)?
        {
            return Err(StoreError::RevisionConflict);
        }
        let payload = crate::source_state_json::state(&value)?;
        let next_digest = digest(&payload)?;
        let mut connection = Self::connection(&self.config)?;
        Self::require_schema(&mut connection)?;
        let mut tx = connection
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let world: Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_world WHERE singleton=1 AND revision=:revision AND OCTET_LENGTH(globals_json)<=33554432 AND JSON_TYPE(globals_json)='OBJECT' AND LOWER(SHA2(CAST(globals_json AS BINARY),256))=BINARY :digest FOR UPDATE",
            params!{"revision"=>prior.world_revision,"digest"=>&prior.world_digest},
        ).map_err(|_|StoreError::Unavailable)?;
        let doc: Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_documents WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)<=33554432 AND LOWER(SHA2(CAST(payload AS BINARY),256))=BINARY :digest FOR UPDATE",
            params!{"revision"=>revision,"digest"=>&prior.document_digest},
        ).map_err(|_|StoreError::Unavailable)?;
        let accounts: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_accounts")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let roles: u64 = tx
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let account: Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND ordinal_value=:ordinal AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner FOR UPDATE",
            params!{"owner"=>&prior.owner,"ordinal"=>prior.ordinal},
        ).map_err(|_|StoreError::Unavailable)?;
        let role: Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND BINARY character_name=BINARY :name AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND LOWER(SHA2(CAST(snapshot_json AS BINARY),256))=BINARY :digest FOR UPDATE",
            params!{"id"=>prior.role,"owner"=>&prior.owner,"name"=>&prior.role_name,"digest"=>&prior.role_digest},
        ).map_err(|_|StoreError::Unavailable)?;
        if world != Some(1)
            || doc != Some(1)
            || accounts != 1
            || roles != 1
            || account != Some(1)
            || role != Some(1)
            || !opaque.still_current()
        {
            return Err(StoreError::RevisionConflict);
        }
        if tx.exec_drop(
            "UPDATE cn100_documents SET revision=revision+1,payload=:payload WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)<=33554432 AND LOWER(SHA2(CAST(payload AS BINARY),256))=BINARY :digest",
            params!{"payload"=>&payload,"revision"=>revision,"digest"=>&prior.document_digest},
        ).is_err() {
            tx.rollback().map_err(|_|StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::Unavailable);
        }
        if tx.affected_rows() != 1 || !opaque.still_current() {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        // The exact next canonical projection is checked while rollback
        // is still possible: no raw payload returned to the application.
        let locked: Result<Option<(i64,String)>,_> = tx.exec_first(
            "SELECT revision,LOWER(SHA2(CAST(payload AS BINARY),256)) FROM cn100_documents WHERE document_key='auction-mailbox' AND BINARY document_key=BINARY 'auction-mailbox' AND OCTET_LENGTH(payload)<=33554432 AND BINARY payload=BINARY :raw",
            params!{"raw"=>&payload},
        );
        if !locked
            .as_ref()
            .is_ok_and(|v| v.as_ref() == Some(&(next, next_digest.clone())))
            || !opaque.still_current()
        {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        let known = KnownTrip {
            prior,
            saved: JourneyDocument {
                revision: next,
                document: Some(value),
            },
            stage: next_stage,
            panel,
            ack: expected.ack,
        };
        opaque.adopt_known_cache(&known);
        Ok(known)
    }
}

pub(crate) struct KnownTrip {
    prior: TripEvidence,
    saved: JourneyDocument,
    stage: SameLiveStage,
    panel: Vec<u8>,
    ack: Vec<u8>,
}
impl KnownTrip {
    pub(crate) fn saved(&self) -> &JourneyDocument {
        &self.saved
    }
    pub(crate) fn packets(&self) -> (&[u8], &[u8]) {
        (&self.panel, &self.ack)
    }
    pub(crate) fn stage(&self) -> SameLiveStage {
        self.stage
    }
    pub(crate) fn matches_current(&self, current: &TripEvidence) -> bool {
        self.prior.same_physical(current)
            && current.stage == self.stage
            && current.document == self.saved
            && self
                .saved
                .document
                .as_ref()
                .and_then(|v| crate::source_state_json::state(v).ok())
                .and_then(|raw| digest(&raw).ok())
                .as_ref()
                == Some(&current.document_digest)
    }
}
