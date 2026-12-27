//! Source C100 rename equipped pet, consuming one rename card in either supply view.
use crate::{
    entry_actor::ActorContext,
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeSet, sync::OnceLock};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn one() -> u8 {
    1
}
fn hundred() -> u8 {
    100
}
fn zero(v: &u8) -> bool {
    *v == 0
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Pet {
    slot: i32,
    item: u32,
    serial: u32,
    #[serde(default)]
    name: String,
    #[serde(default = "one")]
    level: u8,
    #[serde(default)]
    exp: u32,
    #[serde(default = "hundred")]
    satiety: u8,
    #[serde(default)]
    enchant_card: u32,
    #[serde(default)]
    enchant_stage: u8,
    #[serde(default, skip_serializing_if = "zero")]
    exp_hundredths: u8,
}
fn eggs() -> Result<&'static Vec<u32>, StoreError> {
    type Catalog = Result<Vec<u32>, StoreError>;
    static DATA: OnceLock<Catalog> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut out = Vec::new();
        for line in include_str!("../resources/native-entry/pet-egg-catalog.txt")
            .lines()
            .filter(|l| !l.starts_with('#'))
        {
            let id = line.parse::<u32>().map_err(|_| invalid())?;
            if id == 0 || out.last().is_some_and(|&old| old >= id) {
                return Err(invalid());
            }
            out.push(id);
        }
        if out.len() != 568 {
            return Err(invalid());
        }
        Ok(out)
    })
    .as_ref()
    .map_err(|e| *e)
}
fn creature(slot: i32) -> bool {
    matches!(slot, 0..=159 | 1000 | 1001)
}
fn food(slot: i32) -> bool {
    (216..=271).contains(&slot)
}
fn bag_slot(state: &Value, slot: i32) -> bool {
    let stage = state
        .get("inventory_expansion_stage")
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .clamp(0, 3);
    (3..=8).contains(&slot) || (65..=96 + 8 * stage).contains(&slot)
}
fn codec() -> Result<VerifiedNativeNameProfile, StoreError> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).map_err(|_| invalid())
}
struct Request {
    slot: i32,
    list: u8,
    name: String,
    echo: [u8; 3],
}
fn request(body: &[u8]) -> Result<Option<Request>, StoreError> {
    if body.len() < 7 || !matches!(body[2], 0 | 7) {
        return Ok(None);
    }
    let len = i32::from_le_bytes(body[3..7].try_into().map_err(|_| invalid())?);
    if !(1..=20).contains(&len) || body.len() != 7 + len as usize {
        return Ok(None);
    }
    let Some(name) = codec()?.decode_nonblank_text(&body[7..], 20).ok() else {
        return Ok(None);
    };
    Ok(Some(Request {
        slot: i32::from(u16::from_le_bytes([body[0], body[1]])),
        list: body[2],
        name: if name == "没有名字" {
            String::new()
        } else {
            name
        },
        echo: [body[0], body[1], body[2]],
    }))
}
fn valid_inventory(pets: &[Pet]) -> bool {
    pets.len() <= 277
        && pets
            .iter()
            .all(|p| p.serial > 0 && p.item > 0 && matches!(p.slot,0..=271|1000|1001|1027..=1029))
        && pets.iter().map(|p| p.slot).collect::<BTreeSet<_>>().len() == pets.len()
        && {
            let creatures: Vec<_> = pets.iter().filter(|p| creature(p.slot)).collect();
            creatures
                .iter()
                .map(|p| p.serial)
                .collect::<BTreeSet<_>>()
                .len()
                == creatures.len()
        }
}
/// Source PetInventory.Write normalizes the entire pet list on gift commit,
/// including explicit defaults and hundredths of experience.
pub(crate) fn gift_pet_inventory(state: &Value) -> Result<Value, StoreError> {
    let pets: Vec<Pet> = state
        .get("pet_inventory")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value(v.clone()).map_err(|_| invalid()))
        .transpose()?
        .unwrap_or_default();
    if !valid_inventory(&pets) {
        return Err(invalid());
    }
    serde_json::to_value(pets).map_err(|_| invalid())
}
fn locked(state: &Value, key: &str) -> bool {
    ["equipment_lock", "inventory_locks", "sort_lock"]
        .iter()
        .any(|field| {
            state
                .get(field)
                .filter(|v| !v.is_null())
                .is_some_and(|v| v.as_object().is_none_or(|m| m.contains_key(key)))
        })
}
fn plan(
    row: &CharacterRecord,
    request: &Request,
    now_ms: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let mut state = row.state()?;
    let mut pets: Vec<Pet> = state
        .get("pet_inventory")
        .filter(|v| !v.is_null())
        .map(|v| serde_json::from_value(v.clone()).map_err(|_| invalid()))
        .transpose()?
        .unwrap_or_default();
    let Some(at) = pets.iter().position(|p| p.slot == 1000) else {
        return Ok(None);
    };
    if eggs()?.binary_search(&pets[at].item).is_ok() || pets[at].name == request.name {
        return Ok(None);
    }
    pets[at].name = request.name.clone();
    if let Some(raw) = state.get("pet_supply_until").filter(|v| !v.is_null()) {
        let Some(times) = raw.as_object() else {
            return Ok(None);
        };
        if times
            .get("25")
            .filter(|v| !v.is_null())
            .is_some_and(|v| v.as_i64().is_none_or(|until| until > now_ms))
        {
            return Ok(None);
        }
    }
    let mut bag = None;
    if request.list == 7 && food(request.slot) {
        let Some(source) = pets
            .iter()
            .position(|p| p.slot == request.slot && p.item == 25 && p.serial > 0)
        else {
            return Ok(None);
        };
        if pets[source].serial == 1 {
            pets.remove(source);
        } else {
            pets[source].serial -= 1;
        }
    } else if request.list == 0 {
        if !bag_slot(&state, request.slot) || locked(&state, &request.slot.to_string()) {
            return Ok(None);
        }
        let mut inventory = crate::tutorial_flags::inventory(&state, now_ms / 1000);
        if inventory.iter().filter(|i| i.0 == request.slot).count() != 1 {
            return Ok(None);
        }
        let Some(source) = inventory
            .iter()
            .position(|i| i.0 == request.slot && i.1 == 25 && i.2 > 0)
        else {
            return Ok(None);
        };
        if inventory[source].2 > 1 {
            inventory[source].2 -= 1;
        } else {
            inventory.remove(source);
            let key = request.slot.to_string();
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
        bag = Some(inventory);
    } else {
        return Ok(None);
    }
    if !valid_inventory(&pets) {
        return Err(invalid());
    }
    if state.get("pet_supply_until").is_none_or(Value::is_null) {
        state["pet_supply_until"] = json!({});
    }
    state["pet_supply_until"]["25"] = json!(now_ms.checked_add(10000).ok_or_else(invalid)?);
    let mut next = if let Some(inventory) = bag {
        let Some(next) = crate::tutorial_flags::write_received_items(
            row,
            state,
            &inventory,
            now_ms / 1000,
            |_| None,
        )?
        else {
            return Ok(None);
        };
        next
    } else {
        let mut next = row.clone();
        next.state_json = state.to_string();
        next
    };
    let mut state = next.state()?;
    state["pet_inventory"] = serde_json::to_value(pets).map_err(|_| invalid())?;
    next.state_json = state.to_string();
    Ok(Some(next))
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub struct Context<'a> {
    pub current_owner: bool,
    pub phase: &'a str,
    pub now_ms: i64,
    pub guild: (u32, u32),
}
/// Source UseItemRejection retains the request list/instance/code on every
/// C44 rejection. Compact C44 is normalized to list 0 for the rename card.
pub fn item_use_rejection(body: &[u8]) -> Vec<u8> {
    let mut result = vec![0; 12];
    result[..3].copy_from_slice(&[0, 20, 0]);
    if body.len() == 10 {
        result[4..12].copy_from_slice(&body[2..10]);
    } else if body.len() >= 11 {
        result[3..12].copy_from_slice(&body[2..11]);
    }
    result
}
/// Only the rename-card branch of native C44 is implemented here; other stackables
/// retain their prior routing. Opening the dialog consumes nothing.
pub fn open_dialog(
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
) -> Result<Option<EntryPacket>, StoreError> {
    let compact = body.len() == 10;
    let (slot, list, instance, code) = if compact {
        (
            i32::from(u16::from_le_bytes([body[0], body[1]])),
            0,
            u32::from_le_bytes(body[2..6].try_into().map_err(|_| invalid())?),
            u32::from_le_bytes(body[6..10].try_into().map_err(|_| invalid())?),
        )
    } else if body.len() >= 15 {
        (
            i32::from(u16::from_le_bytes([body[0], body[1]])),
            body[2],
            u32::from_le_bytes(body[3..7].try_into().map_err(|_| invalid())?),
            u32::from_le_bytes(body[7..11].try_into().map_err(|_| invalid())?),
        )
    } else {
        return Ok(None);
    };
    let reject = || Some(packet(1, 44, item_use_rejection(body)));
    let Some(row) = selected else {
        return Ok(if code == 25 { reject() } else { None });
    };
    let state = row.state()?;
    let pets = crate::pet_inventory::read_pets(row)?;
    let bag = crate::tutorial_flags::inventory(&state, context.now_ms / 1000);
    let known_card = match list {
        7 => pets.iter().any(|p| p.slot == slot && p.item == 25),
        0 => bag.iter().any(|i| i.0 == slot && i.1 == 25),
        _ => false,
    };
    let ready_card = match list {
        7 => {
            food(slot)
                && pets.iter().filter(|p| p.slot == slot).count() == 1
                && pets
                    .iter()
                    .any(|p| p.slot == slot && p.item == 25 && p.serial > 0)
        }
        0 => {
            bag_slot(&state, slot)
                && !locked(&state, &slot.to_string())
                && bag.iter().filter(|i| i.0 == slot).count() == 1
                && bag.iter().any(|i| i.0 == slot && i.1 == 25 && i.2 > 0)
        }
        _ => false,
    };
    if code != 25 && !known_card {
        return Ok(None);
    }
    if !matches!(code, 0 | 25) || (compact && code == 0) {
        return Ok(reject());
    }
    if !context.current_owner || context.phase != "Town" || !ready_card {
        return Ok(reject());
    }
    let equipped = pets.iter().filter(|p| p.slot == 1000).collect::<Vec<_>>();
    if equipped.len() != 1 || eggs()?.binary_search(&equipped[0].item).is_ok() {
        return Ok(reject());
    }
    if let Some(raw) = state.get("pet_supply_until").filter(|v| !v.is_null()) {
        let Some(times) = raw.as_object() else {
            return Ok(reject());
        };
        if times
            .get("25")
            .filter(|v| !v.is_null())
            .is_some_and(|v| v.as_i64().is_none_or(|until| until > context.now_ms))
        {
            return Ok(reject());
        }
    }
    let mut ack = vec![1];
    ack.extend((slot as u16).to_le_bytes());
    ack.push(list);
    ack.extend(instance.to_le_bytes());
    ack.extend(25_u32.to_le_bytes());
    Ok(Some(packet(1, 44, ack)))
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub reply: EntryPacket,
    before: Option<CharacterRecord>,
    request: Option<Request>,
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
    selected_fixed_revision: Option<i64>,
) -> Result<Outcome, StoreError> {
    let reject = || Outcome {
        prepared: None,
        reply: packet(1, 100, vec![0, 20, 0]),
        before: None,
        request: None,
    };
    let Some(row) = selected.filter(|_| context.current_owner && context.phase == "Town") else {
        return Ok(reject());
    };
    let Some(request) = request(body)? else {
        return Ok(reject());
    };
    let snapshot = match store.account_snapshot(&row.account_id) {
        Ok(snapshot) => snapshot,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    let Some(physical) = snapshot.characters.iter().find(|r| r.id == row.id) else {
        return Ok(reject());
    };
    // Reuse the C393-verified fixed-material authority view. Session saves
    // retain physical rows and a separate source hidden revision, whereas
    // C# oracle Selected may already be the projected logical row.
    let runtime = if row.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, row)?
    } else {
        row.clone()
    };
    let Some(next) = plan(&runtime, &request, context.now_ms)? else {
        return Ok(reject());
    };
    if crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
        != selected_fixed_revision
    {
        return Ok(reject());
    }
    let before = match crate::selection_switch::source_selected_physical(&snapshot, &runtime) {
        Ok(value) => value,
        Err(StoreError::InvalidRecord) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    if physical.state_json != before.state_json {
        return Ok(reject());
    }
    let next = crate::selection_switch::source_selected_physical(&snapshot, &next)?;
    let next = crate::selection_switch::commit_projection(
        &snapshot,
        physical,
        &next,
        context.now_ms / 1000,
    )?;
    let prepared = match store.save_native_world_stage(&snapshot, &next, &snapshot.globals, true) {
        Ok(data) => data,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    let mut ack = vec![1];
    ack.extend(request.echo);
    Ok(Outcome {
        prepared: Some(prepared),
        reply: packet(1, 100, ack),
        before: Some(before),
        request: Some(request),
    })
}
/// Adopt the committed Selected before entering this ordered publisher.
pub fn publish<E>(
    outcome: Outcome,
    context: &Context<'_>,
    mut publish: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E>
where
    E: From<StoreError>,
{
    publish(outcome.reply)?;
    let Some(prepared) = outcome.prepared else {
        return Ok(());
    };
    let request = outcome.request.ok_or_else(invalid)?;
    let row = &prepared.character;
    let now = context.now_ms / 1000;
    let mut body = row.id.to_le_bytes().to_vec();
    let name = codec()?.encode_text(&request.name).map_err(|_| invalid())?;
    body.extend((name.len() as u32).to_le_bytes());
    body.extend(name);
    publish(packet(0, 101, body))?;
    if request.list == 0 {
        let before = outcome.before.ok_or_else(invalid)?;
        let old = crate::tutorial_flags::inventory(
            &crate::inventory::runtime_row(&prepared.snapshot, &before, now)?.state()?,
            now,
        );
        let next = crate::tutorial_flags::inventory(
            &crate::inventory::runtime_row(&prepared.snapshot, row, now)?.state()?,
            now,
        );
        let slots = old
            .iter()
            .chain(&next)
            .map(|i| i.0)
            .collect::<BTreeSet<_>>();
        let state = row.state()?;
        for slot in slots {
            let previous = old.iter().find(|i| i.0 == slot);
            let current = next.iter().find(|i| i.0 == slot);
            if previous == current {
                continue;
            }
            let (item, count) = current.map_or((i64::from(u32::MAX), 0), |i| (i.1, i.2));
            let maximum =
                crate::repair_catalog::max_durability(u32::try_from(item).map_err(|_| invalid())?)?;
            publish(packet(
                0,
                14,
                crate::ordinary3_pickup::item_update(&state, slot, item, count, maximum)?,
            ))?;
        }
    }
    let pets = crate::pet_inventory::read_pets(row)?;
    publish(packet(
        0,
        105,
        crate::pet_inventory::pet_details_body(&pets)?,
    ))?;
    publish(packet(0, 13, crate::pet_inventory::pet_bag_body(&pets)?))?;
    let (worn, weapon) = crate::worn_inventory::ordinary_worn13_and_weapon14(row, now)?;
    publish(packet(0, 13, worn))?;
    publish(packet(0, 14, weapon))?;
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(&prepared.snapshot, now)?;
    let premium =
        crate::premium_state::PremiumView::read(&prepared.snapshot.globals, &row.account_id)?;
    let actor = ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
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
        crate::entry_actor::scene_actor(row, &actor, now)?,
    ))
}
