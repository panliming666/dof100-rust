//! Account dungeon views. Dictionary order and service-day boundaries are native.
use crate::store::{CharacterRecord, StoreError};
use dof100_domain::FatigueDay;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::OnceLock};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct NativeFestivalCatalog {
    schema: u32,
    source: String,
    branch: String,
    commit: String,
    account: Value,
    jars: BTreeMap<u32, String>,
}
static PINNED: OnceLock<Result<NativeFestivalCatalog, StoreError>> = OnceLock::new();
fn merge(default: &Value, saved: &Value) -> Value {
    match (default.as_object(), saved.as_object()) {
        (Some(default), Some(saved)) => {
            let mut out = default.clone();
            for (key, value) in saved {
                out.insert(
                    key.clone(),
                    out.get(key)
                        .map_or_else(|| value.clone(), |d| merge(d, value)),
                );
            }
            Value::Object(out)
        }
        _ => saved.clone(),
    }
}
fn canonical_map(
    account: &mut Value,
    book: Option<&str>,
    field: &str,
    defaults: &Value,
) -> Result<(), StoreError> {
    let parent = match book {
        Some(key) => account.get_mut(key),
        None => Some(account),
    }
    .ok_or_else(invalid)?;
    let entries = parent
        .get(field)
        .and_then(Value::as_object)
        .ok_or_else(invalid)?;
    let mut out = serde_json::Map::new();
    for (key, value) in entries {
        let id = key.parse::<i32>().map_err(|_| invalid())?;
        value.as_object().ok_or_else(invalid)?;
        out.insert(id.to_string(), merge(defaults, value));
    }
    parent[field] = Value::Object(out);
    Ok(())
}
impl NativeFestivalCatalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        PINNED
            .get_or_init(|| {
                let value: Self = serde_json::from_slice(include_bytes!(
                    "../resources/native-entry/festival-defaults.json"
                ))
                .map_err(|_| invalid())?;
                if value.schema != 1
                    || value.source != "panliming666/dof100"
                    || value.branch != "dev"
                    || value.commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
                    || value.account.as_object().is_none_or(|a| a.len() != 56)
                    || value.jars.len() != 40
                {
                    return Err(invalid());
                }
                Ok(value)
            })
            .as_ref()
            .map_err(|e| *e)
    }
    pub fn normalize_account(&self, saved: Option<&Value>) -> Result<Value, StoreError> {
        let mut value = match saved {
            Some(v) => {
                v.as_object().ok_or_else(invalid)?;
                merge(&self.account, v)
            }
            None => self.account.clone(),
        };
        for key in ["Abaddon", "Grave"] {
            value[key].as_object().ok_or_else(invalid)?;
        }
        for field in ["Shallow", "Deep"] {
            canonical_map(
                &mut value,
                Some("Abaddon"),
                field,
                &json!({"Name":null,"Depth":0,"Paid":false,"Received":false}),
            )?;
        }
        canonical_map(
            &mut value,
            Some("Grave"),
            "Members",
            &json!({"Name":null,"Entry":"00000000-0000-0000-0000-000000000000","Best":0,"BonusVisits":0}),
        )?;
        canonical_map(
            &mut value,
            Some("Grave"),
            "Due",
            &json!({"Amount":0,"Jar":0}),
        )?;
        canonical_map(
            &mut value,
            None,
            "DazzleSeats",
            &json!({"Day":0,"Dungeon":0,"Name":null}),
        )?;
        Ok(value)
    }
    pub fn require_supported(&self, account: &Value) -> Result<(), StoreError> {
        // These four fields have a real owner-scoped roster preference and
        // expiry-aware projection. All other activity gates remain intact.
        crate::roster_image::RosterImages::read(Some(account))?;
        for (key, default) in self.account.as_object().ok_or_else(invalid)? {
            if !matches!(
                key.as_str(),
                "Abaddon"
                    | "Grave"
                    | "DazzleWeek"
                    | "DazzleSeats"
                    | "RosterImageGroup"
                    | "RosterImageNumber"
                    | "DestinyImageUntil"
                    | "HasForestImage"
            ) && account.get(key) != Some(default)
            {
                return Err(invalid());
            }
        }
        Ok(())
    }
    pub fn jar_name(&self, id: u32) -> Option<&str> {
        self.jars.get(&id).map(String::as_str)
    }
}
fn int(value: &Value, key: &str) -> Result<i32, StoreError> {
    value
        .get(key)
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(invalid)
}
fn flag(value: &Value, key: &str) -> Result<bool, StoreError> {
    value.get(key).and_then(Value::as_bool).ok_or_else(invalid)
}
fn name(value: &Value) -> Result<&str, StoreError> {
    match value.get("Name") {
        Some(Value::String(v)) => Ok(v),
        Some(Value::Null) | None => Ok(""),
        _ => Err(invalid()),
    }
}
fn prefix(text: &str, limit: usize) -> &str {
    let mut end = text.len().min(limit);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}
