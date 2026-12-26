//! Pure original C23 gold-repair quote, restricted to verified starter templates.
use crate::{
    ItemId, native_birth_item_ledger::BirthEquipmentPosition as Position,
    native_fresh_role::NativeFreshRoleProfile,
    native_starter_equipment::starter_equipment_metadata, native_starter_move::StarterMoveScope,
};
use std::{collections::BTreeSet, num::NonZeroU64};

// Original pricetable rate is a C# float, widened to double in Cost.
const REPAIR_RATE: f32 = 0.08415;
const QUICK_MULTIPLIER: f64 = 1.5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StarterRepairError {
    UnknownTemplate,
    UnknownDurability,
    UnknownReinforcement,
    InvalidDurability,
    InvalidReinforcement,
    InvalidScene,
    WrongScope,
    IncompleteObservation,
    InvalidIdentity,
    InvalidPosition,
    DuplicateIdentity,
    DuplicatePosition,
    TargetChanged,
    NoTargets,
    InvalidGold,
    InsufficientGold,
    Overflow,
}

/// Pure display arithmetic for an independently observed original rule.
/// A supplied tuple does not establish item identity or repair eligibility.
/// Unknown or unsupported inputs must be excluded by the caller.
pub fn repair_quote_from_observed_rule(
    price: u32,
    grade: u32,
    maximum: u16,
    current: u16,
    reinforcement: u8,
    quick: bool,
) -> Option<u64> {
    if maximum == 0 || current > maximum || reinforcement > 107 {
        return None;
    }
    // The original price and grade expression uses a signed integer
    // product before converting to double. Reject unverified overflow.
    let grade_plus_five = i32::try_from(grade).ok()?.checked_add(5)?;
    let price_grade = i32::try_from(price).ok()?.checked_mul(grade_plus_five)?;
    let mut cost = (f64::from(price_grade) / 10.0)
        * f64::from(REPAIR_RATE)
        / f64::from(maximum)
        * f64::from(maximum - current);
    // All 108 verified reinforcement multipliers are exactly one.
    if quick {
        cost *= QUICK_MULTIPLIER;
    }
    Some((cost + 0.5).trunc() as u64)
}

