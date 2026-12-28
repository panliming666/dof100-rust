//! Read-only original Sky Castle route distinction and entry reasons.
//!
//! Frozen C# GameServer.SkyCastle.cs (68d38fbd5e2a26e6cbef6a500325a27299ddac1f).
//! The original caller restricts this helper to ordinary dungeons 10 and 11.
//! This component accepts already established facts only; it does not resolve
//! a session, unlock a quest, debit fatigue or create a run.

/// Original route family. The two maps have the same displayed tower name
/// but not the same authorization conditions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SkyCastleKind {
    NormalPass,
    StoryQuest,
}

/// The original west coast gate is shared by these two distinct routes.
pub const GATE_TOWN: u32 = 40;
pub const GATE_AREA: u8 = 7;
pub const MIN_LEVEL: u16 = 17;
pub const MAX_DIFFICULTY: u8 = 1;

pub const AREA_COMPLETION: u32 = 3161;
pub const NORMAL_PASS_COMPLETION: u32 = 3167;
pub const STORY_QUESTS: [u32; 2] = [3163, 3164];

/// No neighboring dungeon is inferred from its name or numerical identifier.
pub fn kind(dungeon: u32) -> Option<SkyCastleKind> {
    match dungeon {
        10 => Some(SkyCastleKind::NormalPass),
        11 => Some(SkyCastleKind::StoryQuest),
        _ => None,
    }
}

/// Source observations must be provided by an independent trusted caller.
/// Active quests and requirements-met are separate sets: one alone is not
/// proof of a valid current story objective.
pub struct SkyCastleFacts<'a> {
    pub current_owner: bool,
    pub town: u32,
    pub area: u8,
    pub level: u16,
    pub difficulty: u8,
    pub effective_completed: &'a [u32],
    pub effective_active: &'a [u32],
    pub requirements_met: &'a [u32],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SkyCastleDenial {
    UnsupportedRoute,
    Character,
    Gate,
    Level,
    Difficulty,
    AreaQuest,
    Pass,
    ActiveQuest,
}

/// Preserve the exact source reason precedence for the supported two maps.
///
/// This models only the source helper, not admission itself. A successful
/// observation does not establish current ownership, entitlement, a valid
/// entry command, an available ticket or an actual dungeon run.
pub fn readiness(dungeon: u32, facts: &SkyCastleFacts<'_>) -> Result<(), SkyCastleDenial> {
    let route = kind(dungeon).ok_or(SkyCastleDenial::UnsupportedRoute)?;
    if !facts.current_owner {
        return Err(SkyCastleDenial::Character);
    }
    if facts.town != GATE_TOWN || facts.area != GATE_AREA {
        return Err(SkyCastleDenial::Gate);
    }
    if facts.level < MIN_LEVEL {
        return Err(SkyCastleDenial::Level);
    }
    if facts.difficulty > MAX_DIFFICULTY {
        return Err(SkyCastleDenial::Difficulty);
    }
    if !facts.effective_completed.contains(&AREA_COMPLETION) {
        return Err(SkyCastleDenial::AreaQuest);
    }
    match route {
        SkyCastleKind::NormalPass
            if facts.effective_completed.contains(&NORMAL_PASS_COMPLETION) =>
        {
            Ok(())
        }
        SkyCastleKind::NormalPass => Err(SkyCastleDenial::Pass),
        SkyCastleKind::StoryQuest
            if STORY_QUESTS.iter().any(|id| {
                facts.effective_active.contains(id) && facts.requirements_met.contains(id)
            }) =>
        {
            Ok(())
        }
        SkyCastleKind::StoryQuest => Err(SkyCastleDenial::ActiveQuest),
    }
}
