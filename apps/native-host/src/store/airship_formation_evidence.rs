//! Detached A104 read-only current own formation evidence.
//! Future private child of the existing store/airship_first_fleet module.
//! Account credentials and credential-derived digest are never read,
//! serialized, queried as payload, or transferred. No writer or route.
#[path = "airship_navigation_evidence.rs"]
mod navigation_evidence;
pub(crate) use navigation_evidence::KnownNavigation;
#[path = "airship_trade_evidence.rs"]
mod trade_evidence;
pub(crate) use trade_evidence::KnownTrade;
#[path = "airship_rumor_evidence.rs"]
mod rumor_evidence;
pub(crate) use rumor_evidence::KnownRumor;

use super::*;
use crate::store::NativeAccountSnapshot;
use sha2::{Digest, Sha256};

#[derive(Clone, PartialEq)]
pub(crate) struct FormationEvidence {
    owner: String,
    role_id: u16,
    role_name: String,
    world_revision: i64,
    world_digest: String,
    account_ordinal: i32,
    role_digest: String,
    document_digest: String,
    document: JourneyDocument,
}

impl FormationEvidence {
    pub(crate) fn document(&self) -> &JourneyDocument {
        &self.document
    }
    pub(crate) fn same_physical(&self, other: &Self) -> bool {
        self.owner == other.owner
            && self.role_id == other.role_id
            && self.role_name == other.role_name
            && self.world_revision == other.world_revision
            && self.world_digest == other.world_digest
            && self.account_ordinal == other.account_ordinal
            && self.role_digest == other.role_digest
    }
}

fn fingerprint(raw: &str) -> Result<String, StoreError> {
    if raw.len() > RECORD_LIMIT {
        return Err(StoreError::InvalidRecord);
    }
    Ok(format!("{:x}", Sha256::digest(raw.as_bytes())))
}

/// Dedicated formed image prefilter only. Do not relax the actual A103
/// first-fleet reader. The same source shape removes only its existing
/// typed variable fields, with exactly the formed fixed counters.
fn current_formed_document<Q: Queryable>(
    sql: &mut Q,
    owner: &str,
) -> Result<Option<(i64, String)>, StoreError> {
    let mut doc = crate::journey::NativeJourneyCatalog::pinned()?.document(None)?;
    doc.as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .remove("Festivals");
    let mut own = crate::festival::NativeFestivalCatalog::pinned()?.normalize_account(None)?;
    own["Air2557"]["Using"] = serde_json::json!([1]);
    own["Air2557"]["Formations"] = serde_json::json!(1);
    own["Air2557"]["Endurance"] = serde_json::json!(13);
    for (section, keys) in [
        (
            "Air2557",
            &["Day", "Version", "BoxSites", "TreasureSites"][..],
        ),
        ("Ship", &["Day", "Revision", "LastConnect", "Today"][..]),
    ] {
        let map = own[section]
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?;
        for key in keys {
            map.remove(*key).ok_or(StoreError::InvalidRecord)?;
        }
    }
    let doc_default = crate::source_state_json::state(&doc)?;
    let own_fixed = crate::source_state_json::state(&own)?;
    let statement = format!(
        "SELECT revision,CASE WHEN {DOCUMENT_SHAPE} THEN payload ELSE NULL END FROM cn100_documents WHERE document_key='auction-mailbox'"
    );
    let raw: Option<(i64, Option<String>)> = sql
        .exec_first(
            statement,
            params! {"owner"=>owner,"doc_default"=>doc_default,"own_fixed"=>own_fixed},
        )
        .map_err(|_| StoreError::Unavailable)?;
    match raw {
        Some((revision, Some(payload))) if revision > 0 && payload.len() <= RECORD_LIMIT => {
            Ok(Some((revision, payload)))
        }
        None => Ok(None),
        _ => Err(StoreError::RevisionConflict),
    }
}

/// Known source exact commit, not a constructor or authorization.
pub(crate) struct KnownFormation {
    prior: FormationEvidence,
    saved: JourneyDocument,
    dock: Vec<u8>,
    ack: Vec<u8>,
}
impl KnownFormation {
    pub(crate) fn saved(&self) -> &JourneyDocument {
        &self.saved
    }
    pub(crate) fn packets(&self) -> (&[u8], &[u8]) {
        (&self.dock, &self.ack)
    }
    pub(crate) fn matches_formed(&self, current: &FormationEvidence) -> bool {
        self.prior.same_physical(current)
            && current.document == self.saved
            && self
                .saved
                .document
                .as_ref()
                .and_then(|value| crate::source_state_json::state(value).ok())
                .and_then(|raw| fingerprint(&raw).ok())
                .as_ref()
                == Some(&current.document_digest)
    }
}

