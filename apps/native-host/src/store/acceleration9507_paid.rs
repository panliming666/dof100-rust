//! Next fixed source 9507 payment. Future child of acceleration9501_clear.
//! Only actual private same-session returned 9501 receipt; no fresh entry.
use super::*;
#[path = "acceleration9507_level10_reward.rs"]
mod level10_reward;
#[path = "acceleration9507_role.rs"]
mod next_role;
pub(crate) use level10_reward::VerifiedLevel10Claim;

pub(crate) struct Verified9507Paid {
    paid: OwnRead,
    entered_ticks: i64,
}
impl Verified9507Paid {
    pub(crate) fn matches_current_row(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        ticks: i64,
    ) -> bool {
        ticks == self.entered_ticks
            && snapshot.revision == self.paid.world_revision
            && snapshot.account.id == self.paid.row.account_id
            && snapshot.characters.as_slice() == std::slice::from_ref(&self.paid.row)
            && row == &self.paid.row
            && snapshot.globals["BladeSong"][&self.paid.row.account_id]
                == self.paid.own_registration
    }
}
pub(crate) struct Known9507Paid {
    prepared: PreparedSessionCommand,
    witness: Verified9507Paid,
}
impl Known9507Paid {
    pub(crate) fn into_parts(self) -> (PreparedSessionCommand, Verified9507Paid) {
        (self.prepared, self.witness)
    }
}

