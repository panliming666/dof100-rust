//! 与网络、数据库和客户端无关的领域基础。约束仅供合成验收，不代表原版数值。

use std::{error::Error, fmt, num::NonZeroU64};

mod inventory;
pub use inventory::{Inventory, InventoryError, InventoryRules, ItemChange, ItemId};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct AccountId(NonZeroU64);

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct CharacterId(NonZeroU64);

macro_rules! impl_id {
    ($id:ident) => {
        impl $id {
            pub fn new(value: u64) -> Result<Self, DomainError> {
                NonZeroU64::new(value).map(Self).ok_or(DomainError::ZeroId)
            }

            pub fn get(self) -> u64 {
                self.0.get()
            }
        }
    };
}
impl_id!(AccountId);
impl_id!(CharacterId);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DomainError {
    ZeroId,
    InvalidName,
    InvalidLevel,
    GoldOverflow,
    InsufficientGold,
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ZeroId => "identifier must be nonzero",
            Self::InvalidName => "invalid synthetic character name",
            Self::InvalidLevel => "level outside supported range",
            Self::GoldOverflow => "gold balance overflow",
            Self::InsufficientGold => "insufficient gold",
        })
    }
}
impl Error for DomainError {}

/// 目前仅包含可独立验证的最小资产状态；保留后续扩展空间。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Character {
    id: CharacterId,
    owner: AccountId,
    name: String,
    level: u8,
    gold: u64,
    inventory: Inventory,
    quests: QuestJournal,
    fatigue: Option<FatigueState>,
    native_bag: Option<NativeBagState>,
    native_wear: Option<NativeWearState>,
    native_faction: Option<native_faction_state::NativeFactionState>,
}

impl Character {
    pub fn restore(
        id: CharacterId,
        owner: AccountId,
        name: String,
        level: u8,
        gold: u64,
    ) -> Result<Self, DomainError> {
        // 这是合成本地服务的输入边界，不宣称还原原版角色名限制。
        if name.is_empty()
            || name.trim() != name
            || name.chars().count() > 64
            || name.chars().any(char::is_control)
        {
            return Err(DomainError::InvalidName);
        }
        if !(1..=100).contains(&level) {
            return Err(DomainError::InvalidLevel);
        }
        Ok(Self {
            id,
            owner,
            name,
            level,
            gold,
            inventory: Inventory::default(),
            quests: QuestJournal::default(),
            fatigue: None,
            native_bag: None,
            native_wear: None,
            native_faction: None,
        })
    }

    /// 恢复已按明确规则校验的物品数量快照；旧 restore 保留空背包语义。
    pub fn restore_with_inventory(
        id: CharacterId,
        owner: AccountId,
        name: String,
        level: u8,
        gold: u64,
        inventory: Inventory,
    ) -> Result<Self, DomainError> {
        let mut state = Self::restore(id, owner, name, level, gold)?;
        state.inventory = inventory;
        Ok(state)
    }

    /// 仅供持久化边界恢复已经按目录校验的日志。
    pub fn with_restored_quests(mut self, quests: QuestJournal) -> Self {
        self.quests = quests;
        self
    }

