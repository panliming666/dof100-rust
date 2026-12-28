//! Native skin catalog/selection views; viewing preserves the saved choices.
use crate::{
    arad_catalog::AradCatalog,
    store::{CharacterRecord, StoreError},
};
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
    Ok(skin_packets_for(row, catalog, old, kind..=kind)?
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
    skin_packets_for(row, catalog, old, 0..=4)
}
pub(crate) fn emote_packets(
    row: &CharacterRecord,
    catalog: &AradCatalog,
    old: Option<&InstantEmotes>,
) -> Result<Vec<SkinPacket>, StoreError> {
    skin_packets_for(row, catalog, old, 3..=3)
}
fn skin_packets_for(
    row: &CharacterRecord,
    catalog: &AradCatalog,
    old: Option<&InstantEmotes>,
    kinds: std::ops::RangeInclusive<u8>,
) -> Result<Vec<SkinPacket>, StoreError> {
    let state = row.state()?;
    let old = old.filter(|v| v.valid());
    let trained = if kinds.contains(&4) {
        weapon_trained(row, &state)?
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
        let public = list
            .ids
            .iter()
            .copied()
            .filter(|id| !account.contains(id))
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
                warehouse.extend(0i32.to_le_bytes());
            }
        }
        warehouse.extend(
            u16::try_from(account.len())
                .map_err(|_| invalid())?
                .to_le_bytes(),
        );
        for id in account {
            warehouse.extend(id.to_le_bytes());
            warehouse.extend(0i32.to_le_bytes());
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
