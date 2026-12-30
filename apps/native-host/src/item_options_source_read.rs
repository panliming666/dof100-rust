//! G041: fixed original public static metadata, not an equipment action or
//! native editing/issuance capability. No actor, database or runtime.
use crate::store::StoreError;
use dof100_domain::{
    native_level100_nonweapon_metadata as high, native_low_nonweapon_metadata as low,
    native_medal_metadata as medal,
    native_weapon_grade_100_101::original_weapon_grade_100_101_metadata,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceItemOptions {
    item_id: u32,
    /// Original CharStore.ItemOptions canEdit only; never native authority.
    #[serde(rename = "canEdit")]
    source_can_edit: bool,
    slot: u8,
    max_level: u8,
    attributes: [&'static str; 5],
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct KnownEquipment {
    equipment: Vec<u32>,
}

/// Exact finite public source matrix from #585. Do not use the original
/// generic ID fallback or offer any unverified metadata entry.
fn source_slot(item: u32) -> Result<u8, StoreError> {
    let invalid = || StoreError::InvalidRecord;
    match item {
        101011020 => original_weapon_grade_100_101_metadata(item)
            .filter(|row| row.template == item && row.level == 100)
            .map(|_| 11)
            .ok_or_else(invalid),
        10193 => low::metadata(0, item)
            .filter(|row| row.source_slot == 13)
            .map(|row| row.source_slot)
            .ok_or_else(invalid),
        // This fixed actual source title was independently checked through
        // GiftCatalog.IsTitle; existing static equipment membership must
        // still exist. No generic title inference or equipment permission.
        2681077 => {
            let catalog: KnownEquipment = serde_json::from_str(include_str!(
                "../resources/native-entry/mailbox-item-kinds.json"
            ))
            .map_err(|_| invalid())?;
            catalog
                .equipment
                .contains(&item)
                .then_some(17)
                .ok_or_else(invalid)
        }
        // Source WornSlotForEquipment prioritizes actual medal Flags
        // membership, not the flag's boolean value.
        100380017 => medal::metadata(item).map(|_| 32).ok_or_else(invalid),
        _ => {
            let expected = match item {
                100160672 => 12,
                100060745 => 13,
                100210696 => 14,
                100110732 => 15,
                100260712 => 16,
                100345233 => 18,
                100353394 => 19,
                100390321 => 20,
                100301117 => 21,
                100312827 => 22,
                100322706 => 23,
                _ => return Err(invalid()),
            };
            high::metadata(item)
                .filter(|row| row.source_slot == expected)
                .map(|row| row.source_slot)
                .ok_or_else(invalid)
        }
    }
}

pub fn read(item_id: u32) -> Result<SourceItemOptions, StoreError> {
    let slot = source_slot(item_id)?;
    Ok(SourceItemOptions {
        item_id,
        source_can_edit: matches!(slot,11..=16|18..=23),
        slot,
        max_level: 31,
        attributes: ["强化", "力量", "智力", "体力", "精神"],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn exact_known_source_static_subset_not_edit_or_issue_authority() {
        let expected = [
            (101011020, 11),
            (100160672, 12),
            (100060745, 13),
            (100210696, 14),
            (100110732, 15),
            (100260712, 16),
            (2681077, 17),
            (100345233, 18),
            (100353394, 19),
            (100390321, 20),
            (100301117, 21),
            (100312827, 22),
            (100322706, 23),
            (100380017, 32),
            (10193, 13),
        ];
        for (item, slot) in expected {
            assert_eq!(
                serde_json::to_value(read(item).unwrap()).unwrap(),
                json!({
                    "itemId":item,"canEdit":matches!(slot,11..=16|18..=23),"slot":slot,
                    "maxLevel":31,"attributes":["强化","力量","智力","体力","精神"]
                })
            );
        }
        // A real nearby source equipment ID is still outside the verified
        // fixed subset; do not infer a result from its decimal digits.
        for item in [0, 1, 10194, 100060746, u32::MAX] {
            assert!(read(item).is_err());
        }
    }
}
