//! Original pet inventory rows, details and worn placeholders.
use crate::store::{CharacterRecord, StoreError};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_wire::InventoryRow153;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct PetItem {
    pub slot: i32,
    pub item: u32,
    pub serial: u32,
    #[serde(default)]
    pub name: String,
    #[serde(default = "one")]
    pub level: u8,
    #[serde(default)]
    pub exp: u32,
    #[serde(default = "hundred")]
    pub satiety: u8,
    #[serde(default)]
    pub enchant_card: u32,
    #[serde(default)]
    pub enchant_stage: u8,
}
fn one() -> u8 {
    1
}
fn hundred() -> u8 {
    100
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub fn read_pets(row: &CharacterRecord) -> Result<Vec<PetItem>, StoreError> {
    row.state()?
        .get("pet_inventory")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value(v.clone()).map_err(|_| invalid()))
        .transpose()
        .map(Option::unwrap_or_default)
}
pub(crate) fn actor_rows(pets: &[PetItem]) -> Result<Vec<Vec<u8>>, StoreError> {
    let mut out = Vec::new();
    for (key, slot) in [(1000, 26), (1001, 33)] {
        let mut found = pets.iter().filter(|p| p.slot == key);
        if let Some(p) = found.next() {
            let mut bytes = include_bytes!("../resources/native-entry/PetActor119.bin").to_vec();
            bytes[0] = slot;
            bytes[1..5].copy_from_slice(&p.item.to_le_bytes());
            bytes[5..9].copy_from_slice(&p.serial.to_le_bytes());
            bytes[13..17].copy_from_slice(&p.enchant_card.to_le_bytes());
            bytes[17] = p.enchant_stage;
            bytes[30..34].fill(255);
            out.push(bytes);
        }
        if found.next().is_some() {
            return Err(invalid());
        }
    }
    Ok(out)
}
pub(crate) fn scene(bytes: &mut Vec<u8>, pets: &[PetItem]) -> Result<(), StoreError> {
    let mut main = pets.iter().filter(|p| p.slot == 1000);
    let Some(pet) = main.next() else {
        return Ok(());
    };
    if main.next().is_some() {
        return Err(invalid());
    }
    let mut skins = pets.iter().filter(|p| p.slot == 1001);
    let visual = skins.next().unwrap_or(pet);
    if skins.next().is_some() {
        return Err(invalid());
    }
    let rows =
        151 + u32::from_le_bytes(bytes[147..151].try_into().map_err(|_| invalid())?) as usize + 6;
    let aura = rows + 9 * 25 + 12;
    if aura + 4 > bytes.len() {
        return Err(invalid());
    }
    let tail = rows
        + 350
        + if u32::from_le_bytes(bytes[aura..aura + 4].try_into().map_err(|_| invalid())?) > 0 {
            4
        } else {
            0
        };
    let at = tail + 34;
    if at + 9 > bytes.len() || bytes[at + 4..at + 8] != [0; 4] {
        return Err(invalid());
    }
    bytes[at..at + 4].copy_from_slice(&visual.item.to_le_bytes());
    bytes[at + 8] = 1;
    let name = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| invalid())?
        .encode_text(&pet.name)
        .map_err(|_| invalid())?;
    if !name.is_empty() && name.len() <= 30 {
        bytes[at + 4..at + 8].copy_from_slice(&(name.len() as u32).to_le_bytes());
        bytes.splice(at + 8..at + 8, name);
    }
    Ok(())
}
fn creature(slot: i32) -> bool {
    matches!(slot, 0..=159 | 1000 | 1001)
}
fn artifact(slot: i32) -> bool {
    matches!(slot,160..=215|1027..=1029)
}
fn core(pet: &PetItem, slot: i32) -> [u8; 153] {
    let mut row = InventoryRow153 {
        slot: slot as u16,
        template: pet.item,
        quantity: if artifact(pet.slot) { 1 } else { pet.serial },
        attributes: [0; 143],
    }
    .encode();
    if creature(pet.slot) {
        row[22..26].fill(255);
        row[14..18].copy_from_slice(&pet.enchant_card.to_le_bytes());
        row[18] = pet.enchant_stage;
    }
    row
}
pub fn pet_bag_body(pets: &[PetItem]) -> Result<Vec<u8>, StoreError> {
    let rows = pets
        .iter()
        .filter(|p| p.slot < 1000 && p.slot != 1001)
        .collect::<Vec<_>>();
    let mut out = vec![7];
    out.extend(
        u16::try_from(rows.len())
            .map_err(|_| invalid())?
            .to_le_bytes(),
    );
    for pet in rows {
        out.extend(core(pet, pet.slot));
    }
    Ok(out)
}
pub fn pet_details_body(pets: &[PetItem]) -> Result<Vec<u8>, StoreError> {
    let rows = pets.iter().filter(|p| creature(p.slot)).collect::<Vec<_>>();
    if rows.len() > 255 {
        return Err(invalid());
    }
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| invalid())?;
    let mut out = vec![rows.len() as u8];
    for pet in rows {
        out.extend(pet.serial.to_le_bytes());
        out.extend([pet.satiety, 0]);
        out.extend(pet.exp.to_le_bytes());
        out.push(pet.level);
        let name = codec.encode_text(&pet.name).map_err(|_| invalid())?;
        out.extend(
            i32::try_from(name.len())
                .map_err(|_| invalid())?
                .to_le_bytes(),
        );
        out.extend(name);
        out.push(0);
    }
    Ok(out)
}
pub(crate) fn pet_worn_rows(
    pets: &[PetItem],
    skin_unlocked: bool,
) -> Result<Vec<[u8; 153]>, StoreError> {
    let mut out = Vec::new();
    fn selected(pets: &[PetItem], key: i32, slot: u16) -> Result<[u8; 153], StoreError> {
        let mut found = pets.iter().filter(|p| p.slot == key);
        let result = found
            .next()
            .map(|pet| core(pet, i32::from(slot)))
            .unwrap_or_else(|| InventoryRow153::cleared(slot).encode());
        if found.next().is_some() {
            return Err(invalid());
        }
        Ok(result)
    }
    out.push(selected(pets, 1000, 26)?);
    let mut artifacts = pets
        .iter()
        .filter(|p| (1027..=1029).contains(&p.slot))
        .collect::<Vec<_>>();
    artifacts.sort_by_key(|p| p.slot);
    for pet in artifacts {
        out.push(core(pet, pet.slot - 1000));
    }
    if skin_unlocked {
        out.push(selected(pets, 1001, 33)?);
    }
    Ok(out)
}

