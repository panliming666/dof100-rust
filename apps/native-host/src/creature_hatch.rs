//! Dedicated C102 hatch entry introduced by C# dev c1a8d2. C44 keeps its
//! own ACK/delta/feedback sequence; C102 emits ACK, complete bag, details.
use crate::{
    pet_inventory::PetItem,
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

fn one() -> u8 {
    1
}
fn hundred() -> u8 {
    100
}
fn name() -> Option<String> {
    Some(String::new())
}
fn zero(value: &u8) -> bool {
    *value == 0
}

// Match the source record writer, including omitted defaults, ignored unknown
// fields and explicit null names. The latter can fail Details after ACK/N13,
// so it must not become a rejection before the source's committed prefix.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
struct StoredPet {
    #[serde(default)]
    slot: i32,
    #[serde(default)]
    item: u32,
    #[serde(default)]
    serial: u32,
    #[serde(default = "name")]
    name: Option<String>,
    #[serde(default = "one")]
    level: u8,
    #[serde(default)]
    exp: u32,
    #[serde(default = "hundred")]
    satiety: u8,
    #[serde(default)]
    enchant_card: u32,
    #[serde(default)]
    enchant_stage: u8,
    #[serde(default, skip_serializing_if = "zero")]
    exp_hundredths: u8,
}

fn read(row: &CharacterRecord) -> Result<Vec<StoredPet>, StoreError> {
    row.state()?
        .get("pet_inventory")
        .filter(|value| !value.is_null())
        .map(|value| serde_json::from_value(value.clone()).map_err(|_| StoreError::InvalidRecord))
        .transpose()
        .map(Option::unwrap_or_default)
}
fn creature(slot: i32) -> bool {
    matches!(slot, 0..=159 | 1000 | 1001)
}
fn valid(pets: &[StoredPet]) -> bool {
    pets.len() <= 277
        && pets.iter().all(|pet| {
            pet.item != 0
                && pet.serial != 0
                && matches!(pet.slot, 0..=271 | 1000 | 1001 | 1027..=1029)
        })
        && pets
            .iter()
            .map(|pet| pet.slot)
            .collect::<BTreeSet<_>>()
            .len()
            == pets.len()
        && pets
            .iter()
            .filter(|pet| creature(pet.slot))
            .map(|pet| pet.serial)
            .collect::<BTreeSet<_>>()
            .len()
            == pets.iter().filter(|pet| creature(pet.slot)).count()
}
fn view(pets: &[StoredPet]) -> Vec<PetItem> {
    pets.iter()
        .map(|pet| PetItem {
            slot: pet.slot,
            item: pet.item,
            serial: pet.serial,
            name: pet.name.clone().unwrap_or_default(),
            level: pet.level,
            exp: pet.exp,
            satiety: pet.satiety,
            enchant_card: pet.enchant_card,
            enchant_stage: pet.enchant_stage,
        })
        .collect()
}

pub struct HatchScope<'a> {
    pub selected: Option<&'a CharacterRecord>,
    pub current_owner: bool,
    pub phase: &'a str,
    pub now: i64,
    pub fixed_revision: Option<i64>,
}
pub struct HatchResult {
    pub saved: Option<PreparedSessionCommand>,
    pub ack: Vec<u8>,
}

