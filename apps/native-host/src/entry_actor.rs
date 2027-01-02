//! Live-record actor projections. Literal templates are the same input data
//! used by current C# dev; identities, skills, stats and wear come from SQL.
use crate::{
    avatar_inventory,
    craft::{NativeCraftView, growth_expired},
    inventory::apply_seal,
    pet_inventory,
    repair_catalog::max_durability,
    store::{CharacterRecord, StoreError},
};
use dof100_domain::{
    native_encoded_name::{VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile},
    native_fixed_skill_display::{ObservedLearnedSkillRow, display_observed_skill},
};
use dof100_wire::NativeOriginalBaseStats;
use serde_json::Value;
use std::collections::BTreeMap;

const SCENE: &[u8] = include_bytes!("../resources/native-entry/TownUserInfo637.bin");
const DUNGEON_SCENE: &[u8] = include_bytes!("../resources/native-entry/DungeonOp2_637.bin");
const TOWN: &[u8] = include_bytes!("../resources/native-entry/TownUserInfo549.bin");
const SELECTED: &[u8] = include_bytes!("../resources/native-entry/DungeonOp2_549.bin");

pub struct ActorContext<'a> {
    pub region: u8,
    pub channel: u8,
    pub adventure_name: &'a str,
    pub adventure_level: u8,
    pub has_room: bool,
    pub black_diamond: bool,
    pub skill_contract: bool,
    pub speech_standing: i32,
    pub guild_id: u32,
    pub guild_group: u32,
}
fn number(state: &Value, key: &str, default: i64) -> Result<i64, StoreError> {
    state
        .get(key)
        .map_or(Some(default), Value::as_i64)
        .ok_or(StoreError::InvalidRecord)
}
fn grow(row: &CharacterRecord, state: &Value) -> Result<u8, StoreError> {
    let mut value =
        u8::try_from(number(state, "grow_type", 0)?).map_err(|_| StoreError::InvalidRecord)?;
    if matches!(row.job, 9 | 10) && value & 15 == 1 {
        value &= 0xf0;
    }
    Ok(value)
}
fn plain_state(row: &CharacterRecord) -> Result<Value, StoreError> {
    let state = row.state()?;
    // Avatar, dye, pet and ordinary seal records use their native layouts.
    // Remaining appearance systems need their codecs before admission;
    // never discard their saved actor fields.
    if !crate::skins::known_role_choices(&state) {
        return Err(StoreError::InvalidRecord);
    }
    for key in ["talismans", "worn_talismans", "avatar_tints"] {
        if let Some(value) = state.get(key) {
            if !value.is_null()
                && !value.as_object().is_some_and(|v| v.is_empty())
                && !value.as_array().is_some_and(|v| v.is_empty())
            {
                return Err(StoreError::InvalidRecord);
            }
        }
    }
    Ok(state)
}
pub(crate) fn equipment(state: &Value, now: i64) -> Result<Vec<(u8, u32)>, StoreError> {
    let mut rows = Vec::new();
    for raw in state
        .get("equipment")
        .and_then(Value::as_array)
        .ok_or(StoreError::InvalidRecord)?
    {
        let raw = raw
            .as_array()
            .filter(|r| r.len() == 2)
            .ok_or(StoreError::InvalidRecord)?;
        let slot = raw[0]
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .ok_or(StoreError::InvalidRecord)?;
        let item = raw[1]
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .filter(|&v| v > 0)
            .ok_or(StoreError::InvalidRecord)?;
        if growth_expired(state, 65536 + i32::from(slot), i64::from(item), now) {
            continue;
        }
        if slot == 32 && crate::medal_rune::MedalRuneCatalog::pinned()?.hidden(i64::from(item)) {
            continue;
        }
        if rows.iter().any(|&(old, _)| old == slot) {
            return Err(StoreError::InvalidRecord);
        }
        rows.push((slot, item));
    }
    rows.sort_by_key(|&(slot, _)| slot);
    Ok(rows)
}
fn actor_slot(slot: u8) -> u8 {
    match slot {
        11 => 12,
        12 => 15,
        13 => 14,
        14 => 18,
        15 => 16,
        16 => 17,
        17 => 13,
        18 => 22,
        19 => 23,
        20 => 25,
        21 => 19,
        22 => 20,
        23 => 21,
        24 => 11,
        25 => 24,
        _ => slot,
    }
}
fn codec() -> Result<VerifiedNativeNameProfile, StoreError> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| StoreError::InvalidRecord)
}

