//! Original C30 fixed-denomination revival coupons. A coupon is a bag item,
//! not a coin balance, until the source CommitCharacterState succeeds.
use crate::{
    ordinary3_pickup::{commit_candidate, item_update},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
    tutorial_flags::{clear_position, expansion, inventory, locked, write_received_items},
};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use std::collections::BTreeSet;

const SELECT: &str = "请选择背包中的复活币、贺年币或硬币册。";
const UNDEFINED: &str = "本版未标明这件道具的补充数量，已保留道具。";
const POSITION: &str = "道具已锁定或位置已变化，请检查背包。";
const BALANCE: &str = "复活币余额不能继续增加，请检查背包。";
const SAVE: &str = "无法保存复活币余额，请刷新背包后重试。";
const WRONG_ACTION: &str = "请使用背包中的复活币兑换操作，未扣除道具。";

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn feedback(packets: &mut Vec<EntryPacket>, text: &str) -> Result<(), StoreError> {
    let bytes = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| invalid())?
        .encode_text(text)
        .map_err(|_| invalid())?;
    if bytes.len() > 1000 {
        return Err(invalid());
    }
    for kind in [2, 3] {
        let mut body = vec![kind];
        body.extend((bytes.len() as u32).to_le_bytes());
        body.extend_from_slice(&bytes);
        packets.push(packet(0, 488, body));
    }
    Ok(())
}
fn template(item: i64) -> bool {
    matches!(item, 42 | 7180 | 7181 | 10098140)
}
fn amount(item: i64) -> Option<u32> {
    match item {
        42 | 7180 => Some(1),
        7181 => Some(5),
        _ => None,
    }
}
fn denied(reason: Option<&str>) -> Result<Outcome, StoreError> {
    let mut packets = vec![packet(1, 30, vec![0, 20, 0])];
    if let Some(reason) = reason {
        feedback(&mut packets, reason)?;
    }
    Ok(Outcome {
        prepared: None,
        packets,
    })
}
pub struct Context<'a> {
    pub current_owner: bool,
    pub phase: &'a str,
    pub now: i64,
    pub retained_snapshot: Option<&'a NativeAccountSnapshot>,
    pub fixed_revision: Option<i64>,
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}
struct Grant {
    character: CharacterRecord,
    added: u32,
    balance: i64,
}
fn plan(
    row: &CharacterRecord,
    slot: i32,
    now: i64,
) -> Result<Result<Grant, &'static str>, StoreError> {
    let before = row.state()?;
    let mut items = inventory(&before, now);
    let Some(at) = items.iter().position(|i| i.0 == slot) else {
        return Ok(Err(SELECT));
    };
    let item = items[at].1;
    let Some(added) = amount(item) else {
        return Ok(Err(if item == 10098140 { UNDEFINED } else { SELECT }));
    };
    // Pinned original CategoryRange for all three supported consumables is
    // 65..120, with the normal 32+8*expansion unlock and quick bar 3..8.
    if !(3..=8).contains(&slot) && !(65..=96 + expansion(&before)).contains(&slot) {
        return Ok(Err(SELECT));
    }
    if locked(&before, slot) || items.iter().filter(|i| i.0 == slot).count() != 1 || items[at].2 < 1
    {
        return Ok(Err(POSITION));
    }
    let mut next = before.clone();
    items[at].2 -= 1;
    if items[at].2 == 0 {
        items.remove(at);
        if !clear_position(&mut next, &before, slot, false, now) {
            return Ok(Err(POSITION));
        }
    }
    let Some(balance) = items
        .iter()
        .filter(|i| i.1 == 1)
        .try_fold(0i64, |sum, i| sum.checked_add(i.2))
    else {
        return Ok(Err(BALANCE));
    };
    if balance < 0
        || balance > i64::from(i32::MAX) - i64::from(added)
        || items.iter().any(|i| i.0 == 1 && i.1 != 1)
    {
        return Ok(Err(BALANCE));
    }
    let balance = balance + i64::from(added);
    items.retain(|i| i.1 != 1);
    items.push((1, 1, balance));
    let Some(character) =
        write_received_items(row, next, &items, now, |item| (item == 1).then_some(0))?
    else {
        return Ok(Err(SAVE));
    };
    Ok(Ok(Grant {
        character,
        added,
        balance,
    }))
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
) -> Result<Outcome, StoreError> {
    let Some(selected) = selected.filter(|_| {
        context.current_owner && matches!(context.phase, "Town" | "Dungeon") && body.len() == 2
    }) else {
        return denied(None);
    };
    let slot = u16::from_le_bytes(body.try_into().map_err(|_| invalid())?);
    let previous = context.retained_snapshot.ok_or_else(invalid)?;
    let logical = if previous.characters.iter().any(|row| row == selected) {
        crate::selection_switch::source_selected_runtime(previous, selected)?
    } else {
        selected.clone()
    };
    let grant = match plan(&logical, i32::from(slot), context.now)? {
        Ok(grant) => grant,
        Err(reason) => return denied(Some(reason)),
    };
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(snapshot) => snapshot,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return denied(Some(SAVE)),
        Err(e) => return Err(e),
    };
    if crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
        != context.fixed_revision
        || !crate::ordinary3_card_session::selected_matches_current(&snapshot, &logical)?
    {
        return denied(Some(SAVE));
    }
    let physical = crate::selection_switch::source_selected_physical(previous, &logical)?;
    let candidate = commit_candidate(&snapshot, &physical, grant.character.state()?, context.now)?;
    let prepared =
        match store.save_native_world_stage(&snapshot, &candidate, &snapshot.globals, true) {
            Ok(saved) => saved,
            Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
                return denied(Some(SAVE));
            }
            Err(e) => return Err(e),
        };
    let after =
        crate::selection_switch::source_selected_runtime(&prepared.snapshot, &prepared.character)?;
    let before_items = inventory(&logical.state()?, context.now);
    let after_state = after.state()?;
    let after_items = inventory(&after_state, context.now);
    let mut ack = vec![1];
    ack.extend_from_slice(&slot.to_le_bytes());
    ack.push(u8::MAX);
    ack.extend_from_slice(&grant.added.to_le_bytes());
    ack.extend([0; 4]);
    let mut packets = vec![packet(1, 30, ack)];
    let slots = before_items
        .iter()
        .chain(&after_items)
        .map(|i| i.0)
        .collect::<BTreeSet<_>>();
    for slot in slots {
        let old = before_items.iter().find(|i| i.0 == slot);
        let current = after_items.iter().find(|i| i.0 == slot);
        if old == current {
            continue;
        }
        let (item, count) = current.map_or((i64::from(u32::MAX), 0), |i| (i.1, i.2));
        packets.push(packet(
            0,
            14,
            item_update(&after_state, slot, item, count, 0)?,
        ));
    }
    feedback(
        &mut packets,
        &format!(
            "已补充 {} 个复活币，当前共 {} 个。",
            grant.added, grant.balance
        ),
    )?;
    Ok(Outcome {
        prepared: Some(prepared),
        packets,
    })
}
/// Source C44 explicitly refuses the older action for these coupon templates;
/// it cannot deduct the same slot after a completed C30.
pub fn wrong_action(
    selected: Option<&CharacterRecord>,
    body: &[u8],
    current_owner: bool,
    now: i64,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    let compact = body.len() == 10;
    if !compact && body.len() < 15 {
        return Ok(None);
    }
    let slot = i32::from(u16::from_le_bytes(
        body[..2].try_into().map_err(|_| invalid())?,
    ));
    let (list, code) = if compact {
        (
            0,
            u32::from_le_bytes(body[6..10].try_into().map_err(|_| invalid())?),
        )
    } else {
        (
            body[2],
            u32::from_le_bytes(body[7..11].try_into().map_err(|_| invalid())?),
        )
    };
    if list != 0 {
        return Ok(None);
    }
    let state = selected.map(CharacterRecord::state).transpose()?;
    let bag = state
        .as_ref()
        .map(|v| inventory(v, now))
        .unwrap_or_default();
    let item = bag.iter().find(|i| i.0 == slot && i.2 > 0).map(|i| i.1);
    if !template(i64::from(code)) && !item.is_some_and(template) {
        return Ok(None);
    }
    let mut packets = vec![packet(1, 44, crate::pet_rename::item_use_rejection(body))];
    if current_owner
        && (!compact || code != 0 && !locked(state.as_ref().ok_or_else(invalid)?, slot))
        && bag.iter().filter(|i| i.0 == slot).count() == 1
        && item.is_some_and(|i| template(i) && (code == 0 || i == i64::from(code)))
    {
        feedback(&mut packets, WRONG_ACTION)?;
    }
    Ok(Some(packets))
}
