//! fd72 source bag equipment/position protection and ordered restoration.
//! These records protect existing positions; no item or account right is granted.
use crate::{
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use serde::{
    Deserialize, Deserializer,
    de::{IgnoredAny, MapAccess, SeqAccess, Visitor},
};
use std::{collections::BTreeSet, fmt};

pub const EQUIPMENT: &str = "equipment_lock";
pub const POSITION: &str = "sort_lock";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub opcode: u16,
    pub slot: u16,
}
pub fn request(opcode: u16, body: &[u8]) -> Option<Request> {
    if !matches!(opcode, 267 | 268 | 705 | 706)
        || !(body.len() == 3 || body.len() == if opcode == 268 { 16 } else { 8 })
        || body[0] != 0
        || body[3..].iter().any(|&value| value != 0)
    {
        return None;
    }
    Some(Request {
        opcode,
        slot: u16::from_le_bytes([body[1], body[2]]),
    })
}
pub fn reply(slot: u16) -> Vec<u8> {
    vec![1, 0, slot as u8, (slot >> 8) as u8, 0, 0, 0, 0]
}
pub fn lock_state(slot: u16, locked: bool) -> Vec<u8> {
    vec![
        1,
        0,
        0,
        slot as u8,
        (slot >> 8) as u8,
        u8::from(locked),
        0,
        0,
    ]
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}

#[derive(Clone, Debug)]
pub enum Plan {
    Reject,
    /// No catalogue claim is made for this already-held item.
    Unmapped(i64),
    Keep,
    Save(CharacterRecord),
}

/// Source PlanProtection. The category provider must describe the original
/// item, never infer its category from the currently occupied legacy position.
pub fn plan(
    row: &CharacterRecord,
    request: Request,
    now: i64,
    mut category: impl FnMut(i64) -> Result<Option<(i32, i32)>, StoreError>,
) -> Result<Plan, StoreError> {
    let Request { opcode, slot } = request;
    if !matches!(opcode, 267 | 268 | 705 | 706) || !(3..=360).contains(&slot) {
        return Ok(Plan::Reject);
    }
    let mut state = row.state()?;
    let root = state.as_object_mut().ok_or(StoreError::InvalidRecord)?;
    let field = if matches!(opcode, 267 | 268) {
        EQUIPMENT
    } else {
        POSITION
    };
    if root
        .get(field)
        .is_some_and(|value| !value.is_null() && !value.is_object())
    {
        return Ok(Plan::Reject);
    }
    let key = slot.to_string();
    if matches!(opcode, 267 | 705) {
        let inventory = crate::period_inventory::effective_inventory(&row.state()?, now);
        let matching: Vec<_> = inventory
            .iter()
            .filter(|entry| entry.0 == i32::from(slot))
            .collect();
        let [entry] = matching.as_slice() else {
            return Ok(Plan::Reject);
        };
        let Some((first, last)) = category(entry.1)? else {
            return Ok(Plan::Unmapped(entry.1));
        };
        let extra = crate::tutorial_flags::expansion(&row.state()?);
        let last = if matches!(first, 9 | 65 | 121 | 177 | 233) {
            last.min(first + 31 + extra)
        } else {
            last
        };
        let allowed = if (3..=8).contains(&slot) {
            matches!(first, 9 | 65)
        } else {
            (first..=last).contains(&i32::from(slot))
        };
        if !allowed || opcode == 267 && first != 9 {
            return Ok(Plan::Reject);
        }
        if root
            .get(field)
            .and_then(serde_json::Value::as_object)
            .is_some_and(|map| map.contains_key(&key))
        {
            return Ok(Plan::Keep);
        }
        if root.get(field).is_none_or(serde_json::Value::is_null) {
            root.insert(field.into(), serde_json::json!({}));
        }
        root[field]
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .insert(key, serde_json::json!(entry.1));
    } else {
        let Some(map) = root
            .get_mut(field)
            .and_then(serde_json::Value::as_object_mut)
        else {
            return Ok(Plan::Keep);
        };
        if map.shift_remove(&key).is_none() {
            return Ok(Plan::Keep);
        }
        if map.is_empty() {
            root.shift_remove(field);
        }
    }
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(Plan::Save(next))
}