// Fixed-source detached display observation only; no CharacterRecord,
// persisted pet inventory, current role, item acquisition, or use.
#[cfg(test)]
mod core_display_tests {
    use super::*;

    #[test]
    fn original_detached_pet_core_display_matrix() {
        // Same seven original source-proven ordinary display arguments.
        let shapes = [
            (0, 63000, 101, 0),
            (159, 63000, 102, 10006119),
            (1000, 63000, 103, 10006119),
            (162, 2747170, 701, 0),
            (1028, 2747170, 702, 0),
            (216, 24, 1, 0),
            (271, 25, 7, 0),
        ];
        let make = |i: usize| {
            let (slot, item, serial, enchant_card) = shapes[i];
            PetItem {
                slot,
                item,
                serial,
                enchant_card,
                name: String::new(),
                level: 1,
                exp: 0,
                satiety: 100,
                enchant_stage: 0,
            }
        };
        let quantity = [101, 102, 103, 1, 1, 1, 7];
        let (mut creatures, mut artifacts, mut food) = (0, 0, 0);
        let mut hash = 14695981039346656037u64;
        let mut digest = |bytes: &[u8]| {
            for &byte in bytes {
                hash = (hash ^ u64::from(byte)).wrapping_mul(1099511628211);
            }
        };
        for (i, &expected_quantity) in quantity.iter().enumerate() {
            let p = make(i);
            let row = core(&p, p.slot);
            assert_eq!(row.len(), 153);
            assert_eq!(
                u16::from_le_bytes(row[..2].try_into().unwrap()),
                p.slot as u16
            );
            assert_eq!(u32::from_le_bytes(row[2..6].try_into().unwrap()), p.item);
            assert_eq!(
                u32::from_le_bytes(row[6..10].try_into().unwrap()),
                expected_quantity
            );
            let card = u32::from_le_bytes(row[14..18].try_into().unwrap());
            let terminal = u32::from_le_bytes(row[22..26].try_into().unwrap());
            if creature(p.slot) {
                assert_eq!(
                    (card, row[18], terminal),
                    (p.enchant_card, p.enchant_stage, u32::MAX)
                );
                creatures += 1;
            } else {
                assert_eq!((card, row[18], terminal), (0, 0, 0));
                if artifact(p.slot) {
                    artifacts += 1;
                } else {
                    assert!((216..=271).contains(&p.slot));
                    food += 1;
                }
            }
            assert_eq!((p.slot, p.item, p.serial, p.enchant_card), shapes[i]);
            digest(&row);
        }
        let detached_display: Vec<_> = [6, 2, 3, 0, 4, 5, 1].into_iter().map(make).collect();
        let bag = pet_bag_body(&detached_display).unwrap();
        assert_eq!(bag.len(), 3 + 5 * 153);
        assert_eq!(&bag[..3], &[7, 5, 0]);
        for (row, i) in bag[3..].chunks_exact(153).zip([6, 3, 0, 5, 1]) {
            let p = make(i);
            assert_eq!(row, core(&p, p.slot));
        }
        for (p, i) in detached_display.iter().zip([6, 2, 3, 0, 4, 5, 1]) {
            assert_eq!((p.slot, p.item, p.serial, p.enchant_card), shapes[i]);
        }
        digest(&bag);
        let empty = pet_bag_body(&[]).unwrap();
        assert_eq!(empty, [7, 0, 0]);
        digest(&empty);
        assert_eq!((creatures, artifacts, food), (3, 2, 2));
        assert_eq!(hash, 0xc4fcd1aaec53f35a);
    }

