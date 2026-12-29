//! Original fixed ForestCard title beads precede the C272 pet handler.
//! C1 additionally clears a previous random title table/option on success.
use crate::{
    craft::CraftState,
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Bead {
    item: i64,
    title_table: u16,
    card: u32,
    parts: i32,
    min_rarity: i32,
    cool_time: i64,
    event: u16,
    start: i32,
    end: i32,
    card_visible: bool,
    requires_action: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Target {
    item: i64,
    allowed: Vec<bool>,
    part: i32,
    enchantable: bool,
    start: i32,
    end: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    beads: Vec<Bead>,
    targets: Vec<Target>,
    internal_title_slot: i32,
    actor_title_slot: u16,
}
impl Catalog {
    fn pinned() -> Result<&'static Self, StoreError> {
        static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
        DATA.get_or_init(|| {
            use sha2::{Digest, Sha256};
            let raw = include_bytes!("../resources/native-entry/forest-title-catalog.json");
            if format!("{:x}", Sha256::digest(raw))
                != "16826875b5f42c75c844cc1ff12a55379663b55850ff38dfe118089faf02a8f5"
            {
                return Err(invalid());
            }
            let catalog: Self = serde_json::from_slice(raw).map_err(|_| invalid())?;
            if catalog.schema != 1
                || catalog.source_commit != "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
                || catalog.beads.len() != 65
                || catalog.internal_title_slot != 17
                || catalog.actor_title_slot != 13
                || catalog.beads.iter().enumerate().any(|(index, bead)| {
                    let (item, card) = if index < 63 {
                        (490710745 + index as i64, 490706080 + index as u32)
                    } else {
                        (
                            490710840 + (index - 63) as i64,
                            490710842 + (index - 63) as u32,
                        )
                    };
                    bead.item != item
                        || bead.card != card
                        || bead.title_table != 0
                        || bead.parts != 1 << 17
                        || bead.min_rarity != 0
                        || bead.cool_time != 0
                        || bead.event != 0
                        || !bead.card_visible
                        || !bead.requires_action
                        || bead.start != 65
                        || bead.end != 120
                })
                || catalog.targets.iter().any(|target| {
                    target.allowed.len() != 65
                        || target
                            .allowed
                            .iter()
                            .any(|allowed| *allowed != target.allowed[0])
                })
                || catalog
                    .targets
                    .iter()
                    .filter(|target| target.allowed[0])
                    .count()
                    != 2
                || catalog
                    .targets
                    .iter()
                    .filter(|target| target.allowed[0])
                    .any(|target| {
                        !matches!(target.item, 400330435 | 400330436)
                            || target.part != 17
                            || !target.enchantable
                            || target.start < 3
                            || target.start > target.end
                    })
            {
                return Err(invalid());
            }
            Ok(catalog)
        })
        .as_ref()
        .map_err(|error| *error)
    }
    fn bead(&self, item: i64) -> Option<&Bead> {
        self.beads.iter().find(|bead| bead.item == item)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(item: i64, worn: bool) -> CharacterRecord {
        let key = if worn { "65553" } else { "9" };
        let mut state = json!({
            "inventory": [[65,item,2]], "equipment":[],
            "equipment_craft":{key:{"Item":400330435,"Type":2,"Value":99,"Upgrade":11,
                "EnchantCard":0,"EnchantStage":3,"TitleTable":10001,"TitleOption":17,"UnknownForestField":123}},
            "durability":{key:31}, "unsealed":{key:{"count":1,"ids":[1],"w1":[2],"w2":[3]}},
            "change_ability":{key:[400330435,123456]}, "gold":12345
        });
        if worn {
            state["equipment"] = json!([[17, 400330435]]);
        } else {
            state["inventory"]
                .as_array_mut()
                .unwrap()
                .insert(0, json!([9, 400330435, 1]));
        }
        CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            name: "fixture".into(),
            level: 50,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }
    fn request(item: i64, worn: bool) -> Request {
        Request {
            source: 65,
            list: if worn { 3 } else { 0 },
            target: if worn { 13 } else { 9 },
            item,
        }
    }

    #[test]
    fn every_original_fixed_card_replaces_the_title_and_preserves_instance_fields() {
        let catalog = Catalog::pinned().unwrap();
        for bead in &catalog.beads {
            assert_eq!(card(bead.item).unwrap(), Some(bead.card));
            assert_eq!(event(bead.item).unwrap(), Some(0));
            for worn in [false, true] {
                let row = fixture(bead.item, worn);
                let old = row.state().unwrap();
                let (next, equipment) = plan(&row, request(bead.item, worn), 1790000000)
                    .unwrap()
                    .unwrap();
                assert_eq!(equipment, 400330435);
                let state = next.state().unwrap();
                let key = if worn { "65553" } else { "9" };
                let craft = &state["equipment_craft"][key];
                assert_eq!(craft["EnchantCard"], bead.card);
                assert_eq!(craft["EnchantStage"], 0);
                assert_eq!(craft["TitleTable"], 0);
                assert_eq!(craft["TitleOption"], 0);
                for field in ["Item", "Type", "Value", "Upgrade", "UnknownForestField"] {
                    assert_eq!(craft[field], old["equipment_craft"][key][field]);
                }
                for field in [
                    "durability",
                    "unsealed",
                    "change_ability",
                    "equipment",
                    "gold",
                ] {
                    assert_eq!(state[field], old[field]);
                }
                assert!(
                    state["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|row| *row == json!([65, bead.item, 1]))
                );
                assert!(
                    plan(&next, request(bead.item, worn), 1790000000)
                        .unwrap()
                        .is_none(),
                    "same card is rejected before another debit"
                );
            }
        }
    }

    #[test]
    fn absent_craft_keeps_zero_fields_omitted_and_locked_or_ineligible_records_reject() {
        let item = 490710745;
        let row = fixture(item, false);
        let old = row.state().unwrap();
        let mut absent = row.clone();
        let mut state = old.clone();
        state.as_object_mut().unwrap().remove("equipment_craft");
        absent.state_json = state.to_string();
        let (next, _) = plan(&absent, request(item, false), 1790000000)
            .unwrap()
            .unwrap();
        let next = next.state().unwrap();
        let record = &next["equipment_craft"]["9"];
        assert!(record.get("TitleTable").is_none());
        assert!(record.get("TitleOption").is_none());
        for mutation in 0..7 {
            let mut state = old.clone();
            match mutation {
                0 => state["sort_lock"] = json!({"65":false}),
                1 => state["equipment_lock"] = json!({"9":false}),
                2 => state["equipment_craft"]["9"]["Type"] = json!(128),
                3 => state["equipment_craft"]["9"]["GrowthUntil"] = json!(-1),
                4 => state["equipment_craft"]["9"]["Item"] = json!(400330436),
                5 => state["inventory"][0][1] = json!(400330434),
                6 => state["inventory"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!([65, item, 1])),
                _ => unreachable!(),
            }
            let mut invalid = row.clone();
            invalid.state_json = state.to_string();
            assert!(
                plan(&invalid, request(item, false), 1790000000)
                    .unwrap()
                    .is_none()
            );
            assert_eq!(invalid.state().unwrap(), state);
        }
        assert!(card(490710744).unwrap().is_none());
        assert!(card(490710808).unwrap().is_none());
        assert!(card(490710839).unwrap().is_none());
        assert!(card(490710842).unwrap().is_none());
    }

    #[test]
    fn original_c1_metadata_matches_all_130_before_and_after_core_packets() {
        let source: Value = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/forest-title-catalog.json"
        ))
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
        );
        let cases = source["Projections"].as_array().unwrap();
        assert_eq!(cases.len(), 130);
        use base64::{Engine, engine::general_purpose::STANDARD};
        for case in cases {
            let key = case["Key"].as_i64().unwrap().to_string();
            let list = case["List"].as_u64().unwrap() as u8;
            let slot = case["Slot"].as_u64().unwrap() as u16;
            for (input, output) in [("Before", "BeforeBody"), ("After", "AfterBody")] {
                let state = json!({"equipment_craft":{&key:case[input]}});
                let mut body = vec![0; 156];
                body[0] = list;
                body[1..3].copy_from_slice(&1u16.to_le_bytes());
                body[3..5].copy_from_slice(&slot.to_le_bytes());
                body[5..9].copy_from_slice(&400330435u32.to_le_bytes());
                body[9..13].copy_from_slice(&1u32.to_le_bytes());
                crate::craft::NativeCraftView::read(&state)
                    .unwrap()
                    .project_packet(0, 14, &mut body)
                    .unwrap();
                assert_eq!(
                    body,
                    STANDARD.decode(case[output].as_str().unwrap()).unwrap()
                );
            }
        }
    }
}

