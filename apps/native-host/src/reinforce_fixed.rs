//! Permanent C80 tickets. Only the independent I profile additionally
//! accepts the verified chance-based reinforcement and amplification rows.
//! A failed draw spends the ticket, never the equipment or its old rank.
use crate::{
    craft::{CraftState, NativeCraftView},
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    sync::OnceLock,
};

pub(crate) mod paid;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    source_commit: String,
    tickets: BTreeMap<i64, i32>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let c: Catalog = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/reinforce-fixed.json"
        ))
        .map_err(|_| invalid())?;
        if c.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || c.tickets.len() != 21
            || c.tickets
                .iter()
                .any(|(id, n)| *id <= 0 || *id >= 100_000_000 || !(1..=13).contains(n))
        {
            return Err(invalid());
        }
        Ok(c)
    })
    .as_ref()
    .map_err(|e| *e)
}
type Range = (u32, u32, u8, u8);
fn targets() -> Result<&'static Vec<Range>, StoreError> {
    static DATA: OnceLock<Result<Vec<Range>, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let b64 = include_str!("../resources/native-entry/reinforce-fixed-targets.b64")
            .lines()
            .collect::<String>();
        let zipped = STANDARD.decode(b64).map_err(|_| invalid())?;
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(zipped.as_slice())
            .take(48351)
            .read_to_end(&mut raw)
            .map_err(|_| invalid())?;
        if raw.len() != 48350 {
            return Err(invalid());
        }
        let mut result: Vec<Range> = Vec::new();
        let mut count = 0u64;
        for r in raw.chunks_exact(10) {
            let first = u32::from_le_bytes(r[..4].try_into().map_err(|_| invalid())?);
            let last = u32::from_le_bytes(r[4..8].try_into().map_err(|_| invalid())?);
            if first == 0
                || last < first
                || !matches!(r[8],11..=16|18..=23)
                || !(1..=100).contains(&r[9])
                || result.last().is_some_and(|old| old.1 >= first)
            {
                return Err(invalid());
            }
            count += u64::from(last - first + 1);
            result.push((first, last, r[8], r[9]));
        }
        if count != 56377 {
            return Err(invalid());
        }
        Ok(result)
    })
    .as_ref()
    .map_err(|e| *e)
}
fn target(item: u32, level: u8) -> Result<Option<u8>, StoreError> {
    let item = crate::starter86::client_template(i64::from(item)) as u32;
    let ranges = targets()?;
    Ok(ranges
        .partition_point(|r| r.0 <= item)
        .checked_sub(1)
        .and_then(|i| ranges.get(i))
        .filter(|r| item <= r.1 && level >= r.3)
        .map(|r| r.2))
}
#[cfg(test)]
pub(crate) fn metadata() -> Result<(Value, usize, String), StoreError> {
    use sha2::{Digest, Sha256};
    let data = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/reinforce-fixed.json"
    ))
    .map_err(|_| invalid())?;
    let mut hash = Sha256::new();
    let mut count = 0;
    for &(first, last, slot, minimum) in targets()? {
        for item in first..=last {
            hash.update(item.to_le_bytes());
            hash.update([slot, minimum]);
            count += 1
        }
    }
    Ok((data, count, format!("{:X}", hash.finalize())))
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn bag_slot(state: &Value, slot: i32, gear: bool) -> bool {
    let extra = crate::tutorial_flags::expansion(state);
    if gear {
        (9..=40 + extra).contains(&slot)
    } else {
        (3..=8).contains(&slot) || (65..=96 + extra).contains(&slot)
    }
}
fn row_at(
    row: &CharacterRecord,
    slot: i32,
    now: i64,
) -> Result<Option<(i32, i64, i64)>, StoreError> {
    let rows = crate::tutorial_flags::inventory(&row.state()?, now);
    let mut matches = rows.into_iter().filter(|v| v.0 == slot);
    let result = matches.next();
    if matches.next().is_some() {
        return Ok(None);
    }
    Ok(result)
}
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
struct Ticket {
    method: u8,
    rank: i32,
    chance: i64,
}
fn ticket(item: i64, independent: bool) -> Result<Option<Ticket>, StoreError> {
    if let Some(&rank) = catalog()?.tickets.get(&item) {
        return Ok(Some(Ticket {
            method: 0,
            rank,
            chance: 100,
        }));
    }
    if !independent {
        return Ok(None);
    }
    // C# ReinforcementTickets.Active / EquipmentCraftCatalog.Tickets,
    // cross-checked against the I client's permanent fixed -1 STK rows.
    // No dated, event-only, portable or monthly-machine entries.
    let odds = [5, 10, 30, 50, 90];
    let (method, rank, chance) = match item {
        8233..=8237 => (1, [3, 5, 7, 10, 12][(item - 8233) as usize], 100),
        8324 => (1, 13, 100),
        8308 => (1, 12, 1),
        2682591 => (0, 12, 1),
        8309..=8323 | 2682592..=2682606 => {
            let (method, base) = if item <= 8323 {
                (1, 8309)
            } else {
                (0, 2682592)
            };
            let index = (item - base) as usize;
            (method, [7, 10, 12][index % 3], odds[index / 3])
        }
        2683817 => (0, 11, 10),
        2749953..=2749957 => (0, 12, odds[(item - 2749953) as usize]),
        _ => return Ok(None),
    };
    Ok(Some(Ticket {
        method,
        rank,
        chance,
    }))
}
/// A selection-window open only echoes the actual existing known voucher;
/// it never spends the voucher or writes character state.
pub(crate) fn open(
    selected: Option<&CharacterRecord>,
    body: &[u8],
    current: bool,
    phase: &str,
    now: i64,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    if body.len() < 15 || body[2] != 0 {
        return Ok(None);
    }
    let slot = u16::from_le_bytes(body[..2].try_into().map_err(|_| invalid())?);
    let code = u32::from_le_bytes(body[7..11].try_into().map_err(|_| invalid())?);
    let actual = match selected {
        Some(row) => row_at(row, i32::from(slot), now)?,
        None => None,
    };
    let profile = crate::campaign86::single_awakening();
    let held = ticket(actual.map_or(0, |v| v.1), profile)?;
    if held.is_none() && ticket(i64::from(code), profile)?.is_none() {
        return Ok(None);
    }
    let deny = || {
        Some(vec![packet(
            1,
            44,
            crate::pet_rename::item_use_rejection(body),
        )])
    };
    let Some(row) = selected.filter(|_| current && phase == "Town") else {
        return Ok(deny());
    };
    let Some((_, item, count)) = actual.filter(|v| held.is_some() && v.2 > 0) else {
        return Ok(deny());
    };
    let state = row.state()?;
    if code != 0 && i64::from(code) != item
        || !bag_slot(&state, i32::from(slot), false)
        || crate::tutorial_flags::locked(&state, i32::from(slot))
    {
        return Ok(deny());
    }
    let mut ack = vec![1];
    ack.extend(slot.to_le_bytes());
    ack.push(0);
    ack.extend(&body[3..7]);
    ack.extend((item as u32).to_le_bytes());
    Ok(Some(vec![
        packet(1, 44, ack),
        packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, i32::from(slot), item, count, 0)?,
        ),
    ]))
}
/// Only route a held voucher of the correct method. Never treat a paid
/// attempt or a portable machine as a voucher.
pub(crate) fn handles(
    selected: Option<&CharacterRecord>,
    body: &[u8],
    now: i64,
) -> Result<bool, StoreError> {
    if body.len() < 10 || body[0] > 1 {
        return Ok(false);
    }
    let material = i16::from_le_bytes(body[8..10].try_into().map_err(|_| invalid())?);
    let Some(row) = selected.filter(|_| material >= 3) else {
        return Ok(false);
    };
    let Some((_, item, _)) = row_at(row, i32::from(material), now)? else {
        return Ok(false);
    };
    Ok(ticket(item, crate::campaign86::single_awakening())?.is_some_and(|v| v.method == body[0]))
}
#[derive(Clone, Copy)]
struct Request {
    method: u8,
    list: u8,
    slot: u16,
    item: u32,
    material: u16,
}
fn parse(body: &[u8]) -> Option<Request> {
    if body.len() < 20 || body[0] > 1 || !matches!(body[1], 0 | 3) {
        return None;
    }
    let material = i16::from_le_bytes(body[8..10].try_into().ok()?);
    let protection = i16::from_le_bytes(body[10..12].try_into().ok()?);
    let text = u32::from_le_bytes(body[12..16].try_into().ok()?);
    if material < 3 || protection != -1 || text > 128 || body.len() != 20 + text as usize {
        return None;
    }
    Some(Request {
        method: body[0],
        list: body[1],
        slot: u16::from_le_bytes(body[2..4].try_into().ok()?),
        item: crate::starter86::canonical_template(u32::from_le_bytes(body[4..8].try_into().ok()?) as i64)
            as u32,
        material: material as u16,
    })
}
struct Plan {
    row: CharacterRecord,
    previous: u8,
    failed: bool,
    upgrade: u8,
    remaining: u32,
    worn: Option<(u8, u8)>,
}
fn plan(
    row: &CharacterRecord,
    r: Request,
    now: i64,
    independent: bool,
    random: &mut impl LootRandom,
) -> Result<Option<Plan>, StoreError> {
    let Some(part) = target(r.item, row.level)? else {
        return Ok(None);
    };
    let mut state = row.state()?;
    let prior = state.clone();
    let old_bag = crate::tutorial_flags::inventory(&state, now);
    let mut bag = old_bag.clone();
    if bag.iter().map(|v| v.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Ok(None);
    }
    let source = i32::from(r.material);
    if !bag_slot(&state, source, false) || crate::tutorial_flags::locked(&state, source) {
        return Ok(None);
    }
    let Some(at) = bag
        .iter()
        .position(|v| v.0 == source && v.2 > 0 && v.2 <= i64::from(i32::MAX))
    else {
        return Ok(None);
    };
    let Some(rule) = ticket(bag[at].1, independent)?.filter(|rule| rule.method == r.method) else {
        return Ok(None);
    };
    if r.method == 1 && !crate::amplify::eligible(i64::from(r.item), row.level)? {
        return Ok(None);
    }
    let (key, worn) = if r.list == 3 {
        let Ok(actor) = u8::try_from(r.slot) else {
            return Ok(None);
        };
        if !matches!(actor, 12..=23 | 25) || crate::worn_inventory::internal_slot(actor) != part {
            return Ok(None);
        }
        let mut items = state
            .get("equipment")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|v| v.get(0).and_then(Value::as_u64) == Some(u64::from(part)));
        if items.next().and_then(|v| v.get(1)).and_then(Value::as_u64) != Some(u64::from(r.item))
            || items.next().is_some()
        {
            return Ok(None);
        }
        (65536 + i32::from(part), Some((actor, part)))
    } else {
        let slot = i32::from(r.slot);
        if slot == source
            || !bag_slot(&state, slot, true)
            || !bag
                .iter()
                .any(|v| v.0 == slot && v.1 == i64::from(r.item) && v.2 == 1)
        {
            return Ok(None);
        }
        (slot, None)
    };
    if crate::tutorial_flags::locked(&state, key) {
        return Ok(None);
    }
    let craft = NativeCraftView::read(&state)?;
    let previous = craft
        .states
        .get(&key)
        .cloned()
        .unwrap_or_else(|| CraftState {
            item: i64::from(r.item),
            ..Default::default()
        });
    if previous.item != i64::from(r.item)
        || (r.method == 0 && previous.r#type != 0)
        || (r.method == 1 && !(1..=4).contains(&previous.r#type))
        || previous.upgrade < 0
        || previous.upgrade >= rule.rank
        || previous.growth_until != 0
    {
        return Ok(None);
    }
    let remaining = bag[at].2 - 1;
    if remaining > 0 {
        bag[at].2 = remaining
    } else {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &prior, source, false, now) {
            return Ok(None);
        }
    }
    let failed = rule.chance < 100 && random.draw(DrawKind::NextMax, 0, 100)? >= rule.chance;
    let upgrade = if failed { previous.upgrade } else { rule.rank };
    let next_craft = CraftState {
        upgrade,
        reinforce11: if !failed && r.method == 0 && upgrade >= 11 {
            0
        } else {
            previous.reinforce11
        },
        reinforce12: if !failed && r.method == 0 && upgrade >= 12 {
            0
        } else {
            previous.reinforce12
        },
        ..previous.clone()
    };
    if !failed {
        if state.get("equipment_craft").is_none_or(Value::is_null) {
            state["equipment_craft"] = json!({});
        }
        let Some(records) = state
            .get_mut("equipment_craft")
            .and_then(Value::as_object_mut)
        else {
            return Ok(None);
        };
        let key_string = key.to_string();
        if let Some(value) = records.get_mut(&key_string).filter(|v| v.is_object()) {
            value["Type"] = json!(next_craft.r#type);
            value["Upgrade"] = json!(next_craft.upgrade);
            for (name, n) in [
                ("Forge", i32::from(next_craft.forge)),
                ("Value", next_craft.value),
                ("Reinforce11", next_craft.reinforce11),
                ("Reinforce12", next_craft.reinforce12),
            ] {
                if n != 0 || value.get(name).is_some() {
                    value[name] = json!(n);
                }
            }
        } else {
            records.insert(
                key_string,
                serde_json::to_value(&next_craft).map_err(|_| invalid())?,
            );
        }
    }
    let Some(next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)?
    else {
        return Ok(None);
    };
    let checked = next.state()?;
    if (!failed && NativeCraftView::read(&checked)?.states.get(&key) != Some(&next_craft))
        || (failed && checked.get("equipment_craft") != prior.get("equipment_craft"))
        || checked.get("equipment") != prior.get("equipment")
        || crate::ordinary3_pickup::wallet(&checked, "gold")
            != crate::ordinary3_pickup::wallet(&prior, "gold")
    {
        return Ok(None);
    }
    Ok(Some(Plan {
        row: next,
        previous: previous.upgrade as u8,
        failed,
        upgrade: upgrade as u8,
        remaining: remaining as u32,
        worn,
    }))
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) phase: &'a str,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
    pub(crate) guild: (u32, u32),
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
    pub(crate) worn: bool,
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    c: Context<'_>,
) -> Result<Outcome, StoreError> {
    let reject = || Outcome {
        prepared: None,
        packets: vec![packet(1, 80, vec![0, 19, 0])],
        worn: false,
    };
    let Some(r) = parse(body) else {
        return Ok(reject());
    };
    let Some(selected) = selected.filter(|_| c.current && c.phase == "Town") else {
        return Ok(reject());
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|v| v.id == selected.id) else {
        return Ok(reject());
    };
    let row = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &row)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != c.fixed_revision
    {
        return Ok(reject());
    }
    let plan = match plan(
        &row,
        r,
        c.now,
        crate::campaign86::single_awakening(),
        &mut TrustedLootRandom,
    ) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(reject()),
        Err(e) => return Err(e),
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.row).and_then(
        |next| crate::selection_switch::commit_projection(&snapshot, physical, &next, c.now),
    )?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(reject());
        }
        Err(e) => return Err(e),
    };
    let mut ack = vec![1, r.method];
    ack.extend(r.material.to_le_bytes());
    ack.extend(plan.remaining.to_le_bytes());
    ack.extend(u16::MAX.to_le_bytes());
    ack.extend([
        0,
        plan.previous,
        u8::from(plan.failed),
        plan.upgrade,
        r.list,
    ]);
    ack.extend(r.slot.to_le_bytes());
    ack.extend(u16::MAX.to_le_bytes());
    ack.extend(u16::MAX.to_le_bytes());
    ack.extend(0u32.to_le_bytes());
    ack.extend([0, 0]);
    publish(saved, row.state()?, c, ack, plan.worn, r.item, None)
}

