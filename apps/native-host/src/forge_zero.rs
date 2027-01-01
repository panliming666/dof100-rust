//! NPC and portable forging. The independent 86 client supports all eight original steps.
//! Existing legal role gear and its actual ordinary energy are conserved.
use crate::{
    craft::{CraftState, NativeCraftView},
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
    town_movement::resume::{Position, TownResumeCatalog},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{collections::BTreeSet, io::Read, sync::OnceLock};

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
type Range = (u32, u32, u8, u8);
fn rules() -> Result<&'static Vec<Range>, StoreError> {
    static DATA: OnceLock<Result<Vec<Range>, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let encoded = include_str!("../resources/native-entry/forge-zero-targets.b64")
            .lines()
            .collect::<String>();
        let zipped = STANDARD.decode(encoded).map_err(|_| invalid())?;
        let mut raw = Vec::new();
        flate2::read::GzDecoder::new(zipped.as_slice())
            .take(168021)
            .read_to_end(&mut raw)
            .map_err(|_| invalid())?;
        if raw.len() != 168020 {
            return Err(invalid());
        }
        let mut ranges: Vec<Range> = Vec::new();
        let mut count = 0u64;
        for bytes in raw.chunks_exact(10) {
            let first = u32::from_le_bytes(bytes[..4].try_into().map_err(|_| invalid())?);
            let last = u32::from_le_bytes(bytes[4..8].try_into().map_err(|_| invalid())?);
            if first == 0
                || last < first
                || !(1..=100).contains(&bytes[8])
                || !(1..=100).contains(&bytes[9])
                || ranges.last().is_some_and(|old| old.1 >= first)
            {
                return Err(invalid());
            }
            count += u64::from(last - first + 1);
            ranges.push((first, last, bytes[8], bytes[9]));
        }
        if count != 22610 {
            return Err(invalid());
        }
        Ok(ranges)
    })
    .as_ref()
    .map_err(|e| *e)
}
fn cost(item: u32, level: u8) -> Result<Option<i64>, StoreError> {
    let data = rules()?;
    Ok(data
        .partition_point(|r| r.0 <= item)
        .checked_sub(1)
        .and_then(|i| data.get(i))
        .filter(|r| item <= r.1 && level >= r.2)
        .map(|r| i64::from(r.3)))
}
// I: etc/upgrade_separate.etc, [table] columns 3/4, rarity and grade.
// Use single precision throughout to match WeaponCraftCN.Cost.
const SUCCESS: [i64; 8] = [10000, 5000, 5000, 3000, 3000, 1500, 1500, 750];
const STEPS: [f32; 8] = [1.0, 1.11, 1.21, 1.32, 1.42, 1.53, 1.63, 1.74];
const RARITY: [f32; 16] = [
    0.4, 0.7, 1.0, 1.25, 1.4, 1.1, 1.3, 1.4, 0.4, 0.7, 1.0, 1.4, 1.4, 1.1, 1.4, 1.4,
];

#[derive(Clone, Copy)]
struct Weight {
    item: u32,
    units: u8,
    rarity: u8,
}
impl Weight {
    fn quote(self, step: usize) -> i64 {
        let factor = RARITY[usize::from(self.rarity)] * STEPS[step] + 1e-7;
        ((f32::from(self.units) * factor) as i64).max(1)
    }
}

fn weights() -> Result<&'static Vec<Weight>, StoreError> {
    use sha2::{Digest, Sha256};
    static WEIGHTS: OnceLock<Result<Vec<Weight>, StoreError>> = OnceLock::new();
    WEIGHTS
        .get_or_init(|| {
            let encoded = include_str!("../resources/native-entry/forge-step-weights.b64")
                .lines()
                .collect::<String>();
            let zipped = STANDARD.decode(encoded).map_err(|_| invalid())?;
            let mut raw = Vec::new();
            flate2::read::GzDecoder::new(zipped.as_slice())
                .take(45221)
                .read_to_end(&mut raw)
                .map_err(|_| invalid())?;
            if raw.len() != 45220
                || format!("{:x}", Sha256::digest(&raw))
                    != "bde81c48ea8317d7acd502ee442b3e336a5a13bad5cadb0523dd6fa444fcc7b2"
            {
                return Err(invalid());
            }
            let mut pairs = raw.chunks_exact(2);
            let mut result = Vec::with_capacity(22610);
            for &(first, last, _, base) in rules()? {
                for item in first..=last {
                    let pair = pairs.next().ok_or_else(invalid)?;
                    let w = Weight {
                        item,
                        units: pair[0],
                        rarity: pair[1],
                    };
                    if !(1..=51).contains(&w.units)
                        || usize::from(w.rarity) >= RARITY.len()
                        || w.quote(0) != i64::from(base)
                    {
                        return Err(invalid());
                    }
                    result.push(w);
                }
            }
            Ok(result)
        })
        .as_ref()
        .map_err(|e| *e)
}