pub fn card(item: i64) -> Result<Option<u32>, StoreError> {
    Ok(Catalog::pinned()?.bead(item).map(|bead| bead.card))
}
pub fn event(item: i64) -> Result<Option<u16>, StoreError> {
    Ok(Catalog::pinned()?.bead(item).map(|bead| bead.event))
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn locked(state: &Value, slot: i32) -> bool {
    let key = slot.to_string();
    ["equipment_lock", "inventory_locks", "sort_lock"]
        .iter()
        .any(|name| {
            state
                .get(name)
                .filter(|value| !value.is_null())
                .is_some_and(|value| value.as_object().is_none_or(|map| map.contains_key(&key)))
        })
}
fn extra(state: &Value) -> i32 {
    state
        .get("inventory_expansion_stage")
        .and_then(Value::as_i64)
        .and_then(|value| i32::try_from(value).ok())
        .unwrap_or(0)
        .clamp(0, 3)
        * 8
}
fn allowed(state: &Value, slot: i32, start: i32, end: i32) -> bool {
    let end = if matches!(start, 9 | 65 | 121 | 177 | 233) {
        end.min(start + 31 + extra(state))
    } else {
        end
    };
    (3..=8).contains(&slot) && matches!(start, 9 | 65) || (start..=end).contains(&slot)
}
fn craft(state: &Value) -> Result<BTreeMap<i32, Option<CraftState>>, StoreError> {
    state
        .get("equipment_craft")
        .filter(|value| !value.is_null())
        .map(|value| serde_json::from_value(value.clone()).map_err(|_| invalid()))
        .transpose()
        .map(Option::unwrap_or_default)
}

pub struct Context<'a> {
    pub current_owner: bool,
    pub phase: &'a str,
    pub now: i64,
    pub tick: i64,
    pub ready_at: Option<i64>,
    /// Original SupplySlotAvailable for this held material, supplied by the
    /// trusted session/activity layer. This is never a request field.
    pub supply_available: bool,
}
pub struct OpenOutcome {
    /// Original adjustment=true applies the existing Selected before ACK,
    /// but neither stores a row nor refreshes its hidden material authority.
    pub apply_selected: bool,
    ack: Vec<u8>,
    selected: Option<CharacterRecord>,
    material: (i32, i64, i64),
}
pub fn open_dialog(
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
) -> Result<Option<OpenOutcome>, StoreError> {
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
    let catalog = Catalog::pinned()?;
    let known = catalog.bead(i64::from(code)).is_some();
    let reject = || {
        let mut ack = vec![0, 20, 0, list];
        ack.extend(instance.to_le_bytes());
        ack.extend(code.to_le_bytes());
        Some(OpenOutcome {
            apply_selected: false,
            ack,
            selected: None,
            material: (0, 0, 0),
        })
    };
    let Some(row) = selected else {
        return Ok(if known { reject() } else { None });
    };
    let state = row.state()?;
    let bag = crate::period_inventory::effective_inventory(&state, context.now);
    let material = bag.iter().find(|value| value.0 == slot && value.2 > 0);
    let actual_known = material.is_some_and(|value| catalog.bead(value.1).is_some());
    if !known && !actual_known {
        return Ok(None);
    }
    let Some(material) = material else {
        return Ok(reject());
    };
    if !context.current_owner
        || list != 0
        || !actual_known
        || bag.iter().filter(|value| value.0 == slot).count() != 1
        || code != 0 && i64::from(code) != material.1
        || compact && (code == 0 || locked(&state, slot))
    {
        return Ok(reject());
    }
    let mut ack = vec![1];
    ack.extend((slot as u16).to_le_bytes());
    ack.push(list);
    ack.extend(instance.to_le_bytes());
    ack.extend((if code == 0 { material.1 as u32 } else { code }).to_le_bytes());
    Ok(Some(OpenOutcome {
        apply_selected: true,
        ack,
        selected: Some(row.clone()),
        material: *material,
    }))
}
pub fn publish_open<E>(
    outcome: OpenOutcome,
    mut send: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E>
where
    E: From<StoreError>,
{
    send(packet(1, 44, outcome.ack))?;
    if let Some(row) = outcome.selected {
        let (slot, item, count) = outcome.material;
        let maximum =
            crate::repair_catalog::max_durability(u32::try_from(item).map_err(|_| invalid())?)?;
        send(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&row.state()?, slot, item, count, maximum)?,
        ))?;
    }
    Ok(())
}
#[derive(Clone, Copy)]
struct Request {
    source: i32,
    list: u8,
    target: u16,
    item: i64,
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    /// Source writes PotionReadyAt[-item] = captured tick + CoolTime after
    /// commit and before ApplyTicketRow/any packets, including zero cooldown.
    pub ready_at: Option<(i32, i64)>,
    before: Option<CharacterRecord>,
    request: Request,
    equipment: u32,
}
fn plan(
    row: &CharacterRecord,
    request: Request,
    now: i64,
) -> Result<Option<(CharacterRecord, u32)>, StoreError> {
    let catalog = Catalog::pinned()?;
    let bead = catalog.bead(request.item).ok_or_else(invalid)?;
    if row.level < 1 || !matches!(request.list, 0 | 3) {
        return Ok(None);
    }
    let state = row.state()?;
    let mut bag = crate::period_inventory::effective_inventory(&state, now);
    let sources: Vec<_> = bag
        .iter()
        .enumerate()
        .filter(|(_, value)| value.0 == request.source)
        .collect();
    if sources.len() != 1
        || sources[0].1.1 != request.item
        || sources[0].1.2 <= 0
        || locked(&state, request.source)
        || !allowed(&state, request.source, bead.start, bead.end)
    {
        return Ok(None);
    }
    let source_at = sources[0].0;
    let key;
    let equipment;
    if request.list == 3 {
        if request.target != catalog.actor_title_slot {
            return Ok(None);
        }
        key = 65536 + catalog.internal_title_slot;
        let worn = crate::roster::equipment_for_client(&state, now)?;
        let targets: Vec<_> = worn
            .iter()
            .filter(|value| u16::from(value.0) == request.target)
            .collect();
        if targets.len() != 1 || locked(&state, key) {
            return Ok(None);
        }
        equipment = i64::from(targets[0].1);
    } else {
        key = i32::from(request.target);
        let targets: Vec<_> = bag.iter().filter(|value| value.0 == key).collect();
        if key == request.source
            || !(9..=40 + extra(&state)).contains(&key)
            || targets.len() != 1
            || targets[0].2 != 1
            || locked(&state, key)
        {
            return Ok(None);
        }
        equipment = targets[0].1;
    }
    let Some(target) = catalog
        .targets
        .iter()
        .find(|target| target.item == equipment && target.allowed[0])
    else {
        return Ok(None);
    };
    if request.list == 0 && !allowed(&state, key, target.start, target.end) {
        return Ok(None);
    }
    let states = craft(&state)?;
    let previous = states
        .get(&key)
        .and_then(Option::as_ref)
        .cloned()
        .unwrap_or(CraftState {
            item: equipment,
            ..Default::default()
        });
    if previous.item != equipment
        || previous.growth_until != 0
        || previous.r#type >= 128
        || previous.enchant_card == bead.card
    {
        return Ok(None);
    }
    let mut next = state.clone();
    // Mirror ConsumeCraft's remove/append before WriteReceivedItems
    // normalizes the persisted inventory by slot.
    let consumed = bag.remove(source_at);
    if consumed.2 > 1 {
        bag.push((consumed.0, consumed.1, consumed.2 - 1));
    } else if !crate::tutorial_flags::clear_position(&mut next, &state, request.source, false, now)
    {
        return Ok(None);
    }
    if next.get("equipment_craft").is_none_or(Value::is_null) {
        next["equipment_craft"] = json!({});
    }
    let Some(records) = next["equipment_craft"].as_object_mut() else {
        return Ok(None);
    };
    let target_key = key;
    let key = key.to_string();
    if let Some(record) = records.get_mut(&key).and_then(Value::as_object_mut) {
        record.insert("EnchantCard".into(), json!(bead.card));
        record.insert("EnchantStage".into(), json!(0));
        record.insert("TitleTable".into(), json!(0));
        record.insert("TitleOption".into(), json!(0));
    } else {
        let value = CraftState {
            enchant_card: bead.card,
            enchant_stage: 0,
            title_table: 0,
            title_option: 0,
            ..previous
        };
        records.insert(key, serde_json::to_value(value).map_err(|_| invalid())?);
    }
    let Some(next) = crate::tutorial_flags::write_received_items(row, next, &bag, now, |_| None)?
    else {
        return Ok(None);
    };
    let written = craft(&next.state()?)?;
    let Some(written) = written.get(&target_key).and_then(Option::as_ref) else {
        return Ok(None);
    };
    if written.item != equipment
        || written.enchant_card != bead.card
        || written.enchant_stage != 0
        || written.title_table != 0
        || written.title_option != 0
    {
        return Ok(None);
    }
    Ok(Some((
        next,
        u32::try_from(equipment).map_err(|_| invalid())?,
    )))
}

pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
    fixed_revision: Option<i64>,
) -> Result<Option<Outcome>, StoreError> {
    if body.len() != 10 || body[0] != 0 {
        return Ok(None);
    }
    let Some(row) = selected else {
        return Ok(None);
    };
    let source = i32::from(u16::from_le_bytes([body[1], body[2]]));
    let state = row.state()?;
    let bag = crate::period_inventory::effective_inventory(&state, context.now);
    let item = bag
        .iter()
        .find(|value| value.0 == source)
        .map_or(0, |value| value.1);
    if Catalog::pinned()?.bead(item).is_none() {
        return Ok(None);
    }
    let request = Request {
        source,
        list: body[3],
        target: u16::from_le_bytes([body[4], body[5]]),
        item,
    };
    let reject = || {
        Some(Outcome {
            prepared: None,
            ready_at: None,
            before: None,
            request,
            equipment: 0,
        })
    };
    if !context.current_owner
        || context.phase != "Town"
        || !context.supply_available
        || body[6..10] != [0; 4]
        || context.ready_at.is_some_and(|ready| ready > context.tick)
    {
        return Ok(reject());
    }
    let Some((next, equipment)) = plan(row, request, context.now)? else {
        return Ok(reject());
    };
    // Source has no random draw for this fixed-card family. The validated
    // planned state still precedes raw/hidden CAS; never refresh its input.
    let attempt = (|| {
        let snapshot = store.account_snapshot(&row.account_id)?;
        if crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
            != fixed_revision
        {
            return Err(StoreError::RevisionConflict);
        }
        let expected = crate::selection_switch::source_selected_physical(&snapshot, row)?;
        let before = snapshot
            .characters
            .iter()
            .find(|value| {
                value.id == row.id
                    && value.account_id == row.account_id
                    && value.state_json == expected.state_json
            })
            .ok_or(StoreError::RevisionConflict)?;
        let next = crate::selection_switch::source_selected_physical(&snapshot, &next)?;
        let next =
            crate::selection_switch::commit_projection(&snapshot, before, &next, context.now)?;
        store.save_native_character_no_cera_delta_stage(&snapshot, &next)
    })();
    match attempt {
        Ok(prepared) => Ok(Some(Outcome {
            prepared: Some(prepared),
            ready_at: Some((-(item as i32), context.tick)),
            before: Some(row.clone()),
            request,
            equipment,
        })),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(reject())
        }
        Err(error) => Err(error),
    }
}

