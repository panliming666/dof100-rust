//! fd72's read-only golden capsule rejection feedback. Only source-proven
//! rejected inputs are handled here; an eligible level-up action is left to
//! its original service scope and is never converted into a synthetic failure.
use crate::{
    pet_rename::item_use_rejection,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};

pub const CAPSULE: i64 = 490710140;
pub struct Context<'a> {
    pub current_owner: bool,
    pub phase: &'a str,
    pub town: u32,
    pub area: u32,
    pub now: i64,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}

pub fn rejected(
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    let compact = body.len() == 10;
    let (slot, list, code) = if compact {
        (
            i32::from(u16::from_le_bytes(
                body[..2]
                    .try_into()
                    .map_err(|_| StoreError::InvalidRecord)?,
            )),
            0,
            u32::from_le_bytes(
                body[6..10]
                    .try_into()
                    .map_err(|_| StoreError::InvalidRecord)?,
            ),
        )
    } else if body.len() >= 11 {
        (
            i32::from(u16::from_le_bytes(
                body[..2]
                    .try_into()
                    .map_err(|_| StoreError::InvalidRecord)?,
            )),
            body[2],
            u32::from_le_bytes(
                body[7..11]
                    .try_into()
                    .map_err(|_| StoreError::InvalidRecord)?,
            ),
        )
    } else {
        return Ok(None);
    };
    let state = selected.and_then(|row| row.state().ok());
    let visible = state
        .as_ref()
        .map(|state| crate::period_inventory::effective_inventory(state, context.now))
        .unwrap_or_default();
    let found = visible.iter().find(|item| item.0 == slot && item.2 > 0);
    if i64::from(code) != CAPSULE && found.is_none_or(|item| item.1 != CAPSULE) {
        return Ok(None);
    }
    let ack = || vec![packet(1, 44, item_use_rejection(body))];
    let Some(row) = selected.filter(|_| context.current_owner) else {
        return Ok(Some(ack()));
    };
    let Some(state) = state.as_ref() else {
        return Ok(Some(ack()));
    };
    // The compact adapter rejects a lock before UseMonthlySupplyAsync. Full
    // requests reach that service and therefore receive its later feedback.
    let locked = crate::tutorial_flags::locked(state, slot);
    if compact && (code == 0 || locked) || !compact && body.len() < 15 || list != 0 {
        return Ok(Some(ack()));
    }
    let Some(found) = found else {
        return Ok(Some(ack()));
    };
    if found.1 != CAPSULE
        || code != 0 && i64::from(code) != found.1
        || visible.iter().filter(|item| item.0 == slot).count() != 1
    {
        return Ok(Some(ack()));
    }
    let place = context.town == 38 && context.area == 1;
    // BagRange for the original monthly capsule is the ordinary consumable
    // category; this includes the original quickbar and three eight-slot tiers.
    let allowed = (3..=8).contains(&slot)
        || (65..=96 + crate::tutorial_flags::expansion(state)).contains(&slot);
    let max_exp = dof100_domain::native_level_progression::experience_for_level(95)
        .map_err(|_| StoreError::InvalidRecord)?;
    let definitely_rejected = row.level < 1
        || row.level > 85
        || !place
        || context.phase != "Town"
        || !allowed
        || locked
        || row.effective_experience()? >= max_exp;
    if !definitely_rejected {
        return Ok(None);
    }
    let message = if row.level > 85 {
        "黄金成长胶囊仅供 1 至 85 级角色使用。"
    } else if !place {
        "请进入赛丽亚房间再使用黄金成长胶囊。"
    } else {
        "未使用成长胶囊，请检查道具锁和有效期。"
    };
    let mut packets = ack();
    for short in [false, true] {
        packets.push(packet(
            0,
            488,
            crate::town_entry::activity_body(message, short)?,
        ));
    }
    Ok(Some(packets))
}