// This projection is transaction-local only. Exact expected row comes from
// private source arithmetic, not from a request or raw role eligibility.
fn exact_known_row(
    tx: &mut mysql::Transaction<'_>,
    before: &OwnRead,
    expected: &CharacterRecord,
    revision: i64,
    complement: &str,
) -> Result<OwnRead, StoreError> {
    let owner = &before.row.account_id;
    let role = before.row.id;
    if expected.id != role || expected.account_id != *owner || expected.slot != 0 {
        return Err(StoreError::RevisionConflict);
    }
    if lock_world(tx, owner, revision, &before.world_digest)? != complement {
        return Err(StoreError::RevisionConflict);
    }
    lock_document(tx, &before.document, before.document_digest.as_deref())?;
    exact_indexed_singleton(tx, owner, role)?;
    let account: Option<(String, i32)> = tx
        .exec_first(
            r#"SELECT account_id,ordinal_value FROM cn100_accounts
        WHERE account_id=:owner AND BINARY account_id=BINARY :owner
        AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT'
        AND JSON_TYPE(JSON_EXTRACT(snapshot_json,'$.Id'))='STRING'
        AND BINARY JSON_UNQUOTE(JSON_EXTRACT(snapshot_json,'$.Id'))=BINARY :owner FOR UPDATE"#,
            params! {"owner"=>owner},
        )
        .map_err(|_| StoreError::Unavailable)?;
    if account
        .as_ref()
        .is_none_or(|(id, ord)| id != owner || *ord != before.account_ordinal)
    {
        return Err(StoreError::RevisionConflict);
    }
    let raw = serde_json::to_string(expected).map_err(|_| invalid())?;
    let hash:Option<String>=tx.exec_first(
        r#"SELECT LOWER(SHA2(CAST(snapshot_json AS BINARY),256))
        FROM cn100_characters WHERE character_id=:role AND account_id=:owner AND BINARY account_id=BINARY :owner
        AND slot_value=0 AND BINARY character_name=BINARY :name
        AND OCTET_LENGTH(snapshot_json)<=33554432 AND JSON_TYPE(snapshot_json)='OBJECT'
        AND CAST(snapshot_json AS JSON)=CAST(:expected AS JSON) FOR UPDATE"#,
        params!{"owner"=>owner,"role"=>role,"name"=>&expected.name,"expected"=>raw}).map_err(|_|StoreError::Unavailable)?;
    let hash = hash
        .filter(|x| digest(x))
        .ok_or(StoreError::RevisionConflict)?;
    let observed = world_read(tx, owner)?;
    if observed.0 != revision
        || observed.1 != before.world_digest
        || observed.4 != before.adventure_login_day
        || observed.5 != before.adventure_login_days
    {
        return Err(StoreError::RevisionConflict);
    }
    registration_matches(
        tx,
        owner,
        revision,
        &before.world_digest,
        &before.own_registration,
    )?;
    let mut after = before.clone();
    after.row = expected.clone();
    after.role_digest = hash;
    after.world_revision = revision;
    Ok(after)
}
impl NativeMysqlStore {
    pub(crate) fn commit_next9507_paid(
        &self,
        opaque: &crate::game::acceleration9501_delivery::Next9507Current<'_>,
        entered_ticks: i64,
        request: &[u8],
        now: i64,
    ) -> Result<Known9507Paid, StoreError> {
        if request != [35, 37, 0, 0, 2] || entered_ticks <= 0 || !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let old = opaque.paid9501();
        let settled = opaque.settled9501();
        let prior = &settled.settled;
        let candidate =
            next_role::next_paid_candidate(&prior.row, now)?.ok_or(StoreError::RevisionConflict)?;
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
                &prior.row.account_id,
                prior.world_revision,
                &prior.world_digest,
            )?;
            let before = exact_settled_after_read(&mut tx, old, &prior.row, &complement)?;
            if !settled.matches_current_read(&before) || !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let raw = serde_json::to_string(&candidate).map_err(|_| invalid())?;
            tx.exec_drop("UPDATE cn100_characters SET snapshot_json=:next WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND LOWER(SHA2(CAST(snapshot_json AS BINARY),256))=BINARY :digest",
                params!{"next"=>raw,"id"=>prior.row.id,"owner"=>&prior.row.account_id,"digest"=>&prior.role_digest}).map_err(|_|StoreError::Unavailable)?;
            if tx.affected_rows() != 1 || !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let revision = prior.world_revision.checked_add(1).ok_or_else(invalid)?;
            tx.exec_drop("UPDATE cn100_world SET revision=:next WHERE singleton=1 AND revision=:old AND LOWER(SHA2(CAST(globals_json AS BINARY),256))=BINARY :digest",
                params!{"next"=>revision,"old"=>prior.world_revision,"digest"=>&prior.world_digest}).map_err(|_|StoreError::Unavailable)?;
            if tx.affected_rows() != 1 || !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let after = exact_known_row(&mut tx, prior, &candidate, revision, &complement)?;
            if after.role_digest == prior.role_digest || !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let mut snapshot = opaque.snapshot().clone();
            snapshot.revision = revision;
            snapshot.characters = vec![after.row.clone()];
            Ok(Known9507Paid {
                prepared: PreparedSessionCommand {
                    snapshot,
                    character: after.row.clone(),
                    packets: Vec::new(),
                },
                witness: Verified9507Paid {
                    paid: after,
                    entered_ticks,
                },
            })
        })();
        let known = match result {
            Ok(v) => v,
            Err(e) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(e);
            }
        };
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(known)
    }
    pub(crate) fn verify_next9507_paid(&self, paid: &Verified9507Paid) -> Result<bool, StoreError> {
        let before = &paid.paid;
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
                &before.row.account_id,
                before.world_revision,
                &before.world_digest,
            )?;
            Ok(exact_known_row(
                &mut tx,
                before,
                &before.row,
                before.world_revision,
                &complement,
            )? == *before)
        })();
        tx.rollback()
            .map_err(|_| StoreError::CommitOutcomeUnknown)?;
        result
    }
}