    #[test]
    fn original_detached_ordinary_pet_worn_details_matrix() {
        // Source-known ordinary display arguments only. No real pet, role,
        // growth, equipment change, ownership or skin entitlement.
        let make = |i| {
            let (slot, item, serial, name, level, exp, satiety, enchant_card) = match i {
                0 => (1000, 63000, 101, "小龙", 3, 33, 77, 10006119),
                1 => (159, 63000, 102, "", 1, 0, 100, 0),
                2 => (1027, 2747155, 701, "", 1, 0, 100, 0),
                3 => (1028, 2747170, 702, "", 1, 0, 100, 0),
                4 => (1029, 2747185, 703, "", 1, 0, 100, 0),
                5 => (162, 2747170, 704, "", 1, 0, 100, 0),
                6 => (216, 24, 7, "", 1, 0, 100, 0),
                _ => unreachable!(),
            };
            PetItem {
                slot,
                item,
                serial,
                name: name.into(),
                level,
                exp,
                satiety,
                enchant_card,
                enchant_stage: 0,
            }
        };
        type DisplayCase<'a> = (&'a [usize], &'a [usize], &'a [usize]);
        let cases: &[DisplayCase<'_>] = &[
            (&[], &[], &[]),
            (&[0], &[0], &[0]),
            (&[6, 4, 1, 3, 0, 2, 5], &[1, 0], &[0, 2, 3, 4]),
            (&[1], &[1], &[]),
        ];
        let mut hash = 14695981039346656037u64;
        let mut digest = |bytes: &[u8]| {
            for &byte in bytes {
                hash = (hash ^ u64::from(byte)).wrapping_mul(1099511628211);
            }
        };
        let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
        let (mut detail_rows, mut worn_rows, mut empty_main) = (0, 0, 0);
        for &(order, detail, worn) in cases {
            let args: Vec<PetItem> = order.iter().copied().map(make).collect();
            let actual_detail = pet_details_body(&args).unwrap();
            assert_eq!(usize::from(actual_detail[0]), detail.len());
            let mut pos = 1;
            for &i in detail {
                let p = make(i);
                assert_eq!(
                    u32::from_le_bytes(actual_detail[pos..pos + 4].try_into().unwrap()),
                    p.serial
                );
                assert_eq!(&actual_detail[pos + 4..pos + 6], &[p.satiety, 0]);
                assert_eq!(
                    u32::from_le_bytes(actual_detail[pos + 6..pos + 10].try_into().unwrap()),
                    p.exp
                );
                assert_eq!(actual_detail[pos + 10], p.level);
                let name = codec.encode_text(&p.name).unwrap();
                assert_eq!(
                    i32::from_le_bytes(actual_detail[pos + 11..pos + 15].try_into().unwrap()),
                    i32::try_from(name.len()).unwrap()
                );
                pos += 15;
                assert_eq!(&actual_detail[pos..pos + name.len()], name.as_slice());
                pos += name.len();
                assert_eq!(actual_detail[pos], 0);
                pos += 1;
            }
            assert_eq!(pos, actual_detail.len());
            detail_rows += detail.len();
            digest(&actual_detail);

            let actual_worn = pet_worn_rows(&args, false).unwrap();
            let count = worn.len().max(1);
            assert_eq!(actual_worn.len(), count);
            if worn.is_empty() {
                let mut empty = [0u8; 153];
                empty[..2].copy_from_slice(&26u16.to_le_bytes());
                empty[2..6].copy_from_slice(&u32::MAX.to_le_bytes());
                assert_eq!(actual_worn[0], empty);
                empty_main += 1;
            } else {
                for (index, &i) in worn.iter().enumerate() {
                    let p = make(i);
                    let target = if index == 0 { 26 } else { p.slot - 1000 };
                    assert_eq!(actual_worn[index], core(&p, target));
                }
            }
            // Original source Worn has the same ordinary list prefix; Rust
            // returns only the pet subsection rows to the existing worn
            // aggregate. Include that source prefix only in this digest.
            digest(&[3]);
            digest(&u16::try_from(count).unwrap().to_le_bytes());
            for row in actual_worn {
                digest(&row);
            }
            worn_rows += count;
        }
        assert_eq!(
            (cases.len(), detail_rows, worn_rows, empty_main),
            (4, 4, 7, 2)
        );
        assert_eq!(hash, 0x2ac66facdd86d4e5);
    }
}
