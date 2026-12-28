//! Original CN100 guild entry writers, including insertion-ordered circle deltas.
use crate::{
    guild::{GuildRuntime, GuildView, invalid, list, map, n, s},
    inventory,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const GOALS: [i64; 50] = [
    150000, 305250, 465934, 632241, 804370, 982523, 1166911, 1357753, 1555274, 1759709, 2394478,
    3051465, 3731446, 4435226, 5163638, 5917545, 6697839, 7505443, 8341313, 9206439, 11892654,
    14672886, 17550427, 20528681, 23611175, 26801556, 30103600, 33521215, 37058447, 40719483,
    49139864, 57854958, 66875081, 76210908, 85873489, 95874260, 106225059, 116938135, 128026169,
    139502284, 159298583, 179787752, 200994042, 222942552, 245659260, 269171053, 293505758,
    318692178, 344760123, 371740446,
];
pub fn benefit_npcs() -> BTreeMap<String, u32> {
    let mut result = BTreeMap::new();
    let mut add = |id: u32, npc| {
        result.insert(id.to_string(), npc);
    };
    for i in 0..5 {
        add(1004 + i * 5, 400001060);
        add(2001 + i * 2, 400001061);
        for category in 3..=4 {
            for offset in 1..=2 {
                add(category * 1000 + offset + i * 2, 400001059 + category);
            }
        }
    }
    for level in 0..4 {
        for category in 0..4 {
            add(5001 + category * 4 + level, 400001064);
        }
        for category in [6, 8] {
            for offset in 1..=2 {
                add(
                    category * 1000 + offset + level * 2,
                    if category == 6 { 400001066 } else { 400001067 },
                );
            }
        }
    }
    for i in 0..5 {
        add(7001 + i, 400001065);
    }
    result
}
fn p(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body,
        compressed: false,
    }
}
fn encode(text: &str) -> Result<Vec<u8>, StoreError> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| invalid())?
        .encode_text(text)
        .map_err(|_| invalid())
}
fn text(out: &mut Vec<u8>, value: &str, max: usize) -> Result<(), StoreError> {
    let raw = encode(value)?;
    if value.chars().any(char::is_control) || raw.len() > max {
        return Err(invalid());
    }
    out.extend((raw.len() as u32).to_le_bytes());
    out.extend(raw);
    Ok(())
}
pub(crate) fn fixed(
    out: &mut Vec<u8>,
    value: &str,
    size: usize,
    truncate: bool,
) -> Result<(), StoreError> {
    let raw = encode(value)?;
    if !truncate && raw.len() > size {
        return Err(invalid());
    }
    let count = raw.len().min(if truncate { size - 1 } else { size });
    out.extend(&raw[..count]);
    out.resize(out.len() + size - count, 0);
    Ok(())
}
fn u32v(out: &mut Vec<u8>, value: i64) {
    out.extend((value as u32).to_le_bytes());
}
fn activity(value: &str) -> Result<EntryPacket, StoreError> {
    let mut body = vec![2];
    text(&mut body, value, 1000)?;
    Ok(p(488, body))
}
pub(crate) fn no_guild(row: &CharacterRecord) -> Result<Vec<EntryPacket>, StoreError> {
    let mut out = vec![p(308, vec![0])];
    if row.level >= 10 {
        out.push(activity(
            "公会 · 城镇普通聊天输入“创建公会 会名”，确认后扣 30 万金币。输入“公会帮助”查看说明。",
        )?);
    }
    Ok(out)
}
pub(crate) fn pending(
    book: &Value,
    row: &CharacterRecord,
    roster: &[CharacterRecord],
) -> Result<Vec<u8>, StoreError> {
    let mut applications = if book["Applications"].is_null() {
        Vec::new()
    } else {
        map(&book["Applications"])?
            .values()
            .filter(|a| {
                n(a, "Character") == Ok(i64::from(row.id))
                    && s(a, "Account") == Ok(row.account_id.as_str())
            })
            .collect::<Vec<_>>()
    };
    applications.sort_by_key(|a| (n(a, "Created").unwrap_or(0), n(a, "Guild").unwrap_or(0)));
    for a in applications {
        let Some(g) = book["Groups"].get(n(a, "Guild")?.to_string()) else {
            continue;
        };
        let Some(leader) = roster
            .iter()
            .find(|r| n(g, "Leader") == Ok(i64::from(r.id)))
        else {
            continue;
        };
        let mut body = vec![1];
        u32v(&mut body, n(g, "Id")?);
        text(&mut body, s(g, "Name")?, 49)?;
        text(&mut body, &leader.name, 30)?;
        u32v(&mut body, 0);
        u32v(
            &mut body,
            roster
                .iter()
                .filter(|r| {
                    book["People"]
                        .get(r.id.to_string())
                        .is_some_and(|m| n(m, "Guild") == n(g, "Id"))
                })
                .count() as i64,
        );
        body.push(0);
        text(&mut body, s(g, "Introduction")?, 240)?;
        return Ok(body);
    }
    Ok(vec![0])
}
fn facility(g: &Value, npc: u32) -> Result<Value, StoreError> {
    Ok(g["Extension"]["Facilities"].get(npc.to_string()).cloned().unwrap_or(json!({"Npc":npc,"Level":if npc==400001060{n(g,"Tier")?}else{1},"Upgrade":0,"Contract":0})))
}
fn info(v: &GuildView, runtime: &GuildRuntime) -> Result<Vec<u8>, StoreError> {
    let g = &v.group;
    let e = &g["Extension"];
    let mut out = Vec::new();
    text(&mut out, s(g, "Name")?, 49)?;
    out.extend([u8::from(n(g, "Leader")? == i64::from(v.character)), 0]);
    out.extend((v.members.len() as u16).to_le_bytes());
    out.push(0);
    text(&mut out, s(g, "Notice")?, 240)?;
    out.extend([1, 0, 0]);
    u32v(&mut out, 0);
    u32v(&mut out, n(g, "Xp")?);
    text(&mut out, &v.leader.name, 30)?;
    text(&mut out, &v.leader.name, 30)?;
    out.extend(
        (v.members
            .iter()
            .filter(|r| r.id == v.character || runtime.online.contains(&r.id))
            .count() as u16)
            .to_le_bytes(),
    );
    text(&mut out, s(g, "Introduction")?, 240)?;
    let names = [
        "会长",
        "副会长",
        "优秀会员",
        "普通会员",
        "新进会员",
        "临时会员",
    ];
    for grade in 1..=6 {
        let default = match grade {
            1 => 0x1ffffe,
            2 => (1 << 14) | (1 << 10) | (1 << 4) | (1 << 5) | (1 << 7) | (1 << 15) | (1 << 18),
            3 => (1 << 14) | (1 << 5) | (1 << 15),
            4 => (1 << 14) | (1 << 15),
            5 => 1 << 14,
            _ => 0,
        };
        let mask = if grade == 1 {
            default
        } else {
            e["Permissions"]
                .get(grade.to_string())
                .map_or(Some(default), Value::as_i64)
                .ok_or_else(invalid)?
        };
        u32v(&mut out, mask);
        fixed(
            &mut out,
            e["GradeNames"]
                .get(grade.to_string())
                .map_or(Some(names[grade as usize - 1]), Value::as_str)
                .ok_or_else(invalid)?,
            24,
            false,
        )?;
    }
    out.extend([0; 11]);
    out.extend([0; 19]);
    out.push(99);
    u32v(&mut out, n(g, "Tags")?);
    out.push(n(g, "JoinMode")? as u8);
    u32v(&mut out, n(g, "Created")?);
    u32v(&mut out, n(g, "Tier")?);
    u32v(
        &mut out,
        (n(g, "Tier")? * 10).min(
            1 + GOALS
                .iter()
                .filter(|goal| n(g, "Xp").is_ok_and(|xp| xp >= **goal))
                .count() as i64,
        ),
    );
    out.extend((n(g, "Xp")? as u64).to_le_bytes());
    u32v(&mut out, 0);
    u32v(&mut out, n(g, "Funds")?);
    u32v(&mut out, n(g, "Crystals")?);
    out.push(0);
    Ok(out)
}
fn circle(c: &Value, v: &GuildView) -> Result<Vec<u8>, StoreError> {
    let mut out = Vec::new();
    u32v(&mut out, n(c, "Id")?);
    u32v(&mut out, 0);
    out.extend([0, 0, 255, u8::from(!s(c, "Password")?.is_empty())]);
    fixed(&mut out, s(c, "Name")?, 30, true)?;
    fixed(&mut out, s(c, "Description")?, 51, true)?;
    fixed(
        &mut out,
        v.members
            .iter()
            .find(|r| n(c, "Leader") == Ok(i64::from(r.id)))
            .map_or("", |r| r.name.as_str()),
        31,
        true,
    )?;
    u32v(&mut out, n(c, "Leader")?);
    out.extend([99, 0, 0, 0]);
    Ok(out)
}
fn circle_changed(c: &Value, v: &GuildView, action: u32) -> Result<EntryPacket, StoreError> {
    let mut out = action.to_le_bytes().to_vec();
    out.extend(circle(c, v)?);
    Ok(p(1908, out))
}
fn member_changed(
    id: i64,
    actor: i64,
    v: &GuildView,
    action: u32,
) -> Result<EntryPacket, StoreError> {
    let mut out = Vec::new();
    u32v(&mut out, id);
    out.extend([0; 2]);
    u32v(&mut out, actor);
    out.push(99);
    out.extend(action.to_le_bytes());
    fixed(
        &mut out,
        v.members
            .iter()
            .find(|r| i64::from(r.id) == actor)
            .map_or("", |r| r.name.as_str()),
        30,
        true,
    )?;
    Ok(p(1909, out))
}
fn ids(c: &Value) -> Result<Vec<i64>, StoreError> {
    list(&c["Members"])?
        .iter()
        .map(|id| id.as_i64().ok_or_else(invalid))
        .collect()
}
pub(crate) fn login(
    before: &CharacterRecord,
    after: &CharacterRecord,
    v: &GuildView,
    pending: Vec<u8>,
    message: &str,
    now: i64,
    runtime: &GuildRuntime,
) -> Result<Vec<EntryPacket>, StoreError> {
    let mut out = vec![p(308, pending)];
    let old = inventory::rows_at(&before.state()?, now)?;
    let new = inventory::rows_at(&after.state()?, now)?;
    let old_craft = crate::craft::NativeCraftView::read(&before.state()?)?;
    let new_craft = crate::craft::NativeCraftView::read(&after.state()?)?;
    let slots = old
        .iter()
        .chain(&new)
        .map(|(slot, _, _)| *slot)
        .collect::<BTreeSet<_>>();
    for slot in slots {
        let a = old.iter().find(|(sl, _, _)| *sl == slot);
        let b = new.iter().find(|(sl, _, _)| *sl == slot);
        if a == b && (before == after || !new_craft.changed_from(&old_craft, slot)) {
            continue;
        }
        let mut attributes = [0; 143];
        let state = after.state()?;
        inventory::apply_seal(&mut attributes, &state, slot);
        let template = b.map_or(u32::MAX, |(_, id, _)| *id as u32);
        let maximum = crate::repair_catalog::max_durability(template)?;
        let current = state
            .get("durability")
            .and_then(|v| v.get(slot.to_string()))
            .and_then(Value::as_i64)
            .filter(|n| (0..=i64::from(i32::MAX)).contains(n))
            .unwrap_or(i64::from(maximum))
            .min(i64::from(maximum)) as u16;
        attributes[1..3].copy_from_slice(&current.to_le_bytes());
        let mut delta = vec![0, 1, 0];
        delta.extend(
            dof100_wire::InventoryRow153 {
                slot: slot as u16,
                template,
                quantity: b.map_or(0, |(_, _, count)| *count as u32),
                attributes,
            }
            .encode(),
        );
        crate::craft::NativeCraftView::read(&state)?.project_packet(0, 14, &mut delta)?;
        out.push(p(14, delta));
    }
    let g = &v.group;
    let e = &g["Extension"];
    let mut entered = Vec::new();
    u32v(&mut entered, n(g, "Id")?);
    u32v(&mut entered, i64::from(v.character));
    text(&mut entered, s(g, "Name")?, 30)?;
    text(&mut entered, &after.name, 30)?;
    out.push(p(58, entered));
    let grade = if n(g, "Leader")? == i64::from(v.character) {
        1
    } else {
        e["Grades"]
            .get(v.character.to_string())
            .map_or(Some(4), Value::as_i64)
            .ok_or_else(invalid)?
    };
    out.push(p(127, vec![grade as u8]));
    out.push(p(70, info(v, runtime)?));
    let mut identity = v.character.to_le_bytes().to_vec();
    u32v(&mut identity, n(g, "Id")?);
    text(&mut identity, s(g, "Name")?, usize::MAX)?;
    out.push(p(283, identity));
    let mut facilities = Vec::new();
    for npc in 400001060..=400001067 {
        let f = facility(g, npc)?;
        facilities.extend(npc.to_le_bytes());
        for key in ["Level", "Upgrade", "Contract"] {
            u32v(&mut facilities, n(&f, key)?);
        }
    }
    out.push(p(1819, facilities));
    let specs = benefit_npcs();
    let mut benefits = Vec::new();
    for (owner, slots) in [(0, 40), (i64::from(v.character), 50)] {
        let mut count = 0;
        for b in list(&e["Benefits"])? {
            if n(b, "Character")? != owner || n(b, "Ends")? <= now {
                continue;
            }
            let id = n(b, "Id")?;
            let keep = b["Craft"].as_bool().ok_or_else(invalid)?
                || match specs.get(&id.to_string()) {
                    None => true,
                    Some(npc) => *npc < 400001064 || n(&facility(g, *npc)?, "Contract")? > now,
                };
            if !keep {
                continue;
            }
            u32v(&mut benefits, id);
            benefits.extend((n(b, "Value")? as i16).to_le_bytes());
            benefits.extend([0; 2]);
            u32v(&mut benefits, n(b, "Ends")?);
            count += 1;
            if count == slots {
                break;
            }
        }
        benefits.resize(benefits.len() + (slots - count) * 12, 0);
    }
    out.push(p(1821, benefits));
    let mut trainer = match e["Trainer"].get(v.character.to_string()) {
        Some(t) => STANDARD
            .decode(t.as_str().ok_or_else(invalid)?)
            .map_err(|_| invalid())?,
        None => vec![0; 16],
    };
    if n(&facility(g, 400001064)?, "Contract")? <= now {
        for state in &mut trainer {
            if *state == 3 {
                *state = 2;
            }
        }
    }
    out.push(p(1822, trainer));
    let empty = json!({});
    let previous = if runtime.circles.is_null() {
        &empty
    } else {
        &runtime.circles
    };
    let circles = map(&e["Circles"])?;
    for (key, c) in map(previous)? {
        if !circles.contains_key(key) {
            out.push(circle_changed(c, v, 2)?);
        }
    }
    for (key, c) in circles {
        let old = previous.get(key);
        let action = match old {
            None => 1,
            Some(old) if old["Leader"] != c["Leader"] => 3,
            Some(old) if old["Name"] != c["Name"] => 4,
            Some(old) if old["Description"] != c["Description"] => 5,
            Some(old) if old["Password"] != c["Password"] => 6,
            _ => 0,
        };
        if action != 0 {
            out.push(circle_changed(c, v, action)?);
        }
        let old_ids = old.map(ids).transpose()?.unwrap_or_default();
        let new_ids = ids(c)?;
        let mut seen = BTreeSet::new();
        for actor in &new_ids {
            if !old_ids.contains(actor) && seen.insert(*actor) {
                out.push(member_changed(n(c, "Id")?, *actor, v, 7)?);
            }
        }
        let mut seen = BTreeSet::new();
        for actor in old_ids {
            if !new_ids.contains(&actor) && seen.insert(actor) {
                out.push(member_changed(n(c, "Id")?, actor, v, 8)?);
            }
        }
    }
    let mut sorted = circles.values().collect::<Vec<_>>();
    sorted.sort_by_key(|c| n(c, "Id").unwrap_or(0));
    let mut groups = Vec::new();
    for c in sorted.into_iter().take(10) {
        groups.extend(circle(c, v)?);
    }
    groups.resize(1320, 0);
    out.push(p(1912, groups));
    let mut members = Vec::new();
    let mut count = 0u32;
    for c in circles.values() {
        for actor in ids(c)? {
            if count >= 1000 {
                break;
            }
            if v.members.iter().any(|r| i64::from(r.id) == actor) {
                u32v(&mut members, n(c, "Id")?);
                u32v(&mut members, actor);
                members.extend([99, 0, 0, 0]);
                count += 1;
            }
        }
    }
    members.resize(12000, 0);
    let mut body = count.to_le_bytes().to_vec();
    body.extend(members);
    out.push(p(1914, body));
    if !message.is_empty() {
        out.push(activity(message)?);
    }
    if n(&v.self_member, "Due")? > 0
        || (n(&v.self_member, "Monthly")? >= 1100
            && n(&v.self_member, "ClaimedMonth")? < n(&v.self_member, "Month")?)
    {
        out.push(activity("公会 · 有奖励待领，在城镇输入“公会领奖”。")?);
    }
    if !s(g, "Notice")?.is_empty() {
        out.push(activity(&format!("公会公告 · {}", s(g, "Notice")?))?);
    }
    Ok(out)
}

