//! Source C1542/C1629 account login and per-character PC rental-box receipts.
//! Exactly these two source reward templates; no general item-grant endpoint.
use crate::{
    inventory::apply_seal,
    period_inventory::{calendar, effective_inventory, write_effective_inventory},
    premium_state::PcClaimView,
    selection_session::RequestedRoster,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
    tutorial_flags::{expansion, locked},
};
use dof100_wire::InventoryRow153;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PcRewardGrade {
    None,
    Legendary,
    Epic,
    RoomOnly,
}
pub(crate) const FACTORY_REWARD_GRADE: PcRewardGrade = PcRewardGrade::Epic;
impl PcRewardGrade {
    pub(crate) fn has_reward(self) -> bool {
        matches!(self, Self::Legendary | Self::Epic)
    }
    fn epic(self) -> bool {
        self == Self::Epic
    }
    fn login_item(self) -> Option<i64> {
        match self {
            Self::Legendary => Some(490007906),
            Self::Epic => Some(490007905),
            _ => None,
        }
    }
}
#[derive(Clone, Debug)]
pub struct PcGrant {
    pub character: CharacterRecord,
    pub globals: Value,
    pub slot: i32,
    pub item: i64,
    pub count: i64,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
/// Direct original SaveFile path (not CommitCharacterState). Preserve switch
/// references and opaque fields. The caller atomically commits the candidate
/// role and account receipt, or neither, under the original trusted day.
pub fn plan(
    snapshot: &NativeAccountSnapshot,
    requested: &RequestedRoster,
    grade: PcRewardGrade,
    opcode: u16,
    request_now: i64,
    stock_now: i64,
) -> Result<Option<PcGrant>, StoreError> {
    if !matches!(opcode, 1542 | 1629) || !grade.has_reward() || (opcode == 1629 && !grade.epic()) {
        return Ok(None);
    }
    let owner = &snapshot.account.id;
    let Some(physical) = snapshot.characters.iter().find(|row| {
        row.id == requested.row.id && &row.account_id == owner && row.slot == requested.row.slot
    }) else {
        return Ok(None);
    };
    if &requested.row.account_id != owner {
        return Ok(None);
    }
    let current = RequestedRoster::from_physical(snapshot, physical)?;
    if current.row.state_json != requested.row.state_json
        || current.fixed_revision != requested.fixed_revision
    {
        return Ok(None);
    }
    let today = calendar(request_now).day;
    if calendar(stock_now).day != today {
        return Ok(None);
    }
    let mut receipt = PcClaimView::read(&snapshot.globals, owner, request_now)?.receipt;
    let login = opcode == 1542;
    if receipt.day.as_deref() != Some(today.as_str())
        || if login {
            receipt.login
        } else {
            receipt.rented(physical.id)
        }
    {
        return Ok(None);
    }
    let item = if login {
        grade.login_item().ok_or(StoreError::InvalidRecord)?
    } else {
        490018656
    };
    let state = requested.row.state()?;
    // Source GetInventory + PlaceInBag. Reward items use consumable tab
    // 65..120, expansion unlocks eight at a time, then quickbar fallback.
    let mut bag = effective_inventory(&state, stock_now);
    let end = (96 + expansion(&state)).min(120);
    // Login boxes have capacity one. Epic rental box uses default capacity
    // int.MaxValue (pinned source metadata checked by the oracle).
    let stack = if login {
        None
    } else {
        bag.iter_mut().find(|r| {
            r.1 == item
                && r.2 < i64::from(i32::MAX)
                && ((65..=end).contains(&r.0) || (3..=8).contains(&r.0))
                && !locked(&state, r.0)
        })
    };
    let (slot, count) = if let Some(row) = stack {
        row.2 += 1;
        (row.0, row.2)
    } else {
        let used = bag.iter().map(|r| r.0).collect::<BTreeSet<_>>();
        if used.len() != bag.len() {
            return Ok(None);
        }
        let Some(slot) = (65..=end)
            .chain(3..=8)
            .find(|s| !used.contains(s) && !locked(&state, *s))
        else {
            return Ok(None);
        };
        bag.push((slot, item, 1));
        (slot, 1)
    };
    let mut next = write_effective_inventory(&state, &bag, stock_now)?;
    let mut read_back = effective_inventory(&next, stock_now);
    read_back.sort_by_key(|r| r.0);
    bag.sort_by_key(|r| r.0);
    if read_back != bag || next["pc_room_inventory_day"].as_str() != Some(today.as_str()) {
        return Ok(None);
    }
    if snapshot.globals["AccountFixedMaterials"]
        .get(owner)
        .is_some()
    {
        crate::selection_story_hunt::physical(&mut next, snapshot, owner)?;
    }
    let mut character = requested.row.clone();
    character.state_json = next.to_string();
    if login {
        receipt.login = true;
    } else {
        receipt
            .rental_characters
            .get_or_insert_with(Vec::new)
            .push(i32::from(physical.id));
    }
    let mut globals = snapshot.globals.clone();
    if globals.get("PcRoomClaims").is_none() {
        globals["PcRoomClaims"] = json!({});
    }
    globals
        .get_mut("PcRoomClaims")
        .and_then(Value::as_object_mut)
        .ok_or(StoreError::InvalidRecord)?
        .insert(
            owner.clone(),
            serde_json::to_value(receipt).map_err(|_| StoreError::InvalidRecord)?,
        );
    Ok(Some(PcGrant {
        character,
        globals,
        slot,
        item,
        count,
    }))
}
fn claim_flags(
    snapshot: &NativeAccountSnapshot,
    character: u16,
    grade: PcRewardGrade,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let view = PcClaimView::read(&snapshot.globals, &snapshot.account.id, now)?;
    let (login, rent) = view.flags(Some(character), grade.has_reward(), grade.epic());
    Ok(vec![
        packet(0, 1505, login.to_vec()),
        packet(0, 1627, rent.to_vec()),
    ])
}
pub fn rejected_unowned(opcode: u16) -> Vec<EntryPacket> {
    vec![packet(1, opcode, vec![0, 19, 0, 1, 0, 0, 0])]
}
pub fn rejected(
    snapshot: &NativeAccountSnapshot,
    character: u16,
    grade: PcRewardGrade,
    opcode: u16,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let view = PcClaimView::read(&snapshot.globals, &snapshot.account.id, now)?;
    let taken = if opcode == 1542 {
        view.receipt.login
    } else {
        view.receipt.rented(character)
    };
    let mut packets = vec![packet(
        1,
        opcode,
        vec![0, 19, 0, if taken { 1 } else { 3 }, 0, 0, 0],
    )];
    packets.extend(claim_flags(snapshot, character, grade, now)?);
    Ok(packets)
}
pub fn accepted(
    snapshot: &NativeAccountSnapshot,
    grant: &PcGrant,
    grade: PcRewardGrade,
    opcode: u16,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let state = grant.character.state()?;
    let mut attributes = [0; 143];
    apply_seal(&mut attributes, &state, grant.slot);
    let mut body = vec![0, 1, 0];
    body.extend(
        InventoryRow153 {
            slot: grant.slot as u16,
            template: crate::starter86::client_template(grant.item) as u32,
            quantity: grant.count as u32,
            attributes,
        }
        .encode(),
    );
    crate::craft::NativeCraftView::read(&state)?.project_packet(0, 14, &mut body)?;
    let mut packets = vec![packet(1, opcode, vec![1, 0, 0, 0, 0]), packet(0, 14, body)];
    packets.extend(claim_flags(snapshot, grant.character.id, grade, now)?);
    Ok(packets)
}
