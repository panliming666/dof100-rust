//! Detached fd72 display metadata model. Observations are display fingerprints,
//! never authority for equipping, moving, consuming, or committing an avatar.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;

pub const KEY: &str = "avatar_showcase";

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
        && (1..=3).contains(&value.period)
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