/// Source GuildCommand(Create): wallet, creation identity, then the shared
/// guild show packet sequence (never login or pending-application packets).
pub(crate) fn created(
    row: &CharacterRecord,
    view: &GuildView,
    now: i64,
    runtime: &GuildRuntime,
) -> Result<Vec<EntryPacket>, StoreError> {
    let gold = row
        .state()?
        .get("gold")
        .and_then(Value::as_u64)
        .ok_or_else(invalid)?;
    let mut wallet = vec![0; 156];
    wallet[1] = 1;
    wallet[9..13].copy_from_slice(&(gold as u32).to_le_bytes());
    let mut body = Vec::new();
    u32v(&mut body, n(&view.group, "Id")?);
    text(&mut body, s(&view.group, "Name")?, 30)?;
    let mut out = vec![p(14, wallet), p(71, body)];
    out.extend(
        login(row, row, view, Vec::new(), "", now, runtime)?
            .into_iter()
            .filter(|packet| !matches!(packet.opcode, 308 | 58 | 488)),
    );
    Ok(out)
}

/// Source GuildShow, without the separate login/entry/rank receipts.
/// Pure local packet projection for source same-account direct membership.
/// The role is unchanged; unlike the login service, this never writes or
/// performs contribution, reward, or inventory transactions.
pub(crate) fn account_join_show(
    row: &CharacterRecord,
    view: &GuildView,
    now: i64,
    runtime: &GuildRuntime,
) -> Result<Vec<EntryPacket>, StoreError> {
    Ok(login(row, row, view, Vec::new(), "", now, runtime)?
        .into_iter()
        .filter(|packet| {
            matches!(
                packet.opcode,
                58 | 127 | 70 | 283 | 1819 | 1821 | 1822 | 1908 | 1909 | 1912 | 1914
            )
        })
        .collect())
}

