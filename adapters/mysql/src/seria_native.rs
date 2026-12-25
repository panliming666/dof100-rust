//! Original Seria ordinary-shop persistence; only the verified native bag path is durable.
use crate::MysqlCharacterRepository;
use dof100_domain::{
    InventoryRules, NativeBagError, NativeBagView, SeriaRoom, SeriaShopError,
    content_stage::ProgressionPolicy, native_stage_manifest::StageManifest,
};
use dof100_storage::{
    CharacterRepository, CharacterSeriaRepository, CharacterVersion, SeriaPurchaseReceipt,
    SeriaTransactionError, StoreError,
};

impl CharacterSeriaRepository for MysqlCharacterRepository<'_> {
    // The existing default buy_seria_native derives its view from the actual stored V4 bag.
    // The historical CN100 view wrapper dispatches here too; only Memory/File
    // admit aggregate-only legacy fixtures.
    // For durable MySQL do not accept a caller's view as proof of missing persisted native slots.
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
        snapshot
            .state
            .native_bag()
            .ok_or(SeriaShopError::Native(NativeBagError::MissingState))?;
        // Core validates the view against the actual stored bag including all slots and locks.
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
