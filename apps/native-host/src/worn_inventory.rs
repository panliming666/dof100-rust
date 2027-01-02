//! Native ordinary worn-equipment inventory, distinct from actor appearance.
use crate::{
    inventory::apply_seal,
    pet_inventory::{pet_worn_rows, read_pets},
    repair_catalog::max_durability,
    roster::equipment_for_client,
    store::{CharacterRecord, StoreError},
};
use dof100_domain::native_durability_display::{
    ObservedCurrentDurability, ObservedDurabilityDisplay, observe_durability_display,
};
use dof100_wire::InventoryRow153;
use serde_json::Value;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub(crate) fn internal_slot(actor: u8) -> u8 {
    match actor {
        12 => 11,
        15 => 12,
        14 => 13,
        18 => 14,
        16 => 15,
        17 => 16,
        13 => 17,
        22 => 18,
        23 => 19,
        25 => 20,
        19 => 21,
        20 => 22,
        21 => 23,
        11 => 24,
        24 => 25,
        _ => actor,
    }
}
fn row153(state: &Value, actor: u8, internal: u8, item: u32) -> Result<[u8; 153], StoreError> {
    let mut row = InventoryRow153 {
        slot: u16::from(actor),
        template: if item == 0 {
            u32::MAX
        } else {
            crate::starter86::client_template(i64::from(item)) as u32
        },
        quantity: if item > 0 && internal == 32 {
            999999998
        } else {
            u32::from(item > 0)
        },
        attributes: [0; 143],
    };
    if item > 0 {
        let canonical = 65536 + i32::from(internal);
        if internal != 32 && !apply_seal(&mut row.attributes, state, canonical) {
            apply_seal(&mut row.attributes, state, i32::from(internal));
        }
        let maximum = max_durability(item)?;
        let recorded = crate::personal_cargo::durability_at(state, canonical);
        let current = observe_durability_display(ObservedDurabilityDisplay {
            item_template: Some(i64::from(item)),
            template_display: Some(u16::from_le_bytes([row.attributes[1], row.attributes[2]])),
            maximum: Some(i32::from(maximum)),
            current: Some(recorded.map_or(
                ObservedCurrentDurability::KnownAbsent,
                ObservedCurrentDurability::Recorded,
            )),
        })
        .map_or_else(
            // The typed source helper excludes out-of-i32 template IDs.
            // Preserve the exact previous display for these legacy rows.
            |_| {
                recorded
                    .unwrap_or(i32::from(maximum))
                    .min(i32::from(maximum)) as u16
            },
            |display| display.display_value,
        );
        row.attributes[1..3].copy_from_slice(&current.to_le_bytes());
    }
    Ok(row.encode())
}
pub(crate) fn worn_update(
    state: &Value,
    actor: u8,
    internal: u8,
    item: u32,
) -> Result<Vec<u8>, StoreError> {
    let mut body = vec![3, 1, 0];
    body.extend(row153(state, actor, internal, item)?);
    crate::craft::NativeCraftView::read(state)?.project_packet(0, 14, &mut body)?;
    Ok(body)
}
pub fn ordinary_worn13_and_weapon14(
    row: &CharacterRecord,
    now: i64,
) -> Result<(Vec<u8>, Vec<u8>), StoreError> {
    Ok((ordinary_worn13(row, now)?, ordinary_weapon14(row, now)?))
}
pub(crate) fn ordinary_worn13(row: &CharacterRecord, now: i64) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let mut equipment = equipment_for_client(&state, now)?
        .into_iter()
        .filter(|&(slot, _)| internal_slot(slot) >= 11 && internal_slot(slot) != 24)
        .collect::<Vec<_>>();
    equipment.sort_by_key(|&(slot, _)| slot);
    let pets = read_pets(row)?;
    let flags = state
        .get("ex_equip_slot_stat")
        .map_or(Some(0), Value::as_i64)
        .ok_or_else(invalid)?;
    let pet_rows = pet_worn_rows(&pets, flags & 32 != 0)?;
    let talismans = crate::medal_rune::worn_rows(&state)?;
    let mut out = vec![3];
    out.extend(
        u16::try_from(equipment.len() + pet_rows.len() + talismans.len())
            .map_err(|_| invalid())?
            .to_le_bytes(),
    );
    for &(actor, item) in &equipment {
        out.extend(row153(&state, actor, internal_slot(actor), item)?);
    }
    for talisman in talismans {
        out.extend(talisman);
    }
    for pet in pet_rows {
        out.extend(pet);
    }
    crate::craft::NativeCraftView::read(&state)?.project_packet(0, 13, &mut out)?;
    Ok(out)
}
pub(crate) fn ordinary_weapon14(row: &CharacterRecord, now: i64) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let equipment = equipment_for_client(&state, now)?;
    let weapon = equipment
        .iter()
        .find(|&&(actor, _)| actor == 12)
        .map_or(0, |&(_, item)| item);
    let mut update = vec![3, 1, 0];
    update.extend(row153(&state, 12, 11, weapon)?);
    let craft = crate::craft::NativeCraftView::read(&state)?;
    craft.project_packet(0, 14, &mut update)?;
    Ok(update)
}

#[cfg(test)]
mod worn_source_durability_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn existing_worn_reader_uses_shared_durability_without_changing_row_or_state() {
        let item = 400080187u32; // fixed source earned coat, detached display inputs
        let maximum = max_durability(item).unwrap();
        assert_eq!(maximum, 40);
        for (state, expected) in [
            (json!({}), 40u16),
            (json!({"durability":{"65549":17}}), 17),
            (json!({"durability":{"65549":0}}), 0),
            (json!({"durability":{"65549":100}}), 40),
            (json!({"durability":{"65549":-1}}), 40),
        ] {
            let original = state.clone();
            let mut attributes = [0; 143];
            attributes[1..3].copy_from_slice(&expected.to_le_bytes());
            let expected_row = InventoryRow153 {
                slot: 14,
                template: item,
                quantity: 1,
                attributes,
            }
            .encode();
            assert_eq!(row153(&state, 14, 13, item).unwrap(), expected_row);
            assert_eq!(state, original);
        }
        for (item, template, quantity) in [(0, u32::MAX, 0), (u32::MAX, u32::MAX, 1)] {
            let state = json!({"durability":{"65549":17}});
            let original = state.clone();
            let expected_row = InventoryRow153 {
                slot: 14,
                template,
                quantity,
                attributes: [0; 143],
            }
            .encode();
            assert_eq!(row153(&state, 14, 13, item).unwrap(), expected_row);
            assert_eq!(state, original);
        }
    }
}
