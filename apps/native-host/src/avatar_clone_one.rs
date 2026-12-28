//! C507 action 65: two non-event native same-grade clone cards only.
//! Replace one already-owned permanent costume at the same slot, retaining
//! its source option; spend one real card. No additional asset, grade upgrade,
//! random product, optional Mod or activity entitlement.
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
use std::{io::Read, sync::OnceLock};

const RARE: i64 = 490710134;
const UNIQUE: i64 = 490706392;
const ACTION: u32 = 65;
const SOURCE: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const HASH: &str = "1feb15e4426a4f957a0eab7b237950452783b5cf638a1746d6d735ec4ff11b66";
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    rows: Vec<[i64; 5]>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let encoded = include_str!("../resources/native-entry/avatar-clone-one-native.b64")
            .lines()
            .collect::<String>();
        let zipped = STANDARD.decode(encoded).map_err(|_| invalid())?;
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(zipped.as_slice())
            .take(92500)
            .read_to_end(&mut bytes)
            .map_err(|_| invalid())?;
        if bytes.len() != 92499 || format!("{:x}", Sha256::digest(&bytes)) != HASH {
            return Err(invalid());
        }
        let data: Catalog = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if data.schema != 1 || data.source_commit != SOURCE || data.rows.len() != 3382 {
            return Err(invalid());
        }
        let rules = SkillSwitchCatalog::pinned()?;
        let mut previous = 0;
        let mut counts = [0usize; 5];
        for &[input, output, grade, part, jobs] in &data.rows {
            if input <= previous
                || input >= i64::from(u32::MAX)
                || output <= 0
                || output >= i64::from(u32::MAX)
                || input == output
                || !matches!(grade, 3 | 4)
                || !(0..=7).contains(&part)
                || !(1..=65535).contains(&jobs)
                || rules.avatar_slot(input) != Some(part as u8)
                || rules.avatar_slot(output) != Some(part as u8)
            {
                return Err(invalid());
            }
            previous = input;
            counts[grade as usize] += 1;
        }
        if counts != [0, 0, 0, 3158, 224] {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
fn grade(card: i64) -> Option<i64> {
    match card {
        RARE => Some(3),
        UNIQUE => Some(4),
        _ => None,
    }
}
fn source_clone_card(card: i64) -> bool {
    matches!(
        card,
        RARE | UNIQUE
            | 490021464
            | 490025683
            | 490026190
            | 490026300
            | 490710884
            | 490710886
            | 490710906
    )
}
fn fixed_clone(
    row: &CharacterRecord,
    avatar: &avatar_inventory::Avatar,
    card: i64,
) -> Result<Option<i64>, StoreError> {
    let Some(grade) = grade(card) else {
        return Ok(None);
    };
    let data = catalog()?;
    let Ok(index) = data
        .rows
        .binary_search_by_key(&avatar.item, |entry| entry[0])
    else {
        return Ok(None);
    };
    let [input, output, item_grade, part, jobs] = data.rows[index];
    let rules = SkillSwitchCatalog::pinned()?;
    if item_grade != grade
        || row.job >= 16
        || jobs & (1i64 << row.job) == 0
        || !rules.avatar_allowed(row, input, part as u8, avatar.ability)
        || !rules.avatar_allowed(row, output, part as u8, avatar.ability)
    {
        return Ok(None);
    }
    Ok(Some(output))
}
pub(crate) fn is_request(body: &[u8]) -> bool {
    body.len() == 19 && body[7..11] == ACTION.to_le_bytes()
}
#[derive(Clone, Copy)]
struct Request {
    source: u16,
    slot: u16,
}
fn parse(body: &[u8]) -> Option<Request> {
    if !is_request(body)
        || body[2] != 0
        || body[3..7] != [0; 4]
        || body[11..15] != 1u32.to_le_bytes()
    {
        return None;
    }
    Some(Request {
        source: u16::from_le_bytes(body[..2].try_into().ok()?),
        slot: u16::try_from(u32::from_le_bytes(body[15..19].try_into().ok()?)).ok()?,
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
        .is_some_and(|v| {
            v.as_object()
                .is_none_or(|map| map.contains_key(&slot.to_string()))
        })
}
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
    card: i64,
    remaining: i64,
}
fn plan(row: &CharacterRecord, request: Request, now: i64) -> Result<Option<Plan>, StoreError> {
    let mut state = row.state()?;
    let before = state.clone();
    let source = i32::from(request.source);
    let last = 119 + avatar_inventory::extra_slots(&state);
    if row.level == 0
        || !(1..i64::from(u32::MAX)).contains(&now)
        || !allowed_bag(&state, source)
        || !empty_switch(&state)
        || request.slot > last
        || locked_avatar(&state, request.slot)
    {
        return Ok(None);
    }
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    if bag.iter().filter(|item| item.0 == source).count() != 1 {
        return Ok(None);
    }
    let Some(at) = bag.iter().position(|item| {
        item.0 == source && grade(item.1).is_some() && (1..=i64::from(u32::MAX)).contains(&item.2)
    }) else {
        return Ok(None);
    };
    let card = bag[at].1;
    let avatars = avatar_inventory::read_bag(&state);
    if avatars
        .iter()
        .map(|a| a.slot)
        .collect::<std::collections::BTreeSet<_>>()
        .len()
        != avatars.len()
    {
        return Ok(None);
    }
    let Some((index, avatar)) = avatars
        .iter()
        .enumerate()
        .find(|(_, avatar)| avatar.slot == i32::from(request.slot))
    else {
        return Ok(None);
    };
    if avatar.count != 1
        || avatar.period != 3
        || !(0..=i32::from(u16::MAX)).contains(&avatar.ability)
    {
        return Ok(None);
    }
    let Some(output) = fixed_clone(row, avatar, card)? else {
        return Ok(None);
    };
    let mut tints = state
        .get("avatar_dyes")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));
    let Some(map) = tints.as_object_mut() else {
        return Ok(None);
    };
    let key = request.slot.to_string();
    if let Some(tint) = map.get(&key) {
        if tint["Item"].as_i64() != Some(avatar.item)
            || tint["Period"].as_i64() != Some(i64::from(avatar.period))
            || tint["Started"].as_i64() != Some(avatar.started)
            || tint["Color"].as_u64().is_none_or(|color| color > 47)
        {
            return Ok(None);
        }
    }
    // The original clone operation does not carry dye across the new item.
    // Other copies and their raw metadata are not touched.
    map.shift_remove(&key);
    let Some(cells) = state
        .get_mut("avatar_inventory")
        .and_then(Value::as_array_mut)
        .filter(|cells| cells.len() == avatars.len())
    else {
        return Ok(None);
    };
    if cells[index][0].as_i64() != Some(i64::from(request.slot))
        || cells[index][1].as_i64() != Some(avatar.item)
        || cells[index][2].as_i64() != Some(3)
        || cells[index][4].as_i64() != Some(1)
        || cells[index][5].as_i64() != Some(i64::from(avatar.ability))
    {
        return Ok(None);
    }
    cells[index] = json!([request.slot, output, 3, now, 1, avatar.ability]);
    cells.sort_by_key(|cell| cell[0].as_u64());
    if last > 119 {
        state["avatar_expansion_stage"] = json!((last - 119) / 8);
    }
    if map.is_empty() {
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
    let after = avatar_inventory::read_bag(&next.state()?);
    if after.len() != avatars.len()
        || !after.iter().any(|a| {
            a.slot == i32::from(request.slot)
                && a.item == output
                && a.count == 1
                && a.period == 3
                && a.started == now
                && a.ability == avatar.ability
        })
    {
        return Ok(None);
    }
    avatar_inventory::bag_delta(&next, request.slot, now)?;
    Ok(Some(Plan {
        next,
        request,
        card,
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
pub(crate) struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub replies: Vec<EntryPacket>,
}
fn failure(source: u16) -> Outcome {
    let mut ack = vec![0, 19, 0];
    ack.extend(source.to_le_bytes());
    ack.push(0);
    ack.extend(ACTION.to_le_bytes());
    Outcome {
        prepared: None,
        replies: vec![packet(1, 507, ack)],
    }
}
fn success_ack(source: u16) -> Vec<u8> {
    let mut ack = vec![1];
    ack.extend(source.to_le_bytes());
    ack.push(0);
    ack.extend(ACTION.to_le_bytes());
    ack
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
        return Ok(if source_clone_card(code) {
            deny()
        } else {
            None
        });
    };
    let state = row.state()?;
    let bag = crate::tutorial_flags::inventory(&state, now);
    let source = i32::from(slot);
    let entry = bag.iter().find(|item| item.0 == source);
    if !source_clone_card(code) && !entry.is_some_and(|item| source_clone_card(item.1)) {
        return Ok(None);
    }
    let Some(entry) =
        entry.filter(|item| grade(item.1).is_some() && (1..=i64::from(u32::MAX)).contains(&item.2))
    else {
        return Ok(deny());
    };
    if !allowed
        || list != 0
        || row.level == 0
        || !allowed_bag(&state, source)
        || !empty_switch(&state)
        || bag.iter().filter(|item| item.0 == source).count() != 1
        || (code != 0 && code != entry.1)
        || (body.len() == 10 && code == 0)
    {
        return Ok(deny());
    }
    let mut ack = vec![1];
    ack.extend(slot.to_le_bytes());
    ack.push(0);
    ack.extend(instance.to_le_bytes());
    ack.extend((entry.1 as u32).to_le_bytes());
    Ok(Some(vec![
        packet(1, 44, ack),
        packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, source, entry.1, entry.2, 0)?,
        ),
    ]))
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    current_ordinary_no_activity: bool,
    now: i64,
    fixed_revision: Option<i64>,
) -> Result<Outcome, StoreError> {
    let source = body
        .get(..2)
        .and_then(|b| b.try_into().ok())
        .map(u16::from_le_bytes)
        .unwrap_or(0);
    let Some(selected) = selected.filter(|_| current_ordinary_no_activity) else {
        return Ok(failure(source));
    };
    let Some(request) = parse(body) else {
        return Ok(failure(source));
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|row| row.id == selected.id && row.account_id == selected.account_id)
    else {
        return Ok(failure(source));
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
        return Ok(failure(source));
    }
    let Some(plan) = plan(&row, request, now)? else {
        return Ok(failure(source));
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.next).and_then(
        |next| crate::selection_switch::commit_projection(&snapshot, physical, &next, now),
    )?;
    // The source's one-piece conversion sets PassFact count to zero. It
    // commits the existing role once, and does not update any extra ledger.
    let prepared = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => saved,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(failure(source));
        }
        Err(error) => return Err(error),
    };
    let state = prepared.character.state()?;
    let product = avatar_inventory::bag_delta(&prepared.character, plan.request.slot, now)?;
    let replies = vec![
        packet(1, 507, success_ack(source)),
        packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(
                &state,
                i32::from(source),
                if plan.remaining > 0 {
                    plan.card
                } else {
                    i64::from(u32::MAX)
                },
                plan.remaining,
                0,
            )?,
        ),
        packet(0, 14, product.clone()),
        packet(0, 916, product),
    ];
    Ok(Outcome {
        prepared: Some(prepared),
        replies,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_798_300_800;
    const RARE_IN: i64 = 401530038;
    const RARE_OUT: i64 = 42613;
    const UNIQUE_IN: i64 = 401530109;
    const UNIQUE_OUT: i64 = 401530110;
    fn row() -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "synthetic-owner".into(),
            slot: 0,
            name: "CloneA".into(),
            level: 50,
            job: 0,
            favorite_slot: 0,
            other: Default::default(),
            state_json: json!({
                "inventory":[[65,RARE,2],[66,UNIQUE,1],[67,10312154,1]],
                "avatar_inventory":[[1,RARE_IN,3,0,1,2],[2,UNIQUE_IN,3,0,1,1],[3,RARE_IN,3,0,1,4]],
                "avatar_dyes":{
                    "1":{"Item":RARE_IN,"Period":3,"Started":0,"Color":3},
                    "3":{"Item":RARE_IN,"Period":3,"Started":0,"Color":4}
                },
                "test_marker":{"preserve":true}
            })
            .to_string(),
        }
    }
    fn edit(row: &CharacterRecord, op: impl FnOnce(&mut Value)) -> CharacterRecord {
        let mut state = row.state().unwrap();
        op(&mut state);
        CharacterRecord {
            state_json: state.to_string(),
            ..row.clone()
        }
    }
    fn req(source: u16, slot: u16) -> Request {
        Request { source, slot }
    }
    fn body(source: u16, slot: u32) -> [u8; 19] {
        let mut body = [0; 19];
        body[..2].copy_from_slice(&source.to_le_bytes());
        body[7..11].copy_from_slice(&ACTION.to_le_bytes());
        body[11..15].copy_from_slice(&1u32.to_le_bytes());
        body[15..19].copy_from_slice(&slot.to_le_bytes());
        body
    }
    #[test]
    fn source_catalog_same_grade_same_part_only() {
        let cat = catalog().unwrap();
        assert_eq!(cat.rows.len(), 3382);
        assert_eq!(cat.rows.iter().filter(|r| r[2] == 3).count(), 3158);
        assert_eq!(cat.rows.iter().filter(|r| r[2] == 4).count(), 224);
        let row = row();
        let state = row.state().unwrap();
        let avatars = avatar_inventory::read_bag(&state);
        assert_eq!(
            fixed_clone(&row, &avatars[0], RARE).unwrap(),
            Some(RARE_OUT)
        );
        assert_eq!(
            fixed_clone(&row, &avatars[1], UNIQUE).unwrap(),
            Some(UNIQUE_OUT)
        );
        assert_eq!(fixed_clone(&row, &avatars[0], UNIQUE).unwrap(), None);
        assert_eq!(fixed_clone(&row, &avatars[1], RARE).unwrap(), None);
        assert_eq!(fixed_clone(&row, &avatars[0], 490710906).unwrap(), None);
        assert_eq!(
            fixed_clone(
                &CharacterRecord {
                    job: 1,
                    ..row.clone()
                },
                &avatars[0],
                RARE
            )
            .unwrap(),
            None
        );
    }
    #[test]
    fn two_native_cards_each_replace_one_owned_permanent_copy_and_keep_other_assets() {
        let row = row();
        let original = row.state().unwrap();
        let rare = plan(&row, req(65, 1), NOW).unwrap().unwrap();
        assert_eq!(rare.remaining, 1);
        assert_eq!(rare.card, RARE);
        let state = rare.next.state().unwrap();
        assert_eq!(
            state["inventory"],
            json!([[65, RARE, 1], [66, UNIQUE, 1], [67, 10312154, 1]])
        );
        assert_eq!(
            state["avatar_inventory"][0],
            json!([1, RARE_OUT, 3, NOW, 1, 2])
        );
        assert_eq!(
            state["avatar_inventory"][1],
            original["avatar_inventory"][1]
        );
        assert_eq!(
            state["avatar_inventory"][2],
            original["avatar_inventory"][2]
        );
        assert_eq!(state["avatar_dyes"]["3"], original["avatar_dyes"]["3"]);
        assert!(state["avatar_dyes"].get("1").is_none());
        assert!(plan(&rare.next, req(65, 1), NOW).unwrap().is_none());
        let unique = plan(&rare.next, req(66, 2), NOW).unwrap().unwrap();
        assert_eq!(unique.remaining, 0);
        assert_eq!(unique.card, UNIQUE);
        let state = unique.next.state().unwrap();
        assert_eq!(
            state["inventory"],
            json!([[65, RARE, 1], [67, 10312154, 1]])
        );
        assert_eq!(
            state["avatar_inventory"][0],
            json!([1, RARE_OUT, 3, NOW, 1, 2])
        );
        assert_eq!(
            state["avatar_inventory"][1],
            json!([2, UNIQUE_OUT, 3, NOW, 1, 1])
        );
        assert_eq!(
            state["avatar_inventory"][2],
            original["avatar_inventory"][2]
        );
        assert_eq!(state["test_marker"], original["test_marker"]);
        assert_eq!(row.state().unwrap(), original);
    }
    #[test]
    fn wrong_card_owner_job_timed_locked_or_invalid_instance_never_stages() {
        let row = row();
        for request in [req(65, 2), req(66, 1), req(65, 119), req(67, 1)] {
            assert!(plan(&row, request, NOW).unwrap().is_none());
        }
        for row in [
            edit(&row, |s| {
                s["inventory"][0][1] = json!(490710906);
            }),
            edit(&row, |s| {
                s["inventory_locks"] = json!({"65":false});
            }),
            edit(&row, |s| {
                s["avatar_locks"] = json!({"1":false});
            }),
            edit(&row, |s| {
                s["avatar_inventory"][0][2] = json!(1);
            }),
            edit(&row, |s| {
                s["avatar_inventory"][0][4] = json!(2);
            }),
            edit(&row, |s| {
                s["avatar_inventory"][1][0] = json!(1);
            }),
            edit(&row, |s| {
                s["avatar_dyes"]["1"]["Item"] = json!(UNIQUE_IN);
            }),
            edit(&row, |s| {
                s["skill_switch_cn"] = json!({"Skill":0,"Parts":[{"Slot":1}]});
            }),
            CharacterRecord {
                job: 1,
                ..row.clone()
            },
        ] {
            assert!(plan(&row, req(65, 1), NOW).unwrap().is_none());
        }
    }
    #[test]
    fn exact_action_form_ack_and_open_have_no_extra_product_or_charge() {
        let row = row();
        let original = row.state_json.clone();
        let form = body(65, 1);
        let parsed = parse(&form).unwrap();
        assert_eq!(parsed.source, 65);
        assert_eq!(parsed.slot, 1);
        assert!(parse(&body(65, u32::MAX)).is_none());
        let mut wrong = form;
        wrong[11] = 2;
        assert!(parse(&wrong).is_none());
        assert_eq!(success_ack(65), [1, 65, 0, 0, 65, 0, 0, 0]);
        assert_eq!(
            failure(65).replies[0].body,
            [0, 19, 0, 65, 0, 0, 65, 0, 0, 0]
        );
        let mut open = [0; 10];
        open[..2].copy_from_slice(&65u16.to_le_bytes());
        open[6..].copy_from_slice(&(RARE as u32).to_le_bytes());
        let opened = open_dialog(Some(&row), &open, true, NOW).unwrap().unwrap();
        assert_eq!(opened.len(), 2);
        assert_eq!(opened[0].body[0], 1);
        assert_eq!(row.state_json, original);
        assert_eq!(
            open_dialog(Some(&row), &open, false, NOW).unwrap().unwrap()[0].body,
            [0, 20, 0]
        );
        let wrong = edit(&row, |s| {
            s["inventory"][0][1] = json!(490710906);
        });
        open[6..].copy_from_slice(&490710906u32.to_le_bytes());
        assert_eq!(
            open_dialog(Some(&wrong), &open, true, NOW)
                .unwrap()
                .unwrap()[0]
                .body,
            [0, 20, 0]
        );
    }
}
