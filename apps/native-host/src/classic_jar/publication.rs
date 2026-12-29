//! Original ordered cost/reward deltas and grouped classic reward-mail text.
use super::{Reward, invalid};
use crate::{
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};

pub fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub fn text(message: &str, short: bool) -> Result<EntryPacket, StoreError> {
    Ok(packet(
        0,
        488,
        crate::town_entry::activity_body(message, short)?,
    ))
}
pub fn feedback(message: &str) -> Result<Vec<EntryPacket>, StoreError> {
    Ok(vec![text(message, false)?, text(message, true)?])
}
fn name(item: i64) -> Result<&'static str, StoreError> {
    static NAMES: OnceLock<Result<Value, StoreError>> = OnceLock::new();
    let names = NAMES
        .get_or_init(|| {
            let names: Value = serde_json::from_slice(include_bytes!(
                "../../resources/native-entry/classic-jar-display.json"
            ))
            .map_err(|_| invalid())?;
            if names["SourceCommit"] != "fd72e69992bcdf9cf46257469944832420df8a28"
                || names["MailExpireDays"] != 30
                || names["Names"].as_array().is_none_or(|r| r.len() != 53)
            {
                return Err(invalid());
            }
            Ok(names)
        })
        .as_ref()
        .map_err(|e| *e)?;
    names["Names"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .find(|n| n["Item"].as_i64() == Some(item))
        .and_then(|n| n["Name"].as_str())
        .ok_or_else(invalid)
}
pub fn mail_receipt(
    row: &CharacterRecord,
    letters: &[Reward],
) -> Result<Vec<EntryPacket>, StoreError> {
    if letters.is_empty() {
        return Ok(Vec::new());
    }
    let mut groups = Vec::<(i64, i64)>::new();
    for letter in letters {
        if let Some(old) = groups.iter_mut().find(|g| g.0 == letter.item) {
            old.1 = old
                .1
                .checked_add(i64::from(letter.count))
                .ok_or_else(invalid)?;
        } else {
            groups.push((letter.item, i64::from(letter.count)));
        }
    }
    let entries = groups
        .iter()
        .map(|(item, count)| Ok(format!("{} ×{count}", name(*item)?)))
        .collect::<Result<Vec<_>, StoreError>>()?;
    let title = "土罐的袖珍罐";
    if entries.len() == 1 {
        return feedback(&format!(
            "{title} · {} 已寄到「{}」邮箱",
            entries[0], row.name
        ));
    }
    let mut packets = Vec::new();
    for group in entries.chunks(3) {
        packets.push(text(
            &format!("{title} · 已寄到「{}」邮箱  {}", row.name, group.join("、")),
            false,
        )?);
    }
    packets.push(text(
        &format!(
            "{title} · 共 {} 封奖励邮件已寄到「{}」邮箱，明细见消息栏",
            letters.len(),
            row.name
        ),
        true,
    )?);
    Ok(packets)
}
/// Emit each changed position only once, using its final value after the cost
/// and both rewards. The original reader chooses the first legacy occurrence.
pub fn inventory<E: From<StoreError>>(
    before: &CharacterRecord,
    after: &CharacterRecord,
    now: i64,
    mut emit: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E> {
    let old_state = before.state()?;
    let next_state = after.state()?;
    let old = crate::period_inventory::effective_inventory(&old_state, now);
    let next = crate::period_inventory::effective_inventory(&next_state, now);
    let slots = old
        .iter()
        .chain(&next)
        .map(|i| i.0)
        .collect::<BTreeSet<_>>();
    for slot in slots {
        let a = old.iter().find(|i| i.0 == slot);
        let b = next.iter().find(|i| i.0 == slot);
        if a == b {
            continue;
        }
        let (item, count) = b.map_or((i64::from(u32::MAX), 0), |i| (i.1, i.2));
        let maximum =
            crate::repair_catalog::max_durability(u32::try_from(item).map_err(|_| invalid())?)?;
        emit(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&next_state, slot, item, count, maximum)?,
        ))?;
    }
    let gold = |state: &Value| {
        state["gold"]
            .as_i64()
            .filter(|n| (0..=i64::from(i32::MAX)).contains(n))
            .unwrap_or(0) as u32
    };
    if gold(&old_state) != gold(&next_state) {
        emit(packet(
            0,
            14,
            dof100_wire::GoldWallet14::new(gold(&next_state))
                .map_err(|_| invalid())?
                .encode()
                .to_vec(),
        ))?;
    }
    Ok(())
}
