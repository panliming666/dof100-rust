//! CAP-STARTER-01..04 immutable product requirements and source observations.
//! User-specified new IDs are not original or currently active inventory items.
//! No writer, mailbox, reward, ticket handler, authorization or runtime adapter.
//! The exact fifteen items and both whitelists are absent and remain unresolved.

use crate::{
    content_stage::{ContentStage, StageExperiencePlan},
    native_awakening_source_metadata::raw_awakening_profile,
    native_level_progression::{LevelProgressionError, OriginalLevelXp, experience_for_level},
    stage_launch_policy::{LaunchExperienceDeferred, StageLaunch, StageLimit},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissingPayload {
    StarterItems15,
    OrdinaryQuestWhitelist671,
    AchievementTitleWhitelist208,
}

/// Closed product identity; no caller-created arbitrary rule fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Product {
    Starter,
    OrdinaryQuestCoupon,
    AchievementTitleCoupon,
    LeftSlot,
    RightSlot,
    Level86,
    FirstAwakening,
    SecondAwakening,
}

impl Product {
    pub const fn item_id(self) -> u32 {
        match self {
            Self::Starter => 498000001,
            Self::OrdinaryQuestCoupon => 498000002,
            Self::AchievementTitleCoupon => 498000003,
            Self::LeftSlot => 498000004,
            Self::RightSlot => 498000005,
            Self::Level86 => 498000006,
            Self::FirstAwakening => 498000007,
            Self::SecondAwakening => 498000008,
        }
    }
}