// JsonNode.Parse creates dictionaries lazily. Preserve raw key order locally,
// including aliases, and delay duplicate lock-key errors until that family is
// enumerated. A later sort-map error must not erase earlier equipment frames.
#[derive(Default)]
struct LockKeys(Option<Vec<String>>);
impl<'de> Deserialize<'de> for LockKeys {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct KeysVisitor;
        impl<'de> Visitor<'de> for KeysVisitor {
            type Value = LockKeys;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a source lock node")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<LockKeys, M::Error> {
                let mut keys = Vec::new();
                while let Some(key) = map.next_key::<String>()? {
                    map.next_value::<IgnoredAny>()?;
                    keys.push(key);
                }
                Ok(LockKeys(Some(keys)))
            }
            fn visit_seq<S: SeqAccess<'de>>(self, mut values: S) -> Result<LockKeys, S::Error> {
                while values.next_element::<IgnoredAny>()?.is_some() {}
                Ok(LockKeys(None))
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<LockKeys, E> {
                Ok(LockKeys(None))
            }
            fn visit_none<E: serde::de::Error>(self) -> Result<LockKeys, E> {
                Ok(LockKeys(None))
            }
            fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<LockKeys, E> {
                Ok(LockKeys(None))
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<LockKeys, E> {
                Ok(LockKeys(None))
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<LockKeys, E> {
                Ok(LockKeys(None))
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<LockKeys, E> {
                Ok(LockKeys(None))
            }
            fn visit_str<E: serde::de::Error>(self, _: &str) -> Result<LockKeys, E> {
                Ok(LockKeys(None))
            }
        }
        deserializer.deserialize_any(KeysVisitor)
    }
}
#[derive(Default)]
struct ReplayRoot {
    equipment: LockKeys,
    position: LockKeys,
}
impl<'de> Deserialize<'de> for ReplayRoot {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct RootVisitor;
        impl<'de> Visitor<'de> for RootVisitor {
            type Value = ReplayRoot;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a source state object")
            }
            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<ReplayRoot, M::Error> {
                let mut root = ReplayRoot::default();
                let mut seen = BTreeSet::new();
                while let Some(key) = map.next_key::<String>()? {
                    if !seen.insert(key.clone()) {
                        return Err(serde::de::Error::custom("duplicate state key"));
                    }
                    match key.as_str() {
                        EQUIPMENT => root.equipment = map.next_value()?,
                        POSITION => root.position = map.next_value()?,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(root)
            }
        }
        deserializer.deserialize_map(RootVisitor)
    }
}
fn source_depth(raw: &str) -> bool {
    let (mut quoted, mut escaped, mut depth) = (false, false, 0u32);
    for byte in raw.bytes() {
        if quoted {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                quoted = false;
            }
        } else {
            match byte {
                b'"' => quoted = true,
                b'{' | b'[' => {
                    depth += 1;
                    if depth > 64 {
                        return false;
                    }
                }
                b'}' | b']' => depth = depth.saturating_sub(1),
                _ => {}
            }
        }
    }
    true
}
fn replay_slot(key: &str) -> Option<u16> {
    let key = key.trim_matches(|c: char| c == ' ' || ('\t'..='\r').contains(&c));
    let key = key.strip_prefix('+').unwrap_or(key);
    if key.is_empty() || !key.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    key.parse::<u16>()
        .ok()
        .filter(|slot| (3..=360).contains(slot))
}
/// Ordered, per-frame source replay. Storage is not read or written here.
/// Emit errors propagate immediately, preserving the successfully sent prefix.
pub fn replay(
    raw: &str,
    mut emit: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    if !raw.contains(EQUIPMENT) && !raw.contains(POSITION) {
        return Ok(());
    }
    if !source_depth(raw) {
        return Err(StoreError::InvalidRecord);
    }
    let root: ReplayRoot = serde_json::from_str(raw).map_err(|_| StoreError::InvalidRecord)?;
    for (equipment, family) in [(true, root.equipment), (false, root.position)] {
        let Some(keys) = family.0 else {
            continue;
        };
        let mut unique = BTreeSet::new();
        if keys.iter().any(|key| !unique.insert(key)) {
            return Err(StoreError::InvalidRecord);
        }
        for key in keys {
            if let Some(slot) = replay_slot(&key) {
                emit(if equipment {
                    packet(0, 251, lock_state(slot, true))
                } else {
                    packet(1, 705, reply(slot))
                })?;
            }
        }
    }
    Ok(())
}
