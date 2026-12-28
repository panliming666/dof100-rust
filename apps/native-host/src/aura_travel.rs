//! Factory aura travel: only an active, actually worn source aura and a
//! source destination also covered by the existing native town lifecycle.
//! No mod entitlement, external service or ownership override is accepted.
use crate::{
    store::{CharacterRecord, StoreError},
    town_movement::resume::Position,
};
use serde::Deserialize;
use std::{collections::BTreeSet, sync::OnceLock};
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Destination {
    town: u32,
    area: u8,
    level: u8,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    auras: Vec<i64>,
    destinations: Vec<Destination>,
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let c: Catalog =
            serde_json::from_slice(include_bytes!("../resources/native-entry/aura-travel.json"))
                .map_err(|_| invalid())?;
        if c.auras.len() != 229
            || c.destinations.len() != 143
            || c.auras.iter().collect::<BTreeSet<_>>().len() != 229
            || c.destinations
                .iter()
                .map(|d| (d.town, d.area))
                .collect::<BTreeSet<_>>()
                .len()
                != 143
        {
            return Err(invalid());
        }
        Ok(c)
    })
    .as_ref()
    .map_err(|e| *e)
}
pub(crate) const INVALID: &str = "请在城镇重新打开光环传送窗口。";
pub(crate) const NO_AURA: &str = "请先穿戴具有城镇传送功能的光环。";
pub(crate) const DESTINATION: &str = "当前目的地不可用，请重新选择。";
pub(crate) fn denial() -> Vec<u8> {
    vec![0, 20, 0, 0, 0, 0, 0]
}
fn owned_aura(row: &CharacterRecord, now: i64) -> Result<bool, StoreError> {
    let state = row.state()?;
    let Some(raw) = state
        .get("worn_avatars")
        .and_then(serde_json::Value::as_array)
    else {
        return Ok(false);
    };
    if raw
        .iter()
        .filter(|v| v.get(0).and_then(serde_json::Value::as_i64) == Some(9))
        .count()
        != 1
    {
        return Ok(false);
    }
    let worn = crate::avatar_inventory::read_worn(&state);
    let Some(aura) = worn.iter().find(|a| a.slot == 9) else {
        return Ok(false);
    };
    if !catalog()?.auras.contains(&aura.item) {
        return Ok(false);
    }
    if aura.period == 3 {
        return Ok(true);
    }
    let (left, _) = crate::avatar_inventory::expiry(aura.period, aura.started, now)?;
    Ok(aura.started > 0 && aura.started <= now && left != u32::MAX)
}
pub(crate) fn plan(
    row: &CharacterRecord,
    body: &[u8],
    now: i64,
) -> Result<Result<Position, String>, StoreError> {
    if body.len() != 18 || body[..8] != [255; 8] {
        return Ok(Err(INVALID.into()));
    }
    let town = u32::from_le_bytes(body[8..12].try_into().map_err(|_| invalid())?);
    let area = body[12];
    let x = u16::from_le_bytes(body[13..15].try_into().map_err(|_| invalid())?);
    let y = u16::from_le_bytes(body[15..17].try_into().map_err(|_| invalid())?);
    let dir = body[17];
    if !owned_aura(row, now)? {
        return Ok(Err(NO_AURA.into()));
    }
    let Some(destination) = catalog()?
        .destinations
        .iter()
        .find(|d| d.town == town && d.area == area)
    else {
        return Ok(Err(DESTINATION.into()));
    };
    if row.level < destination.level {
        return Ok(Err(format!(
            "达到 {} 级后才能传送到这里。",
            destination.level
        )));
    }
    // Until the native runtime's remaining destination coverage is proved,
    // admit only the four source town38 areas with working local movement.
    if town != 38
        || !matches!(area, 0 | 1 | 2 | 4)
        || x > i16::MAX as u16
        || y > i16::MAX as u16
        || dir > 7
    {
        return Ok(Err(DESTINATION.into()));
    }
    Ok(Ok(Position {
        town,
        area: u32::from(area),
        x: i32::from(x),
        y: i32::from(y),
        dir,
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn row(avatar: serde_json::Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "synthetic".into(),
            slot: 0,
            name: "Aura".into(),
            level: 100,
            job: 0,
            state_json: json!({"worn_avatars":avatar}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }
    fn body(town: u32, area: u8) -> Vec<u8> {
        let mut b = vec![255; 8];
        b.extend(town.to_le_bytes());
        b.push(area);
        b.extend(622u16.to_le_bytes());
        b.extend(196u16.to_le_bytes());
        b.push(5);
        b
    }
    #[test]
    fn source_factory_and_live_ownership() {
        assert_eq!(catalog().unwrap().auras.len(), 229);
        let now = 1798300800;
        let worn = row(json!([[9, 101590011, 3, 0, 0]]));
        for area in [0, 1, 2, 4] {
            assert!(plan(&worn, &body(38, area), now).unwrap().is_ok())
        }
        assert!(plan(&worn, &body(38, 3), now).unwrap().is_err());
        assert!(plan(&worn, &body(7, 0), now).unwrap().is_err()); // source listed but unproven native town
        for invalid in [
            row(json!([])),
            row(json!([[9, 101590011, 1, now - 8 * 86400, 0]])),
            row(json!([[8, 101590011, 3, 0, 0]])),
            row(json!([[9, 101590011, 3, 0, 0], [9, 101590011, 3, 0, 0]])),
        ] {
            assert_eq!(
                plan(&invalid, &body(38, 0), now).unwrap(),
                Err(NO_AURA.to_owned())
            )
        }
    }
}
