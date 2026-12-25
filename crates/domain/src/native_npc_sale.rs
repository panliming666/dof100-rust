//! Closed ordinary C22 sale preflight for two source-proven CN100 templates.
//! No real merchant authority, asset destruction, role wallet write or ACK.
use crate::{AccountId, CharacterId, NativeRealmKey, content_stage::ContentStage};
use std::{collections::BTreeSet, num::NonZeroU64};

pub const NATIVE_SALE_GEAR: u32 = 101030782;
pub const NATIVE_SALE_GEAR_SLOT: u16 = 9;
pub const NATIVE_SALE_GEAR_PRICE: u32 = 115;
pub const NATIVE_SALE_MATERIAL: u32 = 3166;
pub const NATIVE_SALE_MATERIAL_SLOT: u16 = 121;
pub const NATIVE_SALE_MATERIAL_PRICE: u32 = 2;
pub const NATIVE_SALE_GOLD_MAX: u32 = i32::MAX as u32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NpcSaleScope {
    pub realm: NativeRealmKey,
    pub stage: ContentStage,
    pub owner: AccountId,
    pub role: CharacterId,
    pub role_revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NpcSaleBagRow {
    pub slot: u16,
    pub item: u32,
    pub count: u32,
    /// Required on the independently owned single equipment instance.
    pub local_instance: Option<NonZeroU64>,
    /// Must come from the actual complete original per-slot state.
    pub metadata_complete: bool,
    pub locked: bool,
    pub fused: bool,
    /// Complete original category/restriction preflight, including
    /// fixed material, quest, protected MOD/trade-only assets.
    pub protected: bool,
    /// None means no explicit stored override in a verified complete row.
    pub durability: Option<u16>,
}

/// An independently trusted actual current role and original bag/gold
/// observation, not a client-supplied role, login or merchant selection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NpcSaleObservation<'a> {
    pub scope: NpcSaleScope,
    pub original_rules_verified: bool,
    pub complete_bag: bool,
    pub complete_locks: bool,
    pub gold: Option<u32>,
    pub town: u16,
    pub area: u16,
    pub ready: bool,
    pub no_active_run: bool,
    pub rows: &'a [NpcSaleBagRow],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NpcSaleError {
    WrongScope,
    UnsupportedStage,
    WrongGate,
    UnknownState,
    InvalidRequest,
    InvalidBag,
    UnsupportedRow,
    Locked,
    InvalidQuantity,
    InvalidInstance,
    GoldOverflow,
}

/// Descriptive result only. An actual transaction must independently
/// revalidate and atomically consume/remove all related per-slot state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NpcSaleLineQuote {
    pub row: NpcSaleBagRow,
    pub quantity: u32,
    pub unit_price: u32,
    pub remaining: u32,
    pub remove_equipment_metadata: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NpcSalePreflight {
    scope: NpcSaleScope,
    gold_before: u32,
    gold_after_candidate: u32,
    lines: Vec<NpcSaleLineQuote>,
}

impl NpcSalePreflight {
    pub fn scope(&self) -> NpcSaleScope {
        self.scope
    }

    pub fn gold_before(&self) -> u32 {
        self.gold_before
    }

    /// A computed quote, NOT the current wallet or persisted credit.
    pub fn gold_after_candidate(&self) -> u32 {
        self.gold_after_candidate
    }

    pub fn total(&self) -> u32 {
        self.gold_after_candidate - self.gold_before
    }

    pub fn lines(&self) -> &[NpcSaleLineQuote] {
        &self.lines
    }
}

/// Exact closed original C22 NPC1/shop2 body followed by one to 255
/// original 11-byte rows. The original parser accepts the wrapped u32
/// checksum (list+slot+count)*2 or that value plus one, not arbitrary sums.
fn request_lines(request: &[u8]) -> Result<Vec<(u16, u32)>, NpcSaleError> {
    use NpcSaleError as E;
    if request.len() < 9 || request[..8] != [1, 0, 0, 0, 2, 0, 0, 0] {
        return Err(E::InvalidRequest);
    }
    let count = usize::from(request[8]);
    if count == 0 || request.len() != 9 + 11 * count {
        return Err(E::InvalidRequest);
    }
    let mut seen = BTreeSet::new();
    let mut lines = Vec::with_capacity(count);
    for raw in request[9..].chunks_exact(11) {
        let list = raw[0];
        let slot = u16::from_le_bytes([raw[1], raw[2]]);
        let quantity = u32::from_le_bytes([raw[3], raw[4], raw[5], raw[6]]);
        let checksum = u32::from_le_bytes([raw[7], raw[8], raw[9], raw[10]]);
        let original = u32::from(list)
            .wrapping_add(u32::from(slot))
            .wrapping_add(quantity)
            .wrapping_mul(2);
        if list != 0
            || slot < 3
            || quantity == 0
            || (checksum != original && checksum != original.wrapping_add(1))
            || !seen.insert(slot)
        {
            return Err(E::InvalidRequest);
        }
        lines.push((slot, quantity));
    }
    Ok(lines)
}

