//! Dedicated medal / rune inventories and the original town-entry migration.
use crate::{
    craft::{CraftState, NativeCraftView},
    inventory::rows_at,
    store::{CharacterRecord, StoreError},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct MedalRuneCatalog {
    schema: u32,
    source_commit: String,
    flags: BTreeSet<i64>,
    gems: BTreeSet<i64>,
    hidden_flags: BTreeSet<i64>,
    modern_talismans: BTreeSet<i64>,
}
impl MedalRuneCatalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        static DATA: OnceLock<Result<MedalRuneCatalog, StoreError>> = OnceLock::new();
        DATA.get_or_init(|| {
            let c: Self = serde_json::from_slice(include_bytes!(
                "../resources/native-entry/medal-rune-catalog.json"
            ))
            .map_err(|_| invalid())?;
            if c.schema != 1
                || c.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                || c.flags.len() != 48
                || c.gems.len() != 1468
                || c.hidden_flags.len() != 317
                || c.modern_talismans.len() != 48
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
            "../resources/native-entry/medal-rune-catalog.json"
        ))
        .map_err(|_| invalid())
    }
    pub fn hidden(&self, item: i64) -> bool {
        self.hidden_flags.contains(&item)
    }
    pub(crate) fn dedicated(&self, item: i64) -> bool {
        self.flags.contains(&item) || self.gems.contains(&item)
    }
    // Test-only observer of the existing display classifier; no new rule.
    #[cfg(test)]
    pub(crate) fn source_type_talisman_for_test(&self, item: u32) -> bool {
        self.talisman(item)
    }
    fn talisman(&self, item: u32) -> bool {
        matches!(item,100400000|100400002..=100400611|100400617..=100401470)
            || self.modern_talismans.contains(&i64::from(item))
    }
}
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "PascalCase")]
struct Medal {
    slot: i32,
    item: i64,
    count: i64,
    gems: String,
    upgrade: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Stone {
    slot: i32,
    item: u32,
    sockets: Option<String>,
}
fn medals(state: &Value) -> Result<Vec<Medal>, StoreError> {
    read(state, "medal_inventory")
}
fn read<T: serde::de::DeserializeOwned>(state: &Value, key: &str) -> Result<Vec<T>, StoreError> {
    state.get(key).filter(|v| !v.is_null()).map_or_else(
        || Ok(Vec::new()),
        |v| serde_json::from_value(v.clone()).map_err(|_| invalid()),
    )
}
fn sockets(stone: &Stone) -> Result<Vec<u8>, StoreError> {
    stone.sockets.as_ref().map_or_else(
        || Ok(Vec::new()),
        |s| STANDARD.decode(s).map_err(|_| invalid()),
    )
}
pub(crate) fn hex8(text: &str) -> Option<[u8; 8]> {
    if text.len() != 16 {
        return None;
    }
    let mut out = [0; 8];
    for (i, chunk) in text.as_bytes().chunks_exact(2).enumerate() {
        out[i] = u8::from_str_radix(std::str::from_utf8(chunk).ok()?, 16).ok()?;
    }
    Some(out)
}
// Source display HasSockets requires sixteen hexadecimal digits.
pub(crate) fn display_hex8(text: &str) -> Option<[u8; 8]> {
    if !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    hex8(text)
}
pub fn medal_inventory(row: &CharacterRecord) -> Result<Vec<u8>, StoreError> {
    medal_inventory_state(&row.state()?)
}
pub(crate) fn medal_inventory_state(state: &Value) -> Result<Vec<u8>, StoreError> {
    let catalog = MedalRuneCatalog::pinned()?;
    let mut items = medals(state)?;
    items.retain(|i| !catalog.hidden(i.item));
    items.sort_by_key(|i| i.slot);
    let mut out = vec![38];
    out.extend((items.len() as u16).to_le_bytes());
    for i in items {
        let mut r = [0; 153];
        r[..2].copy_from_slice(&(i.slot as u16).to_le_bytes());
        r[2..6].copy_from_slice(&(i.item as u32).to_le_bytes());
        let flag = catalog.flags.contains(&i.item);
        r[6..10].copy_from_slice(&(if flag { 999999998 } else { i.count as u32 }).to_le_bytes());
        if flag {
            r[10] = i.upgrade.clamp(0, 255) as u8;
        }
        if let Some(gems) = display_hex8(&i.gems) {
            r[101..109].copy_from_slice(&gems);
        }
        out.extend(r);
    }
    Ok(out)
}
fn stone_row(stone: &Stone, snapshot: bool) -> Result<[u8; 153], StoreError> {
    let mut r = [0; 153];
    r[..2].copy_from_slice(&(stone.slot as u16).to_le_bytes());
    r[2..6].copy_from_slice(&stone.item.to_le_bytes());
    r[6..10].copy_from_slice(
        &(if !snapshot && MedalRuneCatalog::pinned()?.talisman(stone.item) {
            999999998u32
        } else {
            1u32
        })
        .to_le_bytes(),
    );
    let gems = sockets(stone)?;
    let n = if snapshot {
        gems.len()
    } else {
        gems.len().min(5)
    };
    if n > 39 {
        return Err(invalid());
    }
    r[114..114 + n].copy_from_slice(&gems[..n]);
    Ok(r)
}
pub fn talisman_inventory(row: &CharacterRecord) -> Result<Vec<u8>, StoreError> {
    let mut items: Vec<Stone> = read(&row.state()?, "talisman_inventory")?;
    items.sort_by_key(|i| i.slot);
    let mut out = vec![46];
    out.extend((items.len() as u16).to_le_bytes());
    for i in items {
        out.extend(stone_row(&i, false)?);
    }
    Ok(out)
}
pub fn worn_rows(state: &Value) -> Result<Vec<[u8; 153]>, StoreError> {
    let mut items: Vec<Stone> = read(state, "worn_talisman")?;
    items.sort_by_key(|i| i.slot);
    items.iter().map(|i| stone_row(i, true)).collect()
}
pub fn worn_updates(row: &CharacterRecord) -> Result<Vec<Vec<u8>>, StoreError> {
    let items: Vec<Stone> = read(&row.state()?, "worn_talisman")?;
    items
        .iter()
        .map(|i| {
            let mut r = vec![3, 1, 0];
            r.extend(stone_row(i, false)?);
            Ok(r)
        })
        .collect()
}
type ActorStones = (Vec<[u8; 115]>, Vec<u8>);
pub fn actor_rows_and_runes(state: &Value) -> Result<ActorStones, StoreError> {
    let mut worn: Vec<Stone> = read(state, "worn_talisman")?;
    worn.retain(|i| (34..=36).contains(&i.slot) && i.item > 0);
    worn.sort_by_key(|i| i.slot);
    let mut rows = Vec::new();
    for i in worn {
        let mut r = [0; 115];
        r[0] = i.slot as u8;
        r[1..5].copy_from_slice(&i.item.to_le_bytes());
        for (at, n) in [
            (5, 999999998u32),
            (49, 4),
            (57, 8),
            (70, 5),
            (79, 1),
            (84, 1),
            (89, 1),
            (98, 4),
            (106, 5),
        ] {
            r[at..at + 4].copy_from_slice(&n.to_le_bytes());
        }
        let s = sockets(&i)?;
        let n = s.len().min(5);
        r[74..74 + n].copy_from_slice(&s[..n]);
        rows.push(r);
    }
    let items: Vec<Stone> = read(state, "talisman_inventory")?;
    let runes = items
        .iter()
        .filter(|i| (320..=328).contains(&i.slot) && i.item > 0)
        .collect::<Vec<_>>();
    let mut out = Vec::new();
    if let Some(max) = runes.iter().map(|i| i.slot).max() {
        out.push((max - 319) as u8);
        for slot in 320..=max {
            out.extend(
                runes
                    .iter()
                    .find(|i| i.slot == slot)
                    .map_or(0, |i| i.item)
                    .to_le_bytes(),
            );
        }
    } else {
        out.push(0);
    }
    Ok((rows, out))
}
fn reserved(state: &Value, key: &str, names: &[&str]) -> bool {
    names.iter().any(|name| {
        state
            .get(*name)
            .filter(|v| !v.is_null())
            .is_some_and(|v| v.as_object().is_none_or(|map| map.contains_key(key)))
    })
}
pub fn migrate_medals(row: &CharacterRecord, now: i64) -> Result<CharacterRecord, StoreError> {
    let catalog = MedalRuneCatalog::pinned()?;
    let state = row.state()?;
    let inventory = rows_at(&state, now)?;
    if !inventory.iter().any(|i| catalog.dedicated(i.1)) {
        return Ok(row.clone());
    }
    let mut bag = medals(&state)?;
    if bag.iter().map(|i| i.slot).collect::<BTreeSet<_>>().len() != bag.len()
        || inventory.iter().map(|i| i.0).collect::<BTreeSet<_>>().len() != inventory.len()
    {
        return Ok(row.clone());
    }
    let craft = NativeCraftView::read(&state)?;
    let mut moved = BTreeSet::new();
    for &(slot, item, count) in &inventory {
        if !catalog.dedicated(item) {
            continue;
        }
        let flag = catalog.flags.contains(&item);
        let key = slot.to_string();
        if !(3..=65535).contains(&slot)
            || !(1..=i64::from(i32::MAX)).contains(&count)
            || flag && count > 56
            || reserved(
                &state,
                &key,
                &[
                    "equipment_lock",
                    "inventory_locks",
                    "sort_lock",
                    "unsealed",
                    "durability",
                    "change_ability",
                ],
            )
        {
            continue;
        }
        let mut level = 0;
        let mut gems = String::new();
        if let Some(saved) = craft.states.get(&slot) {
            let expected = CraftState {
                item,
                upgrade: saved.upgrade,
                gems: saved.gems.clone(),
                ..Default::default()
            };
            if !flag
                || count != 1
                || !(0..=20).contains(&saved.upgrade)
                || !saved.gems.is_empty() && hex8(&saved.gems).is_none()
                || *saved != expected
            {
                continue;
            }
            level = saved.upgrade;
            gems = saved.gems.clone();
        }
        let need = if flag { count as usize } else { 1 };
        let start = if flag { 0 } else { 56 };
        let slots = (start..start + 56)
            .filter(|slot| bag.iter().all(|i| i.slot != *slot))
            .take(need)
            .collect::<Vec<_>>();
        if slots.len() != need {
            continue;
        }
        for slot in slots {
            bag.push(Medal {
                slot,
                item,
                count: if flag { 1 } else { count },
                gems: gems.clone(),
                upgrade: level,
            });
        }
        moved.insert(slot);
    }
    if moved.is_empty() {
        return Ok(row.clone());
    }
    // Source PrepareBagRemoval removes attributes only after all slots were reserved.
    let mut next = state.clone();
    for name in [
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
    ] {
        if let Some(value) = next.get_mut(name).filter(|v| !v.is_null()) {
            let Some(map) = value.as_object_mut() else {
                return Ok(row.clone());
            };
            for slot in &moved {
                map.remove(&slot.to_string());
            }
        }
    }
    let remaining = inventory
        .iter()
        .filter(|i| !moved.contains(&i.0))
        .copied()
        .collect::<Vec<_>>();
    next = crate::period_inventory::write_remaining_inventory(&next, &remaining, now)?;
    next["medal_inventory"] = serde_json::to_value(bag).map_err(|_| invalid())?;
    let mut after = row.clone();
    after.state_json = next.to_string();
    Ok(after)
}

/// Fixed fd72 GrowthDungeons.WornFame.cs f7730e5e L83–94 numeric
/// contribution for an independently observed ordinary gem-field branch.
/// No role or inventory is read here. No state, compatibility decision or
/// admission result is returned. This deliberately covers only the existing
/// complete 52 ordinary source gems, not restricted or modded gems.
/// An absent observation is different from an observed empty string.
pub fn observe_ordinary_medal_gem_fame_field(
    observed_field: Option<&str>,
    initial_missing: bool,
) -> Result<Option<dof100_domain::native_medal_metadata::ObservedMedalGemFameSubtotal>, StoreError>
{
    use dof100_domain::native_medal_metadata::{
        ObservedMedalGem, ObservedMedalGemFameSubtotal, PreclassifiedMedalAttributes,
        observed_medal_gem_fame_subtotal,
    };
    let Some(field) = observed_field else {
        return Ok(None);
    };
    let result = |missing| {
        Some(ObservedMedalGemFameSubtotal {
            subtotal: 0,
            missing,
        })
    };
    if field.is_empty() {
        return Ok(result(initial_missing));
    }
    // The original Uri.IsHexDigit check is ASCII-only. Do not broaden the
    // existing transaction decoder or accept a plus sign as a hex digit.
    if !field.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(result(true));
    }
    let Some(bytes) = hex8(field) else {
        return Ok(result(true));
    };
    let markers: Vec<_> = bytes
        .chunks_exact(2)
        .map(|pair| i32::from(i16::from_le_bytes([pair[0], pair[1]])))
        .collect();
    let attributes = markers
        .iter()
        .map(|&marker| {
            if marker <= 0 {
                return Ok(None);
            }
            Ok(
                crate::medal_gem_ordinary::observed_ordinary_gem_attributes(89999 + marker as u32)?
                    .map(|attributes| attributes.iter().map(String::as_str).collect::<Vec<_>>()),
            )
        })
        .collect::<Result<Vec<_>, StoreError>>()?;
    let observations: Vec<_> = markers
        .iter()
        .zip(&attributes)
        .map(|(&occupancy_marker, attributes)| ObservedMedalGem {
            occupancy_marker,
            attributes: match attributes {
                Some(values) => PreclassifiedMedalAttributes::Compatible(values),
                None => PreclassifiedMedalAttributes::Unknown,
            },
        })
        .collect();
    Ok(observed_medal_gem_fame_subtotal(
        &observations,
        initial_missing,
    ))
}

