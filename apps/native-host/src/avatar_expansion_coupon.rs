//! C1 C44: redeem one existing staged avatar-bag coupon, never charge again.
use crate::{
    selection_session::{RequestedRoster, fixed_view_revision},
    selection_switch::{commit_projection, source_selected_physical},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};

pub fn target(item: i64) -> i32 {
    match item {
        2683901..=2683915 => (item - 2683900) as i32,
        490701718..=490701722 => (item - 490701702) as i32,
        490702640..=490702664 => (item - 490702619) as i32,
        _ => 0,
    }
}
#[derive(Clone, Debug)]
pub struct Request {
    pub slot: u16,
    pub list: u8,
    pub instance: u32,
    pub code: u32,
    pub compact: bool,
    pub valid: bool,
    pub original: Vec<u8>,
}
/// Scope recognition includes a matching old coupon in the clicked bag slot.
/// A zero full-format code means "use the existing item"; compact zero is rejected.
pub fn recognize(
    row: Option<&CharacterRecord>,
    body: &[u8],
    now: i64,
) -> Result<Option<Request>, StoreError> {
    let compact = body.len() == 10;
    if !compact && body.len() < 11 {
        return Ok(None);
    }
    let slot = u16::from_le_bytes([body[0], body[1]]);
    let (list, instance, code) = if compact {
        (
            0,
            u32::from_le_bytes(body[2..6].try_into().expect("compact instance")),
            u32::from_le_bytes(body[6..10].try_into().expect("compact item")),
        )
    } else {
        (
            body[2],
            u32::from_le_bytes(body[3..7].try_into().expect("full instance")),
            u32::from_le_bytes(body[7..11].try_into().expect("full item")),
        )
    };
    let known = target(i64::from(code)) > 0
        || row
            .map(|row| {
                row.state().map(|state| {
                    crate::period_inventory::effective_inventory(&state, now)
                        .iter()
                        .any(|i| i.0 == i32::from(slot) && target(i.1) > 0)
                })
            })
            .transpose()?
            .unwrap_or(false);
    Ok(known.then(|| Request {
        slot,
        list,
        instance,
        code,
        compact,
        valid: compact || body.len() >= 15,
        original: body.to_vec(),
    }))
}
pub struct Plan {
    pub character: CharacterRecord,
    pub item: i64,
    pub remaining: i64,
}
pub fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: &Request,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    if snapshot.account.id != row.account_id
        || !request.valid
        || request.list != 0
        || request.compact && request.code == 0
    {
        return Ok(None);
    }
    let mut state = row.state()?;
    let slot = i32::from(request.slot);
    let mut items = crate::period_inventory::effective_inventory(&state, now);
    let at = items.iter().position(|i| i.0 == slot && i.2 > 0);
    let Some(index) = at else {
        return Ok(None);
    };
    let (_, item, count) = items[index];
    let stage = target(item);
    if stage == 0
        || request.code != 0 && i64::from(request.code) != item
        || items.iter().filter(|i| i.0 == slot).count() != 1
        || crate::tutorial_flags::locked(&state, slot)
        || !((3..=8).contains(&slot)
            || (65..=96 + crate::tutorial_flags::expansion(&state)).contains(&slot))
        || crate::avatar_cash_expansion::stage(&state) != stage - 1
    {
        return Ok(None);
    }
    state["avatar_expansion_stage"] = json!(stage);
    items.remove(index);
    if count > 1 {
        items.push((slot, item, count - 1));
    } else {
        for name in [
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
        ] {
            match state.get_mut(name) {
                None | Some(Value::Null) => {}
                Some(Value::Object(map)) => {
                    map.remove(&slot.to_string());
                }
                Some(_) => return Ok(None),
            }
        }
    }
    let Some(next) =
        crate::tutorial_flags::write_received_items(row, state, &items, now, |_| None)?
    else {
        return Ok(None);
    };
    let physical = source_selected_physical(snapshot, &next)?;
    let character = commit_projection(
        snapshot,
        &source_selected_physical(snapshot, row)?,
        &physical,
        now,
    )?;
    Ok(Some(Plan {
        character,
        item,
        remaining: count - 1,
    }))
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
    pub publication_failure: Option<StoreError>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn reject(request: &Request) -> Outcome {
    Outcome {
        prepared: None,
        packets: vec![packet(
            1,
            44,
            crate::pet_rename::item_use_rejection(&request.original),
        )],
        publication_failure: None,
    }
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&RequestedRoster>,
    current_owner: bool,
    phase: &str,
    request: &Request,
    now: i64,
) -> Result<Outcome, StoreError> {
    let Some(selected) = selected.filter(|_| current_owner && phase == "Town") else {
        return Ok(reject(request));
    };
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(reject(request)),
        Err(e) => return Err(e),
    };
    if !crate::ordinary3_card_session::selected_matches_current(&snapshot, selected)?
        || !requested.is_some_and(|old| {
            old.row.id == selected.id
                && old.row.account_id == selected.account_id
                && fixed_view_revision(&snapshot, &selected.account_id).ok()
                    == Some(old.fixed_revision)
        })
    {
        return Ok(reject(request));
    }
    let next = match plan(&snapshot, selected, request, now) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(reject(request)),
        Err(e) => return Err(e),
    };
    let saved =
        match store.save_native_world_stage(&snapshot, &next.character, &snapshot.globals, true) {
            Ok(v) => v,
            Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
            Err(_) => return Ok(reject(request)),
        };
    let mut ack = vec![1];
    ack.extend(request.slot.to_le_bytes());
    ack.push(0);
    ack.extend(request.instance.to_le_bytes());
    ack.extend((next.item as u32).to_le_bytes());
    let mut packets = vec![packet(1, 44, ack)];
    let publication_failure = (|| {
        let mut body = vec![0, 1, 0];
        body.extend(
            dof100_wire::InventoryRow153 {
                slot: request.slot,
                template: if next.remaining > 0 {
                    next.item as u32
                } else {
                    u32::MAX
                },
                quantity: next.remaining.clamp(0, i64::from(u32::MAX)) as u32,
                attributes: [0; 143],
            }
            .encode(),
        );
        crate::craft::NativeCraftView::read_display(&saved.character.state()?)?
            .project_packet(0, 14, &mut body)?;
        packets.push(packet(0, 14, body));
        packets.push(packet(
            0,
            13,
            crate::avatar_inventory::bag_body(&saved.character, now)?,
        ));
        Ok::<(), StoreError>(())
    })()
    .err();
    Ok(Outcome {
        prepared: Some(saved),
        packets,
        publication_failure,
    })
}
