//! Explicit independent ordinary battle-pass schema v4. No runtime provisioning.
use super::{MysqlCharacterRepository, SyntheticSchema};
use dof100_domain::AccountId;
use dof100_storage::{
    AccountBattlePassRepository, BattlePassReceipt, BattlePassRequest, BattlePassSnapshotCodec,
    BattlePassTransactionError, MAX_BATTLE_PASS_SNAPSHOT_BYTES, StoreError, VersionedBattlePass,
};
use mysql::Transaction;
use mysql::prelude::Queryable;

const SELECT_PASS: &str = "SELECT account_id,revision,CASE WHEN OCTET_LENGTH(snapshot) IN (39,392) THEN snapshot ELSE NULL END FROM dof100_rust_battle_pass WHERE account_id=?";
const SELECT_PASS_LOCKED: &str = "SELECT account_id,revision,CASE WHEN OCTET_LENGTH(snapshot) IN (39,392) THEN snapshot ELSE NULL END FROM dof100_rust_battle_pass WHERE account_id=? FOR UPDATE";
const UPDATE_PASS: &str =
    "UPDATE dof100_rust_battle_pass SET revision=?,snapshot=? WHERE account_id=? AND revision=?";
type PassSqlRow = (u64, u64, Option<Vec<u8>>);

fn decode_pass(
    codec: &BattlePassSnapshotCodec,
    owner: AccountId,
    row: PassSqlRow,
) -> Result<VersionedBattlePass, StoreError> {
    let (sql_owner, sql_revision, bytes) = row;
    let bytes = bytes.ok_or(StoreError::Unavailable)?;
    if sql_owner != owner.get() || bytes.len() > MAX_BATTLE_PASS_SNAPSHOT_BYTES {
        return Err(StoreError::Unavailable);
    }
    let pass = codec
        .decode(owner, &bytes)
        .map_err(|_| StoreError::Unavailable)?;
    if pass.state.owner() != owner || pass.revision != sql_revision {
        return Err(StoreError::Unavailable);
    }
    Ok(pass)
}

impl MysqlCharacterRepository<'_> {
    fn require_battle_pass_schema(&self) -> Result<(), StoreError> {
        if self.config.schema != SyntheticSchema::OrdinaryBattlePassV4 {
            return Err(StoreError::Unavailable);
        }
        Ok(())
    }

    fn read_pass<Q: Queryable>(
        &self,
        query: &mut Q,
        locked: bool,
        owner: AccountId,
    ) -> Result<VersionedBattlePass, StoreError> {
        self.require_battle_pass_schema()?;
        let row: PassSqlRow = query
            .exec_first_opt(
                if locked {
                    SELECT_PASS_LOCKED
                } else {
                    SELECT_PASS
                },
                (owner.get(),),
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::NotFound)?
            .map_err(|_| StoreError::Unavailable)?;
        decode_pass(
            &BattlePassSnapshotCodec::new(self.config.generation),
            owner,
            row,
        )
    }

    fn update_pass(
        tx: &mut Transaction<'_>,
        row: &VersionedBattlePass,
        expected_revision: u64,
        bytes: Vec<u8>,
    ) -> Result<(), StoreError> {
        tx.exec_drop(
            UPDATE_PASS,
            (
                row.revision,
                bytes,
                row.state.owner().get(),
                expected_revision,
            ),
        )
        .map_err(|_| StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::Unavailable);
        }
        Ok(())
    }
}

impl AccountBattlePassRepository for MysqlCharacterRepository<'_> {
    fn load_battle_pass(&self, owner: AccountId) -> Result<VersionedBattlePass, StoreError> {
        self.require_battle_pass_schema()?;
        let _guard = self.gate.lock().map_err(|_| StoreError::Unavailable)?;
        let mut conn = self.connect_verified()?;
        self.read_pass(&mut conn, false, owner)
    }

    fn apply_battle_pass(
        &self,
        request: BattlePassRequest,
    ) -> Result<BattlePassReceipt, BattlePassTransactionError> {
        self.require_battle_pass_schema()?;
        request.validate_scope()?;
        self.write(|tx| {
            // Same SQL hierarchy as account cargo: account row first, then selected role.
            // This independent fixture has no cargo table and no role->account operation.
            let pass = match self.read_pass(tx, true, request.pass.owner) {
                Ok(row) => Some(row),
                Err(StoreError::NotFound) => None,
                Err(error) => return Err(error.into()),
            };
            let character = self.locked_optional(tx, request.character)?;
            let receipt = request.prepare_locked(character.as_ref(), pass.as_ref())?;
            if receipt.changed {
                let codec = BattlePassSnapshotCodec::new(self.config.generation);
                let bytes = codec
                    .encode(&receipt.pass)
                    .map_err(|_| StoreError::Unavailable)?;
                if codec
                    .decode(request.pass.owner, &bytes)
                    .map_err(|_| StoreError::Unavailable)?
                    != receipt.pass
                {
                    return Err(StoreError::Unavailable.into());
                }
                let payload = self.encode_checked(&receipt.character)?;
                // Both exact candidates validated before either UPDATE; one real COMMIT.
                Self::update_pass(tx, &receipt.pass, request.pass.revision, bytes)?;
                Self::update_checked(tx, &receipt.character, request.character.revision, payload)?;
            }
            // Legal no-op: no UPDATE. Holding both row locks until commit verifies the receipt.
            // Existing write() never retries uncertain COMMIT and always drops its connection.
            Ok(receipt)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dof100_domain::battle_pass::BattlePass;
    use std::num::NonZeroU64;

    #[test]
    fn strict_v4_pass_decoder_crosschecks_sql_identity_revision_and_payload() {
        let owner = AccountId::new(300).unwrap();
        let codec = BattlePassSnapshotCodec::new(NonZeroU64::new(1).unwrap());
        let row = VersionedBattlePass {
            state: BattlePass::new(owner),
            revision: 0,
        };
        let bytes = codec.encode(&row).unwrap();
        assert_eq!(SyntheticSchema::OrdinaryBattlePassV4.version(), 4);
        assert_eq!(
            decode_pass(&codec, owner, (300, 0, Some(bytes.clone()))),
            Ok(row)
        );
        for invalid in [
            (301, 0, Some(bytes.clone())),
            (300, 1, Some(bytes.clone())),
            (300, 0, None),
            (300, 0, Some(vec![0; MAX_BATTLE_PASS_SNAPSHOT_BYTES + 1])),
        ] {
            assert_eq!(
                decode_pass(&codec, owner, invalid),
                Err(StoreError::Unavailable)
            );
        }
    }
}
