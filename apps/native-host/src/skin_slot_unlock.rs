//! C857 and C507 action 230, one original cosmetic slot expansion coupon.
use crate::{
    entry_actor::{ActorContext, detailed_actor},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::Path};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
/// Source activities.json uses the master switch plus individual event flags.
/// This returns direct configured flags; each domain enforces its own event constraints.
/// This is server-operator configuration, never a client-supplied event bit.
pub fn visible_configured_events(file: Option<&Path>) -> Result<BTreeSet<u16>, StoreError> {
    let Some(file) = file else {
        return Ok(BTreeSet::new());
    };
    let value: Value = match std::fs::read(file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|_| invalid())?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(_) => return Err(StoreError::Unavailable),
    };
    if value["Revision"].as_i64().is_none_or(|v| v < 0) {
        return Err(invalid());
    }
    let master = value["MasterEnabled"].as_bool().ok_or_else(invalid)?;
    let events = value["Events"]
        .as_array()
        .filter(|r| r.len() <= 256)
        .ok_or_else(invalid)?;
    let mut seen = BTreeSet::new();
    let mut visible = BTreeSet::new();
    for event in events {
        let id = event["Id"]
            .as_u64()
            .and_then(|n| u16::try_from(n).ok())
            .filter(|n| *n > 0)
            .ok_or_else(invalid)?;
        if !seen.insert(id)
            || event["Name"]
                .as_str()
                .is_none_or(|s| s.trim().is_empty() || s.encode_utf16().count() > 80)
        {
            return Err(invalid());
        }
        if event["Enabled"].as_bool().ok_or_else(invalid)? && master {
            visible.insert(id);
        }
    }
    Ok(visible)
}
pub fn visible_coupon_events(file: Option<&Path>) -> Result<BTreeSet<u16>, StoreError> {
    Ok(visible_configured_events(file)?
        .into_iter()
        .filter(|id| matches!(id, 601 | 2557))
        .collect())
}
pub fn matches(opcode: u16, body: &[u8]) -> bool {
    opcode == 857 || opcode == 507 && body.len() >= 11 && body[7..11] == 230u32.to_le_bytes()
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
#[derive(Clone, Copy)]
struct Request {
    slot: u16,
    target: u16,
    opcode: u16,
    shape: bool,
}
impl Request {
    fn decode(opcode: u16, body: &[u8]) -> Self {
        let slot = if body.len() >= 2 {
            u16::from_le_bytes([body[0], body[1]])
        } else {
            u16::MAX
        };
        let target = if opcode == 857 && body.len() == 4 {
            u16::from_le_bytes([body[2], body[3]])
        } else {
            33
        };
        let shape = if opcode == 507 {
            body.len() == 19
                && body[2] == 0
                && body[3..7] == [0; 4]
                && body[7..11] == 230u32.to_le_bytes()
                && body[11..19] == [0; 8]
        } else {
            body.len() == 4 && matches!(target, 11 | 33)
        };
        Self {
            slot,
            target,
            opcode,
            shape,
        }
    }
    fn reject(self) -> EntryPacket {
        let body = if self.opcode == 507 {
            let mut body = vec![0, 19, 0];
            body.extend(self.slot.to_le_bytes());
            body.push(0);
            body.extend(230u32.to_le_bytes());
            body
        } else {
            vec![0, u8::from(self.slot == u16::MAX), 0, self.target as u8, 0]
        };
        packet(1, self.opcode, body)
    }
    fn ack(self) -> EntryPacket {
        let body = if self.opcode == 507 {
            let mut body = vec![1];
            body.extend(self.slot.to_le_bytes());
            body.push(0);
            body.extend(230u32.to_le_bytes());
            body
        } else {
            vec![1, self.target as u8, 0]
        };
        packet(1, self.opcode, body)
    }
}
pub struct Context<'a> {
    pub current_owner: bool,
    pub phase: &'a str,
    pub ordinary_channel: bool,
    pub now: i64,
    pub visible_events: &'a BTreeSet<u16>,
    pub guild: (u32, u32),
}
fn integer(state: &Value, name: &str) -> i32 {
    state
        .get(name)
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
}
fn allowed_slot(state: &Value, slot: i32, start: i32) -> bool {
    if (3..=8).contains(&slot) {
        return start == 65;
    }
    (start..=start + 31 + 8 * integer(state, "inventory_expansion_stage").clamp(0, 3))
        .contains(&slot)
}
fn plan(
    selected: &CharacterRecord,
    request: Request,
    context: &Context<'_>,
) -> Result<Option<CharacterRecord>, StoreError> {
    if !context.current_owner || context.phase != "Town" || !request.shape || request.slot < 3 {
        return Ok(None);
    }
    let mut state = selected.state()?;
    let bit = if request.target == 11 { 8 } else { 32 };
    let flags = integer(&state, "ex_equip_slot_stat");
    if flags & bit != 0 {
        return Ok(None);
    }
    let slot = i32::from(request.slot);
    let key = slot.to_string();
    if ["equipment_lock", "inventory_locks", "sort_lock"]
        .iter()
        .any(|name| {
            state
                .get(name)
                .filter(|v| !v.is_null())
                .is_some_and(|v| v.as_object().is_none_or(|m| m.contains_key(&key)))
        })
    {
        return Ok(None);
    }
    let mut items = crate::tutorial_flags::inventory(&state, context.now);
    if items.iter().filter(|i| i.0 == slot).count() != 1 {
        return Ok(None);
    }
    let Some(at) = items.iter().position(|i| i.0 == slot && i.2 > 0) else {
        return Ok(None);
    };
    let (_, item, count) = items[at];
    let (start, event) = match (request.target, item) {
        (11, 490700411) => (121, 0),
        (33, 490703887) => (65, 0),
        (33, 490020769) => (65, 601),
        (33, 490022060) => (65, 2557),
        _ => return Ok(None),
    };
    if !allowed_slot(&state, slot, start)
        || event != 0 && (!context.ordinary_channel || !context.visible_events.contains(&event))
    {
        return Ok(None);
    }
    if count > 1 {
        items[at].2 -= 1
    } else {
        items.remove(at);
        // ClearBagPosition removes only the consumed bag position's metadata;
        // null entries are left unchanged and any malformed map rejects use.
        for name in [
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
        ] {
            if let Some(raw) = state.get_mut(name).filter(|v| !v.is_null()) {
                let Some(map) = raw.as_object_mut() else {
                    return Ok(None);
                };
                if map.get(&key).is_some_and(|v| !v.is_null()) {
                    map.shift_remove(&key);
                }
            }
        }
    }
    let Some(mut next) =
        crate::tutorial_flags::write_received_items(selected, state, &items, context.now, |_| {
            None
        })?
    else {
        return Ok(None);
    };
    let mut state = next.state()?;
    state["ex_equip_slot_stat"] = json!(flags | bit);
    next.state_json = state.to_string();
    Ok(Some(next))
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub reply: EntryPacket,
}
/// Exactly one durable source commit, before ACK and refresh frames. Rejection
/// never consumes a coupon or modifies the equipment slot state.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    opcode: u16,
    body: &[u8],
    context: &Context<'_>,
    selected_fixed_revision: Option<i64>,
) -> Result<Outcome, StoreError> {
    if !matches(opcode, body) {
        return Err(invalid());
    }
    let request = Request::decode(opcode, body);
    let reject = || Outcome {
        prepared: None,
        reply: request.reject(),
    };
    let Some(selected) = selected else {
        return Ok(reject());
    };
    if !context.current_owner || context.phase != "Town" || !request.shape || request.slot < 3 {
        return Ok(reject());
    }
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(value) => value,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    let Some(physical) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
        return Ok(reject());
    };
    let runtime = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    let Some(next) = plan(&runtime, request, context)? else {
        return Ok(reject());
    };
    if crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
        != selected_fixed_revision
    {
        return Ok(reject());
    }
    let before = match crate::selection_switch::source_selected_physical(&snapshot, &runtime) {
        Ok(value) => value,
        Err(StoreError::InvalidRecord) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    if before.state_json != physical.state_json {
        return Ok(reject());
    }
    let next = crate::selection_switch::source_selected_physical(&snapshot, &next)?;
    let next = crate::selection_switch::commit_projection(&snapshot, physical, &next, context.now)?;
    let prepared = match store.save_native_world_stage(&snapshot, &next, &snapshot.globals, true) {
        Ok(data) => data,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    Ok(Outcome {
        prepared: Some(prepared),
        reply: request.ack(),
    })
}
/// Generate and publish each original refresh at its source boundary. A late
/// actor or transport failure never retracts ACK/earlier frames or coupon save.
pub fn publish_refresh<E>(
    prepared: &PreparedSessionCommand,
    context: &Context<'_>,
    mut publish: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E>
where
    E: From<StoreError>,
{
    let row = &prepared.character;
    publish(packet(
        0,
        13,
        crate::inventory::main_bag_body(&prepared.snapshot, row, context.now)?,
    ))?;
    let pets = crate::pet_inventory::read_pets(row)?;
    publish(packet(
        0,
        105,
        crate::pet_inventory::pet_details_body(&pets)?,
    ))?;
    publish(packet(0, 13, crate::pet_inventory::pet_bag_body(&pets)?))?;
    let (worn, weapon) = crate::worn_inventory::ordinary_worn13_and_weapon14(row, context.now)?;
    publish(packet(0, 13, worn))?;
    publish(packet(0, 14, weapon))?;
    let profile =
        crate::adventure::NativeAdventureProfile::from_snapshot(&prepared.snapshot, context.now)?;
    let premium =
        crate::premium_state::PremiumView::read(&prepared.snapshot.globals, &row.account_id)?;
    let actor = ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(context.now),
        speech_standing: crate::social_state::standing(
            &prepared.snapshot.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: context.guild.0,
        guild_group: context.guild.1,
    };
    publish(packet(
        0,
        2,
        detailed_actor(row, &actor, true, context.now)?,
    ))
}

/// ACK and each refresh form one ordered publication prefix after a successful
/// save. This is also the one production entry for rejected command replies.
pub fn publish_outcome<E>(
    outcome: Outcome,
    context: &Context<'_>,
    mut publish: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E>
where
    E: From<StoreError>,
{
    publish(outcome.reply)?;
    if let Some(prepared) = outcome.prepared {
        publish_refresh(&prepared, context, publish)
    } else {
        Ok(())
    }
}
