//! Pure original N13 main-bag data for the closed current NPT1/NTD1 roles.
//! Not a general inventory, historical-birth projector, transaction receipt,
//! authenticated observation, or actual network publication.
use crate::{PreparedSharedMaterialView, SharedMaterialProjectionError};
use dof100_domain::{
    native_birth_item_ledger::{BirthEquipmentInstance, BirthEquipmentPosition},
    native_shared_materials::{SharedMaterialActorScope, SharedMaterialBalances},
};
use dof100_storage::{
    native_pinned_birth_codec::ValidatedNativePinnedBirthPayload,
    native_pinned_job9_consumed_codec::ValidatedNativePinnedJob9Consumed,
    native_pinned_job9_tutorial_codec::ValidatedNativePinnedJob9TutorialPayload,
};
use dof100_wire::{InventoryNotification, InventoryRow153, MainBag13, WireError};

/// Precisely the current validated canonical state, not a historical birth
/// or a role merely having the same equipment and level. A caller who has
/// an NTW1/NPQ/NPD/NCA or other unproved role must choose Unsupported.
#[derive(Clone, Copy, Debug)]
pub enum ClosedStarterMainBagRole<'a> {
    Tutorial(&'a ValidatedNativePinnedJob9TutorialPayload),
    Consumed(&'a ValidatedNativePinnedJob9Consumed),
    Unsupported,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClosedStarterMainBagError {
    UnsupportedCurrentRole,
    WrongCurrentScope,
    InconsistentMaterialObservation,
    Projection(SharedMaterialProjectionError),
    Wire(WireError),
}

fn verified_initial_non_pool(birth: &ValidatedNativePinnedBirthPayload) -> bool {
    let profile = birth.profile();
    birth.identity().birth_career.job() == 9
        && birth.identity().birth_career.branch() == 0
        && profile.gold() == 0
        && profile.raw_inventory().is_empty()
        && profile.inventory_expansion_stage() == 0
        && birth.items().material_counts().is_empty()
        && birth.items().empty_position_locks().is_empty()
}

fn all_current_worn(rows: &[BirthEquipmentInstance]) -> bool {
    rows.iter().all(|row| {
        matches!(row.position, BirthEquipmentPosition::Worn(_)) && row.quantity == 1 && !row.locked
    })
}

/// Prepare class0/op13 data only from one exact current actor and a full
/// separately observed canonical account balance. For this narrow role
/// generation, the source-proven initial ordinary bag is empty, gold/item1
/// are zero and extra slots are zero; every supported live transition
/// preserves these facts (tutorial only XP/marker, sole shoulder C19/C26,
/// C21 fixed-material-only). The current decoder closes all other state;
/// this is NOT a zero fallback for missing current assets or other codecs.
///
/// The caller must still obtain these typed values under its actual current
/// role/account authority. No synthetic descriptor establishes ownership,
/// durability, actual selection, authentication or publication by itself.
pub fn prepare_closed_starter_main_bag(
    role: ClosedStarterMainBagRole<'_>,
    balances: &SharedMaterialBalances,
    expected_actor: SharedMaterialActorScope,
    observed_actor: Option<SharedMaterialActorScope>,
    fixed_plain_rows_verified: bool,
) -> Result<InventoryNotification, ClosedStarterMainBagError> {
    use ClosedStarterMainBagError as E;
    let (identity, revision) = match role {
        ClosedStarterMainBagRole::Tutorial(current) => {
            let finished = current.revision() == 24
                && current.tutorial_finished()
                && current
                    .ledger()
                    .is_some_and(|ledger| ledger.is_complete() && ledger.revision() == 23)
                && current.live_progression().level() == 2
                && current.live_progression().total_exp() == 1248;
            let fresh = current.revision() == 0
                && !current.tutorial_finished()
                && current.ledger().is_none()
                && current.live_progression().level() == 1
                && current.live_progression().total_exp() == 0;
            // NPT1 exact current state does not carry the moved shoulder or
            // any additional ordinary inventory/equipment mutation.
            if !(fresh || finished)
                || !verified_initial_non_pool(current.birth())
                || current.live_starter().scope().revision != 0
                || !all_current_worn(current.live_starter().instances())
                || current.live_starter().instances() != current.birth().items().instances()
                || !current.raw_accepted_quests().is_empty()
                || !current.raw_completed_quests().is_empty()
            {
                return Err(E::UnsupportedCurrentRole);
            }
            (current.identity(), current.revision())
        }
        ClosedStarterMainBagRole::Consumed(current) => {
            // NTD1 proves one specific shoulder was removed; only its five
            // CURRENT remaining rows enter this validation. The historical
            // move is provenance of the closed transition, not current bag.
            let historical = current.historical_move().historical_terminal();
            if current.revision() != 26
                || current.asset_revision() != 2
                || !verified_initial_non_pool(historical.birth())
                || !all_current_worn(current.remaining())
                || current.consumed().position != BirthEquipmentPosition::Bag(9)
                || current.consumed().item.get() != 400180181
            {
                return Err(E::UnsupportedCurrentRole);
            }
            let prior = current.receipt_evidence();
            let scope = balances.scope();
            // The actual pool may have advanced after the earned event,
            // including spending all clear crystals. Never re-credit a
            // historical receipt, nor present a pre-event account revision.
            if scope.realm != prior.material_after.realm
                || scope.owner != prior.material_after.owner
                || scope.revision < prior.material_after.revision
                || (scope.revision == prior.material_after.revision
                    && prior
                        .earned
                        .iter()
                        .any(|row| balances.quantity(row.kind) < row.quantity))
            {
                return Err(E::InconsistentMaterialObservation);
            }
            (current.identity(), current.revision())
        }
        ClosedStarterMainBagRole::Unsupported => return Err(E::UnsupportedCurrentRole),
    };
    if identity.realm != expected_actor.account.realm
        || identity.owner != expected_actor.account.owner
        || identity.id != expected_actor.role
        || revision != expected_actor.role_revision
    {
        return Err(E::WrongCurrentScope);
    }
    let view = PreparedSharedMaterialView::new(
        balances,
        expected_actor,
        observed_actor,
        fixed_plain_rows_verified,
    )
    .map_err(E::Projection)?;
    // Explicitly known complete non-pool rows of these closed *current*
    // role types. All equipment is worn and absent from the main bag.
    // Gold and item1 are separate from the actual account Cera wallet.
    let non_pool = MainBag13::new(
        0,
        vec![
            InventoryRow153 {
                slot: 0,
                template: 0,
                quantity: 0,
                attributes: [0; 143],
            },
            InventoryRow153 {
                slot: 1,
                template: 1,
                quantity: 0,
                attributes: [0; 143],
            },
        ],
    )
    .map_err(E::Wire)?;
    view.project_main_bag(observed_actor, true, &non_pool)
        .map_err(E::Projection)
}
