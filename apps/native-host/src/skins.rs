//! Native skin catalog/selection views; viewing preserves the saved choices.
use crate::{
    arad_catalog::AradCatalog,
    store::{CharacterRecord, StoreError},
};
#[path = "skin_vouchers.rs"]
pub(crate) mod vouchers;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The account ledger is the original persistent Emotes field; malformed
/// ledgers never grant a face.
pub(crate) fn read_emotes(globals: &Value, account: &str) -> Option<InstantEmotes> {
    let raw = globals
        .get("AdventureAccounts")
        .and_then(|v| v.get(account))
        .and_then(|v| v.get("Emotes"));
    match raw.filter(|v| !v.is_null()) {
        None => Some(InstantEmotes::default()),
        Some(v) => serde_json::from_value::<InstantEmotes>(v.clone())
            .ok()
            .filter(InstantEmotes::valid),
    }
}

use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Deserialize, Serialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct InstantEmotes {
    pub account: Option<Vec<i32>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub vouchers: BTreeMap<i32, i64>,
    pub selected: Option<BTreeMap<i32, Option<Vec<i32>>>>,
}
/// Known source skin categories; category 4 also projects the equipped appearance.
pub(crate) fn known_role_choices(state: &Value) -> bool {
    state.get("skin_choices_cn").is_none_or(|value| {
        value.is_null()
            || value.as_array().is_some_and(|v| v.is_empty())
            || value.as_object().is_some_and(|v| {
                v.keys()
                    .all(|k| matches!(k.as_str(), "0" | "1" | "2" | "3" | "4"))
            })
    })
}
pub struct SkinPacket {
    pub opcode: u16,
    pub body: Vec<u8>,
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn width(kind: u8) -> usize {
    match kind {
        0 => 2,
        1 => 10,
        2 | 4 => 1,
        3 => 4,
        _ => 0,
    }
}
fn request_frame(id: i32) -> bool {
    matches!(id,50000..=50008|440000000..=440000003)
}
impl InstantEmotes {
    pub(crate) fn valid(&self) -> bool {
        self.account.as_ref().is_none_or(|v| {
            v.len() <= usize::from(u16::MAX)
                && v.iter().all(|&id| id > 0)
                && v.iter().collect::<BTreeSet<_>>().len() == v.len()
        }) && self.selected.as_ref().is_none_or(|map| {
            map.values().all(|v| {
                v.as_ref().is_some_and(|ids| {
                    ids.len() == 4
                        && ids.iter().all(|id| {
                            *id == 0 || self.account.as_ref().is_some_and(|a| a.contains(id))
                        })
                })
            })
        })
    }
}
fn weapon_trained(row: &CharacterRecord, state: &Value) -> Result<bool, StoreError> {
    let needed = match row.job {
        0 | 9 => 33,
        11 => 95,
        _ => return Ok(false),
    };
    let raw = state
        .get("skills")
        .and_then(Value::as_array)
        .ok_or_else(invalid)?;
    if raw.is_empty() {
        return Err(invalid());
    }
    let mut rank = 0;
    for raw in raw {
        let Some(cells) = raw.as_array().filter(|v| v.len() == 3) else {
            continue;
        };
        let cells = cells
            .iter()
            .map(|v| v.as_i64().and_then(|n| i32::try_from(n).ok()))
            .collect::<Option<Vec<_>>>();
        if let Some(cells) = cells.filter(|v| v[0] > 0 && v[1] >= 0 && v[2] >= 0)
            && cells[0] == needed
        {
            rank = cells[1];
        }
    }
    Ok(rank > 0)
}
// The original SkinStorage.Warehouse calls WeaponRules.HasWeaponSkill,
// which reads CharStore.GetSkills (including its known starter fallback).
// Only observe precisely missing or empty old lists here. The selection
// command keeps the original strict persisted-skill guard above.
fn weapon_trained_for_display(row: &CharacterRecord, state: &Value) -> Result<bool, StoreError> {
    let needed = match row.job {
        0 | 9 => 33,
        11 => 95,
        _ => return Ok(false),
    };
    if state
        .get("skills")
        .is_none_or(|value| value.as_array().is_some_and(Vec::is_empty))
    {
        return Ok(crate::skills::learned_skills(row)?
            .iter()
            .any(|&(id, rank, _)| id == needed && rank > 0));
    }
    weapon_trained(row, state)
}
fn allowed(kind: u8, id: i32, ids: &[i32]) -> bool {
    id == 0 || id > 0 && ids.contains(&id) && (kind <= 4)
}
fn weapon_quest_skill_allowed(row: &CharacterRecord, item: i32) -> Result<bool, StoreError> {
    let required = match item {
        102030225 | 402030091 | 102030227 => 34,
        106040148 | 106040494 | 106040150 => 91,
        109040035 | 409040106 | 109040037 => 83,
        _ => return Ok(true),
    };
    Ok(crate::skills::learned_skills(row)?
        .iter()
        .any(|&(id, rank, _)| id == required && rank > 0))
}
/// Original selection is limited to the ordinary Town phase. A retained
/// unknown special-run route does not establish appearance authority.
pub(crate) fn ordinary_town(phase: &str, active_route: bool) -> bool {
    phase == "Town" && !active_route
}
pub(crate) fn request_kind(body: &[u8]) -> Option<u8> {
    let kind = i32::from_le_bytes(body.get(..4)?.try_into().ok()?);
    u8::try_from(kind).ok().filter(|kind| width(*kind) > 0)
}
pub(crate) fn validated_choice(
    row: &CharacterRecord,
    catalog: &AradCatalog,
    body: &[u8],
) -> Result<Option<(u8, Vec<i32>)>, StoreError> {
    let Some(kind) = request_kind(body) else {
        return Ok(None);
    };
    let end = 4 + width(kind) * 4;
    if body.len() != 44 || body[end..].iter().any(|&byte| byte != 0) {
        return Ok(None);
    }
    let trained = kind == 4 && weapon_trained(row, &row.state()?)?;
    let list = catalog
        .skins
        .iter()
        .find(|v| {
            v.kind == kind
                && v.job == if matches!(kind, 1 | 4) { row.job } else { 0 }
                && v.trained == trained
        })
        .ok_or_else(invalid)?;
    let ids: Vec<i32> = body[4..end]
        .chunks_exact(4)
        .map(|bytes| i32::from_le_bytes(bytes.try_into().unwrap()))
        .collect();
    if !ids.iter().all(|&id| allowed(kind, id, &list.ids))
        || kind == 0 && (request_frame(ids[0]) || ids[1] != 0 && !request_frame(ids[1]))
        || kind == 4 && !weapon_quest_skill_allowed(row, ids[0])?
    {
        return Ok(None);
    }
    Ok(Some((kind, ids)))
}
pub(crate) fn selection_view(
    row: &CharacterRecord,
    catalog: &AradCatalog,
    old: Option<&InstantEmotes>,
    kind: u8,
) -> Result<Vec<u8>, StoreError> {
    selection_at(row, catalog, old, kind, 0)
}
pub(crate) fn selection_at(
    row: &CharacterRecord,
    catalog: &AradCatalog,
    old: Option<&InstantEmotes>,
    kind: u8,
    now: i64,
) -> Result<Vec<u8>, StoreError> {
    Ok(skin_packets_for(row, catalog, old, kind..=kind, now)?
        .remove(1)
        .body)
}
pub(crate) fn weapon_choice(row: &CharacterRecord, state: &Value) -> Result<i32, StoreError> {
    if state
        .get("skin_choices_cn")
        .and_then(Value::as_object)
        .and_then(|all| all.get("4"))
        .is_none()
    {
        return Ok(0);
    }
    let selected = selection_view(row, AradCatalog::pinned()?, None, 4)?;
    Ok(i32::from_le_bytes(
        selected[1..5].try_into().map_err(|_| invalid())?,
    ))
}
/// Full actor view for an accepted weapon appearance change: original scene
/// fields continue to use the current persisted role and account.
pub(crate) fn weapon_scene(
    snapshot: &crate::store::NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
    guild: (u32, u32),
) -> Result<Vec<u8>, StoreError> {
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, now)?;
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    let context = crate::entry_actor::ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: crate::social_state::standing(
            &snapshot.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: guild.0,
        guild_group: guild.1,
    };
    crate::entry_actor::scene_actor(row, &context, now)
}
pub fn skin_packets(
    row: &CharacterRecord,
    catalog: &AradCatalog,
    old: Option<&InstantEmotes>,
) -> Result<Vec<SkinPacket>, StoreError> {
    skin_packets_for(row, catalog, old, 0..=4, 0)
}
pub(crate) fn skin_packets_for(
    row: &CharacterRecord,
    catalog: &AradCatalog,
    old: Option<&InstantEmotes>,
    kinds: std::ops::RangeInclusive<u8>,
    now: i64,
) -> Result<Vec<SkinPacket>, StoreError> {
    let state = row.state()?;
    let old = old.filter(|v| v.valid());
    let rights = (now > 0 && crate::campaign86::s_profile())
        .then(|| vouchers::Rights::read(&state, old, now));
    let trained = if kinds.contains(&4) {
        weapon_trained_for_display(row, &state)?
    } else {
        false
    };
    let mut result = Vec::with_capacity(10);
    for kind in kinds {
        let list = catalog
            .skins
            .iter()
            .find(|v| {
                v.kind == kind
                    && v.job == if matches!(kind, 1 | 4) { row.job } else { 0 }
                    && v.trained == (kind == 4 && trained)
            })
            .ok_or_else(invalid)?;
        let mut account = Vec::new();
        if kind == 3
            && let Some(old) = old
        {
            let mut seen = BTreeSet::new();
            for &id in old.account.as_deref().unwrap_or(&[]) {
                if id > 0 && list.ids.contains(&id) && seen.insert(id) {
                    account.push(id);
                }
            }
        }
        if let Some(rights) = &rights {
            for &id in &list.ids {
                if rights.view(id).0 && !account.contains(&id) {
                    account.push(id);
                }
            }
        }
        let public = list
            .ids
            .iter()
            .copied()
            .filter(|id| !account.contains(id) && rights.as_ref().is_none_or(|r| r.permits(*id)))
            .collect::<Vec<_>>();
        let mut warehouse = vec![kind];
        warehouse.extend(
            u16::try_from(public.len())
                .map_err(|_| invalid())?
                .to_le_bytes(),
        );
        for id in public {
            warehouse.extend(id.to_le_bytes());
            if kind != 4 {
                warehouse.extend(rights.as_ref().map_or(0, |r| r.view(id).1).to_le_bytes());
            }
        }
        warehouse.extend(
            u16::try_from(account.len())
                .map_err(|_| invalid())?
                .to_le_bytes(),
        );
        for id in account {
            warehouse.extend(id.to_le_bytes());
            warehouse.extend(rights.as_ref().map_or(0, |r| r.view(id).1).to_le_bytes());
        }
        result.push(SkinPacket {
            opcode: 1545,
            body: warehouse,
        });
        let saved = state
            .get("skin_choices_cn")
            .and_then(Value::as_object)
            .and_then(|v| v.get(&kind.to_string()));
        let mut selected = vec![0; width(kind)];
        if let Some(saved) = saved {
            if let Some(raw) = saved.as_array().filter(|v| v.len() == width(kind)) {
                let mut valid = true;
                for (i, value) in raw.iter().enumerate() {
                    let value = value.as_i64().and_then(|v| i32::try_from(v).ok());
                    if kind == 3 {
                        selected[i] = value
                            .filter(|v| *v > 0 && list.ids.contains(v))
                            .unwrap_or(0);
                    } else if let Some(value) = value {
                        selected[i] = value;
                    } else {
                        valid = false;
                        break;
                    }
                }
                if !selected.iter().all(|&id| allowed(kind, id, &list.ids))
                    || kind == 0
                        && (request_frame(selected[0])
                            || selected[1] != 0 && !request_frame(selected[1]))
                    || kind == 4 && !weapon_quest_skill_allowed(row, selected[0])?
                {
                    valid = false;
                }
                if !valid {
                    selected.fill(0);
                }
            }
        } else if kind == 3
            && let Some(old) = old
            && let Some(Some(ids)) = old
                .selected
                .as_ref()
                .and_then(|v| v.get(&i32::from(row.id)))
            && ids.len() == 4
        {
            for (i, &id) in ids.iter().enumerate() {
                selected[i] = if list.ids.contains(&id)
                    && old.account.as_ref().is_some_and(|v| v.contains(&id))
                {
                    id
                } else {
                    0
                };
            }
        }
        if let Some(rights) = &rights {
            for id in &mut selected {
                if !rights.permits(*id) {
                    *id = 0;
                }
            }
        }
        let mut selection = vec![kind];
        if kind == 1 {
            selected.retain(|id| *id != 0);
            selection.extend((selected.len() as u16).to_le_bytes());
        }
        for id in selected {
            selection.extend(id.to_le_bytes());
        }
        result.push(SkinPacket {
            opcode: 1546,
            body: selection,
        });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn row() -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "synthetic-owner".into(),
            slot: 0,
            name: "SkinA".into(),
            level: 50,
            job: 0,
            favorite_slot: 0,
            other: Default::default(),
            state_json: json!({"skills":[[1,1,0]],"test_marker":1}).to_string(),
        }
    }
    #[test]
    #[ignore = "private S profile"]
    fn starter86_s_vouchers_restore_location_and_expire_selected() {
        assert!(crate::campaign86::s_profile());
        let now = 1_800_000_000;
        let mut row = row();
        let mut state = row.state().unwrap();
        let mut old = InstantEmotes::default();
        let cat = AradCatalog::pinned().unwrap();
        let faces = vouchers::find(490009899).unwrap();
        let font = vouchers::find(10160911).unwrap();
        assert_eq!(
            vouchers::grant(faces, &mut state, &mut old, now),
            Some(true)
        );
        assert_eq!(vouchers::grant(font, &mut state, &mut old, now), Some(true));
        state["skin_choices_cn"] = json!({"3":faces.4,"2":[3]});
        row.state_json = state.to_string();
        let reloaded =
            read_emotes(&json!({"AdventureAccounts":{"a":{"Emotes":old}}}), "a").unwrap();
        let frames = skin_packets_for(&row, cat, Some(&reloaded), 2..=3, now).unwrap();
        assert_eq!(frames[1].body, [2, 3, 0, 0, 0]);
        let body = &frames[0].body;
        assert!(
            body[3..]
                .chunks_exact(8)
                .any(|v| v[..4] == 3i32.to_le_bytes()
                    && v[4..] == ((now + 90 * 86400) as u32).to_le_bytes())
        );
        let body = &frames[2].body;
        let at = 3 + 8 * usize::from(u16::from_le_bytes([body[1], body[2]]));
        assert_eq!(&body[at..at + 2], &4u16.to_le_bytes());
        for (i, id) in faces.4.iter().enumerate() {
            assert_eq!(body[at + 2 + i * 8..at + 6 + i * 8], id.to_le_bytes());
            assert_eq!(frames[3].body[1 + i * 4..5 + i * 4], id.to_le_bytes());
        }
        let expired =
            skin_packets_for(&row, cat, Some(&reloaded), 2..=3, now + 90 * 86400).unwrap();
        assert_eq!(expired[1].body, [2, 0, 0, 0, 0]);
        assert_eq!(expired[3].body, frames[3].body);
    }
    fn form(kind: i32, choices: &[i32]) -> [u8; 44] {
        let mut body = [0; 44];
        body[..4].copy_from_slice(&kind.to_le_bytes());
        for (index, &choice) in choices.iter().enumerate() {
            let offset = 4 + index * 4;
            body[offset..offset + 4].copy_from_slice(&choice.to_le_bytes());
        }
        body
    }
    #[test]
    fn pinned_source_public_and_current_role_choices_cover_five_kinds() {
        let row = row();
        let catalog = AradCatalog::pinned().unwrap();
        for (kind, choices) in [
            (0, vec![20000, 50000]),
            (1, vec![430000161, 0, 0, 0, 0, 0, 0, 0, 0, 0]),
            (2, vec![1]),
            (3, vec![410000054, 0, 0, 0]),
            (4, vec![27000]),
        ] {
            assert_eq!(
                validated_choice(&row, catalog, &form(kind, &choices)).unwrap(),
                Some((kind as u8, choices))
            );
        }
    }
    #[test]
    fn malformed_position_wrong_job_retired_face_and_unknown_weapon_stay_closed() {
        let row = row();
        let catalog = AradCatalog::pinned().unwrap();
        for invalid in [
            form(0, &[50000, 20000]),
            form(1, &[430000162]),
            form(2, &[999999]),
            form(3, &[410000089]),
            form(4, &[29000]),
            form(9, &[1]),
        ] {
            assert!(validated_choice(&row, catalog, &invalid).unwrap().is_none());
        }
        let mut bad = form(2, &[1]);
        bad[43] = 1;
        assert!(validated_choice(&row, catalog, &bad).unwrap().is_none());
        assert!(
            validated_choice(&row, catalog, &bad[..43])
                .unwrap()
                .is_none()
        );
        assert!(
            validated_choice(&row, catalog, &form(4, &[28200]))
                .unwrap()
                .is_none()
        );
        let trained = CharacterRecord {
            state_json: json!({"skills":[[33,1,0]]}).to_string(),
            ..row
        };
        assert_eq!(
            validated_choice(&trained, catalog, &form(4, &[28200])).unwrap(),
            Some((4, vec![28200]))
        );
    }
    #[test]
    fn legacy_owned_faces_and_explicit_source_list_leave_retired_holes_read_only() {
        let catalog = AradCatalog::pinned().unwrap();
        let row = row();
        let owned = InstantEmotes {
            account: Some(vec![410000054]),
            vouchers: Default::default(),
            selected: Some(BTreeMap::from([(1, Some(vec![410000054, 0, 0, 0]))])),
        };
        let view = selection_view(&row, catalog, Some(&owned), 3).unwrap();
        assert_eq!(&view[1..5], &410000054i32.to_le_bytes());
        let mut state = row.state().unwrap();
        state["skin_choices_cn"] = json!({"3":[410000054,410000089,0,0]});
        let explicit = CharacterRecord {
            state_json: state.to_string(),
            ..row
        };
        let before = explicit.state_json.clone();
        let view = selection_view(&explicit, catalog, Some(&owned), 3).unwrap();
        assert_eq!(&view[1..5], &410000054i32.to_le_bytes());
        assert!(view[5..].iter().all(|b| *b == 0));
        assert_eq!(explicit.state_json, before);
    }
    #[test]
    fn ordinary_town_gate_and_durable_weapon_project_only_valid_current_job() {
        assert!(ordinary_town("Town", false));
        assert!(!ordinary_town("Town", true));
        assert!(!ordinary_town("Dungeon", false));
        let row = row();
        let mut state = row.state().unwrap();
        state["skin_choices_cn"] = json!({"4":[27000]});
        let valid = CharacterRecord {
            state_json: state.to_string(),
            ..row.clone()
        };
        assert_eq!(weapon_choice(&valid, &state).unwrap(), 27000);
        state["skin_choices_cn"] = json!({"4":[29000]});
        let wrong = CharacterRecord {
            state_json: state.to_string(),
            ..row
        };
        assert_eq!(weapon_choice(&wrong, &state).unwrap(), 0);
    }

    #[test]
    fn original_skin_display_observes_known_missing_or_empty_starter_skills_only() {
        let catalog = AradCatalog::pinned().unwrap();
        // Isolated old-record observations. No skill grant, selection or
        // character qualification is materialized by reading the display.
        for (job, grow, expected) in [
            (0, 0, false),
            (0, 1, true),
            (9, 0, true),
            (11, 0, false),
            (11, 4, true),
        ] {
            let template = CharacterRecord {
                job,
                state_json: json!({"grow_type": grow}).to_string(),
                ..row()
            };
            let starter = crate::skills::learned_skills(&template).unwrap();
            let known_weapon = catalog
                .skins
                .iter()
                .find(|v| v.kind == 4 && v.job == job && v.trained == expected)
                .unwrap()
                .ids[0];
            let explicit = CharacterRecord {
                state_json: json!({"grow_type":grow,"skills":starter,"skin_choices_cn":{"4":[known_weapon]}}).to_string(),
                ..template.clone()
            };
            let reference = skin_packets_for(&explicit, catalog, None, 4..=4, 0).unwrap();
            assert_eq!(
                weapon_trained_for_display(&explicit, &explicit.state().unwrap()).unwrap(),
                expected
            );
            for missing in [true, false] {
                let mut state = json!({"grow_type":grow,"skin_choices_cn":{"4":[known_weapon]}});
                if !missing {
                    state["skills"] = json!([]);
                }
                let existing = CharacterRecord {
                    state_json: state.to_string(),
                    ..template.clone()
                };
                let prior = existing.clone();
                assert_eq!(
                    weapon_trained_for_display(&existing, &state).unwrap(),
                    expected
                );
                let observed = skin_packets_for(&existing, catalog, None, 4..=4, 0).unwrap();
                assert_eq!(observed.len(), reference.len());
                for (got, want) in observed.iter().zip(&reference) {
                    assert_eq!(got.opcode, want.opcode);
                    assert_eq!(got.body, want.body);
                }
                assert_eq!(existing, prior);
                assert!(validated_choice(&existing, catalog, &form(4, &[known_weapon])).is_err());
            }
        }
    }

    #[test]
    fn skin_display_neither_promotes_invalid_nonempty_rows_nor_replaces_action_guard() {
        let catalog = AradCatalog::pinned().unwrap();
        let make = |skills| CharacterRecord {
            state_json: json!({"grow_type":1,"skills":skills}).to_string(),
            ..row()
        };
        for skills in [json!(null), json!({})] {
            let existing = make(skills);
            assert!(skin_packets_for(&existing, catalog, None, 4..=4, 0).is_err());
            assert!(validated_choice(&existing, catalog, &form(4, &[27000])).is_err());
        }
        for skills in [
            json!(["malformed"]),
            json!([[33, 0, 0]]),
            json!([[33, 1, 0], [33, 0, 0]]),
        ] {
            let existing = make(skills);
            let state = existing.state().unwrap();
            assert!(!weapon_trained_for_display(&existing, &state).unwrap());
            assert_eq!(
                weapon_trained_for_display(&existing, &state).unwrap(),
                weapon_trained(&existing, &state).unwrap()
            );
        }
        let trained = make(json!([[33, 1, 0]]));
        assert!(weapon_trained_for_display(&trained, &trained.state().unwrap()).unwrap());
        assert_eq!(
            validated_choice(&trained, catalog, &form(4, &[28200])).unwrap(),
            Some((4, vec![28200]))
        );
    }
}
