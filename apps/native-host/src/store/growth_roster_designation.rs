//! A032 detached source-first exact own CharacterList growth registration.
//! No runtime or module registration, no credential-derived account data,
//! generic account/role writer, choice/progress/reward/delete or other grant.
//! The only write consumes future sealed actual current C1/C8 evidence and
//! derives exact own missing-zero normalization + first source record.
use super::{CharacterRecord, NativeMysqlStore, StoreError};
use crate::{
    game::growth_roster_designation_delivery::VerifiedRosterDesignation,
    growth_roster_designation::OwnerView,
};
use mysql::{AccessMode, IsolationLevel, TxOpts, params, prelude::Queryable};
use serde_json::Value;

const LIMIT: usize = 33_554_432;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| matches!(b,b'0'..=b'9'|b'a'..=b'f'))
}
#[derive(Clone, PartialEq, Eq)]
enum DocGuard {
    Absent,
    ExactDefault { revision: i64, digest: String },
}

/// No raw world/account/credential output. Exact raw world and complementary
/// JSON projection digests bind all untouched fields without transporting
/// them. Own source record only, bounded actual indexed own role.
#[derive(Clone, PartialEq)]
pub(crate) struct RosterRead {
    pub(crate) view: OwnerView,
    world_digest: String,
    unrelated_digest: String,
    account_ordinal: i32,
    role_digest: String,
    document: DocGuard,
}
impl RosterRead {
    fn other_unchanged(&self, next: &Self) -> bool {
        self.unrelated_digest == next.unrelated_digest
            && self.account_ordinal == next.account_ordinal
            && self.role_digest == next.role_digest
            && self.document == next.document
            && self.view.account == next.view.account
            && self.view.row == next.view.row
            && self.view.physical_role_cera == next.view.physical_role_cera
    }
}

fn singleton_counts(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    selected: u16,
) -> Result<(), StoreError> {
    let accounts: u64 = tx
        .query_first("SELECT COUNT(*) FROM cn100_accounts")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or_else(invalid)?;
    let roles: u64 = tx
        .query_first("SELECT COUNT(*) FROM cn100_characters")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or_else(invalid)?;
    let own_accounts:u64=tx.exec_first("SELECT COUNT(*) FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner",params!{"owner"=>owner}).map_err(|_|StoreError::Unavailable)?.ok_or_else(invalid)?;
    let own_roles:u64=tx.exec_first("SELECT COUNT(*) FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0",params!{"id"=>selected,"owner"=>owner}).map_err(|_|StoreError::Unavailable)?.ok_or_else(invalid)?;
    if (accounts, roles, own_accounts, own_roles) != (1, 1, 1, 1) {
        return Err(StoreError::RevisionConflict);
    }
    Ok(())
}
fn doc_guard(tx: &mut mysql::Transaction<'_>, locked: bool) -> Result<DocGuard, StoreError> {
    // This exact generated ordinary source scope is either no document or
    // the untouched original default auction document; no arbitrary
    // mailbox/other payload is selected or inserted.
    let count: u64 = tx
        .query_first("SELECT COUNT(*) FROM cn100_documents")
        .map_err(|_| StoreError::Unavailable)?
        .ok_or_else(invalid)?;
    match count {
        0 => Ok(DocGuard::Absent),
        1 => {
            let expected = crate::source_state_json::state(&crate::mailbox::default_document())?;
            let suffix = if locked { " FOR UPDATE" } else { "" };
            let query = format!(
                r#"SELECT revision,CASE WHEN OCTET_LENGTH(payload)<=33554432 AND JSON_TYPE(payload)='OBJECT'
                AND CAST(payload AS JSON)=CAST(:expected AS JSON)
                THEN LOWER(SHA2(CAST(payload AS BINARY),256)) ELSE NULL END
                FROM cn100_documents WHERE document_key='auction-mailbox'{suffix}"#
            );
            let (revision, hash): (i64, Option<String>) = tx
                .exec_first(query, params! {"expected"=>expected})
                .map_err(|_| StoreError::Unavailable)?
                .ok_or(StoreError::RevisionConflict)?;
            let hash = hash
                .filter(|v| digest(v))
                .ok_or(StoreError::RevisionConflict)?;
            if revision <= 0 {
                return Err(StoreError::RevisionConflict);
            }
            Ok(DocGuard::ExactDefault {
                revision,
                digest: hash,
            })
        }
        _ => Err(StoreError::RevisionConflict),
    }
}

