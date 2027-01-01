//! CAP-STG02 narrow current physical ordinary fame observation.
//! Source GrowthDungeons.Fame.cs + GrowthDungeons.Gear.Pvf.cs:
//! for these seven original starter/3145 item IDs only, direct and extra
//! Fame are zero and the source falls back to GearPower. The original
//! collection box contributes separately. No stage threshold is evaluated,
//! no inventory or score is written, and this is never an eligibility proof.
use crate::{
    arad_catalog::AradCatalog,
    collect_box::{ExistingCollectBoxBonus, observe_existing_collect_box_bonus},
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use dof100_domain::{
    native_modeled_worn_equipment_subtotal::{
        ObservedCraftSubtotal, ObservedLightSubtotal, ObservedSourceFameFields,
        ObservedWornSubtotalRow, observe_modeled_worn_equipment_subtotal,
        select_observed_source_basis,
    },
    native_secondary_weapon_fame_display::ObservedSecondaryWeapon,
};
use serde_json::Value;
use std::collections::BTreeSet;

const STARTER: [(u16, u32, i32); 6] = [
    (11, 101010912, 6),
    (12, 400180181, 2),
    (13, 400080184, 2),
    (14, 400230179, 2),
    (15, 400130181, 2),
    (16, 400280186, 2),
];
const EARNED_COAT: (u16, u32, i32) = (13, 400080187, 24);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ExistingNaturalCoatFame {
    pub equipment_fame: i32,
    pub collection_fame: i32,
    pub total_fame: i32,
}

fn original_points(slot: u16, item: u32) -> Option<i32> {
    STARTER
        .iter()
        .chain(std::iter::once(&EARNED_COAT))
        .find(|(part, template, _)| *part == slot && *template == item)
        .map(|(_, _, points)| *points)
}

// The seven independently source-verified plain templates above have
// observed zero direct/title/extra fields and known fallback power.
fn plain_worn_basis(slot: u16, points: i32) -> Result<ObservedWornSubtotalRow, StoreError> {
    let slot = u8::try_from(slot).map_err(|_| StoreError::InvalidRecord)?;
    let basis = select_observed_source_basis(
        slot,
        ObservedSourceFameFields {
            direct: Some(0),
            title: Some(0),
            fallback_power: Some(points),
            extra: Some(0),
        },
    )
    .map_err(|_| StoreError::InvalidRecord)?;
    Ok(ObservedWornSubtotalRow {
        slot,
        basis,
        craft: ObservedCraftSubtotal::KnownAbsent,
        light: ObservedLightSubtotal::KnownNotApplicable,
    })
}

fn plain_worn_subtotal(rows: &[ObservedWornSubtotalRow]) -> Result<Option<i32>, StoreError> {
    let subtotal =
        observe_modeled_worn_equipment_subtotal(rows, ObservedSecondaryWeapon::KnownAbsent)
            .map_err(|_| StoreError::InvalidRecord)?;
    if subtotal.unknown_components != 0 {
        return Ok(None);
    }
    let total =
        i32::try_from(subtotal.known_modeled_subtotal).map_err(|_| StoreError::InvalidRecord)?;
    Ok(Some(total))
}

fn absent_or_empty_object(state: &Value, field: &str) -> bool {
    state
        .get(field)
        .is_none_or(|v| v.is_null() || v.as_object().is_some_and(serde_json::Map::is_empty))
}

fn absent_or_empty_array(state: &Value, field: &str) -> bool {
    state
        .get(field)
        .is_none_or(|v| v.is_null() || v.as_array().is_some_and(Vec::is_empty))
}

/// Complete original fame only for the exact independently known ordinary
/// starter/earned-coat state. This read requires the exact same physical
/// role in an immutable current-owner snapshot. Unknown, malformed or
/// additional relevant source data is not treated as zero. An arbitrary
/// caller-supplied snapshot is not authentication or stage qualification.
pub fn observe_existing_natural_coat_fame(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    current_owner: Option<bool>,
) -> Result<Option<ExistingNaturalCoatFame>, StoreError> {
    if current_owner != Some(true)
        || row.id == 0
        || row.account_id.is_empty()
        || snapshot.revision <= 0
        || snapshot.account.id != row.account_id
        || row.job != 9
        || !(5..=100).contains(&row.level)
    {
        return Ok(None);
    }
    let mut matching = snapshot.characters.iter().filter(|r| r.id == row.id);
    if matching.next() != Some(row) || matching.next().is_some() {
        return Ok(None);
    }
    let state = row.state()?;
    if state
        .get("grow_type")
        .is_some_and(|v| v.as_i64() != Some(0))
        || state["tutorial_finished"] != true
        || state["completed_quests"] != serde_json::json!([3145])
        || state["accepted_quests"] != serde_json::json!([4873])
        || !["equipment_craft", "change_ability"]
            .iter()
            .all(|key| absent_or_empty_object(&state, key))
        || ![
            "worn_avatars",
            "pet_inventory",
            "worn_talisman",
            "talisman_inventory",
            "jade_inventory",
        ]
        .iter()
        .all(|key| absent_or_empty_array(&state, key))
    {
        return Ok(None);
    }

    let Some(equipment) = state.get("equipment").and_then(Value::as_array) else {
        return Ok(None);
    };
    if equipment.len() != STARTER.len() {
        return Ok(None);
    }
    let catalog = AradCatalog::pinned()?;
    let mut slots = BTreeSet::new();
    let mut observed_basis = Vec::with_capacity(STARTER.len());
    for entry in equipment {
        let Some(entry) = entry.as_array().filter(|v| v.len() == 2) else {
            return Ok(None);
        };
        let (Some(slot), Some(item)) = (
            entry[0].as_u64().and_then(|n| u16::try_from(n).ok()),
            entry[1].as_u64().and_then(|n| u32::try_from(n).ok()),
        ) else {
            return Ok(None);
        };
        let Some(points) = original_points(slot, item) else {
            return Ok(None);
        };
        if !slots.insert(slot) || catalog.item_power(item) != points {
            return Ok(None);
        }
        // All known source fields in this exact scope are complete; no
        // crafted, title, pet, jade, talisman, avatar, set or remodel bonus.
        observed_basis.push(plain_worn_basis(slot, points)?);
    }
    let Some(equipment_fame) = plain_worn_subtotal(&observed_basis)? else {
        return Ok(None);
    };
    let Some(box_bonus) = observe_existing_collect_box_bonus(snapshot, row, current_owner)? else {
        return Ok(None);
    };
    if box_bonus != ExistingCollectBoxBonus::default() {
        return Ok(None);
    }
    Ok(Some(ExistingNaturalCoatFame {
        equipment_fame,
        collection_fame: box_bonus.fame,
        total_fame: equipment_fame
            .checked_add(box_bonus.fame)
            .ok_or(StoreError::InvalidRecord)?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_original_plain_item_power_observation() {
        let catalog = AradCatalog::pinned().unwrap();
        for (slot, item, points) in STARTER.into_iter().chain([EARNED_COAT]) {
            assert_eq!(original_points(slot, item), Some(points));
            assert_eq!(catalog.item_power(item), points);
        }
        assert_eq!(STARTER.iter().map(|r| r.2).sum::<i32>(), 16);
        assert_eq!(16 - STARTER[2].2 + EARNED_COAT.2, 38);
        assert_eq!(original_points(12, EARNED_COAT.1), None);
        assert_eq!(original_points(13, 400080188), None);
    }

    #[test]
    fn guarded_plain_reader_reuses_shared_source_basis_and_subtotal() {
        // These are the exact fixed template observations already accepted
        // by the existing reader, not character or inventory fixtures.
        let mut rows: Vec<_> = STARTER
            .into_iter()
            .map(|(slot, _, points)| plain_worn_basis(slot, points).unwrap())
            .collect();
        assert_eq!(plain_worn_subtotal(&rows).unwrap(), Some(16));
        rows[2] = plain_worn_basis(EARNED_COAT.0, EARNED_COAT.2).unwrap();
        assert_eq!(plain_worn_subtotal(&rows).unwrap(), Some(38));
        rows[2].basis =
            dof100_domain::native_modeled_worn_equipment_subtotal::ObservedBasis::UnknownInclusion;
        assert_eq!(plain_worn_subtotal(&rows).unwrap(), None);
    }
}