/// Ordinary manual C23 pricing; 108 verified reinforcement multipliers are
/// all one. Reject unverified ranges instead of guessing a legacy default.
pub fn starter_repair_price(
    template: u32,
    current: u16,
    reinforcement: u8,
    quick: bool,
) -> Result<u64, StarterRepairError> {
    use StarterRepairError as E;
    let m = starter_equipment_metadata(template).ok_or(E::UnknownTemplate)?;
    if current > m.max_durability || m.max_durability == 0 {
        return Err(E::InvalidDurability);
    }
    if reinforcement > 107 {
        return Err(E::InvalidReinforcement);
    }
    repair_quote_from_observed_rule(
        u32::from(m.repair_price),
        u32::from(m.repair_grade),
        m.max_durability,
        current,
        reinforcement,
        quick,
    )
    .ok_or(E::Overflow)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterRepairScope {
    pub role_revision: u64,
    pub assets: StarterMoveScope,
}

/// Trusted host scene observation, never inferred from a client request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StarterRepairScene {
    Town,
    Dungeon {
        dungeon: u32,
        map: u32,
        alive: bool,
        settlement_published: bool,
    },
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterRepairRow {
    pub local_id: NonZeroU64,
    pub item: ItemId,
    pub position: Position,
    pub quantity: u8,
    pub durability: Option<u16>,
    pub reinforcement: Option<u8>,
    pub locked: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StarterRepairTarget {
    One {
        local_id: NonZeroU64,
        item: ItemId,
        position: Position,
    },
    /// Native manual C23 all: worn equipment and bag quick slots 3..8 ONLY.
    All,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterRepairRequest {
    pub scope: StarterRepairScope,
    pub target: StarterRepairTarget,
    pub quick: bool,
}

/// Only a trusted complete observation of the six original instances, not an
/// arbitrary asset restore, client claim, or real current role authority.
pub struct StarterRepairObservation<'a> {
    pub scope: StarterRepairScope,
    pub profile: &'a NativeFreshRoleProfile,
    pub scene: StarterRepairScene,
    pub gold: u64,
    pub rows: &'a [StarterRepairRow],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterRepairChange {
    pub before: StarterRepairRow,
    pub maximum: u16,
    pub price: u64,
    /// Bare bag slot, or 65536 + actual internal worn slot; not actor code.
    pub canonical_key: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StarterRepairPlan {
    scope: StarterRepairScope,
    changes: Vec<StarterRepairChange>,
    gold_before: u64,
    gold_after: u64,
}

impl StarterRepairPlan {
    pub fn scope(&self) -> StarterRepairScope {
        self.scope
    }
    pub fn changes(&self) -> &[StarterRepairChange] {
        &self.changes
    }
    pub fn gold_before(&self) -> u64 {
        self.gold_before
    }
    pub fn gold_after(&self) -> u64 {
        self.gold_after
    }
    pub fn total(&self) -> u64 {
        self.gold_before - self.gold_after
    }
}

fn key(position: Position) -> Result<u32, StarterRepairError> {
    match position {
        Position::Bag(slot) if (3..=40).contains(&slot) => Ok(u32::from(slot)),
        Position::Worn(slot) => Ok(65536 + u32::from(slot.internal_slot())),
        _ => Err(StarterRepairError::InvalidPosition),
    }
}

/// Plan only. No gold deduction or mutation, no receipt, coupon, premium
/// auto-repair, C217 full bag repair, wire response or battle-pass award.
pub fn plan_starter_repair(
    observed: &StarterRepairObservation<'_>,
    request: StarterRepairRequest,
) -> Result<StarterRepairPlan, StarterRepairError> {
    use StarterRepairError as E;
    if observed.scope != request.scope {
        return Err(E::WrongScope);
    }
    match observed.scene {
        StarterRepairScene::Town => {}
        StarterRepairScene::Dungeon {
            dungeon,
            map,
            alive,
            settlement_published,
        } if dungeon != 0 && map != 0 && alive && (request.quick || settlement_published) => {}
        _ => return Err(E::InvalidScene),
    }
    if observed.gold > i32::MAX as u64 {
        return Err(E::InvalidGold);
    }
    if observed.rows.len() != 6 {
        return Err(E::IncompleteObservation);
    }
    let mut identities = BTreeSet::new();
    let mut positions = BTreeSet::new();
    // These actual six starter identities are deterministic birth-local IDs;
    // no metadata/slot guess, missing value, duplicate or foreign asset.
    for row in observed.rows {
        if !identities.insert(row.local_id) {
            return Err(E::DuplicateIdentity);
        }
        let key = key(row.position)?;
        if !positions.insert(key) {
            return Err(E::DuplicatePosition);
        }
        let template = u32::try_from(row.item.get()).map_err(|_| E::UnknownTemplate)?;
        let meta = starter_equipment_metadata(template).ok_or(E::UnknownTemplate)?;
        let index = usize::try_from(row.local_id.get() - 1).map_err(|_| E::InvalidIdentity)?;
        let starter = observed
            .profile
            .starter_equipment()
            .rows()
            .get(index)
            .ok_or(E::InvalidIdentity)?;
        if starter.metadata != meta || row.quantity != 1 {
            return Err(E::InvalidIdentity);
        }
        if let Position::Worn(slot) = row.position {
            if slot != meta.slot {
                return Err(E::InvalidPosition);
            }
        }
        let current = row.durability.ok_or(E::UnknownDurability)?;
        let reinforcement = row.reinforcement.ok_or(E::UnknownReinforcement)?;
        if current > meta.max_durability {
            return Err(E::InvalidDurability);
        }
        if reinforcement > 107 {
            return Err(E::InvalidReinforcement);
        }
    }
    let targets: Vec<_> = match request.target {
        StarterRepairTarget::One {
            local_id,
            item,
            position,
        } => vec![
            observed
                .rows
                .iter()
                .find(|r| r.local_id == local_id && r.item == item && r.position == position)
                .ok_or(E::TargetChanged)?,
        ],
        StarterRepairTarget::All => observed
            .rows
            .iter()
            .filter(|row| matches!(row.position, Position::Worn(_) | Position::Bag(3..=8)))
            .collect(),
    };
    if targets.is_empty() {
        return Err(E::NoTargets);
    }
    let mut changes = Vec::new();
    let mut total = 0_u64;
    for row in targets {
        let template = u32::try_from(row.item.get()).map_err(|_| E::UnknownTemplate)?;
        let meta = starter_equipment_metadata(template).ok_or(E::UnknownTemplate)?;
        let current = row.durability.ok_or(E::UnknownDurability)?;
        if current == meta.max_durability {
            continue;
        }
        let price = starter_repair_price(
            template,
            current,
            row.reinforcement.ok_or(E::UnknownReinforcement)?,
            request.quick,
        )?;
        total = total.checked_add(price).ok_or(E::Overflow)?;
        // C23 permits a locked instance's same-slot repair; never change lock,
        // identifier, quantity, position or other attributes in this plan.
        changes.push(StarterRepairChange {
            before: *row,
            maximum: meta.max_durability,
            price,
            canonical_key: key(row.position)?,
        });
    }
    let gold_after = observed
        .gold
        .checked_sub(total)
        .ok_or(E::InsufficientGold)?;
    Ok(StarterRepairPlan {
        scope: observed.scope,
        changes,
        gold_before: observed.gold,
        gold_after,
    })
}
