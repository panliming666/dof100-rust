//! Exact early original CN100 quest experience observations, not awards.
//! No acceptance, completion, inventory, account or progression mutation.
use crate::native_level_progression::{MAX_LEVEL, OriginalLevelXp};

/// Source facts from the original quest catalog and reward table. A definition
/// is not a quest offer; actual eligibility and current state remain separate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeEarlyQuestXpDefinition {
    pub quest_id: u16,
    pub minimum_level: u8,
    pub catalog_maximum_level: u16,
    pub required_previous: &'static [u16],
    pub reward_level: u8,
    pub raw_exp: u32,
    pub raw_diff: i32,
    pub epic: bool,
    pub ignore_reward_level: bool,
}

pub const fn native_early_quest_xp_definition(
    quest_id: u16,
) -> Option<NativeEarlyQuestXpDefinition> {
    let (required_previous, raw_exp, raw_diff): (&[u16], u32, i32) = match quest_id {
        3145 => (&[], 278, 1780),
        4873 => (&[3145], 103, 30),
        _ => return None,
    };
    Some(NativeEarlyQuestXpDefinition {
        quest_id,
        minimum_level: 1,
        catalog_maximum_level: 10_000,
        required_previous,
        reward_level: 1,
        raw_exp,
        raw_diff,
        epic: true,
        ignore_reward_level: false,
    })
}

/// Independent observations from the actual role/account owner. An unknown
/// expiry/role/level is not equivalent to an inactive modifier or fresh role.
/// Active means actually verified at the same server clock sample. This
/// descriptive input does not authenticate a role or grant a quest reward.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeEarlyQuestXpFacts {
    pub job: Option<u8>,
    pub raw_grow: Option<u8>,
    pub progression: Option<OriginalLevelXp>,
    pub quest_drug_active: Option<bool>,
    pub growth_contract_active: Option<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeEarlyQuestXpError {
    UnknownQuest,
    UnknownObservation,
    UnsupportedCareer,
}

/// The original role award path handles an additional main-story catch-up
/// using the full planned quest ledger. Without that ledger no final role EXP
/// can be inferred. Already at original level100, the character EXP path is
/// closed; account progression is a different authority and is not projected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeEarlyQuestXpBoundary {
    CharacterCatchUpUnresolved,
    OriginalCharacterAtCap,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeEarlyQuestXpObservation {
    pub definition: NativeEarlyQuestXpDefinition,
    pub current: OriginalLevelXp,
    /// Exact source QuestRewards.Resolve amount before drug/contract or catch-up.
    pub pre_modifier_exp: u32,
    pub quest_drug_increase: u32,
    pub growth_contract_increase: u32,
    /// Amount after only the observed drug/contract rules, not final role EXP.
    pub after_known_modifiers_exp: u32,
    pub boundary: NativeEarlyQuestXpBoundary,
}

/// Descriptive calculation for the exact source-backed, unawakened job9
/// context. No input amount, raw gain, eligibility or completion claim. This
/// deliberately does not call the progression policy or mutate cumulative EXP:
/// actual catch-up, quest/assets settlement and stage policy belong to one
/// later authoritative role transaction.
pub fn observe_native_early_quest_xp(
    quest_id: u16,
    facts: NativeEarlyQuestXpFacts,
) -> Result<NativeEarlyQuestXpObservation, NativeEarlyQuestXpError> {
    use NativeEarlyQuestXpError as E;
    let definition = native_early_quest_xp_definition(quest_id).ok_or(E::UnknownQuest)?;
    let (Some(job), Some(grow), Some(current), Some(drug_active), Some(contract_active)) = (
        facts.job,
        facts.raw_grow,
        facts.progression,
        facts.quest_drug_active,
        facts.growth_contract_active,
    ) else {
        return Err(E::UnknownObservation);
    };
    if (job, grow) != (9, 0) {
        return Err(E::UnsupportedCareer);
    }
    // These exact source entries have Ign=0, Epic=1, Lv=1, no
    // percentage-clear override. Diff is preserved but not applied.
    let level = current.level();
    let multiplier = if level < MAX_LEVEL { 6 } else { 1 };
    let pre_modifier_exp = definition.raw_exp * multiplier;
    // Original QuestDrugExp: active at <=94, independent 10% of source basis.
    // Original GrowthContractExp: active before Lv100, independent 20% of the
    // same basis, NOT 20% compounded with the drug. Fixed small source values.
    let quest_drug_increase = if drug_active && level <= 94 {
        pre_modifier_exp * 110 / 100 - pre_modifier_exp
    } else {
        0
    };
    let growth_contract_increase = if contract_active && level < MAX_LEVEL {
        pre_modifier_exp * 20 / 100
    } else {
        0
    };
    let boundary = if level == MAX_LEVEL {
        NativeEarlyQuestXpBoundary::OriginalCharacterAtCap
    } else {
        NativeEarlyQuestXpBoundary::CharacterCatchUpUnresolved
    };
    Ok(NativeEarlyQuestXpObservation {
        definition,
        current,
        pre_modifier_exp,
        quest_drug_increase,
        growth_contract_increase,
        after_known_modifiers_exp: pre_modifier_exp
            + quest_drug_increase
            + growth_contract_increase,
        boundary,
    })
}
