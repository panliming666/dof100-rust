//! fd72 read-only bag lock replay. Preserves the original family/key order,
//! key aliases, lazy map errors and per-send failure prefix. No edit routes.
use crate::{store::StoreError, town_entry::EntryPacket};
use serde::{
    Deserialize, Deserializer,
    de::{IgnoredAny, MapAccess, SeqAccess, Visitor},
};
use std::{collections::BTreeSet, fmt};
const EQUIPMENT: &str = "equipment_lock";
const POSITION: &str = "sort_lock";
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn lock_state(slot: u16, locked: bool) -> Vec<u8> {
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
fn reply(slot: u16) -> Vec<u8> {
    vec![1, 0, slot as u8, (slot >> 8) as u8, 0, 0, 0, 0]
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
    // Number.TryParse permits terminating NULs after its numeric/whitespace
    // tail. A whitespace character after a NUL remains invalid.
    let key = key.trim_end_matches('\0');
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
pub fn replay<E: From<StoreError>>(
    raw: &str,
    mut emit: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E> {
    if !raw.contains(EQUIPMENT) && !raw.contains(POSITION) {
        return Ok(());
    }
    if !source_depth(raw) {
        return Err(StoreError::InvalidRecord.into());
    }
    let root: ReplayRoot = serde_json::from_str(raw).map_err(|_| StoreError::InvalidRecord)?;
    for (equipment, family) in [(true, root.equipment), (false, root.position)] {
        let Some(keys) = family.0 else {
            continue;
        };
        let mut unique = BTreeSet::new();
        if keys.iter().any(|key| !unique.insert(key)) {
            return Err(StoreError::InvalidRecord.into());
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
