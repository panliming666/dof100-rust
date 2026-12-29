//! C1 C64 forty-five staged avatar bag purchases. Ordinary inventory is untouched.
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
    let (item, stage) = match product {
        102644..=102658 => (
            2683901 + i64::from(product - 102644),
            1 + (product - 102644) as u8,
        ),
        104415..=104419 => (
            490701718 + i64::from(product - 104415),
            16 + (product - 104415) as u8,
        ),
        104908..=104932 => (
            490702640 + i64::from(product - 104908),
            21 + (product - 104908) as u8,
        ),
        _ => return None,
    };
    let price = 1980;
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
/// A malformed explicit stage is -1; it never becomes a valid stage-zero purchase.
/// Legacy occupied positions only raise the inferred floor through stage eleven.
pub fn stage(state: &Value) -> i32 {
    if state
        .get("avatar_expansion_stage")
        .is_some_and(|v| v.as_i64().is_none_or(|s| !(0..=45).contains(&s)))
    {
        return -1;
    }
    i32::from(crate::avatar_inventory::extra_slots(state) / 8)
}
/// Capacity changes directly without manufacturing or filtering any ordinary bag item.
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
        || stage(&state) != i32::from(offer.stage) - 1
        || cera(Some(row)) < offer.price
    {
        return Ok(None);
    }
    state["avatar_expansion_stage"] = json!(offer.stage);
    state["cera"] = json!(cera(Some(row)) - offer.price);
    let mut changed = row.clone();
    changed.state_json = state.to_string();
    commit_projection(snapshot, row, &changed, now).map(Some)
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
fn reject(request: Request, error: u8, _amount: i64) -> Outcome {
    let mut ack = vec![0, error, 0, 0];
    ack.extend(u32::MAX.to_le_bytes());
    ack.extend(request.product.to_le_bytes());
    ack.extend([0; 12]);
    Outcome {
        prepared: None,
        packets: vec![packet(1, 64, ack)],
        publication_failure: None,
    }
}
/// BuyAppearance requires CurrentPlayer, Town, quantity one and exact next stage.
/// Refusal emits only C64; a single purchase emits wallet and avatar bag without cart ACK.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&RequestedRoster>,
    current_owner: bool,
    phase: &str,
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
    let Some(selected) =
        selected.filter(|_| current_owner && phase == "Town" && request.count == 1)
    else {
        return Ok(reject(request, 20, amount));
    };
    if stage(&selected.state()?) != i32::from(offer.stage) - 1 {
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
    let mut packets = vec![wallet(amount - offer.price)];
    let publication_failure = (|| {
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