// Existing timed name decoration only. This reader never buys, renews,
// consumes, or establishes a decoration. The exact source card directory is
// CharStore.AppearanceShop.cs::NameTagCard.
fn name_tag_fields(state: &Value) -> Option<(u32, u32)> {
    let object = state.get("name_tag")?.as_object()?;
    let item = u32::try_from(object.get("item")?.as_u64()?).ok()?;
    let until = u32::try_from(object.get("until")?.as_u64()?).ok()?;
    if !matches!(
        item,
        2681313..=2681321 | 2747068 | 2747069 | 2747131 | 2747132 | 2747330 | 2747331
            | 2747543..=2747546 | 2747693..=2747696 | 100330498..=100330501
    ) {
        return None;
    }
    Some((item, until))
}

// Only a known existing two-field source archive is newly admitted.
// Expired archives retain their original state, not a visible decoration.
pub(crate) fn valid_name_tag_archive(state: &Value) -> bool {
    state.get("name_tag").is_none_or(|value| {
        value.as_object().is_some_and(|object| object.len() == 2)
            && name_tag_fields(state).is_some()
    })
}

fn write_name_tag(bytes: &mut [u8], state: &Value, now: i64) {
    let Some((item, until)) = name_tag_fields(state).filter(|&(_, end)| i64::from(end) > now)
    else {
        return;
    };
    if bytes.len() == 8 {
        bytes[..4].copy_from_slice(&item.to_le_bytes());
        bytes[4..].copy_from_slice(&until.to_le_bytes());
    }
}

