//! Original paid-service auto-repair candidate for complete job9 starter items.
//! No purchase, account or item write, authentication, or wire reply.
use crate::{
    FatigueDay,
    native_birth_item_ledger::{BirthEquipmentInstance, BirthEquipmentPosition as Position},
    native_fresh_role::NativeFreshRoleProfile,
    native_starter_equipment::starter_equipment_metadata,
    native_starter_move::StarterMoveScope,
};
use std::collections::BTreeSet;

const DAILY_REPAIRS: u8 = 6;
const MAX_UTC_SECONDS: i64 = 253402271999;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterAutoRepairScope {
    pub role_revision: u64,
    pub account_revision: u64,
    pub assets: StarterMoveScope,
}

/// Actual independently observed account service state. A known absent
/// entitlement may be represented by the original disabled zero expiry,
/// never by treating an unknown account observation as active.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterAutoRepairTerms {
    pub day: FatigueDay,
    pub repair_until: i64,
    pub repairs: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AutoRepairDurabilityEvidence {
    ExplicitRecord,
    KnownFreshAbsent,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterAutoRepairRow {
    pub instance: BirthEquipmentInstance,
    pub evidence: AutoRepairDurabilityEvidence,
}

/// Original auto service only explicitly requires Dungeon and nonzero
/// dungeon ID, unlike the separate manual/coupon loaded living gates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StarterAutoRepairScene {
    Dungeon { dungeon: u32 },
    Other,
}

pub struct StarterAutoRepairObservation<'a> {
    pub scope: StarterAutoRepairScope,
    pub profile: &'a NativeFreshRoleProfile,
    pub scene: StarterAutoRepairScene,
    pub service: Option<StarterAutoRepairTerms>,
    pub now_utc: Option<i64>,
    pub gold: u64,
    pub complete_starter_only: bool,
    pub rows: &'a [StarterAutoRepairRow],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StarterAutoRepairError {
    WrongScope,
    InvalidScene,
    UnsupportedCareer,
    UnknownObservation,
    InvalidService,
    InactiveService,
    Exhausted,
    InvalidGold,
    IncompleteEquipment,
    InvalidInstance,
    InvalidPosition,
    InvalidDurability,
    NoBrokenEligible,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterAutoRepairChange {
    pub before: BirthEquipmentInstance,
    pub canonical_key: u32,
    pub after_durability: u16,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StarterAutoRepairPlan {
    pub scope: StarterAutoRepairScope,
    pub terms_before: StarterAutoRepairTerms,
    pub terms_after: StarterAutoRepairTerms,
    /// Unchanged; this original service does not charge gold or a coupon.
    pub gold: u64,
    pub changes: Vec<StarterAutoRepairChange>,
}

fn valid_day(day: FatigueDay) -> bool {
    (FatigueDay::from_unix_seconds(0)..=FatigueDay::from_unix_seconds(MAX_UTC_SECONDS))
        .contains(&day)
}

/// Requires the trusted complete actual current role + account scope, and
/// actual service observation at the captured current original service day.
/// Only recorded broken eligible gear triggers. Preserve all other asset
/// state/locks; the account consumes one daily service use per batch.
pub fn plan_starter_auto_repair(
    observed: &StarterAutoRepairObservation<'_>,
    expected_scope: StarterAutoRepairScope,
) -> Result<StarterAutoRepairPlan, StarterAutoRepairError> {
    use StarterAutoRepairError as E;
    if observed.scope != expected_scope {
        return Err(E::WrongScope);
    }
    if !matches!(observed.scene, StarterAutoRepairScene::Dungeon { dungeon } if dungeon != 0) {
        return Err(E::InvalidScene);
    }
    let starter = observed.profile.starter_equipment();
    if (starter.job(), starter.branch()) != (9, 0) {
        return Err(E::UnsupportedCareer);
    }
    if observed.gold > i32::MAX as u64 {
        return Err(E::InvalidGold);
    }
    if !observed.complete_starter_only || observed.rows.len() != 6 {
        return Err(E::IncompleteEquipment);
    }
    let mut ids = BTreeSet::new();
    let mut positions = BTreeSet::new();
    let mut broken = false;
    let mut changes = Vec::new();
    for row in observed.rows {
        let instance = row.instance;
        let index = usize::try_from(instance.local_id.get() - 1).map_err(|_| E::InvalidInstance)?;
        let expected = starter.rows().get(index).ok_or(E::InvalidInstance)?;
        let template = u32::try_from(instance.item.get()).map_err(|_| E::InvalidInstance)?;
        let meta = starter_equipment_metadata(template).ok_or(E::InvalidInstance)?;
        if expected.metadata != meta
            || instance.quantity != 1
            || instance.attributes != expected.attributes
            || !ids.insert(instance.local_id)
        {
            return Err(E::InvalidInstance);
        }
        let (key, eligible) = match instance.position {
            Position::Worn(slot) if slot == meta.slot => {
                (65536 + u32::from(slot.internal_slot()), true)
            }
            Position::Bag(slot @ 3..=40) => (u32::from(slot), slot <= 8),
            _ => return Err(E::InvalidPosition),
        };
        if !positions.insert(key) {
            return Err(E::InvalidPosition);
        }
        if meta.max_durability == 0 || instance.current_durability > meta.max_durability {
            return Err(E::InvalidDurability);
        }
        match row.evidence {
            AutoRepairDurabilityEvidence::Unknown => return Err(E::UnknownObservation),
            AutoRepairDurabilityEvidence::KnownFreshAbsent => {
                if instance.current_durability != meta.max_durability {
                    return Err(E::InvalidDurability);
                }
                continue;
            }
            AutoRepairDurabilityEvidence::ExplicitRecord => {}
        }
        if eligible && instance.current_durability < meta.max_durability {
            broken |= instance.current_durability == 0;
            changes.push(StarterAutoRepairChange {
                before: instance,
                canonical_key: key,
                after_durability: meta.max_durability,
            });
        }
    }
    if !broken {
        return Err(E::NoBrokenEligible);
    }

    let terms_before = observed.service.ok_or(E::UnknownObservation)?;
    let now = observed.now_utc.ok_or(E::UnknownObservation)?;
    if !(0..=MAX_UTC_SECONDS).contains(&now)
        || !(0..=MAX_UTC_SECONDS).contains(&terms_before.repair_until)
        || !valid_day(terms_before.day)
        || terms_before.repairs > DAILY_REPAIRS
    {
        return Err(E::InvalidService);
    }
    let day = FatigueDay::from_unix_seconds(now);
    if terms_before.day > day {
        return Err(E::InvalidService);
    }
    if terms_before.repair_until <= now {
        return Err(E::InactiveService);
    }
    let used = if terms_before.day < day {
        0
    } else {
        terms_before.repairs
    };
    if used >= DAILY_REPAIRS {
        return Err(E::Exhausted);
    }
    Ok(StarterAutoRepairPlan {
        scope: observed.scope,
        terms_before,
        terms_after: StarterAutoRepairTerms {
            day,
            repairs: used + 1,
            ..terms_before
        },
        gold: observed.gold,
        changes,
    })
}
