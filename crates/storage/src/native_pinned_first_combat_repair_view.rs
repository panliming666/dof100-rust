//! Read-only original ordinary C23 price view of an already validated
//! closed NPD1 first-combat role. No repair plan, scene qualification,
//! money movement, item change, receipt or store write.
use crate::native_pinned_job9_first_combat_codec::ValidatedNativePinnedJob9FirstCombatPayload;
use dof100_domain::{
    ItemId,
    native_birth_item_ledger::BirthEquipmentPosition,
    native_current_role_assets::NativeAssetScope,
    native_starter_equipment::{FreshStarterAttributes, starter_equipment_metadata},
    native_starter_repair::{StarterRepairError, starter_repair_price},
};
use std::num::NonZeroU64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeFirstCombatRepairViewError {
    WrongScope,
    UnknownCurrentAssets,
    Price(StarterRepairError),
    Overflow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeFirstCombatRepairPriceRow {
    pub local_id: NonZeroU64,
    pub item: ItemId,
    pub canonical_key: u32,
    pub current_durability: u16,
    pub maximum_durability: u16,
    pub normal_gold: u64,
    pub quick_gold: u64,
}

/// Prices observed on current damaged worn rows only. The actual native
/// first-combat codec proves all six original gear identities/known plain
/// records, but the caller must still distinguish a real committed
/// repository readback from a pure proposed/decoded value.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeFirstCombatRepairPriceView {
    scope: NativeAssetScope,
    gold: u32,
    rows: Vec<NativeFirstCombatRepairPriceRow>,
    normal_total: u64,
    quick_total: u64,
}

impl NativeFirstCombatRepairPriceView {
    pub fn scope(&self) -> NativeAssetScope {
        self.scope
    }

    pub fn gold(&self) -> u32 {
        self.gold
    }

    pub fn rows(&self) -> &[NativeFirstCombatRepairPriceRow] {
        &self.rows
    }

    pub fn normal_total(&self) -> u64 {
        self.normal_total
    }

    pub fn quick_total(&self) -> u64 {
        self.quick_total
    }

    /// A numeric comparison only, not original repair scene eligibility
    /// or proof of an actual paid/free repair (including full items).
    pub fn normal_affordable(&self) -> bool {
        self.normal_total <= u64::from(self.gold)
    }

    pub fn quick_affordable(&self) -> bool {
        self.quick_total <= u64::from(self.gold)
    }
}

/// Resolve prices from the same independently expected role/asset scope.
/// No historical birth durability substitution, virtual wallet, or
/// generated scene fact. The old NPD1 closed role's gold/gear are the only
/// inputs; no additional role asset or material authority.
pub fn quote_pinned_first_combat_repair_prices(
    current: &ValidatedNativePinnedJob9FirstCombatPayload,
    expected: NativeAssetScope,
) -> Result<NativeFirstCombatRepairPriceView, NativeFirstCombatRepairViewError> {
    use NativeFirstCombatRepairViewError as E;
    let id = current.identity();
    let starter = current.live_starter();
    let asset = starter.scope();
    let actual = NativeAssetScope {
        realm: id.realm,
        owner: id.owner,
        role: id.id,
        role_revision: current.revision(),
        asset_revision: asset.revision,
    };
    if actual != expected || asset.owner != id.owner || asset.character != id.id {
        return Err(E::WrongScope);
    }
    let profile = current.paid_witness().quest().birth().profile();
    if (profile.career().job(), profile.career().branch()) != (9, 0) {
        return Err(E::UnknownCurrentAssets);
    }
    let original_rows = profile.starter_equipment().rows();
    let mut rows = Vec::new();
    let mut normal_total = 0_u64;
    let mut quick_total = 0_u64;
    for (index, row) in starter.instances().iter().enumerate() {
        let item = u32::try_from(row.item.get()).map_err(|_| E::UnknownCurrentAssets)?;
        let metadata = starter_equipment_metadata(item).ok_or(E::UnknownCurrentAssets)?;
        if original_rows.get(index).map(|original| original.metadata) != Some(metadata)
            || row.local_id.get() != index as u64 + 1
            || row.quantity != 1
            || row.attributes != FreshStarterAttributes::NoExplicitRecords
            || row.position != BirthEquipmentPosition::Worn(metadata.slot)
            || row.current_durability > metadata.max_durability
        {
            return Err(E::UnknownCurrentAssets);
        }
        if row.current_durability == metadata.max_durability {
            continue;
        }
        // NPD1's independently checked closed source has no craft record;
        // use the original unreinforced repair table, not an unknown level.
        let normal = starter_repair_price(item, row.current_durability, 0, false)
            .map_err(E::Price)?;
        let quick = starter_repair_price(item, row.current_durability, 0, true)
            .map_err(E::Price)?;
        normal_total = normal_total.checked_add(normal).ok_or(E::Overflow)?;
        quick_total = quick_total.checked_add(quick).ok_or(E::Overflow)?;
        rows.push(NativeFirstCombatRepairPriceRow {
            local_id: row.local_id,
            item: row.item,
            canonical_key: 65536 + u32::from(metadata.slot.internal_slot()),
            current_durability: row.current_durability,
            maximum_durability: metadata.max_durability,
            normal_gold: normal,
            quick_gold: quick,
        });
    }
    Ok(NativeFirstCombatRepairPriceView {
        scope: actual,
        gold: current.live_gold(),
        rows,
        normal_total,
        quick_total,
    })
}
