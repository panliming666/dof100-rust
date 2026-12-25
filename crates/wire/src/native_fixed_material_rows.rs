//! Closed wire projection of the twelve original fixed cube/soul slots.
//! No account material store, migration, authority, or packet publication.
use crate::{InventoryNotification, InventoryRow153, MainBag13, WireError};

/// Original C# CharStore.FixedCubeSlot identities, ordered by native slot.
/// This is a wire layout mapping, not a balance or material catalog.
pub const NATIVE_FIXED_MATERIAL_WIRE_SLOTS: [(u16, u32); 12] = [
    (363, 3033),
    (364, 3034),
    (365, 3035),
    (366, 3036),
    (367, 3037),
    (368, 3262),
    (369, 10100115),
    (370, 10100116),
    (371, 10099773),
    (372, 10099774),
    (373, 10099775),
    (374, 10158124),
];

/// Descriptive labels for externally verified account/role observations.
/// These values are not authority or proof of a durable snapshot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixedMaterialProjectionScope {
    pub owner_id: u64,
    pub role_id: u64,
    pub account_revision: u64,
    pub role_revision: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedFixedMaterialBagRows {
    scope: FixedMaterialProjectionScope,
    pool: [InventoryRow153; 12],
}
impl PreparedFixedMaterialBagRows {
    /// All twelve exact rows, in native slot order, must be explicitly
    /// supplied from the single actual account authority, including known
    /// zeros. Zero rows here are *input observations*, never N13 rows.
    /// Fixed-material attributes must be known plain bytes; no guessing
    /// or reusing metadata from an old role mirror.
    pub fn new(
        scope: FixedMaterialProjectionScope,
        pool: [InventoryRow153; 12],
    ) -> Result<Self, WireError> {
        if scope.owner_id == 0
            || !(1..=u64::from(u16::MAX)).contains(&scope.role_id)
            || pool.iter().zip(NATIVE_FIXED_MATERIAL_WIRE_SLOTS).any(
                |(row, (slot, template))| {
                    row.slot != slot
                        || row.template != template
                        || row.attributes != [0; 143]
                },
            )
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { scope, pool })
    }

    pub fn scope(&self) -> FixedMaterialProjectionScope {
        self.scope
    }

    /// Existing MainBag13 must be the complete authoritative non-pool
    /// part of this same current observation, not a stale role mirror.
    /// Preserve all its rows/attributes and expansion slots exactly.
    /// A fixed item at ANY other slot (including legacy gold cubes) or
    /// ANY row occupying a fixed slot is rejected, never added/migrated.
    pub fn project_main_bag(
        &self,
        non_pool_scope: FixedMaterialProjectionScope,
        non_pool: &MainBag13,
    ) -> Result<InventoryNotification, WireError> {
        if non_pool_scope != self.scope
            || non_pool.rows().iter().any(|row| {
                NATIVE_FIXED_MATERIAL_WIRE_SLOTS
                    .iter()
                    .any(|&(slot, template)| row.slot == slot || row.template == template)
            })
        {
            return Err(WireError::InvalidBodyValue);
        }
        let mut rows = non_pool.rows().to_vec();
        rows.extend(self.pool.iter().filter(|row| row.quantity != 0).cloned());
        rows.sort_by_key(|row| row.slot);
        Ok(InventoryNotification::MainBag(MainBag13::new(
            non_pool.extra_slots(),
            rows,
        )?))
    }

    /// Only real count differences in two complete observed snapshots of
    /// the same account and role. Account revision must strictly advance,
    /// role revision cannot roll back; no invented revision increments.
    /// A positive new count uses its exact fixed row; known zero clears
    /// that slot through the existing N14 MAX/0 representation.
    /// This does not prove which revision is current or send any packet.
    pub fn changed_deltas(
        &self,
        before: &Self,
    ) -> Result<Vec<InventoryNotification>, WireError> {
        if before.scope.owner_id != self.scope.owner_id
            || before.scope.role_id != self.scope.role_id
            || before.scope.account_revision >= self.scope.account_revision
            || before.scope.role_revision > self.scope.role_revision
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(before
            .pool
            .iter()
            .zip(&self.pool)
            .filter(|(old, new)| old.quantity != new.quantity)
            .map(|(_, new)| {
                InventoryNotification::BagDelta(if new.quantity == 0 {
                    InventoryRow153::cleared(new.slot)
                } else {
                    new.clone()
                })
            })
            .collect())
    }
}
