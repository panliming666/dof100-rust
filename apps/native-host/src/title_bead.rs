//! C1 direct title beads have priority over the original C272 pet handler.
//! Only the 32 original TitleRolls materials and two original titles enter.
use crate::{
    craft::CraftState,
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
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
    table: u16,
    card: u32,
    parts: i32,
    min_rarity: i32,
    cool_time: i64,
    event: u16,
    start: i32,
    end: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Target {
    item: i64,
    allowed: bool,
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
    options: BTreeMap<u16, Vec<[i32; 2]>>,
    targets: Vec<Target>,
    internal_title_slot: i32,
    actor_title_slot: u16,
}
impl Catalog {
    fn pinned() -> Result<&'static Self, StoreError> {
        static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
        DATA.get_or_init(|| {
            let catalog: Self = serde_json::from_slice(include_bytes!(
                "../resources/native-entry/title-bead-catalog.json"
            ))
            .map_err(|_| invalid())?;
            if catalog.schema != 1
                || catalog.source_commit != "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
                || catalog.beads.len() != 32
                || catalog.options.len() != 32
                || catalog.internal_title_slot != 17
                || catalog.actor_title_slot != 13
                || catalog.beads.iter().enumerate().any(|(index, bead)| {
                    bead.item != 490710808 + index as i64
                        || bead.card != 0
                        || bead.parts != 1 << 17
                        || bead.min_rarity != 0
                        || bead.cool_time != 0
                        || !catalog.options.contains_key(&bead.table)
                        || bead.start < 3
                        || bead.start > bead.end
                })
                || catalog.options.values().any(|rows| {
                    rows.is_empty()
                        || rows.iter().any(|row| row[0] <= 0 || row[1] < 0)
                        || !rows.iter().any(|row| row[1] > 0)
                })
                || catalog
                    .targets
                    .iter()
                    .filter(|target| target.allowed)
                    .count()
                    != 2
                || catalog
                    .targets
                    .iter()
                    .filter(|target| target.allowed)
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

pub fn table(item: i64) -> Result<Option<u16>, StoreError> {
    Ok(Catalog::pinned()?.bead(item).map(|bead| bead.table))
}
pub fn event(item: i64) -> Result<Option<u16>, StoreError> {
    Ok(Catalog::pinned()?.bead(item).map(|bead| bead.event))
}
pub fn total_weight(item: i64) -> Result<i32, StoreError> {
    let catalog = Catalog::pinned()?;
    let table = catalog.bead(item).ok_or_else(invalid)?.table;
    catalog.options[&table].iter().try_fold(0_i32, |sum, row| {
        sum.checked_add(row[0].checked_mul(row[1]).ok_or_else(invalid)?)
            .ok_or_else(invalid)
    })
}
pub fn option_for_roll(item: i64, mut roll: i32) -> Result<u16, StoreError> {
    let catalog = Catalog::pinned()?;
    let table = catalog.bead(item).ok_or_else(invalid)?.table;
    if !(0..total_weight(item)?).contains(&roll) {
        return Err(invalid());
    }
    let mut first = 1_i32;
    for &[count, weight] in &catalog.options[&table] {
        let width = count.checked_mul(weight).ok_or_else(invalid)?;
        if roll < width {
            return u16::try_from(first + roll / weight).map_err(|_| invalid());
        }
        roll -= width;
        first = first.checked_add(count).ok_or_else(invalid)?;
    }
    Err(invalid())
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
    random: &mut impl LootRandom,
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
        .find(|target| target.item == equipment && target.allowed)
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
    if previous.item != equipment || previous.growth_until != 0 || previous.r#type >= 128 {
        return Ok(None);
    }
    let mut next = state.clone();
    // Mirror ConsumeCraft's remove/append before WriteReceivedItems
    // normalizes the persisted inventory by slot.
    let consumed = bag.remove(source_at);
    if consumed.2 > 1 {
        bag.push((consumed.0, consumed.1, consumed.2 - 1));
    } else {
        if !crate::tutorial_flags::clear_position(&mut next, &state, request.source, false, now) {
            return Ok(None);
        }
    }
    if next.get("equipment_craft").is_none_or(Value::is_null) {
        next["equipment_craft"] = json!({});
    }
    let Some(records) = next["equipment_craft"].as_object_mut() else {
        return Ok(None);
    };
    let total = total_weight(request.item)?;
    let roll = random.draw(DrawKind::NextMax, 0, i64::from(total))?;
    let option = option_for_roll(request.item, i32::try_from(roll).map_err(|_| invalid())?)?;
    let target_key = key;
    let key = key.to_string();
    if let Some(record) = records.get_mut(&key).and_then(Value::as_object_mut) {
        record.insert("EnchantCard".into(), json!(0));
        record.insert("EnchantStage".into(), json!(0));
        record.insert("TitleTable".into(), json!(bead.table));
        record.insert("TitleOption".into(), json!(option));
    } else {
        let value = CraftState {
            enchant_card: 0,
            enchant_stage: 0,
            title_table: bead.table,
            title_option: option,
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
        || written.enchant_card != 0
        || written.enchant_stage != 0
        || written.title_table != bead.table
        || written.title_option != option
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
    execute_with_random(
        store,
        selected,
        body,
        context,
        fixed_revision,
        &mut TrustedLootRandom,
    )
}
pub fn execute_with_random(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
    fixed_revision: Option<i64>,
    random: &mut impl LootRandom,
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
    let Some((next, equipment)) = plan(row, request, context.now, random)? else {
        return Ok(reject());
    };
    // Source draws the option before CommitCharacterState's physical/raw and
    // hidden material-version CAS. Never refresh the cached logical input.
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
