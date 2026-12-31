//! Exact private first 9501 paid-entry persistence. Child of
//! store::growth_welcome_first, uses its existing locked indexed owner proof.
//! No general entry, authentication, other dungeon, reward or confirmation.
use super::*;
use crate::{
    game::growth_welcome_delivery::NaturalLv2ConfirmedCurrent,
    store::{NativeAccountSnapshot, PreparedSessionCommand},
};

#[path = "acceleration9501_clear.rs"]
mod clear;
#[path = "acceleration9501_clear_role.rs"]
mod clear_role;
#[path = "acceleration9501_role.rs"]
mod role;
pub(crate) use clear::{
    Verified9501Settled, Verified9502Paid, Verified9502Settled, Verified9503Paid,
    Verified9503Settled, Verified9507Paid, Verified9507Settled, VerifiedLevel10Claim,
};

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct VerifiedAcceleration9501Entry {
    paid: OwnRead,
    entered_ticks: i64,
    // Never serialized; only the actual successful transaction below constructs it.
}
impl VerifiedAcceleration9501Entry {
    pub(crate) fn matches_current_read(&self, read: &OwnRead) -> bool {
        read == &self.paid
    }
    pub(crate) fn matches_current_row(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &crate::store::CharacterRecord,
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
pub(crate) struct Known9501PaidEntry {
    prepared: PreparedSessionCommand,
    witness: VerifiedAcceleration9501Entry,
}
impl Known9501PaidEntry {
    pub(crate) fn into_parts(self) -> (PreparedSessionCommand, VerifiedAcceleration9501Entry) {
        (self.prepared, self.witness)
    }
}

impl NativeMysqlStore {
    /// This consumes only genuine independently checked current-own confirmed
    /// selection evidence. Only the original first 9501 fee; no generic fee,
    /// role/asset setter, confirmation, actor or route registration.
    pub(crate) fn commit_first9501_paid(
        &self,
        opaque: &NaturalLv2ConfirmedCurrent<'_>,
        entered_ticks: i64,
        request: &[u8],
    ) -> Result<Known9501PaidEntry, StoreError> {
        if request != [29, 37, 0, 0, 2] || entered_ticks <= 0 || !opaque.still_current() {
            return Err(StoreError::RevisionConflict);
        }
        let prior = opaque.prior();
        let expected_snapshot = opaque.snapshot();
        let registered = prior.own_registration["RegisteredAt"]
            .as_i64()
            .ok_or_else(invalid)?;
        let member = expected_registration(&prior.row.account_id, prior.row.id, 2, registered, 4)
            .ok_or_else(invalid)?;
        if prior.own_registration != member
            || prior.pending_roster_read.is_some()
            || prior.own_cera != 0
            || prior.document.revision <= 0
            || prior.document.document.is_none()
            || prior.document_digest.is_none()
            || expected_snapshot.revision != prior.world_revision
            || expected_snapshot.account.id != prior.row.account_id
            || expected_snapshot.characters.as_slice() != std::slice::from_ref(&prior.row)
            || expected_snapshot.globals["BladeSong"][&prior.row.account_id] != member
        {
            return Err(StoreError::RevisionConflict);
        }
        let candidate = role::paid_candidate(&prior.row, opaque.seconds())?
            .ok_or(StoreError::RevisionConflict)?;
        if candidate.id != prior.row.id
            || candidate.account_id != prior.row.account_id
            || candidate.slot != prior.row.slot
        {
            return Err(StoreError::InvalidRecord);
        }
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
                &member,
                &prior.document,
                prior.document_digest.as_deref(),
            )?;
            if !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let raw = serde_json::to_string(&candidate).map_err(|_| invalid())?;
            tx.exec_drop(
                "UPDATE cn100_characters SET snapshot_json=:next WHERE character_id=:id AND account_id=:owner AND slot_value=0 AND LOWER(SHA2(CAST(snapshot_json AS BINARY),256))=BINARY :digest",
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
            let (ordinal, saved, hash) =
                own_role(&mut tx, &prior.row.account_id, prior.row.id, true)?;
            if ordinal != prior.account_ordinal || saved != candidate {
                return Err(StoreError::RevisionConflict);
            }
            let mut after = prior.clone();
            after.world_revision = revision;
            after.row = saved;
            after.role_digest = hash;
            let actual_complement = lock_stage(
                &mut tx,
                &after,
                revision,
                &prior.world_digest,
                &member,
                &prior.document,
                prior.document_digest.as_deref(),
            )?;
            if actual_complement != complement || !opaque.still_current() {
                return Err(StoreError::RevisionConflict);
            }
            let mut snapshot = expected_snapshot.clone();
            snapshot.revision = revision;
            snapshot.characters = vec![after.row.clone()];
            Ok(Known9501PaidEntry {
                prepared: PreparedSessionCommand {
                    snapshot,
                    character: after.row.clone(),
                    packets: Vec::new(),
                },
                witness: VerifiedAcceleration9501Entry {
                    paid: after,
                    entered_ticks,
                },
            })
        })();
        let known = match result {
            Ok(known) => known,
            Err(error) => {
                tx.rollback()
                    .map_err(|_| StoreError::CommitOutcomeUnknown)?;
                return Err(error);
            }
        };
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(known)
    }
}

pub(crate) use clear::Verified9503Reward;
