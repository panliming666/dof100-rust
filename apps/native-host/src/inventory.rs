use crate::{
    repair_catalog::max_durability,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use dof100_domain::native_shared_materials::SharedMaterialKind;
use dof100_wire::{InventoryRow153, MAX_FRAME_LENGTH, SERVER_HEADER_LENGTH};
use serde_json::{Value, json};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
/// Native account container 44. Recruitment, song, compass and festival
/// balances retain their original display positions and distinct item IDs.
pub fn arad_inventory_body(materials: &Value) -> Result<Vec<u8>, StoreError> {
    fn count(data: &Value, field: &str) -> Result<i32, StoreError> {
        if !data.is_object() {
            return Err(invalid());
        }
        data.get(field)
            .map_or(Some(0), Value::as_i64)
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(invalid)
    }
    const BASE: [(u32, &str); 10] = [
        (10319277, "EventTicket"),
        (10316892, "SpecialTicket"),
        (10316385, "Ticket"),
        (10316361, "Gem"),
        (10316410, "OtherGem"),
        (10308807, "Undying"),
        (490017334, "CompassA"),
        (490017335, "CompassS"),
        (490017336, "CompassSS"),
        (490017337, "CompassSSS"),
    ];
    const FESTIVAL: [(u32, &str); 16] = [
        (490025698, "Leaves"),
        (490025741, "Opal"),
        (490025742, "Emerald"),
        (490025743, "Topaz"),
        (490025744, "Sapphire"),
        (490025745, "Ruby"),
        (490025746, "Amethyst"),
        (490025758, "Diamond"),
        (490026073, "DanjinCoin"),
        (490020712, "PixelPieces"),
        (490022037, "AnniversarySeals"),
        (490023498, "ChaosSeals"),
        (490026238, "PandaCoin"),
        (490026239, "BambooCoin"),
        (490026290, "JarFragment"),
        (490026303, "SanctuaryMark"),
    ];
    let mut rows = Vec::new();
    for (id, field) in BASE {
        rows.push((id, count(materials, field)?));
    }
    let empty = serde_json::json!({});
    let festival = materials.get("Festival").unwrap_or(&empty);
    for (id, field) in FESTIVAL {
        rows.push((id, count(festival, field)?));
    }
    let owned = count(festival, "DestinyOwned")?;
    for i in 0..24 {
        rows.push((490023189 + i, i32::from(owned & (1 << i) != 0)));
    }
    for (id, field) in [
        (490710872, "WorldTreeFruit"),
        (490024517, "NeoEssence"),
        (490024518, "NeoFragments"),
    ] {
        rows.push((id, count(festival, field)?));
    }
    let mut out = vec![44, 0, 0];
    let mut count = 0u16;
    for (slot, (template, quantity)) in rows.into_iter().enumerate() {
        if quantity < 1 {
            continue;
        }
        out.extend(
            InventoryRow153 {
                slot: slot as u16,
                template,
                quantity: quantity as u32,
                attributes: [0; 143],
            }
            .encode(),
        );
        count += 1;
    }
    out[1..3].copy_from_slice(&count.to_le_bytes());
    Ok(out)
}
pub(crate) fn rows(state: &Value) -> Result<Vec<(i32, i64, i64)>, StoreError> {
    let Some(raw) = state.get("inventory") else {
        return Ok(Vec::new());
    };
    let raw = raw.as_array().ok_or_else(invalid)?;
    let mut result = Vec::new();
    for row in raw {
        let Some(cells) = row.as_array().filter(|r| r.len() == 3) else {
            return Err(invalid());
        };
        let slot = cells[0]
            .as_i64()
            .and_then(|v| i32::try_from(v).ok())
            .ok_or_else(invalid)?;
        let item = cells[1].as_i64().ok_or_else(invalid)?;
        let count = cells[2].as_i64().ok_or_else(invalid)?;
        if (slot >= 3 || slot == 1 && item == 1) && item > 0 && count > 0 {
            result.push((slot, item, count));
        }
    }
    Ok(result)
}
pub(crate) fn rows_at(state: &Value, now: i64) -> Result<Vec<(i32, i64, i64)>, StoreError> {
    Ok(rows(state)?
        .into_iter()
        .filter(|(slot, item, _)| {
            (*item < 100000000 || !crate::craft::growth_expired(state, *slot, *item, now))
                && crate::period_inventory::visible(state, *slot, *item, false, now)
        })
        .collect())
}
fn shared_index(item: i64) -> Option<usize> {
    SharedMaterialKind::ALL
        .iter()
        .position(|kind| i64::from(kind.item()) == item)
}
/// Original shared-material authority audit, distinct from item visibility.
/// A damaged expiry reader keeps an item, but cannot authorize a world write.
pub fn validate_fixed_slot_metadata(state: &Value) -> Result<(), StoreError> {
    for field in [
        "equipment_lock",
        "inventory_locks",
        "sort_lock",
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
    ] {
        if let Some(value) = state.get(field).filter(|v| !v.is_null()) {
            let map = value.as_object().ok_or_else(invalid)?;
            if map.keys().any(|k| {
                !k.is_empty()
                    && k.bytes().all(|b| b.is_ascii_digit())
                    && k.parse::<u16>().is_ok_and(|v| (363..=374).contains(&v))
            }) {
                return Err(invalid());
            }
        }
    }
    Ok(())
}
fn projected_inventory(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<Vec<(i32, i64, i64)>, StoreError> {
    if row.account_id != snapshot.account.id {
        return Err(invalid());
    }
    let state = row.state()?;
    let mut rows = rows_at(&state, now)?;
    if crate::legacy_fixed::eligible_row(snapshot, row)? {
        return Ok(rows);
    }
    let pool = snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(|v| v.get(&snapshot.account.id))
        .ok_or_else(invalid)?;
    let counts = pool
        .get("Counts")
        .and_then(Value::as_array)
        .filter(|v| v.len() == 12)
        .ok_or_else(invalid)?;
    if pool.get("Version").and_then(Value::as_u64) != Some(1)
        || pool
            .get("Revision")
            .and_then(Value::as_i64)
            .is_none_or(|n| n < 0)
    {
        return Err(invalid());
    }
    // Physical shared-material rows or fixed-cell attributes in current native
    // SQL need an explicit migration/audit. Never add the same amount twice.
    if rows
        .iter()
        .any(|&(slot, item, _)| (363..=374).contains(&slot) || shared_index(item).is_some())
    {
        return Err(invalid());
    }
    validate_fixed_slot_metadata(&state)?;
    for (index, count) in counts.iter().enumerate() {
        let count = count
            .as_i64()
            .filter(|&v| (0..=i64::from(i32::MAX)).contains(&v))
            .ok_or_else(invalid)?;
        if count > 0 {
            rows.push((
                363 + index as i32,
                i64::from(SharedMaterialKind::ALL[index].item()),
                count,
            ));
        }
    }
    Ok(rows)
}

pub(crate) fn apply_seal(attributes: &mut [u8; 143], state: &Value, slot: i32) -> bool {
    crate::personal_cargo::apply_slot_seal(attributes, state, slot)
}

/// Source CharRow holds a transient account-material view in memory. Keep
/// physical SQL untouched while giving quest readers the same GetInventory.
pub fn runtime_row(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<CharacterRecord, StoreError> {
    let inventory = projected_inventory(snapshot, row, now)?;
    let mut state = row.state()?;
    state
        .as_object_mut()
        .ok_or_else(invalid)?
        .insert("inventory".to_owned(), json!(inventory));
    let mut view = row.clone();
    view.state_json = state.to_string();
    Ok(view)
}

/// Source sends one bare UpdateItem14 per current quickbar row after N733.
/// No seal or current-durability map is supplied. For the original verified
/// ordinary item, source serialization still emits its catalog default.
/// The common craft projection remains the packet publisher's concern.
pub fn quickbar_updates(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<Vec<Vec<u8>>, StoreError> {
    let mut quick = projected_inventory(snapshot, row, now)?;
    quick.retain(|(slot, _, _)| (3..=8).contains(slot));
    quick.sort_by_key(|(slot, _, _)| *slot);
    Ok(quick
        .into_iter()
        .map(|(slot, item, count)| {
            let mut body = vec![0, 1, 0];
            let template = crate::starter86::client_template(item).clamp(0, i64::from(u32::MAX)) as u32;
            let mut attributes = [0; 143];
            // The fixed known ordinary singletons include the source-verified
            // starter and earned coats. This is not a
            // repair, a current durability read, or a movement/eligibility
            // check. Preserve this serializer's original Result on any
            // catalog lookup failure (the strict main bag already checks
            // its source catalog in both actual entry packet callers).
            if (matches!(item, 10401 | 400080184 | 400080187)
                || (item == 498100002 && crate::starter86::enabled()))
                && count == 1
                && let Ok(maximum) = max_durability(template)
            {
                attributes[1..3].copy_from_slice(&maximum.to_le_bytes());
            }
            body.extend(
                InventoryRow153 {
                    slot: slot as u16,
                    template,
                    quantity: count.clamp(0, i64::from(u32::MAX)) as u32,
                    attributes,
                }
                .encode(),
            );
            body
        })
        .collect())
}

/// Main N13 from the actual account pool and stored role, preserving the two
/// wallet rows and the source's 153-byte seal/durability field placement.
/// Periodic and expiring rows use the shared native read resolver; their
/// original records and receipt fields remain unchanged.
pub fn main_bag_body(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let mut inventory = projected_inventory(snapshot, row, now)?;
    let gold = state
        .get("gold")
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .max(0) as u32;
    let resurrection = inventory
        .iter()
        .filter(|&&(_, item, _)| item == 1)
        .try_fold(0i64, |sum, &(_, _, count)| sum.checked_add(count))
        .ok_or_else(invalid)?;
    inventory.retain(|&(_, item, _)| item != 1);
    inventory.sort_by_key(|&(slot, _, _)| slot);
    let mut result = vec![
        InventoryRow153 {
            slot: 0,
            template: 0,
            quantity: gold,
            attributes: [0; 143],
        },
        InventoryRow153 {
            slot: 1,
            template: 1,
            quantity: resurrection.clamp(0, i64::from(u32::MAX)) as u32,
            attributes: [0; 143],
        },
    ];
    for wallet in &mut result {
        apply_seal(&mut wallet.attributes, &state, i32::from(wallet.slot));
    }
    for (slot, item, count) in inventory {
        let template = crate::starter86::client_template(item).clamp(0, i64::from(u32::MAX)) as u32;
        let mut attributes = [0; 143];
        apply_seal(&mut attributes, &state, slot);
        let maximum = max_durability(template)?;
        if maximum > 0 {
            // Match the existing source dictionary reader used for cargo:
            // historical numeric keys and the already-read valid prefix.
            let current = crate::personal_cargo::durability_at(&state, slot)
                .unwrap_or(i32::from(maximum))
                .min(i32::from(maximum)) as u16;
            attributes[1..3].copy_from_slice(&current.to_le_bytes());
        }
        result.push(InventoryRow153 {
            slot: slot.clamp(0, i32::from(u16::MAX)) as u16,
            template,
            quantity: count.clamp(0, i64::from(u32::MAX)) as u32,
            attributes,
        });
    }
    let stage = state
        .get("inventory_expansion_stage")
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .clamp(0, 3) as u16;
    // The source's existing-state snapshot preserves stable same-slot rows.
    // MainBag13 is intentionally stricter for transactional wire contracts;
    // do not collapse legacy rows merely to satisfy its unique-slot model.
    let count = u16::try_from(result.len()).map_err(|_| invalid())?;
    let size = result
        .len()
        .checked_mul(153)
        .and_then(|n| n.checked_add(5))
        .filter(|n| *n <= MAX_FRAME_LENGTH - SERVER_HEADER_LENGTH)
        .ok_or_else(invalid)?;
    let mut body = Vec::with_capacity(size);
    body.push(0);
    body.extend((stage * 8).to_le_bytes());
    body.extend(count.to_le_bytes());
    for row in result {
        body.extend(row.encode());
    }
    crate::craft::NativeCraftView::read_display(&state)?.project_packet(0, 13, &mut body)?;
    Ok(body)
}

#[cfg(test)]
mod synthetic_fixed_projection_defense_test {
    use super::runtime_row;
    use crate::store::{AccountRecord, CharacterRecord, NativeAccountSnapshot, StoreError};
    use serde_json::json;
    use std::collections::BTreeMap;

    fn synthetic_snapshot() -> NativeAccountSnapshot {
        let character = CharacterRecord {
            id: 1,
            account_id: "synthetic-owner".into(),
            slot: 0,
            name: "Synthetic".into(),
            level: 1,
            job: 0,
            state_json: json!({"inventory": [], "synthetic_marker": true}).to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        };
        let mut counts = vec![0; 12];
        counts[0] = 1;
        NativeAccountSnapshot {
            revision: 1,
            globals: json!({
                "AccountFixedMaterials": {
                    "synthetic-owner": {"Version": 1, "Revision": 0, "Counts": counts}
                }
            }),
            account: AccountRecord {
                id: "synthetic-owner".into(),
                created: 0,
                password_hash: None,
                other: BTreeMap::new(),
            },
            characters: vec![character],
        }
    }

    // Fixed original ordinary reconciliation display, not repair or wear.
    // Existing UpdateItem14 has no supplied durability dictionary here:
    // source reports catalog maximum for a repairable quickbar item.
    #[test]
    fn ordinary_quickbar_reconcile_retains_original_default_durability() {
        let gear = 10401u32;
        let title = 400330062u32;
        let stock = 1107u32;
        let maximum = crate::repair_catalog::max_durability(gear).unwrap();
        assert_eq!(maximum, 33);
        assert_eq!(crate::repair_catalog::max_durability(title).unwrap(), 0);
        assert_eq!(crate::repair_catalog::max_durability(stock).unwrap(), 0);
        let mut digest = 14_695_981_039_346_656_037u64;
        for recorded in [None, Some(0), Some(maximum / 2)] {
            let mut snapshot = synthetic_snapshot();
            snapshot.globals["AccountFixedMaterials"]["synthetic-owner"]["Counts"] =
                json!(vec![0; 12]);
            let mut state = json!({
                "inventory_expansion_stage": 0,
                "inventory": [[8,stock,3],[3,gear,1],[65,stock,2],[4,title,1]]
            });
            if let Some(recorded) = recorded {
                state["durability"] = json!({"3": recorded});
            }
            snapshot.characters[0].state_json = state.to_string();
            let before = snapshot.clone();
            let row = &snapshot.characters[0];
            let quick = super::quickbar_updates(&snapshot, row, 0).unwrap();
            assert_eq!(quick.len(), 3);
            for (actual, (slot, item, count)) in
                quick
                    .iter()
                    .zip([(3u16, gear, 1u32), (4, title, 1), (8, stock, 3)])
            {
                assert_eq!(actual.len(), 156);
                assert_eq!(&actual[..3], &[0, 1, 0]);
                assert_eq!(u16::from_le_bytes(actual[3..5].try_into().unwrap()), slot);
                assert_eq!(u32::from_le_bytes(actual[5..9].try_into().unwrap()), item);
                assert_eq!(u32::from_le_bytes(actual[9..13].try_into().unwrap()), count);
                assert_eq!(
                    u16::from_le_bytes(actual[14..16].try_into().unwrap()),
                    if slot == 3 { maximum } else { 0 },
                    "source quickbar reconciliation uses original catalog default"
                );
                for b in actual {
                    digest = (digest ^ u64::from(*b)).wrapping_mul(1_099_511_628_211);
                }
            }
            assert_eq!(snapshot.characters, before.characters);
            assert_eq!(snapshot.globals, before.globals);
            assert_eq!(snapshot.revision, before.revision);
        }
        assert_eq!(digest, 0x75ea9c18903c1f39);
        println!(
            "NATIVE_ORDINARY_QUICKBAR_DISPLAY_PASS templates=3 cases=3 rows=9 repair-max={maximum} aggregate={digest:016x} writes=0"
        );
    }

    #[test]
    fn ordinary_known_coats_quickbar_default_does_not_replace_current_main_value() {
        // Fixed #801 ordinary starter/earned coat templates and fd72
        // RepairCatalog maximum=40. Detached display only: no real item,
        // movement, stored wear or repair. The source bare UpdateItem14
        // does not take the current durability dictionary.
        let coats = [400080184u32, 400080187];
        for coat in coats {
            assert_eq!(crate::repair_catalog::max_durability(coat).unwrap(), 40);
        }
        for (first, second) in [(None, None), (Some(0), Some(17)), (Some(25), Some(100))] {
            let mut snapshot = synthetic_snapshot();
            snapshot.globals["AccountFixedMaterials"]["synthetic-owner"]["Counts"] =
                json!(vec![0; 12]);
            let mut state = json!({
                "inventory_expansion_stage": 0,
                "inventory": [[4,coats[1],1],[3,coats[0],1]]
            });
            if let (Some(first), Some(second)) = (first, second) {
                state["durability"] = json!({"3":first,"4":second});
            }
            snapshot.characters[0].state_json = state.to_string();
            let before = snapshot.clone();
            let row = &snapshot.characters[0];
            let quick = super::quickbar_updates(&snapshot, row, 0).unwrap();
            let bag = super::main_bag_body(&snapshot, row, 0).unwrap();
            assert_eq!(quick.len(), 2);
            assert_eq!(bag.len(), 5 + 4 * 153);
            assert_eq!(&bag[..5], &[0, 0, 0, 4, 0]);
            for (index, coat) in coats.into_iter().enumerate() {
                let mut expected = vec![0u8; 156];
                expected[..3].copy_from_slice(&[0, 1, 0]);
                expected[3..5].copy_from_slice(&(3 + index as u16).to_le_bytes());
                expected[5..9].copy_from_slice(&coat.to_le_bytes());
                expected[9..13].copy_from_slice(&1u32.to_le_bytes());
                expected[14..16].copy_from_slice(&40u16.to_le_bytes());
                assert_eq!(quick[index], expected);
                let at = 5 + (index + 2) * 153;
                let current = [first, second][index].unwrap_or(40).min(40) as u16;
                expected[14..16].copy_from_slice(&current.to_le_bytes());
                assert_eq!(&bag[at..at + 153], &expected[3..]);
            }
            assert_eq!(snapshot.characters, before.characters);
            assert_eq!(snapshot.globals, before.globals);
            assert_eq!(snapshot.revision, before.revision);
        }
    }

    #[test]
    fn ordinary_quickbar_default_durability_keeps_strict_projection_boundaries() {
        let initial = synthetic_snapshot();
        let original = initial.clone();
        for inventory in [
            json!([[3, 10401, 1, "legacy"]]),
            json!([[3, "unsupported", 1]]),
            json!([[3, 10401, 1], [363, 10401, 1]]),
        ] {
            let mut snapshot = initial.clone();
            snapshot.characters[0].state_json = json!({"inventory": inventory}).to_string();
            let before = snapshot.clone();
            assert!(super::quickbar_updates(&snapshot, &snapshot.characters[0], 0).is_err());
            assert_eq!(snapshot.characters, before.characters);
            assert_eq!(snapshot.globals, before.globals);
            assert_eq!(snapshot.revision, before.revision);
        }
        let mut foreign = initial.characters[0].clone();
        foreign.account_id = "independent-owner".into();
        assert!(super::quickbar_updates(&initial, &foreign, 0).is_err());
        // Existing valid non-target rows have exactly the old zero-filled
        // image. No interpretation, eligibility or broader template change.
        let mut other = initial.clone();
        other.characters[0].state_json = json!({"inventory":[[3,10000,1],[4,10401,2]]}).to_string();
        let rows = super::quickbar_updates(&other, &other.characters[0], 0).unwrap();
        assert_eq!(rows.len(), 2);
        for body in rows {
            assert_eq!(body.len(), 156);
            assert!(body[13..].iter().all(|&byte| byte == 0));
        }
        assert_eq!(initial.characters, original.characters);
        assert_eq!(initial.globals, original.globals);
        assert_eq!(initial.revision, original.revision);
    }

    #[test]
    fn ordinary_display_reads_original_durability_dictionary_prefix() {
        // Pure existing-state display fixture; no storage or item creation.
        // This original catalog item is repairable (the test never uses it).
        let item = 10000u32;
        let maximum = crate::repair_catalog::max_durability(item).unwrap();
        assert!(maximum >= 10);
        for (durability, bag_expected, worn_expected) in [
            (json!({"9": 7, "65547": 6}), 7, 6),
            (json!({"9": 7, " 0009 ": 4, "+65547": 3}), 4, 3),
            (
                json!({"9": 7, "65547": 6, "10": 1.5, "0009": 2, "065547": 1}),
                7,
                6,
            ),
            (
                json!({"10": 2147483648i64, "9": 2, "65547": 3}),
                maximum,
                maximum,
            ),
            (
                json!({"9": 0, "65547": 0, "0009": -1, "+65547": null}),
                0,
                0,
            ),
            (json!({}), maximum, maximum),
        ] {
            let mut snapshot = synthetic_snapshot();
            let state = json!({
                "inventory": [[9, item, 1]],
                "equipment": [[11, item]],
                "durability": durability,
            });
            snapshot.characters[0].state_json = state.to_string();
            let before = snapshot.characters[0].clone();
            let globals = snapshot.globals.clone();
            let bag = super::main_bag_body(&snapshot, &before, 0).unwrap();
            let bag_row = bag[5..]
                .chunks_exact(153)
                .find(|row| u16::from_le_bytes([row[0], row[1]]) == 9)
                .unwrap();
            assert_eq!(u16::from_le_bytes([bag_row[11], bag_row[12]]), bag_expected);
            let worn = crate::worn_inventory::worn_update(&state, 12, 11, item).unwrap();
            assert_eq!(u16::from_le_bytes([worn[14], worn[15]]), worn_expected);
            assert_eq!(snapshot.characters[0], before);
            assert_eq!(snapshot.globals, globals);
        }
    }

    #[test]
    fn ordinary_bag_and_personal_display_use_source_change_ability_keys_only() {
        // Detached synthetic legacy display rows, not creation or eligibility.
        let item = 10000u32;
        let cases = [
            (json!({"9":[item,1],"131072":[item,2]}), 1u32, 2u32),
            (json!({"+0009 ":[item,3],"131072\0":[item,4]}), 3, 4),
            (json!({"\u{00a0}9":[item,5],"131072\0 ":[item,6]}), 0, 0),
            (
                json!({"9":[item,7],"131072":[item,8],"10":[item,4294967296u64],
                    "0009":[item,9],"+131072":[item,10]}),
                7,
                8,
            ),
            (
                json!({"9":[item,7],"131072":[item,8],"0009":[0,9],
                    "+131072":[item,0]}),
                7,
                8,
            ),
            (json!({"9":[item+1,1],"131072":[item+1,2]}), 0, 0),
        ];
        for (abilities, bag_expected, cargo_expected) in cases {
            let mut snapshot = synthetic_snapshot();
            let state = json!({
                "inventory": [[9,item,1]],
                "personal_cargo_items": [[0,item,1]],
                "durability": {"9":7,"131072":6},
                "equipment_craft": {"9":{"Item":item,"Upgrade":2},"131072":{"Item":item,"Upgrade":3}},
                "change_ability": abilities,
            });
            snapshot.characters[0].state_json = state.to_string();
            let original = snapshot.clone();
            let row = &snapshot.characters[0];
            let mutable_before = crate::craft::NativeCraftView::read(&state).unwrap();
            let old_read = serde_json::to_value(&mutable_before.abilities).unwrap();
            let mut baseline = state.clone();
            baseline.as_object_mut().unwrap().remove("change_ability");
            let mut baseline_snapshot = snapshot.clone();
            baseline_snapshot.characters[0].state_json = baseline.to_string();
            let bag = super::main_bag_body(&snapshot, row, 0).unwrap();
            let bag_baseline =
                super::main_bag_body(&baseline_snapshot, &baseline_snapshot.characters[0], 0)
                    .unwrap();
            let bag_row = bag[5..]
                .chunks_exact(153)
                .find(|r| u16::from_le_bytes([r[0], r[1]]) == 9)
                .unwrap();
            let bag_base = bag_baseline[5..]
                .chunks_exact(153)
                .find(|r| u16::from_le_bytes([r[0], r[1]]) == 9)
                .unwrap();
            let cargo = crate::personal_cargo::personal_cargo_body(row, 0).unwrap();
            let cargo_baseline =
                crate::personal_cargo::personal_cargo_body(&baseline_snapshot.characters[0], 0)
                    .unwrap();
            assert_eq!(cargo.len(), 159);
            let cargo_row = &cargo[5..158];
            let cargo_base = &cargo_baseline[5..158];
            for (actual, base, expected) in [
                (bag_row, bag_base, bag_expected),
                (cargo_row, cargo_base, cargo_expected),
            ] {
                assert_eq!(
                    u32::from_le_bytes(actual[144..148].try_into().unwrap()),
                    expected
                );
                assert_eq!(&actual[..144], &base[..144]);
                assert_eq!(&actual[148..], &base[148..]);
            }
            assert_eq!(
                serde_json::to_value(
                    &crate::craft::NativeCraftView::read(&state)
                        .unwrap()
                        .abilities
                )
                .unwrap(),
                old_read
            );
            assert_eq!(snapshot.characters, original.characters);
            assert_eq!(snapshot.globals, original.globals);
            assert_eq!(snapshot.revision, original.revision);
        }
    }

    #[test]
    fn repeated_physical_read_is_stable_and_logical_reprojection_is_rejected() {
        let snapshot = synthetic_snapshot();
        let physical = snapshot.characters[0].clone();
        let globals = snapshot.globals.clone();
        let first = runtime_row(&snapshot, &physical, 0).unwrap();
        let second = runtime_row(&snapshot, &physical, 0).unwrap();
        assert_eq!(first, second);
        assert_ne!(first, physical);
        assert_eq!(
            first.state().unwrap()["inventory"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert!(matches!(
            runtime_row(&snapshot, &first, 0),
            Err(StoreError::InvalidRecord)
        ));
        assert_eq!(snapshot.characters[0], physical);
        assert_eq!(snapshot.globals, globals);
    }

    #[test]
    fn foreign_owner_cannot_read_shared_projection() {
        let snapshot = synthetic_snapshot();
        let mut foreign = snapshot.characters[0].clone();
        foreign.account_id = "synthetic-other".into();
        assert!(matches!(
            runtime_row(&snapshot, &foreign, 0),
            Err(StoreError::InvalidRecord)
        ));
    }

    #[test]
    fn malformed_shared_pool_or_fixed_metadata_remains_rejected() {
        let initial = synthetic_snapshot();
        for field in ["Counts", "Version", "Revision"] {
            let mut snapshot = initial.clone();
            let pool = &mut snapshot.globals["AccountFixedMaterials"]["synthetic-owner"];
            pool[field] = match field {
                "Counts" => json!([0, 0]),
                "Version" => json!(0),
                _ => json!(-1),
            };
            assert!(matches!(
                runtime_row(&snapshot, &snapshot.characters[0], 0),
                Err(StoreError::InvalidRecord)
            ));
        }
        let mut negative = initial.clone();
        negative.globals["AccountFixedMaterials"]["synthetic-owner"]["Counts"][0] = json!(-1);
        assert!(matches!(
            runtime_row(&negative, &negative.characters[0], 0),
            Err(StoreError::InvalidRecord)
        ));

        let mut invalid_row = initial.characters[0].clone();
        invalid_row.state_json = json!({
            "inventory": [],
            "equipment_lock": {"363": true}
        })
        .to_string();
        assert!(matches!(
            runtime_row(&initial, &invalid_row, 0),
            Err(StoreError::InvalidRecord)
        ));
    }
}
