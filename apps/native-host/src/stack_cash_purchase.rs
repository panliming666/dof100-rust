//! Original C1 C64 ordinary item14/item15 purchases. Eight homogeneous plain SKUs only.
use crate::{
    selection_session::{RequestedRoster, fixed_view_revision},
    selection_switch::{commit_projection, source_selected_physical, source_selected_runtime},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub product: u32,
    pub item: i64,
    pub count: i64,
    pub price: i64,
}
pub fn offer(product: u32) -> Option<Offer> {
    let (item, count, price) = match product {
        100014 => (14, 1, 600),
        100015 => (14, 5, 2500),
        100016 => (14, 10, 4500),
        100017 => (14, 30, 12000),
        100018 => (15, 1, 150),
        100019 => (15, 10, 1400),
        100020 => (15, 30, 3900),
        100021 => (15, 50, 6000),
        _ => return None,
    };
    Some(Offer {
        product,
        item,
        count,
        price,
    })
}
#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub product: u32,
    pub count: u8,
}
pub fn parse_request(body: &[u8]) -> Option<Request> {
    if body.len() < 19 || !matches!(body[0], 0 | 2) || body[1] != 0 || body[3] != 0 {
        return None;
    }
    let count = body[2];
    if !(1..=32).contains(&count) || body.len() != 4 + 15 * usize::from(count) {
        return None;
    }
    let product = u32::from_le_bytes(body[7..11].try_into().ok()?);
    offer(product)?;
    for line in body[4..].chunks_exact(15) {
        if line[0] != 0
            || line[1] != body[5]
            || line[2] != body[6]
            || u32::from_le_bytes(line[3..7].try_into().ok()?) != product
            || line[7..].iter().any(|v| *v != 0)
        {
            return None;
        }
    }
    Some(Request { product, count })
}
fn cera(row: Option<&CharacterRecord>) -> i64 {
    row.and_then(|row| row.state().ok())
        .and_then(|state| state["cera"].as_i64())
        .filter(|amount| i32::try_from(*amount).is_ok())
        .unwrap_or(0)
        .max(0)
}
pub struct Plan {
    pub character: CharacterRecord,
    pub slot: i32,
    pub total: i64,
    pub is_new: bool,
}
pub fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: Request,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    let Some(offer) = offer(request.product).filter(|_| (1..=32).contains(&request.count)) else {
        return Ok(None);
    };
    let amount = cera(Some(row));
    let cost = offer.price * i64::from(request.count);
    if row.account_id != snapshot.account.id || amount < cost {
        return Ok(None);
    }
    let runtime = source_selected_runtime(snapshot, row)?;
    let mut state = runtime.state()?;
    let mut items = crate::period_inventory::effective_inventory(&state, now);
    let credit = offer.count * i64::from(request.count);
    let end = 96 + crate::tutorial_flags::expansion(&state);
    let merge = items.iter().position(|old| {
        old.1 == offer.item
            && old.2 <= i64::from(i32::MAX) - credit
            && !crate::tutorial_flags::locked(&state, old.0)
            && ((3..=8).contains(&old.0) || (65..=end).contains(&old.0))
    });
    let (slot, total, is_new) = if let Some(index) = merge {
        items[index].2 += credit;
        (items[index].0, items[index].2, false)
    } else {
        let used = items
            .iter()
            .map(|item| item.0)
            .collect::<std::collections::BTreeSet<_>>();
        if used.len() != items.len() {
            return Ok(None);
        }
        let Some(slot) = (3..=8)
            .chain(65..=end)
            .find(|slot| !used.contains(slot) && !crate::tutorial_flags::locked(&state, *slot))
        else {
            return Ok(None);
        };
        items.push((slot, offer.item, credit));
        (slot, credit, true)
    };
    state["cera"] = serde_json::json!(amount - cost);
    let Some(next) =
        crate::tutorial_flags::write_received_items(&runtime, state, &items, now, |new_item| {
            (new_item == offer.item).then_some(0)
        })?
    else {
        return Ok(None);
    };
    let physical = source_selected_physical(snapshot, &next)?;
    let character = commit_projection(snapshot, row, &physical, now)?;
    Ok(Some(Plan {
        character,
        slot,
        total,
        is_new,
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
fn wallet(amount: i64) -> EntryPacket {
    let mut body = vec![1];
    body.extend((amount as u32).to_le_bytes());
    body.extend([0; 8]);
    packet(0, 53, body)
}
fn reject(request: Request, error: u8, amount: i64) -> Outcome {
    let mut body = vec![0, error, 0, 0];
    body.extend(u32::MAX.to_le_bytes());
    body.extend(request.product.to_le_bytes());
    body.extend([0; 12]);
    Outcome {
        prepared: None,
        packets: vec![packet(1, 64, body), wallet(amount)],
        publication_failure: None,
    }
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&RequestedRoster>,
    current_owner: bool,
    request: Request,
    now: i64,
) -> Result<Outcome, StoreError> {
    let amount = cera(selected);
    let Some(offer) = offer(request.product) else {
        return Ok(reject(request, 20, amount));
    };
    let cost = offer.price * i64::from(request.count);
    if cost > amount {
        return Ok(reject(request, 11, amount));
    }
    let Some(selected) = selected.filter(|_| current_owner) else {
        return Ok(reject(request, 20, amount));
    };
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(snapshot) => snapshot,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
            return Ok(reject(request, 20, amount));
        }
        Err(error) => return Err(error),
    };
    if !crate::ordinary3_card_session::selected_matches_current(&snapshot, selected)?
        || !requested.is_some_and(|old| {
            old.row.id == selected.id
                && old.row.account_id == selected.account_id
                && fixed_view_revision(&snapshot, &selected.account_id).ok()
                    == Some(old.fixed_revision)
        })
    {
        return Ok(reject(request, 20, amount));
    }
    let physical = source_selected_physical(&snapshot, selected)?;
    let planned = match plan(&snapshot, &physical, request, now) {
        Ok(Some(planned)) => planned,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(reject(request, 20, amount)),
        Err(error) => return Err(error),
    };
    let saved = match store.save_native_cera_debit_stage(&snapshot, &planned.character, cost) {
        Ok(saved) => saved,
        Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
        Err(_) => return Ok(reject(request, 20, amount)),
    };
    let mut packets = Vec::new();
    for index in 0..request.count {
        let mut ack = vec![1, 0];
        ack.extend(u32::MAX.to_le_bytes());
        ack.extend(request.product.to_le_bytes());
        ack.extend(u32::from(index).to_le_bytes());
        ack.extend(u32::from(request.count - 1).to_le_bytes());
        ack.extend([0; 6]);
        packets.push(packet(1, 64, ack));
    }
    let publish = (|| {
        let mut body = vec![0, 1, 0];
        body.extend(
            dof100_wire::InventoryRow153 {
                slot: planned.slot as u16,
                template: offer.item as u32,
                quantity: planned.total as u32,
                attributes: [0; 143],
            }
            .encode(),
        );
        let opcode = if planned.is_new { 916 } else { 14 };
        crate::craft::NativeCraftView::read_display(&saved.character.state()?)?
            .project_packet(0, opcode, &mut body)?;
        packets.push(packet(0, opcode, body));
        packets.push(wallet(amount - cost));
        Ok::<(), StoreError>(())
    })();
    Ok(Outcome {
        prepared: Some(saved),
        packets,
        publication_failure: publish.err(),
    })
}