fn current_read(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    selected: u16,
    locked: bool,
) -> Result<RosterRead, StoreError> {
    if owner.is_empty() || selected == 0 {
        return Err(invalid());
    }
    let suffix = if locked { " FOR UPDATE" } else { "" };
    // Exact world lock first serializes ordinary source roster writers.
    // Digest complementary canonical SQL JSON after removing exactly the
    // two candidate own keys, so any unrelated semantic change is visible
    // without returning raw global state.
    let query = format!(
        r#"SELECT revision,
        CASE WHEN OCTET_LENGTH(globals_json)<=33554432 AND JSON_TYPE(globals_json)='OBJECT'
            THEN LOWER(SHA2(CAST(globals_json AS BINARY),256)) ELSE NULL END,
        CASE WHEN OCTET_LENGTH(globals_json)<=33554432 AND JSON_TYPE(globals_json)='OBJECT'
            THEN LOWER(SHA2(CAST(JSON_REMOVE(globals_json,CONCAT('$.BladeSong.',JSON_QUOTE(:owner)),CONCAT('$.AccountCera.',JSON_QUOTE(:owner))) AS BINARY),256)) ELSE NULL END,
        JSON_TYPE(JSON_EXTRACT(globals_json,'$.BladeSong')),
        JSON_LENGTH(JSON_EXTRACT(globals_json,'$.BladeSong')),
        CASE WHEN JSON_TYPE(JSON_EXTRACT(globals_json,'$.BladeSong'))='OBJECT'
            AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.BladeSong'))=1
            AND JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.BladeSong.',JSON_QUOTE(:owner))))='OBJECT'
            AND OCTET_LENGTH(JSON_EXTRACT(globals_json,CONCAT('$.BladeSong.',JSON_QUOTE(:owner))))<=33554432
            THEN CAST(JSON_EXTRACT(globals_json,CONCAT('$.BladeSong.',JSON_QUOTE(:owner))) AS CHAR) ELSE NULL END,
        JSON_TYPE(JSON_EXTRACT(globals_json,'$.AccountCera')),
        JSON_LENGTH(JSON_EXTRACT(globals_json,'$.AccountCera')),
        CASE WHEN JSON_TYPE(JSON_EXTRACT(globals_json,'$.AccountCera'))='OBJECT'
            AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.AccountCera'))=1
            AND JSON_TYPE(JSON_EXTRACT(globals_json,CONCAT('$.AccountCera.',JSON_QUOTE(:owner)))) IN ('INTEGER','UNSIGNED INTEGER')
            THEN JSON_UNQUOTE(JSON_EXTRACT(globals_json,CONCAT('$.AccountCera.',JSON_QUOTE(:owner)))) ELSE NULL END
        FROM cn100_world WHERE singleton=1{suffix}"#
    );
    type World = (
        i64,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<u64>,
        Option<String>,
        Option<String>,
        Option<u64>,
        Option<String>,
    );
    let (
        revision,
        world_digest,
        unrelated_digest,
        blade_kind,
        blade_count,
        registration_raw,
        cera_kind,
        cera_count,
        cera_raw,
    ): World = tx
        .exec_first(query, params! {"owner"=>owner})
        .map_err(|_| StoreError::Unavailable)?
        .ok_or_else(invalid)?;
    let world_digest = world_digest.filter(|v| digest(v)).ok_or_else(invalid)?;
    let unrelated_digest = unrelated_digest.filter(|v| digest(v)).ok_or_else(invalid)?;
    if revision <= 0
        || blade_kind.as_deref() != Some("OBJECT")
        || cera_kind.as_deref() != Some("OBJECT")
    {
        return Err(StoreError::RevisionConflict);
    }
    let own_registration = match (blade_count, registration_raw) {
        (Some(0), None) => None,
        (Some(1), Some(raw)) if raw.len() <= LIMIT => {
            let value: Value = serde_json::from_str(&raw).map_err(|_| invalid())?;
            if !value.is_object() {
                return Err(StoreError::RevisionConflict);
            }
            Some(value)
        }
        _ => return Err(StoreError::RevisionConflict),
    };
    let own_cera = match (cera_count, cera_raw.as_deref()) {
        (Some(0), None) => None,
        (Some(1), Some("0")) => Some(0),
        _ => return Err(StoreError::RevisionConflict),
    };
    // Only actual source canonical missing/missing or registered/own zero.
    if own_registration.is_some() != own_cera.is_some() {
        return Err(StoreError::RevisionConflict);
    }
    singleton_counts(tx, owner, selected)?;
    // World -> exact source default/absent doc -> indexed own account
    // metadata -> exact own physical role. Account raw/password/hash
    // remains inside SQL, no account digest is transported.
    let document = doc_guard(tx, locked)?;
    let account_query = format!(
        "SELECT account_id,ordinal_value FROM cn100_accounts WHERE account_id=:owner AND BINARY account_id=BINARY :owner AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING' AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner{suffix}"
    );
    let (account_id, account_ordinal): (String, i32) = tx
        .exec_first(account_query, params! {"owner"=>owner})
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::RevisionConflict)?;
    if account_id != owner || account_ordinal < 0 {
        return Err(StoreError::RevisionConflict);
    }
    let role_query = format!(
        "SELECT character_id,account_id,slot_value,character_name,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' THEN snapshot_json ELSE NULL END,CASE WHEN OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT' THEN LOWER(SHA2(CAST(snapshot_json AS BINARY),256)) ELSE NULL END FROM cn100_characters WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0{suffix}"
    );
    type Role = (u16, String, u16, String, Option<String>, Option<String>);
    let (id, indexed, slot, name, raw, role_digest): Role = tx
        .exec_first(role_query, params! {"owner"=>owner,"id"=>selected})
        .map_err(|_| StoreError::Unavailable)?
        .ok_or(StoreError::RevisionConflict)?;
    let raw = raw.filter(|v| v.len() <= LIMIT).ok_or_else(invalid)?;
    let role_digest = role_digest.filter(|v| digest(v)).ok_or_else(invalid)?;
    let row: CharacterRecord = serde_json::from_str(&raw).map_err(|_| invalid())?;
    if id != selected
        || indexed != owner
        || slot != 0
        || row.id != id
        || row.account_id != indexed
        || row.slot != slot
        || row.name != name
        || row.job != 2
        || !crate::growth_roster_designation::supported_designation_role(&row)
    {
        return Err(StoreError::RevisionConflict);
    }
    let state = row.state()?;
    if state.get("grow_type").and_then(Value::as_u64) != Some(1)
        || state.get("blade_song").is_some()
        || state.get("cera").is_some_and(|v| v.as_i64() != Some(0))
    {
        return Err(StoreError::RevisionConflict);
    }
    Ok(RosterRead {
        view: OwnerView {
            revision,
            account: owner.to_owned(),
            row,
            own_registration,
            own_cera,
            physical_role_cera: 0,
        },
        world_digest,
        unrelated_digest,
        account_ordinal,
        role_digest,
        document,
    })
}