pub fn execute(
    store: &NativeMysqlStore,
    scope: HatchScope<'_>,
    body: &[u8],
) -> Result<HatchResult, StoreError> {
    let reject = || HatchResult {
        saved: None,
        ack: vec![0, 0, 0],
    };
    // DispatchCore's retired-owner gate precedes the C102 handler.
    if scope.selected.is_some() && !scope.current_owner {
        return Ok(HatchResult {
            saved: None,
            ack: vec![0, 20, 0],
        });
    }
    if body.len() != 3 || body[0] != 7 || !scope.current_owner || scope.phase != "Town" {
        return Ok(reject());
    }
    let slot = u16::from_le_bytes([body[1], body[2]]);
    let Some(selected) = scope.selected.filter(|_| slot < 160) else {
        return Ok(reject());
    };
    let mut pets = read(selected)?;
    let Some(index) = pets.iter().position(|pet| pet.slot == i32::from(slot)) else {
        return Ok(reject());
    };
    if pets[index].serial == 0 {
        return Ok(reject());
    }
    let Some((item, level, exp)) =
        crate::pet_hatch::resolved_form(pets[index].item, pets[index].level)?
    else {
        return Ok(reject());
    };
    pets[index].item = item;
    pets[index].level = level;
    pets[index].exp = pets[index].exp.max(exp);
    if !valid(&pets) {
        return Ok(reject());
    }
    let mut state = selected.state()?;
    state["pet_inventory"] = serde_json::to_value(pets).map_err(|_| StoreError::InvalidRecord)?;
    let mut next = selected.clone();
    next.state_json = state.to_string();
    let attempt = (|| {
        let snapshot = store.account_snapshot(&selected.account_id)?;
        if crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != scope.fixed_revision
        {
            return Err(StoreError::RevisionConflict);
        }
        let expected = crate::selection_switch::source_selected_physical(&snapshot, selected)?;
        let before = snapshot
            .characters
            .iter()
            .find(|row| {
                row.id == selected.id
                    && row.account_id == selected.account_id
                    && row.state_json == expected.state_json
            })
            .ok_or(StoreError::RevisionConflict)?;
        let next = crate::selection_switch::source_selected_physical(&snapshot, &next)?;
        let next = crate::selection_switch::commit_projection(&snapshot, before, &next, scope.now)?;
        store.save_native_character_no_cera_delta_stage(&snapshot, &next)
    })();
    match attempt {
        Ok(saved) => Ok(HatchResult {
            saved: Some(saved),
            ack: vec![1],
        }),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(reject())
        }
        Err(error) => Err(error),
    }
}

pub struct HatchPublication<'a> {
    pub selected: &'a mut Option<CharacterRecord>,
    pub owner_snapshot: &'a mut Option<NativeAccountSnapshot>,
    pub roster: &'a mut Vec<CharacterRecord>,
    pub accepted: &'a mut Vec<u32>,
}
impl HatchResult {
    /// Direct source sessions keep the transient fixed-material projection.
    pub fn publish(
        self,
        publication: HatchPublication<'_>,
        send: impl FnMut(u8, u16, &[u8]) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        self.publish_with_selected(publication, false, send)
    }

    /// The native host keeps physical Selected/Roster rows and a separate
    /// cached logical authority. Only packet rendering uses the returned view.
    pub fn publish_native(
        self,
        publication: HatchPublication<'_>,
        send: impl FnMut(u8, u16, &[u8]) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        self.publish_with_selected(publication, true, send)
    }

    fn publish_with_selected(
        self,
        publication: HatchPublication<'_>,
        physical_selected: bool,
        mut send: impl FnMut(u8, u16, &[u8]) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let mut applied = None;
        if let Some(saved) = self.saved {
            let logical =
                crate::selection_switch::source_selected_runtime(&saved.snapshot, &saved.character)
                    .map_err(std::io::Error::other)?;
            *publication.accepted =
                crate::quests::accepted_ids(&logical.state().map_err(std::io::Error::other)?)
                    .map_err(std::io::Error::other)?;
            let selected = if physical_selected {
                saved.character
            } else {
                logical.clone()
            };
            if let Some(cached) = publication
                .roster
                .iter_mut()
                .find(|row| row.id == logical.id)
            {
                *cached = selected.clone();
            }
            *publication.selected = Some(selected);
            *publication.owner_snapshot = Some(saved.snapshot);
            applied = Some(logical);
        }
        send(1, 102, &self.ack)?;
        if let Some(row) = applied {
            let pets = read(&row).map_err(std::io::Error::other)?;
            let wire = view(&pets);
            let bag = crate::pet_inventory::pet_bag_body(&wire).map_err(std::io::Error::other)?;
            send(0, 13, &bag)?;
            if pets
                .iter()
                .any(|pet| creature(pet.slot) && pet.name.is_none())
            {
                return Err(std::io::Error::other(StoreError::InvalidRecord));
            }
            let details =
                crate::pet_inventory::pet_details_body(&wire).map_err(std::io::Error::other)?;
            send(0, 105, &details)?;
        }
        Ok(())
    }
}
