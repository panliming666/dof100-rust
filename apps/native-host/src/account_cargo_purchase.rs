//! C# c1a8d2be C64 homogeneous account-cargo service purchase.
//! Native mixed carts remain with their own independent planner.
use crate::{
    account_cargo::{CapacityChange, CapacityPlan, plan_capacity_change},
    personal_cargo_expansion::ExpansionResult,
    selection_session::RequestedRoster,
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
const PRODUCTS: [(u32, i64); 27] = [
    (100534, 2000),
    (102045, 2000),
    (102108, 2000),
    (102316, 2500),
    (102659, 2500),
    (103665, 3000),
    (103666, 3000),
    (103667, 4000),
    (103668, 4000),
    (103669, 5000),
    (103670, 5000),
    (103671, 6000),
    (104893, 6000),
    (104894, 7000),
    (104895, 7000),
    (104896, 8000),
    (104897, 8000),
    (104898, 9000),
    (104899, 9000),
    (104900, 10000),
    (104901, 10000),
    (104902, 11000),
    (104903, 11000),
    (104904, 12000),
    (104905, 12000),
    (104906, 13000),
    (104907, 13000),
];

#[derive(Clone, Copy)]
pub struct Offer {
    pub product: u32,
    pub before: i64,
    pub after: i64,
    pub price: i64,
}

pub fn offer(product: u32) -> Option<Offer> {
    PRODUCTS
        .iter()
        .enumerate()
        .find_map(|(index, &(id, price))| {
            (id == product).then_some(Offer {
                product,
                before: if index == 0 { 8 } else { 24 + index as i64 * 8 },
                after: if index == 0 {
                    16
                } else {
                    32 + index as i64 * 8
                },
                price,
            })
        })
}

pub(crate) fn valid_change(before: i64, after: i64, cost: i64) -> bool {
    PRODUCTS.iter().any(|&(id, _)| {
        offer(id).is_some_and(|offer| {
            offer.before == before && offer.after == after && offer.price == cost
        })
    })
}

#[derive(Clone, Copy)]
pub struct PurchaseRequest {
    pub product: u32,
    pub count: u8,
}

/// Exactly the native-cart parser's plain homogeneous legacy service branch.
/// Unknown/mixed/native-payment carts are left for their existing handlers.
pub fn parse_request(body: &[u8]) -> Option<PurchaseRequest> {
    if body.len() < 19 || !matches!(body[0], 0 | 2) || body[1] != 0 || body[3] != 0 {
        return None;
    }
    let count = body[2];
    if !(1..=32).contains(&count) || body.len() != 4 + 15 * usize::from(count) {
        return None;
    }
    let product = u32::from_le_bytes(body[7..11].try_into().ok()?);
    offer(product)?;
    let ability = body[5];
    let period = body[6];
    for line in body[4..].chunks_exact(15) {
        if line[0] != 0
            || line[1] != ability
            || line[2] != period
            || u32::from_le_bytes(line[3..7].try_into().ok()?) != product
            || line[7..].iter().any(|b| *b != 0)
        {
            return None;
        }
    }
    Some(PurchaseRequest { product, count })
}

pub fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: PurchaseRequest,
    now: i64,
) -> Result<Option<CapacityPlan>, StoreError> {
    let Some(offer) = offer(request.product).filter(|_| request.count == 1) else {
        return Ok(None);
    };
    plan_capacity_change(
        snapshot,
        row,
        CapacityChange {
            before: offer.before,
            after: offer.after,
            gold_cost: 0,
            cera_cost: offer.price,
            material: 0,
        },
        now,
    )
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}

/// Input is the previous logical Selected; prepared output stays physical for
/// the existing C64 host adoption, with a separate temporary packet projection.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&RequestedRoster>,
    phase: &str,
    current_owner: bool,
    request: PurchaseRequest,
    now: i64,
) -> Result<ExpansionResult, StoreError> {
    let reject = || {
        let mut body = vec![0, 20, 0, 0];
        body.extend(u32::MAX.to_le_bytes());
        body.extend(request.product.to_le_bytes());
        body.extend([0; 12]);
        ExpansionResult {
            prepared: None,
            packets: vec![packet(1, 64, body)],
        }
    };
    let Some(selected) = selected.filter(|_| current_owner && phase == "Town") else {
        return Ok(reject());
    };
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(snapshot) => snapshot,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(reject()),
        Err(error) => return Err(error),
    };
    if !crate::ordinary3_card_session::selected_matches_current(&snapshot, selected)? {
        return Ok(reject());
    }
    let fixed_revision =
        crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?;
    if !requested.is_some_and(|old| {
        old.row.id == selected.id
            && old.row.account_id == selected.account_id
            && old.fixed_revision == fixed_revision
    }) {
        return Ok(reject());
    }
    let Some(offer) = offer(request.product) else {
        return Ok(reject());
    };
    let physical = crate::selection_switch::source_selected_physical(&snapshot, selected)?;
    let Some(plan) = plan(&snapshot, &physical, request, now)? else {
        return Ok(reject());
    };
    let saved = match store.save_native_account_cargo_purchase_stage(
        &snapshot,
        &plan.character,
        &plan.globals,
        offer.price,
    ) {
        Ok(saved) => saved,
        Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
        Err(_) => return Ok(reject()),
    };
    let logical =
        crate::selection_switch::source_selected_runtime(&saved.snapshot, &saved.character)?;
    // c1 changed this service ACK to zero-based cart index/last-index (0,0).
    let mut ack = vec![1, 0];
    ack.extend(u32::MAX.to_le_bytes());
    ack.extend(request.product.to_le_bytes());
    ack.extend([0; 14]);
    let amount = logical.state()?["cera"]
        .as_i64()
        .ok_or(StoreError::InvalidRecord)?;
    let mut wallet = vec![1];
    wallet.extend((amount as u32).to_le_bytes());
    wallet.extend([0; 8]);
    let packets = vec![
        packet(1, 64, ack),
        packet(0, 53, wallet),
        packet(
            0,
            13,
            crate::account_cargo::account_cargo_body(&saved.snapshot, &logical, now)?,
        ),
    ];
    Ok(ExpansionResult {
        prepared: Some(saved),
        packets,
    })
}