pub fn scene_actor(
    row: &CharacterRecord,
    context: &ActorContext<'_>,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    scene_from_template(row, context, SCENE, now)
}
pub fn dungeon_scene_actor(
    row: &CharacterRecord,
    context: &ActorContext<'_>,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    scene_from_template(row, context, DUNGEON_SCENE, now)
}
fn scene_from_template(
    row: &CharacterRecord,
    context: &ActorContext<'_>,
    template: &[u8],
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let state = plain_state(row)?;
    let mut body = template.to_vec();
    body[3] = context.region;
    body[4] = context.channel;
    body[15] = 0;
    body[145..147].copy_from_slice(&row.id.to_le_bytes());
    body[155] = row.job;
    body[156] = grow(row, &state)?;
    body[157] = row.level;
    body[55..72].fill(0);
    let mut team = codec()?
        .encode_text(context.adventure_name)
        .map_err(|_| StoreError::InvalidRecord)?;
    if team.len() > 16 {
        return Err(StoreError::InvalidRecord);
    }
    body[55..55 + team.len()].copy_from_slice(&team);
    team.clear();
    body[95..99].fill(0);
    body[103] = 0;
    body[125..129].copy_from_slice(&crate::skins::weapon_choice(row, &state)?.to_le_bytes());
    let (action, kind) =
        crate::town_beast::appearance(row, None, false, now).unwrap_or((0, u8::MAX));
    body[136] = action;
    body[137] = kind;
    body[536..540].copy_from_slice(&context.guild_id.to_le_bytes());
    body[540..544].copy_from_slice(&context.guild_group.to_le_bytes());
    body[554] = u8::from(context.has_room);
    body[555] = u8::from(context.black_diamond);
    body[556..560].copy_from_slice(&context.speech_standing.to_le_bytes());
    if let Some(expert) = state.get("expert_job") {
        body[577] =
            u8::try_from(number(expert, "id", 0)?).map_err(|_| StoreError::InvalidRecord)?;
        body[578..582].copy_from_slice(
            &i32::try_from(number(expert, "exp", 0)?)
                .map_err(|_| StoreError::InvalidRecord)?
                .to_le_bytes(),
        );
    } else {
        body[577..582].fill(0);
    }
    let mood = dof100_domain::native_basic_mood_display::observe_basic_mood_display(
        state
            .get("mood_id")
            .and_then(Value::as_u64)
            .and_then(|raw| i32::try_from(raw).ok()),
    )
    // The original current actor reader explicitly falls back to zero;
    // unknown raw data must not become a nonzero visual mood.
    .map_or(0, |observed| observed.display_id);
    body[617..619].copy_from_slice(&mood.to_le_bytes());
    // Original scene tag is written before any variable appearance row.
    if body.len() == 637 && body[160] == 14 {
        write_name_tag(&mut body[519..527], &state, now);
    }
    let worn = equipment(&state, now)?;
    if let Some((_, item)) = worn.iter().find(|&&(slot, _)| slot == 17) {
        body[487..491].copy_from_slice(&item.to_le_bytes());
    }
    let mut avatars = BTreeMap::new();
    for &(internal, item) in &worn {
        if internal <= 11 || matches!(internal, 17 | 24) {
            avatars.insert(actor_slot(internal), item);
        }
    }
    for a in avatar_inventory::read_worn(&state) {
        if (0..=11).contains(&a.slot) && a.item < i64::from(u32::MAX) {
            avatars.insert(a.slot as u8, a.item as u32);
        }
    }
    for slot in 0..14u8 {
        let item = avatars.get(&slot).copied().unwrap_or(u32::MAX);
        let offset = 162 + usize::from(slot) * 25;
        body[offset..offset + 4].copy_from_slice(&item.to_le_bytes());
    }
    crate::clone_visual::overlay_summary(row, &avatars, &mut body)?;
    if let Some(&aura) = avatars.get(&9).filter(|&&item| item > 0 && item < u32::MAX) {
        body[161 + 9 * 25 + 12..161 + 9 * 25 + 16].copy_from_slice(&aura.to_le_bytes());
        body.splice(161 + 9 * 25 + 20..161 + 9 * 25 + 20, [0; 4]);
    }
    pet_inventory::scene(&mut body, &pet_inventory::read_pets(row)?)?;
    avatar_inventory::color_scene(&mut body, &state)?;
    // Rename the variable field last, as in FillActorName. No fixed-width
    // truncation or sample identity can survive this expansion.
    stored_actor_name(&body, &row.name)
}

/// Original FillActorName display field; creation and rename admission are separate.
pub fn stored_actor_name(body: &[u8], stored_name: &str) -> Result<Vec<u8>, StoreError> {
    if body.len() < 151 {
        return Err(StoreError::InvalidRecord);
    }
    let name = codec()?
        .encode_text(stored_name)
        .map_err(|_| StoreError::InvalidRecord)?;
    if name.is_empty() || name.len() > 128 {
        return Err(StoreError::InvalidRecord);
    }
    let old = u32::from_le_bytes(
        body[147..151]
            .try_into()
            .map_err(|_| StoreError::InvalidRecord)?,
    ) as usize;
    if old > 128 || old > body.len() - 151 {
        return Err(StoreError::InvalidRecord);
    }
    let mut renamed = body[..147].to_vec();
    renamed.extend((name.len() as u32).to_le_bytes());
    renamed.extend(name);
    renamed.extend(&body[151 + old..]);
    Ok(renamed)
}

