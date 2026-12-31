//! Private actual after-read for the exact first 9501 source clear.
//! Future child of store::growth_welcome_first::acceleration9501_paid.
//! Not registered. No mutation or generic higher-level owner read.
//! The future genuine terminal holder must perform the original locked CAS,
//! then verify this before commit. This function does not issue a token.
use super::*;

fn exact_settled_after_read(
    tx: &mut mysql::Transaction<'_>,
    paid: &VerifiedAcceleration9501Entry,
    expected: &CharacterRecord,
    expected_complement: &str,
) -> Result<OwnRead, StoreError> {
    let prior = &paid.paid;
    let Some(source_candidate) = clear_role::fixed_clear_candidate(&prior.row)? else {
        return Err(StoreError::RevisionConflict);
    };
    // Do not accept any externally chosen Lv5 row.
    if *expected != source_candidate {
        return Err(StoreError::RevisionConflict);
    }
    let owner = &prior.row.account_id;
    let role = prior.row.id;
    let revision = prior.world_revision.checked_add(1).ok_or_else(invalid)?;
    let complement = lock_world(tx, owner, revision, &prior.world_digest)?;
    if complement != expected_complement {
        return Err(StoreError::RevisionConflict);
    }
    lock_document(tx, &prior.document, prior.document_digest.as_deref())?;
    exact_indexed_singleton(tx, owner, role)?;
    // Same indexed current owner and role shape as the old Lv2 read. The only
    // allowed new row is exact whole candidate equality; never expose raw.
    let account: Option<(String, i32)> = tx
        .exec_first(
            r#"SELECT account_id,ordinal_value FROM cn100_accounts
        WHERE account_id=:owner AND BINARY account_id=BINARY :owner
        AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT'
        AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING'
        AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner
        FOR UPDATE"#,
            params! {"owner"=>owner},
        )
        .map_err(|_| StoreError::Unavailable)?;
    if account
        .as_ref()
        .is_none_or(|(id, ordinal)| id != owner || *ordinal != prior.account_ordinal)
    {
        return Err(StoreError::RevisionConflict);
    }
    let candidate = serde_json::to_string(&source_candidate).map_err(|_| invalid())?;
    let role_hash: Option<String> = tx.exec_first(
        r#"SELECT LOWER(SHA2(CAST(snapshot_json AS BINARY),256))
        FROM cn100_characters WHERE character_id=:role AND account_id=:owner
        AND BINARY account_id=BINARY :owner AND slot_value=0
        AND BINARY character_name=BINARY :name
        AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT'
        AND CAST(snapshot_json AS JSON)=CAST(:candidate AS JSON)
        FOR UPDATE"#,
        params!{"owner"=>owner,"role"=>role,"name"=>&source_candidate.name,"candidate"=>candidate},
    ).map_err(|_| StoreError::Unavailable)?;
    let role_hash = role_hash
        .filter(|v| digest(v))
        .ok_or(StoreError::RevisionConflict)?;
    let observed = world_read(tx, owner)?;
    if observed.0 != revision
        || observed.1 != prior.world_digest
        || observed.4 != prior.adventure_login_day
        || observed.5 != prior.adventure_login_days
    {
        return Err(StoreError::RevisionConflict);
    }
    registration_matches(
        tx,
        owner,
        revision,
        &prior.world_digest,
        &prior.own_registration,
    )?;
    let mut after = prior.clone();
    after.row = source_candidate;
    after.role_digest = role_hash;
    after.world_revision = revision;
    if !clear_role::observed_clear_after(prior, &after)? {
        return Err(StoreError::RevisionConflict);
    }
    Ok(after)
}

// Only the actual game-side private terminal scope can supply this opaque
// current run. It is acquired after all eleven server-created original actors
// in all three actual loaded rooms, and is rechecked under the existing locks.
// No request field, saved marker, count, or raw role can construct it.
pub(crate) struct Known9501Settled {
    prepared: PreparedSessionCommand,
    settled: OwnRead,
    entered_ticks: i64,
}
impl Known9501Settled {
    pub(crate) fn into_parts(self) -> (PreparedSessionCommand, Verified9501Settled) {
        (
            self.prepared,
            Verified9501Settled {
                settled: self.settled,
                entered_ticks: self.entered_ticks,
            },
        )
    }
}

