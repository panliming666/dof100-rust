//! R189: only the original deterministic four-piece permanent costume form.
//! The ordinary no-activity host may exchange one already-owned tool and four
//! eligible material copies for the one source-fixed product. No random,
//! bonus, eight-piece, optional Mod or battle-pass route is admitted here.
use crate::{
    avatar_inventory,
    skill_switch_projection::SkillSwitchCatalog,
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, io::Read, sync::OnceLock};

const TOOL: i64 = 490706390;
const DREAM: i64 = 490710163;
const SOURCE: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const HASH: &str = "56f914c8d6885b542332e7d34ef1692a0af9152e322227ec70fab66ce50145ad";

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Recipe {
    job: u8,
    part: u8,
    output: i64,
    abilities: Vec<i32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    material_ranges: Vec<[i64; 4]>,
    recipes: Vec<Recipe>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let encoded = include_str!("../resources/native-entry/absolute-avatar-four-native.b64")
            .lines()
            .collect::<String>();
        let zipped = STANDARD.decode(encoded).map_err(|_| invalid())?;
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(zipped.as_slice())
            .take(394279)
            .read_to_end(&mut bytes)
            .map_err(|_| invalid())?;
        if bytes.len() != 394278 || format!("{:x}", Sha256::digest(&bytes)) != HASH {
            return Err(invalid());
        }
        let data: Catalog = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if data.schema != 1
            || data.source_commit != SOURCE
            || data.material_ranges.len() != 14046
            || data.recipes.len() != 128
        {
            return Err(invalid());
        }
        let rules = SkillSwitchCatalog::pinned()?;
        let mut count = 0i64;
        let mut previous = 0;
        for &[lo, hi, jobs, part] in &data.material_ranges {
            if lo <= previous
                || lo > hi
                || hi >= i64::from(u32::MAX)
                || !(1..=65535).contains(&jobs)
                || !(0..=7).contains(&part)
            {
                return Err(invalid());
            }
            for item in lo..=hi {
                if rules.avatar_slot(item) != Some(part as u8) {
                    return Err(invalid());
                }
            }
            previous = hi;
            count += hi - lo + 1;
        }
        let mut seen = BTreeSet::new();
        let mut products = BTreeSet::new();
        for recipe in &data.recipes {
            if recipe.job >= 16
                || recipe.part >= 8
                || recipe.output <= 0
                || recipe.output >= i64::from(u32::MAX)
                || recipe.abilities.is_empty()
                || recipe
                    .abilities
                    .iter()
                    .any(|option| !(0..=65535).contains(option))
                || rules.avatar_slot(recipe.output) != Some(recipe.part)
                || !seen.insert((recipe.job, recipe.part))
                || !products.insert((recipe.job, recipe.output))
            {
                return Err(invalid());
            }
        }
        if count != 71726 {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|error| *error)
}
impl Catalog {
    fn material(
        &self,
        row: &CharacterRecord,
        avatar: &avatar_inventory::Avatar,
    ) -> Result<bool, StoreError> {
        let index = self
            .material_ranges
            .partition_point(|range| range[0] <= avatar.item);
        let Some(range) = index
            .checked_sub(1)
            .and_then(|index| self.material_ranges.get(index))
        else {
            return Ok(false);
        };
        Ok(avatar.item <= range[1]
            && row.job < 16
            && range[2] & (1i64 << row.job) != 0
            && SkillSwitchCatalog::pinned()?.avatar_allowed(
                row,
                avatar.item,
                range[3] as u8,
                avatar.ability,
            ))
    }
}
#[derive(Clone, Copy)]
struct Request {
    source: u16,
    output: i64,
    ability: i32,
    slots: [u16; 4],
    items: [i64; 4],
}
fn parse(body: &[u8]) -> Option<Request> {
    if body.len() != 144 || body[15] != 0 || u16::from_le_bytes(body[22..24].try_into().ok()?) != 4
    {
        return None;
    }
    let mut slots = [0; 4];
    let mut items = [0; 4];
    for i in 0..4 {
        let at = 24 + i * 6;
        slots[i] = u16::from_le_bytes(body[at..at + 2].try_into().ok()?);
        items[i] = i64::from(u32::from_le_bytes(body[at + 2..at + 6].try_into().ok()?));
    }
    Some(Request {
        source: u16::from_le_bytes(body[13..15].try_into().ok()?),
        output: i64::from(u32::from_le_bytes(body[16..20].try_into().ok()?)),
        ability: i32::from(u16::from_le_bytes(body[20..22].try_into().ok()?)),
        slots,
        items,
    })
}
fn allowed_bag(state: &Value, slot: i32) -> bool {
    ((3..=8).contains(&slot) || (65..=96 + crate::tutorial_flags::expansion(state)).contains(&slot))
        && !crate::tutorial_flags::locked(state, slot)
}
fn locked_avatar(state: &Value, slot: u16) -> bool {
    state
        .get("avatar_locks")
        .filter(|v| !v.is_null())
        .is_some_and(|value| {
            value
                .as_object()
                .is_none_or(|map| map.contains_key(&slot.to_string()))
        })
}
/// This first deterministic route deliberately excludes any nonempty or
/// malformed saved buff-switch registration. With no references there is no
/// unknown follow-up mutation as the four material copies leave the bag.
fn empty_switch(state: &Value) -> bool {
    state
        .get("skill_switch_cn")
        .filter(|v| !v.is_null())
        .is_none_or(|v| {
            v.as_object().is_some_and(|m| {
                m.get("Skill").and_then(Value::as_u64) == Some(0)
                    && m.get("Parts")
                        .and_then(Value::as_array)
                        .is_some_and(Vec::is_empty)
            })
        })
}
struct Plan {
    next: CharacterRecord,
    request: Request,
    remaining: i64,
}
fn plan(row: &CharacterRecord, request: Request, now: i64) -> Result<Option<Plan>, StoreError> {
    let mut state = row.state()?;
    let before = state.clone();
    let source = i32::from(request.source);
    if row.level == 0
        || row.job >= 16
        || !(1..i64::from(u32::MAX)).contains(&now)
        || !allowed_bag(&state, source)
        || !empty_switch(&state)
        || request.slots.iter().copied().collect::<BTreeSet<_>>().len() != 4
    {
        return Ok(None);
    }
    let data = catalog()?;
    let Some(recipe) = data
        .recipes
        .iter()
        .find(|recipe| recipe.job == row.job && recipe.output == request.output)
    else {
        return Ok(None);
    };
    if !recipe.abilities.contains(&request.ability)
        || !SkillSwitchCatalog::pinned()?.avatar_allowed(
            row,
            request.output,
            recipe.part,
            request.ability,
        )
    {
        return Ok(None);
    }
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    if bag.iter().filter(|item| item.0 == source).count() != 1 {
        return Ok(None);
    }
    let Some(at) = bag.iter().position(|item| {
        item.0 == source && item.1 == TOOL && (1..=i64::from(u32::MAX)).contains(&item.2)
    }) else {
        return Ok(None);
    };
    let avatars = avatar_inventory::read_bag(&state);
    let last = 119 + avatar_inventory::extra_slots(&state);
    let Some(cells) = state
        .get("avatar_inventory")
        .and_then(Value::as_array)
        .filter(|cells| cells.len() == avatars.len())
    else {
        return Ok(None);
    };
    if avatars
        .iter()
        .map(|a| a.slot)
        .collect::<BTreeSet<_>>()
        .len()
        != avatars.len()
    {
        return Ok(None);
    }
    let mut tints = state
        .get("avatar_dyes")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));
    let Some(tints_map) = tints.as_object_mut() else {
        return Ok(None);
    };
    for (slot, item) in request.slots.into_iter().zip(request.items) {
        let Some(avatar) = avatars.iter().find(|avatar| avatar.slot == i32::from(slot)) else {
            return Ok(None);
        };
        if slot > last
            || avatar.item != item
            || avatar.count != 1
            || avatar.period != 3
            || !(0..=i32::from(u16::MAX)).contains(&avatar.ability)
            || locked_avatar(&state, slot)
            || !data.material(row, avatar)?
        {
            return Ok(None);
        }
        let key = slot.to_string();
        if let Some(tint) = tints_map.get(&key) {
            if tint["Item"].as_i64() != Some(avatar.item)
                || tint["Period"].as_i64() != Some(i64::from(avatar.period))
                || tint["Started"].as_i64() != Some(avatar.started)
                || tint["Color"].as_u64().is_none_or(|color| color > 47)
            {
                return Ok(None);
            }
        }
        tints_map.shift_remove(&key);
    }
    // All selected rows are actual unique owned permanent instances. Preserve
    // every other raw costume cell; replace only the four proved positions.
    let mut costumes = cells.clone();
    costumes.retain(|cell| {
        cell.as_array()
            .and_then(|cells| cells.first())
            .and_then(Value::as_u64)
            .is_none_or(|slot| {
                !request
                    .slots
                    .iter()
                    .any(|selected| u64::from(*selected) == slot)
            })
    });
    if costumes.len() + 4 != avatars.len() {
        return Ok(None);
    }
    costumes.push(json!([
        request.slots[0],
        request.output,
        3,
        now,
        1,
        request.ability
    ]));
    costumes.sort_by_key(|cell| cell[0].as_u64());
    state["avatar_inventory"] = json!(costumes);
    if last > 119 {
        state["avatar_expansion_stage"] = json!((last - 119) / 8);
    }
    if tints_map.is_empty() {
        state
            .as_object_mut()
            .ok_or_else(invalid)?
            .shift_remove("avatar_dyes");
    } else {
        state["avatar_dyes"] = tints;
    }
    let remaining = bag[at].2 - 1;
    if remaining == 0 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &before, source, false, now) {
            return Ok(None);
        }
    } else {
        bag[at].2 = remaining;
    }
    let Some(next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)?
    else {
        return Ok(None);
    };
    let next_state = next.state()?;
    let next_avatars = avatar_inventory::read_bag(&next_state);
    if next_avatars.len() + 3 != avatars.len()
        || !next_avatars.iter().any(|a| {
            a.slot == i32::from(request.slots[0])
                && a.item == request.output
                && a.count == 1
                && a.period == 3
                && a.started == now
                && a.ability == request.ability
        })
    {
        return Ok(None);
    }
    for slot in request.slots {
        avatar_inventory::bag_delta(&next, slot, now)?;
    }
    Ok(Some(Plan {
        next,
        request,
        remaining,
    }))
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn failure() -> Outcome {
    Outcome {
        prepared: None,
        replies: vec![packet(1, 1113, vec![0, 17, 0])],
    }
}
pub(crate) struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub replies: Vec<EntryPacket>,
}
pub(crate) fn open_dialog(
    selected: Option<&CharacterRecord>,
    body: &[u8],
    allowed: bool,
    now: i64,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    let (list, at) = if body.len() == 10 {
        (0, 2)
    } else if body.len() >= 15 {
        (body[2], 3)
    } else {
        return Ok(None);
    };
    let slot = u16::from_le_bytes(body[..2].try_into().map_err(|_| invalid())?);
    let instance = u32::from_le_bytes(body[at..at + 4].try_into().map_err(|_| invalid())?);
    let code = i64::from(u32::from_le_bytes(
        body[at + 4..at + 8].try_into().map_err(|_| invalid())?,
    ));
    let deny = || Some(vec![packet(1, 44, vec![0, 20, 0])]);
    let Some(row) = selected else {
        return Ok(if matches!(code, TOOL | DREAM) {
            deny()
        } else {
            None
        });
    };
    let state = row.state()?;
    let bag = crate::tutorial_flags::inventory(&state, now);
    let source = i32::from(slot);
    let entry = bag.iter().find(|item| item.0 == source);
    if !matches!(code, TOOL | DREAM) && !entry.is_some_and(|item| matches!(item.1, TOOL | DREAM)) {
        return Ok(None);
    }
    let Some(entry) =
        entry.filter(|item| item.1 == TOOL && (1..=i64::from(u32::MAX)).contains(&item.2))
    else {
        return Ok(deny());
    };
    if !allowed
        || list != 0
        || row.level == 0
        || !allowed_bag(&state, source)
        || !empty_switch(&state)
        || bag.iter().filter(|item| item.0 == source).count() != 1
        || (code != 0 && code != TOOL)
        || (body.len() == 10 && code == 0)
    {
        return Ok(deny());
    }
    let mut ack = vec![1];
    ack.extend(slot.to_le_bytes());
    ack.push(0);
    ack.extend(instance.to_le_bytes());
    ack.extend((TOOL as u32).to_le_bytes());
    Ok(Some(vec![
        packet(1, 44, ack),
        packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, source, TOOL, entry.2, 0)?,
        ),
    ]))
}
fn success_ack(request: Request) -> Vec<u8> {
    let mut ack = vec![0; 55];
    ack[0] = 1;
    ack[5..7].copy_from_slice(&request.slots[0].to_le_bytes());
    ack[7..11].copy_from_slice(&(request.output as u32).to_le_bytes());
    ack[11..13].copy_from_slice(&(request.ability as u16).to_le_bytes());
    ack[15..].fill(u8::MAX);
    for (index, slot) in request.slots.into_iter().enumerate() {
        ack[15 + 2 * index..17 + 2 * index].copy_from_slice(&slot.to_le_bytes());
    }
    ack
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    current_ordinary_no_activity: bool,
    now: i64,
    fixed_revision: Option<i64>,
) -> Result<Outcome, StoreError> {
    let Some(selected) = selected.filter(|_| current_ordinary_no_activity) else {
        return Ok(failure());
    };
    let Some(request) = parse(body) else {
        return Ok(failure());
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|row| row.id == selected.id && row.account_id == selected.account_id)
    else {
        return Ok(failure());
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
        || crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
            != fixed_revision
    {
        return Ok(failure());
    }
    let Some(plan) = plan(&row, request, now)? else {
        return Ok(failure());
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.next).and_then(
        |next| crate::selection_switch::commit_projection(&snapshot, physical, &next, now),
    )?;
    // This route runs only where no activity file is configured. The source
    // battle-pass guard is closed, so the one ordinary save is the whole
    // transaction, with no independent fact, display or reward.
    let prepared = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => saved,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(failure());
        }
        Err(error) => return Err(error),
    };
    let state = prepared.character.state()?;
    let mut replies = vec![packet(1, 1113, success_ack(plan.request))];
    replies.push(packet(
        0,
        14,
        crate::ordinary3_pickup::item_update(
            &state,
            i32::from(request.source),
            if plan.remaining > 0 {
                TOOL
            } else {
                i64::from(u32::MAX)
            },
            plan.remaining,
            0,
        )?,
    ));
    for slot in request.slots {
        replies.push(packet(
            0,
            14,
            avatar_inventory::bag_delta(&prepared.character, slot, now)?,
        ));
    }
    Ok(Outcome {
        prepared: Some(prepared),
        replies,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_798_300_800;
    const RESULT: i64 = 401550101;
    fn fixture() -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "synthetic-owner".into(),
            slot: 0,
            name: "CraftA".into(),
            level: 50,
            job: 0,
            favorite_slot: 0,
            other: Default::default(),
            state_json: json!({
                "inventory":[[65,TOOL,2],[66,10312154,1]],
                "avatar_inventory":[
                    [1,39020,3,0,1,0],[2,39021,3,0,1,0],[3,39022,3,0,1,0],
                    [5,39024,3,0,1,4],[120,39023,3,0,1,0]
                ],
                "avatar_dyes":{
                    "3":{"Item":39022,"Period":3,"Started":0,"Color":3},
                    "5":{"Item":39024,"Period":3,"Started":0,"Color":4}
                },
                "test_marker":{"preserve":true},
            })
            .to_string(),
        }
    }
    fn form() -> Request {
        Request {
            source: 65,
            output: RESULT,
            ability: 2,
            slots: [3, 1, 120, 2],
            items: [39022, 39020, 39023, 39021],
        }
    }
    fn edit(row: &CharacterRecord, change: impl FnOnce(&mut Value)) -> CharacterRecord {
        let mut state = row.state().unwrap();
        change(&mut state);
        CharacterRecord {
            state_json: state.to_string(),
            ..row.clone()
        }
    }
    fn form_body(request: Request) -> [u8; 144] {
        let mut body = [0; 144];
        body[13..15].copy_from_slice(&request.source.to_le_bytes());
        body[16..20].copy_from_slice(&(request.output as u32).to_le_bytes());
        body[20..22].copy_from_slice(&(request.ability as u16).to_le_bytes());
        body[22..24].copy_from_slice(&4u16.to_le_bytes());
        for (index, (slot, item)) in request.slots.into_iter().zip(request.items).enumerate() {
            let at = 24 + index * 6;
            body[at..at + 2].copy_from_slice(&slot.to_le_bytes());
            body[at + 2..at + 6].copy_from_slice(&(item as u32).to_le_bytes());
        }
        body
    }
    #[test]
    fn exact_fixed_form_and_primary_native_recipe_catalog() {
        let table = catalog().unwrap();
        assert_eq!(table.recipes.len(), 128);
        assert_eq!(
            table
                .material_ranges
                .iter()
                .map(|r| r[1] - r[0] + 1)
                .sum::<i64>(),
            71726
        );
        let mut body = form_body(form());
        body[48..].fill(0xA5); // uninitialized trailing form bytes are not more materials.
        let parsed = parse(&body).unwrap();
        assert_eq!(parsed.slots, form().slots);
        assert_eq!(parsed.items, form().items);
        let ack = success_ack(parsed);
        assert_eq!(ack.len(), 55);
        assert_eq!(ack[0], 1);
        assert_eq!(ack[5..7], 3u16.to_le_bytes());
        assert_eq!(ack[7..11], (RESULT as u32).to_le_bytes());
        assert_eq!(ack[11..13], 2u16.to_le_bytes());
        assert_eq!(ack[15..23], [3, 0, 1, 0, 120, 0, 2, 0]);
        assert!(ack[23..].iter().all(|&b| b == 255));
        body[22..24].copy_from_slice(&8u16.to_le_bytes());
        assert!(parse(&body).is_none());
        body[22..24].copy_from_slice(&4u16.to_le_bytes());
        body[15] = 1;
        assert!(parse(&body).is_none());
    }
    #[test]
    fn four_owned_permanent_inputs_and_one_tool_exchange_only_one_fixed_product() {
        let row = fixture();
        let old = row.state().unwrap();
        let plan = plan(&row, form(), NOW).unwrap().unwrap();
        assert_eq!(plan.remaining, 1);
        let state = plan.next.state().unwrap();
        assert_eq!(
            state["inventory"],
            json!([[65, TOOL, 1], [66, 10312154, 1]])
        );
        assert_eq!(
            state["avatar_inventory"],
            json!([[3, RESULT, 3, NOW, 1, 2], [5, 39024, 3, 0, 1, 4]])
        );
        assert_eq!(state["avatar_dyes"]["5"], old["avatar_dyes"]["5"]);
        assert!(state["avatar_dyes"].get("3").is_none());
        assert_eq!(state["avatar_expansion_stage"], 1);
        assert_eq!(state["test_marker"], old["test_marker"]);
        assert_eq!(row.state().unwrap(), old);
        assert!(super::plan(&plan.next, form(), NOW).unwrap().is_none());
    }
    #[test]
    fn malformed_wrong_recipe_locked_expired_or_registered_inputs_do_not_stage() {
        let row = fixture();
        for request in [
            Request {
                output: 39020,
                ..form()
            },
            Request {
                ability: 255,
                ..form()
            },
            Request {
                slots: [3, 1, 120, 3],
                ..form()
            },
            Request {
                items: [39020, 39020, 39023, 39021],
                ..form()
            },
        ] {
            assert!(plan(&row, request, NOW).unwrap().is_none());
        }
        for row in [
            edit(&row, |s| {
                s["inventory"][0][1] = json!(DREAM);
            }),
            edit(&row, |s| {
                s["inventory_locks"] = json!({"65":false});
            }),
            edit(&row, |s| {
                s["avatar_locks"] = json!({"3":false});
            }),
            edit(&row, |s| {
                s["avatar_inventory"][2][2] = json!(1);
                s["avatar_inventory"][2][3] = json!(NOW - 86400);
            }),
            edit(&row, |s| {
                s["avatar_dyes"]["3"]["Item"] = json!(39024);
            }),
            edit(&row, |s| {
                s["skill_switch_cn"] = json!({"Skill":0,"Parts":[{"Slot":3}]});
            }),
            edit(&row, |s| {
                s["avatar_inventory"][2][1] = json!(39085);
            }),
            CharacterRecord {
                job: 1,
                ..row.clone()
            },
        ] {
            assert!(plan(&row, form(), NOW).unwrap().is_none());
        }
    }
    #[test]
    fn ordinary_open_does_not_consume_and_disallowed_context_cannot_open() {
        let row = fixture();
        let before = row.state_json.clone();
        let mut body = [0; 10];
        body[..2].copy_from_slice(&65u16.to_le_bytes());
        body[6..10].copy_from_slice(&(TOOL as u32).to_le_bytes());
        let open = open_dialog(Some(&row), &body, true, NOW).unwrap().unwrap();
        assert_eq!(open.len(), 2);
        assert_eq!(open[0].opcode, 44);
        assert_eq!(open[0].body[0], 1);
        assert_eq!(open[1].opcode, 14);
        assert_eq!(row.state_json, before);
        let reject = open_dialog(Some(&row), &body, false, NOW).unwrap().unwrap();
        assert_eq!(reject[0].body, [0, 20, 0]);
        let dream = edit(&row, |state| {
            state["inventory"][0][1] = json!(DREAM);
        });
        body[6..10].copy_from_slice(&(DREAM as u32).to_le_bytes());
        let reject = open_dialog(Some(&dream), &body, true, NOW)
            .unwrap()
            .unwrap();
        assert_eq!(reject[0].body, [0, 20, 0]);
    }
}