pub fn detailed_actor(
    row: &CharacterRecord,
    context: &ActorContext<'_>,
    town: bool,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    detailed_from_template(row, context, if town { TOWN } else { SELECTED }, town, now)
}
pub fn dungeon_detailed_actor(
    row: &CharacterRecord,
    context: &ActorContext<'_>,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    detailed_from_template(row, context, SELECTED, true, now)
}
fn detailed_from_template(
    row: &CharacterRecord,
    context: &ActorContext<'_>,
    template: &[u8],
    wear: bool,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    detailed_source_profile(row, context, template, wear, wear, now)
}
/// Source SelectedActorProfile has equipment on the selected template, without
/// the later town pet/rune/tint/name-decoration injections.
pub fn selected_equipment_actor(
    row: &CharacterRecord,
    context: &ActorContext<'_>,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    detailed_source_profile(row, context, SELECTED, true, false, now)
}
fn detailed_source_profile(
    row: &CharacterRecord,
    context: &ActorContext<'_>,
    template: &[u8],
    wear: bool,
    extras: bool,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    let state = if wear && !extras {
        row.state()?
    } else {
        plain_state(row)?
    };
    let grow = grow(row, &state)?;
    let worn = if wear {
        equipment(&state, now)?
    } else {
        Vec::new()
    };
    if worn.len() > 255 {
        return Err(StoreError::InvalidRecord);
    }
    let pets = if extras {
        pet_inventory::actor_rows(&pet_inventory::read_pets(row)?)?
    } else {
        Vec::new()
    };
    let (talismans, runes) = if extras {
        crate::medal_rune::actor_rows_and_runes(&state)?
    } else {
        (Vec::new(), vec![0])
    };
    let mut body = template[..133].to_vec();
    body.push(
        u8::try_from(worn.len() + pets.len() + talismans.len())
            .map_err(|_| StoreError::InvalidRecord)?,
    );
    let avatars = avatar_inventory::read_worn(&state);
    let colors = if extras {
        avatar_inventory::tints(&state)?
    } else {
        Default::default()
    };
    let craft = NativeCraftView::read(&state)?;
    for (slot, item) in worn {
        if slot <= 10 || slot == 24 {
            let a = avatars.iter().find(|a| a.slot == i32::from(slot));
            let mut record = avatar_inventory::actor_row(
                actor_slot(slot),
                item,
                a.map_or(3, |a| a.period),
                a.map_or(0, |a| a.started),
                a.map_or(0, |a| a.ability),
                now,
            )?;
            let link = crate::clone_visual::actor_link_offset();
            record[link..link + 4]
                .copy_from_slice(&crate::clone_visual::detailed_link(row, slot, item)?);
            if extras {
                avatar_inventory::color_actor(&mut record, &colors);
            }
            body.extend(record);
            continue;
        }
        if slot > 25 && slot != 32 {
            return Err(StoreError::InvalidRecord);
        }
        let maximum = max_durability(item)?;
        let at = if slot == 15 {
            364
        } else if matches!(slot, 11 | 25) {
            134
        } else {
            249
        };
        let mut record = template[at..at + 115].to_vec();
        record[0] = actor_slot(slot);
        record[1..5].copy_from_slice(&item.to_le_bytes());
        record[10..12].fill(0);
        // Source Mode1Dynamic receives CharStore.GetDurability, the same
        // dictionary projection used for the other ordinary item displays.
        let current = crate::personal_cargo::durability_at(&state, 65536 + i32::from(slot))
            .unwrap_or(i32::from(maximum));
        record[10..12]
            .copy_from_slice(&(current.clamp(0, i32::from(maximum)) as u16).to_le_bytes());
        if slot == 32 {
            record[61..69].fill(0);
            if let Some(c) = craft
                .states
                .get(&65568)
                .filter(|c| c.item == i64::from(item))
            {
                if let Some(bytes) = crate::medal_rune::display_hex8(&c.gems) {
                    record[61..69].copy_from_slice(&bytes);
                }
            }
        }
        craft.apply_actor(&mut record, 65536 + i32::from(slot), item)?;
        let mut attributes = [0; 143];
        let sealed = slot != 32
            && (apply_seal(&mut attributes, &state, 65536 + i32::from(slot))
                || apply_seal(&mut attributes, &state, i32::from(slot)));
        if sealed {
            let count = attributes[61] as usize;
            let mut expanded = record[..38].to_vec();
            expanded.push(count as u8);
            for i in 0..count {
                expanded.extend([attributes[62 + i], attributes[65 + i], attributes[68 + i]]);
            }
            expanded.extend([0, 255]);
            expanded.extend(&record[39..]);
            craft.insert_emblems(&mut expanded, 65536 + i32::from(slot));
            body.extend(expanded);
        } else {
            craft.insert_emblems(&mut record, 65536 + i32::from(slot));
            body.extend(record);
        }
    }
    for pet in pets {
        body.extend(pet);
    }
    for talisman in talismans {
        body.extend(talisman);
    }
    // Source Mode1 writes to the fixed suffix before inserting rune rows.
    // The initial selection profile deliberately omits the name decoration.
    let mut suffix = template[479..505].to_vec();
    if extras && template[0] == 1 && suffix[4] == 0 && suffix[5] == 0 && suffix[8] == 0 {
        write_name_tag(&mut suffix[9..17], &state, now);
    }
    body.extend(&suffix[..4]);
    body.extend(runes);
    body.extend(&suffix[5..]);
    let mut skills = BTreeMap::new();
    for raw in state
        .get("skills")
        .and_then(Value::as_array)
        .ok_or(StoreError::InvalidRecord)?
    {
        let cells = raw
            .as_array()
            .filter(|v| v.len() == 3)
            .ok_or(StoreError::InvalidRecord)?;
        let skill = cells[0]
            .as_u64()
            .and_then(|v| u16::try_from(v).ok())
            .ok_or(StoreError::InvalidRecord)?;
        let rank = cells[1]
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .ok_or(StoreError::InvalidRecord)?;
        let slot = cells[2]
            .as_u64()
            .and_then(|v| u8::try_from(v).ok())
            .ok_or(StoreError::InvalidRecord)?;
        let row = display_observed_skill(
            row.job,
            grow,
            row.level,
            Some(context.skill_contract),
            ObservedLearnedSkillRow {
                skill,
                learned_rank: rank,
                slot,
            },
        )
        .map_err(|_| StoreError::InvalidRecord)?;
        skills.insert(skill, row.display_rank);
    }
    if skills.len() > 255 {
        return Err(StoreError::InvalidRecord);
    }
    body.push(skills.len() as u8);
    for (skill, rank) in skills {
        body.extend(skill.to_le_bytes());
        body.push(rank);
    }
    let mut tail = [0; 22];
    if (1..=50).contains(&context.adventure_level) {
        tail[11..15].copy_from_slice(&u32::from(context.adventure_level).to_le_bytes());
    }
    body.extend(tail);
    body[3] = context.region;
    body[4] = context.channel;
    body[26..28].copy_from_slice(&row.id.to_le_bytes());
    let exp = row.effective_experience()?;
    body[28..36].copy_from_slice(
        &(if row.level >= 100 {
            5_317_313_722u64
        } else {
            exp
        })
        .to_le_bytes(),
    );
    body[40..132].copy_from_slice(
        // CharacterStats resolves the low career nibble. Awakening is retained
        // in the scene's growth byte, but does not change the numeric base row.
        NativeOriginalBaseStats::new(row.job, row.level, grow & 15)
            .map_err(|_| StoreError::InvalidRecord)?
            .body(),
    );
    body[132] = number(&state, "ex_equip_slot_stat", 0)? as u8;
    Ok(body)
}

