//! C# stored craft records and the separate actor / item-cache projections.
use crate::store::StoreError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, sync::OnceLock};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn zero(v: &i32) -> bool {
    *v == 0
}
fn byte_zero(v: &u8) -> bool {
    *v == 0
}
fn short_zero(v: &u16) -> bool {
    *v == 0
}
fn no(v: &bool) -> bool {
    !*v
}
#[derive(Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "PascalCase")]
pub struct CraftState {
    pub item: i64,
    pub r#type: i32,
    pub value: i32,
    pub upgrade: i32,
    pub quality: u32,
    pub myth: String,
    pub gems: String,
    pub emblems: Option<Vec<u32>>,
    pub enchant_card: u32,
    pub enchant_stage: u8,
    pub forge: u8,
    pub no_disassembly: bool,
    pub no_epic_exchange: bool,
    pub growth_until: i64,
    pub purified_soul: bool,
    #[serde(skip_serializing_if = "zero")]
    pub reinforce11: i32,
    #[serde(skip_serializing_if = "zero")]
    pub reinforce12: i32,
    #[serde(skip_serializing_if = "byte_zero")]
    pub privilege_lease: u8,
    #[serde(skip_serializing_if = "no")]
    pub inherited: bool,
    #[serde(skip_serializing_if = "no")]
    pub bound_by_wear: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fusion: Option<FusionPart>,
    #[serde(skip_serializing_if = "short_zero")]
    pub title_table: u16,
    #[serde(skip_serializing_if = "short_zero")]
    pub title_option: u16,
}
#[derive(Clone, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(default, rename_all = "PascalCase")]
pub struct FusionPart {
    pub item: u32,
    pub source: Option<Box<CraftState>>,
    pub durability: Option<i32>,
    pub unsealed: Option<String>,
    pub options: String,
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub struct ChangeAbility {
    pub item: u32,
    pub packed: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct NativeCraftCatalog {
    schema: u32,
    source_commit: String,
    groups: BTreeMap<u32, u8>,
    cards: BTreeMap<u32, bool>,
}
impl NativeCraftCatalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        static DATA: OnceLock<Result<NativeCraftCatalog, StoreError>> = OnceLock::new();
        DATA.get_or_init(|| {
            let c: Self = serde_json::from_slice(include_bytes!(
                "../resources/native-entry/craft-display-catalog.json"
            ))
            .map_err(|_| invalid())?;
            if c.schema != 1
                || c.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                || c.groups.len() != 122
                || c.cards.len() != 13
            {
                return Err(invalid());
            }
            Ok(c)
        })
        .as_ref()
        .map_err(|e| *e)
    }
    pub fn metadata() -> Result<Value, StoreError> {
        serde_json::from_slice(include_bytes!(
            "../resources/native-entry/craft-display-catalog.json"
        ))
        .map_err(|_| invalid())
    }
    fn show_card(&self, id: u32) -> bool {
        id != 0 && self.cards.get(&id).copied().unwrap_or(true)
    }
    pub fn valid_fusion(&self, f: &FusionPart) -> bool {
        if f.options.len() != 10
            || !f.options.bytes().all(|b| b.is_ascii_hexdigit())
            || f.source
                .as_ref()
                .is_some_and(|s| s.item != i64::from(f.item) || s.fusion.is_some())
        {
            return false;
        }
        let fields = match hex(&f.options) {
            Ok(v) => v,
            Err(_) => return false,
        };
        match self.groups.get(&f.item) {
            Some(1 | 3) => {
                f.source.is_none()
                    && (1..=18).contains(&fields[0])
                    && (1..=18).contains(&fields[1])
                    && fields[2..].iter().all(|b| *b == 0)
            }
            Some(2) => f.options == "0000000000",
            Some(4) => (1..=3).contains(&fields[0]) && fields[1..].iter().all(|b| *b == 0),
            _ => false,
        }
    }
    fn fusion(
        &self,
        row: &mut [u8],
        custom: usize,
        origin: usize,
        flag: usize,
        link: usize,
        f: &FusionPart,
    ) -> Result<(), StoreError> {
        if !self.valid_fusion(f) {
            return Ok(());
        }
        row[custom..custom + 5].copy_from_slice(&hex(&f.options)?);
        if f.source.as_ref().is_some_and(|s| s.purified_soul) {
            row[origin] |= 128;
        }
        row[flag] |= 4;
        row[link..link + 4].copy_from_slice(&f.item.to_le_bytes());
        Ok(())
    }
}
fn hex(text: &str) -> Result<Vec<u8>, StoreError> {
    if !text.len().is_multiple_of(2) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(invalid());
    }
    text.as_bytes()
        .chunks_exact(2)
        .map(|c| {
            let c = std::str::from_utf8(c).map_err(|_| invalid())?;
            u8::from_str_radix(c, 16).map_err(|_| invalid())
        })
        .collect()
}
pub fn growth_expired(state: &Value, key: i32, item: i64, now: i64) -> bool {
    state
        .get("equipment_craft")
        .and_then(|v| v.get(key.to_string()))
        .is_some_and(|v| {
            v.get("Item").and_then(Value::as_i64) == Some(item)
                && v.get("GrowthUntil")
                    .and_then(Value::as_i64)
                    .is_some_and(|end| end > 0 && end <= now)
        })
}
pub struct NativeCraftView {
    pub states: BTreeMap<i32, CraftState>,
    pub abilities: BTreeMap<i32, ChangeAbility>,
    catalog: &'static NativeCraftCatalog,
    medals: Vec<u8>,
}
impl NativeCraftView {
    pub fn reparsed_differs(&self, key: i32) -> bool {
        self.states.get(&key).is_some_and(reference_fields)
    }
    pub fn changed_from(&self, before: &Self, key: i32) -> bool {
        self.states.get(&key) != before.states.get(&key)
            || self.reparsed_differs(key)
            || before.reparsed_differs(key)
    }
    pub fn read(state: &Value) -> Result<Self, StoreError> {
        let states = state
            .get("equipment_craft")
            .filter(|v| !v.is_null())
            .map(|v| serde_json::from_value(v.clone()).map_err(|_| invalid()))
            .transpose()?
            .unwrap_or_default();
        let mut abilities = BTreeMap::new();
        if let Some(rows) = state.get("change_ability").and_then(Value::as_object) {
            for (key, v) in rows {
                let Ok(key) = key.trim().parse::<i32>() else {
                    continue;
                };
                let Some(pair) = v.as_array().filter(|p| p.len() >= 2) else {
                    continue;
                };
                let Some(item) = pair[0].as_u64().and_then(|n| u32::try_from(n).ok()) else {
                    break;
                };
                let Some(packed) = pair[1].as_u64().and_then(|n| u32::try_from(n).ok()) else {
                    break;
                };
                if item > 0 && packed != 0 {
                    abilities.insert(key, ChangeAbility { item, packed });
                }
            }
        }
        Ok(Self {
            states,
            abilities,
            catalog: NativeCraftCatalog::pinned()?,
            medals: crate::medal_rune::medal_inventory_state(state)?,
        })
    }
    /// Only for serializing already-held rows. Keep the existing mutable
    /// view and all change-ability authorization paths unchanged.
    pub(crate) fn read_display(state: &Value) -> Result<Self, StoreError> {
        let mut view = Self::read(state)?;
        let mut abilities = BTreeMap::new();
        if let Some(rows) = state.get("change_ability").and_then(Value::as_object) {
            for (key, value) in rows {
                let Some(key) = crate::personal_cargo::display_slot(key) else {
                    continue;
                };
                let Some(pair) = value.as_array().filter(|p| p.len() >= 2) else {
                    continue;
                };
                // Original GetChangeAbility retains the valid prefix if a
                // numeric conversion throws, and ignores non-pair entries.
                let Some(item) = pair[0].as_u64().and_then(|n| u32::try_from(n).ok()) else {
                    break;
                };
                let Some(packed) = pair[1].as_u64().and_then(|n| u32::try_from(n).ok()) else {
                    break;
                };
                if item > 0 && packed != 0 {
                    abilities.insert(key, ChangeAbility { item, packed });
                }
            }
        }
        view.abilities = abilities;
        Ok(view)
    }
    pub fn apply_core(&self, row: &mut [u8], key: i32) -> Result<(), StoreError> {
        if row.len() != 153 {
            return Err(invalid());
        }
        let item = u32::from_le_bytes(row[2..6].try_into().map_err(|_| invalid())?);
        if let Some(c) = self.states.get(&key).filter(|c| c.item == i64::from(item)) {
            if c.enchant_card == 0 && c.title_table != 0 && c.title_option != 0 {
                row[97..99].copy_from_slice(&c.title_table.to_le_bytes());
                row[99..101].copy_from_slice(&c.title_option.to_le_bytes());
            }
            if self.catalog.show_card(c.enchant_card) {
                row[14..18].copy_from_slice(&c.enchant_card.to_le_bytes());
                row[18] = c.enchant_stage;
            }
            if c.gems.len() == 16 && c.gems.bytes().all(|b| b.is_ascii_hexdigit()) {
                row[101..109].copy_from_slice(&hex(&c.gems)?);
            }
            if let Some(emblems) = &c.emblems {
                row[60] = emblems.len() as u8;
                for (i, e) in emblems.iter().enumerate() {
                    let at = 61 + i * 4;
                    row.get_mut(at..at + 4)
                        .ok_or_else(invalid)?
                        .copy_from_slice(&e.to_le_bytes());
                }
            }
            use dof100_domain::native_worn_quality_display::{
                ObservedCraftQuality, ObservedWornQuality, observe_worn_quality_display,
            };
            let template_quality =
                u32::from_le_bytes(row[6..10].try_into().map_err(|_| invalid())?);
            let displayed_quality = observe_worn_quality_display(ObservedWornQuality {
                item_template: Some(item),
                template_quality: Some(template_quality),
                craft: Some(ObservedCraftQuality::Recorded {
                    item_template: c.item,
                    quality: c.quality,
                }),
            })
            .map_or_else(
                |_| {
                    if c.quality > 0 {
                        c.quality
                    } else {
                        template_quality
                    }
                },
                |observed| observed.displayed_quality,
            );
            if displayed_quality != template_quality {
                row[6..10].copy_from_slice(&displayed_quality.to_le_bytes());
            }
            if c.myth.encode_utf16().count() == 10 {
                row[114..119].copy_from_slice(&hex(&c.myth)?);
            }
            if c.purified_soul {
                row[119] |= 1;
            }
            if let Some(f) = &c.fusion {
                self.catalog.fusion(row, 114, 119, 123, 124, f)?;
            }
            row[10] = c.upgrade as u8;
            if c.forge > 0 {
                row[87] = c.forge;
            }
            if c.growth_until > 0 {
                row[56..60].copy_from_slice(
                    &u32::try_from(c.growth_until)
                        .map_err(|_| invalid())?
                        .to_le_bytes(),
                );
            }
            row[19] = if c.r#type >= 128 { 128 } else { c.r#type as u8 };
            row[20..22]
                .copy_from_slice(&(if c.r#type >= 128 { 0 } else { c.value as u16 }).to_le_bytes());
        }
        if let Some(a) = self.abilities.get(&key).filter(|a| a.item == item) {
            row[144..148].copy_from_slice(&a.packed.to_le_bytes());
        }
        Ok(())
    }
    pub fn apply_actor(&self, row: &mut [u8], key: i32, item: u32) -> Result<(), StoreError> {
        if row.len() != 115 {
            return Err(invalid());
        }
        if let Some(c) = self.states.get(&key).filter(|c| c.item == i64::from(item)) {
            if self.catalog.show_card(c.enchant_card) {
                row[13..17].copy_from_slice(&c.enchant_card.to_le_bytes());
                row[17] = c.enchant_stage;
            }
            use dof100_domain::native_worn_quality_display::{
                ObservedCraftQuality, ObservedWornQuality, observe_worn_quality_display,
            };
            let template_quality = u32::from_le_bytes(row[5..9].try_into().map_err(|_| invalid())?);
            let displayed_quality = observe_worn_quality_display(ObservedWornQuality {
                item_template: Some(item),
                template_quality: Some(template_quality),
                craft: Some(ObservedCraftQuality::Recorded {
                    item_template: c.item,
                    quality: c.quality,
                }),
            })
            .map_or_else(
                |_| {
                    if c.quality > 0 {
                        c.quality
                    } else {
                        template_quality
                    }
                },
                |observed| observed.displayed_quality,
            );
            if displayed_quality != template_quality {
                row[5..9].copy_from_slice(&displayed_quality.to_le_bytes());
            }
            if c.myth.encode_utf16().count() == 10 {
                row[74..79].copy_from_slice(&hex(&c.myth)?);
            }
            row[9] = c.upgrade as u8;
            row[18] = if c.r#type >= 128 { 128 } else { c.r#type as u8 };
            row[19..21]
                .copy_from_slice(&(if c.r#type >= 128 { 0 } else { c.value as u16 }).to_le_bytes());
            // Fixed fd72 Mode1WithEquipment repeats ordinary amplification
            // Type/Value here in the same already-matched actor record.
            if (1..=4).contains(&c.r#type) {
                row[27] = c.r#type as u8;
                row[28..30].copy_from_slice(&(c.value as u16).to_le_bytes());
            }
            if c.purified_soul {
                row[83] |= 1;
            }
            if let Some(f) = &c.fusion {
                self.catalog.fusion(row, 74, 83, 93, 94, f)?;
            }
        }
        if let Some(a) = self.abilities.get(&key).filter(|a| a.item == item) {
            row[102..106].copy_from_slice(&a.packed.to_le_bytes());
        }
        Ok(())
    }
    pub fn insert_emblems(&self, row: &mut Vec<u8>, key: i32) {
        if let Some(emblems) = self.states.get(&key).and_then(|c| c.emblems.as_ref()) {
            row[35] = emblems.len() as u8;
            row.splice(36..36, emblems.iter().flat_map(|e| e.to_le_bytes()));
        }
    }
    pub fn project_packet(
        &self,
        class: u8,
        opcode: u16,
        body: &mut [u8],
    ) -> Result<(), StoreError> {
        if class != 0 || !matches!(opcode, 13 | 14 | 916) || body.len() < 3 {
            return Ok(());
        }
        let list = body[0];
        if opcode == 14
            && list == 0
            && body.len() == 156
            && body[1..3] == [1, 0]
            && crate::medal_rune::MedalRuneCatalog::pinned()?.dedicated(i64::from(
                u32::from_le_bytes(body[5..9].try_into().map_err(|_| invalid())?),
            ))
        {
            if let Some(row) = self.medals[3..]
                .chunks_exact(153)
                .find(|r| r[..2] == body[3..5])
            {
                body[0] = 38;
                body[3..].copy_from_slice(row);
                return Ok(());
            }
        }
        let (start, count, trailer) = if opcode == 13 && list == 0 && body.len() >= 5 {
            (
                5,
                u16::from_le_bytes(body[3..5].try_into().map_err(|_| invalid())?) as usize,
                0,
            )
        } else if opcode == 13 && list == 2 && body.len() >= 6 {
            (
                5,
                u16::from_le_bytes(body[3..5].try_into().map_err(|_| invalid())?) as usize,
                1,
            )
        } else if matches!(list, 0 | 3) {
            (
                3,
                u16::from_le_bytes(body[1..3].try_into().map_err(|_| invalid())?) as usize,
                0,
            )
        } else {
            return Ok(());
        };
        if body.len() != start + 153 * count + trailer {
            return Ok(());
        }
        for row in body[start..start + 153 * count].chunks_exact_mut(153) {
            let slot = i32::from(u16::from_le_bytes(
                row[..2].try_into().map_err(|_| invalid())?,
            ));
            let key = if list == 3 {
                65536 + internal_slot(slot)
            } else if list == 2 {
                131072 + slot
            } else {
                slot
            };
            self.apply_core(row, key)?;
        }
        Ok(())
    }
}
fn reference_fields(c: &CraftState) -> bool {
    c.emblems.as_ref().is_some_and(|v| !v.is_empty())
        || c.fusion
            .as_ref()
            .and_then(|f| f.source.as_ref())
            .is_some_and(|s| reference_fields(s))
}
fn internal_slot(actor: i32) -> i32 {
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

#[cfg(test)]
mod worn_quality_reader_tests {
    use super::*;

    #[test]
    fn existing_actor_quality_reader_preserves_matching_and_fallback_display() {
        let item = 100050017u32;
        let key = 65548;
        let template_quality = 44u32;
        // Detached display rows only; no character, inventory, transaction,
        // equipment ownership, or actual actor is created by these values.
        for (shown_item, recorded_item, recorded_quality, expected) in [
            (item, i64::from(item), 0, 44),
            (item, i64::from(item), 44, 44),
            (item, i64::from(item), 73, 73),
            (item, i64::from(item) + 1, 73, 44),
            (0, 0, 73, 73), // outside the typed helper; legacy display fallback
        ] {
            let state = serde_json::json!({
                "equipment_craft": {
                    "65548": CraftState {
                        item: recorded_item,
                        quality: recorded_quality,
                        ..Default::default()
                    }
                }
            });
            let before_state = state.clone();
            let view = NativeCraftView::read(&state).unwrap();
            let mut row = [0u8; 115];
            row[5..9].copy_from_slice(&template_quality.to_le_bytes());
            let mut expected_row = row;
            expected_row[5..9].copy_from_slice(&u32::to_le_bytes(expected));
            view.apply_actor(&mut row, key, shown_item).unwrap();
            assert_eq!(row, expected_row);
            assert_eq!(state, before_state);
        }
        let absent = NativeCraftView::read(&serde_json::json!({})).unwrap();
        let mut row = [0u8; 115];
        row[5..9].copy_from_slice(&template_quality.to_le_bytes());
        let original = row;
        absent.apply_actor(&mut row, key, item).unwrap();
        assert_eq!(row, original);
    }
}

#[cfg(test)]
mod inventory_quality_reader_tests {
    use super::*;

    #[test]
    fn existing_inventory_quality_reader_preserves_matching_zero_and_legacy_fallback() {
        // Original ApplyCraftAttributes reads the template field at +6
        // and only replaces it for a matching positive quality record.
        // Detached numerical rows, not a real inventory or transaction.
        let item = 100050017u32;
        let template_quality = 44u32;
        for key in [12, 65548, 131084] {
            for (shown_item, recorded_item, quality, expected) in [
                (item, i64::from(item), 0, 44),
                (item, i64::from(item), 44, 44),
                (item, i64::from(item), 73, 73),
                (item, i64::from(item) + 1, 73, 44),
                (0, 0, 73, 73), // original out-of-domain display fallback
            ] {
                let mut state = serde_json::json!({"equipment_craft":{}});
                state["equipment_craft"][key.to_string()] = serde_json::to_value(CraftState {
                    item: recorded_item,
                    quality,
                    ..Default::default()
                })
                .unwrap();
                let before_state = state.clone();
                let view = NativeCraftView::read(&state).unwrap();
                let mut row = [0u8; 153];
                row[2..6].copy_from_slice(&shown_item.to_le_bytes());
                row[6..10].copy_from_slice(&template_quality.to_le_bytes());
                let mut expected_row = row;
                expected_row[6..10].copy_from_slice(&u32::to_le_bytes(expected));
                view.apply_core(&mut row, key).unwrap();
                assert_eq!(row, expected_row);
                assert_eq!(state, before_state);
            }
        }
        let view = NativeCraftView::read(&serde_json::json!({})).unwrap();
        let mut row = [0u8; 153];
        row[2..6].copy_from_slice(&item.to_le_bytes());
        row[6..10].copy_from_slice(&template_quality.to_le_bytes());
        let original = row;
        view.apply_core(&mut row, 12).unwrap();
        assert_eq!(row, original);
    }
}

#[cfg(test)]
mod actor_amplification_display_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn existing_actor_renderer_matches_original_nondefault_amplification_bytes() {
        // Detached existing record display only; not an applied
        // amplification effect, item ownership or a real character.
        let item = 100050017u32;
        let key = 65548;
        for (kind, value, first_kind, first_value, duplicate) in [
            (1, 1, 1u8, 1u16, Some((1u8, 1u16))),
            (2, 257, 2, 257, Some((2, 257))),
            (3, -1, 3, 65535, Some((3, 65535))),
            (4, 65536, 4, 0, Some((4, 0))),
            (0, 42, 0, 42, None),
            (5, 42, 5, 42, None),
            (128, 42, 128, 0, None),
            (-1, 42, 255, 42, None),
        ] {
            let mut state = json!({"equipment_craft":{}});
            state["equipment_craft"][key.to_string()] = serde_json::to_value(CraftState {
                item: i64::from(item),
                r#type: kind,
                value,
                ..Default::default()
            })
            .unwrap();
            let unchanged = state.clone();
            let view = NativeCraftView::read(&state).unwrap();
            let mut row = [0u8; 115];
            row[1..5].copy_from_slice(&item.to_le_bytes());
            // Non-amplification source branch leaves these template bytes.
            row[27..30].copy_from_slice(&[11, 22, 33]);
            row[7] = 45;
            row[110] = 67;
            let mut expected = row;
            expected[18] = first_kind;
            expected[19..21].copy_from_slice(&first_value.to_le_bytes());
            if let Some((kind, value)) = duplicate {
                expected[27] = kind;
                expected[28..30].copy_from_slice(&value.to_le_bytes());
            }
            view.apply_actor(&mut row, key, item).unwrap();
            assert_eq!(row, expected);
            assert_eq!(state, unchanged);
        }
    }

    #[test]
    fn absent_nonmatching_and_malformed_craft_keep_existing_reader_boundaries() {
        let item = 100050017u32;
        let key = 65548;
        let mut row = [0u8; 115];
        row[1..5].copy_from_slice(&item.to_le_bytes());
        row[27..30].copy_from_slice(&[11, 22, 33]);
        let original = row;
        for state in [
            json!({}),
            json!({"equipment_craft":{"65548":{"Item":item+1,"Type":3,"Value":100}}}),
        ] {
            let unchanged = state.clone();
            let view = NativeCraftView::read(&state).unwrap();
            view.apply_actor(&mut row, key, item).unwrap();
            assert_eq!(row, original);
            assert_eq!(state, unchanged);
        }
        let malformed = json!({"equipment_craft":{"65548":{"Item":item,"Type":"3","Value":100}}});
        assert!(NativeCraftView::read(&malformed).is_err());
        let view = NativeCraftView::read(&json!({})).unwrap();
        assert!(view.apply_actor(&mut row[..114], key, item).is_err());
        assert_eq!(row, original);
    }
}