/// The caller first adopts the saved physical row, current-ID authority and
/// cooldown. Rendering remains lazy in the exact original publication order.
pub fn publish<E>(
    outcome: Outcome,
    now: i64,
    actor: impl FnOnce(&PreparedSessionCommand) -> Result<Vec<u8>, E>,
    mut send: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E>
where
    E: From<StoreError>,
{
    let Some(saved) = outcome.prepared else {
        return send(packet(1, 272, vec![0, 20, 0]));
    };
    let before = outcome.before.ok_or_else(invalid)?;
    let after =
        crate::selection_switch::source_selected_runtime(&saved.snapshot, &saved.character)?;
    let old = before.state()?;
    let next = after.state()?;
    let a = crate::period_inventory::effective_inventory(&old, now);
    let b = crate::period_inventory::effective_inventory(&next, now);
    let old_craft = crate::craft::NativeCraftView::read(&old)?;
    let next_craft = crate::craft::NativeCraftView::read(&next)?;
    for slot in a
        .iter()
        .chain(&b)
        .map(|value| value.0)
        .collect::<BTreeSet<_>>()
    {
        let prior = a.iter().find(|value| value.0 == slot);
        let current = b.iter().find(|value| value.0 == slot);
        if prior == current && !next_craft.changed_from(&old_craft, slot) {
            continue;
        }
        let (item, count) = current.map_or((i64::from(u32::MAX), 0), |value| (value.1, value.2));
        let maximum =
            crate::repair_catalog::max_durability(u32::try_from(item).map_err(|_| invalid())?)?;
        send(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&next, slot, item, count, maximum)?,
        ))?;
    }
    if outcome.request.list == 3 {
        send(packet(
            0,
            14,
            crate::worn_inventory::worn_update(
                &next,
                outcome.request.target as u8,
                17,
                outcome.equipment,
            )?,
        ))?;
    }
    let [low, high] = outcome.request.target.to_le_bytes();
    send(packet(1, 272, vec![1, outcome.request.list, low, high]))?;
    if outcome.request.list == 3 {
        send(packet(0, 2, actor(&saved)?))?;
    }
    Ok(())
}
