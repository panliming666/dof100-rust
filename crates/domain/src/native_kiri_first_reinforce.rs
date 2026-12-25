//! Source-closed original paid Kiri +0 -> +1 candidate for the actual
//! verified C80 weapon fixture. No persistence, RNG, grant or packet.
use crate::{
    CharacterId,
    native_shared_materials::{
        SharedMaterialBalances, SharedMaterialKind, SharedMaterialScope,
    },
};
use std::num::NonZeroU64;

pub const KIRI_FIRST_WEAPON: u32 = 101040585;
pub const KIRI_FIRST_DURABILITY: u16 = 48;
pub const KIRI_FIRST_CUBES: u32 = 10;
pub const KIRI_FIRST_PASS_FACT: (u8, u32) = (16, 1);

/// The verified high-level rarity6 weapon uses original f32 intermediate
/// rounding: table price 73875, weapon 1.2, rarity 8, first-step 0.5.
pub fn kiri_first_gold_price() -> u32 {
    fn round(value: f32) -> u32 {
        (value + 0.5) as u32
    }
    let amount = round(73875.0_f32 * 1.2);
    let amount = round(amount as f32 * 8.0);
    round(amount as f32 * 0.5)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KiriFirstScope {
    pub account: SharedMaterialScope,
    pub role: CharacterId,
    pub role_revision: u64,
    pub asset_revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KiriFirstPosition {
    Bag(u16),
    /// Actual actor slot, not the internal worn slot.
    WornActor(u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KiriFirstDurability {
    Explicit(u16),
    /// Proven absent in a complete current record, not an unknown old value.
    KnownAbsent,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KiriFirstGear {
    pub local_id: NonZeroU64,
    pub item: u32,
    pub position: KiriFirstPosition,
    pub quantity: u8,
    pub durability: KiriFirstDurability,
    pub locked: bool,
    /// Complete current source observation: no explicit craft record.
    /// The original default is upgrade0/type0 and no growth expiry.
    pub craft_record_known_absent: bool,
    /// Original current rent/remodel/upgrade prohibition observations.
    pub original_upgrade_allowed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KiriFirstScene {
    pub town_phase: bool,
    pub town: u16,
    pub area: u8,
    pub x: i32,
    pub y: i32,
    pub ordinary_run_scope: bool,
    pub effective_completed_3156: bool,
    /// Proven ordinary native NPC implementation and no actual discount.
    pub ordinary_kiri_available: bool,
    pub discount: Option<bool>,
}

/// Current observed game state. A complete canonical account pool is the
/// sole quantity authority; there is no second role-local 3037 balance.
pub struct KiriFirstObservation<'a> {
    pub scope: KiriFirstScope,
    pub level: u8,
    pub scene: KiriFirstScene,
    pub gold: u64,
    pub gear: KiriFirstGear,
    pub complete_target_identity: bool,
    pub cube_source_unlocked: bool,
    pub cube_source_canonical: bool,
    pub bag_expansion: u8,
    pub shared: &'a SharedMaterialBalances,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct KiriFirstRequest {
    pub scope: KiriFirstScope,
    pub local_id: NonZeroU64,
    pub item: u32,
    pub position: KiriFirstPosition,
    /// Actual explicit canonical source from the covered C80 fixture.
    pub material_slot: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KiriFirstError {
    StaleScope,
    WrongScene,
    UnsupportedLevel,
    UnsupportedPrice,
    UnknownIdentity,
    WrongTarget,
    InvalidPosition,
    Locked,
    UnknownCraft,
    IneligibleGear,
    UnknownDurability,
    Damaged,
    InvalidGold,
    InsufficientGold,
    InvalidMaterialSource,
    InsufficientCubes,
    RevisionOverflow,
    InvalidMaterialState,
}

/// Proposed complete account replacement and exact same-position role delta.
/// No successful result is a receipt; future commit must revalidate all
/// current observations atomically, including the original battle-pass fact.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KiriFirstPlan {
    pub before: KiriFirstGear,
    pub canonical_key: u32,
    pub scope: KiriFirstScope,
    pub gold_before: u64,
    pub gold_after: u64,
    pub material_before: SharedMaterialBalances,
    pub material_after: SharedMaterialBalances,
    pub upgrade_before: u8,
    pub upgrade_after: u8,
    pub pass_fact: (u8, u32),
}

pub fn plan_kiri_first_reinforce(
    observed: &KiriFirstObservation<'_>,
    request: KiriFirstRequest,
) -> Result<KiriFirstPlan, KiriFirstError> {
    use KiriFirstError as E;
    if observed.scope != request.scope || observed.shared.scope() != request.scope.account {
        return Err(E::StaleScope);
    }
    let scene = observed.scene;
    if !scene.town_phase
        || scene.town != 39
        || scene.area != 0
        || (i64::from(scene.x) - 2701).abs() > 180
        || (i64::from(scene.y) - 156).abs() > 100
        || !scene.ordinary_run_scope
        || !scene.effective_completed_3156
        || !scene.ordinary_kiri_available
    {
        return Err(E::WrongScene);
    }
    // Only the actual original regression's known level100 scope. No
    // extrapolation to arbitrary role level, equipment or older stage.
    if observed.level != 100 {
        return Err(E::UnsupportedLevel);
    }
    if scene.discount != Some(false) {
        return Err(E::UnsupportedPrice);
    }
    let gear = observed.gear;
    if !observed.complete_target_identity {
        return Err(E::UnknownIdentity);
    }
    if gear.item != KIRI_FIRST_WEAPON
        || request.item != gear.item
        || request.local_id != gear.local_id
        || request.position != gear.position
        || gear.quantity != 1
    {
        return Err(E::WrongTarget);
    }
    if !matches!(observed.bag_expansion, 0 | 8 | 16 | 24) {
        return Err(E::InvalidPosition);
    }
    let key = match gear.position {
        KiriFirstPosition::Bag(slot)
            if (3..=40 + u16::from(observed.bag_expansion)).contains(&slot) =>
        {
            u32::from(slot)
        }
        KiriFirstPosition::WornActor(12) => 65536 + 11,
        _ => return Err(E::InvalidPosition),
    };
    if gear.locked || !observed.cube_source_unlocked {
        return Err(E::Locked);
    }
    if !gear.craft_record_known_absent {
        return Err(E::UnknownCraft);
    }
    if !gear.original_upgrade_allowed {
        return Err(E::IneligibleGear);
    }
    match gear.durability {
        KiriFirstDurability::Explicit(KIRI_FIRST_DURABILITY) | KiriFirstDurability::KnownAbsent => {}
        KiriFirstDurability::Explicit(_) => return Err(E::Damaged),
        KiriFirstDurability::Unknown => return Err(E::UnknownDurability),
    }
    let kind = SharedMaterialKind::ColorlessCube;
    if request.material_slot != kind.slot() || !observed.cube_source_canonical {
        return Err(E::InvalidMaterialSource);
    }
    let gold = observed.gold;
    if gold > i32::MAX as u64 {
        return Err(E::InvalidGold);
    }
    let gold_after = gold
        .checked_sub(u64::from(kiri_first_gold_price()))
        .ok_or(E::InsufficientGold)?;
    let cubes_after = observed
        .shared
        .quantity(kind)
        .checked_sub(KIRI_FIRST_CUBES)
        .ok_or(E::InsufficientCubes)?;
    let revision = request
        .scope
        .account
        .revision
        .checked_add(1)
        .ok_or(E::RevisionOverflow)?;
    // Do not synthesize a role-local copy of shared material storage.
    // Compute a complete candidate using the existing canonical balance type.
    let mut rows = observed.shared.rows();
    let row = rows
        .iter_mut()
        .find(|row| row.item == kind.item())
        .ok_or(E::InvalidMaterialState)?;
    row.quantity = u64::from(cubes_after);
    let material_after = SharedMaterialBalances::restore_complete(
        SharedMaterialScope {
            revision,
            ..request.scope.account
        },
        &rows,
    )
    .map_err(|_| E::InvalidMaterialState)?;
    Ok(KiriFirstPlan {
        before: gear,
        canonical_key: key,
        scope: request.scope,
        gold_before: gold,
        gold_after,
        material_before: observed.shared.clone(),
        material_after,
        upgrade_before: 0,
        upgrade_after: 1,
        pass_fact: KIRI_FIRST_PASS_FACT,
    })
}
