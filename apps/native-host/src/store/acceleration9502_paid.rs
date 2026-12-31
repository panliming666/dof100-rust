//! Next fixed source 9502 payment. Private child of acceleration9507_paid.
//! Only actual private same-session returned 9507 receipt; no fresh entry.
use super::*;
#[path = "acceleration9502_role.rs"]
mod next_role;

pub(crate) struct Verified9502Paid {
    paid: OwnRead,
    entered_ticks: i64,
}
impl Verified9502Paid {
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
pub(crate) struct Known9502Paid {
    prepared: PreparedSessionCommand,
    witness: Verified9502Paid,
}
impl Known9502Paid {
    pub(crate) fn into_parts(self) -> (PreparedSessionCommand, Verified9502Paid) {
        (self.prepared, self.witness)
    }
}

impl NativeMysqlStore {
    pub(crate) fn commit_next9502_paid(
        &self,
        opaque: &crate::game::acceleration9507_delivery::Next9507ReturnedCurrent<'_>,
        entered_ticks: i64,
        request: &[u8],
        now: i64,
    ) -> Result<Known9502Paid, StoreError> {
        if request != [30, 37, 0, 0, 2] || entered_ticks <= 0 || !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let old = opaque.paid9507();
        let settled = opaque.settled9507();
        let prior = &settled.settled;
        if old.entered_ticks != settled.entered_ticks
            || old.paid.world_revision.checked_add(1) != Some(prior.world_revision)
            || super::next_role::next_clear_candidate(&old.paid.row)?.as_ref() != Some(&prior.row)
        {
            return Err(StoreError::RevisionConflict);
        }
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
            let before = exact_known_row(
                &mut tx,
                prior,
                &prior.row,
                prior.world_revision,
                &complement,
            )?;
            if before != *prior || !opaque.still_current() {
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
            Ok(Known9502Paid {
                prepared: PreparedSessionCommand {
                    snapshot,
                    character: after.row.clone(),
                    packets: Vec::new(),
                },
                witness: Verified9502Paid {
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
    pub(crate) fn verify_next9502_paid(&self, paid: &Verified9502Paid) -> Result<bool, StoreError> {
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

pub(crate) struct Verified9502Settled {
    settled: OwnRead,
    entered_ticks: i64,
}
impl Verified9502Settled {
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
pub(crate) struct Known9502Settled {
    prepared: PreparedSessionCommand,
    witness: Verified9502Settled,
}
impl Known9502Settled {
    pub(crate) fn into_parts(self) -> (PreparedSessionCommand, Verified9502Settled) {
        (self.prepared, self.witness)
    }
}
impl NativeMysqlStore {
    pub(crate) fn commit_next9502_clear(
        &self,
        opaque: &crate::game::acceleration9502_delivery::ClearCurrent<'_>,
    ) -> Result<Known9502Settled, StoreError> {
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
            Ok(Known9502Settled {
                prepared: PreparedSessionCommand {
                    snapshot,
                    character: after.row.clone(),
                    packets: Vec::new(),
                },
                witness: Verified9502Settled {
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
    pub(crate) fn verify_next9502_settled(
        &self,
        paid: &Verified9502Paid,
        settled: &Verified9502Settled,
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

#[path = "acceleration9503_paid.rs"]
mod next9503;
pub(crate) use next9503::{Verified9503Paid, Verified9503Settled};

pub(crate) use next9503::Verified9503Reward;
