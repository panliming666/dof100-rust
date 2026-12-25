//! Exact prospective EXP observations for the original ordinary 3145/DGN3 route.
//! No event authorization, reward, death, clear, progression, stage or role writes.
use crate::{
    native_early_story3145::{
        Actor, ActorObservation, CurrentRoomObservation, FIXED_DIFFICULTY, ObservationError,
        TARGET_MAP, hostile_membership,
    },
    native_level_progression::{MAX_LEVEL, OriginalLevelXp},
    native_story::StoryEntry,
};

/// Observations of the actual role/entry at the same event revision. The
/// eventual owner must establish these facts independently; this shape is
/// descriptive and cannot authenticate a player or mint a reward.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3RoleXpFacts {
    pub entry: Option<StoryEntry>,
    pub job: Option<u8>,
    pub raw_grow: Option<u8>,
    pub progression: Option<OriginalLevelXp>,
    pub difficulty: Option<u8>,
    pub opal_active: Option<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3KillXpFacts {
    pub role: NativeDgn3RoleXpFacts,
    /// Independently observed first hostile death of this actual visit.
    pub first_death_observed: Option<bool>,
    pub settlement_started: Option<bool>,
    pub settlement_published: Option<bool>,
    pub growth_contract_active: Option<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3ClearXpFacts {
    pub role: NativeDgn3RoleXpFacts,
    pub settlement_started: Option<bool>,
    pub settlement_published: Option<bool>,
    pub story_end_confirmed: Option<bool>,
    pub adventure_level: Option<u8>,
    pub reward_grade: Option<bool>,
    pub black_diamond: Option<bool>,
    pub summer_clear_elixir: Option<bool>,
    pub assault_potion_active: Option<bool>,
    /// Actual original Joann eligibility, including dungeon-basis condition.
    pub joann_bonus: Option<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3XpError {
    Observation(ObservationError),
    UnknownFacts,
    WrongEntry,
    UnsupportedCareer,
    UnsupportedDifficulty,
    UnsupportedActorLevel,
    UnverifiedDeath,
    UnverifiedClear,
    InvalidAdventureLevel,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3KillXpObservation {
    pub actor: Actor,
    pub progression: OriginalLevelXp,
    pub monster_table_basis: u32,
    pub after_normal_difficulty: u32,
    pub after_level_penalty: u32,
    pub pre_modifier_exp: u32,
    pub after_opal_exp: u32,
    pub growth_contract_increase: u32,
    /// Source amount only. At original cap this is not character EXP.
    pub after_known_modifiers_exp: u32,
    pub original_character_at_cap: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3ClearXpObservation {
    pub progression: OriginalLevelXp,
    pub clear_table_basis: u32,
    pub after_normal_difficulty: u32,
    pub ordinary_clear_basis: u32,
    /// Independent basis supplied to later original account-side processing.
    pub after_opal_basis: u32,
    pub after_adventure_exp: u32,
    pub after_premium_exp: u32,
    /// Prospective character clear amount only, before any actual commit.
    pub after_known_modifiers_exp: u32,
}

fn role_facts(
    current: CurrentRoomObservation,
    facts: NativeDgn3RoleXpFacts,
) -> Result<(OriginalLevelXp, bool), NativeDgn3XpError> {
    use NativeDgn3XpError as E;
    let (Some(entry), Some(job), Some(grow), Some(progression), Some(difficulty), Some(opal)) = (
        facts.entry,
        facts.job,
        facts.raw_grow,
        facts.progression,
        facts.difficulty,
        facts.opal_active,
    ) else {
        return Err(E::UnknownFacts);
    };
    if entry != current.entry {
        return Err(E::WrongEntry);
    }
    if (job, grow) != (9, 0) {
        return Err(E::UnsupportedCareer);
    }
    if difficulty != FIXED_DIFFICULTY {
        return Err(E::UnsupportedDifficulty);
    }
    Ok((progression, opal))
}

fn original_penalty_percent(character_level: u8, monster_level: u8) -> u32 {
    match i16::from(monster_level) - i16::from(character_level) {
        ..=-7 => 5,
        -6 => 20,
        -5 => 50,
        -4 => 75,
        -3..=0 => 100,
        1..=3 => 112,
        4..=5 => 100,
        6 => 75,
        7 => 70,
        8 => 60,
        9 => 50,
        _ => 5,
    }
}

/// Preserve the actual C# staged truncation, before the original C39 x2
/// multiplier. Only the exact two corrected DGN3 actor levels are supported;
/// the fixed small source numbers admit exact integer-percent arithmetic
/// (no generic floating-point or old-version EXP formula).
pub fn observe_native_dgn3_kill_xp(
    current: CurrentRoomObservation,
    observed: ActorObservation,
    facts: NativeDgn3KillXpFacts,
) -> Result<NativeDgn3KillXpObservation, NativeDgn3XpError> {
    use NativeDgn3XpError as E;
    let actor = hostile_membership(current, observed).map_err(E::Observation)?;
    let (progression, opal) = role_facts(current, facts.role)?;
    let (Some(first), Some(started), Some(published), Some(contract)) = (
        facts.first_death_observed,
        facts.settlement_started,
        facts.settlement_published,
        facts.growth_contract_active,
    ) else {
        return Err(E::UnknownFacts);
    };
    if !first || started || published {
        return Err(E::UnverifiedDeath);
    }
    let monster_table_basis = match actor.level {
        3 => 72,
        5 => 95,
        _ => return Err(E::UnsupportedActorLevel),
    };
    let after_normal_difficulty = monster_table_basis * 13 / 10;
    let after_level_penalty =
        after_normal_difficulty * original_penalty_percent(progression.level(), actor.level) / 100;
    let pre_modifier_exp = after_level_penalty * 2;
    // Original Opal is applied before GrowthContractExp in the C39 path.
    let after_opal_exp = if opal {
        pre_modifier_exp * 2
    } else {
        pre_modifier_exp
    };
    let original_character_at_cap = progression.level() == MAX_LEVEL;
    let growth_contract_increase = if contract && !original_character_at_cap {
        after_opal_exp * 20 / 100
    } else {
        0
    };
    Ok(NativeDgn3KillXpObservation {
        actor,
        progression,
        monster_table_basis,
        after_normal_difficulty,
        after_level_penalty,
        pre_modifier_exp,
        after_opal_exp,
        growth_contract_increase,
        after_known_modifiers_exp: after_opal_exp + growth_contract_increase,
        original_character_at_cap,
    })
}

/// Ordinary final DGN3 clear candidate; never issues per-room clear EXP.
/// Target boss membership is only a source validation, while independently
/// observed settlement facts are still mandatory. No receipt is minted.
pub fn observe_native_dgn3_clear_xp(
    current: CurrentRoomObservation,
    observed_boss: ActorObservation,
    facts: NativeDgn3ClearXpFacts,
) -> Result<NativeDgn3ClearXpObservation, NativeDgn3XpError> {
    use NativeDgn3XpError as E;
    let actor = hostile_membership(current, observed_boss).map_err(E::Observation)?;
    let (progression, opal) = role_facts(current, facts.role)?;
    let (
        Some(started),
        Some(published),
        Some(confirmed),
        Some(adventure_level),
        Some(reward_grade),
        Some(black_diamond),
        Some(elixir),
        Some(assault),
        Some(joann),
    ) = (
        facts.settlement_started,
        facts.settlement_published,
        facts.story_end_confirmed,
        facts.adventure_level,
        facts.reward_grade,
        facts.black_diamond,
        facts.summer_clear_elixir,
        facts.assault_potion_active,
        facts.joann_bonus,
    )
    else {
        return Err(E::UnknownFacts);
    };
    if current.map != TARGET_MAP || !actor.boss || !started || published || !confirmed {
        return Err(E::UnverifiedClear);
    }
    if !(1..=40).contains(&adventure_level) {
        return Err(E::InvalidAdventureLevel);
    }
    // Exact original DungeonBasisLevel[3] = Lv5. ClearExpByLevel[4] = 293.
    // No per-monster penalty; the ordinary source path then triples the result.
    let clear_table_basis = 293;
    let after_normal_difficulty = clear_table_basis * 13 / 10;
    let ordinary_clear_basis = after_normal_difficulty * 3;
    let after_opal_basis = if opal {
        ordinary_clear_basis * 2
    } else {
        ordinary_clear_basis
    };
    let adventure_rate = if adventure_level == 1 { 100 } else { 110 };
    let after_adventure_exp = if progression.level() == MAX_LEVEL {
        0
    } else {
        after_opal_basis * adventure_rate / 100
    };
    let premium_rate =
        100 + (if reward_grade { 20 } else { 0 }) + (if black_diamond { 5 } else { 0 });
    let after_premium_exp = after_adventure_exp * premium_rate / 100;
    let after_elixir = if elixir {
        after_premium_exp * 3
    } else {
        after_premium_exp
    };
    let after_assault = if assault {
        after_elixir * 3 / 2
    } else {
        after_elixir
    };
    let after_known_modifiers_exp = if joann {
        after_assault * 2
    } else {
        after_assault
    };
    Ok(NativeDgn3ClearXpObservation {
        progression,
        clear_table_basis,
        after_normal_difficulty,
        ordinary_clear_basis,
        after_opal_basis,
        after_adventure_exp,
        after_premium_exp,
        after_known_modifiers_exp,
    })
}