#[cfg(test)]
mod ordinary_medal_gem_fame_field_tests {
    use super::observe_ordinary_medal_gem_fame_field;
    use dof100_domain::native_medal_metadata::ObservedMedalGemFameSubtotal;

    fn expected(subtotal: u32, missing: bool) -> Option<ObservedMedalGemFameSubtotal> {
        Some(ObservedMedalGemFameSubtotal { subtotal, missing })
    }

    #[test]
    fn observed_signed_little_endian_markers_keep_original_subtotal_order() {
        // 90000 and 90001 share physical defense; 90010 magical defense.
        // These are detached public source code vectors, not installed items.
        for (field, subtotal, missing) in [
            ("01000B0015001F00", 80, false),
            ("010002000B000080", 40, true),
            ("0100020003000400", 20, true),
            ("0000FFFF00800000", 0, false),
            ("C9000100FF7F0000", 20, true),
        ] {
            assert_eq!(
                observe_ordinary_medal_gem_fame_field(Some(field), false).unwrap(),
                expected(subtotal, missing)
            );
            assert_eq!(
                observe_ordinary_medal_gem_fame_field(Some(field), true).unwrap(),
                expected(subtotal, true)
            );
        }
        assert_eq!(
            observe_ordinary_medal_gem_fame_field(Some("01000b0015001f00"), false).unwrap(),
            expected(80, false)
        );
    }

