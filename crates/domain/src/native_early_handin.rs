//! Closed source-observed C34 transaction candidate, not a character write.
use crate::{
    content_stage::ContentStage,
    native_3145_reward_placement::{
        RewardPlacementError, RewardPlacementPlan, VacantRewardMetadata, plan_3145_reward_placement,
    },
    native_early_quest_catch_up::{NativeEarlyCatchUpFacts, observe_no_native_early_catch_up},
    native_early_quest_xp::{NativeEarlyQuestXpFacts, observe_native_early_quest_xp},
    native_early_story3145_terminal::{QuestLedger, RoleVersion, plan_hand_in},
    native_initial_career::{InitialSkill, initial_career},
    native_level_progression::{LevelProgressionPlan, NaturalPoints, OriginalLevelXp},
    native_posttutorial_rewards::{
        CompleteRewardBagObservation, FIRST_STORY_QUEST, FIRST_TOWN_QUEST, ObservedRewardBagRow,
        TownRewardScope, TownRewardSnapshot, VerifiedTownHandIn, assess_3145_reward_capacity,
        plan_4873_wallet,
    },
};
use std::num::NonZeroU64;

/// Independent actual same-role return evidence must eventually come from
/// the paid run lifecycle; an offline plan, N31/ACK or dungeon kill report
/// cannot supply this witness. This first slice supports the observed
/// settled and card-claimed ordinary C42 return only.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StoryReturnEvidence {
    pub scope: TownRewardScope,
    pub entered: NonZeroU64,
    pub persisted_clear_entry: NonZeroU64,
    pub persisted_card_entry: NonZeroU64,
    pub original_terminal_clear_observed: bool,
    pub original_settlement_published_observed: bool,
    pub original_return_observed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SavedHandInReady {
    Story3145 {
        evidence: StoryReturnEvidence,
        raw_wisdom_ready: bool,
    },
    Town4873 {
        scope: TownRewardScope,
        raw_dialogue_ready: bool,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EarlyHandInEffects {
    pub scope: TownRewardScope,
    /// None means the real selected role or account effect is unobserved.
    pub quest_drug_active: Option<bool>,
    pub growth_contract_active: Option<bool>,
    pub battle_pass_activity_open: Option<bool>,
}

#[derive(Clone, Copy, Debug)]
pub struct EarlyHandInSkillFacts<'a> {
    pub scope: TownRewardScope,
    pub complete: bool,
    pub skills: &'a [InitialSkill],
    pub sp_spent: u64,
    pub tp_spent: u64,
    pub sp_bonus: u64,
    pub tp_bonus: u64,
    pub profession_absent: bool,
    pub available_points: NaturalPoints,
}

/// Observations for the exact normal C# early path, not a loaded role or
/// identity/permission proof. Missing or mixed state is never fabricated.
#[derive(Clone, Copy, Debug)]
pub struct EarlyHandInObservation<'a> {
    pub scope: TownRewardScope,
    pub complete_quest_ledger: bool,
    pub current_player: bool,
    pub original_character_eligible: bool,
    pub original_hand_in_validated: bool,
    pub ordinary_campaign: bool,
    pub tutorial_finished: bool,
    pub town_phase: bool,
    pub no_active_run: bool,
    pub stage: Option<ContentStage>,
    pub job: u8,
    pub growth: u8,
    pub accepted: &'a [u32],
    pub effective_accepted: &'a [u32],
    pub completed: &'a [u32],
    pub effective_completed: &'a [u32],
    pub progression: OriginalLevelXp,
    pub gold: i32,
    pub fatigue: u16,
    pub remaining: Option<u32>,
    pub ready: SavedHandInReady,
    pub effects: EarlyHandInEffects,
    pub skills: EarlyHandInSkillFacts<'a>,
    pub bag: CompleteRewardBagObservation<'a>,
    pub vacant_metadata: Option<VacantRewardMetadata<'a>>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EarlyHandInError {
    WrongScope,
    UnknownOrUnsupported,
    WrongLedger,
    NotReady,
    MissingStoryReturn,
    UnsupportedEffects,
    UnsupportedSkills,
    UnsupportedProgression,
    Bag(RewardPlacementError),
    Wallet,
}