/// Opaque and nonserialized. Only a successful known actual transaction below
/// may produce one; comparison of raw persisted rows never constructs it.
pub(crate) struct Verified9501Settled {
    settled: OwnRead,
    entered_ticks: i64,
}
impl Verified9501Settled {
    pub(crate) fn matches_current_row(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        ticks: i64,
    ) -> bool {
        ticks == self.entered_ticks
            && snapshot.revision == self.settled.world_revision
            && snapshot.account.id == self.settled.row.account_id
            && snapshot.characters.as_slice() == std::slice::from_ref(&self.settled.row)
            && row == &self.settled.row
            && snapshot.globals["BladeSong"][&self.settled.row.account_id]
                == self.settled.own_registration
    }
    pub(crate) fn matches_current_read(&self, actual: &OwnRead) -> bool {
        actual == &self.settled
    }
}

// The future private terminal scope is owned by the exact actual room stage
// wrapper. Its checks must not read the DB under these store locks.
impl NativeMysqlStore {
    pub(crate) fn commit_first9501_clear(
        &self,
        opaque: &crate::game::acceleration9501_delivery::ClearCurrent<'_>,
    ) -> Result<Known9501Settled, StoreError> {
        if !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let paid = opaque.paid();
        let prior = &paid.paid;
        let expected_snapshot = opaque.snapshot();
        if !paid.matches_current_row(expected_snapshot, &prior.row, paid.entered_ticks)
            || prior.pending_roster_read.is_some()
            || prior.own_cera != 0
        {
            return Err(StoreError::RevisionConflict);
        }
        let candidate =
            clear_role::fixed_clear_candidate(&prior.row)?.ok_or(StoreError::RevisionConflict)?;
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let result = (|| {
            let complement = lock_stage(
                &mut tx,
                prior,
                prior.world_revision,
                &prior.world_digest,
                &prior.own_registration,
                &prior.document,
                prior.document_digest.as_deref(),
            )?;
            if !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let raw = serde_json::to_string(&candidate).map_err(|_| invalid())?;
            tx.exec_drop(
                "UPDATE cn100_characters SET snapshot_json=:next WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND LOWER(SHA2(CAST(snapshot_json AS BINARY),256))=BINARY :digest",
                params!{"next"=>raw,"id"=>prior.row.id,"owner"=>&prior.row.account_id,"digest"=>&prior.role_digest},
            ).map_err(|_| StoreError::Unavailable)?;
            if tx.affected_rows() != 1 || !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let revision = prior.world_revision.checked_add(1).ok_or_else(invalid)?;
            tx.exec_drop(
                "UPDATE cn100_world SET revision=:next WHERE singleton=1 AND revision=:old AND LOWER(SHA2(CAST(globals_json AS BINARY),256))=BINARY :digest",
                params!{"next"=>revision,"old"=>prior.world_revision,"digest"=>&prior.world_digest},
            ).map_err(|_| StoreError::Unavailable)?;
            if tx.affected_rows() != 1 || !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let after = exact_settled_after_read(&mut tx, paid, &candidate, &complement)?;
            if !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let mut snapshot = expected_snapshot.clone();
            snapshot.revision = revision;
            snapshot.characters = vec![after.row.clone()];
            Ok((
                PreparedSessionCommand {
                    snapshot,
                    character: after.row.clone(),
                    packets: Vec::new(),
                },
                after,
            ))
        })();
        let (prepared, settled) = match result {
            Ok(known) => known,
            Err(error) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(error);
            }
        };
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(Known9501Settled {
            prepared,
            settled,
            entered_ticks: paid.entered_ticks,
        })
    }
}

// Actual independent post-commit retained read for the same current run.
// Locks only original verified singleton owner/role/world/document, no write.
impl NativeMysqlStore {
    pub(crate) fn verify_first9501_settled(
        &self,
        paid: &VerifiedAcceleration9501Entry,
        settled: &Verified9501Settled,
    ) -> Result<bool, StoreError> {
        if paid.entered_ticks != settled.entered_ticks {
            return Ok(false);
        }
        let mut conn = Self::connection(&self.config)?;
        Self::require_schema(&mut conn)?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::RepeatableRead)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        let result = (|| {
            let complement = lock_world(
                &mut tx,
                &settled.settled.row.account_id,
                settled.settled.world_revision,
                &settled.settled.world_digest,
            )?;
            let actual =
                exact_settled_after_read(&mut tx, paid, &settled.settled.row, &complement)?;
            Ok(settled.matches_current_read(&actual))
        })();
        tx.rollback()
            .map_err(|_| StoreError::CommitOutcomeUnknown)?;
        result
    }
}

#[path = "acceleration9507_paid.rs"]
mod next9507;
pub(crate) use next9507::{
    Verified9502Paid, Verified9502Settled, Verified9503Paid, Verified9503Settled, Verified9507Paid,
    Verified9507Settled, VerifiedLevel10Claim,
};

pub(crate) use next9507::Verified9503Reward;
