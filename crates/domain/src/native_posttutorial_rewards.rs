//! Source-backed fixed reward layout for the original post-tutorial job9 path.
//!
//! No live role, reward grant, XP policy, item placement or storage transition.
//! The catalog reflects current CN100, not a historical stage assignment.

use crate::{AccountId, CharacterId, NativeRealmKey};
use std::num::NonZeroU64;

pub const FIRST_STORY_QUEST: u32 = 3145;
pub const FIRST_TOWN_QUEST: u32 = 4873;
pub const TOWN_QUEST_BASE_GOLD: u32 = 101;

/// Exactly the source reward catalog category, NOT a final bag tab or slot.
/// Original PlaceInBag can choose a narrower range or use item overrides.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RewardCatalogCategory {
    Equipment,
    Category4,
}

impl RewardCatalogCategory {
    pub const fn raw_id(self) -> u8 {
        match self {
            Self::Equipment => 1,
            Self::Category4 => 4,
        }
    }

    /// Original QuestRewards.CategoryRange only.
    pub const fn catalog_range(self) -> (u16, u16) {
        match self {
            Self::Equipment => (9, 64),
            Self::Category4 => (177, 232),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RewardAmount {
    pub item: u32,
    pub quantity: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixedReward {
    pub amount: RewardAmount,
    /// Raw fixed-reward tuple job and growth filters (-1 is the source wildcard).
    pub raw_job: i16,
    pub raw_growth: i16,
    pub category: RewardCatalogCategory,
}

const fn fixed(item: u32, raw_job: i16, category: RewardCatalogCategory) -> FixedReward {
    FixedReward {
        amount: RewardAmount { item, quantity: 1 },
        raw_job,
        raw_growth: -1,
        category,
    }
}

static JOB9_3145: [FixedReward; 7] = [
    fixed(10165055, -1, RewardCatalogCategory::Category4),
    fixed(101010438, 9, RewardCatalogCategory::Equipment),
    fixed(400080187, 9, RewardCatalogCategory::Equipment),
    fixed(400130184, 9, RewardCatalogCategory::Equipment),
    fixed(400180184, 9, RewardCatalogCategory::Equipment),
    fixed(400230182, 9, RewardCatalogCategory::Equipment),
    fixed(400280189, 9, RewardCatalogCategory::Equipment),
];

/// Source gold field and its original interpretation for these two quests.
/// Do not read a raw zero as a zero reward: Ign=0 selects the quest level.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BaseGold {
    SourceMinusOne,
    SourceZeroTable { quest_level_index: u8, amount: u32 },
}

impl BaseGold {
    pub const fn raw_field(self) -> i32 {
        match self {
            Self::SourceMinusOne => -1,
            Self::SourceZeroTable { .. } => 0,
        }
    }

    pub const fn amount(self) -> u32 {
        match self {
            Self::SourceMinusOne => 0,
            Self::SourceZeroTable { amount, .. } => amount,
        }
    }
}

/// Catalog result only. The items remain ordered just as the original
/// fixed reward resolver filters the source list. No proposed final slot,
/// instance ID, stack, attribute, lock, EXP grant, or actual quest completion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RewardLayout {
    pub quest: u32,
    pub raw_quest_level: u8,
    pub source_ign: u8,
    pub raw_fixed_count: u16,
    pub fixed: &'static [FixedReward],
    pub selectable_count: u16,
    pub base_gold: BaseGold,
}

pub fn job9_reward_layout(quest: u32, job: u8, growth: u8) -> Option<RewardLayout> {
    // Although source rows have wildcards, only this current original career
    // is checked here. Do not infer an award for other careers or quests.
    if (job, growth) != (9, 0) {
        return None;
    }
    match quest {
        FIRST_STORY_QUEST => Some(RewardLayout {
            quest,
            raw_quest_level: 1,
            source_ign: 0,
            raw_fixed_count: 379,
            fixed: &JOB9_3145,
            selectable_count: 0,
            base_gold: BaseGold::SourceMinusOne,
        }),
        FIRST_TOWN_QUEST => Some(RewardLayout {
            quest,
            raw_quest_level: 1,
            source_ign: 0,
            raw_fixed_count: 0,
            fixed: &[],
            selectable_count: 0,
            base_gold: BaseGold::SourceZeroTable {
                quest_level_index: 1,
                amount: TOWN_QUEST_BASE_GOLD,
            },
        }),
        _ => None,
    }
}

/// Compare an independently source-resolved fixed list to the verified
/// layout without accepting extra, missing, reordered, conflicting, or
/// unknown items. This is a shape check, not proof of eligibility or capacity.
pub fn validate_job9_reward_layout(
    quest: u32,
    job: u8,
    growth: u8,
    resolved: &[RewardAmount],
) -> Option<RewardLayout> {
    let layout = job9_reward_layout(quest, job, growth)?;
    if layout.fixed.len() != resolved.len()
        || !layout
            .fixed
            .iter()
            .map(|row| row.amount)
            .eq(resolved.iter().copied())
    {
        return None;
    }
    Some(layout)
}

/// Same immutable server-selected role/version scope for the descriptor
/// and independently established original hand-in observation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TownRewardScope {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub character: CharacterId,
    pub role_revision: u64,
    pub selection_generation: NonZeroU64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TownRewardSnapshot<'a> {
    pub scope: TownRewardScope,
    pub current_player: bool,
    pub in_town: bool,
    pub tutorial_finished: bool,
    pub level: u8,
    pub job: u8,
    pub growth: u8,
    pub accepted: &'a [u32],
    pub completed: &'a [u32],
    /// Persisted meeting readiness, not merely a C33 acknowledgement.
    pub saved_meeting_ready: bool,
    /// None means live character wallet is not proved. Never infer birth gold.
    pub current_gold: Option<i32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VerifiedTownHandIn {
    pub scope: TownRewardScope,
    pub quest: u32,
    /// Real original character, prerequisite, step, meeting and hand-in
    /// checks must already be established independently by the server.
    /// No field is an authorization derived from a client request.
    pub original_hand_in_validated: bool,
}

/// Checked absolute wallet arithmetic for the item-free 4873 reward only.
/// This has no mutation, transaction, success receipt or task completion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TownWalletCandidate {
    pub scope: TownRewardScope,
    pub quest: u32,
    pub expected_gold: i32,
    pub gold_after: i32,
}

pub fn plan_4873_wallet(
    snapshot: TownRewardSnapshot<'_>,
    proof: VerifiedTownHandIn,
) -> Option<TownWalletCandidate> {
    if proof.scope != snapshot.scope
        || proof.quest != FIRST_TOWN_QUEST
        || !proof.original_hand_in_validated
        || !snapshot.current_player
        || !snapshot.in_town
        || !snapshot.tutorial_finished
        || !(2..=100).contains(&snapshot.level)
        || snapshot.accepted.contains(&FIRST_STORY_QUEST)
        || !snapshot.completed.contains(&FIRST_STORY_QUEST)
        || snapshot
            .accepted
            .iter()
            .filter(|&&id| id == FIRST_TOWN_QUEST)
            .count()
            != 1
        || snapshot.completed.contains(&FIRST_TOWN_QUEST)
        || !snapshot.saved_meeting_ready
    {
        return None;
    }
    let layout = validate_job9_reward_layout(FIRST_TOWN_QUEST, snapshot.job, snapshot.growth, &[])?;
    let expected_gold = snapshot.current_gold.filter(|&gold| gold >= 0)?;
    let gold_after = expected_gold.checked_add(i32::try_from(layout.base_gold.amount()).ok()?)?;
    Some(TownWalletCandidate {
        scope: snapshot.scope,
        quest: FIRST_TOWN_QUEST,
        expected_gold,
        gold_after,
    })
}

/// Trusted complete main-bag occupancy and lock observations, not client
/// positions. The expansion stage must be present (0..3). Missing original
/// bag/lock state must not be replaced by an empty collection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EquipmentHeadroomObservation<'a> {
    pub job: u8,
    pub growth: u8,
    pub expansion_stage: Option<u8>,
    pub complete_main_bag: bool,
    pub complete_bag_locks: bool,
    pub occupied_slots: &'a [u16],
    pub locked_slots: &'a [u16],
}

