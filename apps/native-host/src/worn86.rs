//! Native combat effects come from worn records and PVF. This I-profile
//! subtotal never grants entry or rewards.
use crate::{
    arad_catalog::AradCatalog,
    craft::NativeCraftView,
    ordinary_gear_wear::{epic_meta, epic_sets},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use dof100_domain::{
    native_avatar_enchant_fame_source_lookup::observe_card_source_rule,
    native_enchant_fame_observation::{
        EnchantFameComponent, ObservedEnchantFame, ObservedEnchantLocation, ObservedModCardFame,
        observe_enchant_fame,
    },
    native_modeled_worn_equipment_subtotal::{ObservedBasis, select_observed_source_basis},
    native_worn_craft_display::observed_nonremodel_craft_fame,
    native_worn_fame_source_lookup::{
        PublicEquipmentMetadataObservation::KnownFd72Ordinary, observe_fixed_worn_source_fields,
    },
    native_worn_set_link_fame::{ObservedWornSetTemplate, observe_worn_set_link_fame},
};
use std::collections::BTreeSet;
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Worn86 {
    pub base_fame: i32,
    pub craft_fame: i32,
    pub enchant_fame: i32,
    pub set_link_fame: i32,
    pub active_sets: BTreeSet<u16>,
    pub collection_fame: i32,
    /// Slots with missing source data or unsupported additional contributions.
    pub incomplete_slots: BTreeSet<u8>,
}
/// Read a current owner's physical equipment and collection from one revision.
pub fn observe_worn86(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    current_owner: Option<bool>,
    now: i64,
) -> Result<Option<Worn86>, StoreError> {
    if !crate::campaign86::single_awakening() || snapshot.revision <= 0 || now <= 0 {
        return Ok(None);
    }
    let Some(bonus) =
        crate::collect_box::observe_existing_collect_box_bonus(snapshot, row, current_owner)?
    else {
        return Ok(None);
    };
    let mut result = equipment_projection(&row.state()?, now)?;
    result.collection_fame = bonus.fame;
    Ok(Some(result))
}
fn equipment_projection(state: &serde_json::Value, now: i64) -> Result<Worn86, StoreError> {
    let catalog = AradCatalog::pinned()?;
    let craft = NativeCraftView::read(state)?;
    let rules = crate::skill_switch_projection::SkillSwitchCatalog::pinned()?;
    let mut result = Worn86 {
        active_sets: epic_sets(state, now)?,
        ..Default::default()
    };
    let mut worn = Vec::new();
    for (slot, item) in crate::entry_actor::equipment(state, now)? {
        if !(11..=23).contains(&slot) {
            continue;
        }
        worn.push(ObservedWornSetTemplate {
            slot,
        template: crate::starter86::client_template(i64::from(item)) as u32,
        });
        let Some((required_level, rarity)) = epic_meta(item)
            .or_else(|| crate::reinforce_fixed::paid::gear_metadata(item))
            .filter(|m| m.0 == slot)
            .map(|(_, level, rarity)| (level, Some(rarity)))
            .or_else(|| {
                let rule = rules.known_equipment_rule(i64::from(item))?;
                if rule[0] != i32::from(slot) {
                    return None;
                }
                Some((u8::try_from(rule[1]).ok()?, None))
            })
        else {
            result.incomplete_slots.insert(slot);
            continue;
        };
        let Some(fields) = observe_fixed_worn_source_fields(
            KnownFd72Ordinary {
                item,
                internal_slot: slot,
                required_level,
            },
            Some(catalog.item_power(item)),
        ) else {
            result.incomplete_slots.insert(slot);
            continue;
        };
        match select_observed_source_basis(slot, fields).map_err(|_| StoreError::InvalidRecord)? {
            ObservedBasis::SourceExcluded => continue,
            ObservedBasis::SourceIncluded {
                basis: Some(base),
                extra: Some(extra),
            } => {
                result.base_fame += (base + extra).max(0);
                if base == 0 && extra == 0 {
                    result.incomplete_slots.insert(slot);
                }
            }
            _ => {
                result.incomplete_slots.insert(slot);
            }
        }
        let Some(c) = craft.states.get(&(65536 + i32::from(slot))) else {
            continue;
        };
        if c.item != i64::from(item) {
            result.incomplete_slots.insert(slot);
            continue;
        }
        if c.fusion.is_some()
            || c.emblems
                .as_ref()
                .is_some_and(|e| e.iter().any(|&i| i != 0))
            || !c.gems.is_empty()
        {
            result.incomplete_slots.insert(slot);
        }
        if c.upgrade != 0 || c.forge != 0 {
            match u8::try_from(c.upgrade).ok().and_then(|rank| {
                observed_nonremodel_craft_fame(slot, rarity?, c.r#type, rank, c.forge)
            }) {
                Some(value) => result.craft_fame += value as i32,
                None => {
                    result.incomplete_slots.insert(slot);
                }
            }
        }
        if c.enchant_card != 0 {
            let card = ObservedEnchantFame {
                location: if slot == 17 {
                    ObservedEnchantLocation::Title
                } else {
                    ObservedEnchantLocation::OrdinaryEquipment
                },
                card: c.enchant_card,
                stage: c.enchant_stage,
                original_rule: observe_card_source_rule(Some(c.enchant_card)),
                mod_fallback: ObservedModCardFame::Unknown,
                shown_equipment_card: Some(true),
            };
            match observe_enchant_fame(card) {
                EnchantFameComponent::Known {
                    fame,
                    missing_source: Some(false),
                } => result.enchant_fame += fame,
                _ => {
                    result.incomplete_slots.insert(slot);
                }
            }
        }
    }
    result.set_link_fame = i32::from(
        observe_worn_set_link_fame(Some(&worn))
            .ok_or(StoreError::InvalidRecord)?
            .link_fame_only,
    );
    Ok(result)
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    #[ignore = "requires I profile and private epic wear index"]
    fn worn_set_expiry_and_weapon_max() {
        let mut state = json!({"equipment":[[11,104000153],[13,100070158],[12,100170142],[15,100120151],[14,100220137],[16,100270134]],"equipment_craft":{"65547":{"Item":104000153,"Type":1,"Upgrade":12,"Forge":8,"Myth":""},"65549":{"Item":100070158,"GrowthUntil":2000000000,"Myth":""}}});
        let full = equipment_projection(&state, 1999999999).unwrap();
        assert_eq!(full.active_sets, BTreeSet::from([11469]));
        assert_eq!(full.craft_fame, 66);
        assert_eq!(full.set_link_fame, 0);
        state["equipment_craft"]["65547"]["Upgrade"] = json!(31);
        let partial = equipment_projection(&state, 2000000000).unwrap();
        assert!(partial.active_sets.is_empty());
        assert_eq!(partial.craft_fame, 157);
        assert!(full.base_fame >= partial.base_fame);
        state["equipment_craft"]["65547"]["Item"] = json!(12345);
        let mismatch = equipment_projection(&state, 2000000000).unwrap();
        assert_eq!(mismatch.craft_fame, 0);
        assert!(mismatch.incomplete_slots.contains(&11));
    }
}
