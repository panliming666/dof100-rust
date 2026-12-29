//! Ordinary avatar dyes, including erasure, source eligibility and one
//! transactional inventory/tint update. No new avatar is created by this route.
use crate::store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError};
use crate::town_entry::EntryPacket;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{io::Read, sync::OnceLock};

const FIRST: i64 = 490704668;
const LAST: i64 = 490704737;
const REJECT: &str = "染色未消耗。请选未锁定、可染色的装扮，确认染色剂品级合适且颜色有变化。";
type Range = (u32, u32, u16, u16);
struct Catalog {
    colors: [u8; 70],
    ranges: Vec<Range>,
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn material(item: i64) -> bool {
    (FIRST..=LAST).contains(&item)
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let encoded = include_str!("../resources/native-entry/avatar-dyes.b64")
            .lines()
            .collect::<String>();
        let zipped = STANDARD.decode(encoded).map_err(|_| invalid())?;
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(zipped.as_slice())
            .take(341639)
            .read_to_end(&mut bytes)
            .map_err(|_| invalid())?;
        if bytes.len() != 341638 {
            return Err(invalid());
        }
        let colors: [u8; 70] = bytes[..70].try_into().map_err(|_| invalid())?;
        if colors[0] != 0 || colors[1..].iter().any(|v| !(1..=47).contains(v)) {
            return Err(invalid());
        }
        let mut ranges: Vec<Range> = Vec::new();
        let mut count = 0u64;
        for r in bytes[70..].chunks_exact(12) {
            let first = u32::from_le_bytes(r[..4].try_into().map_err(|_| invalid())?);
            let last = u32::from_le_bytes(r[4..8].try_into().map_err(|_| invalid())?);
            if first == 0 || first > last || ranges.last().is_some_and(|old| old.1 >= first) {
                return Err(invalid());
            }
            count += u64::from(last - first + 1);
            ranges.push((
                first,
                last,
                u16::from_le_bytes([r[8], r[9]]),
                u16::from_le_bytes([r[10], r[11]]),
            ));
        }
        if count != 121082 {
            return Err(invalid());
        }
        Ok(Catalog { colors, ranges })
    })
    .as_ref()
    .map_err(|e| *e)
}
fn color(material_id: i64, avatar: i64, old: u16, job: u8) -> Result<Option<u16>, StoreError> {
    if !material(material_id) {
        return Ok(None);
    }
    let Ok(avatar) = u32::try_from(avatar) else {
        return Ok(None);
    };
    let data = catalog()?;
    let index = data.ranges.partition_point(|range| range.0 <= avatar);
    let Some(range) = index
        .checked_sub(1)
        .and_then(|i| data.ranges.get(i))
        .filter(|r| avatar <= r.1)
    else {
        return Ok(None);
    };
    if material_id == FIRST {
        return Ok((old != 0).then_some(0));
    }
    let mask = if material_id >= 490704716 {
        range.3
    } else {
        range.2
    };
    if job >= 16 || mask & (1u16 << job) == 0 {
        return Ok(None);
    }
    let next = u16::from(data.colors[(material_id - FIRST) as usize]);
    Ok((next != old).then_some(next))
}
fn allowed(state: &Value, slot: i32) -> bool {
    ((3..=8).contains(&slot) || (65..=96 + crate::tutorial_flags::expansion(state)).contains(&slot))
        && !crate::tutorial_flags::locked(state, slot)
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub(crate) fn open_dialog(
    selected: Option<&CharacterRecord>,
    body: &[u8],
    current: bool,
    phase: &str,
    now: i64,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    let compact = body.len() == 10;
    let (list, at) = if compact {
        (0, 2)
    } else if body.len() >= 15 {
        (body[2], 3)
    } else {
        return Ok(None);
    };
    let slot = u16::from_le_bytes([body[0], body[1]]);
    let instance = u32::from_le_bytes(body[at..at + 4].try_into().map_err(|_| invalid())?);
    let code = u32::from_le_bytes(body[at + 4..at + 8].try_into().map_err(|_| invalid())?);
    let deny = || {
        let mut reply = vec![0, 20, 0, list];
        reply.extend(instance.to_le_bytes());
        reply.extend(code.to_le_bytes());
        Some(vec![packet(1, 44, reply)])
    };
    let Some(row) = selected else {
        return Ok(if material(i64::from(code)) {
            deny()
        } else {
            None
        });
    };
    let state = row.state()?;
    let bag = crate::tutorial_flags::inventory(&state, now);
    let slot_i = i32::from(slot);
    let entry = bag.iter().find(|e| e.0 == slot_i);
    if !material(i64::from(code)) && !entry.is_some_and(|e| material(e.1)) {
        return Ok(None);
    }
    let Some(entry) = entry.filter(|e| material(e.1) && e.2 > 0) else {
        return Ok(deny());
    };
    if !current
        || phase != "Town"
        || list != 0
        || !allowed(&state, slot_i)
        || bag.iter().filter(|e| e.0 == slot_i).count() != 1
        || (code != 0 && entry.1 != i64::from(code))
        || compact && code == 0
    {
        return Ok(deny());
    }
    let mut ack = vec![1];
    ack.extend(slot.to_le_bytes());
    ack.push(list);
    ack.extend(instance.to_le_bytes());
    ack.extend((entry.1 as u32).to_le_bytes());
    Ok(Some(vec![
        packet(1, 44, ack),
        packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, slot_i, entry.1, entry.2, 0)?,
        ),
    ]))
}
struct Plan {
    row: CharacterRecord,
    remaining: i64,
    material: i64,
    color: u16,
}
// The lenient display reader may skip an invalid historical row. Never
// consume material when the physical target is ambiguous, even if only one
// of the duplicate rows happens to be renderable.
fn unique_physical_target(state: &Value, target: i32) -> bool {
    state
        .get("avatar_inventory")
        .and_then(Value::as_array)
        .is_some_and(|rows| {
            rows.iter()
                .filter(|row| row.get(0).and_then(Value::as_i64) == Some(i64::from(target)))
                .count()
                == 1
        })
}
fn plan(
    row: &CharacterRecord,
    source: u16,
    target: u16,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    let mut state = row.state()?;
    let old_state = state.clone();
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    let source = i32::from(source);
    if !allowed(&state, source) || bag.iter().filter(|e| e.0 == source).count() != 1 {
        return Ok(None);
    }
    let Some(at) = bag
        .iter()
        .position(|e| e.0 == source && material(e.1) && e.2 > 0)
    else {
        return Ok(None);
    };
    let original = bag[at];
    let avatars = crate::avatar_inventory::read_bag(&state);
    let target = i32::from(target);
    if !unique_physical_target(&state, target)
        || avatars.iter().filter(|a| a.slot == target).count() != 1
    {
        return Ok(None);
    }
    let Some(avatar) = avatars.iter().find(|a| a.slot == target && a.count == 1) else {
        return Ok(None);
    };
    if crate::avatar_inventory::expiry(avatar.period, avatar.started, now)?.0 == u32::MAX
        || state
            .get("avatar_locks")
            .filter(|v| !v.is_null())
            .is_some_and(|v| {
                v.as_object()
                    .is_none_or(|m| m.contains_key(&target.to_string()))
            })
    {
        return Ok(None);
    }
    let mut tint_value = state
        .get("avatar_dyes")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));
    let Some(tints) = tint_value.as_object_mut() else {
        return Ok(None);
    };
    let key = target.to_string();
    let old = if let Some(old) = tints.get(&key) {
        if old["Item"].as_i64() != Some(avatar.item)
            || old["Period"].as_i64() != Some(i64::from(avatar.period))
            || old["Started"].as_i64() != Some(avatar.started)
        {
            return Ok(None);
        }
        let Some(old) = old["Color"].as_u64().and_then(|n| u16::try_from(n).ok()) else {
            return Ok(None);
        };
        old
    } else {
        0
    };
    let Some(next) = color(original.1, avatar.item, old, row.job)? else {
        return Ok(None);
    };
    // Build the original tint record before the inventory writer; preserve all unrelated fields.
    if next == 0 {
        tints.shift_remove(&key);
    } else {
        tints.insert(key,json!({"Item":avatar.item,"Period":avatar.period,"Started":avatar.started,"Color":next}));
    }
    if original.2 == 1 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &old_state, source, false, now) {
            return Ok(None);
        }
    } else {
        bag[at].2 -= 1;
    }
    let Some(mut row) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)?
    else {
        return Ok(None);
    };
    let mut updated = row.state()?;
    if tints.is_empty() {
        updated
            .as_object_mut()
            .ok_or_else(invalid)?
            .shift_remove("avatar_dyes");
    } else {
        updated["avatar_dyes"] = tint_value;
    }
    row.state_json = updated.to_string();
    Ok(Some(Plan {
        row,
        remaining: original.2 - 1,
        material: original.1,
        color: next,
    }))
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) replies: Vec<EntryPacket>,
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    current: bool,
    phase: &str,
    now: i64,
    fixed_revision: Option<i64>,
) -> Result<Outcome, StoreError> {
    let deny = || -> Result<Outcome, StoreError> {
        let mut replies = vec![packet(1, 490, vec![0, 17, 0])];
        if current {
            for short in [false, true] {
                replies.push(packet(
                    0,
                    488,
                    crate::town_entry::activity_body(REJECT, short)?,
                ));
            }
        }
        Ok(Outcome {
            prepared: None,
            replies,
        })
    };
    let Some(selected) = selected.filter(|_| current && phase == "Town" && body.len() == 4) else {
        return deny();
    };
    let source = u16::from_le_bytes([body[0], body[1]]);
    let target = u16::from_le_bytes([body[2], body[3]]);
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
        return deny();
    };
    let row = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &row)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != fixed_revision
    {
        return deny();
    }
    let Some(plan) = plan(&row, source, target, now)? else {
        return deny();
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.row).and_then(
        |physical_next| {
            crate::selection_switch::commit_projection(&snapshot, physical, &physical_next, now)
        },
    )?;
    let prepared = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => saved,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return deny();
        }
        Err(err) => return Err(err),
    };
    let mut ack = vec![1];
    ack.extend(target.to_le_bytes());
    ack.extend(4u32.to_le_bytes());
    ack.extend(plan.color.to_le_bytes());
    ack.extend([0; 2]);
    let mut update = vec![0, 1, 0];
    update.extend(
        dof100_wire::InventoryRow153 {
            slot: source,
            template: if plan.remaining > 0 {
                plan.material as u32
            } else {
                u32::MAX
            },
            quantity: plan.remaining as u32,
            attributes: [0; 143],
        }
        .encode(),
    );
    Ok(Outcome {
        prepared: Some(prepared),
        replies: vec![packet(1, 490, ack), packet(0, 14, update)],
    })
}