pub(crate) struct KnownRosterDesignation {
    saved: RosterRead,
    current: bool,
}
impl KnownRosterDesignation {
    pub(crate) fn saved(&self) -> &RosterRead {
        &self.saved
    }
    pub(crate) fn current(&self) -> bool {
        self.current
    }
}

/// Only exact known committed first record, or the separately proven
/// definite server-signaled rollback with exact unchanged current prior.
/// A future caller publishes the original refusal only for the latter.
pub(crate) enum RosterWriteOutcome {
    Committed(Box<KnownRosterDesignation>),
    DefiniteRollback,
}

impl NativeMysqlStore {
    pub(crate) fn growth_roster_current_read(
        &self,
        owner: &str,
        selected: u16,
    ) -> Result<RosterRead, StoreError> {
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default()
                    .set_isolation_level(Some(IsolationLevel::RepeatableRead))
                    .set_access_mode(Some(AccessMode::ReadOnly))
                    .set_with_consistent_snapshot(true),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let view = current_read(&mut tx, owner, selected, false)?;
        tx.rollback().map_err(|_| StoreError::Unavailable)?;
        Ok(view)
    }

    /// Only future opaque actual current first C1/C8 request. SQL writes
    /// exactly two own source keys (first BladeSong image and missing zero
    /// Cera) in one existing world CAS. No generic payload, role, document,
    /// account, other wallet, progression, choice or reward writer.
    pub(crate) fn commit_growth_roster_first(
        &self,
        mut opaque: VerifiedRosterDesignation<'_>,
    ) -> Result<RosterWriteOutcome, StoreError> {
        let owner = opaque.prior().view.account.clone();
        let selected = opaque.prior().view.row.id;
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let locked = current_read(&mut tx, &owner, selected, true)?;
        if &locked != opaque.prior()
            || locked.view.own_registration.is_some()
            || locked.view.own_cera.is_some()
        {
            return Err(StoreError::RevisionConflict);
        }
        let plan = opaque.locked_first(&locked)?;
        if plan.prior() != &locked.view || !opaque.still_current(&plan)? {
            return Err(StoreError::RevisionConflict);
        }
        let revision = locked.view.revision;
        let next = revision
            .checked_add(1)
            .filter(|v| *v > 0)
            .ok_or_else(invalid)?;
        let image = crate::source_state_json::state(plan.image())?;
        if image.len() > LIMIT {
            return Err(invalid());
        }
        if let Err(error) = tx.exec_drop(
            r#"UPDATE cn100_world SET revision=:next,
              globals_json=JSON_SET(globals_json,
                CONCAT('$.BladeSong.',JSON_QUOTE(:owner)),CAST(:image AS JSON),
                CONCAT('$.AccountCera.',JSON_QUOTE(:owner)),0)
              WHERE singleton=1 AND revision=:revision
                AND BINARY LOWER(SHA2(CAST(globals_json AS BINARY),256))=BINARY :digest
                AND JSON_TYPE(JSON_EXTRACT(globals_json,'$.BladeSong'))='OBJECT'
                AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.BladeSong'))=0
                AND JSON_TYPE(JSON_EXTRACT(globals_json,'$.AccountCera'))='OBJECT'
                AND JSON_LENGTH(JSON_EXTRACT(globals_json,'$.AccountCera'))=0"#,
            params!{"next"=>next,"owner"=>&owner,"image"=>image,"revision"=>revision,"digest"=>&locked.world_digest},
        ) {
            // Exact source SaveBladeSong failure: the isolated SQL trigger
            // raises a definite server SIGNAL (1644). Never assume failure
            // is safe to repeat until explicit rollback and exact unchanged
            // fresh actual current prior have both been established.
            let definite = matches!(&error,mysql::Error::MySqlError(server) if server.code==1644);
            tx.rollback().map_err(|_|StoreError::CommitOutcomeUnknown)?;
            if definite {
                let fresh=self.growth_roster_current_read(&owner,selected)?;
                if fresh==locked&&opaque.finish_definite_rollback(&fresh,&plan)?{
                    return Ok(RosterWriteOutcome::DefiniteRollback);
                }
            }
            return Err(StoreError::Unavailable);
        }
        if tx.affected_rows() != 1 {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        // Re-evaluate exact SQL bounded own scope under locks before commit,
        // verify every unrelated canonical world field and role/document
        // metadata retained; no post-image read failure becomes a success.
        let after = match current_read(&mut tx, &owner, selected, true) {
            Ok(after) => after,
            Err(error) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(error);
            }
        };
        let still_current = match opaque.still_current(&plan) {
            Ok(valid) => valid,
            Err(error) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(error);
            }
        };
        if after.view.revision != next
            || !locked.other_unchanged(&after)
            || after.view.own_registration.as_ref() != Some(plan.image())
            || after.view.own_cera != Some(0)
            || !still_current
        {
            tx.rollback()
                .map_err(|_| StoreError::CommitOutcomeUnknown)?;
            return Err(StoreError::RevisionConflict);
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        let mut known = KnownRosterDesignation {
            saved: after,
            current: false,
        };
        known.current = opaque.finish_known(&known);
        Ok(RosterWriteOutcome::Committed(Box::new(known)))
    }
}

#[path = "growth_roster_prior_zero.rs"]
mod prior_zero;
pub(crate) use prior_zero::PriorZeroRead;

/// Private exact pending ordinary own source read for the growth welcome stage.
pub(super) fn compare_pending_for_welcome(
    tx: &mut mysql::Transaction<'_>,
    owner: &str,
    role: u16,
) -> Result<RosterRead, StoreError> {
    current_read(tx, owner, role, false)
}