/// Pure source hall extension display. Restrict output to the existing
/// identity/facility/benefit/trainer/circle view fields; no reward packets.
pub(crate) fn hall_readonly_show(
    row: &CharacterRecord,
    view: &GuildView,
    now: i64,
    runtime: &GuildRuntime,
) -> Result<Vec<EntryPacket>, StoreError> {
    Ok(login(row, row, view, Vec::new(), "", now, runtime)?
        .into_iter()
        .filter(|packet| {
            matches!(
                packet.opcode,
                283 | 1819 | 1821 | 1822 | 1908 | 1909 | 1912 | 1914
            )
        })
        .collect())
}

pub(crate) fn application_show(
    row: &CharacterRecord,
    view: &GuildView,
    now: i64,
    runtime: &GuildRuntime,
) -> Result<Vec<EntryPacket>, StoreError> {
    Ok(login(row, row, view, Vec::new(), "", now, runtime)?
        .into_iter()
        .filter(|packet| !matches!(packet.opcode, 308 | 58 | 127 | 488))
        .collect())
}

pub(crate) fn management_show(
    row: &CharacterRecord,
    view: &GuildView,
    now: i64,
    runtime: &GuildRuntime,
    rank: bool,
) -> Result<Vec<EntryPacket>, StoreError> {
    Ok(login(row, row, view, Vec::new(), "", now, runtime)?
        .into_iter()
        .filter(|p| !matches!(p.opcode, 308 | 58 | 488) && (rank || p.opcode != 127))
        .collect())
}

