//! Offline non-raid projection shape audit only. This module intentionally
//! accepts a separately prepared projection, not the original full resource.
//! No authority, receipt, account state, stage transition, item grant, SQL,
//! config installation or runtime caller. A valid declaration is not proof
//! of a real account, real equipment, or actual qualification.
use dof100_domain::content_stage::ContentStage;
use serde::Deserialize;
use std::collections::BTreeSet;

const MAX_BYTES: usize = 65_536;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AuditError {
    TooLarge,
    Malformed,
    Invariant,
}

// Only aggregate shape counts are returned; no identifiers or source table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AuditSummary {
    pub(crate) tiers: usize,
    pub(crate) nonraid_task_links: usize,
    pub(crate) equipment_rows: usize,
    pub(crate) distinct_slots_per_tier: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Projection {
    schema_version: u32,
    tiers: Vec<Tier>,
    inheritance: Inheritance,
    equipment_policy: EquipmentPolicy,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tier {
    stage: u8,
    next_stage: u8,
    fame_threshold: u32,
    tasks: Tasks,
    items: Vec<Item>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tasks {
    first: u32,
    parallel_parent: u32,
    equipment: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Item {
    id: u32,
    slot: String,
    quantity: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Inheritance {
    all_existing_and_future_characters: bool,
    repeat_quest_chain_for_each_character: bool,
    // This is a statement of product intent in the file, never an admission
    // credential or an entitlement observation.
    grants_stage_admission: bool,
    auto_level_up: bool,
    copies_equipment: bool,
    repeats_one_time_rewards: bool,
    original_character_level_requirements_preserved: bool,
}

impl Inheritance {
    fn consistent(&self) -> bool {
        self.all_existing_and_future_characters
            && !self.repeat_quest_chain_for_each_character
            && self.grants_stage_admission
            && !self.auto_level_up
            && !self.copies_equipment
            && !self.repeats_one_time_rewards
            && self.original_character_level_requirements_preserved
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct EquipmentPolicy {
    real_consumption: bool,
    enhancement_amplification_enchant_required: bool,
    job_restriction: bool,
    equipped_items_directly_consumable: bool,
    locked_items_directly_consumable: bool,
    item_names_used_as_identity: bool,
    other_same_name_variants_eligible: bool,
    equipment_and_progress_update_atomic: bool,
    completed_first_step_reverted_after_recycling: bool,
    cross_character_inventory_aggregation: bool,
    partial_handover: bool,
}

impl EquipmentPolicy {
    fn consistent(&self) -> bool {
        self.real_consumption
            && !self.enhancement_amplification_enchant_required
            && !self.job_restriction
            && !self.equipped_items_directly_consumable
            && !self.locked_items_directly_consumable
            && !self.item_names_used_as_identity
            && !self.other_same_name_variants_eligible
            && self.equipment_and_progress_update_atomic
            && !self.completed_first_step_reverted_after_recycling
            && !self.cross_character_inventory_aggregation
            && !self.partial_handover
    }
}

fn slot_shape(value: &str) -> bool {
    let mut bytes = value.bytes();
    (1..=32).contains(&value.len())
        && bytes
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Strict shape and internal consistency of a bounded non-raid projection.
/// The actual identifiers, thresholds and exact task mapping must be checked
/// separately against independently reviewed private data. This function
/// deliberately has no path/DB/config-loading access and returns counts only.
pub(crate) fn audit_nonraid_projection(raw: &[u8]) -> Result<AuditSummary, AuditError> {
    if raw.len() > MAX_BYTES {
        return Err(AuditError::TooLarge);
    }
    let p: Projection = serde_json::from_slice(raw).map_err(|_| AuditError::Malformed)?;
    if p.schema_version != 1
        || p.tiers.len() != 2
        || !p.inheritance.consistent()
        || !p.equipment_policy.consistent()
    {
        return Err(AuditError::Invariant);
    }
    let expected = [
        (ContentStage::Level86, ContentStage::Level90),
        (ContentStage::Level90, ContentStage::Level95),
    ];
    let mut task_ids = BTreeSet::new();
    let mut item_ids = BTreeSet::new();
    let mut first_slots: Option<BTreeSet<&str>> = None;
    let mut previous_fame = 0;
    for (tier, (stage, next)) in p.tiers.iter().zip(expected) {
        if ContentStage::try_from(tier.stage).ok() != Some(stage)
            || ContentStage::try_from(tier.next_stage).ok() != Some(next)
            || tier.fame_threshold <= previous_fame
            || tier.items.len() != 5
        {
            return Err(AuditError::Invariant);
        }
        previous_fame = tier.fame_threshold;
        for id in [
            tier.tasks.first,
            tier.tasks.parallel_parent,
            tier.tasks.equipment,
        ] {
            if id == 0 || !task_ids.insert(id) {
                return Err(AuditError::Invariant);
            }
        }
        let mut slots = BTreeSet::new();
        for item in &tier.items {
            if item.id == 0
                || !item_ids.insert(item.id)
                || item.quantity != 1
                || !slot_shape(&item.slot)
                || !slots.insert(item.slot.as_str())
            {
                return Err(AuditError::Invariant);
            }
        }
        if let Some(first) = &first_slots {
            if first != &slots {
                return Err(AuditError::Invariant);
            }
        } else {
            first_slots = Some(slots);
        }
    }
    Ok(AuditSummary {
        tiers: p.tiers.len(),
        nonraid_task_links: task_ids.len(),
        equipment_rows: item_ids.len(),
        distinct_slots_per_tier: first_slots.map_or(0, |slots| slots.len()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    // Synthetic format numbers only, deliberately not a source configuration.
    fn fixture() -> Value {
        let tiers: Vec<_> = [(86, 90, 100, 1000), (90, 95, 200, 2000)]
            .into_iter()
            .map(|(stage, next, fame, offset)| {
                let items: Vec<_> = (0..5)
                    .map(|i| json!({"id":offset+10+i,"slot":format!("part_{i}"),"quantity":1}))
                    .collect();
                json!({"stage":stage,"next_stage":next,"fame_threshold":fame,
                    "tasks":{"first":offset+1,"parallel_parent":offset+2,"equipment":offset+3},
                    "items":items})
            })
            .collect();
        json!({
            "schema_version":1,"tiers":tiers,
            "inheritance":{
                "allExistingAndFutureCharacters":true,"repeatQuestChainForEachCharacter":false,
                "grantsStageAdmission":true,"autoLevelUp":false,"copiesEquipment":false,
                "repeatsOneTimeRewards":false,"originalCharacterLevelRequirementsPreserved":true
            },
            "equipment_policy":{
                "realConsumption":true,"enhancementAmplificationEnchantRequired":false,
                "jobRestriction":false,"equippedItemsDirectlyConsumable":false,
                "lockedItemsDirectlyConsumable":false,"itemNamesUsedAsIdentity":false,
                "otherSameNameVariantsEligible":false,"equipmentAndProgressUpdateAtomic":true,
                "completedFirstStepRevertedAfterRecycling":false,
                "crossCharacterInventoryAggregation":false,"partialHandover":false
            }
        })
    }

    fn audit(value: &Value) -> Result<AuditSummary, AuditError> {
        audit_nonraid_projection(&serde_json::to_vec(value).unwrap())
    }

    #[test]
    fn synthetic_shape_returns_only_counts() {
        assert_eq!(
            audit(&fixture()),
            Ok(AuditSummary {
                tiers: 2,
                nonraid_task_links: 6,
                equipment_rows: 10,
                distinct_slots_per_tier: 5,
            })
        );
    }

    #[test]
    fn malformed_or_inconsistent_projection_is_rejected() {
        for variant in 0..12 {
            let mut v = fixture();
            match variant {
                0 => v["schema_version"] = json!(true),
                1 => v["tiers"][0]["fame_threshold"] = json!(0),
                2 => v["tiers"][0]["tasks"]["equipment"] = json!(1001),
                3 => v["tiers"][1]["items"][0]["id"] = json!(1010),
                4 => v["tiers"][0]["items"][0]["quantity"] = json!(true),
                5 => v["tiers"][1]["items"][0]["slot"] = json!("other"),
                6 => v["inheritance"]["autoLevelUp"] = json!(true),
                7 => v["equipment_policy"]["partialHandover"] = json!(true),
                8 => v["unexpected"] = json!(true),
                9 => v["tiers"][0]["next_stage"] = json!(95),
                10 => v["tiers"][1]["fame_threshold"] = json!(100),
                _ => v["tiers"][0]["items"][0]["slot"] = json!("1bad"),
            }
            assert!(audit(&v).is_err());
        }
        assert_eq!(
            audit_nonraid_projection(br#"{"schema_version":1,"schema_version":1}"#),
            Err(AuditError::Malformed)
        );
        assert_eq!(
            audit_nonraid_projection(&vec![b' '; MAX_BYTES + 1]),
            Err(AuditError::TooLarge)
        );
    }
}
