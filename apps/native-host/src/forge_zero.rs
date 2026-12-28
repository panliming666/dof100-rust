//! Original first ordinary NPC forge step (guaranteed success) only.
//! Existing legal role gear and its actual ordinary energy are conserved.
use crate::{
    craft::{CraftState, NativeCraftView},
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
}
fn parse(body: &[u8]) -> Option<Request> {
    if !(14..=142).contains(&body.len())
        || !matches!(body[0], 0 | 3)
        || body.last() != Some(&0)
        || u32::from_le_bytes(body[9..13].try_into().ok()?) as usize != body.len() - 14
    {
        return None;
    }
    Some(Request {
        list: body[0],
        slot: u16::from_le_bytes(body[1..3].try_into().ok()?),
        item: u32::from_le_bytes(body[3..7].try_into().ok()?),
        source: u16::from_le_bytes(body[7..9].try_into().ok()?),
    })
}
struct Plan {
    row: CharacterRecord,
    remaining: u32,
    worn: bool,
}
fn plan(row: &CharacterRecord, r: Request, now: i64) -> Result<Option<Plan>, StoreError> {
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
    if !(121..=152 + extra).contains(&source) || crate::tutorial_flags::locked(&state, source) {
        return Ok(None);
    }
    let Some(at) = bag
        .iter()
        .position(|v| v.0 == source && v.1 == 3326 && v.2 >= cost && v.2 <= i64::from(i32::MAX))
    else {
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
        || old.forge != 0
        || old.growth_until != 0
        || !(0..=4).contains(&old.r#type)
        || old.privilege_lease != 0
        || old.fusion.is_some()
    {
        return Ok(None);
    }
    let remaining = bag[at].2 - cost;
    if remaining == 0 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &prior, source, false, now) {
            return Ok(None);
        }
    } else {
        bag[at].2 = remaining
    }
    let next_craft = CraftState { forge: 1, ..old };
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
        value["Forge"] = json!(1);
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
    if NativeCraftView::read(&checked)?.states.get(&key) != Some(&next_craft)
        || checked.get("equipment") != prior.get("equipment")
        || crate::ordinary3_pickup::wallet(&checked, "gold")
            != crate::ordinary3_pickup::wallet(&prior, "gold")
    {
        return Ok(None);
    }
    Ok(Some(Plan {
        row: next,
        remaining: remaining as u32,
        worn,
    }))
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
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
    if !allowed_role(selected, c.position)? {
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
        || !allowed_role(&row, c.position)?
    {
        return Ok(deny());
    }
    let plan = match plan(&row, r, c.now) {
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
    let mut ack = vec![1];
    ack.extend(r.source.to_le_bytes());
    ack.extend(plan.remaining.to_le_bytes());
    ack.extend([0, 0, 1, r.list]);
    ack.extend(r.slot.to_le_bytes());
    let mut packets = vec![packet(1, 430, ack)];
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
                    source: 121
                },
                1790000000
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
