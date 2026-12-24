//! 称号穿戴状态与携带槽/数量共同角色CAS，资格由可信调用层独立提供。
use crate::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_domain::{
    InventoryRules, NativeWearError, NativeWearState, TitleExchangeOutcome, TitleExchangeRequest,
    TrustedTitleRecordProjection, VerifiedTitleEligibility,
};
use std::{error::Error, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeWearTransactionError {
    Domain(NativeWearError),
    Store(StoreError),
}
impl fmt::Display for NativeWearTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(e) => e.fmt(f),
            Self::Store(e) => e.fmt(f),
        }
    }
}
impl Error for NativeWearTransactionError {}
impl From<NativeWearError> for NativeWearTransactionError {
    fn from(e: NativeWearError) -> Self {
        Self::Domain(e)
    }
}
impl From<StoreError> for NativeWearTransactionError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TitleExchangeReceipt {
    pub character: VersionedCharacter,
    pub outcome: TitleExchangeOutcome,
}
pub trait CharacterNativeWearRepository: CharacterRepository {
    fn initialize_native_wear(
        &self,
        expected: CharacterVersion,
        state: NativeWearState,
    ) -> Result<VersionedCharacter, NativeWearTransactionError> {
        let mut row = self.load(expected.owner, expected.id)?;
        if row.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        row.state.initialize_native_wear(state)?;
        Ok(self.save(expected.revision, row.state)?)
    }
    fn set_native_title_lock(
        &self,
        expected: CharacterVersion,
        locked: bool,
    ) -> Result<VersionedCharacter, NativeWearTransactionError> {
        let mut row = self.load(expected.owner, expected.id)?;
        if row.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        if !row.state.set_native_title_lock(locked)? {
            return Ok(row);
        }
        Ok(self.save(expected.revision, row.state)?)
    }
    /// 独立服务端原版资格检查，使用同次角色读取与 CAS；不接收外部资格批准。
    fn exchange_original_title(
        &self,
        expected: CharacterVersion,
        rules: &InventoryRules,
        request: TitleExchangeRequest,
        projection: Option<TrustedTitleRecordProjection>,
    ) -> Result<TitleExchangeReceipt, NativeWearTransactionError> {
        let mut row = self.load(expected.owner, expected.id)?;
        if row.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        let outcome =
            row.state
                .exchange_original_title(expected.revision, rules, request, projection)?;
        let character = self.save(expected.revision, row.state)?;
        Ok(TitleExchangeReceipt { character, outcome })
    }
    fn exchange_native_title(
        &self,
        expected: CharacterVersion,
        rules: &InventoryRules,
        request: TitleExchangeRequest,
        approval: Option<VerifiedTitleEligibility>,
    ) -> Result<TitleExchangeReceipt, NativeWearTransactionError> {
        let mut row = self.load(expected.owner, expected.id)?;
        if row.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        let outcome =
            row.state
                .exchange_native_title(expected.revision, rules, request, approval)?;
        let character = self.save(expected.revision, row.state)?;
        Ok(TitleExchangeReceipt { character, outcome })
    }
}
impl CharacterNativeWearRepository for MemoryCharacterRepository {}
#[cfg(unix)]
impl CharacterNativeWearRepository for crate::SnapshotFileRepository<'_> {}