impl NativeMysqlStore {
    /// Existing actual A103 successful published owner snapshot only.
    /// One RR transaction, aggregate scope and exact indexed metadata.
    /// SQL returns scalar world/role digests and bounded canonical own
    /// first-fleet document only; no full account or foreign role payload.
    pub(crate) fn formation_evidence(
        &self,
        cached: &NativeAccountSnapshot,
        owner: &str,
        selected: u16,
    ) -> Result<FormationEvidence, StoreError> {
        self.formation_read(cached, owner, selected, None)
    }

    /// Separate exact formed retained read; no write or new action.
    pub(crate) fn formed_formation_evidence(
        &self,
        cached: &NativeAccountSnapshot,
        owner: &str,
        selected: u16,
        day: i32,
    ) -> Result<FormationEvidence, StoreError> {
        self.formation_read(cached, owner, selected, Some(day))
    }

    fn formation_read(
        &self,
        cached: &NativeAccountSnapshot,
        owner: &str,
        selected: u16,
        formed: Option<i32>,
    ) -> Result<FormationEvidence, StoreError> {
        let [row] = cached.characters.as_slice() else {
            return Err(StoreError::RevisionConflict);
        };
        if owner.is_empty()
            || owner != cached.account.id
            || cached.revision <= 0
            || !cached.globals.is_object()
            || selected == 0
            || row.id != selected
            || row.account_id != owner
            || row.slot != 0
            || row.level != 1
            || row.job != 2
            || row.state()?.get("grow_type").and_then(Value::as_u64) != Some(1)
        {
            return Err(StoreError::RevisionConflict);
        }
        let expected_world = fingerprint(
            &serde_json::to_string(&cached.globals).map_err(|_| StoreError::InvalidRecord)?,
        )?;
        let expected_role =
            fingerprint(&serde_json::to_string(row).map_err(|_| StoreError::InvalidRecord)?)?;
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
        singleton_owner_scope(&mut tx)?;
        let (revision, world_digest, prior) = current_world(&mut tx, owner, false)?;
        if revision != cached.revision || world_digest != expected_world || prior.is_none() {
            return Err(StoreError::RevisionConflict);
        }
        let (indexed, ordinal): (String, i32) = tx.exec_first(
            "SELECT account_id,ordinal_value FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner",
            params!{"owner"=>owner},
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        if indexed != owner || ordinal < 0 {
            return Err(StoreError::RevisionConflict);
        }
        let (id, indexed_owner, slot, name, digest): IndexedRole = tx.exec_first(
            "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' THEN LOWER(SHA2(CAST(snapshot_json AS BINARY),256)) ELSE NULL END FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0",
            params!{"id"=>selected,"owner"=>owner},
        ).map_err(|_|StoreError::Unavailable)?.ok_or(StoreError::RevisionConflict)?;
        if id != row.id
            || indexed_owner != owner
            || slot != row.slot
            || name != row.name
            || digest.as_deref() != Some(expected_role.as_str())
        {
            return Err(StoreError::RevisionConflict);
        }
        // Reuse only the existing source-canonical bounded own document
        // predicate, not first_fleet_document/current_own_account which
        // would introduce an unwanted credential-derived account digest.
        let found = if formed.is_some() {
            current_formed_document(&mut tx, owner)?
        } else {
            current_document(&mut tx, owner, false)?
        };
        let Some((doc_revision, raw)) = found else {
            return Err(StoreError::RevisionConflict);
        };
        if doc_revision <= 0 {
            return Err(StoreError::RevisionConflict);
        }
        let document_digest = fingerprint(&raw)?;
        let value: Value = serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if !value.is_object() {
            return Err(StoreError::InvalidRecord);
        }
        let document = JourneyDocument {
            revision: doc_revision,
            document: Some(value),
        };
        if let Some(day) = formed {
            let anchor = crate::journey::service_day(0)?;
            if crate::airship_first_fleet::formation::retained_formed_body(
                &document, owner, day, anchor,
            )?
            .is_none()
            {
                return Err(StoreError::RevisionConflict);
            }
        }
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(FormationEvidence {
            owner: owner.to_owned(),
            role_id: selected,
            role_name: row.name.clone(),
            world_revision: revision,
            world_digest,
            account_ordinal: ordinal,
            role_digest: expected_role,
            document_digest,
            document,
        })
    }
    /// Exact one source first formation UPDATE-only; the sealed caller
    /// holds actual auction/header locks and current own publication+ready.
    /// No insert/other doc/role/world/account mutation or retry on unknown.
    pub(crate) fn commit_first_formation_current(
        &self,
        mut opaque: crate::game::FormationWrite<'_>,
    ) -> Result<KnownFormation, StoreError> {
        use crate::airship_first_fleet::formation::{self, ExpectedFormation};
        let prior = opaque.prior().clone();
        let day = opaque.day();
        let anchor = crate::journey::service_day(0)?;
        let Some(ExpectedFormation::First {
            next_document,
            dock,
            ack,
        }) = formation::expected_formation(
            prior.document(),
            &prior.owner,
            day,
            anchor,
            opaque.request(),
        )?
        else {
            return Err(StoreError::RevisionConflict);
        };
        let revision = prior.document.revision;
        let next = revision
            .checked_add(1)
            .filter(|r| revision > 0 && *r > 0)
            .ok_or(StoreError::InvalidRecord)?;
        let payload = crate::source_state_json::state(&next_document)?;
        if payload.len() > RECORD_LIMIT || !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let mut connection = Self::connection(&self.config)?;
        Self::require_schema(&mut connection)?;
        let mut tx = connection
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let world:Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_world WHERE singleton=1 AND revision=:revision AND OCTET_LENGTH(globals_json)<=33554432 AND LOWER(SHA2(CAST(globals_json AS BINARY),256))=BINARY :digest FOR UPDATE",
            params!{"revision"=>prior.world_revision,"digest"=>&prior.world_digest},
        ).map_err(|_|StoreError::Unavailable)?;
        if world != Some(1) {
            return Err(StoreError::RevisionConflict);
        }
        let doc:Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_documents WHERE document_key='auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)<=33554432 AND LOWER(SHA2(CAST(payload AS BINARY),256))=BINARY :digest FOR UPDATE",
            params!{"revision"=>revision,"digest"=>&prior.document_digest},
        ).map_err(|_|StoreError::Unavailable)?;
        if doc != Some(1) {
            return Err(StoreError::RevisionConflict);
        }
        singleton_owner_scope(&mut tx)?;
        let account:Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND ordinal_value=:ordinal AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner FOR UPDATE",
            params!{"owner"=>&prior.owner,"ordinal"=>prior.account_ordinal},
        ).map_err(|_|StoreError::Unavailable)?;
        let role:Option<u8> = tx.exec_first(
            "SELECT 1 FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND BINARY character_name=BINARY :name AND OCTET_LENGTH(snapshot_json)<=33554432 AND LOWER(SHA2(CAST(snapshot_json AS BINARY),256))=BINARY :digest FOR UPDATE",
            params!{"id"=>prior.role_id,"owner"=>&prior.owner,"name"=>&prior.role_name,"digest"=>&prior.role_digest},
        ).map_err(|_|StoreError::Unavailable)?;
        if account != Some(1) || role != Some(1) || !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        tx.exec_drop(
            "UPDATE cn100_documents SET revision=revision+1,payload=:payload WHERE document_key='auction-mailbox' AND revision=:revision AND OCTET_LENGTH(payload)<=33554432 AND LOWER(SHA2(CAST(payload AS BINARY),256))=BINARY :digest",
            params!{"payload"=>&payload,"revision"=>revision,"digest"=>&prior.document_digest},
        ).map_err(|_|StoreError::Unavailable)?;
        if tx.affected_rows() != 1 || !opaque.still_current() {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        // The formed SQL-side shape reader must accept our exact next
        // source image while the UPDATE is still uncommitted. A projector
        // mismatch rolls back rather than leave a known unsupported state.
        let projected = current_formed_document(&mut tx, &prior.owner);
        let exact = projected.as_ref().is_ok_and(|value| {
            value
                .as_ref()
                .is_some_and(|(r, raw)| *r == next && raw == &payload)
        });
        if !exact || !opaque.still_current() {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        let known = KnownFormation {
            prior,
            saved: JourneyDocument {
                revision: next,
                document: Some(next_document),
            },
            dock,
            ack,
        };
        opaque.adopt_known_cache(&known);
        Ok(known)
    }
}