const PANEL_GROUP: u8 = 99;
const PANEL_CHANNEL: u8 = 14;
fn panel_grade(view: &GuildView, row: &CharacterRecord) -> Result<u8, StoreError> {
    if i64::from(row.id) == n(&view.group, "Leader")? {
        return Ok(1);
    }
    let grade = view.group["Extension"]["Grades"]
        .get(row.id.to_string())
        .map_or(Some(4), Value::as_u64)
        .ok_or_else(invalid)?;
    u8::try_from(grade).map_err(|_| invalid())
}
pub(crate) fn member_pages(
    panel: &crate::guild::application::MemberPanel,
    reference: u32,
    runtime: &GuildRuntime,
) -> Result<Vec<EntryPacket>, StoreError> {
    let view = &panel.view;
    let mut representatives: BTreeMap<&str, u16> = BTreeMap::new();
    for row in &view.members {
        representatives
            .entry(&row.account_id)
            .and_modify(|id| *id = (*id).min(row.id))
            .or_insert(row.id);
    }
    let mut pages = Vec::new();
    for (index, rows) in view.members.chunks(64).enumerate() {
        let mut out = vec![1];
        u32v(&mut out, n(&view.group, "Id")?);
        if index == 0 {
            text(&mut out, s(&view.group, "Name")?, 30)?;
            out.extend((view.members.len() as u16).to_le_bytes());
        }
        out.extend((rows.len() as u16).to_le_bytes());
        for (row, member) in rows.iter().zip(&panel.members[index * 64..]) {
            let live = runtime.online.contains(&row.id);
            u32v(&mut out, i64::from(row.id));
            text(&mut out, &row.name, 30)?;
            text(&mut out, s(member, "Memo")?, 30)?;
            out.extend(u16::from(row.level).to_le_bytes());
            out.extend([
                row.job,
                crate::skills::normalized_grow(row)?,
                PANEL_GROUP,
                0,
                if live { PANEL_CHANNEL } else { 255 },
                0,
                0,
                panel_grade(view, row)?,
            ]);
            u32v(&mut out, 0);
            let representative = representatives[row.account_id.as_str()];
            u32v(&mut out, i64::from(representative));
            out.push(u8::from(row.id == representative));
            text(&mut out, "", 30)?;
            out.extend([u8::from(!live), PANEL_GROUP, 0, 0]);
            u32v(&mut out, n(member, "Points")?);
            u32v(&mut out, 0);
            u32v(&mut out, n(member, "Total")?.clamp(0, i64::from(u32::MAX)));
            out.extend([0, 0]);
        }
        out.extend(reference.to_le_bytes());
        pages.push(EntryPacket {
            class: 1,
            opcode: if index == 0 { 140 } else { 141 },
            body: out,
            compressed: false,
        });
    }
    Ok(pages)
}
pub(crate) fn members_legacy(
    panel: &crate::guild::application::MemberPanel,
    opcode: u16,
    runtime: &GuildRuntime,
) -> Result<Vec<u8>, StoreError> {
    let view = &panel.view;
    let mut out = vec![1];
    u32v(&mut out, n(&view.group, "Id")?);
    if matches!(opcode, 1447 | 1448) {
        if opcode == 1447 {
            out.extend((view.members.len() as u16).to_le_bytes());
            out.extend((view.members.len() as u16).to_le_bytes());
            for row in &view.members {
                out.push(PANEL_GROUP);
                text(&mut out, &row.name, 49)?;
                out.extend([
                    panel_grade(view, row)?,
                    row.level,
                    u8::from(runtime.online.contains(&row.id)),
                ]);
            }
        } else {
            out.extend([0, 0]);
        }
        return Ok(out);
    }
    let first = opcode == 67;
    if first {
        text(&mut out, s(&view.group, "Name")?, 30)?;
        out.extend((view.members.len() as u16).to_le_bytes());
    }
    out.extend((if first { view.members.len() as u16 } else { 0 }).to_le_bytes());
    if first {
        for (row, member) in view.members.iter().zip(&panel.members) {
            let live = runtime.online.contains(&row.id);
            let online_id = if live { row.id } else { 0 };
            u32v(&mut out, i64::from(row.id));
            text(&mut out, &row.name, 30)?;
            text(&mut out, "", 20)?;
            out.extend(online_id.to_le_bytes());
            out.extend([
                row.job,
                crate::skills::normalized_grow(row)?,
                row.level,
                u8::from(live),
                if live { PANEL_CHANNEL } else { 255 },
                panel_grade(view, row)?,
                u8::from(live),
                PANEL_GROUP,
            ]);
            u32v(&mut out, n(member, "Points")?);
            u32v(&mut out, n(member, "Monthly")?);
            out.push(0);
            text(&mut out, s(member, "Memo")?, 30)?;
            out.extend([0, PANEL_GROUP, 0, u8::from(live)]);
            out.extend([0; 14]);
        }
    }
    if opcode == 141 {
        u32v(&mut out, 0);
    }
    Ok(out)
}

