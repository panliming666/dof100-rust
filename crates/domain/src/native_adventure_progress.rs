//! Original Adventure Team progress read projection from the entire observed owner roster.
//! No persistence, account initialization, rewards, period normalization or packet sends.
use crate::{AccountId, CharacterId, NativeRealmKey};
use std::collections::BTreeSet;

/// Original AdventureRules.Pvf.cs table, indexed by the level being entered.
pub const ADVENTURE_REQUIRED: [u64; 41] = [
    0,
    0,
    500000000,
    530000000,
    561800000,
    595508000,
    631238480,
    669112788,
    709259556,
    751815129,
    796924037,
    844739479,
    895423848,
    949149279,
    1006098235,
    1066464130,
    1130451977,
    1198279096,
    1270175842,
    1346386392,
    1427169576,
    1512799751,
    1603567736,
    1699781800,
    1801768708,
    1909874830,
    2024467320,
    2145935359,
    2274691481,
    2411172970,
    2555843348,
    2709193949,
    2871745586,
    3044050321,
    3226693340,
    3420294941,
    9616082053,
    17603507941,
    27587790301,
    39568929133,
    51550067965,
];
pub const ADVENTURE_POINT_INTERVAL: u64 = 15_000_000;
pub const ADVENTURE_POINT_LIMIT: i32 = 250;
pub const ADVENTURE_CAPSULE_CAP: u64 = 116_914_950;

/// Descriptive scope of one consistent, already observed owner snapshot.
/// These revision values are supplied by the current source owner, not
/// proof of a new version authority, lease or right to mutate an account.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AdventureProgressScope {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub world_revision: u64,
    pub roster_revision: u64,
    pub account_revision: u64,
}

/// All 20 scalar fields of the original nested FestivalMaterials. Values
/// are copied, including signed historical data; this is not shared12.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedFestivalMaterials {
    pub leaves: i32,
    pub opal: i32,
    pub emerald: i32,
    pub topaz: i32,
    pub sapphire: i32,
    pub ruby: i32,
    pub amethyst: i32,
    pub diamond: i32,
    pub danjin_coin: i32,
    pub pixel_pieces: i32,
    pub anniversary_seals: i32,
    pub chaos_seals: i32,
    pub panda_coin: i32,
    pub bamboo_coin: i32,
    pub jar_fragment: i32,
    pub sanctuary_mark: i32,
    pub destiny_owned: i32,
    pub world_tree_fruit: i32,
    pub neo_essence: i32,
    pub neo_fragments: i32,
}

/// All ten original AradMaterials scalar fields and its nested festival
/// state. Neither omitted account fields nor these materials are defaulted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedAdventureMaterials {
    pub event_ticket: i32,
    pub special_ticket: i32,
    pub ticket: i32,
    pub gem: i32,
    pub other_gem: i32,
    pub undying: i32,
    pub compass_a: i32,
    pub compass_s: i32,
    pub compass_ss: i32,
    pub compass_sss: i32,
    pub festival: ObservedFestivalMaterials,
}

/// The exact source account operands consumed by TeamProgress, already
/// normalized by the authoritative source for its service day/week/month.
/// This does not encode or replace the entire AdventureAccount (42 fields).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedAdventureProgressFields {
    pub retired: u64,
    pub extra: u64,
    pub redeemed: u64,
    pub capsule: u64,
    pub settled: u64,
    pub crystals: i32,
    pub glory: i32,
    pub coins: i32,
    pub materials: ObservedAdventureMaterials,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedAdventureMember {
    pub scope: AdventureProgressScope,
    pub role: CharacterId,
    pub role_revision: u64,
    /// Original cumulative GetExp, not a level-local experience remainder.
    pub cumulative_experience: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct CompleteAdventureProgressObservation<'a> {
    pub scope: AdventureProgressScope,
    pub account_fields_complete: bool,
    pub service_period_normalized: bool,
    pub account_fields: Option<&'a ObservedAdventureProgressFields>,
    pub roster_complete: bool,
    /// Every same-owner role, not only the selected role or collectible
    /// adventurer list. Explicitly observed empty is distinct from missing.
    pub members: Option<&'a [ObservedAdventureMember]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProjectedAdventureProgress {
    pub level: u8,
    pub experience: u64,
    pub next: u64,
    pub capsule: u64,
    pub points: i32,
    pub point_units: u64,
    pub glory: i32,
    pub coins: i32,
    pub materials: ObservedAdventureMaterials,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdventureProgressError {
    WrongScope,
    UnknownAccountFields,
    UnnormalizedPeriod,
    UnknownRoster,
    DuplicateRole,
    InvalidHeldCrystals,
}

/// Existing level/remainder read arithmetic over the already computed
/// source team balance. No account scope, new EXP, progress update, or
/// admission is derived by this numeric display split.
pub fn project_observed_team_level(mut balance: u64) -> (u8, u64, u64) {
    let mut level = 1usize;
    while level < 40 && balance >= ADVENTURE_REQUIRED[level + 1] {
        level += 1;
        balance -= ADVENTURE_REQUIRED[level];
    }
    if level == 40 {
        (40, 0, 0)
    } else {
        (level as u8, balance, ADVENTURE_REQUIRED[level + 1])
    }
}

/// Source-only arithmetic; never mutates the observation or synthesizes
/// period rollover, XP, member rows, account genesis, or awards.
pub fn project_adventure_progress(
    expected: AdventureProgressScope,
    observation: CompleteAdventureProgressObservation<'_>,
) -> Result<ProjectedAdventureProgress, AdventureProgressError> {
    use AdventureProgressError as E;
    if expected != observation.scope {
        return Err(E::WrongScope);
    }
    if !observation.account_fields_complete {
        return Err(E::UnknownAccountFields);
    }
    let fields = observation.account_fields.ok_or(E::UnknownAccountFields)?;
    if !observation.service_period_normalized {
        return Err(E::UnnormalizedPeriod);
    }
    if !observation.roster_complete {
        return Err(E::UnknownRoster);
    }
    let members = observation.members.ok_or(E::UnknownRoster)?;
    // Original ordinary held points are nonnegative and capped. Do not
    // attempt to reproduce overflow behavior of corrupt legacy values.
    if !(0..=ADVENTURE_POINT_LIMIT).contains(&fields.crystals) {
        return Err(E::InvalidHeldCrystals);
    }
    let mut roles = BTreeSet::new();
    let mut base = fields.retired.saturating_add(fields.extra);
    for member in members {
        if member.scope != expected {
            return Err(E::WrongScope);
        }
        if !roles.insert(member.role) {
            return Err(E::DuplicateRole);
        }
        base = base.saturating_add(member.cumulative_experience);
    }
    let earned = base.saturating_sub(fields.redeemed);
    // The original splits quotient/remainder to avoid overflowing earned*30.
    let balance = earned / 100 * 30 + earned % 100 * 30 / 100;
    let units = balance / ADVENTURE_POINT_INTERVAL;
    let points = ADVENTURE_POINT_LIMIT
        .min(fields.crystals + units.saturating_sub(fields.settled).min(250) as i32);
    let (level, experience, next) = project_observed_team_level(balance);
    Ok(ProjectedAdventureProgress {
        level,
        experience,
        next,
        capsule: fields.capsule.min(ADVENTURE_CAPSULE_CAP),
        points,
        point_units: fields.settled.max(units),
        glory: fields.glory,
        coins: fields.coins,
        materials: fields.materials,
    })
}