/// Necessary equipment-space condition only. The seventh source reward is
/// not established by this check, even when all six gear items could fit.
/// No slot, instance ID, item attributes or reward eligibility is allocated.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EquipmentHeadroom {
    pub equipment_first: u16,
    pub equipment_last: u16,
    pub unlocked_empty: u16,
    pub required_six: u16,
}

impl EquipmentHeadroom {
    pub const fn fits_six_equipment(self) -> bool {
        self.unlocked_empty >= self.required_six
    }
}

/// The six cat1 fixed rewards are independent equipment copies in the
/// original TryAddQuestItems -> PlaceInBag(gear: true) path. Their actual
/// candidate tab is 9..40 + eight additional positions per expansion stage.
/// This counts space only. The authoritative full reward plan still has to
/// validate all seven items, write-receipt metadata, quest, wallet, XP, and
/// current versions atomically before any success is published.
pub fn assess_3145_equipment_headroom(
    observation: EquipmentHeadroomObservation<'_>,
) -> Option<EquipmentHeadroom> {
    use std::collections::BTreeSet;

    if !observation.complete_main_bag || !observation.complete_bag_locks {
        return None;
    }
    let stage = observation.expansion_stage.filter(|&v| v <= 3)?;
    let layout = job9_reward_layout(FIRST_STORY_QUEST, observation.job, observation.growth)?;
    let required_six = layout
        .fixed
        .iter()
        .filter(|row| row.category == RewardCatalogCategory::Equipment)
        .try_fold(0u16, |total, row| {
            total.checked_add(u16::try_from(row.amount.quantity).ok()?)
        })?;
    if required_six != 6 {
        return None;
    }

    // The same position may be occupied and locked. Count their union once.
    // Duplicates within either authority observation indicate corrupt/incomplete
    // input, not two usable positions.
    let occupied: BTreeSet<u16> = observation.occupied_slots.iter().copied().collect();
    let locks: BTreeSet<u16> = observation.locked_slots.iter().copied().collect();
    if occupied.len() != observation.occupied_slots.len()
        || locks.len() != observation.locked_slots.len()
    {
        return None;
    }
    let equipment_first = 9u16;
    let equipment_last = 40u16 + 8u16 * u16::from(stage);
    let unlocked_empty = (equipment_first..=equipment_last)
        .filter(|slot| !occupied.contains(slot) && !locks.contains(slot))
        .count();
    Some(EquipmentHeadroom {
        equipment_first,
        equipment_last,
        unlocked_empty: u16::try_from(unlocked_empty).ok()?,
        required_six,
    })
}

