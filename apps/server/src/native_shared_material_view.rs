//! Account-material authority to existing N13/N14 wire projection.
//! Only already observed complete domain values are used, not a second
//! writable balance, actual account authentication, storage or network.
use dof100_domain::native_shared_materials::{
    SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialKind,
};
use dof100_wire::{
    FixedMaterialProjectionScope, InventoryNotification, InventoryRow153, MainBag13,
    NATIVE_FIXED_MATERIAL_WIRE_SLOTS, PreparedFixedMaterialBagRows, WireError,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SharedMaterialProjectionError {
    MappingMismatch,
    WrongCurrentScope,
    UnverifiedPlainRows,
    IncompleteNonPool,
    Wire(WireError),
}

/// A prepared view retaining the full typed account realm, selected role,
/// independent account/role revisions and selection generation. None of
/// these descriptive observations replaces a repository or host proof.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedSharedMaterialView {
    actor: SharedMaterialActorScope,
    wire: PreparedFixedMaterialBagRows,
}
impl PreparedSharedMaterialView {
    /// The upstream account authority must supply the complete balance
    /// and a current exact actor observation, with all fixed rows known
    /// plain and no unresolved aliases or metadata. The domain value
    /// alone is not evidence of this or of an actual durable commit.
    pub fn new(
        balances: &SharedMaterialBalances,
        expected_actor: SharedMaterialActorScope,
        current_actor: Option<SharedMaterialActorScope>,
        fixed_plain_rows_verified: bool,
    ) -> Result<Self, SharedMaterialProjectionError> {
        use SharedMaterialProjectionError as E;
        if SharedMaterialKind::ALL.map(|kind| (kind.slot(), kind.item()))
            != NATIVE_FIXED_MATERIAL_WIRE_SLOTS
        {
            return Err(E::MappingMismatch);
        }
        if current_actor != Some(expected_actor) || balances.scope() != expected_actor.account {
            return Err(E::WrongCurrentScope);
        }
        if !fixed_plain_rows_verified {
            return Err(E::UnverifiedPlainRows);
        }
        let rows = SharedMaterialKind::ALL.map(|kind| InventoryRow153 {
            slot: kind.slot(),
            template: kind.item(),
            quantity: balances.quantity(kind),
            attributes: [0; 143],
        });
        let wire = PreparedFixedMaterialBagRows::new(
            FixedMaterialProjectionScope {
                owner_id: expected_actor.account.owner.get(),
                role_id: expected_actor.role.get(),
                account_revision: expected_actor.account.revision,
                role_revision: expected_actor.role_revision,
            },
            rows,
        )
        .map_err(E::Wire)?;
        Ok(Self {
            actor: expected_actor,
            wire,
        })
    }

    pub fn actor(&self) -> SharedMaterialActorScope {
        self.actor
    }

    /// Prepare a full existing N13 only from the complete non-pool part
    /// observed under these exact current typed revisions. Any old fixed
    /// mirror or wrong template/slot fails the existing wire validation.
    pub fn project_main_bag(
        &self,
        current_actor: Option<SharedMaterialActorScope>,
        complete_non_pool_verified: bool,
        non_pool: &MainBag13,
    ) -> Result<InventoryNotification, SharedMaterialProjectionError> {
        use SharedMaterialProjectionError as E;
        if current_actor != Some(self.actor) {
            return Err(E::WrongCurrentScope);
        }
        if !complete_non_pool_verified {
            return Err(E::IncompleteNonPool);
        }
        self.wire
            .project_main_bag(self.wire.scope(), non_pool)
            .map_err(E::Wire)
    }

    /// A same-selection change view only, not a publication receipt.
    /// The current exact typed actor must be observed separately. Never
    /// compose deltas across realms, owners, roles or selection generations.
    /// The original wire preparation also checks account revision advance,
    /// no role revision rollback and actually differing quantities.
    pub fn changed_deltas(
        &self,
        before: &Self,
        current_actor: Option<SharedMaterialActorScope>,
    ) -> Result<Vec<InventoryNotification>, SharedMaterialProjectionError> {
        use SharedMaterialProjectionError as E;
        if current_actor != Some(self.actor)
            || before.actor.account.realm != self.actor.account.realm
            || before.actor.account.owner != self.actor.account.owner
            || before.actor.role != self.actor.role
            || before.actor.selection_generation != self.actor.selection_generation
        {
            return Err(E::WrongCurrentScope);
        }
        self.wire.changed_deltas(&before.wire).map_err(E::Wire)
    }
}