fn publish(
    saved: PreparedSessionCommand,
    before: Value,
    c: Context<'_>,
    ack: Vec<u8>,
    worn: Option<(u8, u8)>,
    item: u32,
    refresh: Option<i32>,
) -> Result<Outcome, StoreError> {
    let mut packets = vec![packet(1, 80, ack)];
    let runtime = crate::inventory::runtime_row(&saved.snapshot, &saved.character, c.now)?;
    let after = runtime.state()?;
    let old = crate::tutorial_flags::inventory(&before, c.now);
    let new = crate::tutorial_flags::inventory(&after, c.now);
    let old_craft = NativeCraftView::read(&before)?;
    let new_craft = NativeCraftView::read(&after)?;
    for slot in old.iter().chain(&new).map(|v| v.0).collect::<BTreeSet<_>>() {
        let a = old.iter().find(|v| v.0 == slot);
        let b = new.iter().find(|v| v.0 == slot);
        if refresh != Some(slot) && a == b && !new_craft.changed_from(&old_craft, slot) {
            continue;
        }
        let (item, count) = b.map_or((i64::from(u32::MAX), 0), |v| (v.1, v.2));
        let maximum =
            crate::repair_catalog::max_durability(u32::try_from(item).map_err(|_| invalid())?)?;
        packets.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&after, slot, item, count, maximum)?,
        ));
    }
    if let Some((actor, part)) = worn {
        packets.push(packet(
            0,
            14,
            crate::worn_inventory::worn_update(&after, actor, part, item)?,
        ));
        if item == 0
            && crate::campaign86::single_awakening()
            && crate::ordinary_gear_wear::epic_sets(&before, c.now)?
                != crate::ordinary_gear_wear::epic_sets(&after, c.now)?
        {
            packets.push(packet(
                0,
                13,
                crate::worn_inventory::ordinary_worn13(&saved.character, c.now)?,
            ));
        }
        let profile =
            crate::adventure::NativeAdventureProfile::from_snapshot(&saved.snapshot, c.now)?;
        let premium = crate::premium_state::PremiumView::read(
            &saved.snapshot.globals,
            &saved.character.account_id,
        )?;
        let facts = crate::entry_actor::ActorContext {
            region: 99,
            channel: 14,
            adventure_name: &profile.name,
            adventure_level: profile.level,
            has_room: true,
            black_diamond: false,
            skill_contract: premium.skill_contract(c.now),
            speech_standing: crate::social_state::standing(
                &saved.snapshot.globals,
                &saved.character.account_id,
                i32::from(saved.character.id),
            )?,
            guild_id: c.guild.0,
            guild_group: c.guild.1,
        };
        packets.push(packet(
            0,
            2,
            crate::entry_actor::detailed_actor(&saved.character, &facts, true, c.now)?,
        ));
    }
    let gold = crate::ordinary3_pickup::wallet(&after, "gold");
    packets.push(packet(
        0,
        14,
        dof100_wire::GoldWallet14::new(gold as u32)
            .map_err(|_| invalid())?
            .encode()
            .to_vec(),
    ));
    Ok(Outcome {
        prepared: Some(saved),
        packets,
        worn: worn.is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unsupported_ticket_and_target_rules_are_not_enabled() {
        let c = catalog().unwrap();
        assert_eq!(c.tickets.len(), 21);
        assert_eq!(c.tickets.get(&7273), Some(&7));
        assert_eq!(c.tickets.get(&7275), Some(&12));
        for item in [2682591, 490710148, 999999] {
            assert!(!c.tickets.contains_key(&item));
        }
        assert_eq!(target(101030784, 100).unwrap(), None);
        assert_eq!(target(101000021, 30).unwrap(), None);
        assert!(target(101000021, 100).unwrap().is_some());
    }

    struct Draw(i64);
    impl LootRandom for Draw {
        fn draw(&mut self, _: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!((min, max), (0, 100));
            assert!((min..max).contains(&self.0));
            Ok(self.0)
        }
    }
    #[test]
    fn independent_tickets_spend_one_on_either_outcome_and_keep_weapon_craft() {
        let now = 1790000000;
        for (item, method, attr) in [(8317, 1, 2), (2682600, 0, 0)] {
            let mut row = CharacterRecord {
                id: 1,
                account_id: "trial".into(),
                slot: 0,
                name: "fixture".into(),
                level: 86,
                job: 0,
                state_json: String::new(),
                favorite_slot: 0,
                other: Default::default(),
            };
            let state = json!({"inventory":[[9,27769,1],[65,item,2]],"gold":4200,"equipment_craft":{"9":{"Item":27769,"Type":attr,"Upgrade":7,"Forge":5,"Quality":89,"Reinforce11":2,"Reinforce12":3}}});
            row.state_json = state.to_string();
            let request = Request {
                method,
                list: 0,
                slot: 9,
                item: 27769,
                material: 65,
            };
            assert!(
                plan(&row, request, now, false, &mut Draw(-1))
                    .unwrap()
                    .is_none()
            );
            assert!(
                plan(
                    &row,
                    Request {
                        method: 1 - method,
                        ..request
                    },
                    now,
                    true,
                    &mut Draw(-1)
                )
                .unwrap()
                .is_none()
            );
            let mut body = vec![0; 15];
            body[..2].copy_from_slice(&65u16.to_le_bytes());
            body[7..11].copy_from_slice(&(item as u32).to_le_bytes());
            let opened = open(Some(&row), &body, true, "Town", now).unwrap();
            if crate::campaign86::single_awakening() {
                let opened = opened.unwrap();
                assert_eq!(opened.len(), 2);
                assert_eq!(opened[0].body[0], 1);
            } else {
                assert!(opened.is_none())
            }
            for (draw, expected) in [(29, 12), (30, 7)] {
                let next = plan(&row, request, now, true, &mut Draw(draw))
                    .unwrap()
                    .unwrap();
                assert_eq!(next.remaining, 1);
                assert_eq!(next.upgrade, expected);
                let actual = next.row.state().unwrap();
                assert_eq!(actual["gold"], 4200);
                assert_eq!(actual["inventory"], json!([[9, 27769, 1], [65, item, 1]]));
                let c = &actual["equipment_craft"]["9"];
                assert_eq!(c["Type"], attr);
                assert_eq!(c["Forge"], 5);
                assert_eq!(c["Quality"], 89);
                if next.failed {
                    assert_eq!(c, &state["equipment_craft"]["9"]);
                } else {
                    assert_eq!(c["Reinforce11"], if method == 0 { 0 } else { 2 });
                    assert!(
                        plan(&next.row, request, now, true, &mut Draw(-1))
                            .unwrap()
                            .is_none()
                    );
                }
            }
            let mut bad = state.clone();
            bad["equipment_craft"]["9"]["Type"] = json!(if attr == 0 { 1 } else { 0 });
            row.state_json = bad.to_string();
            assert!(
                plan(&row, request, now, true, &mut Draw(-1))
                    .unwrap()
                    .is_none()
            );
        }
    }
    #[test]
    fn dated_and_monthly_tickets_are_outside_independent_vouchers() {
        for code in [8440, 490710148, 490710151, 490711046, 490025677] {
            assert_eq!(ticket(code, true).unwrap(), None);
        }
        assert_eq!(
            ticket(8236, true).unwrap(),
            Some(Ticket {
                method: 1,
                rank: 10,
                chance: 100
            })
        );
    }
}