fn pit_name(out: &mut Vec<u8>, text: &str) {
    let text = prefix(text, 29).as_bytes();
    out.extend((text.len() as u32).to_le_bytes());
    out.extend(text);
}
fn day(now: i64) -> Result<i32, StoreError> {
    i32::try_from(FatigueDay::from_unix_seconds(now).ordinal() + 719_162).map_err(|_| invalid())
}
pub struct FestivalPacket {
    pub opcode: u16,
    pub body: Vec<u8>,
}
pub fn abaddon_packets(
    account: &Value,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    now: i64,
) -> Result<Vec<FestivalPacket>, StoreError> {
    if row.level < 95 {
        return Ok(Vec::new());
    }
    let book = &account["Abaddon"];
    let today = day(now)?;
    let date = int(book, "Day")?;
    if date > today {
        return Ok(Vec::new());
    }
    let empty = serde_json::Map::new();
    let shallow = if date == today {
        book["Shallow"].as_object().ok_or_else(invalid)?
    } else {
        &empty
    };
    let deep = if date == today {
        book["Deep"].as_object().ok_or_else(invalid)?
    } else {
        &empty
    };
    let mut early = vec![shallow.len() as u8];
    for (key, member) in shallow {
        let id = key.parse::<i32>().map_err(|_| invalid())?;
        early.extend(id.to_le_bytes());
        pit_name(&mut early, name(member)?);
        early.push(int(member, "Depth")?.clamp(0, 10) as u8);
        early.push(u8::from(
            !roster
                .iter()
                .any(|r| i32::from(r.id) == id && r.account_id == row.account_id),
        ));
    }
    let mut later = (deep.len() as u16).to_le_bytes().to_vec();
    for (index, member) in deep.values().enumerate() {
        later.push(index as u8);
        pit_name(&mut later, name(member)?);
        later.extend([
            u8::from(flag(member, "Paid")?),
            u8::from(flag(member, "Received")?),
        ]);
    }
    Ok(vec![
        FestivalPacket {
            opcode: 1722,
            body: early,
        },
        FestivalPacket {
            opcode: 1772,
            body: later,
        },
    ])
}
pub fn grave_body(
    account: &Value,
    row: &CharacterRecord,
    now: i64,
) -> Result<Option<Vec<u8>>, StoreError> {
    if row.level < 100 {
        return Ok(None);
    }
    let week = (day(now)? - 3) / 7;
    let book = &account["Grave"];
    let saved = int(book, "Week")?;
    if saved > week {
        return Ok(None);
    }
    let members = book["Members"].as_object().ok_or_else(invalid)?;
    let mut out = vec![0; 243];
    let key = row.id.to_string();
    use dof100_domain::native_grave_roster_best_display::{
        ObservedPreviousBest, PreviousBestDisplay, describe_grave_roster_bests,
    };
    if saved == week {
        let mut observed_bests = Vec::with_capacity(6);
        for (index, member) in members.values().take(6).enumerate() {
            let text = prefix(name(member)?, 30).as_bytes();
            let offset = index * 40;
            out[offset..offset + text.len()].copy_from_slice(text);
            observed_bests.push(int(member, "Best")?);
        }
        out[240..242].copy_from_slice(&(int(book, "Total")? as u16).to_le_bytes());
        let selected_member = members.contains_key(&key);
        // Preserve the existing read restriction: current members never
        // inspect the prior member's field, including malformed old values.
        let observed_previous = if selected_member {
            ObservedPreviousBest::Unknown
        } else {
            match book["Previous"].get(&key) {
                None => ObservedPreviousBest::Absent,
                Some(v) => ObservedPreviousBest::Present(
                    v.as_i64()
                        .and_then(|n| i32::try_from(n).ok())
                        .ok_or_else(invalid)?,
                ),
            }
        };
        let display =
            describe_grave_roster_bests(&observed_bests, Some(selected_member), observed_previous);
        for (index, best) in display.member_bests.into_iter().enumerate() {
            out[index * 40 + 37] = best;
        }
        match display.previous_best {
            PreviousBestDisplay::HiddenCurrentMember => {}
            PreviousBestDisplay::Displayed(value) => out[242] = value,
            PreviousBestDisplay::Unknown => return Err(invalid()),
        }
    } else if saved == week - 1 {
        let observed_previous = match members.get(&key) {
            Some(v) => ObservedPreviousBest::Present(int(v, "Best")?),
            None => ObservedPreviousBest::Absent,
        };
        let display = describe_grave_roster_bests(&[], Some(false), observed_previous);
        let PreviousBestDisplay::Displayed(value) = display.previous_best else {
            return Err(invalid());
        };
        out[242] = value;
    }
    Ok(Some(out))
}
pub fn dazzle_roster(
    account: &Value,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let today = day(now)?;
    let week = (today - 3) / 7;
    let empty = serde_json::Map::new();
    let seats = if int(account, "DazzleWeek")? == week {
        account["DazzleSeats"].as_object().ok_or_else(invalid)?
    } else {
        &empty
    };
    let mut out = vec![seats.len().min(5) as u8];
    for (key, seat) in seats.iter().take(5) {
        let id = key.parse::<i32>().map_err(|_| invalid())?;
        let text = if id == i32::from(row.id) {
            row.name.as_str()
        } else {
            roster
                .iter()
                .find(|r| i32::from(r.id) == id)
                .map_or(name(seat)?, |r| r.name.as_str())
        };
        out.extend((text.len() as u32).to_le_bytes());
        out.extend(text.as_bytes());
        out.push(u8::from(int(seat, "Day")? == today));
    }
    Ok(out)
}
pub fn roster_packets(
    account: &Value,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
    now: i64,
) -> Result<Vec<FestivalPacket>, StoreError> {
    let mut out = abaddon_packets(account, row, roster, now)?;
    if let Some(body) = grave_body(account, row, now)? {
        out.push(FestivalPacket { opcode: 2052, body });
    }
    if row.level >= 95 {
        out.push(FestivalPacket {
            opcode: 1596,
            body: dazzle_roster(account, row, roster, now)?,
        });
        out.push(FestivalPacket {
            opcode: 1593,
            body: crate::entry_dungeons::dazzlement_window(row, now)?,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod grave_roster_source_projection_tests {
    use super::*;

    #[test]
    fn existing_grave_read_renders_observed_source_best_fields_only() -> Result<(), StoreError> {
        // Synthetic input for the existing pure renderer, not a real
        // player, qualification, event, state write or observed run.
        let now = 1_700_000_000;
        let week = (day(now)? - 3) / 7;
        let mut row = CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            name: "fixture".into(),
            level: 100,
            job: 2,
            state_json: "{}".into(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let mut account = json!({"Grave": {
            "Week": week, "Total": 13,
            "Members": {
                "1":{"Name":"a","Best":-1}, "2":{"Name":"b","Best":101},
                "3":{"Name":"c","Best":35}, "4":{"Name":"d","Best":60},
                "5":{"Name":"e","Best":100}, "6":{"Name":"f","Best":0},
                "7":{"Name":"ignored","Best":"ignored beyond source cap"}
            },
            "Previous": {"1":"not observed for current member","8":123}
        }});
        let before = account.clone();
        let body = grave_body(&account, &row, now)?.ok_or_else(invalid)?;
        assert_eq!(body.len(), 243);
        let bests = std::array::from_fn::<_, 6, _>(|i| body[i * 40 + 37]);
        assert_eq!(bests, [0, 100, 35, 60, 100, 0]);
        assert_eq!(&body[240..243], &[13, 0, 0]);
        assert_eq!(account, before);

        row.id = 8;
        assert_eq!(grave_body(&account, &row, now)?.unwrap()[242], 100);
        row.id = 9;
        assert_eq!(grave_body(&account, &row, now)?.unwrap()[242], 0);
        row.id = 3;
        account["Grave"]["Week"] = json!(week - 1);
        let body = grave_body(&account, &row, now)?.unwrap();
        assert!(body[..242].iter().all(|&b| b == 0));
        assert_eq!(body[242], 35);
        account["Grave"]["Week"] = json!(week + 1);
        assert!(grave_body(&account, &row, now)?.is_none());
        account["Grave"]["Week"] = json!(week);
        row.level = 99;
        assert!(grave_body(&account, &row, now)?.is_none());
        Ok(())
    }
}
