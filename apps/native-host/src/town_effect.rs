//! Source C251 pure visual consumables only. Reward-bearing and unknown
//! effects never deduct stock or grant rewards in this handler.
use crate::{
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use std::collections::{BTreeMap, BTreeSet};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Request {
    pub item: u32,
    pub slot: u16,
}
impl Request {
    pub(crate) fn read(body: &[u8]) -> Option<Self> {
        if body.len() != 6 {
            return None;
        }
        Some(Self {
            item: u32::from_le_bytes(body[..4].try_into().ok()?),
            slot: u16::from_le_bytes(body[4..].try_into().ok()?),
        })
    }
}
pub(crate) fn cooldown(item: u32) -> i64 {
    match item {
        2680401 | 2680415 => 10000,
        7576 => 5000,
        10000113 | 10000114 => 1000,
        10002625 => 100,
        _ => 0,
    }
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn allowed(state: &serde_json::Value, slot: i32) -> bool {
    (3..=8).contains(&slot) || (65..=96 + crate::tutorial_flags::expansion(state)).contains(&slot)
}
pub(crate) fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: Request,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    if cooldown(request.item) == 0 || snapshot.account.id != row.account_id {
        return Ok(None);
    }
    let logical = crate::selection_switch::source_selected_runtime(snapshot, row)?;
    let original = logical.state()?;
    let mut raw = original.clone();
    let slot = i32::from(request.slot);
    let item = i64::from(request.item);
    if !allowed(&original, slot) || crate::tutorial_flags::locked(&original, slot) {
        return Ok(None);
    }
    let mut bag = crate::inventory::rows_at(&original, now)?;
    if bag.iter().filter(|r| r.0 == slot).count() != 1 {
        return Ok(None);
    }
    let Some(index) = bag
        .iter()
        .position(|r| r.0 == slot && r.1 == item && r.2 > 0)
    else {
        return Ok(None);
    };
    if bag[index].2 > 1 {
        bag[index].2 -= 1
    } else {
        bag.remove(index);
        if !crate::tutorial_flags::clear_position(&mut raw, &original, slot, false, now) {
            return Ok(None);
        }
    }
    let next = crate::period_inventory::write_remaining_inventory(&raw, &bag, now)?;
    let mut actual = crate::inventory::rows_at(&next, now)?;
    actual.sort_unstable();
    bag.sort_unstable();
    if actual != bag {
        return Ok(None);
    }
    let mut after = logical;
    after.state_json = next.to_string();
    Ok(Some(crate::quest_shared_cube::physical_after(
        row,
        &after,
        snapshot,
        &snapshot.globals,
        now,
    )?))
}
pub(crate) struct Scope<'a> {
    pub selected: Option<&'a CharacterRecord>,
    pub expected: Option<&'a NativeAccountSnapshot>,
    pub owner: bool,
    pub alive: bool,
    pub phase: &'a str,
    pub now: i64,
    pub tick: i64,
    pub timers: &'a BTreeMap<i64, i64>,
}
pub(crate) struct Effect {
    pub saved: Option<PreparedSessionCommand>,
    pub timer: Option<(i64, i64)>,
    pub packets: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn denied(feedback: Option<&str>) -> Result<Effect, StoreError> {
    let mut packets = vec![packet(1, 251, vec![0, 22, 0])];
    if let Some(text) = feedback {
        for short in [false, true] {
            packets.push(packet(
                0,
                488,
                crate::town_entry::activity_body(text, short)?,
            ))
        }
    }
    Ok(Effect {
        saved: None,
        timer: None,
        packets,
    })
}
fn inventory_diffs(
    before: &CharacterRecord,
    snapshot: &NativeAccountSnapshot,
    saved: &PreparedSessionCommand,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let original = crate::selection_switch::source_selected_runtime(snapshot, before)?.state()?;
    let updated =
        crate::selection_switch::source_selected_runtime(&saved.snapshot, &saved.character)?
            .state()?;
    let old = crate::inventory::rows_at(&original, now)?;
    let next = crate::inventory::rows_at(&updated, now)?;
    let slots = old
        .iter()
        .chain(next.iter())
        .map(|r| r.0)
        .collect::<BTreeSet<_>>();
    let mut packets = Vec::new();
    for slot in slots {
        let a = old.iter().find(|r| r.0 == slot);
        let b = next.iter().find(|r| r.0 == slot);
        if a == b {
            continue;
        }
        let (item, count) = b.map_or((i64::from(u32::MAX), 0), |r| (r.1, r.2));
        packets.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(
                &updated,
                slot,
                item,
                count,
                crate::repair_catalog::max_durability(item as u32)?,
            )?,
        ));
    }
    Ok(packets)
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    scope: Scope<'_>,
    body: &[u8],
) -> Result<Effect, StoreError> {
    let (Some(row), Some(expected), Some(request)) =
        (scope.selected, scope.expected, Request::read(body))
    else {
        return denied(None);
    };
    if !scope.owner || row.account_id != expected.account.id {
        return denied(None);
    }
    let delay = cooldown(request.item);
    let key = i64::from(request.item);
    if scope
        .timers
        .get(&key)
        .is_some_and(|ready| scope.tick < *ready)
    {
        return denied(None);
    }
    if delay == 0 {
        return denied(Some("当前道具尚不支持此燃放方式，未扣除道具。"));
    }
    let feedback = "请在城镇使用，检查道具位置和锁定状态，未扣除道具。";
    if !scope.alive || scope.phase != "Town" {
        return denied(Some(feedback));
    }
    let ready = scope.tick.checked_add(delay).ok_or_else(invalid)?;
    let result = (|| {
        let snapshot = store.account_snapshot(&row.account_id)?;
        let before = crate::quest_shared_cube::physical_selected(expected, &snapshot, row)?;
        let Some(next) = plan(&snapshot, &before, request, scope.now)? else {
            return Ok(None);
        };
        let prepared = store.save_native_character_no_cera_delta_stage(&snapshot, &next)?;
        Ok(Some((snapshot, before, prepared)))
    })();
    let (snapshot, before, saved) = match result {
        Ok(Some(value)) => value,
        Ok(None)
        | Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) =>
        {
            return denied(Some(feedback));
        }
        Err(error) => return Err(error),
    };
    let mut ack = vec![1];
    ack.extend(request.slot.to_le_bytes());
    ack.push(0);
    let mut display = before.id.to_le_bytes().to_vec();
    display.extend(request.item.to_le_bytes());
    display.push(0);
    let mut packets = vec![packet(1, 251, ack), packet(0, 219, display)];
    packets.extend(inventory_diffs(&before, &snapshot, &saved, scope.now)?);
    Ok(Effect {
        saved: Some(saved),
        timer: Some((key, ready)),
        packets,
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AccountRecord;
    #[test]
    fn request_boundaries() {
        assert_eq!(
            Request::read(&[1, 0, 0, 0, 65, 0]),
            Some(Request { item: 1, slot: 65 })
        );
        for body in [&[][..], &[1, 0, 0, 0, 65], &[1, 0, 0, 0, 65, 0, 0]] {
            assert!(Request::read(body).is_none())
        }
        assert_eq!(cooldown(490009180), 0);
        assert_eq!(cooldown(10002625), 100);
    }
    #[test]
    #[ignore = "actual pinned C# SQL fixture"]
    fn source_town_effect_parity() {
        use base64::{Engine, engine::general_purpose::STANDARD};
        use serde_json::Value;
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_TOWN_EFFECT_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
        );
        for item in source["Catalog"].as_array().unwrap() {
            assert_eq!(
                cooldown(item["Item"].as_u64().unwrap() as u32),
                item["Delay"].as_i64().unwrap()
            );
        }
        let cases = source["Cases"].as_array().unwrap();
        assert_eq!(cases.len(), 12);
        let mut commits = 0;
        for case in cases {
            let before = &case["Before"];
            let after = &case["After"];
            let rows: Vec<CharacterRecord> =
                serde_json::from_value(before["Characters"].clone()).unwrap();
            let account: AccountRecord =
                serde_json::from_value(before["Accounts"][0].clone()).unwrap();
            let snapshot = NativeAccountSnapshot {
                revision: before["Revision"].as_i64().unwrap(),
                globals: before["Globals"].clone(),
                account,
                characters: rows.clone(),
            };
            let id = case["Role"].as_u64().unwrap() as u16;
            let row = rows.iter().find(|r| r.id == id).unwrap();
            let now = case["Now"].as_i64().unwrap();
            let request = Request {
                item: case["Item"].as_u64().unwrap() as u32,
                slot: case["Slot"].as_u64().unwrap() as u16,
            };
            let expected = case["Saved"].as_bool().unwrap();
            let fault = case["Fault"].as_bool().unwrap();
            let planned = plan(&snapshot, row, request, now).unwrap();
            assert_eq!(planned.is_some(), expected || fault, "{}", case["Label"]);
            if expected {
                commits += 1;
                let proposed = planned.unwrap();
                let stored: Vec<CharacterRecord> =
                    serde_json::from_value(after["Characters"].clone()).unwrap();
                let actual = stored.iter().find(|r| r.id == id).unwrap();
                assert_eq!(
                    proposed.state().unwrap(),
                    actual.state().unwrap(),
                    "{}",
                    case["Label"]
                );
                assert!(
                    stored
                        .iter()
                        .filter(|r| r.id != id)
                        .all(|r| rows.contains(r))
                );
                assert_eq!(after["Revision"], snapshot.revision + 1);
                let mut new_snapshot = snapshot.clone();
                new_snapshot.characters = stored;
                new_snapshot.revision += 1;
                new_snapshot.globals = after["Globals"].clone();
                let prepared = PreparedSessionCommand {
                    snapshot: new_snapshot,
                    character: proposed,
                    packets: vec![],
                };
                let diffs = inventory_diffs(row, &snapshot, &prepared, now).unwrap();
                let expected = case["Diffs"].as_array().unwrap();
                assert_eq!(diffs.len(), expected.len());
                for (got, want) in diffs.iter().zip(expected) {
                    assert_eq!(
                        got.body,
                        STANDARD.decode(want.as_str().unwrap()).unwrap(),
                        "{}",
                        case["Label"]
                    )
                }
            } else {
                assert_eq!(before, after)
            }
        }
        assert_eq!(commits, 7);
        println!("NATIVE_TOWN_EFFECT_SOURCE_PASS cases=12 commits=7 pure=6");
    }
}
