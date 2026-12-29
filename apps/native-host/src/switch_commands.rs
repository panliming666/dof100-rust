//! Source C1421 buff-switch binding, selection and receipt publication.
use crate::{
    selection_session::{RequestedRoster, fixed_view_revision},
    selection_switch::{commit_projection, source_selected_physical},
    skill_switch_projection::{self as projection, SwitchLoadout, SwitchSetPlan},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::activity_body,
};
use std::io;

pub struct SwitchScope<'a> {
    pub selected: Option<&'a CharacterRecord>,
    pub authority: Option<&'a RequestedRoster>,
    pub account: Option<&'a str>,
    pub current: bool,
    pub phase: &'a str,
    pub body: &'a [u8],
    pub now: i64,
}
pub struct SwitchResult {
    pub saved: Option<PreparedSessionCommand>,
    packets: Vec<(u8, u16, Vec<u8>)>,
    active: Option<SwitchLoadout>,
}
impl SwitchResult {
    pub fn publish(
        self,
        selected: &mut Option<CharacterRecord>,
        owner_snapshot: &mut Option<crate::store::NativeAccountSnapshot>,
        roster: &mut Vec<CharacterRecord>,
        mut send: impl FnMut(u8, u16, &[u8]) -> io::Result<()>,
    ) -> io::Result<()> {
        // ApplyTicketRow occurs before the source ACK. No failed send may
        // reverse a committed selection or adopt a fresh no-op authority.
        if let Some(saved) = self.saved {
            *selected = Some(saved.character);
            *roster = saved.snapshot.characters.clone();
            *owner_snapshot = Some(saved.snapshot);
        }
        for (class, op, body) in self.packets {
            send(class, op, &body)?;
        }
        Ok(())
    }
}
fn denied(message: &str, restore: Option<SwitchLoadout>) -> Result<SwitchResult, StoreError> {
    let mut packets = vec![(1, 1421, vec![0, 1, 0])];
    if let Some(active) = restore.as_ref() {
        packets.push((0, 1361, projection::inventory_body(active)?));
        packets.push((0, 488, activity_body(message, false)?));
        packets.push((0, 488, activity_body(message, true)?));
    }
    Ok(SwitchResult {
        saved: None,
        packets,
        active: restore,
    })
}
fn accepted(
    saved: Option<PreparedSessionCommand>,
    active: SwitchLoadout,
    body: &[u8],
) -> Result<SwitchResult, StoreError> {
    let text = if body[2] == 38 {
        if active.skill == 0 {
            "Buff 强化已取消技能选择。".to_owned()
        } else {
            "Buff 强化已保存技能。已登记的部位在地下城施放时生效。".to_owned()
        }
    } else if body[3] == 49 {
        "该部位已取消登记，将使用当前穿戴的物品。".to_owned()
    } else {
        format!("Buff 强化已登记，共 {} 个部位。", active.parts.len())
    };
    // The separate BladeSong activity fact runs after ACK in source, only
    // with its own open schedule and mission state. The native supported
    // activity configuration never opens BladeSong; do not invent a fact.
    Ok(SwitchResult {
        saved,
        packets: vec![(1, 1421, vec![1]), (0, 488, activity_body(&text, false)?)],
        active: Some(active),
    })
}

