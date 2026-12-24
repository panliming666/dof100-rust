//! Original CN100 multi-target hunt counters, independent of the synthetic quest journal.
//! A trusted game service must establish eligibility and once-only credit before calling.
//! This module makes no database writes, quest completions, or client acknowledgements.

#[path = "native_hunt_catalog.rs"]
mod catalog;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HuntDungeon {
    Exact(u32),
    Listed(&'static [u32]),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HuntMonster {
    Exact(u32),
    Any,
    Boss,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum HuntKind {
    Enemy = 1,
    PassiveObject = 3,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HuntCreditSource {
    Ordinary,
    CommittedEkernRun,
    SanctuaryAccountTransaction,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HuntTarget {
    pub dungeon: HuntDungeon,
    pub monster: HuntMonster,
    pub kind: HuntKind,
    pub minimum_difficulty: i32,
    pub boss_only: bool,
    pub goal: u16,
}

impl HuntTarget {
    const fn enemy(dungeon: u32, monster: u32, goal: u16) -> Self {
        Self {
            dungeon: HuntDungeon::Exact(dungeon),
            monster: HuntMonster::Exact(monster),
            kind: HuntKind::Enemy,
            minimum_difficulty: -1,
            boss_only: false,
            goal,
        }
    }

    const fn difficulty(mut self, minimum: i32) -> Self {
        self.minimum_difficulty = minimum;
        self
    }

    const fn passive(mut self) -> Self {
        self.kind = HuntKind::PassiveObject;
        self
    }

    const fn require_boss(mut self) -> Self {
        self.boss_only = true;
        self
    }

    const fn district(dungeons: &'static [u32], monster: HuntMonster, goal: u16) -> Self {
        Self {
            dungeon: HuntDungeon::Listed(dungeons),
            monster,
            kind: HuntKind::Enemy,
            minimum_difficulty: -1,
            boss_only: false,
            goal,
        }
    }

    fn matches(self, credit: VerifiedHuntCredit) -> bool {
        let dungeon_matches = match self.dungeon {
            HuntDungeon::Exact(id) => id == credit.dungeon,
            HuntDungeon::Listed(ids) => ids.contains(&credit.dungeon),
        };
        let monster_matches = match self.monster {
            HuntMonster::Exact(id) => id == credit.monster,
            HuntMonster::Any => true,
            HuntMonster::Boss => credit.boss,
        };
        dungeon_matches
            && monster_matches
            && self.kind == credit.kind
            && credit.difficulty >= self.minimum_difficulty
            && (!self.boss_only || credit.boss)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HuntDefinition {
    pub quest: u16,
    pub targets: &'static [HuntTarget],
    pub source: HuntCreditSource,
}

/// Current eligible character/step snapshot, already resolved by the caller.
/// These flags are not obtained from a client request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HuntEligibility {
    pub accepted: bool,
    pub completed: bool,
    pub step_eligible: bool,
    pub character_eligible: bool,
}

/// Facts of an actual validated combat/object event. This value does not prove
/// authority by itself: the caller must verify actor, map, phase and replay
/// against its own trusted state. The native event transaction is not implemented.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VerifiedHuntCredit {
    pub dungeon: u32,
    pub monster: u32,
    pub kind: HuntKind,
    pub difficulty: i32,
    pub boss: bool,
    pub unconsumed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeHuntError {
    UnknownQuest,
    InvalidShape,
    InvalidGoal,
    InvalidCounter,
    DeferredCreditSource,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HuntProjection {
    /// Original business remaining count; zero means objectives are ready,
    /// not that the quest has been completed or rewards granted.
    pub total_remaining: u32,
    /// Native N561/C33 remaining field. The 9-bit values stay independent.
    pub packed_remaining: u32,
}

/// The precisely identified 31 metadata quests and one Ekern daily.
pub fn definitions() -> &'static [HuntDefinition] {
    catalog::DEFINITIONS
}

pub fn definition(quest: u16) -> Option<&'static HuntDefinition> {
    definitions().iter().find(|entry| entry.quest == quest)
}

/// Pure projection of a two- or three-target hunt. Already saved over-goal
/// counters remain valid: clamp the projected remaining amount, not the save.
pub fn project_remaining(goals: &[u16], counts: &[i32]) -> Result<HuntProjection, NativeHuntError> {
    if !(2..=3).contains(&goals.len()) || goals.len() != counts.len() {
        return Err(NativeHuntError::InvalidShape);
    }
    let mut total = 0;
    let mut packed = 0;
    for (index, (&goal, &count)) in goals.iter().zip(counts).enumerate() {
        if !(1..=511).contains(&goal) {
            return Err(NativeHuntError::InvalidGoal);
        }
        if count < 0 {
            return Err(NativeHuntError::InvalidCounter);
        }
        let remaining = (i32::from(goal) - count).max(0) as u32;
        total += remaining;
        packed |= remaining << (9 * index);
    }
    Ok(HuntProjection {
        total_remaining: total,
        packed_remaining: packed,
    })
}

pub fn project_quest(quest: u16, counts: &[i32]) -> Result<HuntProjection, NativeHuntError> {
    let entry = definition(quest).ok_or(NativeHuntError::UnknownQuest)?;
    let goals: Vec<_> = entry.targets.iter().map(|target| target.goal).collect();
    project_remaining(&goals, counts)
}

/// Common native six-byte quest/remaining record used by N561 and C33.
/// This is not a complete frame or a successful-response decision.
pub fn projection_record(quest: u16, counts: &[i32]) -> Result<[u8; 6], NativeHuntError> {
    let remaining = project_quest(quest, counts)?.packed_remaining;
    let quest_bytes = quest.to_le_bytes();
    let count_bytes = remaining.to_le_bytes();
    Ok([
        quest_bytes[0],
        quest_bytes[1],
        count_bytes[0],
        count_bytes[1],
        count_bytes[2],
        count_bytes[3],
    ])
}

/// Plan one verified event for a single native eligible quest. None preserves
/// the original counts. A boss may legitimately advance both the ordinary
/// and boss-only district objectives. Counts are capped on new credit only.
/// The caller must atomically consume the event with *all* affected quests;
/// the returned vector is not a persistence receipt or quest completion.
pub fn plan_credit(
    quest: u16,
    counts: &[i32],
    eligibility: HuntEligibility,
    credit: VerifiedHuntCredit,
) -> Result<Option<Vec<i32>>, NativeHuntError> {
    let entry = definition(quest).ok_or(NativeHuntError::UnknownQuest)?;
    project_quest(quest, counts)?;
    if entry.source != HuntCreditSource::Ordinary {
        return Err(NativeHuntError::DeferredCreditSource);
    }
    if !eligibility.accepted
        || eligibility.completed
        || !eligibility.step_eligible
        || !eligibility.character_eligible
        || !credit.unconsumed
    {
        return Ok(None);
    }
    let mut updated = counts.to_vec();
    let mut changed = false;
    for (target, count) in entry.targets.iter().zip(&mut updated) {
        if *count < i32::from(target.goal) && target.matches(credit) {
            *count += 1;
            changed = true;
        }
    }
    Ok(changed.then_some(updated))
}