#[cfg(test)]
mod actor_durability_display_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ordinary_detailed_actor_uses_original_durability_prefix() {
        // In-memory ordinary display fixture, not a character or item grant.
        let item = 10000u32;
        let maximum = max_durability(item).unwrap();
        assert!(maximum >= 10);
        let context = ActorContext {
            region: 0,
            channel: 0,
            adventure_name: "",
            adventure_level: 1,
            has_room: false,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        let mut row = CharacterRecord {
            id: 1,
            account_id: "actor-durability-fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "Local".into(),
            level: 1,
            job: 0,
            state_json: String::new(),
            other: BTreeMap::new(),
        };
        let mut state = json!({"equipment": [[12, item]], "skills": []});
        row.state_json = state.to_string();
        for town in [true, false] {
            let render = |row: &CharacterRecord| {
                if town {
                    detailed_actor(row, &context, true, 0)
                } else {
                    dungeon_detailed_actor(row, &context, 0)
                }
            };
            let original = row.state_json.clone();
            let baseline = render(&row).unwrap();
            assert_eq!(baseline[133], 1);
            assert_eq!(&baseline[144..146], &maximum.to_le_bytes());
            assert_eq!(row.state_json, original);
            for (durability, expected) in [
                (json!({"65548": 7}), 7),
                (json!({"65548": 7, " +065548 ": 4}), 4),
                (json!({"65548": 7, "9": 1.5, "065548": 2}), 7),
                (json!({"9": 2147483648i64, "65548": 3}), maximum),
                (json!({"65548": 0, "065548": -1, "+65548": null}), 0),
                (json!({}), maximum),
            ] {
                state["durability"] = durability;
                row.state_json = state.to_string();
                let snapshot = row.state_json.clone();
                let actual = render(&row).unwrap();
                let mut only_durability = baseline.clone();
                only_durability[144..146].copy_from_slice(&expected.to_le_bytes());
                assert_eq!(actual, only_durability);
                assert_eq!(row.state_json, snapshot);
            }
        }
    }
}

