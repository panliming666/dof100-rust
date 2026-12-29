//! C1 C64's three ordinary staged backpack expansions. Native mixed carts,
//! personal/account cargo and avatar expansions keep their own handlers.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub product: u32,
    pub item: i64,
    pub stage: u8,
    pub price: i64,
}
pub fn offer(product: u32) -> Option<Offer> {
    let (item, stage, price) = match product {
        101098 => (2660296, 0, 500),
        102046 => (2660297, 1, 990),
        102531 => (2683675, 2, 1590),
        _ => return None,
    };
    Some(Offer {
        product,
        item,
        stage,
        price,
    })
}
#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub product: u32,
    pub count: u8,
}
/// Only the exact NativeCashCart plain homogeneous legacy-service branch.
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
pub fn stage(state: &Value) -> u8 {
    state["inventory_expansion_stage"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .clamp(0, 3) as u8
}
/// This operation changes capacity directly; it does not read/filter ordinary
/// inventory or manufacture an expansion coupon in the bag.
pub fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: Request,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let Some(offer) = offer(request.product) else {
        return Ok(None);
    };
    let mut state = row.state()?;
    if snapshot.account.id != row.account_id
        || request.count != 1
        || stage(&state) != offer.stage
        || cera(Some(row)) < offer.price
    {
        return Ok(None);
    }
    state["inventory_expansion_stage"] = json!(offer.stage + 1);
    state["cera"] = json!(cera(Some(row)) - offer.price);
    let mut changed = row.clone();
    changed.state_json = state.to_string();
    commit_projection(snapshot, row, &changed, now).map(Some)
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}
/// ApplyTicketRow updates only this ID; account wallet mirrors in durable
/// siblings do not replace their old session headers/raw/hidden credential.
pub fn adopt_current_cache(
    snapshot: &NativeAccountSnapshot,
    current: &CharacterRecord,
    roster: &mut [CharacterRecord],
    authority: &mut std::collections::BTreeMap<u16, RequestedRoster>,
) -> Result<(), StoreError> {
    if snapshot.account.id != current.account_id {
        return Err(StoreError::InvalidRecord);
    }
    let requested = RequestedRoster::from_physical(snapshot, current)?;
    if let Some(old) = roster.iter_mut().find(|row| row.id == current.id) {
        *old = current.clone();
    }
    authority.insert(current.id, requested);
    Ok(())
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
    let mut ack = vec![0, error, 0, 0];
    ack.extend(u32::MAX.to_le_bytes());
    ack.extend(request.product.to_le_bytes());
    ack.extend([0; 12]);
    Outcome {
        prepared: None,
        packets: vec![packet(1, 64, ack), wallet(amount)],
    }
}
/// The generic original C64 expansion branch is CurrentPlayer-only, with no
/// Town guard. Insufficient funds precede quantity/stage/ownership checks.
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
    if offer.price * i64::from(request.count) > amount {
        return Ok(reject(request, 11, amount));
    }
    let Some(selected) = selected.filter(|_| current_owner && request.count == 1) else {
        return Ok(reject(request, 20, amount));
    };
    if stage(&selected.state()?) != offer.stage {
        return Ok(reject(request, 20, amount));
    }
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
    let next = match plan(&snapshot, &physical, request, now) {
        Ok(Some(next)) => next,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(reject(request, 20, amount)),
        Err(error) => return Err(error),
    };
    let saved = match store.save_native_cera_debit_stage(&snapshot, &next, offer.price) {
        Ok(saved) => saved,
        Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
        Err(_) => return Ok(reject(request, 20, amount)),
    };
    let mut ack = vec![1, 0];
    ack.extend(u32::MAX.to_le_bytes());
    ack.extend(request.product.to_le_bytes());
    ack.extend([0; 14]);
    let mut expanded = 11u16.to_le_bytes().to_vec();
    expanded.extend((u16::from(offer.stage + 1) * 8).to_le_bytes());
    Ok(Outcome {
        prepared: Some(saved),
        packets: vec![
            packet(1, 64, ack),
            packet(0, 66, expanded),
            wallet(amount - offer.price),
        ],
    })
}