/// Verified original metadata for the six job9 3145 equipment rewards.
/// This reuses only the existing original equipment-slot identity. It is
/// not a starter-equipment profile, an equipment instance or a wear action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixedRewardEquipmentMetadata {
    pub template: u32,
    pub worn_slot: crate::native_starter_equipment::StarterWearSlot,
    pub rarity: u8,
    pub required_level: u8,
    pub sell_price: u16,
    pub repair_price: u16,
    pub repair_grade: u8,
    pub max_durability: u16,
}

impl FixedRewardEquipmentMetadata {
    /// Original WriteReceivedItems initializes durability to the real maximum
    /// only when creating a NEW carried item. This value is not a repair or
    /// current-equipment observation and must not overwrite an existing item.
    pub const fn new_item_durability(self) -> u16 {
        self.max_durability
    }
}

use crate::native_starter_equipment::StarterWearSlot as WearSlot;

const fn reward_equipment(
    template: u32,
    worn_slot: WearSlot,
    sell_price: u16,
    repair_price: u16,
    max_durability: u16,
) -> FixedRewardEquipmentMetadata {
    FixedRewardEquipmentMetadata {
        template,
        worn_slot,
        rarity: 1,
        required_level: 5,
        sell_price,
        repair_price,
        repair_grade: 5,
        max_durability,
    }
}