/// Candidate includes the complete intended bag result for 3145. 4873 is
/// item-free and preserves the independently observed bag unchanged.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EarlyHandInBag {
    Placement(RewardPlacementPlan),
    Preserve(Vec<ObservedRewardBagRow>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EarlyHandInCandidate {
    scope: TownRewardScope,
    quest: u32,
    progression: LevelProgressionPlan,
    gold_before: i32,
    gold_after: i32,
    fatigue_unchanged: u16,
    skills_unchanged: Vec<InitialSkill>,
    accepted_before: Vec<u32>,
    completed_before: Vec<u32>,
    completed_after: Vec<u32>,
    bag: EarlyHandInBag,
}

impl EarlyHandInCandidate {
    pub fn scope(&self) -> TownRewardScope {
        self.scope
    }
    pub fn quest(&self) -> u32 {
        self.quest
    }
    pub fn progression(&self) -> LevelProgressionPlan {
        self.progression
    }
    pub fn gold_before(&self) -> i32 {
        self.gold_before
    }
    pub fn gold_after(&self) -> i32 {
        self.gold_after
    }
    pub fn fatigue_unchanged(&self) -> u16 {
        self.fatigue_unchanged
    }
    pub fn skills_unchanged(&self) -> &[InitialSkill] {
        &self.skills_unchanged
    }
    pub fn accepted_before(&self) -> &[u32] {
        &self.accepted_before
    }
    pub fn completed_before(&self) -> &[u32] {
        &self.completed_before
    }
    // Neither C34 automatically accepts the next main quest.
    pub fn accepted_after(&self) -> &[u32] {
        &[]
    }
    pub fn completed_after(&self) -> &[u32] {
        &self.completed_after
    }
    /// A directive for the later atomic writer, not a mutation or receipt.
    pub fn clear_ready_for(&self) -> u32 {
        self.quest
    }
    pub fn bag(&self) -> &EarlyHandInBag {
        &self.bag
    }
}

/// Compose the verified original calculations into one all-or-nothing pure
/// candidate. Narrow exact actual-oracle XP boundaries are deliberately
/// kept until real same-role run/exit, skill and quest storage are wired.
/// This is neither a C34 request parser nor an authorization/commit interface.
pub fn plan_early_handin(
    observation: EarlyHandInObservation<'_>,
    expected: TownRewardScope,
    quest: u32,
) -> Result<EarlyHandInCandidate, EarlyHandInError> {
    use EarlyHandInError as E;
    let o = observation;
    if o.scope != expected
        || o.effects.scope != expected
        || o.skills.scope != expected
        || o.bag.scope != expected
        || o.vacant_metadata
            .is_some_and(|metadata| metadata.scope != expected)
    {
        return Err(E::WrongScope);
    }
    if !o.complete_quest_ledger
        || !o.current_player
        || !o.original_character_eligible
        || !o.original_hand_in_validated
        || !o.ordinary_campaign
        || !o.tutorial_finished
        || !o.town_phase
        || !o.no_active_run
        || o.stage != Some(ContentStage::Level100)
        || (o.job, o.growth) != (9, 0)
        || (o.bag.job, o.bag.growth) != (o.job, o.growth)
        || o.gold < 0
        || o.fatigue != 155
    {
        return Err(E::UnknownOrUnsupported);
    }
    if o.accepted != o.effective_accepted
        || o.completed != o.effective_completed
        || o.accepted != [quest]
    {
        return Err(E::WrongLedger);
    }
    let (completed_after, known_before, known_after): (&[u16], (u8, u64), (u8, u64)) = match quest {
        FIRST_STORY_QUEST if o.completed.is_empty() => (&[3145], (5, 7972), (6, 9640)),
        FIRST_TOWN_QUEST if o.completed == [FIRST_STORY_QUEST] => {
            (&[3145, 4873], (6, 9640), (6, 10258))
        }
        _ => return Err(E::WrongLedger),
    };
    if o.remaining != Some(0) {
        return Err(E::NotReady);
    }

    match (quest, o.ready) {
        (
            FIRST_STORY_QUEST,
            SavedHandInReady::Story3145 {
                evidence,
                raw_wisdom_ready,
            },
        ) => {
            if evidence.scope != expected {
                return Err(E::WrongScope);
            }
            if !raw_wisdom_ready {
                return Err(E::NotReady);
            }
            if evidence.entered != evidence.persisted_clear_entry
                || evidence.entered != evidence.persisted_card_entry
                || !evidence.original_terminal_clear_observed
                || !evidence.original_settlement_published_observed
                || !evidence.original_return_observed
            {
                return Err(E::MissingStoryReturn);
            }
            let role = RoleVersion {
                owner: expected.owner,
                character: expected.character,
                revision: expected.role_revision,
            };
            plan_hand_in(
                QuestLedger {
                    role,
                    current_player_confirmed: o.current_player,
                    original_character_eligible: o.original_character_eligible,
                    accepted: o.accepted,
                    completed: o.completed,
                    ready: raw_wisdom_ready,
                    remaining: 0,
                },
                role,
                o.original_hand_in_validated,
            )
            .map_err(|_| E::NotReady)?;
        }
        (
            FIRST_TOWN_QUEST,
            SavedHandInReady::Town4873 {
                scope,
                raw_dialogue_ready,
            },
        ) => {
            if scope != expected {
                return Err(E::WrongScope);
            }
            if !raw_dialogue_ready {
                return Err(E::NotReady);
            }
        }
        _ => return Err(E::NotReady),
    }
    // The original hand-in calls CommitWithPassFact(type13,count1).
    // Active or unknown account activity requires a different atomic scope.
    if o.effects.quest_drug_active != Some(false)
        || o.effects.growth_contract_active != Some(false)
        || o.effects.battle_pass_activity_open != Some(false)
    {
        return Err(E::UnsupportedEffects);
    }
    let skills = o.skills;
    if !skills.complete
        || !skills.profession_absent
        || (
            skills.sp_spent,
            skills.tp_spent,
            skills.sp_bonus,
            skills.tp_bonus,
        ) != (0, 0, 0, 0)
        || skills.available_points != o.progression.natural_points()
    {
        return Err(E::UnsupportedSkills);
    }
    let mut observed_skills = skills.skills.to_vec();
    observed_skills.sort_unstable_by_key(|row| row.id);
    let career = initial_career(o.job, o.growth).map_err(|_| E::UnsupportedSkills)?;
    let mut original_skills = career.skills().to_vec();
    original_skills.sort_unstable_by_key(|row| row.id);
    if observed_skills != original_skills {
        return Err(E::UnsupportedSkills);
    }
    if (o.progression.level(), o.progression.total_exp()) != known_before {
        return Err(E::UnsupportedProgression);
    }
    let xp = observe_native_early_quest_xp(
        quest as u16,
        NativeEarlyQuestXpFacts {
            job: Some(o.job),
            raw_grow: Some(o.growth),
            progression: Some(o.progression),
            quest_drug_active: o.effects.quest_drug_active,
            growth_contract_active: o.effects.growth_contract_active,
        },
    )
    .map_err(|_| E::UnsupportedProgression)?;
    let progression = o
        .progression
        .plan_verified_amount(u64::from(xp.after_known_modifiers_exp));
    if progression.unhandled_at_cap != 0
        || progression.unapplied_saturation != 0
        || (progression.after.level(), progression.after.total_exp()) != known_after
    {
        return Err(E::UnsupportedProgression);
    }
    observe_no_native_early_catch_up(
        quest as u16,
        NativeEarlyCatchUpFacts {
            job: Some(o.job),
            raw_grow: Some(o.growth),
            ordinary_campaign: Some(o.ordinary_campaign),
            progression_after_base: Some(progression.after),
            accepted: Some(&[]),
            completed: Some(completed_after),
        },
    )
    .map_err(|_| E::UnsupportedProgression)?;

    let (gold_after, bag) = if quest == FIRST_STORY_QUEST {
        let meta = o
            .vacant_metadata
            .ok_or(E::Bag(RewardPlacementError::UnknownBagOrMetadata))?;
        let plan = plan_3145_reward_placement(o.bag, meta, expected).map_err(E::Bag)?;
        // Source Gold=-1 (no gold). Card payout was a separate transaction.
        (o.gold, EarlyHandInBag::Placement(plan))
    } else {
        let wallet = plan_4873_wallet(
            TownRewardSnapshot {
                scope: expected,
                current_player: o.current_player,
                in_town: o.town_phase,
                tutorial_finished: o.tutorial_finished,
                level: o.progression.level(),
                job: o.job,
                growth: o.growth,
                accepted: o.accepted,
                completed: o.completed,
                saved_meeting_ready: true,
                current_gold: Some(o.gold),
            },
            VerifiedTownHandIn {
                scope: expected,
                quest,
                original_hand_in_validated: o.original_hand_in_validated,
            },
        )
        .ok_or(E::Wallet)?;
        // Reuse original closed bag observation validation; item-free C34
        // deliberately does NOT require any available reward capacity.
        assess_3145_reward_capacity(o.bag)
            .ok_or(E::Bag(RewardPlacementError::UnknownBagOrMetadata))?;
        (
            wallet.gold_after,
            EarlyHandInBag::Preserve(o.bag.rows.to_vec()),
        )
    };
    Ok(EarlyHandInCandidate {
        scope: expected,
        quest,
        progression,
        gold_before: o.gold,
        gold_after,
        fatigue_unchanged: o.fatigue,
        skills_unchanged: observed_skills,
        accepted_before: o.accepted.to_vec(),
        completed_before: o.completed.to_vec(),
        completed_after: completed_after.iter().copied().map(u32::from).collect(),
        bag,
    })
}