pub fn specification(item: u32) -> Option<Product> {
    use Product::*;
    Some(match item {
        498000001 => Starter,
        498000002 => OrdinaryQuestCoupon,
        498000003 => AchievementTitleCoupon,
        498000004 => LeftSlot,
        498000005 => RightSlot,
        498000006 => Level86,
        498000007 => FirstAwakening,
        498000008 => SecondAwakening,
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotRule {
    pub level: u8,
    pub bit: u16,
    pub quests: [u32; 2],
}

/// Descriptive existing source fields. A rule value cannot authorize use.
pub const fn slot_rule(product: Product) -> Option<SlotRule> {
    Some(match product {
        Product::LeftSlot => SlotRule {
            level: 60,
            bit: 1,
            quests: [674, 649],
        },
        Product::RightSlot => SlotRule {
            level: 65,
            bit: 2,
            quests: [675, 650],
        },
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AwakeningRule {
    pub level: u8,
    pub stage: u8,
}

/// Existing source minimums only, without an inventory item or selected route.
pub const fn awakening_rule(product: Product) -> Option<AwakeningRule> {
    Some(match product {
        Product::FirstAwakening => AwakeningRule {
            level: 50,
            stage: 1,
        },
        Product::SecondAwakening => AwakeningRule {
            level: 75,
            stage: 2,
        },
        _ => return None,
    })
}
pub const STARTER_QUEST: u32 = 3145;
pub const STARTER_COUNT: u32 = 1;
pub const STARTER_TOTAL_ITEMS: usize = 15;
pub const STARTER_RENTAL_GEAR_COUNT: usize = 11;
pub const STARTER_GEAR_MIN_LEVEL: u8 = 85;
pub const STARTER_GEAR_RENTAL_DAYS: u8 = 30;
pub const STARTER_CONTAINER_DAYS: u8 = 15;
pub const STARTER_PRESERVE: [&str; 4] = ["pet", "title", "costume", "emblem"];
pub const STARTER_EXCLUDE: [&str; 4] = [
    "water",
    "otherworld_fragments",
    "upper_crystals_and_related_orbs",
    "tp_reset",
];
pub const ORDINARY_WHITELIST_COUNT: usize = 671;
pub const ACHIEVEMENT_WHITELIST_COUNT: usize = 208;
pub const GENERAL_COUPON_REWARDS: (bool, bool, bool) = (false, false, false); // XP, gold, items
pub const GENERAL_COUPON_REQUIRES_NO_REISSUE: bool = true;
pub const GENERAL_COUPON_EXCLUDED_CLASSES: [&str; 4] =
    ["awakening", "class_change", "skill", "equipment_slot"];
pub const AWAKENING_COUNT: u32 = 1;
pub const AWAKENING_ACCOUNT_BOUND: bool = true;
pub const AWAKENING_EXPIRY: Option<i64> = None;

/// Known absent payloads only. None is not a complete specification or activation.
pub fn missing_payload(product: Product) -> Option<MissingPayload> {
    match product {
        Product::Starter => Some(MissingPayload::StarterItems15),
        Product::OrdinaryQuestCoupon => Some(MissingPayload::OrdinaryQuestWhitelist671),
        Product::AchievementTitleCoupon => Some(MissingPayload::AchievementTitleWhitelist208),
        _ => None,
    }
}

// Partial, definite exclusions only. No positive whitelist is inferred
// from this predicate, a quest number, or source quest registration.
pub fn known_excluded_from_general_coupon(quest: u32) -> bool {
    matches!(quest, 649 | 650 | 674 | 675 | 2635 | 2636 | 60001..=60012)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StarterObservation {
    AwaitOriginal3145,
    AlreadyIssued,
    UnknownReceipt,
    PayloadMissing(MissingPayload),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiptPresence {
    ConfirmedAbsent,
    ConfirmedPresent,
    Unknown,
}

// Receipt is a read-only observation from the same existing role; these
// values neither create a receipt nor establish any runtime ownership.
pub fn observe_starter(completed: &[u32], receipt: ReceiptPresence) -> StarterObservation {
    match receipt {
        ReceiptPresence::ConfirmedPresent => StarterObservation::AlreadyIssued,
        ReceiptPresence::Unknown => StarterObservation::UnknownReceipt,
        ReceiptPresence::ConfirmedAbsent if !completed.contains(&STARTER_QUEST) => {
            StarterObservation::AwaitOriginal3145
        }
        ReceiptPresence::ConfirmedAbsent => {
            StarterObservation::PayloadMissing(MissingPayload::StarterItems15)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotObservation {
    BelowOriginalLevel,
    AlreadyCompleted,
    SourceFieldsPresent,
    NotSlotProduct,
    InvalidOriginalLevel,
}

/// Original slot prerequisites observed only; no state change or item use.
pub fn observe_slot(
    product: Product,
    level: u8,
    slot_bits: u16,
    completed: &[u32],
) -> SlotObservation {
    let Some(SlotRule {
        level: minimum,
        bit,
        quests,
    }) = slot_rule(product)
    else {
        return SlotObservation::NotSlotProduct;
    };
    if !(1..=100).contains(&level) {
        return SlotObservation::InvalidOriginalLevel;
    }
    if level < minimum {
        return SlotObservation::BelowOriginalLevel;
    }
    if slot_bits & bit != 0 || completed.contains(&quests[1]) {
        return SlotObservation::AlreadyCompleted;
    }
    // Original rule permits only exact two quests and the corresponding
    // bit. This does not validate physical ticket custody or authorize use.
    SlotObservation::SourceFieldsPresent
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level86Observation {
    BelowCap,
    AtOrAboveCapNoConsumption,
    InconsistentOriginalPair,
}

/// Existing fixed CN100 cumulative threshold; not an historical 86 curve.
pub fn source_level86_experience() -> Result<u64, LevelProgressionError> {
    experience_for_level(86)
}

pub fn observe_level86(level: u8, exp: u64) -> Level86Observation {
    if OriginalLevelXp::restore(level, exp).is_err() {
        return Level86Observation::InconsistentOriginalPair;
    }
    if level >= 86 {
        Level86Observation::AtOrAboveCapNoConsumption
    } else {
        Level86Observation::BelowCap
    }
}

/// Pure target calculation for the user-declared future 498000006 only.
/// It says nothing about product availability, ownership, inventory, expiry,
/// consumption, qualification or the right to perform an actual use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level86TargetProjection {
    AtOrAboveTargetNoConsumption,
    ExactTarget(StageExperiencePlan),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level86TargetError {
    HistoricalUnchanged,
    InconsistentOriginalPair,
    Stage(LaunchExperienceDeferred),
}

/// Always target the original CN100 level86 threshold, even after a real
/// later qualification to90. No remainder is banked and this does not
/// repair any store, invent a product or grant an arbitrary amount.
pub fn compare_level86_product_target(
    launch: StageLaunch,
    qualified: Option<ContentStage>,
    current_level: u8,
    current_exp: u64,
) -> Result<Level86TargetProjection, Level86TargetError> {
    use Level86TargetError as E;
    if launch.effective_limit(qualified) == StageLimit::Legacy {
        return Err(E::HistoricalUnchanged);
    }
    let current = OriginalLevelXp::restore(current_level, current_exp)
        .map_err(|_| E::InconsistentOriginalPair)?;
    // Verify the current stage pair even for an already-targeted product.
    // A missing stage or a preexisting incompatible row is never repaired.
    launch
        .compare_verified_exp(qualified, current, 0)
        .map_err(E::Stage)?;
    if current.level() >= 86 {
        return Ok(Level86TargetProjection::AtOrAboveTargetNoConsumption);
    }
    let target = source_level86_experience().map_err(|_| E::InconsistentOriginalPair)?;
    let amount = target
        .checked_sub(current.total_exp())
        .ok_or(E::InconsistentOriginalPair)?;
    let plan = launch
        .compare_verified_exp(qualified, current, amount)
        .map_err(E::Stage)?;
    if plan.original.after.level() != 86
        || plan.original.after.total_exp() != target
        || plan.discarded_at_stage_cap != 0
    {
        return Err(E::InconsistentOriginalPair);
    }
    Ok(Level86TargetProjection::ExactTarget(plan))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CareerObservation {
    VerifiedOrdinaryClassChange,
    VerifiedOriginalExternalCareer,
    Unverified,
}

#[derive(Clone, Copy)]
/// Future adapter supplies same-role physical observations and actual
/// career progression evidence. This input itself establishes no authority.
pub struct AwakeningView<'a> {
    pub job: u8,
    pub grow: u8,
    pub level: u8,
    pub career: CareerObservation,
    pub completed: &'a [u32],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwakeningObservation {
    BelowOriginalLevel,
    WrongPriorStage,
    NoVerifiedCareer,
    UnknownOriginalProfile,
    NoVerifiedFirstAwakening,
    NoIndependentUncompletedRoute,
    SourceFieldsPresent,
    NotAwakeningProduct,
    InvalidOriginalLevel,
}

// Exact current original QuestCatalog.NorthmyreChoice exclusions.
fn northmyre_choice(q: u32) -> bool {
    matches!(q, 3357..=3424 | 6875..=6879 | 7102 | 7103 | 12462 | 12463 | 12498 | 12499)
}

/// Source-level and terminal observations only; no chosen route or skill grant.
pub fn observe_awakening(product: Product, view: AwakeningView<'_>) -> AwakeningObservation {
    use AwakeningObservation::*;
    let Some(AwakeningRule {
        level: minimum,
        stage,
    }) = awakening_rule(product)
    else {
        return NotAwakeningProduct;
    };
    if !(1..=100).contains(&view.level) {
        return InvalidOriginalLevel;
    }
    let branch = view.grow & 15;
    let previous_stage = view.grow >> 4;
    if view.level < minimum {
        return BelowOriginalLevel;
    }
    if previous_stage + 1 != stage {
        return WrongPriorStage;
    }
    if !matches!(
        (branch, view.job, view.career),
        (1..=5, _, CareerObservation::VerifiedOrdinaryClassChange)
            | (0, 9 | 10, CareerObservation::VerifiedOriginalExternalCareer)
    ) {
        return NoVerifiedCareer;
    }
    let Ok(profile) = raw_awakening_profile(view.job, branch, stage) else {
        return UnknownOriginalProfile;
    };
    if view.level < profile.raw_min_level {
        return BelowOriginalLevel;
    }
    if stage == 2 {
        let Ok(first) = raw_awakening_profile(view.job, branch, 1) else {
            return NoVerifiedFirstAwakening;
        };
        if !first.routes.is_some_and(|routes| {
            routes.iter().any(|route| {
                route
                    .last()
                    .is_some_and(|terminal| view.completed.contains(terminal))
            })
        }) {
            return NoVerifiedFirstAwakening;
        }
    }
    // Original awakening ticket excludes the Northmyre story terminal,
    // and never marks an already-completed terminal a second time.
    if !profile.routes.is_some_and(|routes| {
        routes.iter().any(|route| {
            route.last().is_some_and(|terminal| {
                !northmyre_choice(*terminal) && !view.completed.contains(terminal)
            })
        })
    }) {
        return NoIndependentUncompletedRoute;
    }
    SourceFieldsPresent
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_eight_user_products_remain_detached_missing_catalogs() {
        assert_eq!(specification(498000001), Some(Product::Starter));
        assert_eq!(specification(498000002), Some(Product::OrdinaryQuestCoupon));
        assert_eq!(
            specification(498000003),
            Some(Product::AchievementTitleCoupon)
        );
        assert_eq!(specification(498000004), Some(Product::LeftSlot));
        assert_eq!(
            slot_rule(Product::LeftSlot),
            Some(SlotRule {
                level: 60,
                bit: 1,
                quests: [674, 649]
            })
        );
        assert_eq!(specification(498000005), Some(Product::RightSlot));
        assert_eq!(
            slot_rule(Product::RightSlot),
            Some(SlotRule {
                level: 65,
                bit: 2,
                quests: [675, 650]
            })
        );
        assert_eq!(specification(498000006), Some(Product::Level86));
        assert_eq!(specification(498000007), Some(Product::FirstAwakening));
        assert_eq!(
            awakening_rule(Product::FirstAwakening),
            Some(AwakeningRule {
                level: 50,
                stage: 1
            })
        );
        assert_eq!(specification(498000008), Some(Product::SecondAwakening));
        assert_eq!(
            awakening_rule(Product::SecondAwakening),
            Some(AwakeningRule {
                level: 75,
                stage: 2
            })
        );
        for item in 498000001..=498000008 {
            assert_eq!(specification(item).unwrap().item_id(), item);
        }
        assert_eq!(specification(498000000), None);
        assert_eq!(specification(498000009), None);
        assert_eq!(specification(10303917), None); // existing source, not a new custom ID
        assert_eq!(
            missing_payload(Product::Starter),
            Some(MissingPayload::StarterItems15)
        );
        assert_eq!(
            missing_payload(Product::OrdinaryQuestCoupon),
            Some(MissingPayload::OrdinaryQuestWhitelist671)
        );
        assert_eq!(
            missing_payload(Product::AchievementTitleCoupon),
            Some(MissingPayload::AchievementTitleWhitelist208)
        );
        assert_eq!(
            (
                STARTER_COUNT,
                STARTER_TOTAL_ITEMS,
                STARTER_RENTAL_GEAR_COUNT
            ),
            (1, 15, 11)
        );
        assert_eq!(
            (
                STARTER_GEAR_MIN_LEVEL,
                STARTER_GEAR_RENTAL_DAYS,
                STARTER_CONTAINER_DAYS
            ),
            (85, 30, 15)
        );
        assert_eq!(STARTER_PRESERVE, ["pet", "title", "costume", "emblem"]);
        assert_eq!(
            STARTER_EXCLUDE,
            [
                "water",
                "otherworld_fragments",
                "upper_crystals_and_related_orbs",
                "tp_reset"
            ]
        );
        assert_eq!(
            (ORDINARY_WHITELIST_COUNT, ACHIEVEMENT_WHITELIST_COUNT),
            (671, 208)
        );
        assert_eq!(GENERAL_COUPON_REWARDS, (false, false, false));
        assert_eq!(
            (GENERAL_COUPON_REQUIRES_NO_REISSUE, GENERAL_COUPON_REWARDS),
            (true, (false, false, false))
        );
        assert_eq!(
            GENERAL_COUPON_EXCLUDED_CLASSES,
            ["awakening", "class_change", "skill", "equipment_slot"]
        );
        for q in [649, 650, 674, 675, 2635, 2636, 60001, 60012] {
            assert!(known_excluded_from_general_coupon(q));
        }
        // Neither an adjacent nor a completed quest is a whitelist inclusion.
        assert!(!known_excluded_from_general_coupon(60000));
        assert_eq!(
            missing_payload(Product::OrdinaryQuestCoupon),
            Some(MissingPayload::OrdinaryQuestWhitelist671)
        );
    }

    #[test]
    fn starter_first_genuine_completion_only_and_receipt_still_required() {
        use ReceiptPresence::*;
        use StarterObservation::*;
        assert_eq!(observe_starter(&[], ConfirmedAbsent), AwaitOriginal3145);
        assert_eq!(observe_starter(&[3145], Unknown), UnknownReceipt);
        assert_eq!(observe_starter(&[3145], ConfirmedPresent), AlreadyIssued);
        assert_eq!(
            observe_starter(&[3145], ConfirmedAbsent),
            PayloadMissing(MissingPayload::StarterItems15)
        );
    }

    #[test]
    fn source_slot_level_chain_terminal_and_bit_only_no_ear_product() {
        use SlotObservation::*;
        let left = specification(498000004).unwrap();
        let right = specification(498000005).unwrap();
        assert_eq!(observe_slot(left, 59, 0, &[]), BelowOriginalLevel);
        assert_eq!(observe_slot(left, 101, 0, &[]), InvalidOriginalLevel);
        assert_eq!(observe_slot(left, 60, 0, &[674]), SourceFieldsPresent);
        assert_eq!(observe_slot(left, 60, 0, &[649]), AlreadyCompleted);
        assert_eq!(observe_slot(left, 60, 1, &[]), AlreadyCompleted);
        assert_eq!(observe_slot(right, 64, 1, &[]), BelowOriginalLevel);
        assert_eq!(observe_slot(right, 65, 1, &[675]), SourceFieldsPresent);
        assert_eq!(observe_slot(right, 65, 0, &[650]), AlreadyCompleted);
        assert_eq!(observe_slot(right, 65, 2, &[]), AlreadyCompleted);
        assert_eq!(observe_slot(Product::Level86, 86, 0, &[]), NotSlotProduct);
    }

    #[test]
    fn fixed_cn100_curve_at_86_not_historical_86_experience() {
        use Level86Observation::*;
        assert_eq!(experience_for_level(85), Ok(693742695));
        assert_eq!(source_level86_experience(), Ok(821159015));
        assert_eq!(experience_for_level(87), Ok(1026701515));
        assert_eq!(observe_level86(85, 821159014), BelowCap);
        assert_eq!(observe_level86(86, 821159015), AtOrAboveCapNoConsumption);
        assert_eq!(observe_level86(87, 1026701515), AtOrAboveCapNoConsumption);
        assert_eq!(observe_level86(86, 1), InconsistentOriginalPair);
    }

    #[test]
    fn level86_product_exact_target_is_unchanged_when_release_or_qualification_advances() {
        use ContentStage::{Level86, Level90};
        use Level86TargetError as E;
        use Level86TargetProjection as P;
        let target = source_level86_experience().unwrap();
        assert_eq!(target, 821159015);
        let released90 = StageLaunch::Staged {
            release_highest: Level90,
        };
        let released86 = StageLaunch::Staged {
            release_highest: Level86,
        };
        let at85 = experience_for_level(85).unwrap();
        let expected = compare_level86_product_target(released86, Some(Level86), 85, at85).unwrap();
        assert_eq!(
            compare_level86_product_target(released90, Some(Level86), 85, at85),
            Ok(expected)
        );
        assert_eq!(
            compare_level86_product_target(released86, Some(Level90), 85, at85),
            Ok(expected)
        );
        assert_eq!(
            compare_level86_product_target(released90, Some(Level90), 85, at85),
            Ok(expected)
        );
        let P::ExactTarget(plan) = expected else {
            panic!("exact target");
        };
        assert_eq!(plan.original.applied_character_exp, target - at85);
        assert_eq!(plan.original.after.level(), 86);
        assert_eq!(plan.original.after.total_exp(), target);
        assert_eq!(plan.discarded_at_stage_cap, 0);
        assert_eq!(
            compare_level86_product_target(released90, Some(Level90), 86, target),
            Ok(P::AtOrAboveTargetNoConsumption)
        );
        let higher = experience_for_level(90).unwrap();
        assert_eq!(
            compare_level86_product_target(released90, Some(Level90), 90, higher),
            Ok(P::AtOrAboveTargetNoConsumption)
        );
        assert_eq!(
            compare_level86_product_target(released86, Some(Level86), 86, target + 1),
            Err(E::Stage(LaunchExperienceDeferred::ExistingBeyondLimit))
        );
        assert_eq!(
            compare_level86_product_target(released90, None, 85, at85),
            Err(E::Stage(LaunchExperienceDeferred::MissingQualification))
        );
        assert_eq!(
            compare_level86_product_target(StageLaunch::Legacy, None, 85, at85),
            Err(E::HistoricalUnchanged)
        );
        assert_eq!(
            compare_level86_product_target(released90, Some(Level90), 86, 0),
            Err(E::InconsistentOriginalPair)
        );
    }

    #[test]
    fn awakening_original_job_branch_stage_terminal_and_level_boundaries() {
        use AwakeningObservation::*;
        use CareerObservation::*;
        assert_eq!(
            (AWAKENING_COUNT, AWAKENING_ACCOUNT_BOUND, AWAKENING_EXPIRY),
            (1, true, None)
        );
        let first = specification(498000007).unwrap();
        let second = specification(498000008).unwrap();
        let knight = AwakeningView {
            job: 2,
            grow: 1,
            level: 50,
            career: VerifiedOrdinaryClassChange,
            completed: &[],
        };
        assert_eq!(observe_awakening(first, knight), SourceFieldsPresent);
        assert_eq!(
            observe_awakening(
                first,
                AwakeningView {
                    level: 49,
                    ..knight
                }
            ),
            BelowOriginalLevel
        );
        assert_eq!(
            observe_awakening(
                first,
                AwakeningView {
                    grow: 0x11,
                    ..knight
                }
            ),
            WrongPriorStage
        );
        assert_eq!(
            observe_awakening(
                first,
                AwakeningView {
                    career: Unverified,
                    ..knight
                }
            ),
            NoVerifiedCareer
        );
        assert_eq!(
            observe_awakening(
                first,
                AwakeningView {
                    completed: &[933],
                    ..knight
                }
            ),
            NoIndependentUncompletedRoute
        );
        let prior = AwakeningView {
            grow: 0x11,
            level: 75,
            completed: &[933],
            ..knight
        };
        assert_eq!(observe_awakening(second, prior), SourceFieldsPresent);
        assert_eq!(
            observe_awakening(second, AwakeningView { level: 74, ..prior }),
            BelowOriginalLevel
        );
        assert_eq!(
            observe_awakening(
                second,
                AwakeningView {
                    completed: &[],
                    ..prior
                }
            ),
            NoVerifiedFirstAwakening
        );
        assert_eq!(
            observe_awakening(
                second,
                AwakeningView {
                    completed: &[933, 4993],
                    ..prior
                }
            ),
            NoIndependentUncompletedRoute
        );
        let external = AwakeningView {
            job: 9,
            grow: 0,
            level: 50,
            career: VerifiedOriginalExternalCareer,
            completed: &[],
        };
        assert_eq!(observe_awakening(first, external), SourceFieldsPresent);
        assert_eq!(
            observe_awakening(
                first,
                AwakeningView {
                    career: VerifiedOrdinaryClassChange,
                    ..external
                }
            ),
            NoVerifiedCareer
        );
        assert_eq!(
            observe_awakening(
                second,
                AwakeningView {
                    grow: 0x10,
                    level: 75,
                    completed: &[2680],
                    ..external
                }
            ),
            SourceFieldsPresent
        );
        assert_eq!(
            observe_awakening(first, AwakeningView { job: 2, ..external }),
            NoVerifiedCareer
        );
        assert_eq!(
            observe_awakening(
                first,
                AwakeningView {
                    job: 4,
                    grow: 5,
                    career: VerifiedOrdinaryClassChange,
                    ..external
                }
            ),
            NoIndependentUncompletedRoute
        );
    }
}
