//! Two original level-85 nested choices; every reward is its own gear copy.
use crate::{
    dark_remodel::{GiftPlan, Reward},
    store::{CharacterRecord, StoreError},
};
use serde::Deserialize;
use std::{collections::BTreeSet, sync::OnceLock};
mod service;
pub use crate::dark_remodel::{Outcome, publish};
pub use crate::selection_gift::Context;
pub use service::{execute, recognizes};
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct OptionRule {
    category: u8,
    color: u8,
    item: i64,
    count: i64,
    declared: String,
    rarity: u8,
    durability: u16,
    voucher_days: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BoxRule {
    r#box: i64,
    auto_open_seal: bool,
    r#type: String,
    minimum: String,
    maximum: String,
    selection_count: String,
    options: Vec<OptionRule>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    assembly_sha256: String,
    source_sha256: String,
    boxes: Vec<BoxRule>,
}
fn boxes() -> Result<&'static [BoxRule], StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    let data = DATA
        .get_or_init(|| {
            let data: Catalog = serde_json::from_str(include_str!(
                "../resources/native-entry/nested-selection-catalog.json"
            ))
            .map_err(|_| StoreError::InvalidRecord)?;
            let items: [&[i64]; 2] = [&[100312095, 100300212, 100321954], &[100343175, 100352106]];
            if data.schema != 1
                || data.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
                || data.assembly_sha256
                    != "05146a9e9e767a53fef809ceb43fafd24a27571b5d8a7da7b7d789a6decf98df"
                || data.source_sha256
                    != "ba6c88fc9845aa220833c88e4badade7c7356cbed2c773fc9b1cdefe2785987b"
                || data.boxes.len() != 2
                || data.boxes.iter().enumerate().any(|(index, row)| {
                    row.r#box != [10304375, 10304376][index]
                        || row.auto_open_seal
                        || row.r#type != "`[booster selection]` 0"
                        || row.minimum != "85"
                        || !row.maximum.is_empty()
                        || row.selection_count != "1"
                        || row.options.len() != items[index].len()
                        || row.options.iter().enumerate().any(|(at, option)| {
                            option.item != items[index][at]
                                || option.count != 1
                                || option.category != 0
                                || option.color != 0
                                || option.declared != "equipment"
                                || option.rarity != 4
                                || option.durability != 0
                                || option.voucher_days != 0
                        })
                })
            {
                return Err(StoreError::InvalidRecord);
            }
            Ok(data)
        })
        .as_ref()
        .map_err(|error| *error)?;
    Ok(&data.boxes)
}
pub fn parent(item: i64) -> bool {
    matches!(item, 10304375 | 10304376)
}
pub fn product(item: i64) -> bool {
    matches!(
        item,
        100312095 | 100300212 | 100321954 | 100343175 | 100352106
    )
}
/// Original Build/ReadSelection for the finite two-box family. Ordinary gear
/// never merges: each draw reserves an unlocked real position before commit.
pub fn plan(
    row: &CharacterRecord,
    body: &[u8],
    opcode: u16,
    now: i64,
) -> Result<Option<GiftPlan>, StoreError> {
    if opcode != 160 || row.level < 85 || body.len() != 14 || body[12] != 0 || body[13] != 0 {
        return Ok(None);
    }
    let amount = u32::from_le_bytes(body[2..6].try_into().unwrap());
    if !(1..=100).contains(&amount) {
        return Ok(None);
    }
    let slot = u16::from_le_bytes(body[..2].try_into().unwrap());
    let state = row.state()?;
    let mut inventory = crate::tutorial_flags::inventory(&state, now);
    let found = inventory
        .iter()
        .filter(|entry| entry.0 == i32::from(slot))
        .collect::<Vec<_>>();
    if found.len() != 1
        || found[0].2 < i64::from(amount)
        || crate::terranium_sale::locked_for_craft(&state, i32::from(slot))
    {
        return Ok(None);
    }
    let source = found[0].1;
    let item = i64::from(u32::from_le_bytes(body[8..12].try_into().unwrap()));
    let Some(rule) = boxes()?
        .iter()
        .find(|rule| rule.r#box == source)
        .and_then(|rule| {
            rule.options.iter().find(|option| {
                option.item == item && option.category == body[6] && option.color == body[7]
            })
        })
    else {
        return Ok(None);
    };
    let mut current = row.clone();
    for index in 0..amount {
        let Some(at) = inventory
            .iter()
            .position(|entry| entry.0 == i32::from(slot) && entry.1 == source)
        else {
            return Ok(None);
        };
        if inventory[at].2 == 1 {
            inventory.remove(at);
        } else {
            inventory[at].2 -= 1;
        }
        let used = inventory
            .iter()
            .map(|entry| entry.0)
            .collect::<BTreeSet<_>>();
        if used.len() != inventory.len() {
            return Ok(None);
        }
        let Some(target) = (9..=40 + crate::tutorial_flags::expansion(&state)).find(|slot| {
            !used.contains(slot) && !crate::terranium_sale::locked_for_craft(&state, *slot)
        }) else {
            return Ok(None);
        };
        inventory.push((target, rule.item, 1));
        if index + 1 < amount {
            let preview = crate::dark_remodel::preview_inventory(&current, &inventory, now)?;
            current.state_json = crate::source_state_json::state(&preview)?;
            inventory = crate::tutorial_flags::inventory(&preview, now);
        }
    }
    Ok(Some(GiftPlan {
        slot,
        source,
        open_count: amount,
        inventory,
        rewards: (0..amount)
            .map(|_| Reward {
                item: rule.item,
                count: 1,
                kind: "equipment".into(),
                model: 3,
                ability: 0,
                upgrade: 0,
                forge: 0,
            })
            .collect(),
        new_avatar_slots: Vec::new(),
    }))
}
pub fn received_candidate(
    row: &CharacterRecord,
    plan: &GiftPlan,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let preview = crate::dark_remodel::preview_inventory(row, &plan.inventory, now)?;
    crate::tutorial_flags::write_received_untimed(row, preview, &plan.inventory, now, |item| {
        product(item).then_some(0)
    })
}