// GuildCraftBonus(category 4). Active, non-production benefits 4001..4010
// belong to NPC 400001063. Take each owner's best, then add the two groups.
fn forge_bonus(globals: &Value, character: u16, now: i64) -> Result<i64, StoreError> {
    let book = &globals["Guilds"];
    let Some(guild) = book["People"]
        .get(character.to_string())
        .and_then(|m| m["Guild"].as_i64())
        .filter(|id| *id > 0)
    else {
        return Ok(0);
    };
    let group = &book["Groups"][guild.to_string()];
    if group["Id"].as_i64() != Some(guild) {
        return Ok(0);
    }
    let mut best = [0, 0];
    for b in group["Extension"]["Benefits"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let Some(id) = b["Id"].as_i64().filter(|id| (4001..=4010).contains(id)) else {
            continue;
        };
        if b["Craft"].as_bool() != Some(false) || b["Ends"].as_i64().is_none_or(|end| end <= now) {
            continue;
        }
        let owner = if id % 2 == 1 { 0 } else { i64::from(character) };
        if b["Character"].as_i64() != Some(owner) {
            continue;
        }
        let value = crate::guild::n(b, "Value")?;
        if value != (id - 3999) / 2 {
            return Err(invalid());
        }
        let slot = usize::from(owner != 0);
        best[slot] = best[slot].max(value);
    }
    Ok(best.iter().sum::<i64>() * 100)
}
#[cfg(test)]
pub(crate) fn metadata() -> Result<(usize, String), StoreError> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    let mut count = 0;
    for &(first, last, minimum, cost) in rules()? {
        for item in first..=last {
            hash.update(item.to_le_bytes());
            hash.update([minimum, cost]);
            count += 1;
        }
    }
    Ok((count, format!("{:X}", hash.finalize())))
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn allowed_role(row: &CharacterRecord, position: Position) -> Result<bool, StoreError> {
    Ok(row.level >= 75
        && position.town == 11
        && position.area == 1
        && (i64::from(position.x) - 1233).abs() <= 180
        && (i64::from(position.y) - 198).abs() <= 100
        && crate::quests::NativeQuestCatalog::pinned()?
            .effective_completed(row)?
            .contains(&3616)
        && TownResumeCatalog::pinned()?.allowed(row, position)?)
}
#[derive(Clone, Copy)]
struct Request {
    list: u8,
    slot: u16,
    item: u32,
    source: u16,
    portable: bool,
}
fn parse(body: &[u8]) -> Option<Request> {
    if !(14..=142).contains(&body.len())
        || !matches!(body[0], 0 | 3)
        || body[body.len() - 1] > 1
        || u32::from_le_bytes(body[9..13].try_into().ok()?) as usize != body.len() - 14
    {
        return None;
    }
    Some(Request {
        list: body[0],
        slot: u16::from_le_bytes(body[1..3].try_into().ok()?),
        item: u32::from_le_bytes(body[3..7].try_into().ok()?),
        source: u16::from_le_bytes(body[7..9].try_into().ok()?),
        portable: body[body.len() - 1] == 1,
    })
}
// WeaponCraftCN.Furnace and FestivalSupplies.EventOf. The independent
// profile has no May period provider, so its dated 143 furnace stays closed.
fn furnace(item: i64) -> Option<u16> {
    Some(match item {
        490021327 | 490710908 => 0,
        490022563 => 2557,
        490023513 => 4171,
        490025668 => 4182,
        490025777 => 2370,
        490026229 => 389,
        490026299 => 143,
        490710295 => 2520,
        _ => return None,
    })
}
fn available(item: i64, file: Option<&std::path::Path>) -> Result<bool, StoreError> {
    match furnace(item) {
        Some(0) => Ok(true),
        Some(143) | None => Ok(false),
        Some(event) => {
            Ok(crate::skin_slot_unlock::visible_configured_events(file)?.contains(&event))
        }
    }
}
fn usable(state: &Value, slot: i32) -> bool {
    ((3..=8).contains(&slot) || (65..=96 + crate::tutorial_flags::expansion(state)).contains(&slot))
        && !crate::tutorial_flags::locked(state, slot)
}
// C44 opens a target picker only. C430 and C80 re-read the physical
// inventory on confirmation and perform their own debit in the same save.
pub(crate) fn open_tool(
    row: Option<&CharacterRecord>,
    body: &[u8],
    town: bool,
    now: i64,
    file: Option<&std::path::Path>,
    classic_enabled: bool,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    if body.len() < 15 || body[2] != 0 {
        return Ok(None);
    }
    let Some(row) = row else { return Ok(None) };
    let slot = u16::from_le_bytes([body[0], body[1]]);
    let supplied = u32::from_le_bytes(body[7..11].try_into().map_err(|_| invalid())?);
    let state = row.state()?;
    let bag = crate::tutorial_flags::inventory(&state, now);
    let mut matches = bag.iter().filter(|r| r.0 == i32::from(slot));
    let (_, item, count) = matches.next().copied().unwrap_or_default();
    let known = |id| furnace(id).is_some() || crate::reinforce_fixed::paid::portable(id, true);
    if !known(item) && !known(i64::from(supplied)) {
        return Ok(None);
    }
    if !town
        || row.level == 0
        || matches.next().is_some()
        || count < 1
        || !usable(&state, i32::from(slot))
        || supplied != 0 && i64::from(supplied) != item
        || !(crate::reinforce_fixed::paid::portable(item, classic_enabled)
            || available(item, file)?)
    {
        return Ok(Some(vec![packet(1, 44, vec![0, 20, 0])]));
    }
    let mut ack = vec![1];
    ack.extend(&body[..7]);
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
struct Plan {
    row: CharacterRecord,
    remaining: u32,
    worn: bool,
    previous: u8,
    current: u8,
}
impl Plan {
    fn reply(&self, r: Request) -> EntryPacket {
        let mut ack = vec![1];
        ack.extend(r.source.to_le_bytes());
        ack.extend(self.remaining.to_le_bytes());
        ack.extend([
            self.previous,
            u8::from(self.previous == self.current),
            self.current,
            r.list,
        ]);
        ack.extend(r.slot.to_le_bytes());
        packet(1, 430, ack)
    }
}
fn plan(
    row: &CharacterRecord,
    r: Request,
    now: i64,
    independent: bool,
    globals: &Value,
    random: &mut impl LootRandom,
) -> Result<Option<Plan>, StoreError> {
    let Some(cost) = cost(r.item, row.level)? else {
        return Ok(None);
    };
    let mut state = row.state()?;
    let prior = state.clone();
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    if bag.iter().map(|v| v.0).collect::<BTreeSet<_>>().len() != bag.len() {
        return Ok(None);
    }
    let extra = crate::tutorial_flags::expansion(&state);
    let source = i32::from(r.source);
    if r.portable {
        if !independent || !usable(&state, source) {
            return Ok(None);
        }
    } else if !(121..=152 + extra).contains(&source)
        || crate::tutorial_flags::locked(&state, source)
    {
        return Ok(None);
    }
    let Some(at) = bag.iter().position(|v| {
        v.0 == source
            && (if r.portable {
                furnace(v.1).is_some()
            } else {
                v.1 == 3326
            })
            && v.2 > 0
            && v.2 <= i64::from(i32::MAX)
    }) else {
        return Ok(None);
    };
    let worn = r.list == 3;
    let key = if worn {
        if r.slot != 12 {
            return Ok(None);
        }
        let mut gear = state
            .get("equipment")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter(|v| v.get(0).and_then(Value::as_u64) == Some(11));
        if gear.next().and_then(|v| v.get(1)).and_then(Value::as_u64) != Some(u64::from(r.item))
            || gear.next().is_some()
        {
            return Ok(None);
        }
        65547
    } else {
        let slot = i32::from(r.slot);
        if !(9..=40 + extra).contains(&slot)
            || !bag
                .iter()
                .any(|v| v.0 == slot && v.1 == i64::from(r.item) && v.2 == 1)
        {
            return Ok(None);
        }
        slot
    };
    if crate::tutorial_flags::locked(&state, key) {
        return Ok(None);
    }
    let maximum = crate::repair_catalog::max_durability(r.item)?;
    if maximum > 0
        && crate::personal_cargo::durability_at(&state, key).is_some_and(|v| v < i32::from(maximum))
    {
        return Ok(None);
    }
    let view = NativeCraftView::read(&state)?;
    let old = view
        .states
        .get(&key)
        .cloned()
        .unwrap_or_else(|| CraftState {
            item: i64::from(r.item),
            ..Default::default()
        });
    if old.item != i64::from(r.item)
        || old.forge >= 8
        || (!independent && old.forge != 0)
        || old.growth_until != 0
        || !(0..=4).contains(&old.r#type)
        || old.privilege_lease != 0
        || old.fusion.is_some()
    {
        return Ok(None);
    }
    let previous = old.forge;
    let step = usize::from(previous);
    let cost = if r.portable {
        1
    } else if previous == 0 {
        cost
    } else {
        let table = weights()?;
        let idx = table
            .binary_search_by_key(&r.item, |w| w.item)
            .map_err(|_| invalid())?;
        table[idx].quote(step)
    };
    if bag[at].2 < cost {
        return Ok(None);
    }
    let current = if previous == 0
        || random.draw(DrawKind::NextMax, 0, 10000)?
            < SUCCESS[step] + forge_bonus(globals, row.id, now)?
    {
        previous + 1
    } else {
        previous
    };
    let remaining = bag[at].2 - cost;
    if remaining == 0 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &prior, source, false, now) {
            return Ok(None);
        }
    } else {
        bag[at].2 = remaining
    }
    let next_craft = CraftState {
        forge: current,
        ..old
    };
    if state.get("equipment_craft").is_none_or(Value::is_null) {
        state["equipment_craft"] = json!({})
    }
    let Some(records) = state
        .get_mut("equipment_craft")
        .and_then(Value::as_object_mut)
    else {
        return Ok(None);
    };
    let name = key.to_string();
    if let Some(value) = records.get_mut(&name).filter(|v| v.is_object()) {
        value["Type"] = json!(next_craft.r#type);
        value["Upgrade"] = json!(next_craft.upgrade);
        value["Forge"] = json!(current);
        for (field, n) in [
            ("Value", next_craft.value),
            ("Reinforce11", next_craft.reinforce11),
            ("Reinforce12", next_craft.reinforce12),
        ] {
            if n != 0 || value.get(field).is_some() {
                value[field] = json!(n)
            }
        }
    } else {
        records.insert(
            name,
            serde_json::to_value(&next_craft).map_err(|_| invalid())?,
        );
    }
    let Some(next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)?
    else {
        return Ok(None);
    };
    let checked = next.state()?;
    if crate::tutorial_flags::inventory(&checked, now)
        .iter()
        .find(|r| r.0 == source)
        .map_or(0, |r| r.2)
        != remaining
        || NativeCraftView::read(&checked)?.states.get(&key) != Some(&next_craft)
        || checked.get("equipment") != prior.get("equipment")
        || crate::ordinary3_pickup::wallet(&checked, "gold")
            != crate::ordinary3_pickup::wallet(&prior, "gold")
    {
        return Ok(None);
    }
    Ok(Some(Plan {
        row: next,
        remaining: remaining as u32,
        previous,
        current,
        worn,
    }))
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) activity_file: Option<&'a std::path::Path>,
    pub(crate) phase: &'a str,
    pub(crate) position: Position,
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
    let deny = || Outcome {
        prepared: None,
        packets: vec![packet(1, 430, vec![0, 20, 0])],
        worn: false,
    };
    let Some(r) = parse(body) else {
        return Ok(deny());
    };
    let Some(selected) = selected.filter(|_| c.current && c.phase == "Town") else {
        return Ok(deny());
    };
    if r.portable && !crate::campaign86::single_awakening()
        || !r.portable && !allowed_role(selected, c.position)?
    {
        return Ok(deny());
    }
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|v| v.id == selected.id) else {
        return Ok(deny());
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
        || (!r.portable && !allowed_role(&row, c.position)?)
    {
        return Ok(deny());
    }
    if r.portable {
        let bag = crate::tutorial_flags::inventory(&row.state()?, c.now);
        let Some(material) = bag.iter().find(|m| m.0 == i32::from(r.source)) else {
            return Ok(deny());
        };
        if !available(material.1, c.activity_file)? {
            return Ok(deny());
        }
    }
    let plan = match plan(
        &row,
        r,
        c.now,
        crate::campaign86::single_awakening(),
        &snapshot.globals,
        &mut TrustedLootRandom,
    ) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(deny()),
        Err(e) => return Err(e),
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.row).and_then(
        |next| crate::selection_switch::commit_projection(&snapshot, physical, &next, c.now),
    )?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(v) => v,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(deny());
        }
        Err(e) => return Err(e),
    };
    let mut packets = vec![plan.reply(r)];
    let before = row.state()?;
    let runtime = crate::inventory::runtime_row(&saved.snapshot, &saved.character, c.now)?;
    let after = runtime.state()?;
    let old = crate::tutorial_flags::inventory(&before, c.now);
    let new = crate::tutorial_flags::inventory(&after, c.now);
    let old_craft = NativeCraftView::read(&before)?;
    let new_craft = NativeCraftView::read(&after)?;
    for slot in old.iter().chain(&new).map(|v| v.0).collect::<BTreeSet<_>>() {
        let a = old.iter().find(|v| v.0 == slot);
        let b = new.iter().find(|v| v.0 == slot);
        if a == b && !new_craft.changed_from(&old_craft, slot) {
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
    if plan.worn {
        packets.push(packet(
            0,
            14,
            crate::worn_inventory::worn_update(&after, 12, 11, r.item)?,
        ));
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
    Ok(Outcome {
        prepared: Some(saved),
        packets,
        worn: plan.worn,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn later_probability_and_unverified_location_stay_closed() {
        assert_eq!(cost(101011020, 100).unwrap(), Some(51));
        assert_eq!(cost(101000021, 69).unwrap(), None);
        for id in [101030784, 100050952, 401000096, u32::MAX] {
            assert_eq!(cost(id, 100).unwrap(), None);
        }
        let mut row = CharacterRecord {
            id: 1,
            account_id: String::new(),
            slot: 0,
            name: "fixture".into(),
            level: 100,
            job: 0,
            state_json:
                json!({"completed_quests":[3616],"inventory":[[9,101011020,1],[121,3326,100]],
                "equipment_craft":{"9":{"Item":101011020,"Forge":1}}})
                .to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let place = Position {
            town: 11,
            area: 1,
            x: 1233,
            y: 250,
            dir: 5,
        };
        assert!(allowed_role(&row, place).unwrap());
        assert!(!allowed_role(&row, Position { x: 320, ..place }).unwrap());
        assert!(!allowed_role(&row, Position { area: 0, ..place }).unwrap());
        let initial = row.clone();
        assert!(
            plan(
                &row,
                Request {
                    list: 0,
                    slot: 9,
                    item: 101011020,
                    source: 121,
                    portable: false,
                },
                1790000000,
                false,
                &Value::Null,
                &mut TrustedLootRandom,
            )
            .unwrap()
            .is_none()
        );
        assert_eq!(row, initial);
        row.level = 74;
        assert!(!allowed_role(&row, place).unwrap());
        row.level = 100;
        row.state_json = json!({"completed_quests":[]}).to_string();
        assert!(!allowed_role(&row, place).unwrap());
    }
}

#[cfg(test)]
mod source_quote_tests {
    use super::*;

    #[test]
    fn original_all_ordinary_first_forge_level_quotes() {
        // Original fixed C# observes only the nonportable first-step quote
        // on detached templates. No equipment, role or rights are created.
        fn mix(digest: &mut u64, value: u32) {
            for byte in value.to_le_bytes() {
                *digest = (*digest ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
            }
        }
        let mut digest = 14_695_981_039_346_656_037u64;
        let mut templates = 0;
        let mut cases = 0;
        let mut quoted = 0;
        let mut rejected = 0;
        for &(first, last, minimum, amount) in rules().unwrap() {
            for item in first..=last {
                templates += 1;
                for level in 1..=100u8 {
                    let actual = cost(item, level).unwrap();
                    assert_eq!(actual, (level >= minimum).then_some(i64::from(amount)));
                    if actual.is_some() {
                        quoted += 1;
                    } else {
                        rejected += 1;
                    }
                    // None is no offer, never an authorized free forge.
                    let quote = u32::try_from(actual.unwrap_or(0)).unwrap();
                    mix(&mut digest, item);
                    mix(&mut digest, u32::from(level));
                    mix(&mut digest, quote);
                    cases += 1;
                }
            }
        }
        assert_eq!(templates, 22_610);
        assert_eq!(cases, 2_261_000);
        assert_eq!(quoted, 2_237_335);
        assert_eq!(rejected, 23_665);
        assert_eq!(format!("{digest:016x}"), "90afef007190279b");
        assert_eq!(cost(0, 1).unwrap(), None);
    }
}

#[cfg(test)]
mod staged_tests {
    use super::*;
    const NOW: i64 = 1_790_000_000;
    const WEAPON: u32 = 27769;
    struct Draw(i64);
    impl LootRandom for Draw {
        fn draw(&mut self, _: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!((min, max), (0, 10_000));
            assert!((min..max).contains(&self.0));
            Ok(self.0)
        }
    }
    fn fixture(worn: bool, step: u8, energy: i64) -> (CharacterRecord, Request) {
        let mut state = json!({"completed_quests":[3616],"inventory":[[121,3326,energy]],"equipment":[],"gold":123456,"equipment_craft":{}});
        let key = if worn {
            state["equipment"] = json!([[11, WEAPON]]);
            "65547"
        } else {
            state["inventory"] = json!([[9, WEAPON, 1], [121, 3326, energy]]);
            "9"
        };
        state["equipment_craft"][key] = json!({"Item":WEAPON,"Forge":step,"Type":1,"Value":130,"Upgrade":12,"Quality":89,"Tag":"preserve"});
        let row = CharacterRecord {
            id: 1,
            account_id: "trial".into(),
            slot: 0,
            name: "fixture".into(),
            level: 86,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let req = Request {
            list: if worn { 3 } else { 0 },
            slot: if worn { 12 } else { 9 },
            item: WEAPON,
            source: 121,
            portable: false,
        };
        (row, req)
    }
    #[test]
    fn portable_opens_without_spending_then_uses_one_furnace_only() {
        for worn in [true, false] {
            let (mut row, mut req) = fixture(worn, 3, 250);
            req.source = 65;
            let mut state = row.state().unwrap();
            state["completed_quests"] = json!([]);
            state["inventory"]
                .as_array_mut()
                .unwrap()
                .push(json!([65, 490021327, 2]));
            row.state_json = state.to_string();
            let mut body = vec![req.list];
            body.extend(req.slot.to_le_bytes());
            body.extend(req.item.to_le_bytes());
            body.extend(req.source.to_le_bytes());
            body.extend([0; 4]);
            body.push(1);
            let r = parse(&body).unwrap();
            assert!(r.portable);
            let mut click = [0; 15];
            click[0] = 65;
            click[7..11].copy_from_slice(&490021327u32.to_le_bytes());
            let ack = open_tool(Some(&row), &click, true, NOW, None, false)
                .unwrap()
                .unwrap();
            assert_eq!(ack[0].body[0], 1);
            assert_eq!(ack[1].opcode, 14);
            assert_eq!(row.state().unwrap(), state);
            assert_eq!(
                open_tool(Some(&row), &click, false, NOW, None, false)
                    .unwrap()
                    .unwrap()[0]
                    .body,
                [0, 20, 0]
            );
            assert!(
                plan(&row, r, NOW, false, &Value::Null, &mut Draw(0))
                    .unwrap()
                    .is_none()
            );
            for (roll, expected) in [(2999, 4), (3000, 3)] {
                let p = plan(&row, r, NOW, true, &Value::Null, &mut Draw(roll))
                    .unwrap()
                    .unwrap();
                assert_eq!((p.remaining, p.current, p.worn), (1, expected, worn));
                let bag = crate::tutorial_flags::inventory(&p.row.state().unwrap(), NOW);
                assert!(bag.contains(&(65, 490021327, 1)) && bag.contains(&(121, 3326, 250)));
                let last = plan(&p.row, r, NOW, true, &Value::Null, &mut Draw(9999))
                    .unwrap()
                    .unwrap();
                assert_eq!(last.remaining, 0);
                assert!(
                    plan(&last.row, r, NOW, true, &Value::Null, &mut Draw(0))
                        .unwrap()
                        .is_none()
                );
            }
            body[13] = 2;
            assert!(parse(&body).is_none());
            body[13] = 0;
            assert!(
                plan(
                    &row,
                    parse(&body).unwrap(),
                    NOW,
                    true,
                    &Value::Null,
                    &mut Draw(0)
                )
                .unwrap()
                .is_none()
            );
            state["inventory_locks"] = json!({"65":true});
            row.state_json = state.to_string();
            assert!(
                plan(&row, r, NOW, true, &Value::Null, &mut Draw(0))
                    .unwrap()
                    .is_none()
            );
        }
        assert!(!available(490023513, None).unwrap());
        assert!(!available(490026299, None).unwrap());
        assert!(available(490710908, None).unwrap());
    }
    #[test]
    fn npc_quotes_follow_original_single_precision_at_all_eight_steps() {
        use sha2::{Digest, Sha256};
        let mut digest = Sha256::new();
        for weight in weights().unwrap() {
            for step in 0..8 {
                digest.update([u8::try_from(weight.quote(step)).unwrap()]);
            }
        }
        assert_eq!(
            format!("{:x}", digest.finalize()),
            "293e7ae718e16dbe376195076ff7839f901f7c09408438470b6fd7b9e9659c46"
        );
    }
    #[test]
    fn worn_and_bag_advance_to_eight_and_pay_on_failure_without_losing_other_craft() {
        for worn in [false, true] {
            let (mut row, r) = fixture(worn, 0, 1000);
            let key = if worn { "65547" } else { "9" };
            let mut energy = 1000;
            for (step, cost) in [60, 66, 72, 79, 85, 92, 98, 104].into_iter().enumerate() {
                let threshold = SUCCESS[step];
                if step > 0 {
                    let fail = plan(&row, r, NOW, true, &Value::Null, &mut Draw(threshold))
                        .unwrap()
                        .unwrap();
                    assert_eq!(fail.remaining, energy - cost);
                    assert_eq!(
                        &fail.reply(r).body[7..11],
                        &[step as u8, 1, step as u8, r.list]
                    );
                    assert_eq!(
                        fail.row.state().unwrap()["equipment_craft"],
                        row.state().unwrap()["equipment_craft"]
                    );
                }
                let next = plan(&row, r, NOW, true, &Value::Null, &mut Draw(threshold - 1))
                    .unwrap()
                    .unwrap();
                energy -= cost;
                assert_eq!(next.remaining, energy);
                assert_eq!(
                    &next.reply(r).body[7..11],
                    &[step as u8, 0, (step + 1) as u8, r.list]
                );
                row = next.row;
                let state = row.state().unwrap();
                let c = &state["equipment_craft"][key];
                assert_eq!(c["Forge"], step + 1);
                assert_eq!(c["Type"], 1);
                assert_eq!(c["Upgrade"], 12);
                assert_eq!(c["Value"], 130);
                assert_eq!(c["Quality"], 89);
                assert_eq!(c["Tag"], "preserve");
                assert_eq!(state["gold"], 123456);
            }
            assert!(
                plan(&row, r, NOW, true, &Value::Null, &mut Draw(-1))
                    .unwrap()
                    .is_none()
            );
        }
    }
    #[test]
    fn guild_bonus_only_counts_active_owned_maxima_and_exact_debit_clears_source() {
        let g = json!({"Guilds":{"People":{"1":{"Guild":7}},"Groups":{"7":{"Id":7,"Extension":{"Benefits":[
            {"Id":4001,"Value":1,"Character":0,"Craft":false,"Ends":NOW+1},
            {"Id":4003,"Value":2,"Character":0,"Craft":false,"Ends":NOW+1},
            {"Id":4006,"Value":3,"Character":1,"Craft":false,"Ends":NOW+1},
            {"Id":4010,"Value":5,"Character":1,"Craft":true,"Ends":NOW+1},
            {"Id":4008,"Value":4,"Character":2,"Craft":false,"Ends":NOW+1},
            {"Id":4009,"Value":5,"Character":0,"Craft":false,"Ends":NOW}
        ]}}}}});
        assert_eq!(forge_bonus(&g, 1, NOW).unwrap(), 500);
        assert_eq!(forge_bonus(&g, 1, NOW + 1).unwrap(), 0);
        let (row, r) = fixture(false, 7, 104);
        for (n, expected) in [(1249, 8), (1250, 7)] {
            let result = plan(&row, r, NOW, true, &g, &mut Draw(n)).unwrap().unwrap();
            assert_eq!(result.current, expected);
            assert_eq!(result.remaining, 0);
            assert_eq!(
                result.row.state().unwrap()["inventory"],
                json!([[9, WEAPON, 1]])
            );
        }
        let (short, r) = fixture(false, 7, 103);
        assert!(
            plan(&short, r, NOW, true, &g, &mut Draw(-1))
                .unwrap()
                .is_none()
        );
        for prop in [
            json!({"sort_lock":{"9":true}}),
            json!({"equipment_lock":{"121":true}}),
            json!({"durability":{"9":1}}),
        ] {
            let mut row = row.clone();
            let mut state = row.state().unwrap();
            state
                .as_object_mut()
                .unwrap()
                .extend(prop.as_object().unwrap().clone());
            row.state_json = state.to_string();
            assert!(
                plan(&row, r, NOW, true, &g, &mut Draw(-1))
                    .unwrap()
                    .is_none()
            );
        }
    }

    #[test]
    fn worn_tianyu_set_and_craft_survive_the_weapon_update_and_reselection() {
        // The client evaluates the original EQU and set definitions. Preserve all
        // five templates and slots in the full N13, plus the weapon delta N14.
        let (mut row, req) = fixture(true, 7, 104);
        let mut state = row.state().unwrap();
        let set = [
            (13, 100070158),
            (12, 100170142),
            (15, 100120151),
            (14, 100220137),
            (16, 100270134),
        ];
        for (part, id) in set {
            state["equipment"]
                .as_array_mut()
                .unwrap()
                .push(json!([part, id]));
        }
        row.state_json = state.to_string();
        let saved = plan(&row, req, NOW, true, &Value::Null, &mut Draw(0))
            .unwrap()
            .unwrap()
            .row;
        let (whole, delta) =
            crate::worn_inventory::ordinary_worn13_and_weapon14(&saved, NOW).unwrap();
        // N13 also carries non-equipment rows (pets and talismans).
        assert_eq!(whole[0], 3);
        assert_eq!(
            whole.len(),
            3 + 153 * usize::from(u16::from_le_bytes([whole[1], whole[2]]))
        );
        let mut records = whole[3..].chunks_exact(153);
        for (part, id) in set {
            assert!(
                records
                    .clone()
                    .any(
                        |r| i32::from(crate::worn_inventory::internal_slot(r[0])) == part
                            && u32::from_le_bytes(r[2..6].try_into().unwrap()) == id
                    )
            );
        }
        let weapon = records.find(|r| r[0] == 12).unwrap();
        assert_eq!(&delta[3..], weapon);
        assert_eq!(weapon[87], 8);
        assert_eq!(weapon[10], 12);
    }
}
