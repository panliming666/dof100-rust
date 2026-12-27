//! Original C251 pure town-effect items. The Joust reward producer is not
//! implemented by this ordinary scene-only operation.
use crate::{
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use std::collections::BTreeMap;

pub struct EffectResult {
    pub saved: Option<PreparedSessionCommand>,
    pub cooldown: Option<(i32, i64)>,
    pub packets: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn fail(feedback: Option<&str>) -> Result<Option<EffectResult>, StoreError> {
    let mut packets = vec![packet(1, 251, vec![0, 22, 0])];
    if let Some(text) = feedback {
        crate::mailbox_commands::activity(&mut packets, text, true)?;
    }
    Ok(Some(EffectResult {
        saved: None,
        cooldown: None,
        packets,
    }))
}
pub fn cooldown(item: u32) -> i64 {
    match item {
        2680401 | 2680415 => 10_000,
        7576 => 5_000,
        10000113 | 10000114 => 1_000,
        10002625 => 100,
        _ => 0,
    }
}
pub struct Context<'a> {
    pub owner: bool,
    pub phase: &'a str,
    pub dead: bool,
    pub now: i64,
    pub tick: i64,
    pub timers: &'a BTreeMap<i32, i64>,
}
/// The host serves ordinary channels only, with no admitted special run or
/// special party. The exact-source effect/CAS is independent of all activity
/// rewards and authorizes no unimplemented producer.
pub fn execute(
    store: &NativeMysqlStore,
    row: Option<&CharacterRecord>,
    request: &[u8],
    c: &Context<'_>,
) -> Result<Option<EffectResult>, StoreError> {
    let Some(row) = row.filter(|_| c.owner && request.len() == 6) else {
        return fail(None);
    };
    let item = u32::from_le_bytes(request[..4].try_into().expect("request"));
    let slot = i32::from(u16::from_le_bytes(
        request[4..].try_into().expect("request"),
    ));
    if item == 490009180 {
        return Ok(None);
    }
    let delay = cooldown(item);
    let waiting = c
        .timers
        .get(&(item as i32))
        .is_some_and(|&ready| c.tick < ready);
    if waiting {
        return fail(None);
    }
    let denial = if delay == 0 {
        "当前道具尚不支持此燃放方式，未扣除道具。"
    } else {
        "请在城镇使用，检查道具位置和锁定状态，未扣除道具。"
    };
    if delay == 0 || c.dead || c.phase != "Town" {
        return fail(Some(denial));
    }
    let state = row.state()?;
    let Ok(mut bag) = crate::inventory::rows(&state) else {
        return fail(Some(denial));
    };
    if !(3..=8).contains(&slot)
        && !(65..=96 + crate::tutorial_flags::expansion(&state)).contains(&slot)
        || crate::tutorial_flags::locked(&state, slot)
        || bag.iter().filter(|v| v.0 == slot).count() != 1
    {
        return fail(Some(denial));
    }
    let Some(at) = bag
        .iter()
        .position(|v| v.0 == slot && v.1 == i64::from(item) && v.2 > 0)
    else {
        return fail(Some(denial));
    };
    let snapshot = match store.account_snapshot(&row.account_id) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return fail(Some(denial)),
        Err(e) => return Err(e),
    };
    if !snapshot.characters.iter().any(|r| r == row) {
        return fail(Some(denial));
    }
    // Do not debit a hidden/expired or shared authority. The source permits
    // canonical ordinary bag rows and writes their effective inventory.
    if serde_json::json!(bag) != state["inventory"]
        || crate::inventory::runtime_row(&snapshot, row, c.now)?.state()?["inventory"]
            != serde_json::json!(bag)
    {
        return fail(Some(denial));
    }
    let remaining = bag[at].2 - 1;
    let mut next = state.clone();
    if remaining == 0 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut next, &state, slot, false, c.now) {
            return fail(Some(denial));
        }
    } else {
        bag[at].2 = remaining;
    }
    next = crate::period_inventory::write_effective_inventory(&next, &bag, c.now)?;
    let mut candidate = row.clone();
    candidate.state_json = next.to_string();
    let candidate = crate::selection_switch::commit_projection(&snapshot, row, &candidate, c.now)?;
    let mut ack = vec![1];
    ack.extend((slot as u16).to_le_bytes());
    ack.push(0);
    let mut display = row.id.to_le_bytes().to_vec();
    display.extend(item.to_le_bytes());
    display.push(0);
    let packets = vec![
        packet(1, 251, ack),
        packet(0, 219, display),
        packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(
                &candidate.state()?,
                slot,
                if remaining == 0 {
                    i64::from(u32::MAX)
                } else {
                    i64::from(item)
                },
                remaining,
                0,
            )?,
        ),
    ];
    let ready = c.tick.checked_add(delay).ok_or(StoreError::InvalidRecord)?;
    match store.save_native_character_no_cera_delta_stage(&snapshot, &candidate) {
        Ok(saved) => Ok(Some(EffectResult {
            saved: Some(saved),
            cooldown: Some((item as i32, ready)),
            packets,
        })),
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => fail(Some(denial)),
        Err(e) => Err(e),
    }
}
/// Source ordering: ACK -> own display -> scene peers -> own bag calibration.
/// Any source send error stops its suffix; peer transport failure is handled
/// by the shared scene broadcaster, not by compensating the committed item.
pub fn publish(
    packets: &[EntryPacket],
    mut send: impl FnMut(&EntryPacket) -> std::io::Result<()>,
    mut peers: impl FnMut(&[u8]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    for p in packets {
        send(p)?;
        if p.class == 0 && p.opcode == 219 {
            peers(&p.body)?;
        }
    }
    Ok(())
}