    #[test]
    fn observed_empty_absent_and_malformed_hex_are_distinct() {
        for missing in [false, true] {
            assert_eq!(
                observe_ordinary_medal_gem_fame_field(None, missing).unwrap(),
                None
            );
            assert_eq!(
                observe_ordinary_medal_gem_fame_field(Some(""), missing).unwrap(),
                expected(0, missing)
            );
            for malformed in [
                "0",
                "000000000000000000",
                "+100000000000000",
                "zz00000000000000",
                "ａｂ0000000000",
            ] {
                assert_eq!(
                    observe_ordinary_medal_gem_fame_field(Some(malformed), missing).unwrap(),
                    expected(0, true)
                );
            }
        }
    }
}

#[cfg(test)]
mod medal_socket_display_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn existing_medal_inventory_reader_displays_only_source_hex_digits() {
        let item = 100380017u32;
        let mut expected_row = [0u8; 153];
        expected_row[..2].copy_from_slice(&2u16.to_le_bytes());
        expected_row[2..6].copy_from_slice(&item.to_le_bytes());
        expected_row[6..10].copy_from_slice(&999999998u32.to_le_bytes());
        expected_row[10] = 3;
        let valid = [0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89];
        for (field, displayed) in [
            ("ABCDEF0123456789", valid),
            ("abcdef0123456789", valid),
            ("+100000000000000", [0; 8]),
            ("ABCDEF012345678", [0; 8]),
            ("ABCDEF01234567890", [0; 8]),
            ("zz00000000000000", [0; 8]),
            ("", [0; 8]),
        ] {
            let state = json!({"medal_inventory": [{
                "Slot": 2, "Item": item, "Count": 1, "Gems": field, "Upgrade": 3
            }]});
            let before = state.clone();
            let mut expected = vec![38, 1, 0];
            let mut row = expected_row;
            row[101..109].copy_from_slice(&displayed);
            expected.extend(row);
            assert_eq!(medal_inventory_state(&state).unwrap(), expected);
            assert_eq!(state, before);
        }
    }
}
