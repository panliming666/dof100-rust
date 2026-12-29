//! c1 C64 ordinary homogeneous gold-priced premium contracts.
//! The source commits gold and account deadlines in one SaveFile, without
//! CommitCharacterState's inventory cleanup or missing-switch pruning.
use crate::{
    premium_state::{PcClaimView, PremiumView},
    selection_session::{RequestedRoster, fixed_view_revision},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};

const WEEK: i64 = 604_800;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offer {
    pub product: u32,
    pub item: i64,
    pub gold: i64,
    pub kind: u8,
}
pub fn offer(product: u32) -> Option<Offer> {
    let (item, gold, kind) = match product {
        105770 => (490706833, 2_000_000, 22),
        105771 => (490706834, 4_000_000, 27),
        105772 => (490706835, 2_000_000, 84),
        103061 => (10000389, 1_500_000, 97),
        _ => return None,
    };
    Some(Offer {
        product,
        item,
        gold,
        kind,
    })
}
#[derive(Clone, Copy, Debug)]
pub struct Request {
    pub product: u32,
    pub quantity: u8,
}
/// Only the existing plain homogeneous legacy-service branch. Native mixed,
/// gift, PC-room, currency-one and option carts retain their own handlers.
pub fn parse_request(body: &[u8]) -> Option<Request> {
    if body.len() < 19 || !matches!(body[0], 0 | 2) || body[1] != 0 || body[3] != 0 {
        return None;
    }
    let quantity = body[2];
    if !(1..=32).contains(&quantity) || body.len() != 4 + 15 * usize::from(quantity) {
        return None;
    }
    let product = u32::from_le_bytes(body[7..11].try_into().ok()?);
    offer(product)?;
    for line in body[4..].chunks_exact(15) {
        if line[0] != 0
            || line[1] != body[5]
            || line[2] != body[6]
            || u32::from_le_bytes(line[3..7].try_into().ok()?) != product
            || line[7..].iter().any(|byte| *byte != 0)
        {
            return None;
        }
    }
    Some(Request { product, quantity })
}
fn balance(row: &CharacterRecord, field: &str) -> i64 {
    row.state()
        .ok()
        .and_then(|state| state[field].as_i64())
        .filter(|value| i32::try_from(*value).is_ok())
        .unwrap_or(0)
        .max(0)
}
pub struct Plan {
    pub character: CharacterRecord,
    pub globals: Value,
}
pub fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: Request,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    if snapshot.account.id != row.account_id {
        return Ok(None);
    }
    let Some(offer) = offer(request.product).filter(|_| (1..=32).contains(&request.quantity))
    else {
        return Ok(None);
    };
    let cost = offer.gold * i64::from(request.quantity);
    if balance(row, "gold") < cost {
        return Ok(None);
    }
    let mut deadlines = PremiumView::read(&snapshot.globals, &row.account_id)?.expirations;
    let Some(expiry) = now
        .max(deadlines.get(&offer.kind).copied().unwrap_or(0))
        .checked_add(WEEK * i64::from(request.quantity))
    else {
        return Ok(None);
    };
    deadlines.insert(offer.kind, expiry);
    let mut globals = snapshot.globals.clone();
    if globals.get("PremiumExpirations").is_none() {
        globals["PremiumExpirations"] = json!({});
    }
    let Some(owners) = globals["PremiumExpirations"].as_object_mut() else {
        return Ok(None);
    };
    owners.insert(
        row.account_id.clone(),
        serde_json::to_value(deadlines).map_err(|_| StoreError::InvalidRecord)?,
    );
    let mut state = row.state()?;
    state["gold"] = json!(balance(row, "gold") - cost);
    let mut character = row.clone();
    character.state_json = state.to_string();
    Ok(Some(Plan { character, globals }))
}