pub(crate) fn circle_info(view: &GuildView, id: u32) -> Result<Vec<u8>, StoreError> {
    let mut out = vec![1];
    let Some(circle) = view.group["Extension"]["Circles"].get(id.to_string()) else {
        u32v(&mut out, 1);
        out.extend([0; 91]);
        return Ok(out);
    };
    u32v(&mut out, 0);
    u32v(&mut out, n(circle, "Id")?);
    // Source discloses only the private-group indicator, not the access code.
    out.push(u8::from(!s(circle, "Password")?.is_empty()));
    fixed(&mut out, s(circle, "Name")?, 30, true)?;
    fixed(&mut out, s(circle, "Description")?, 51, true)?;
    u32v(&mut out, n(circle, "Leader")?);
    out.push(99);
    Ok(out)
}
pub(crate) fn envelope_list(
    panel: &crate::guild::application::EnvelopeView,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let view = &panel.view;
    let mut rows = Vec::new();
    for envelope in list(&view.group["Extension"]["Envelopes"])? {
        let ends = n(envelope, "Ends")?;
        if ends.checked_add(86_400).ok_or_else(invalid)? > now {
            rows.push(envelope);
            if rows.len() == 500 {
                break;
            }
        }
    }
    let mut out = vec![1];
    out.extend((view.members.len() as u16).to_le_bytes());
    out.extend(panel.spent.to_le_bytes());
    out.extend(panel.taken.to_le_bytes());
    out.extend((rows.len() as u32).to_le_bytes());
    for row in rows {
        let shares = u8::try_from(n(row, "Shares")?).map_err(|_| invalid())?;
        let taken = u8::try_from(list(&row["Takes"])?.len()).map_err(|_| invalid())?;
        let remaining = shares.checked_sub(taken).ok_or_else(invalid)?;
        u32v(&mut out, n(row, "Id")?);
        u32v(&mut out, n(row, "Item")?);
        fixed(&mut out, s(row, "Sender")?, 30, true)?;
        out.push(remaining);
        out.push(u8::from(n(row, "Ends")? <= now || remaining == 0));
        u32v(&mut out, n(row, "Ends")?);
    }
    Ok(out)
}
pub(crate) fn envelope_history(view: &GuildView, id: u32) -> Result<Vec<u8>, StoreError> {
    let mut out = vec![1];
    let Some(envelope) = list(&view.group["Extension"]["Envelopes"])?
        .iter()
        .find(|row| n(row, "Id") == Ok(i64::from(id)))
    else {
        out.extend([0; 4]);
        return Ok(out);
    };
    let takes = list(&envelope["Takes"])?;
    out.extend((takes.len() as u32).to_le_bytes());
    for (index, take) in takes.iter().enumerate() {
        out.push(u8::try_from(index + 1).map_err(|_| invalid())?);
        // Only the display name and the previously persisted amount are visible.
        fixed(&mut out, s(take, "Name")?, 30, true)?;
        u32v(&mut out, n(take, "Amount")?);
        out.push(0);
    }
    Ok(out)
}
