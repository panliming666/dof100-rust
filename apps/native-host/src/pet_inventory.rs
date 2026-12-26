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