#[derive(Clone, Copy)]
pub struct Perks {
    pub room_type: Option<u8>,
    pub black_diamond: bool,
    pub reward_grade: bool,
    pub epic: bool,
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
    pub publication_failure: Option<StoreError>,
}
pub struct Context<'a> {
    pub current_owner: bool,
    pub requested: Option<&'a RequestedRoster>,
    pub perks: Perks,
}
/// ApplyTicketRow replaces the current ID, never the whole cached roster.
/// The physical cache and its logical/hidden authority remain separate.
pub fn adopt_current_cache(
    snapshot: &NativeAccountSnapshot,
    current: &CharacterRecord,
    roster: &mut [CharacterRecord],
    authority: &mut std::collections::BTreeMap<u16, RequestedRoster>,
) -> Result<(), StoreError> {
    if snapshot.account.id != current.account_id {
        return Err(StoreError::InvalidRecord);
    }
    let view = RequestedRoster::from_physical(snapshot, current)?;
    if let Some(cached) = roster.iter_mut().find(|row| row.id == current.id) {
        *cached = current.clone();
    }
    authority.insert(current.id, view);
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
fn wallets(packets: &mut Vec<EntryPacket>, row: &CharacterRecord) {
    let mut gold = vec![0; 156];
    gold[1] = 1;
    gold[9..13].copy_from_slice(&(balance(row, "gold") as u32).to_le_bytes());
    packets.push(packet(0, 14, gold));
    let mut cera = vec![1];
    cera.extend((balance(row, "cera") as u32).to_le_bytes());
    cera.extend([0; 8]);
    packets.push(packet(0, 53, cera));
}
fn rejected(selected: Option<&CharacterRecord>, request: Request) -> Outcome {
    let mut ack = vec![0, 20, 0, 0];
    ack.extend(u32::MAX.to_le_bytes());
    ack.extend(request.product.to_le_bytes());
    ack.extend([0; 12]);
    let mut packets = vec![packet(1, 64, ack)];
    if let Some(row) = selected {
        wallets(&mut packets, row);
    }
    Outcome {
        prepared: None,
        packets,
        publication_failure: None,
    }
}

pub fn success_packets(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: Request,
    now: i64,
    perks: Perks,
) -> Result<Vec<EntryPacket>, StoreError> {
    let (packets, error) = success_prefix(snapshot, row, request, Ok(now), perks);
    if let Some(error) = error {
        return Err(error);
    }
    Ok(packets)
}
fn success_prefix(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: Request,
    now: Result<i64, StoreError>,
    perks: Perks,
) -> (Vec<EntryPacket>, Option<StoreError>) {
    let mut packets = Vec::new();
    let result = (|| {
        for index in 0..request.quantity {
            let mut ack = vec![1, 0];
            ack.extend(u32::MAX.to_le_bytes());
            ack.extend(request.product.to_le_bytes());
            ack.extend(u32::from(index).to_le_bytes());
            ack.extend(u32::from(request.quantity - 1).to_le_bytes());
            ack.extend([0; 6]);
            packets.push(packet(1, 64, ack));
        }
        let now = now?;
        for notification in PremiumView::read(&snapshot.globals, &row.account_id)?.packets(
            now,
            perks.room_type,
            perks.black_diamond,
        )? {
            packets.push(packet(0, notification.opcode, notification.body));
        }
        let claim = PcClaimView::read(&snapshot.globals, &row.account_id, now)?;
        let (login, rental) = claim.flags(Some(row.id), perks.reward_grade, perks.epic);
        packets.push(packet(0, 1505, login.to_vec()));
        packets.push(packet(0, 1627, rental.to_vec()));
        packets.push(packet(0, 1740, vec![u8::from(perks.epic)]));
        wallets(&mut packets, row);
        Ok::<(), StoreError>(())
    })();
    (packets, result.err())
}

/// Source BuyGoldContractAsync has no Town-only guard. The original caller's
/// CurrentPlayer ownership and the exact old logical row authorize this save.
/// Sample the clock separately for the commit and the later premium view.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    request: Request,
    context: Context<'_>,
    mut clock: impl FnMut() -> i64,
) -> Result<Outcome, StoreError> {
    execute_with_clock(store, selected, request, context, || Ok(clock()))
}
pub fn execute_with_clock(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    request: Request,
    context: Context<'_>,
    mut clock: impl FnMut() -> Result<i64, StoreError>,
) -> Result<Outcome, StoreError> {
    let reject = || rejected(selected, request);
    let Some(row) = selected.filter(|_| context.current_owner) else {
        return Ok(reject());
    };
    let snapshot = match store.account_snapshot(&row.account_id) {
        Ok(value) => value,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(reject()),
        Err(error) => return Err(error),
    };
    if !crate::ordinary3_card_session::selected_matches_current(&snapshot, row)?
        || !context.requested.is_some_and(|old| {
            old.row.id == row.id
                && old.row.account_id == row.account_id
                && fixed_view_revision(&snapshot, &row.account_id).ok() == Some(old.fixed_revision)
        })
    {
        return Ok(reject());
    }
    let planned = match plan(&snapshot, row, request, clock()?) {
        Ok(Some(planned)) => planned,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(reject()),
        Err(error) => return Err(error),
    };
    // CommitPremiumGift directly stages the role and deadlines. It does not
    // call DropMissingSwitchItems or WithInventory, even for expired bag rows.
    let physical =
        crate::selection_switch::source_selected_physical(&snapshot, &planned.character)?;
    let saved = match store.save_native_world_stage(&snapshot, &physical, &planned.globals, true) {
        Ok(saved) => saved,
        Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
        Err(_) => return Ok(reject()),
    };
    let (packets, publication_failure) = success_prefix(
        &saved.snapshot,
        &saved.character,
        request,
        clock(),
        context.perks,
    );
    Ok(Outcome {
        prepared: Some(saved),
        packets,
        publication_failure,
    })
}