/// Source reward order, not the order of worn slots or eventual bag allocation.
/// Each original template occurs exactly once.
static JOB9_3145_EQUIPMENT: [FixedRewardEquipmentMetadata; 6] = [
    reward_equipment(101010438, WearSlot::Weapon, 720, 4000, 45),
    reward_equipment(400080187, WearSlot::Coat, 648, 3600, 40),
    reward_equipment(400130184, WearSlot::Pants, 576, 3200, 34),
    reward_equipment(400180184, WearSlot::Shoulder, 504, 2800, 32),
    reward_equipment(400230182, WearSlot::Waist, 432, 2400, 26),
    reward_equipment(400280189, WearSlot::Shoes, 432, 2400, 26),
];

/// Current CN100 original fixed reward metadata, only for the supported career.
/// Unknown template, the seventh non-equipment-catalog reward, and other
/// careers deliberately have no value. This does not initialize attributes,
/// grant the reward, assign a real bag slot or perform a wear operation.
pub fn job9_3145_equipment_metadata(
    job: u8,
    growth: u8,
    template: u32,
) -> Option<FixedRewardEquipmentMetadata> {
    let layout = job9_reward_layout(FIRST_STORY_QUEST, job, growth)?;
    if !layout.fixed.iter().any(|row| {
        row.amount.item == template
            && row.amount.quantity == 1
            && row.category == RewardCatalogCategory::Equipment
    }) {
        return None;
    }
    JOB9_3145_EQUIPMENT
        .iter()
        .copied()
        .find(|row| row.template == template)
}

/// This metadata applies to the exact current original CN100
/// classification/placement rules observed without a relevant MOD override.
/// Establish the scope independently in a trusted server, never from a
/// client's request or an assumed absence of configuration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CurrentRewardRules {
    Unknown,
    VerifiedCn100NoRelevantOverride,
}

pub const FIRST_STORY_QUEST_ITEM: u32 = 10165055;

/// Actual C# 3145 quest-item metadata for the closed observed source scope.
/// The cap is the current IMPLEMENTATION fallback int.MaxValue, not a claim
/// about an uninspected original PVF stack-limit field.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QuestItemRewardMetadata {
    pub template: u32,
    pub category_first: u16,
    pub category_last: u16,
    pub current_stack_capacity: u32,
    pub separate_copies: bool,
    pub worn_slot: i16,
    pub rarity: i16,
    pub required_level: u8,
    pub max_durability: u16,
}

impl QuestItemRewardMetadata {
    /// Original ordinary category tab: 32 slots plus each verified expansion.
    pub fn available_range(self, expansion_stage: u8) -> Option<(u16, u16)> {
        if expansion_stage > 3 || self.category_first > self.category_last {
            return None;
        }
        let end = self
            .category_first
            .checked_add(31)?
            .checked_add(8 * u16::from(expansion_stage))?;
        Some((self.category_first, end.min(self.category_last)))
    }
}

pub fn job9_3145_quest_item_metadata(
    rules: CurrentRewardRules,
    job: u8,
    growth: u8,
) -> Option<QuestItemRewardMetadata> {
    if rules != CurrentRewardRules::VerifiedCn100NoRelevantOverride {
        return None;
    }
    let layout = job9_reward_layout(FIRST_STORY_QUEST, job, growth)?;
    if !layout.fixed.iter().any(|row| {
        row.amount.item == FIRST_STORY_QUEST_ITEM
            && row.amount.quantity == 1
            && row.category == RewardCatalogCategory::Category4
    }) {
        return None;
    }
    Some(QuestItemRewardMetadata {
        template: FIRST_STORY_QUEST_ITEM,
        category_first: 177,
        category_last: 232,
        current_stack_capacity: i32::MAX as u32,
        separate_copies: false,
        worn_slot: -1,
        rarity: -1,
        required_level: 0,
        max_durability: 0,
    })
}

