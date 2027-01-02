//! Original avatar records, capacity, option repair and variable color fields.
use crate::store::{CharacterRecord, StoreError};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::OnceLock};

// Keep the original 1/2/3 record encoding. Only verified growth rewards
// may carry a literal day count, never arbitrary values supplied on purchase.
pub(crate) fn valid_period(item: i64, period: impl Into<i64>) -> bool {
    let p = period.into();
    // Reading an existing reward must not depend on the currently loaded shop.
    // Issuance separately verifies the catalog choice and duration at C160.
    // S adds exactly the 49 weapon avatars of selector 490700958.
    const FIFTEEN: [i64; 77] = [
        101600037, 101600038, 101600039, 101600040, 101600041, 102600033, 102600034, 102600035,
        102600036, 102600037, 103600033, 103600034, 103600035, 103600036, 103600037, 104600033,
        104600034, 104600035, 104600036, 104600037, 105600032, 105600033, 105600034, 105600035,
        105600036, 106501054, 106501055, 106501059, 106501060, 106501061, 106511045, 106511046,
        106511047, 106520969, 106520970, 106520971, 106530905, 106530906, 106541036, 106541037,
        106541041, 106541042, 106541043, 106550983, 106550984, 106550988, 106550989, 106550990,
        106561026, 106561027, 106561028, 106561029, 106561030, 107600028, 107600029, 107600030,
        107600031, 107600032, 108600040, 108600041, 108600042, 108600043, 108600044, 109600029,
        109600030, 109600031, 109600032, 112600033, 112600034, 112600035, 112600036, 112600037,
        413600010, 413600011, 413600012, 414600006, 414600007,
    ];
    (1..=3).contains(&p)
        || (p == 120 && item == 113590008)
        || (p == 15 && FIFTEEN.binary_search(&item).is_ok())
}
pub(crate) fn duration(period: impl Into<i64>) -> i64 {
    let days = match period.into() {
        1 => 7,
        n @ (15 | 120) => n,
        _ => 30,
    };
    days * 86400
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Clone)]
pub struct Avatar {
    pub slot: i32,
    pub item: i64,
    pub period: i32,
    pub started: i64,
    pub count: i64,
    pub ability: i32,
}
fn number(v: &Value, default: i64) -> Result<i64, StoreError> {
    if v.is_number() {
        v.as_i64().ok_or_else(invalid)
    } else {
        Ok(default)
    }
}
fn parse(state: &Value, key: &str, bag: bool) -> Result<Vec<Avatar>, StoreError> {
    let Some(rows) = state.get(key).and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    let mut out = Vec::new();
    for raw in rows {
        let Some(r) = raw
            .as_array()
            .filter(|r| r.len() >= if bag { 6 } else { 5 })
        else {
            continue;
        };
        let slot = i32::try_from(number(&r[0], -1)?).map_err(|_| invalid())?;
        let item = number(&r[1], 0)?;
        let period = i32::try_from(number(&r[2], 0)?).map_err(|_| invalid())?;
        let started = number(&r[3], 0)?;
        let count = if bag { number(&r[4], 0)? } else { 1 };
        let ability =
            i32::try_from(number(&r[if bag { 5 } else { 4 }], 0)?).map_err(|_| invalid())?;
        if slot >= 0 && item > 0 && valid_period(item, period) && count > 0 {
            out.push(Avatar {
                slot,
                item,
                period,
                started,
                count,
                ability,
            });
        }
    }
    Ok(out)
}
pub fn read_bag(state: &Value) -> Vec<Avatar> {
    parse(state, "avatar_inventory", true).unwrap_or_default()
}
pub fn read_worn(state: &Value) -> Vec<Avatar> {
    parse(state, "worn_avatars", false).unwrap_or_default()
}
pub fn extra_slots(state: &Value) -> u16 {
    let mut stage = match state.get("avatar_expansion_stage") {
        None => 0,
        Some(v) => match v.as_i64().filter(|v| (0..=45).contains(v)) {
            Some(s) => s,
            None => return 0,
        },
    };
    if let Some(rows) = state
        .get("avatar_inventory")
        .and_then(Value::as_array)
        .filter(|_| stage < 11)
    {
        for raw in rows {
            let Some(r) = raw.as_array().filter(|r| r.len() >= 6) else {
                continue;
            };
            if r[1].as_i64().is_none_or(|id| id <= 0)
                || r[2]
                    .as_i64()
                    .is_none_or(|p| !valid_period(r[1].as_i64().unwrap_or_default(), p))
                || r[4].as_i64().is_none_or(|c| c <= 0)
            {
                continue;
            }
            if let Some(slot) = r[0].as_i64().filter(|s| (120..=201).contains(s)) {
                stage = stage.max((slot - 119 + 7) / 8);
            }
        }
    }
    (stage * 8) as u16
}
pub fn expiry(period: i32, started: i64, now: i64) -> Result<(u32, u32), StoreError> {
    if period == 3 {
        return Ok((0, 0));
    }
    let end = started.checked_add(duration(period)).ok_or_else(invalid)?;
    let remaining = if end <= now {
        u32::MAX
    } else {
        end.checked_sub(now)
            .ok_or_else(invalid)?
            .min(i64::from(i32::MAX)) as u32
    };
    Ok((remaining, end as u32))
}
// The original display serializes an unchecked signed deadline as u32. A
// positive overflow is already expired for real Unix time, not a usable item.
// Keep the stricter expiry calculation for all state-changing callers.
fn display_expiry(period: i32, started: i64, now: i64) -> Result<(u32, u32), StoreError> {
    use dof100_domain::native_avatar_period_display::{
        ObservedAvatarPeriod, observe_avatar_period_display,
    };
    // The existing avatar read already supplies all three source fields.
    // Reuse the typed normal display calculation, keeping the legacy
    // unchecked display behavior for values outside its verified domain.
    if matches!(period, 15 | 120) {
        return expiry(period, started, now);
    }
    if let Ok(display) = observe_avatar_period_display(ObservedAvatarPeriod {
        raw_period: Some(period),
        purchased_at_unix: Some(started),
        now_unix: Some(now),
    }) {
        return Ok((display.remaining_value, display.expires_at));
    }
    if now >= 0 && (1..=2).contains(&period) {
        let duration = if period == 1 { 7 * 86400 } else { 30 * 86400 };
        if started.checked_add(duration).is_none() {
            return Ok((u32::MAX, started.wrapping_add(duration) as u32));
        }
    }
    expiry(period, started, now)
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AvatarOptionCatalog {
    schema: u32,
    source_commit: String,
    repairs: BTreeMap<i64, i32>,
}
impl AvatarOptionCatalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        static DATA: OnceLock<Result<AvatarOptionCatalog, StoreError>> = OnceLock::new();
        DATA.get_or_init(|| {
            let c: Self = serde_json::from_slice(include_bytes!(
                "../resources/native-entry/avatar-option-repairs.json"
            ))
            .map_err(|_| invalid())?;
            if c.schema != 1
                || c.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                || c.repairs.len() != 859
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
            "../resources/native-entry/avatar-option-repairs.json"
        ))
        .map_err(|_| invalid())
    }
    pub fn normalize(&self, row: &CharacterRecord) -> Result<CharacterRecord, StoreError> {
        let mut state = row.state()?;
        let mut bag = read_bag(&state);
        let mut worn = read_worn(&state);
        let mut changed = false;
        for a in bag.iter_mut().chain(&mut worn) {
            if let Some(repair) = self.repairs.get(&a.item).filter(|_| a.ability == 0) {
                a.ability = *repair;
                changed = true;
            }
        }
        if !changed {
            return Ok(row.clone());
        }
        bag.sort_by_key(|a| a.slot);
        worn.sort_by_key(|a| a.slot);
        state["avatar_inventory"] = json!(
            bag.iter()
                .map(|a| json!([a.slot, a.item, a.period, a.started, a.count, a.ability]))
                .collect::<Vec<_>>()
        );
        state["worn_avatars"] = json!(
            worn.iter()
                .map(|a| json!([a.slot, a.item, a.period, a.started, a.ability]))
                .collect::<Vec<_>>()
        );
        let mut result = row.clone();
        result.state_json = state.to_string();
        Ok(result)
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AvatarTint {
    #[serde(default)]
    pub item: i64,
    #[serde(default)]
    pub color: u16,
}
pub fn tints(state: &Value) -> Result<BTreeMap<i32, Option<AvatarTint>>, StoreError> {
    state
        .get("avatar_dyes")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value(v.clone()).map_err(|_| invalid()))
        .transpose()
        .map(Option::unwrap_or_default)
}
fn add_color(bytes: &mut Vec<u8>, at: usize, color: u16) {
    if !(1..=47).contains(&color) || at + 4 > bytes.len() || bytes[at..at + 4] != [0; 4] {
        return;
    }
    let mut replacement = 4u32.to_le_bytes().to_vec();
    replacement.extend(color.to_le_bytes());
    replacement.extend([0; 2]);
    bytes.splice(at..at + 4, replacement);
}
pub fn bag_row(a: &Avatar, now: i64) -> Result<Vec<u8>, StoreError> {
    let (value, end) = display_expiry(a.period, a.started, now)?;
    let mut row = vec![0; 168];
    row[0] = 1;
    row[1] = 1;
    row[3..5].copy_from_slice(&(a.slot.clamp(0, 65535) as u16).to_le_bytes());
    row[5..9].copy_from_slice(&(a.item.clamp(0, i64::from(u32::MAX)) as u32).to_le_bytes());
    row[9..13].copy_from_slice(&value.to_le_bytes());
    row[14..16].copy_from_slice(&(a.ability.clamp(0, 65535) as u16).to_le_bytes());
    row[59..63].copy_from_slice(&end.to_le_bytes());
    Ok(row)
}
pub(crate) fn bag_delta(row: &CharacterRecord, slot: u16, now: i64) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let avatar = read_bag(&state)
        .into_iter()
        .find(|a| a.slot == i32::from(slot))
        .unwrap_or(Avatar {
            slot: i32::from(slot),
            item: 0,
            period: 3,
            started: 0,
            count: 1,
            ability: 0,
        });
    let mut bytes = bag_row(&avatar, now)?;
    let colors = tints(&state)?;
    if let Some(tint) = colors
        .get(&avatar.slot)
        .and_then(Option::as_ref)
        .filter(|t| t.item == avatar.item)
    {
        add_color(&mut bytes, 160, tint.color);
    }
    Ok(bytes)
}
pub fn bag_body(row: &CharacterRecord, now: i64) -> Result<Vec<u8>, StoreError> {
    let state = row.state()?;
    let items = read_bag(&state);
    let colors = tints(&state)?;
    let mut out = vec![1];
    out.extend(extra_slots(&state).to_le_bytes());
    out.extend((items.len() as u16).to_le_bytes());
    for a in items {
        let mut bytes = bag_row(&a, now)?;
        let item = i64::from(u32::from_le_bytes(
            bytes[5..9].try_into().map_err(|_| invalid())?,
        ));
        if let Some(t) = colors
            .get(&a.slot.clamp(0, 65535))
            .and_then(Option::as_ref)
            .filter(|t| t.item == item)
        {
            add_color(&mut bytes, 160, t.color);
        }
        out.extend(&bytes[3..]);
    }
    Ok(out)
}
pub fn actor_row(
    slot: u8,
    item: u32,
    period: i32,
    started: i64,
    ability: i32,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let (value, end) = display_expiry(period, started, now)?;
    let mut bytes = vec![0; 123];
    bytes[0] = slot;
    bytes[1..5].copy_from_slice(&item.to_le_bytes());
    bytes[5..9].copy_from_slice(&value.to_le_bytes());
    bytes[10..12].copy_from_slice(&(ability.clamp(0, 65535) as u16).to_le_bytes());
    bytes[39..43].copy_from_slice(&end.to_le_bytes());
    for (at, v) in [
        (57, 4u32),
        (65, 8),
        (78, 5),
        (87, 1),
        (92, 1),
        (97, 1),
        (106, 4),
        (114, 5),
    ] {
        bytes[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
    Ok(bytes)
}
pub(crate) fn color_actor(bytes: &mut Vec<u8>, colors: &BTreeMap<i32, Option<AvatarTint>>) {
    let slot = bytes[0];
    if slot > 7 || bytes[30..34] != [0; 4] {
        return;
    }
    let item = i64::from(u32::from_le_bytes(bytes[1..5].try_into().expect("item")));
    if let Some(t) = colors
        .get(&(65536 + i32::from(slot)))
        .and_then(Option::as_ref)
        .filter(|t| t.item == item)
    {
        add_color(bytes, 34, t.color);
    }
}
pub(crate) fn color_scene(bytes: &mut Vec<u8>, state: &Value) -> Result<(), StoreError> {
    let colors = tints(state)?;
    let rows =
        151 + u32::from_le_bytes(bytes[147..151].try_into().map_err(|_| invalid())?) as usize + 6;
    if rows < 157 || rows + 350 > bytes.len() || bytes[rows - 1] != 14 {
        return Err(invalid());
    }
    for part in (0..=7).rev() {
        let at = rows + part * 25;
        // Source Scene also matches the actual row's part index.
        if bytes[at] != part as u8 {
            continue;
        }
        let item = i64::from(u32::from_le_bytes(
            bytes[at + 1..at + 5].try_into().map_err(|_| invalid())?,
        ));
        if let Some(t) = colors
            .get(&(65536 + part as i32))
            .and_then(Option::as_ref)
            .filter(|t| t.item == item)
        {
            add_color(bytes, at + 5, t.color);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn existing_timed_rewards_survive_without_the_issuing_shop() {
        let s = serde_json::json!({"avatar_inventory":[[0,113590008,120,123,1,0],[1,106501054,15,123,1,0],[2,113590008,15,123,1,0]],"worn_avatars":[[9,113590008,120,123,0]]});
        assert_eq!(super::read_bag(&s).len(), 2);
        assert_eq!(super::read_worn(&s).len(), 1);
        assert!(!super::valid_period(106501054, 120));
    }

    use super::*;

    // Two original regular avatar price families proved by the fixed C#
    // pure oracle. This test-local read is not a shop or purchase catalog:
    // it cannot grant a role any item, deduct funds, or select a bag slot.
    fn detached_ordinary_avatar_price_period(commodity: u32) -> Option<(u32, u8, u32)> {
        match commodity {
            120036 => Some((39000, 1, 200)),
            120037 => Some((39000, 2, 440)),
            120038 => Some((39000, 3, 1320)),
            120000 => Some((39032, 1, 300)),
            120001 => Some((39032, 2, 660)),
            120002 => Some((39032, 3, 4500)),
            _ => None,
        }
    }

    #[test]
    fn original_detached_avatar_price_period_observation_only() {
        // Independently captured original source rows, not client-selected
        // amounts or a generic formula inferred from a price.
        let mut offers = 0;
        let mut period_matches = 0;
        let mut period_mismatches = 0;
        for (item, first, prices) in [
            (39000, 120036, [200, 440, 1320]),
            (39032, 120000, [300, 660, 4500]),
        ] {
            for (index, price) in prices.into_iter().enumerate() {
                let period = u8::try_from(index + 1).unwrap();
                let commodity = first + u32::try_from(index).unwrap();
                let original = detached_ordinary_avatar_price_period(commodity).unwrap();
                assert_eq!(original, (item, period, price));
                assert!(original.2 > 0);
                for requested in 0..=4 {
                    if requested == original.1 {
                        period_matches += 1;
                    } else {
                        period_mismatches += 1;
                    }
                }
                offers += 1;
            }
        }
        assert_eq!(detached_ordinary_avatar_price_period(0), None);
        assert_eq!(detached_ordinary_avatar_price_period(u32::MAX), None);
        // Adjacent but unobserved commodities are deliberately not modeled.
        assert_eq!(detached_ordinary_avatar_price_period(120039), None);
        assert_eq!(detached_ordinary_avatar_price_period(120003), None);
        assert_eq!((offers, period_matches, period_mismatches), (6, 6, 24));
    }

    #[test]
    fn original_avatar_display_deadline_overflow_is_expired_only() {
        let now = 1_700_000_000;
        let duration = 7 * 86400;
        let started = i64::MAX;
        let wrapped_end = started.wrapping_add(duration) as u32;
        let mut role = CharacterRecord {
            id: 1,
            account_id: String::new(),
            slot: 0,
            name: String::new(),
            level: 1,
            job: 0,
            state_json: json!({
                "avatar_inventory": [[0, 10, 1, now, 1, 0], [1, 11, 1, started, 1, 0],
                    [2, 12, 1, now - duration, 1, 0]],
                "worn_avatars": [[0, 10, 1, now, 0], [1, 11, 1, started, 0],
                    [2, 12, 1, now - duration, 0]]
            })
            .to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        };
        let original = role.clone();
        let body = bag_body(&role, now).unwrap();
        let actors = |r: &CharacterRecord| {
            read_worn(&r.state().unwrap())
                .iter()
                .map(|a| {
                    actor_row(
                        a.slot as u8,
                        a.item as u32,
                        a.period,
                        a.started,
                        a.ability,
                        now,
                    )
                    .unwrap()
                })
                .collect::<Vec<_>>()
        };
        let detailed = actors(&role);
        assert_eq!(role, original);
        let mut expected = role.state().unwrap();
        expected["avatar_inventory"][1][3] = json!(now - duration);
        expected["worn_avatars"][1][3] = json!(now - duration);
        role.state_json = expected.to_string();
        let mut expected_body = bag_body(&role, now).unwrap();
        // Each item retains the original row; only its serialized deadline differs.
        let second = 5 + 165;
        expected_body[second + 56..second + 60].copy_from_slice(&wrapped_end.to_le_bytes());
        assert_eq!(body, expected_body);
        let mut expected_actors = actors(&role);
        expected_actors[1][39..43].copy_from_slice(&wrapped_end.to_le_bytes());
        assert_eq!(detailed, expected_actors);
        assert_eq!(&detailed[0][5..9], &(duration as u32).to_le_bytes());
        assert_eq!(&detailed[1][5..9], &u32::MAX.to_le_bytes());
        assert_eq!(&detailed[2][5..9], &u32::MAX.to_le_bytes());
        assert_eq!(display_expiry(3, started, now).unwrap(), (0, 0));
        assert_eq!(
            display_expiry(2, started, now).unwrap(),
            (u32::MAX, started.wrapping_add(30 * 86400) as u32)
        );
        assert!(expiry(1, started, now).is_err());
        assert!(expiry(2, started, now).is_err());
        assert_eq!(
            original.state().unwrap()["avatar_inventory"][1][3],
            json!(started)
        );
    }

    #[test]
    fn existing_avatar_read_reuses_normal_period_math_without_changing_legacy_boundary() {
        let started = 1_700_000_000_i64;
        for (period, duration) in [(1, 604_800_i64), (2, 2_592_000_i64)] {
            let end = started + duration;
            for (now, remaining) in [
                (started, duration as u32),
                (end - 1, 1),
                (end, u32::MAX),
                (end + 1, u32::MAX),
            ] {
                assert_eq!(
                    display_expiry(period, started, now).unwrap(),
                    (remaining, end as u32)
                );
                assert_eq!(
                    display_expiry(period, started, now),
                    expiry(period, started, now)
                );
            }
        }
        assert_eq!(display_expiry(3, started, started).unwrap(), (0, 0));
        // Out-of-scope old display inputs still retain the existing fallback;
        // no state-changing expiry check is replaced by this display helper.
        for (period, start, now) in [
            (0, started, started),
            (1, -1, started),
            (1, i64::from(u32::MAX), started),
            (3, i64::MIN, -1),
        ] {
            assert_eq!(
                display_expiry(period, start, now),
                expiry(period, start, now)
            );
        }
        assert_eq!(
            display_expiry(1, i64::MAX, started).unwrap(),
            (u32::MAX, i64::MAX.wrapping_add(604_800) as u32)
        );
    }
}

#[cfg(test)]
mod scene_part_display_tests {
    use super::*;

    #[test]
    fn existing_scene_tint_requires_source_part_and_matching_item() {
        // Detached internal display image only, not a real role, item or dye.
        let part = 2usize;
        let rows = 157usize;
        let at = rows + part * 25;
        let item = 39000u32;
        let mut template = vec![0u8; 511];
        template[rows - 1] = 14;
        for n in 0..14 {
            template[rows + n * 25] = n as u8;
        }
        template[at + 1..at + 5].copy_from_slice(&item.to_le_bytes());
        for (part_id, recorded_item, color, expect_color) in [
            (2, item, 17, true),
            (3, item, 17, false),
            (2, item + 1, 17, false),
            (2, item, 0, false),
            (2, item, 48, false),
        ] {
            let mut image = template.clone();
            image[at] = part_id;
            let state = json!({
                "avatar_dyes": {
                    "65538": {"Item":recorded_item,"Color":color}
                }
            });
            let original_state = state.clone();
            let mut expected = image.clone();
            if expect_color {
                expected.splice(at + 5..at + 9, [4, 0, 0, 0, 17, 0, 0, 0]);
            }
            color_scene(&mut image, &state).unwrap();
            assert_eq!(image, expected);
            assert_eq!(state, original_state);
        }
        let state = json!({});
        let mut image = template.clone();
        color_scene(&mut image, &state).unwrap();
        assert_eq!(image, template);
    }
}