#[cfg(test)]
mod existing_name_tag_display_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn existing_name_tag_only_changes_original_visible_fields() {
        let context = ActorContext {
            region: 0,
            channel: 0,
            adventure_name: "",
            adventure_level: 1,
            has_room: false,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        let mut row = CharacterRecord {
            id: 1,
            account_id: "display-fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "View".into(),
            level: 1,
            job: 0,
            state_json: json!({"equipment": [], "skills": []}).to_string(),
            other: BTreeMap::new(),
        };
        let render = |row: &CharacterRecord, now| {
            [
                scene_actor(row, &context, now).unwrap(),
                dungeon_scene_actor(row, &context, now).unwrap(),
                detailed_actor(row, &context, false, now).unwrap(),
                detailed_actor(row, &context, true, now).unwrap(),
                dungeon_detailed_actor(row, &context, now).unwrap(),
            ]
        };
        let baseline = render(&row, 100);
        let mut state = row.state().unwrap();
        state["name_tag"] = json!({"item": 2681313, "until": 101});
        row.state_json = state.to_string();
        let original = row.state_json.clone();
        let actual = render(&row, 100);
        let mut expected = baseline.clone();
        let mut tag = 2681313u32.to_le_bytes().to_vec();
        tag.extend(101u32.to_le_bytes());
        for index in [0, 1] {
            expected[index][519..527].copy_from_slice(&tag);
        }
        for index in [3, 4] {
            expected[index][143..151].copy_from_slice(&tag);
        }
        assert_eq!(actual, expected);
        assert_eq!(render(&row, 101), baseline);
        assert_eq!(row.state_json, original);
        assert!(valid_name_tag_archive(&state));

        for value in [
            json!({"item": 1, "until": 101}),
            json!({"item": 2681313, "until": 4294967296u64}),
            json!({"item": 2681313, "until": -1}),
            json!(null),
        ] {
            state["name_tag"] = value;
            row.state_json = state.to_string();
            assert!(!valid_name_tag_archive(&state));
            assert_eq!(render(&row, 100), baseline);
        }
    }
}

