//! 赛丽亚数量/支付事务；原生槽投影仍非持久化状态。
use crate::{
    CharacterRepository, CharacterVersion, MemoryCharacterRepository, StoreError,
    VersionedCharacter,
};
use dof100_domain::{
    InventoryRules, NativeBagView, SeriaRoom, SeriaShopError, SeriaSlotPlan,
    content_stage::{ContentStage, ProgressionPolicy},
    native_stage_manifest::StageManifest,
};
use std::{error::Error, fmt};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SeriaPurchaseReceipt {
    pub character: VersionedCharacter,
    pub slot_plan: SeriaSlotPlan,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SeriaTransactionError {
    Domain(SeriaShopError),
    Store(StoreError),
}
impl fmt::Display for SeriaTransactionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(e) => e.fmt(f),
            Self::Store(e) => e.fmt(f),
        }
    }
}
impl Error for SeriaTransactionError {}
impl From<SeriaShopError> for SeriaTransactionError {
    fn from(e: SeriaShopError) -> Self {
        Self::Domain(e)
    }
}
impl From<StoreError> for SeriaTransactionError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}

/// 仅供可信应用层，房间/原生槽视图和锁必须已由实际运行时验证。
pub trait CharacterSeriaRepository: CharacterRepository {
    /// 原生槽入口直接由同一版本角色状态产生视图，拒绝缺失状态。
    fn buy_seria_native(
        &self,
        expected: CharacterVersion,
        rules: &InventoryRules,
        room: SeriaRoom,
        item: u32,
        quantity: u32,
    ) -> Result<SeriaPurchaseReceipt, SeriaTransactionError> {
        // Original CN100 only; lower-stage runtime must use the explicit entry.
        self.buy_seria_native_with_stage(
            expected,
            rules,
            room,
            item,
            quantity,
            ProgressionPolicy::default(),
            &StageManifest::default(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn buy_seria_native_with_stage(
        &self,
        expected: CharacterVersion,
        rules: &InventoryRules,
        room: SeriaRoom,
        item: u32,
        quantity: u32,
        policy: ProgressionPolicy,
        manifest: &StageManifest,
    ) -> Result<SeriaPurchaseReceipt, SeriaTransactionError> {
        let mut snapshot = self.load(expected.owner, expected.id)?;
        if snapshot.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        let native = snapshot.state.native_bag().ok_or(SeriaShopError::Native(
            dof100_domain::NativeBagError::MissingState,
        ))?;
        let view = native
            .view(&snapshot.state, snapshot.revision)
            .map_err(SeriaShopError::Native)?;
        let slot_plan = snapshot
            .state
            .buy_seria_quantity_with_stage(rules, room, &view, item, quantity, policy, manifest)?;
        let character = self.save(expected.revision, snapshot.state)?;
        Ok(SeriaPurchaseReceipt {
            character,
            slot_plan,
        })
    }
    fn buy_seria_quantity(
        &self,
        expected: CharacterVersion,
        rules: &InventoryRules,
        room: SeriaRoom,
        view: &NativeBagView,
        item: u32,
        quantity: u32,
    ) -> Result<SeriaPurchaseReceipt, SeriaTransactionError> {
        // Dispatch through the stage-aware implementation so durable backends
        // cannot accidentally fall back to an aggregate-only fixture.
        self.buy_seria_quantity_with_stage(
            expected,
            rules,
            room,
            view,
            item,
            quantity,
            ProgressionPolicy::default(),
            &StageManifest::default(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn buy_seria_quantity_with_stage(
        &self,
        expected: CharacterVersion,
        rules: &InventoryRules,
        room: SeriaRoom,
        view: &NativeBagView,
        item: u32,
        quantity: u32,
        policy: ProgressionPolicy,
        manifest: &StageManifest,
    ) -> Result<SeriaPurchaseReceipt, SeriaTransactionError> {
        let mut snapshot = self.load(expected.owner, expected.id)?;
        if snapshot.revision != expected.revision || view.revision() != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        // Earlier optional stages require the actual native bag even in a
        // Memory/File adapter. Only historical CN100 fixtures allow a view
        // constructed from the aggregate state alone.
        if policy.stage() != ContentStage::Level100 && snapshot.state.native_bag().is_none() {
            return Err(SeriaShopError::Native(dof100_domain::NativeBagError::MissingState).into());
        }
        let slot_plan = snapshot
            .state
            .buy_seria_quantity_with_stage(rules, room, view, item, quantity, policy, manifest)?;
        let character = self.save(expected.revision, snapshot.state)?;
        Ok(SeriaPurchaseReceipt {
            character,
            slot_plan,
        })
    }
}
impl CharacterSeriaRepository for MemoryCharacterRepository {}
#[cfg(unix)]
impl CharacterSeriaRepository for crate::SnapshotFileRepository<'_> {}
