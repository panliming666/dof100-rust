//! Explicit v3 first account cargo expansion. Existing v2 decoding remains strictly 0/1.
use super::{CargoSqlRow, MysqlCharacterRepository, SyntheticSchema};
use dof100_domain::{AccountCargoHeader, AccountId};
use dof100_storage::{
    AccountCargoExpansionReceipt, AccountCargoExpansionRequest,
    AccountCargoExpansionTransactionError, AccountCargoFirstExpansionRepository, StoreError,
    VersionedAccountCargo,
};

pub(super) fn decode_cargo_row_v3(
    owner: AccountId,
    row: CargoSqlRow,
) -> Result<VersionedAccountCargo, StoreError> {
    let (account, revision, capacity) = row;
    if account != owner.get() {
        return Err(StoreError::Unavailable);
    }
    let state = AccountCargoHeader::restore_known_with_first_expansion(owner, capacity)
        .ok_or(StoreError::Unavailable)?;
    Ok(VersionedAccountCargo { state, revision })
}

impl AccountCargoFirstExpansionRepository for MysqlCharacterRepository<'_> {
    fn expand_account_cargo_first(
        &self,
        request: AccountCargoExpansionRequest,
    ) -> Result<AccountCargoExpansionReceipt, AccountCargoExpansionTransactionError> {
        // v1/v2 are not silently upgraded. Even a valid v2 capacity 1 is not writable here.
        if self.config.schema != SyntheticSchema::AccountCargoFirstExpansionV3 {
            return Err(StoreError::Unavailable.into());
        }
        request.validate_scope()?;
        self.write(|tx| {
            // Same global SQL lock ordering as C305: account header then character.
            let cargo = match self.read_cargo(tx, true, request.cargo.owner) {
                Ok(row) => Some(row),
                Err(StoreError::NotFound) => None,
                Err(error) => return Err(error.into()),
            };
            let character = self.locked_optional(tx, request.character)?;
            let receipt = request.prepare_locked(character.as_ref(), cargo.as_ref())?;
            let payload = self.encode_checked(&receipt.character)?;
            Self::update_cargo(tx, receipt.cargo, request.cargo.revision)?;
            Self::update_checked(tx, &receipt.character, request.character.revision, payload)?;
            Ok(receipt)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v3_decoder_accepts_only_proven_capacities_and_v2_stays_strict() {
        let owner = AccountId::new(1).unwrap();
        assert_eq!(SyntheticSchema::AccountCargoFirstExpansionV3.version(), 3);
        for capacity in [0, 1, 8] {
            let row = decode_cargo_row_v3(owner, (1, u64::MAX, capacity)).unwrap();
            assert_eq!((row.state.capacity(), row.revision), (capacity, u64::MAX));
        }
        for capacity in [2, 7, 9, 16, 24, 32, u16::MAX] {
            assert_eq!(
                decode_cargo_row_v3(owner, (1, 0, capacity)),
                Err(StoreError::Unavailable)
            );
        }
        assert_eq!(
            decode_cargo_row_v3(owner, (2, 1, 8)),
            Err(StoreError::Unavailable)
        );
        assert_eq!(
            super::super::decode_cargo_row(owner, (1, 1, 8)),
            Err(StoreError::Unavailable)
        );
    }
}