/// One already validated effective main-bag observation. No instance is
/// allocated or replaced. The original persisted role remains authoritative.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedRewardBagRow {
    pub slot: u16,
    pub item: u32,
    pub quantity: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompleteRewardBagObservation<'a> {
    pub scope: TownRewardScope,
    pub rules: CurrentRewardRules,
    pub job: u8,
    pub growth: u8,
    pub expansion_stage: Option<u8>,
    /// Complete effective current main bag, after original expiry visibility
    /// and any fixed-slot normalization. No inferred or fabricated rows.
    pub complete_main_bag: bool,
    /// Complete same-role, same-version LockedForCraft projection.
    pub complete_bag_locks: bool,
    pub rows: &'a [ObservedRewardBagRow],
    pub locked_slots: &'a [u16],
}

/// A shape/capacity check, not a final item plan. A matching stack may be
/// used by the original planner, but this does not select one or allocate a
/// new slot. Other quest, actual metadata, instance, state and transaction
/// checks remain outside this candidate.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RewardCapacityShape {
    pub scope: TownRewardScope,
    pub equipment: EquipmentHeadroom,
    pub quest_item_first: u16,
    pub quest_item_last: u16,
    pub quest_item_unlocked_empty: u16,
    pub quest_item_merge_available: bool,
}

impl RewardCapacityShape {
    pub const fn fits_capacity_only(self) -> bool {
        self.equipment.fits_six_equipment()
            && (self.quest_item_merge_available || self.quest_item_unlocked_empty > 0)
    }
}

/// Assess the two disjoint reward tabs using the actual observed current
/// source classification. An eligible 10165055 same-item stack in the
/// current category range can accept one only when unlocked and below the
/// current generic cap. Otherwise a new unlocked empty position is needed.
/// All six gear copies separately require six empty unlocked positions.
/// No concrete result slot, instance ID, field rewrite, or grant is produced.
pub fn assess_3145_reward_capacity(
    observation: CompleteRewardBagObservation<'_>,
) -> Option<RewardCapacityShape> {
    let metadata =
        job9_3145_quest_item_metadata(observation.rules, observation.job, observation.growth)?;
    let stage = observation.expansion_stage?;
    let (quest_item_first, quest_item_last) = metadata.available_range(stage)?;

    // Closed effective bag subset. Never treat malformed history as empty.
    if observation.rows.iter().any(|row| {
        (row.slot < 3 && !(row.slot == 1 && row.item == 1))
            || row.item == 0
            || row.item == u32::MAX
            || row.quantity == 0
            || row.quantity > i32::MAX as u64
    }) {
        return None;
    }
    let occupied: Vec<u16> = observation.rows.iter().map(|row| row.slot).collect();
    let equipment = assess_3145_equipment_headroom(EquipmentHeadroomObservation {
        job: observation.job,
        growth: observation.growth,
        expansion_stage: Some(stage),
        complete_main_bag: observation.complete_main_bag,
        complete_bag_locks: observation.complete_bag_locks,
        occupied_slots: &occupied,
        locked_slots: observation.locked_slots,
    })?;
    let quest_item_unlocked_empty = (quest_item_first..=quest_item_last)
        .filter(|slot| {
            !occupied.contains(slot) && !observation.locked_slots.contains(slot)
        })
        .count();
    let quest_item_merge_available = observation.rows.iter().any(|row| {
        row.item == metadata.template
            && row.quantity < u64::from(metadata.current_stack_capacity)
            && (quest_item_first..=quest_item_last).contains(&row.slot)
            && !observation.locked_slots.contains(&row.slot)
    });
    Some(RewardCapacityShape {
        scope: observation.scope,
        equipment,
        quest_item_first,
        quest_item_last,
        quest_item_unlocked_empty: u16::try_from(quest_item_unlocked_empty).ok()?,
        quest_item_merge_available,
    })
}
