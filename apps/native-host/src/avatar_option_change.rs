//! R187: native costume option adjustment with the nine verified
//! non-event source tickets, the primary table, and verified native supplemental
//! adjustment rows. No new costume, entitlement or reward is granted.
use crate::{
    avatar_inventory,
    skill_switch_projection::{self, SkillSwitchCatalog},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, io::Read, sync::OnceLock};

const SOURCE: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const TABLE_HASH: &str = "7c04843867a9b22e8fbd3ed5158d303d5d7a677cba3ad3464505b55c7b5e1d37";
const ORDINARY: i64 = 2660834;
const RARE: i64 = 2660452;
const INVALID: &str = "请在普通城镇使用当前可用的装扮属性调整箱。";
const POSITION: &str = "请确认调整箱和装扮仍在所选位置。";
const EXPIRY: &str = "装扮期限已过，无法调整。";
const UNKNOWN: &str = "该装扮尚无可确认的属性表，请选择其他装扮。";
const OPTION: &str = "请选择本职业装扮可用的属性。";
const SAME: &str = "已是这个属性，请选择其他属性。";
const LOCKED: &str = "调整箱或装扮已锁定，或位置已变化。";
const CHANGED: &str = "装扮或BUFF强化登记已经变化，请重新打开窗口。";

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Group {
    grade: u8,
    part: u8,
    jobs: u16,
    options: Vec<i32>,
    items: Vec<i64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Resource {
    schema: u8,
    source_commit: String,
    groups: Vec<Group>,
}
struct Catalog {
    groups: Vec<Group>,
    index: BTreeMap<i64, usize>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let encoded = include_str!("../resources/native-entry/avatar-option-change-native.b64")
            .lines()
            .collect::<String>();
        let zipped = STANDARD.decode(encoded).map_err(|_| invalid())?;
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(zipped.as_slice())
            .take(260438)
            .read_to_end(&mut bytes)
            .map_err(|_| invalid())?;
        if bytes.len() != 260437 || format!("{:x}", Sha256::digest(&bytes)) != TABLE_HASH {
            return Err(invalid());
        }
        let data: Resource = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if data.schema != 1 || data.source_commit != SOURCE || data.groups.len() != 474 {
            return Err(invalid());
        }
        let rules = SkillSwitchCatalog::pinned()?;
        let mut index = BTreeMap::new();
        for (i, group) in data.groups.iter().enumerate() {
            if !(1..=4).contains(&group.grade)
                || group.part > 8
                || group.jobs == 0
                || group.options.is_empty()
                || group.options.iter().any(|n| !(0..=255).contains(n))
                || group.items.is_empty()
            {
                return Err(invalid());
            }
            for &item in &group.items {
                if item <= 0
                    || item >= i64::from(u32::MAX)
                    || rules.avatar_slot(item) != Some(group.part)
                    || index.insert(item, i).is_some()
                {
                    return Err(invalid());
                }
            }
        }
        if index.len() != 24477 {
            return Err(invalid());
        }
        Ok(Catalog {
            groups: data.groups,
            index,
        })
    })
    .as_ref()
    .map_err(|error| *error)
}
// The supplementary table is derived from the pinned native AvatarServices
// grade/part ranges and AdjustmentRanges/AdjustmentValues. Each option carries
// its own source job mask intersected with the already pinned wear rule.
// It contains no primary, Panda, optional Mod or unverified item.
const FALLBACK_HASH: &str = "19f03db2e6a27dc9d9fd33f7102791e14c96c950dce8f00119ef68f56ccc8def";
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct FallbackGroup {
    grade: u8,
    part: u8,
    jobs: u16,
    options: Vec<(i32, u16)>,
    items: Vec<i64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct FallbackResource {
    schema: u8,
    source_commit: String,
    groups: Vec<FallbackGroup>,
}
struct FallbackCatalog {
    groups: Vec<FallbackGroup>,
    index: BTreeMap<i64, usize>,
}
fn fallback_catalog() -> Result<&'static FallbackCatalog, StoreError> {
    static DATA: OnceLock<Result<FallbackCatalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let encoded = include_str!("../resources/native-entry/avatar-option-change-fallback.b64")
            .lines()
            .collect::<String>();
        let zipped = STANDARD.decode(encoded).map_err(|_| invalid())?;
        let mut bytes = Vec::new();
        flate2::read::GzDecoder::new(zipped.as_slice())
            .take(626481)
            .read_to_end(&mut bytes)
            .map_err(|_| invalid())?;
        if bytes.len() != 626480 || format!("{:x}", Sha256::digest(&bytes)) != FALLBACK_HASH {
            return Err(invalid());
        }
        let data: FallbackResource = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
        if data.schema != 1 || data.source_commit != SOURCE || data.groups.len() != 413 {
            return Err(invalid());
        }
        let primary = catalog()?;
        let rules = SkillSwitchCatalog::pinned()?;
        let mut index = BTreeMap::new();
        let mut counts = [0usize; 4];
        for (i, group) in data.groups.iter().enumerate() {
            if !(1..=3).contains(&group.grade)
                || group.part > 7
                || group.jobs == 0
                || group.options.is_empty()
                || group.options.windows(2).any(|w| w[0].0 >= w[1].0)
                || group.options.iter().any(|&(option, jobs)| {
                    !(0..=255).contains(&option) || jobs == 0 || jobs & !group.jobs != 0
                })
                || group.items.is_empty()
            {
                return Err(invalid());
            }
            for &item in &group.items {
                if item <= 0
                    || item >= i64::from(u32::MAX)
                    || primary.index.contains_key(&item)
                    || rules.avatar_slot(item) != Some(group.part)
                    || index.insert(item, i).is_some()
                {
                    return Err(invalid());
                }
                counts[usize::from(group.grade)] += 1;
            }
        }
        if index.len() != 58218 || counts != [0, 395, 55044, 2779] {
            return Err(invalid());
        }
        Ok(FallbackCatalog {
            groups: data.groups,
            index,
        })
    })
    .as_ref()
    .map_err(|error| *error)
}