#[cfg(test)]
pub(crate) fn catalog_digest() -> (usize, String, Vec<u8>) {
    use sha2::{Digest, Sha256};
    let data = catalog().unwrap();
    let mut hash = Sha256::new();
    let mut count = 0usize;
    for &(first, last, ordinary, rare) in &data.ranges {
        for id in first..=last {
            hash.update(id.to_le_bytes());
            hash.update(ordinary.to_le_bytes());
            hash.update(rare.to_le_bytes());
            count += 1;
        }
    }
    (
        count,
        format!("{:X}", hash.finalize()),
        data.colors.to_vec(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_detached_ordinary_avatar_dye_color_matrix() {
        // These four original templates already have the ordinary actual
        // dye fixture. Only the existing read-only color function runs.
        // No role, item custody, consumption, or inventory is constructed.
        let avatars = [39000, 39020, 39032, 401500091];
        let mut hash = 14695981039346656037u64;
        let (mut cases, mut changed, mut rejected, mut erased) = (0, 0, 0, 0);
        for avatar in avatars {
            for material in 490704667..=490704738 {
                for job in 0..16 {
                    let fresh = color(material, avatar, 0, job)
                        .unwrap()
                        .map_or(-1, i32::from);
                    for old in 0..=47 {
                        let actual = color(material, avatar, old, job)
                            .unwrap()
                            .map_or(-1, i32::from);
                        assert!((-1..=47).contains(&actual));
                        if material == FIRST {
                            assert_eq!(actual, if old == 0 { -1 } else { 0 });
                        } else {
                            assert_eq!(
                                actual,
                                if fresh <= 0 || fresh == i32::from(old) {
                                    -1
                                } else {
                                    fresh
                                }
                            );
                        }
                        match actual {
                            -1 => rejected += 1,
                            0 => erased += 1,
                            _ => changed += 1,
                        }
                        hash =
                            (hash ^ u64::try_from(actual + 1).unwrap()).wrapping_mul(1099511628211);
                        cases += 1;
                    }
                }
            }
        }
        assert_eq!(
            (cases, changed, rejected, erased),
            (221184, 87232, 130944, 3008)
        );
        assert_eq!(hash, 0x33c3842452fb7725);
    }

    #[test]
    fn raw_target_must_be_unique_before_consumption() {
        let original = json!({"avatar_inventory":[[1,39000,3,0,1,0],[2,39000,3,0,1,0]]});
        assert!(unique_physical_target(&original, 1));
        assert!(!unique_physical_target(&original, 3));
        let mut duplicated = original.clone();
        duplicated["avatar_inventory"]
            .as_array_mut()
            .unwrap()
            .push(json!([1, 39000, 0, 0, 1, 0]));
        assert_eq!(
            crate::avatar_inventory::read_bag(&duplicated)
                .iter()
                .filter(|a| a.slot == 1)
                .count(),
            1
        );
        assert!(!unique_physical_target(&duplicated, 1));
        duplicated["inventory"] = json!([[65, FIRST + 1, 1]]);
        let row = CharacterRecord {
            id: 1,
            account_id: "synthetic-owner".into(),
            slot: 0,
            name: "DyeA".into(),
            level: 50,
            job: 0,
            favorite_slot: 0,
            other: Default::default(),
            state_json: duplicated.to_string(),
        };
        assert!(plan(&row, 65, 1, 1_798_300_800).unwrap().is_none());
        assert_eq!(row.state().unwrap(), duplicated);
    }
}