    pub fn new(id: CharacterId, owner: AccountId, name: String) -> Result<Self, DomainError> {
        Self::restore(id, owner, name, 1, 0)
    }
    pub fn id(&self) -> CharacterId {
        self.id
    }
    pub fn owner(&self) -> AccountId {
        self.owner
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn level(&self) -> u8 {
        self.level
    }
    pub fn gold(&self) -> u64 {
        self.gold
    }
    pub fn inventory(&self) -> &Inventory {
        &self.inventory
    }

    pub fn apply_inventory_batch(
        &mut self,
        rules: &InventoryRules,
        changes: &[ItemChange],
    ) -> Result<(), InventoryError> {
        if self.native_bag.is_some() {
            return Err(InventoryError::NativeSlotStateRequired);
        }
        self.inventory.apply_batch(rules, changes)
    }

    pub fn credit_gold(&mut self, amount: u64) -> Result<(), DomainError> {
        self.gold = self
            .gold
            .checked_add(amount)
            .ok_or(DomainError::GoldOverflow)?;
        Ok(())
    }
    pub fn spend_gold(&mut self, amount: u64) -> Result<(), DomainError> {
        self.gold = self
            .gold
            .checked_sub(amount)
            .ok_or(DomainError::InsufficientGold)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_invalid_identity_and_state() {
        assert_eq!(AccountId::new(0), Err(DomainError::ZeroId));
        assert_eq!(CharacterId::new(0), Err(DomainError::ZeroId));
        let id = CharacterId::new(1).unwrap();
        let owner = AccountId::new(1).unwrap();
        for invalid in ["", " hero", "hero ", "a\nb", "a\0b"] {
            assert_eq!(
                Character::new(id, owner, invalid.into()),
                Err(DomainError::InvalidName)
            );
        }
        assert_eq!(
            Character::new(id, owner, "x".repeat(65)),
            Err(DomainError::InvalidName)
        );
        for invalid in [0, 101] {
            assert_eq!(
                Character::restore(id, owner, "测试".into(), invalid, 0),
                Err(DomainError::InvalidLevel)
            );
        }
        let hero = Character::new(id, owner, "测试".into()).unwrap();
        assert_eq!((hero.level(), hero.gold()), (1, 0));
    }

    #[test]
    fn wallet_overflow_and_insufficient_balance_are_atomic() {
        let mut hero = Character::new(
            CharacterId::new(1).unwrap(),
            AccountId::new(1).unwrap(),
            "测试".into(),
        )
        .unwrap();
        hero.credit_gold(15).unwrap();
        assert_eq!(hero.spend_gold(16), Err(DomainError::InsufficientGold));
        assert_eq!(hero.gold(), 15);
        hero.spend_gold(5).unwrap();
        hero.credit_gold(u64::MAX - 10).unwrap();
        assert_eq!(hero.credit_gold(1), Err(DomainError::GoldOverflow));
        assert_eq!(hero.gold(), u64::MAX);
    }
}

mod purchase;
pub use purchase::{Product, ProductCatalog, ProductId, PurchaseError, PurchaseLine};

mod quest;
pub use quest::{
    QuestCatalog, QuestDefinition, QuestError, QuestId, QuestJournal, QuestProgress, QuestSignal,
    QuestStep, VerifiedQuestEvent,
};

mod fatigue;
pub use fatigue::{
    DEFAULT_FATIGUE_LIMIT, DungeonId, FatigueDay, FatigueError, FatigueState, ORDINARY_ENTRY_COST,
    OrdinaryDungeonCatalog,
};

mod seria_shop;
pub use seria_shop::{
    COLORLESS_ITEM, COLORLESS_SLOT, NativeBagView, NativeStack, SERIA_AREA, SERIA_NPC, SERIA_SHOP,
    SERIA_TOWN, SeriaOffer, SeriaPrice, SeriaRoom, SeriaShopError, SeriaSlotPlan, SeriaTab,
};

mod native_bag;
pub use native_bag::{
    EquipmentInstance, ExpectedNativeSlot, NativeBagError, NativeBagState, NativeMoveOutcome,
    NativeMoveRequest, NativeSlotIdentity,
};

mod native_material_drag;
pub use native_material_drag::{
    NativeDragTripleEvidence, NativeMaterialDragError, NativeMaterialDragPlan,
    NativeMaterialDragProof, NativeMaterialDragRequest, plan_native_material_drag,
};

mod native_wear;
pub use native_wear::{
    NativeTitleInstance, NativeWearError, NativeWearState, OriginalTitleMetadata, TITLE_ACTOR_SLOT,
    TITLE_INTERNAL_SLOT, TITLE_ITEM, TitleBagPosition, TitleExchangeOutcome, TitleExchangeRequest,
    TitleRecordEvidence, TrustedTitleRecordProjection, VerifiedTitleEligibility,
    original_title_metadata,
};

pub mod battle_pass;
mod battle_pass_catalog;

// Independently verified native raid domain policy (no storage or wire).
pub mod raid_admission;

/// CAP-RAID-01 single-party objectives, separate from admission and payment.
pub mod anton86;

mod account_cargo;
pub use account_cargo::{
    ACCOUNT_CARGO_FIRST_EXPANSION_GOLD, ACCOUNT_CARGO_FIRST_EXPANSION_SLOTS,
    ACCOUNT_CARGO_INITIAL_SLOTS, ACCOUNT_CARGO_OPEN_GOLD, ACCOUNT_CARGO_OPEN_LEVEL,
    AccountCargoError, AccountCargoExpansionError, AccountCargoExpansionPlan, AccountCargoHeader,
    AccountCargoOpenPlan, plan_account_cargo_first_expansion, plan_account_cargo_open,
};

mod roger_production;
pub use roger_production::{
    ROGER_MATERIAL_IDS, ROGER_MATERIAL_STACK_LIMIT, ROGER_RECIPE_IDS, RogerProductionDebit,
    RogerProductionError, RogerProductionPlan, RogerRecipe, plan_roger_production,
    roger_material_stack_limit,
};

pub mod native_acceleration_9501_metadata;
pub mod native_acceleration_9504_metadata;
pub mod native_hunts;

// Native charm bag projection only; no live C19 or persistence path.
pub mod native_charm;

pub mod native_story;

pub mod native_story_full_clear;

pub mod native_completion_voucher_observation;
pub mod native_current_role_assets;
pub mod native_posttutorial_rewards;
pub mod native_quest_object;
pub mod native_quest_steps;
pub mod native_shared_materials;
pub mod native_story_elevator_observation;
pub mod native_story_elevator_order;

pub mod native_collection_quests;

pub mod native_faction_question;

pub mod native_story_range;

pub mod native_clear_quests;

pub mod native_auto_quests;

pub mod native_faction_state;

mod native_sort;
pub use native_sort::{
    NativeSortCategory, NativeSortError, NativeSortEvidence, NativeSortMove, NativeSortPlan,
    NativeSortRequest, plan_native_sort,
};

mod native_material_sort;
pub use native_material_sort::{
    NATIVE_SORT_MERGE_MATERIALS, NATIVE_SORT_MERGE_STACK_LIMIT, NativeMaterialSortChange,
    NativeMaterialSortPlan, NativeMaterialTripleEvidence, plan_native_material_sort,
};

mod native_title_sale;
pub use native_title_sale::{
    NATIVE_TITLE_SELL_PRICE, NativeTitleSaleError, NativeTitleSaleLine, NativeTitleSalePlan,
    TrustedTitleSaleEvidence, TrustedTitleSaleRecord, plan_native_title_sale,
};

/// Synthetic trusted Sirocco guide/squad progression; no real raid admission.
pub mod sirocco_solo_progress;

pub mod native_initial_career;

pub mod native_level_progression;
pub mod native_magic_extractor;

/// Original verified Lv1 worn-equipment plan; no character creation or persistence.
pub mod native_starter_equipment;

mod native_roster;
pub use native_roster::{
    NATIVE_ROLE_MAX_ID, NATIVE_ROLE_NAME_BYTES, NATIVE_ROSTER_CAPACITY, NativeAsciiRoleName,
    NativeBirthCareer, NativeRealmKey, NativeRealmRosterView, NativeRosterAccount,
    NativeRosterAllocation, NativeRosterCompleteness, NativeRosterError, NativeRosterMember,
    NativeRosterObservation, NativeRosterRequest,
};

pub mod native_fresh_role;

/// Independent fresh native item ledger; no actual Character or storage mutation.
pub mod native_birth_item_ledger;

pub mod native_birth_candidate;
pub mod native_starter_move;

/// Canonical names for the pinned .NET Linux ICU profile, independent from the ASCII roster.
pub mod native_encoded_name;

/// Ordinary original tutorial route and trusted completion planning.
pub mod native_tutorial;

/// Pure fixed-profile identity observation and allocation, separate from legacy ASCII.
pub mod native_pinned_roster;

/// Sealed pure birth proposal for the fixed-profile realm; no commit or wallet observation.
pub mod native_pinned_birth_candidate;
pub mod native_starter_auto_repair;
pub mod native_starter_repair;

/// Exact original BlackCrow Weekly/Solo routes and synthetic reset decision only.
pub mod black_crow_reset;
pub mod native_fixed_tutorial_gold;
pub mod native_skill179;

pub mod content_stage;
pub mod native_entry_state;
pub mod native_hunt_batch;
pub mod native_job9_tutorial_xp;
pub mod native_stage_manifest;

pub mod native_early_accept3145;
pub mod native_early_quest4873;
pub mod native_early_story3145;
pub mod native_early_story3145_run;
pub mod native_early_story3145_terminal;
pub mod native_job9_untrained_growth;

pub mod native_early_quest_xp;

pub mod native_early_quest_catch_up;

pub mod native_3145_reward_placement;
pub mod native_destiny_profile_observation;
pub mod native_dgn3_free_card;
pub mod native_dgn3_ground_ledger;
pub mod native_dgn3_ground_pickup;
pub mod native_dgn3_ground_roll;
pub mod native_dgn3_starter_wear;
pub mod native_dgn3_terminal_exit;
pub mod native_dgn3_xp;
pub mod native_disassembly_activity;
pub mod native_job9_tutorial_starter_wear;
pub mod native_job9_tutorial_wear_scope;
pub mod native_observed_gitee_experience;
pub mod native_shared_collection;
pub mod native_shared_handin3622;
pub mod native_shared_npc_materials;
pub mod native_shared_resume3763;

pub mod native_adventure_gain_gold;
pub mod native_adventure_progress;
pub mod native_arad_capsule_boundary;
pub mod native_arad_milestone_observation;
pub mod native_early_handin;
pub mod native_kiri_current_assets;
pub mod native_kiri_first_reinforce;
pub mod native_npc_sale;

pub mod native_dgn3_manual_card;

pub mod native_expert_shared_recipe;

pub mod native_shared_seria_stage;

pub mod native_raid_entry_stage;

pub mod native_earring_collection_progress;

pub mod native_ordinary_quest_destinations;

pub mod native_early_quest_offer_stage;

pub mod native_monthly_cash_limit;

pub mod native_pickup_cargo_material_metadata;

pub mod native_early_accept3145_stage;

pub mod native_ghost_train_metadata;

pub mod native_mail_logical_display;

pub mod native_weekly_palace_limit;

pub mod native_job12_free_skill_metadata;

pub mod native_mail_attachment_source_metadata;

pub mod native_job10_free_skill_metadata;

pub mod native_weekly_cash_limit;

pub mod native_pet_artifact_metadata;

pub mod native_job6_free_skill_metadata;
pub mod native_santorini_catalog;

pub mod native_pet_form_metadata;

pub mod native_kurun_route_metadata;

pub mod native_job3_free_skill_metadata;

pub mod native_fatigue_potion_metadata;

pub mod native_job5_free_skill_metadata;
pub mod native_sanctuary_route_metadata;
pub mod native_weapon_grade_metadata;

pub mod native_job4_free_skill_metadata;
pub mod native_operation_hope_metadata;
pub mod native_weapon_grade_legacy;

pub mod native_job0_free_skill_metadata;
pub mod native_weapon_grade_mid_id;

pub mod native_dazzlement_depth_display;
pub mod native_grave_tower_floor_display;
pub mod native_grief_tower_floor_display;
pub mod native_lost_land_route_metadata;
pub mod native_mermaid_cage_observation;
pub mod native_ruby_floor_display;
pub mod native_soul_rush_observation;

pub mod native_job8_free_skill_metadata;
pub mod native_palace_214_route_metadata;
pub mod native_weapon_grade_seven_digit;

pub mod native_end_rift_route_metadata;
pub mod native_job1_free_skill_metadata;
pub mod native_weapon_grade_100_101;

pub mod native_fixed_skill_display;
pub mod native_watcher_rift_route_metadata;
pub mod native_weapon_grade_102;

pub mod native_palace_176_route_metadata;
pub mod native_skill_point_display;
pub mod native_storm_lane_loaded_view;
pub mod native_storm_lane_route_metadata;
pub mod native_weapon_grade_104;

pub mod native_palace_002_route_metadata;
pub mod native_weapon_grade_106;

pub mod native_extra_slot_display;
pub mod native_pet_bead_metadata;

pub mod native_avatar_craft_lifetime;
pub mod native_avatar_dye_metadata;
pub mod native_equipment_slot_display;
pub mod native_palace_215_route_metadata;
pub mod native_weapon_grade_108;

pub mod native_alice_perfume_rule;
pub mod native_basic_mood_display;
pub mod native_palace_177_route_metadata;
pub mod native_regular_potion_metadata;
pub mod native_weapon_grade_109;

pub mod native_aeterna_hard_display;
pub mod native_dark_board_display;
pub mod native_dark_courtyard_route_metadata;
pub mod native_emblem_supplemental_colors;
pub mod native_neo_dimension_display;
pub mod native_weapon_grade_114_116;
pub mod native_worn_quality_display;

pub mod native_avatar_period_display;
pub mod native_black_crow_522_route_metadata;
pub mod native_expert_rank;
pub mod native_expert_recovery_estimate;
pub mod native_title_history_metadata;
pub mod native_weapon_grade_400_416;

pub mod native_durability_display;
pub mod native_extractor_metadata;
pub mod native_growth_support_route_metadata;
pub mod native_job9_tp_display;
pub mod native_title_clone_metadata;

pub mod native_expert_recipe_metadata;
pub mod native_job10_tp_display;
pub mod native_title_action_source_metadata;
pub mod native_title_count_metadata;
pub mod native_world_tree_town_metadata;
pub mod native_worn_craft_display;

pub mod native_ekern_route_metadata;
pub mod native_epic_piece_metadata;
pub mod native_other_job_tp_metadata;
mod native_other_job_tp_metadata_data;
pub mod native_pet_quest_step_metadata;
pub mod native_seal_display;

pub mod native_abaddon_route_metadata;
pub mod native_adventure_challenge_metadata;
pub mod native_aeterna_recipe_metadata;
pub mod native_level100_nonweapon_metadata;
pub mod native_skill_source_metadata;
mod native_skill_source_metadata_data;

pub mod native_awakening_source_metadata;
mod native_awakening_source_metadata_data;
pub mod native_epic_production_material_metadata;
pub mod native_instant_emote_metadata;
pub mod native_ordinary_hunt_route_metadata;
pub mod native_stage_nonweapon_metadata;

pub mod native_blade_song_period_observation;
pub mod native_blade_song_route_metadata;
pub mod native_growing_relic_metadata;
pub mod native_growth_offer_observation;
pub mod native_initial_skill_source_metadata;
mod native_initial_skill_source_metadata_data;
pub mod native_jewel_deadline_observation;
pub mod native_jewel_workshop_display;
pub mod native_low_nonweapon_metadata;
pub mod native_quest_object_metadata;

pub mod native_high_nonweapon_metadata;
pub mod native_pet_artifact_layout;
pub mod native_special_dungeon_route_metadata;
pub mod native_special_skill_source_metadata;

pub mod native_medal_metadata;
pub mod native_personal_cargo_layout;
pub mod native_sirocco_raid_route_metadata;
pub mod native_town_aeterna_source_metadata;

pub mod native_binding_text;
pub mod native_closed_clone_missing_display;
pub mod native_devil_stamina_day_display;
pub mod native_ozma_raid_route_metadata;
pub mod native_pet_sort_preview;
pub mod native_recovery_observation;
pub mod native_rune_reroll_observation;
pub mod native_rune_upgrade_observation;
pub mod native_summer_juice_recipe;
pub mod native_title_history_display;

pub mod native_adventure_mastery_level_display;
pub mod native_ordinary_pickup_receipt;
pub mod native_sky_castle_readiness;
pub mod native_story_walk_geometry;
pub mod native_story_walk_retry;

mod trade;
pub use trade::{Trade, TradeAssets, TradeError, TradeOffer, TradeParty, TradePhase};

pub mod native_airship_panel;

pub mod cap_release_economy;
pub mod native_anton_phase_observation;
pub mod native_luke_normal_progression;
pub mod native_stage_ordinary_catalog;
pub mod native_stage_set_plan;
pub mod native_stage_starter_product_spec;
pub mod stage_cap_progression;
pub mod stage_launch_policy;

/// Pure observed waiting-lobby layout; no admission, network, or live room lifecycle.
pub mod native_free_duel_lobby;

/// Pure comparisons of already-observed ordinary party scenes; no live combat or admission.
pub mod native_ordinary_party_scene_observation;

pub mod native_joann_potion_range_metadata;
pub mod native_light_craft_fame_display;
/// Detached source-backed arithmetic/display components; no live state changes.
pub mod native_opal_dungeon_experience;
pub mod native_remodel_craft_fame_display;
pub mod native_second_awakening_result_display;
pub mod native_secondary_weapon_fame_display;

pub mod native_blade_song_level_reward_observation;
pub mod native_blade_song_shop_source_catalog;
pub mod native_modeled_worn_equipment_subtotal;

pub mod native_abaddon_clear_display;
pub mod native_altar_clear_display;
pub mod native_gathering_result_counts;
pub mod native_grave_roster_best_display;
pub mod native_miang_odd_grade_display;
pub mod native_worn_fame_source_lookup;

pub mod native_wedding_result_observation;

pub mod native_aeterna_disguise_interval_display;
pub mod native_aeterna_talin_medicine_display;
pub mod native_battle_pass_offer_description;
pub mod native_black_crow_rescue_display;
pub mod native_earring_refinement_description;

pub mod native_altar_interval_display;
pub mod native_evildom_run_display;
pub mod native_exile_result_description;
pub mod native_grave_deadline_description;
pub mod native_miang_compass_fusion_limit_display;
pub mod native_miang_compound_cost_display;
pub mod native_miang_virtual_seal_total_display;
pub mod native_oculus_prayer_display;
pub mod native_pixel_side_offer_description;

pub mod native_guild_benefit_total_display;
pub mod native_neo_ability_points_display;
pub mod native_neo_book_experience_observation;

pub mod native_adventure_queue_observation;
pub mod native_amalgamation_fame_observation;
pub mod native_avatar_fame_observation;
pub mod native_blade_song_aggregate_row_comparison;
pub mod native_blade_song_mission_row_comparison;
pub mod native_blade_song_scalar_normalization_comparison;
pub mod native_completion_voucher_list_comparison;
pub mod native_deferred_mail_pressure;
pub mod native_duel_result_order_observation;
pub mod native_duel_result_return_observation;
pub mod native_enchant_fame_observation;
pub mod native_normal_fame_subtotal;
pub mod native_oculus_named_bonus_display;
pub mod native_ordinary_party_fatigue_layout;
pub mod native_pet_basis_fame;
pub mod native_purgatory_tier_fame;
pub mod native_real_jade_fame;
pub mod native_story_hunt_retry_trace_comparison;
pub mod native_weekly_special_counter_observation;
pub mod native_worn_set_link_fame;
pub mod native_worn_stone_fame;

pub mod native_aeterna_movement_scroll_timing;
pub mod native_altar_best_observation;
pub mod native_avatar_enchant_fame_source_lookup;
pub mod native_awakening_trial_counter_observation;
pub mod native_blade_song_ordinary_progress_comparison;
pub mod native_broken_jar_count_rollover_comparison;
pub mod native_broken_jar_fragment_amount_comparison;
pub mod native_danjin_remaining_display;
pub mod native_destiny_finished_stages_display;
pub mod native_elf_forest_chance_display;
pub mod native_elf_population_display;
pub mod native_elf_song_base_counter_display;
pub mod native_elf_song_research_countdown_observation;
pub mod native_flower_bouquet_crossing_display;
pub mod native_golden_dust_day_projection_comparison;
pub mod native_jar_fatigue_pair_comparison;
pub mod native_jar_numeric_display;
pub mod native_jewel_profile_observation;
pub mod native_pixel_boss_marker_display;
pub mod native_pixel_rest_deadline;
pub mod native_pixel_visible_counts;
pub mod native_summer_drink_effect_window_display;
pub mod native_world_tree_challenge_labels;
pub mod native_world_tree_ordinary_progress_display;
pub mod native_worn_avatar_fame_subtotal;