/// Primary source rows precede the native additional table. In the latter,
/// a wrong job fails the original grade lookup; a known job with an invalid
/// option retains the grade and is rejected at the option gate.
fn native_option(
    row: &CharacterRecord,
    item: i64,
    choice: i32,
) -> Result<Option<(u8, u8, bool)>, StoreError> {
    let primary = catalog()?;
    if let Some(group) = primary
        .index
        .get(&item)
        .and_then(|i| primary.groups.get(*i))
    {
        let available =
            row.job < 16 && group.jobs & (1u16 << row.job) != 0 && group.options.contains(&choice);
        return Ok(Some((group.grade, group.part, available)));
    }
    let fallback = fallback_catalog()?;
    let Some(group) = fallback
        .index
        .get(&item)
        .and_then(|i| fallback.groups.get(*i))
    else {
        return Ok(None);
    };
    if row.job >= 16 || group.jobs & (1u16 << row.job) == 0 {
        return Ok(None);
    }
    let available = group
        .options
        .iter()
        .any(|&(option, jobs)| option == choice && jobs & (1u16 << row.job) != 0);
    Ok(Some((group.grade, group.part, available)))
}

#[derive(Clone, Copy)]
struct Request {
    source: u16,
    ticket: i64,
    slot: u16,
    item: i64,
    option: i32,
}
fn parse(body: &[u8]) -> Option<Request> {
    if body.len() != 13 {
        return None;
    }
    let request = Request {
        source: u16::from_le_bytes(body[0..2].try_into().ok()?),
        ticket: i64::from(u32::from_le_bytes(body[2..6].try_into().ok()?)),
        slot: u16::from_le_bytes(body[6..8].try_into().ok()?),
        item: i64::from(u32::from_le_bytes(body[8..12].try_into().ok()?)),
        option: i32::from(body[12]),
    };
    ticket_grade(request.ticket).is_some().then_some(request)
}
fn remaining_valid(avatar: &avatar_inventory::Avatar, now: i64) -> bool {
    if avatar.period == 3 {
        return true;
    }
    if !avatar_inventory::valid_period(avatar.item, avatar.period)
        || !(1..=i64::from(u32::MAX)).contains(&avatar.started)
    {
        return false;
    }
    let Some(end) = avatar
        .started
        .checked_add(crate::avatar_inventory::duration(avatar.period))
    else {
        return false;
    };
    end < i64::from(u32::MAX)
        && end
            .checked_sub(now)
            .is_some_and(|left| (1..=i64::from(i32::MAX)).contains(&left))
}
fn avatar_locked(state: &Value, slot: u16) -> bool {
    state
        .get("avatar_locks")
        .filter(|v| !v.is_null())
        .is_some_and(|value| {
            value
                .as_object()
                .is_none_or(|locks| locks.contains_key(&slot.to_string()))
        })
}
struct Plan {
    next: CharacterRecord,
    remaining: i64,
    request: Request,
    switch: bool,
}
type PlanResult = Result<Result<Plan, &'static str>, StoreError>;
fn plan(row: &CharacterRecord, request: Request, now: i64) -> PlanResult {
    let mut state = row.state()?;
    let old_state = state.clone();
    let source = i32::from(request.source);
    if row.level == 0
        || !((3..=8).contains(&source)
            || (65..=96 + crate::tutorial_flags::expansion(&state)).contains(&source))
        || request.slot > 119 + avatar_inventory::extra_slots(&state)
        || ticket_grade(request.ticket).is_none()
    {
        return Ok(Err(POSITION));
    }
    let avatars = avatar_inventory::read_bag(&state);
    let target: Vec<_> = avatars
        .iter()
        .enumerate()
        .filter(|(_, avatar)| avatar.slot == i32::from(request.slot))
        .collect();
    let [(index, avatar)] = target.as_slice() else {
        return Ok(Err(POSITION));
    };
    if avatar.item != request.item || avatar.count != 1 {
        return Ok(Err(POSITION));
    }
    if !remaining_valid(avatar, now) {
        return Ok(Err(EXPIRY));
    }
    let Some((item_grade, part, available)) = native_option(row, avatar.item, request.option)?
    else {
        return Ok(Err(UNKNOWN));
    };
    let Some(grade) = ticket_grade(request.ticket) else {
        return Ok(Err(POSITION));
    };
    if grade != item_grade && !(grade == 2 && item_grade == 1) {
        return Ok(Err(match grade {
            2 => "高级调整箱仅适用于普通和高级装扮。",
            3 => "稀有调整箱仅适用于稀有装扮。",
            4 => "神器调整箱仅适用于神器装扮。",
            _ => POSITION,
        }));
    }
    if !available
        || !SkillSwitchCatalog::pinned()?.avatar_allowed(row, avatar.item, part, request.option)
    {
        return Ok(Err(OPTION));
    }
    if avatar.ability == request.option {
        return Ok(Err(SAME));
    }
    if crate::tutorial_flags::locked(&state, source) || avatar_locked(&state, request.slot) {
        return Ok(Err(LOCKED));
    }
    let mut bag = crate::tutorial_flags::inventory(&state, now);
    if bag.iter().filter(|item| item.0 == source).count() != 1 {
        return Ok(Err(LOCKED));
    }
    let Some(at) = bag.iter().position(|item| {
        item.0 == source && item.1 == request.ticket && (1..=i64::from(u32::MAX)).contains(&item.2)
    }) else {
        return Ok(Err(LOCKED));
    };
    let Some(cells) = state
        .get_mut("avatar_inventory")
        .and_then(Value::as_array_mut)
        .filter(|cells| cells.len() == avatars.len())
    else {
        return Ok(Err(LOCKED));
    };
    let Some(outfit) = cells[*index]
        .as_array_mut()
        .filter(|cells| cells.len() >= 6)
    else {
        return Ok(Err(LOCKED));
    };
    if outfit[0].as_i64() != Some(i64::from(request.slot))
        || outfit[1].as_i64() != Some(request.item)
        || outfit[5].as_i64() != Some(i64::from(avatar.ability))
    {
        return Ok(Err(LOCKED));
    }
    outfit[5] = json!(request.option);
    let remaining = bag[at].2 - 1;
    if remaining == 0 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &old_state, source, false, now) {
            return Ok(Err(LOCKED));
        }
    } else {
        bag[at].2 = remaining;
    }
    let switch = row.state_json.contains("\"skill_switch_cn\"");
    if !skill_switch_projection::change_avatar_option_ref(&mut state, row, avatar, request.option)?
    {
        return Ok(Err(CHANGED));
    }
    let Some(next) =
        crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)?
    else {
        return Ok(Err(LOCKED));
    };
    // Only build verified existing costume rows before committing. Unknown
    // malformed dye/archive representations are never modified by this route.
    if avatar_inventory::bag_delta(&next, request.slot, now).is_err() {
        return Ok(Err(LOCKED));
    }
    Ok(Ok(Plan {
        next,
        remaining,
        request,
        switch,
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
fn feedback(replies: &mut Vec<EntryPacket>, text: &str) -> Result<(), StoreError> {
    for short in [false, true] {
        replies.push(packet(
            0,
            488,
            crate::town_entry::activity_body(text, short)?,
        ));
    }
    Ok(())
}
/// Native AvatarChangeCN.Tool, verified against FestivalSupplies.EventOf
/// and the ordinary native material category. No event/Mod ticket fallback.
fn ticket_grade(item: i64) -> Option<u8> {
    match item {
        ORDINARY | 490019056 | 490707646 => Some(2),
        RARE | 490016131 | 490019055 | 490707647 => Some(3),
        490706391 | 490707648 => Some(4),
        _ => None,
    }
}
fn source_ticket(item: i64) -> bool {
    ticket_grade(item).is_some()
}
/// Original C44 selection-window entry; the ticket remains in the bag until
/// a later checked adjustment. Unlisted items are not interpreted as tickets.
pub(crate) fn open_dialog(
    selected: Option<&CharacterRecord>,
    body: &[u8],
    current_ordinary_town: bool,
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
    let deny = || -> Result<Option<Vec<EntryPacket>>, StoreError> {
        let mut replies = vec![packet(1, 44, vec![0, 20, 0])];
        if selected.is_some() {
            feedback(&mut replies, "请在普通城镇使用未锁定的装扮属性调整箱。")?;
        }
        Ok(Some(replies))
    };
    let Some(row) = selected else {
        return if source_ticket(code) {
            deny()
        } else {
            Ok(None)
        };
    };
    let state = row.state()?;
    let bag = crate::tutorial_flags::inventory(&state, now);
    let source = i32::from(slot);
    let entry = bag.iter().find(|item| item.0 == source);
    if !source_ticket(code) && !entry.is_some_and(|item| source_ticket(item.1)) {
        return Ok(None);
    }
    let Some(entry) = entry.filter(|item| {
        ticket_grade(item.1).is_some() && (1..=i64::from(u32::MAX)).contains(&item.2)
    }) else {
        return deny();
    };
    if !current_ordinary_town
        || list != 0
        || row.level == 0
        || !((3..=8).contains(&source)
            || (65..=96 + crate::tutorial_flags::expansion(&state)).contains(&source))
        || crate::tutorial_flags::locked(&state, source)
        || bag.iter().filter(|item| item.0 == source).count() != 1
        || (code != 0 && code != entry.1)
        || (body.len() == 10 && code == 0)
    {
        return deny();
    }
    let mut ack = vec![1];
    ack.extend(slot.to_le_bytes());
    ack.push(list);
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
pub(crate) struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub replies: Vec<EntryPacket>,
}
fn denial(selected: bool, reason: &str) -> Result<Outcome, StoreError> {
    let mut replies = vec![packet(1, 451, vec![0, 17, 0])];
    if selected {
        feedback(&mut replies, &format!("{reason} 未扣除调整箱。"))?;
    }
    Ok(Outcome {
        prepared: None,
        replies,
    })
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    current_ordinary_town: bool,
    now: i64,
    fixed_revision: Option<i64>,
) -> Result<Outcome, StoreError> {
    let Some(row) = selected.filter(|_| current_ordinary_town) else {
        return denial(selected.is_some(), INVALID);
    };
    let Some(request) = parse(body) else {
        return denial(true, INVALID);
    };
    let snapshot = store.account_snapshot(&row.account_id)?;
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|other| other.id == row.id && other.account_id == row.account_id)
    else {
        return denial(true, CHANGED);
    };
    let row = if row.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, row)?
    } else {
        row.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &row)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
            != fixed_revision
    {
        return denial(true, CHANGED);
    }
    let plan = match plan(&row, request, now)? {
        Ok(plan) => plan,
        Err(reason) => return denial(true, reason),
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &plan.next).and_then(
        |next| crate::selection_switch::commit_projection(&snapshot, physical, &next, now),
    )?;
    let prepared = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => saved,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return denial(true, CHANGED);
        }
        Err(error) => return Err(error),
    };
    let mut ack = vec![1];
    ack.extend(plan.request.slot.to_le_bytes());
    ack.push(plan.request.option as u8);
    let mut replies = vec![packet(1, 451, ack)];
    let state = prepared.character.state()?;
    replies.push(packet(
        0,
        14,
        crate::ordinary3_pickup::item_update(
            &state,
            i32::from(plan.request.source),
            if plan.remaining > 0 {
                plan.request.ticket
            } else {
                i64::from(u32::MAX)
            },
            plan.remaining,
            0,
        )?,
    ));
    replies.push(packet(
        0,
        14,
        avatar_inventory::bag_delta(&prepared.character, plan.request.slot, now)?,
    ));
    if plan.switch {
        let premium =
            crate::premium_state::PremiumView::read(&prepared.snapshot.globals, &row.account_id)?;
        let active = skill_switch_projection::active_switch(
            &prepared.character,
            now,
            premium.active(22, now),
        )?;
        replies.push(packet(
            0,
            1361,
            skill_switch_projection::inventory_body(&active)?,
        ));
    }
    feedback(
        &mut replies,
        "装扮属性已调整，消耗调整箱 ×1。请在装扮栏原位置查看。",
    )?;
    Ok(Outcome {
        prepared: Some(prepared),
        replies,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_798_300_800;
    fn role(item: i64, ticket: i64) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "synthetic-owner".into(),
            slot: 0,
            name: "CostumeA".into(),
            level: 50,
            job: 0,
            favorite_slot: 0,
            other: Default::default(),
            state_json: json!({
                "inventory":[[65,ticket,2],[66,10312154,1]],
                "avatar_inventory":[[1,item,3,0,1,0],[2,item,3,0,1,4]],
                "avatar_dyes":{"1":{"Item":item,"Period":3,"Started":0,"Color":3}},
                "test_marker":{"preserve":[1,2]},
            })
            .to_string(),
        }
    }
    fn request(item: i64, ticket: i64, choice: i32) -> Request {
        Request {
            source: 65,
            ticket,
            slot: 1,
            item,
            option: choice,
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
    #[test]
    fn source_native_grade_catalog_and_all_nine_ticket_scope() {
        let catalog = catalog().unwrap();
        assert_eq!(catalog.index.len(), 24477);
        let table_items = [
            (39000, ORDINARY),
            (39032, 490019056),
            (39032, 490707646),
            (39085, RARE),
            (39085, 490016131),
            (39085, 490019055),
            (39085, 490707647),
            (401500166, 490706391),
            (401500166, 490707648),
        ];
        for (item, ticket) in table_items {
            let mut row = role(item, ticket);
            if item == 401500166 {
                row = edit(&row, |state| {
                    state["avatar_inventory"][0][5] = json!(1);
                });
            }
            let plan = plan(&row, request(item, ticket, 2), NOW).unwrap().unwrap();
            assert_eq!(plan.remaining, 1);
            let state = plan.next.state().unwrap();
            assert_eq!(state["avatar_inventory"][0][5], 2);
            assert_eq!(state["inventory"][0], json!([65, ticket, 1]));
            let mut body = vec![0; 13];
            body[2..6].copy_from_slice(&(ticket as u32).to_le_bytes());
            assert!(parse(&body).is_some());
        }
        for (item, ticket) in [
            (39085, ORDINARY),
            (39000, RARE),
            (39000, 490706391),
            (401500166, ORDINARY),
            (401500166, RARE),
        ] {
            assert!(
                plan(&role(item, ticket), request(item, ticket, 2), NOW)
                    .unwrap()
                    .is_err()
            );
        }
        let mut body = vec![0; 13];
        body[2..6].copy_from_slice(&490026240u32.to_le_bytes());
        assert!(parse(&body).is_none());
        let fallback = fallback_catalog().unwrap();
        assert_eq!(fallback.index.len(), 58218);
        for (item, ticket, choice) in [(39404, ORDINARY, 1), (39020, ORDINARY, 2), (39028, RARE, 3)]
        {
            let row = role(item, ticket);
            let plan = plan(&row, request(item, ticket, choice), NOW)
                .unwrap()
                .unwrap();
            assert_eq!(plan.remaining, 1);
            assert_eq!(plan.next.state().unwrap()["avatar_inventory"][0][5], choice);
        }
        let row = role(41081, RARE);
        assert!(plan(&row, request(41081, RARE, 25), NOW).unwrap().is_err());
        let matching = CharacterRecord { job: 9, ..row };
        assert!(
            plan(&matching, request(41081, RARE, 25), NOW)
                .unwrap()
                .is_ok()
        );
        assert!(
            native_option(&role(401500284, RARE), 401500284, 1)
                .unwrap()
                .is_none()
        );
    }
    #[test]
    fn one_copy_one_ticket_preserves_other_costume_dye_and_switch_reference() {
        let original = edit(&role(39000, ORDINARY), |s| {
            s["inventory"][0][2] = json!(1);
            s["skill_switch_cn"] = json!({"Skill":0,"Parts":[
                {"Target":0,"List":1,"Slot":1,"Item":39000,"Period":3,"Mark":0,"Ability":0},
                {"Target":1,"List":1,"Slot":2,"Item":39000,"Period":3,"Mark":0,"Ability":4}
            ]});
        });
        let old = original.state().unwrap();
        let plan = plan(&original, request(39000, ORDINARY, 2), NOW)
            .unwrap()
            .unwrap();
        let next = plan.next.state().unwrap();
        assert_eq!(plan.remaining, 0);
        assert_eq!(next["inventory"], json!([[66, 10312154, 1]]));
        assert_eq!(next["avatar_inventory"][0], json!([1, 39000, 3, 0, 1, 2]));
        assert_eq!(next["avatar_inventory"][1], old["avatar_inventory"][1]);
        assert_eq!(next["avatar_dyes"], old["avatar_dyes"]);
        assert_eq!(next["test_marker"], old["test_marker"]);
        assert_eq!(next["skill_switch_cn"]["Parts"][0]["Ability"], 2);
        assert_eq!(
            next["skill_switch_cn"]["Parts"][1],
            old["skill_switch_cn"]["Parts"][1]
        );
        assert!(plan.switch);
        assert_eq!(original.state().unwrap(), old);
        assert!(
            super::plan(&plan.next, request(39000, ORDINARY, 2), NOW)
                .unwrap()
                .is_err()
        );
    }
    #[test]
    fn expiry_lock_bad_option_wrong_owner_job_and_duplicate_reject_without_plan() {
        let row = role(39000, ORDINARY);
        let invalid = [
            edit(&row, |s| {
                s["inventory_locks"] = json!({"65":false});
            }),
            edit(&row, |s| {
                s["avatar_locks"] = json!({"1":false});
            }),
            edit(&row, |s| {
                s["avatar_inventory"][0][2] = json!(1);
                s["avatar_inventory"][0][3] = json!(NOW - 7 * 86400);
            }),
            edit(&row, |s| {
                s["avatar_inventory"][0][2] = json!(1);
                s["avatar_inventory"][0][3] = json!(0);
            }),
            edit(&row, |s| {
                s["avatar_inventory"][1][0] = json!(1);
            }),
            edit(&row, |s| {
                s["inventory"][0][1] = json!(RARE);
            }),
            edit(&row, |s| {
                s["avatar_inventory"][0][4] = json!(2);
            }),
            edit(&row, |s| {
                s["skill_switch_cn"] = json!({"Parts":null});
            }),
            CharacterRecord {
                job: 1,
                ..row.clone()
            },
        ];
        for row in invalid {
            assert!(
                plan(&row, request(39000, ORDINARY, 1), NOW)
                    .unwrap()
                    .is_err()
            );
        }
        for choice in [0, 255] {
            assert!(
                plan(&row, request(39000, ORDINARY, choice), NOW)
                    .unwrap()
                    .is_err()
            );
        }
        let valid = edit(&row, |s| {
            s["avatar_inventory"][0][2] = json!(1);
            s["avatar_inventory"][0][3] = json!(NOW - 7 * 86400 + 1);
        });
        assert!(
            plan(&valid, request(39000, ORDINARY, 1), NOW)
                .unwrap()
                .is_ok()
        );
    }
    #[test]
    fn opening_window_is_read_only_and_unsupported_ticket_stays_closed() {
        let row = role(39000, ORDINARY);
        let old = row.state_json.clone();
        let mut body = vec![0; 10];
        body[..2].copy_from_slice(&65u16.to_le_bytes());
        body[6..10].copy_from_slice(&(ORDINARY as u32).to_le_bytes());
        let reply = open_dialog(Some(&row), &body, true, NOW).unwrap().unwrap();
        assert_eq!(reply.len(), 2);
        assert_eq!(reply[0].opcode, 44);
        assert_eq!(reply[0].body[0], 1);
        assert_eq!(reply[1].opcode, 14);
        assert_eq!(row.state_json, old);
        let reply = open_dialog(Some(&row), &body, false, NOW).unwrap().unwrap();
        assert_eq!(reply[0].body, [0, 20, 0]);
        let unknown = role(39000, 490026240);
        body[6..10].copy_from_slice(&490026240u32.to_le_bytes());
        assert!(
            open_dialog(Some(&unknown), &body, true, NOW)
                .unwrap()
                .is_none()
        );
    }
}
