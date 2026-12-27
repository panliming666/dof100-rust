//! Original C510 verified fixed eleven-item Cera package 490710857.
//! Other C510/160 definitions remain outside this ordinary stackable path.
use crate::{
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeSet, sync::OnceLock};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Definition {
    source_commit: String,
    gift_resource_sha256: String,
    source_id: i64,
    minimum_level: u8,
    rewards: Vec<[i64; 3]>,
}
fn definition() -> Result<&'static Definition, StoreError> {
    static DATA: OnceLock<Result<Definition, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let d: Definition = serde_json::from_str(include_str!(
            "../resources/native-entry/cera-package-490710857.json"
        ))
        .map_err(|_| invalid())?;
        if d.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || d.gift_resource_sha256.len() != 64
            || d.source_id != 490710857
            || d.minimum_level != 1
            || d.rewards.len() != 11
            || d.rewards
                .iter()
                .map(|r| r[0])
                .collect::<BTreeSet<_>>()
                .len()
                != 11
            || d.rewards
                .iter()
                .any(|r| r[0] <= 0 || r[1] != 1 || r[2] <= 0)
        {
            return Err(invalid());
        }
        Ok(d)
    })
    .as_ref()
    .map_err(|e| *e)
}
pub fn catalog() -> Result<Value, StoreError> {
    serde_json::from_str(include_str!(
        "../resources/native-entry/cera-package-490710857.json"
    ))
    .map_err(|_| invalid())
}
fn position(state: &Value, slot: i32) -> bool {
    (3..=8).contains(&slot) || (65..=96 + crate::tutorial_flags::expansion(state)).contains(&slot)
}
fn place(state: &Value, inv: &mut Vec<(i32, i64, i64)>, reward: [i64; 3]) -> bool {
    let [item, count, capacity] = reward;
    if count <= 0 || count > capacity {
        return false;
    }
    if let Some(old) = inv.iter_mut().find(|old| {
        old.1 == item
            && old.2 <= capacity - count
            && position(state, old.0)
            && !crate::tutorial_flags::locked(state, old.0)
    }) {
        old.2 += count;
        return true;
    }
    let used = inv.iter().map(|i| i.0).collect::<BTreeSet<_>>();
    if used.len() != inv.len() {
        return false;
    }
    let Some(slot) = (65..=96 + crate::tutorial_flags::expansion(state))
        .chain(3..=8)
        .find(|slot| !used.contains(slot) && !crate::tutorial_flags::locked(state, *slot))
    else {
        return false;
    };
    inv.push((slot, item, count));
    true
}
fn plan(row: &CharacterRecord, slot: i32, now: i64) -> Result<Option<CharacterRecord>, StoreError> {
    let d = definition()?;
    let mut state = row.state()?;
    if row.level < d.minimum_level
        || !position(&state, slot)
        || crate::tutorial_flags::locked(&state, slot)
    {
        return Ok(None);
    }
    let mut inv = crate::tutorial_flags::inventory(&state, now);
    if inv.iter().filter(|i| i.0 == slot).count() != 1 {
        return Ok(None);
    }
    let Some(at) = inv
        .iter()
        .position(|i| i.0 == slot && i.1 == d.source_id && i.2 > 0)
    else {
        return Ok(None);
    };
    if inv[at].2 == 1 {
        inv.remove(at);
    } else {
        inv[at].2 -= 1;
    }
    for &reward in &d.rewards {
        if !place(&state, &mut inv, reward) {
            return Ok(None);
        }
    }
    // CommitGift rewrites the existing avatar and pet container values, even
    // for a stackable-only package. Do not strip their original valid rows.
    let mut avatars = crate::avatar_inventory::read_bag(&state);
    avatars.sort_by_key(|a| a.slot);
    state["avatar_inventory"] = serde_json::json!(
        avatars
            .iter()
            .map(|a| [
                i64::from(a.slot),
                a.item,
                i64::from(a.period),
                a.started,
                a.count,
                i64::from(a.ability)
            ])
            .collect::<Vec<_>>()
    );
    state["pet_inventory"] = crate::pet_rename::gift_pet_inventory(&state)?;
    crate::tutorial_flags::write_received_items(row, state, &inv, now, |_| Some(0))
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub struct Context {
    pub current_owner: bool,
    pub now: i64,
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    before: Option<CharacterRecord>,
    reply: EntryPacket,
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context,
) -> Result<Outcome, StoreError> {
    let reject = || Outcome {
        prepared: None,
        before: None,
        reply: packet(1, 510, vec![0, 4, 0]),
    };
    let Some(row) = selected.filter(|_| context.current_owner) else {
        return Ok(reject());
    };
    if body.len() != 3 || body[2] != 0 {
        return Ok(reject());
    }
    let slot = u16::from_le_bytes([body[0], body[1]]);
    let Some(next) = plan(row, i32::from(slot), context.now)? else {
        return Ok(reject());
    };
    let snapshot = store.account_snapshot(&row.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|r| r.id == row.id) else {
        return Ok(reject());
    };
    if physical.state_json != row.state_json {
        return Ok(reject());
    }
    let next = crate::selection_switch::commit_projection(&snapshot, physical, &next, context.now)?;
    let prepared = match store.save_native_world_stage(&snapshot, &next, &snapshot.globals, true) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    let mut ack = vec![1];
    ack.extend(slot.to_le_bytes());
    Ok(Outcome {
        prepared: Some(prepared),
        before: Some(row.clone()),
        reply: packet(1, 510, ack),
    })
}
pub fn publish<E>(
    outcome: Outcome,
    context: &Context,
    mut publish: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E>
where
    E: From<StoreError>,
{
    publish(outcome.reply)?;
    let Some(prepared) = outcome.prepared else {
        return Ok(());
    };
    let before = outcome.before.ok_or_else(invalid)?;
    let row = &prepared.character;
    let old = crate::tutorial_flags::inventory(
        &crate::inventory::runtime_row(&prepared.snapshot, &before, context.now)?.state()?,
        context.now,
    );
    let state = crate::inventory::runtime_row(&prepared.snapshot, row, context.now)?.state()?;
    let next = crate::tutorial_flags::inventory(&state, context.now);
    let slots = old
        .iter()
        .chain(&next)
        .map(|i| i.0)
        .collect::<BTreeSet<_>>();
    for slot in slots {
        let previous = old.iter().find(|i| i.0 == slot);
        let current = next.iter().find(|i| i.0 == slot);
        if previous == current {
            continue;
        }
        let (item, count) = current.map_or((i64::from(u32::MAX), 0), |i| (i.1, i.2));
        let maximum =
            crate::repair_catalog::max_durability(u32::try_from(item).map_err(|_| invalid())?)?;
        publish(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, slot, item, count, maximum)?,
        ))?;
    }
    Ok(())
}