/// Preflight the complete batch against one unchanged current observation.
/// Only the exact original source cases are admitted: 101030782@9 and
/// 3166@121; no fallback NPC price or alternate material/gear/template.
/// This cannot prove merchant/session authority or commit anything.
pub fn preflight_native_npc_sale(
    current: NpcSaleObservation<'_>,
    expected: NpcSaleScope,
    request: &[u8],
) -> Result<NpcSalePreflight, NpcSaleError> {
    use NpcSaleError as E;
    if current.scope != expected {
        return Err(E::WrongScope);
    }
    if expected.stage != ContentStage::Level100 {
        return Err(E::UnsupportedStage);
    }
    if current.town != 38 || current.area != 0 || !current.ready || !current.no_active_run {
        return Err(E::WrongGate);
    }
    if !current.original_rules_verified || !current.complete_bag || !current.complete_locks {
        return Err(E::UnknownState);
    }
    let gold = current.gold.ok_or(E::UnknownState)?;
    if gold > NATIVE_SALE_GOLD_MAX {
        return Err(E::GoldOverflow);
    }
    let requested = request_lines(request)?;
    let mut slots = BTreeSet::new();
    let mut instances = BTreeSet::new();
    for row in current.rows {
        if row.slot == 0
            || row.item == 0
            || row.count == 0
            || row.count > i32::MAX as u32
            || !slots.insert(row.slot)
            || row.local_instance.is_some_and(|id| !instances.insert(id))
        {
            return Err(E::InvalidBag);
        }
    }
    let mut proposed_gold = gold;
    let mut lines = Vec::with_capacity(requested.len());
    for (slot, quantity) in requested {
        let row = current
            .rows
            .iter()
            .find(|row| row.slot == slot)
            .copied()
            .ok_or(E::UnsupportedRow)?;
        if !row.metadata_complete {
            return Err(E::UnknownState);
        }
        if row.locked {
            return Err(E::Locked);
        }
        if row.protected || row.fused {
            return Err(E::UnsupportedRow);
        }
        let (unit_price, gear) = match (slot, row.item) {
            (NATIVE_SALE_GEAR_SLOT, NATIVE_SALE_GEAR) => (NATIVE_SALE_GEAR_PRICE, true),
            (NATIVE_SALE_MATERIAL_SLOT, NATIVE_SALE_MATERIAL) => {
                (NATIVE_SALE_MATERIAL_PRICE, false)
            }
            _ => return Err(E::UnsupportedRow),
        };
        if quantity > row.count || (gear && (quantity != 1 || row.count != 1)) {
            return Err(E::InvalidQuantity);
        }
        if gear && row.local_instance.is_none() {
            return Err(E::InvalidInstance);
        }
        // Original gear sale removes stored durability; never read it as
        // a stack count or modify the unit price. Invalid observed override
        // isn't sufficient evidence of a valid ordinary equipment state.
        if (gear && row.durability.is_some_and(|value| value > 45))
            || (!gear && row.durability.is_some())
        {
            return Err(E::UnsupportedRow);
        }
        let credit = unit_price.checked_mul(quantity).ok_or(E::GoldOverflow)?;
        proposed_gold = proposed_gold
            .checked_add(credit)
            .filter(|&value| value <= NATIVE_SALE_GOLD_MAX)
            .ok_or(E::GoldOverflow)?;
        lines.push(NpcSaleLineQuote {
            row,
            quantity,
            unit_price,
            remaining: row.count - quantity,
            remove_equipment_metadata: gear,
        });
    }
    Ok(NpcSalePreflight {
        scope: expected,
        gold_before: gold,
        gold_after_candidate: proposed_gold,
        lines,
    })
}