#[cfg(test)]
mod existing_basic_mood_reader_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn existing_scene_reader_reuses_basic_mood_and_retains_original_zero_fallback() {
        // Detached local display fixture only; no session, real character,
        // stored selection, mood grant, request, or network operation.
        let context = ActorContext {
            region: 0,
            channel: 0,
            adventure_name: "",
            adventure_level: 1,
            has_room: false,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        let mut row = CharacterRecord {
            id: 1,
            account_id: "mood-display-fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "View".into(),
            level: 1,
            job: 0,
            state_json: json!({"equipment": [], "skills": []}).to_string(),
            other: BTreeMap::new(),
        };
        let render = |row: &CharacterRecord| {
            [
                scene_actor(row, &context, 100).unwrap(),
                dungeon_scene_actor(row, &context, 100).unwrap(),
            ]
        };
        let baseline = render(&row);
        let mut cases: Vec<_> = (0u16..=9).map(|id| (json!(id), id)).collect();
        cases.extend([
            (json!(null), 0),
            (json!(-1), 0),
            (json!(10), 0),
            (json!(u64::MAX), 0),
            (json!("5"), 0),
            (json!(1.5), 0),
            (json!({}), 0),
        ]);
        for (raw, mood) in cases {
            let mut state = row.state().unwrap();
            state["mood_id"] = raw;
            row.state_json = state.to_string();
            let unchanged = row.state_json.clone();
            let actual = render(&row);
            let mut expected = baseline.clone();
            // Both existing 637 templates place mood twenty bytes before
            // the end, after all variable appearance/name fields.
            for display in &mut expected {
                let at = display.len() - 20;
                display[at..at + 2].copy_from_slice(&mood.to_le_bytes());
            }
            assert_eq!(actual, expected);
            assert_eq!(row.state_json, unchanged);
        }
    }
}

#[cfg(test)]
mod actor_medal_socket_display_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn existing_actor_reader_displays_only_source_hex_digits() {
        let item = 100380017u32;
        let context = ActorContext {
            region: 0,
            channel: 0,
            adventure_name: "",
            adventure_level: 1,
            has_room: false,
            black_diamond: false,
            skill_contract: false,
            speech_standing: 0,
            guild_id: 0,
            guild_group: 0,
        };
        let mut state = json!({
            "equipment": [[32, item]],
            "skills": [],
            "equipment_craft": {"65568": {"Item": item, "Gems": ""}}
        });
        let mut row = CharacterRecord {
            id: 1,
            account_id: "medal-socket-display-fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "View".into(),
            level: 1,
            job: 0,
            state_json: state.to_string(),
            other: BTreeMap::new(),
        };
        let valid = [0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89];
        for town in [true, false] {
            let render = |row: &CharacterRecord| {
                if town {
                    detailed_actor(row, &context, true, 0)
                } else {
                    dungeon_detailed_actor(row, &context, 0)
                }
            };
            state["equipment_craft"]["65568"]["Gems"] = json!("");
            row.state_json = state.to_string();
            let baseline = render(&row).unwrap();
            assert_eq!(baseline[133], 1);
            assert_eq!(&baseline[195..203], &[0; 8]);
            for (field, displayed) in [
                ("ABCDEF0123456789", valid),
                ("abcdef0123456789", valid),
                ("+100000000000000", [0; 8]),
                ("ABCDEF012345678", [0; 8]),
                ("ABCDEF01234567890", [0; 8]),
                ("zz00000000000000", [0; 8]),
                ("", [0; 8]),
            ] {
                state["equipment_craft"]["65568"]["Gems"] = json!(field);
                row.state_json = state.to_string();
                let unchanged = row.state_json.clone();
                let mut expected = baseline.clone();
                expected[195..203].copy_from_slice(&displayed);
                assert_eq!(render(&row).unwrap(), expected);
                assert_eq!(row.state_json, unchanged);
            }
        }
    }
}
