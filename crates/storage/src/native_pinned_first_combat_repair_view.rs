//! Read-only original ordinary C23 price view of an already validated
//! closed NPD1/NPD2 current combat role. No repair plan, scene qualification,
//! money movement, item change, receipt or store write.
use crate::{
    native_pinned_job9_first_combat_codec::ValidatedNativePinnedJob9FirstCombatPayload,
    native_pinned_job9_story_combat_codec::ValidatedNativePinnedJob9StoryCombat,
};
use dof100_domain::{
    ItemId,
    native_birth_item_ledger::BirthEquipmentPosition,
    native_current_role_assets::{
        NativeAssetPosition, NativeAssetScope, NativeCurrentGearMetadata, NativeObservedValue,
        NativeRecordPresence,
    },
    native_starter_equipment::{
        FreshStarterAttributes, StarterEquipmentMetadata, starter_equipment_metadata,
    },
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
    fn empty(scope: NativeAssetScope, gold: u32) -> Self {
        Self {
            scope,
            gold,
            rows: Vec::new(),
            normal_total: 0,
            quick_total: 0,
        }
    }

    /// Both closed codecs prove the same original plain (upgrade0) data.
    /// Price only the current actual durability, never the historical value.
    fn add_damage(
        &mut self,
        local_id: NonZeroU64,
        item: ItemId,
        metadata: StarterEquipmentMetadata,
        current: u16,
    ) -> Result<(), NativeFirstCombatRepairViewError> {
        use NativeFirstCombatRepairViewError as E;
        if current > metadata.max_durability {
            return Err(E::UnknownCurrentAssets);
        }
        if current == metadata.max_durability {
            return Ok(());
        }
        let normal =
            starter_repair_price(metadata.template, current, 0, false).map_err(E::Price)?;
        let quick = starter_repair_price(metadata.template, current, 0, true).map_err(E::Price)?;
        self.normal_total = self.normal_total.checked_add(normal).ok_or(E::Overflow)?;
        self.quick_total = self.quick_total.checked_add(quick).ok_or(E::Overflow)?;
        self.rows.push(NativeFirstCombatRepairPriceRow {
            local_id,
            item,
            canonical_key: 65536 + u32::from(metadata.slot.internal_slot()),
            current_durability: current,
            maximum_durability: metadata.max_durability,
            normal_gold: normal,
            quick_gold: quick,
        });
        Ok(())
    }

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
    let mut view = NativeFirstCombatRepairPriceView::empty(actual, current.live_gold());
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
        view.add_damage(row.local_id, row.item, metadata, row.current_durability)?;
    }
    Ok(view)
}

/// Exact NPD2 current-asset successor. The transcript-validated canonical
/// NCA1 value is the only live gear/gold source. Closed original six plain
/// worn instances only: no general gear pricing or absent/unknown
/// durability inference. No claim that a decoded candidate is persisted.
pub fn quote_pinned_full_combat_repair_prices(
    current: &ValidatedNativePinnedJob9StoryCombat,
    expected: NativeAssetScope,
) -> Result<NativeFirstCombatRepairPriceView, NativeFirstCombatRepairViewError> {
    use NativeFirstCombatRepairViewError as E;
    let id = current.identity();
    let assets = current.live_assets();
    let actual = assets.scope();
    if actual != expected
        || actual.realm != id.realm
        || actual.owner != id.owner
        || actual.role != id.id
        || actual.role_revision != current.revision()
    {
        return Err(E::WrongScope);
    }
    let profile = current.paid_witness().quest().birth().profile();
    if (profile.career().job(), profile.career().branch()) != (9, 0)
        || !assets.all_closed_fields_known()
        || assets.bag_expansion() != 0
        || assets.next_instance().get() != 7
        || assets.gear().len() != 6
        || !assets.stacks().is_empty()
        || !assets.locks().is_empty()
    {
        return Err(E::UnknownCurrentAssets);
    }
    let original_rows = profile.starter_equipment().rows();
    let mut view = NativeFirstCombatRepairPriceView::empty(actual, assets.gold());
    for (index, row) in assets.gear().iter().enumerate() {
        let metadata = starter_equipment_metadata(row.item).ok_or(E::UnknownCurrentAssets)?;
        let expected_metadata = NativeCurrentGearMetadata::Known {
            minimum_level: metadata.minimum_level,
            rarity: metadata.rarity,
            native_part: metadata.slot.internal_slot(),
            maximum_durability: metadata.max_durability,
            offhand_allowed: None,
        };
        if original_rows.get(index).map(|original| original.metadata) != Some(metadata)
            || row.local_id.get() != index as u64 + 1
            || row.quantity != 1
            || row.metadata != expected_metadata
            || row.position != NativeAssetPosition::Worn(metadata.slot.internal_slot())
            || row.attributes.unsealed != NativeObservedValue::KnownAbsent
            || row.attributes.craft != NativeObservedValue::KnownAbsent
            || row.attributes.change_ability != NativeRecordPresence::KnownAbsent
            || row.attributes.other_records != NativeRecordPresence::KnownAbsent
        {
            return Err(E::UnknownCurrentAssets);
        }
        let NativeObservedValue::Recorded(durability) = row.attributes.durability else {
            return Err(E::UnknownCurrentAssets);
        };
        let item = ItemId::new(u64::from(row.item)).map_err(|_| E::UnknownCurrentAssets)?;
        view.add_damage(row.local_id, item, metadata, durability)?;
    }
    Ok(view)
}