/// c1 retains the original transaction and adoption behavior, then restores
/// the full inventory immediately after either ACK or eligible rejection.
pub fn execute_c1(
    store: &NativeMysqlStore,
    scope: SwitchScope<'_>,
) -> Result<SwitchResult, StoreError> {
    let mut result = execute(store, scope)?;
    if let Some(active) = &result.active {
        result.packets.retain(|(_, opcode, _)| *opcode != 1361);
        let full = crate::skill_switch_c1::inventory_packets(active)
            .into_iter()
            .map(|packet| (packet.class, packet.opcode, packet.body));
        result.packets.splice(1..1, full);
    }
    Ok(result)
}
pub fn execute(
    store: &NativeMysqlStore,
    scope: SwitchScope<'_>,
) -> Result<SwitchResult, StoreError> {
    let SwitchScope {
        selected,
        authority,
        account,
        current,
        phase,
        body,
        now,
    } = scope;
    let Some(row) =
        selected.filter(|r| current && phase == "Town" && account == Some(r.account_id.as_str()))
    else {
        return denied(projection::SET_TOWN_ERROR, None);
    };
    let snapshot = store.account_snapshot(&row.account_id)?;
    let logical = authority.map_or(row, |a| &a.row);
    let growth = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?
        .active(22, now);
    let restore = || projection::active_switch(logical, now, growth).map(Some);
    match projection::plan_set(logical, body, now, growth)? {
        SwitchSetPlan::Rejected(error) => denied(error, restore()?),
        SwitchSetPlan::Unchanged(active) => accepted(None, active, body),
        SwitchSetPlan::Changed(next) => {
            // Source calls CommitCharacterState only on an actual change.
            // Validate both the raw selected projection and the hidden fixed
            // revision here, not on no-op or lookup failures.
            let result = (|| {
                if fixed_view_revision(&snapshot, &row.account_id)?
                    != authority.and_then(|a| a.fixed_revision)
                {
                    return Err(StoreError::RevisionConflict);
                }
                let before = snapshot
                    .characters
                    .iter()
                    .find(|p| p.id == row.id)
                    .ok_or(StoreError::RevisionConflict)?;
                if source_selected_physical(&snapshot, logical)? != *before
                    || (row != before && source_selected_physical(&snapshot, row)? != *before)
                {
                    return Err(StoreError::RevisionConflict);
                }
                let next = source_selected_physical(&snapshot, &next)?;
                let next = commit_projection(&snapshot, before, &next, now)?;
                store.save_native_character_no_cera_delta_stage(&snapshot, &next)
            })();
            match result {
                Ok(saved) => {
                    let active = projection::active_switch(&saved.character, now, growth)?;
                    accepted(Some(saved), active, body)
                }
                Err(
                    StoreError::Unavailable
                    | StoreError::RevisionConflict
                    | StoreError::InvalidRecord,
                ) => denied(projection::SET_SAVE_ERROR, restore()?),
                Err(error) => Err(error),
            }
        }
    }
}

/// The real source dispatcher sends this after the entire C29/C483/C18 core
/// succeeds, not inside its transaction or before the original ACK/N19.
/// Other asset commands must use their own proved source publication point.
pub fn publish_skill_change(
    store: &NativeMysqlStore,
    before: Option<&CharacterRecord>,
    after: Option<&CharacterRecord>,
    phase: &str,
    now: i64,
    send: impl FnMut(u8, u16, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
    publish_skill_change_using(store, (before, after, phase), now, send, |prior, next| {
        Ok(projection::change_packet(prior, next)?
            .into_iter()
            .map(|(opcode, body)| crate::town_entry::EntryPacket {
                class: 0,
                opcode,
                body,
                compressed: false,
            })
            .collect())
    })
}

/// c1 post-command suffix. Core ACK/N19 and persistence still finish before
/// this method; a failed clear write prevents the following replay write.
pub fn publish_skill_change_c1(
    store: &NativeMysqlStore,
    before: Option<&CharacterRecord>,
    after: Option<&CharacterRecord>,
    phase: &str,
    now: i64,
    send: impl FnMut(u8, u16, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
    publish_skill_change_using(
        store,
        (before, after, phase),
        now,
        send,
        crate::skill_switch_c1::change_packets,
    )
}

fn publish_skill_change_using(
    store: &NativeMysqlStore,
    views: (Option<&CharacterRecord>, Option<&CharacterRecord>, &str),
    now: i64,
    mut send: impl FnMut(u8, u16, &[u8]) -> io::Result<()>,
    encode: impl FnOnce(
        &SwitchLoadout,
        &SwitchLoadout,
    ) -> Result<Vec<crate::town_entry::EntryPacket>, StoreError>,
) -> io::Result<()> {
    let (before, after, phase) = views;
    let Some((before, after)) = before.zip(after).filter(|(a, b)| {
        phase == "Town"
            && a.id == b.id
            && a.account_id == b.account_id
            && a.state_json != b.state_json
            && a.state_json.contains("\"skill_switch_cn\"")
    }) else {
        return Ok(());
    };
    let snapshot = store
        .account_snapshot(&after.account_id)
        .map_err(io::Error::other)?;
    let growth = crate::premium_state::PremiumView::read(&snapshot.globals, &after.account_id)
        .map_err(io::Error::other)?
        .active(22, now);
    let prior = projection::active_switch(before, now, growth).map_err(io::Error::other)?;
    let next = projection::active_switch(after, now, growth).map_err(io::Error::other)?;
    for packet in encode(&prior, &next).map_err(io::Error::other)? {
        send(packet.class, packet.opcode, &packet.body)?;
    }
    Ok(())
}
