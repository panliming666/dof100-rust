//! Detached structural inspection of the new starter policy header.
//! The declared number of pools is not a reward graph. No receipt,
//! item, expiry, inventory, authorization, or stage state is created here.
use dof100_domain::native_stage_starter_product_spec::{
    Product, STARTER_CONTAINER_DAYS, STARTER_GEAR_RENTAL_DAYS, STARTER_QUEST, STARTER_TOTAL_ITEMS,
};
use serde::{Deserialize, Deserializer, de};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

const MAX_INPUT_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StarterHeaderError {
    InputTooLarge,
    InvalidStructure,
    UnsupportedVersionOrProduct,
    InvalidStarterPolicy,
    InvalidExclusionList,
    UnsupportedSiblingStructure,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MissingStarterEvidence {
    /// Actual ordered bundle and nested/random choice graph.
    RewardGraph,
    /// Binding of each actual container and each actual resulting item.
    RewardBinding,
    /// Explicit start event and immutable original deadline for each instance.
    RentalStartLifecycle,
}

/// Metadata observation only; it cannot be passed to a reward writer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StarterHeaderObservation {
    pub declared_pool_count: usize,
    pub declared_exclusion_count: usize,
    pub equipment_rental_days: u8,
    pub box_rental_days: u8,
    pub missing: [MissingStarterEvidence; 3],
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Header {
    version: u32,
    level_cap: u8,
    starter_quest: u32,
    starter_gift: u32,
    claim_scope: String,
    never_set_account_stage_unlock: bool,
    no_repeated_starter_claim_or_reward_replay: bool,
    rental_equipment_days: u8,
    rental_box_days: u8,
    source_code_modified: bool,
    rental_expiry_must_persist_across_relog_and_storage: bool,
    prevent_rental_gear_becoming_permanent_through_craft_upgrade_or_inheritance: bool,
    starter_reward_bundle_all_pools_guaranteed: bool,
    transactional_consume_and_grant: bool,
    no_automatic_retroactive_old_character_compensation: bool,
    starter_reward_pools: usize,
    excluded_reward_ids: Vec<u32>,
    exclusion_includes_all_nested_and_random_rewards: bool,
    #[serde(flatten)]
    siblings: BTreeMap<String, Value>,
}

// serde_json maps otherwise accept a repeated arbitrary key with last-wins
// semantics. Inspect all root keys before typed header parsing; nested
// sibling semantics remain the responsibility of their separate inspectors.
struct UniqueRoot;
impl<'de> Deserialize<'de> for UniqueRoot {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct RootVisitor;
        impl<'de> de::Visitor<'de> for RootVisitor {
            type Value = UniqueRoot;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("unique starter policy object")
            }

            fn visit_map<M: de::MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut seen = BTreeSet::new();
                while let Some(key) = map.next_key::<String>()? {
                    if !seen.insert(key) {
                        return Err(de::Error::custom("duplicate root field"));
                    }
                    map.next_value::<de::IgnoredAny>()?;
                }
                Ok(UniqueRoot)
            }
        }
        deserializer.deserialize_map(RootVisitor)
    }
}

fn sibling_structure(siblings: &BTreeMap<String, Value>) -> bool {
    // The separate coupon/capsule/awakening/supply inspectors own their
    // contents. This header only admits the observed envelope shape and
    // leaves all their business semantics unresolved by this function.
    siblings.len() == 8
        && ["capsule", "coupons", "awakeningRuntimeRules", "abyssSupply"]
            .iter()
            .all(|key| siblings.get(*key).is_some_and(Value::is_object))
        && siblings
            .get("protectedQuestIds")
            .is_some_and(Value::is_array)
        && siblings.get("runtimeFilter").is_some_and(Value::is_string)
        && [
            "excludeAllCustomStageQuests",
            "leftRightUnlockMustPersistSlotFlag",
        ]
        .iter()
        .all(|key| siblings.get(*key).is_some_and(Value::is_boolean))
}

