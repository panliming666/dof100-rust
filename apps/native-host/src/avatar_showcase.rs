//! Detached fd72 display metadata model. Observations are display fingerprints,
//! never authority for equipping, moving, consuming, or committing an avatar.
use crate::{
    avatar_inventory,
    skill_switch_projection::SkillSwitchCatalog,
    store::{CharacterRecord, StoreError},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

pub const KEY: &str = "avatar_showcase";

// Original MayRewardsCN.PandaJobs keys; these are not ordinary observations.
const PANDA: [i64; 42] = [
    401500284, 401550316, 401600072, 402500249, 402550287, 402600062, 403500246, 403550280,
    403600061, 404500249, 404550286, 404600062, 405500244, 405550284, 405600061, 406500260,
    406550302, 406600067, 407500261, 407550295, 407600063, 408500247, 408550277, 408600063,
    409500249, 409550285, 409600097, 412500266, 412550311, 412600271, 413500383, 413550420,
    413600091, 414500335, 414550366, 414600085, 415500309, 415550347, 415600087, 416500270,
    416550304, 416600074,
];

fn rows_match(root: &Value, key: &str, count: usize, width: usize) -> bool {
    let Some(rows) = root.get(key) else {
        return count == 0;
    };
    rows.as_array().is_some_and(|rows| {
        rows.len() == count
            && rows.iter().all(|row| {
                row.as_array().is_some_and(|row| {
                    row.len() >= width && row.iter().take(width).all(|cell| cell.as_i64().is_some())
                })
            })
    })
}

/// Current-owner read only. A result is display data, never a request credential.
pub fn ordinary_references(
    row: &CharacterRecord,
    owner: &str,
    character: i32,
    now: i64,
) -> Result<Option<Vec<ShowcaseRef>>, StoreError> {
    if row.account_id != owner || i32::from(row.id) != character || character <= 0 || now < 0 {
        return Ok(None);
    }
    let Ok(root) = serde_json::from_str::<Value>(&row.state_json) else {
        return Ok(None);
    };
    if !root.is_object() {
        return Ok(None);
    }
    let bag = avatar_inventory::read_bag(&root);
    let worn = avatar_inventory::read_worn(&root);
    if !rows_match(&root, "avatar_inventory", bag.len(), 6)
        || !rows_match(&root, "worn_avatars", worn.len(), 5)
        || bag
            .iter()
            .map(|item| item.slot)
            .collect::<BTreeSet<_>>()
            .len()
            != bag.len()
        || worn
            .iter()
            .map(|item| item.slot)
            .collect::<BTreeSet<_>>()
            .len()
            != worn.len()
    {
        return Ok(None);
    }
    let catalog = SkillSwitchCatalog::pinned()?;
    let ordinary = |item: &avatar_inventory::Avatar| {
        let Some(part) = catalog.avatar_slot(item.item).filter(|part| *part <= 7) else {
            return false;
        };
        item.item > 0
            && item.item < i64::from(u32::MAX)
            && !PANDA.contains(&item.item)
            && avatar_inventory::valid_period(item.item, item.period)
            && item.started >= 0
            && (item.period == 3
                || item.started <= i64::MAX - avatar_inventory::duration(item.period))
            && catalog.avatar_allowed(row, item.item, part, item.ability)
            && avatar_inventory::expiry(item.period, item.started, now)
                .is_ok_and(|(remaining, _)| remaining != u32::MAX)
    };
    // Source GetEquipment uses the wall clock independently of avatar `now`.
    let equipment_now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| StoreError::Unavailable)?
        .as_secs();
    let equipment_now = i64::try_from(equipment_now).map_err(|_| StoreError::Unavailable)?;
    let equipment = crate::skill_switch_projection::equipment(&root, equipment_now);
    let mut references = Vec::new();
    for item in bag {
        if item.slot <= 119 + i32::from(avatar_inventory::extra_slots(&root))
            && item.count == 1
            && ordinary(&item)
        {
            references.push(ShowcaseRef {
                worn: false,
                slot: item.slot,
                item: item.item,
                period: item.period,
                started: item.started,
                ability: item.ability,
                part: i32::from(catalog.avatar_slot(item.item).expect("validated part")),
            });
        }
    }
    for item in worn {
        if (0..=7).contains(&item.slot)
            && catalog.avatar_slot(item.item).map(i32::from) == Some(item.slot)
            && ordinary(&item)
            && equipment
                .iter()
                .filter(|(slot, _)| *slot == item.slot)
                .count()
                == 1
            && equipment
                .iter()
                .any(|&(slot, id)| slot == item.slot && id == item.item)
        {
            references.push(ShowcaseRef {
                worn: true,
                slot: item.slot,
                item: item.item,
                period: item.period,
                started: item.started,
                ability: item.ability,
                part: item.slot,
            });
        }
    }
    Ok(Some(references))
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct ShowcaseRef {
    #[serde(default)]
    pub worn: bool,
    #[serde(default)]
    pub slot: i32,
    #[serde(default)]
    pub item: i64,
    #[serde(default)]
    pub period: i32,
    #[serde(default)]
    pub started: i64,
    #[serde(default)]
    pub ability: i32,
    #[serde(default)]
    pub part: i32,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct ShowcasePage {
    #[serde(default)]
    pub id: i32,
    pub name: String,
    pub items: Vec<ShowcaseRef>,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct ShowcaseData {
    #[serde(default)]
    pub version: i32,
    #[serde(default)]
    pub active: i32,
    pub pages: Vec<ShowcasePage>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct ShowcaseViewPage {
    pub id: i32,
    pub name: String,
    pub active: bool,
    pub items: Vec<ShowcaseRef>,
    pub stale: usize,
}

impl Default for ShowcaseData {
    fn default() -> Self {
        Self {
            version: 1,
            active: 0,
            pages: (0..2)
                .map(|id| ShowcasePage {
                    id,
                    name: format!("方案 {}", id + 1),
                    items: vec![],
                })
                .collect(),
        }
    }
}

fn valid_ref(value: &ShowcaseRef) -> bool {
    value.slot >= 0
        && value.item > 0
        && value.item < i64::from(u32::MAX)
        && avatar_inventory::valid_period(value.item, value.period)
        && value.started >= 0
        && (0..=7).contains(&value.part)
        && (!value.worn || value.slot == value.part)
}

fn distinct_positions(items: &[ShowcaseRef]) -> bool {
    items
        .iter()
        .map(|item| (item.worn, item.slot))
        .collect::<BTreeSet<_>>()
        .len()
        == items.len()
}

fn valid(data: &ShowcaseData) -> bool {
    data.version == 1
        && (0..=1).contains(&data.active)
        && data.pages.len() == 2
        && data.pages.iter().all(|page| {
            (0..=1).contains(&page.id)
                && (1..=32).contains(&page.name.encode_utf16().count())
                && !page.name.chars().any(char::is_control)
                && page.items.len() <= 8
                && page.items.iter().all(valid_ref)
                && distinct_positions(&page.items)
                && page
                    .items
                    .iter()
                    .map(|item| item.part)
                    .collect::<BTreeSet<_>>()
                    .len()
                    == page.items.len()
                && (page.id != data.active || page.items.is_empty())
        })
        && data
            .pages
            .iter()
            .map(|page| page.id)
            .collect::<BTreeSet<_>>()
            .len()
            == 2
}

fn valid_observed(items: &[ShowcaseRef]) -> bool {
    items.iter().all(valid_ref) && distinct_positions(items)
}

pub fn read(state: &str) -> Option<ShowcaseData> {
    let root: Value = serde_json::from_str(state).ok()?;
    let object = root.as_object()?;
    let Some(value) = object.get(KEY) else {
        return Some(ShowcaseData::default());
    };
    let data = serde_json::from_value(value.clone()).ok()?;
    valid(&data).then_some(data)
}

pub fn project(data: &ShowcaseData, observed: &[ShowcaseRef]) -> Option<Vec<ShowcaseViewPage>> {
    if !valid(data) || !valid_observed(observed) {
        return None;
    }
    Some(
        data.pages
            .iter()
            .map(|page| {
                let active = page.id == data.active;
                let mut items: Vec<_> = if active {
                    observed.iter().filter(|item| item.worn).cloned().collect()
                } else {
                    page.items
                        .iter()
                        .filter(|item| observed.contains(item))
                        .cloned()
                        .collect()
                };
                if active {
                    items.sort_by_key(|item| item.slot);
                }
                let stale = if active {
                    0
                } else {
                    page.items.len() - items.len()
                };
                ShowcaseViewPage {
                    id: page.id,
                    name: page.name.clone(),
                    active,
                    items,
                    stale,
                }
            })
            .collect(),
    )
}

/// Plans metadata only; the caller receives no asset operation or commit token.
pub fn plan(state: &str, next: &ShowcaseData, observed: &[ShowcaseRef]) -> Option<String> {
    let old = read(state)?;
    if !valid(next)
        || old.active != next.active
        || !valid_observed(observed)
        || next
            .pages
            .iter()
            .flat_map(|page| &page.items)
            .any(|item| !observed.contains(item))
    {
        return None;
    }
    if old == *next {
        return Some(state.to_owned());
    }
    let mut root: Value = serde_json::from_str(state).ok()?;
    root.as_object_mut()?
        .insert(KEY.to_owned(), serde_json::to_value(next).ok()?);
    serde_json::to_string(&root).ok()
}