pub(crate) struct Verified9507Settled {
    settled: OwnRead,
    entered_ticks: i64,
}
impl Verified9507Settled {
    pub(crate) fn document(&self) -> &JourneyDocument {
        &self.settled.document
    }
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
}
pub(crate) struct Known9507Settled {
    prepared: PreparedSessionCommand,
    witness: Verified9507Settled,
}
impl Known9507Settled {
    pub(crate) fn into_parts(self) -> (PreparedSessionCommand, Verified9507Settled) {
        (self.prepared, self.witness)
    }
}
impl NativeMysqlStore {
    pub(crate) fn commit_next9507_clear(
        &self,
        opaque: &crate::game::acceleration9507_delivery::ClearCurrent<'_>,
    ) -> Result<Known9507Settled, StoreError> {
        if !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let paid = opaque.paid();
        let prior = &paid.paid;
        let candidate =
            next_role::next_clear_candidate(&prior.row)?.ok_or(StoreError::RevisionConflict)?;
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
                &prior.row.account_id,
                prior.world_revision,
                &prior.world_digest,
            )?;
            if exact_known_row(
                &mut tx,
                prior,
                &prior.row,
                prior.world_revision,
                &complement,
            )? != *prior
                || !opaque.still_current()
            {
                return Err(StoreError::RevisionConflict);
            }
            let raw = serde_json::to_string(&candidate).map_err(|_| invalid())?;
            tx.exec_drop("UPDATE cn100_characters SET snapshot_json=:next WHERE character_id=:id AND account_id=:owner AND BINARY account_id=BINARY :owner AND slot_value=0 AND LOWER(SHA2(CAST(snapshot_json AS BINARY),256))=BINARY :digest",
                params!{"next"=>raw,"id"=>prior.row.id,"owner"=>&prior.row.account_id,"digest"=>&prior.role_digest}).map_err(|_|StoreError::Unavailable)?;
            if tx.affected_rows() != 1 || !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let revision = prior.world_revision.checked_add(1).ok_or_else(invalid)?;
            tx.exec_drop("UPDATE cn100_world SET revision=:next WHERE singleton=1 AND revision=:old AND LOWER(SHA2(CAST(globals_json AS BINARY),256))=BINARY :digest",
                params!{"next"=>revision,"old"=>prior.world_revision,"digest"=>&prior.world_digest}).map_err(|_|StoreError::Unavailable)?;
            if tx.affected_rows() != 1 || !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let after = exact_known_row(&mut tx, prior, &candidate, revision, &complement)?;
            if after.role_digest == prior.role_digest || !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let mut snapshot = opaque.snapshot().clone();
            snapshot.revision = revision;
            snapshot.characters = vec![after.row.clone()];
            Ok(Known9507Settled {
                prepared: PreparedSessionCommand {
                    snapshot,
                    character: after.row.clone(),
                    packets: Vec::new(),
                },
                witness: Verified9507Settled {
                    settled: after,
                    entered_ticks: paid.entered_ticks,
                },
            })
        })();
        let known = match result {
            Ok(v) => v,
            Err(e) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(e);
            }
        };
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(known)
    }
    pub(crate) fn verify_next9507_settled(
        &self,
        paid: &Verified9507Paid,
        settled: &Verified9507Settled,
    ) -> Result<bool, StoreError> {
        if paid.entered_ticks != settled.entered_ticks {
            return Ok(false);
        }
        let before = &paid.paid;
        let expected =
            next_role::next_clear_candidate(&before.row)?.ok_or(StoreError::RevisionConflict)?;
        if settled.settled.row != expected
            || before.world_revision.checked_add(1) != Some(settled.settled.world_revision)
        {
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
                &before.row.account_id,
                settled.settled.world_revision,
                &before.world_digest,
            )?;
            Ok(exact_known_row(
                &mut tx,
                before,
                &expected,
                settled.settled.world_revision,
                &complement,
            )? == settled.settled)
        })();
        tx.rollback()
            .map_err(|_| StoreError::CommitOutcomeUnknown)?;
        result
    }
}

#[path = "acceleration9502_paid.rs"]
mod next9502;
pub(crate) use next9502::{
    Verified9502Paid, Verified9502Settled, Verified9503Paid, Verified9503Settled,
};

pub(crate) use next9502::Verified9503Reward;