/// Validate the supplied JSON header only. Unknown envelope shape, missing
/// fields, duplicate typed fields, invalid types or contradictory declared
/// policy fail closed. No error contains private configuration data.
/// Successfully observing this header always leaves the three actual
/// payload/binding/clock-start requirements unresolved.
pub fn inspect_starter_header(input: &str) -> Result<StarterHeaderObservation, StarterHeaderError> {
    use StarterHeaderError::*;
    if input.len() > MAX_INPUT_BYTES {
        return Err(InputTooLarge);
    }
    serde_json::from_str::<UniqueRoot>(input).map_err(|_| InvalidStructure)?;
    let h: Header = serde_json::from_str(input).map_err(|_| InvalidStructure)?;
    if h.version != 2
        || h.level_cap != 86
        || h.starter_quest != STARTER_QUEST
        || h.starter_gift != Product::Starter.item_id()
    {
        return Err(UnsupportedVersionOrProduct);
    }
    if h.claim_scope != "once_per_character"
        || h.source_code_modified
        || h.starter_reward_pools != STARTER_TOTAL_ITEMS
        || h.rental_equipment_days != STARTER_GEAR_RENTAL_DAYS
        || h.rental_box_days != STARTER_CONTAINER_DAYS
        || !h.never_set_account_stage_unlock
        || !h.no_repeated_starter_claim_or_reward_replay
        || !h.rental_expiry_must_persist_across_relog_and_storage
        || !h.prevent_rental_gear_becoming_permanent_through_craft_upgrade_or_inheritance
        || !h.starter_reward_bundle_all_pools_guaranteed
        || !h.transactional_consume_and_grant
        || !h.no_automatic_retroactive_old_character_compensation
        || !h.exclusion_includes_all_nested_and_random_rewards
    {
        return Err(InvalidStarterPolicy);
    }
    let mut unique = BTreeSet::new();
    if h.excluded_reward_ids.is_empty()
        || h.excluded_reward_ids
            .iter()
            .any(|&id| id == 0 || !unique.insert(id))
    {
        return Err(InvalidExclusionList);
    }
    if !sibling_structure(&h.siblings) {
        return Err(UnsupportedSiblingStructure);
    }
    Ok(StarterHeaderObservation {
        declared_pool_count: h.starter_reward_pools,
        declared_exclusion_count: unique.len(),
        equipment_rental_days: h.rental_equipment_days,
        box_rental_days: h.rental_box_days,
        missing: [
            MissingStarterEvidence::RewardGraph,
            MissingStarterEvidence::RewardBinding,
            MissingStarterEvidence::RentalStartLifecycle,
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // Only a generic structural header with two fictitious exclusions,
    // never an item bundle, actual catalogue or role eligibility fixture.
    fn header() -> Value {
        json!({
            "version": 2, "levelCap": 86, "starterQuest": STARTER_QUEST,
            "starterGift": Product::Starter.item_id(), "claimScope": "once_per_character",
            "neverSetAccountStageUnlock": true, "noRepeatedStarterClaimOrRewardReplay": true,
            "rentalEquipmentDays": STARTER_GEAR_RENTAL_DAYS,
            "rentalBoxDays": STARTER_CONTAINER_DAYS, "sourceCodeModified": false,
            "rentalExpiryMustPersistAcrossRelogAndStorage": true,
            "preventRentalGearBecomingPermanentThroughCraftUpgradeOrInheritance": true,
            "starterRewardBundleAllPoolsGuaranteed": true, "transactionalConsumeAndGrant": true,
            "noAutomaticRetroactiveOldCharacterCompensation": true,
            "starterRewardPools": STARTER_TOTAL_ITEMS, "excludedRewardIds": [101, 102],
            "exclusionIncludesAllNestedAndRandomRewards": true,
            "capsule": {}, "coupons": {}, "protectedQuestIds": [], "runtimeFilter": "example",
            "excludeAllCustomStageQuests": true, "leftRightUnlockMustPersistSlotFlag": true,
            "awakeningRuntimeRules": {}, "abyssSupply": {}
        })
    }

    #[test]
    fn declared_header_never_confers_actual_payload_or_deadline() {
        let observed = inspect_starter_header(&header().to_string()).unwrap();
        assert_eq!(observed.declared_pool_count, 15);
        assert_eq!(observed.declared_exclusion_count, 2);
        assert_eq!(
            (observed.equipment_rental_days, observed.box_rental_days),
            (30, 15)
        );
        assert_eq!(
            observed.missing,
            [
                MissingStarterEvidence::RewardGraph,
                MissingStarterEvidence::RewardBinding,
                MissingStarterEvidence::RentalStartLifecycle
            ]
        );
    }

    #[test]
    fn rejects_incomplete_malformed_and_contradictory_header() {
        use StarterHeaderError::*;
        for (key, value) in [
            ("starterRewardPools", json!(14)),
            ("rentalEquipmentDays", json!(15)),
            ("rentalBoxDays", json!(30)),
            ("sourceCodeModified", json!(true)),
            ("neverSetAccountStageUnlock", json!(false)),
            ("starterRewardBundleAllPoolsGuaranteed", json!(false)),
            ("noRepeatedStarterClaimOrRewardReplay", json!(false)),
            ("transactionalConsumeAndGrant", json!(false)),
            ("exclusionIncludesAllNestedAndRandomRewards", json!(false)),
            ("rentalExpiryMustPersistAcrossRelogAndStorage", json!(false)),
            (
                "preventRentalGearBecomingPermanentThroughCraftUpgradeOrInheritance",
                json!(false),
            ),
            (
                "noAutomaticRetroactiveOldCharacterCompensation",
                json!(false),
            ),
        ] {
            let mut example = header();
            example[key] = value;
            assert_eq!(
                inspect_starter_header(&example.to_string()),
                Err(InvalidStarterPolicy)
            );
        }
        for value in [json!([101, 101]), json!([]), json!([0, 101])] {
            let mut example = header();
            example["excludedRewardIds"] = value;
            assert_eq!(
                inspect_starter_header(&example.to_string()),
                Err(InvalidExclusionList)
            );
        }
        let mut example = header();
        example.as_object_mut().unwrap().remove("rentalBoxDays");
        assert_eq!(
            inspect_starter_header(&example.to_string()),
            Err(InvalidStructure)
        );
        let mut example = header();
        example["starterRewardPools"] = json!([101, 102]);
        assert_eq!(
            inspect_starter_header(&example.to_string()),
            Err(InvalidStructure)
        );
        let mut example = header();
        example["levelCap"] = json!(90);
        assert_eq!(
            inspect_starter_header(&example.to_string()),
            Err(UnsupportedVersionOrProduct)
        );
        let mut example = header();
        example["unknownGraph"] = json!([]);
        assert_eq!(
            inspect_starter_header(&example.to_string()),
            Err(UnsupportedSiblingStructure)
        );
        let duplicate = header()
            .to_string()
            .replacen("{", "{\"rentalBoxDays\":15,", 1);
        assert_eq!(inspect_starter_header(&duplicate), Err(InvalidStructure));
        let duplicate_sibling = header().to_string().replacen("{", "{\"coupons\":{},", 1);
        assert_eq!(
            inspect_starter_header(&duplicate_sibling),
            Err(InvalidStructure)
        );
    }
}
