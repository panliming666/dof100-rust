//! Original finite first/second awakening ticket consumption. Socket dispatch,
//! owner/Town/UTC cooldown and adoption/publication belong to its service.
use crate::{
    growth_equip_ticket::AdventureRule,
    store::{CharacterRecord, StoreError},
};
use dof100_domain::native_awakening_source_metadata::raw_awakening_profile;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{collections::BTreeSet, sync::OnceLock};
mod service;
pub use crate::growth_equip_ticket::Context;
pub use service::{Outcome, execute, publish};

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
pub struct Rule {
    pub item: i64,
    pub level: i32,
    pub stage: u8,
    pub slot_bit: i32,
    pub quests: Vec<u32>,
    pub single: bool,
    pub first: i32,
    pub last: i32,
    pub adventure: Option<AdventureRule>,
    pub monthly: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    rules: Vec<Rule>,
    northmyre_terminals: BTreeSet<u32>,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Catalog = serde_json::from_str(include_str!(
            "../resources/native-entry/awakening-ticket-catalog.json"
        ))
        .map_err(|_| StoreError::InvalidRecord)?;
        let expected = [
            10303916, 10318999, 10319000, 490025821, 490025826, 490710141, 490710142, 490711254,
            490711255,
        ];
        if data.schema != 1
            || data.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
            || data.rules.len() != expected.len()
            || data.rules.iter().zip(expected).any(|(rule, item)| {
                rule.item != item
                    || !matches!((rule.stage, rule.level), (1, 50) | (2, 75))
                    || rule.slot_bit != 0
                    || !rule.quests.is_empty()
                    || (rule.first, rule.last) != (65, 120)
                    || rule.monthly != matches!(item, 490710141 | 490710142)
                    || rule.adventure.is_some() != (item == 10303916)
            })
        {
            return Err(StoreError::InvalidRecord);
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
pub fn rules() -> Result<&'static [Rule], StoreError> {
    Ok(&catalog()?.rules)
}
use dof100_domain::native_stage_starter_product_spec::Product;
const STARTER_FIRST: i64 = Product::FirstAwakening.item_id() as i64;
const STARTER_SECOND: i64 = Product::SecondAwakening.item_id() as i64;

pub fn rule(item: i64) -> Result<Option<&'static Rule>, StoreError> {
    // Preserve the original named catalog. A consumed starter must publish
    // its own inventory ID, while sharing the matching non-monthly rules.
    if matches!(item, STARTER_FIRST | STARTER_SECOND) && crate::campaign86::single_awakening() {
        static STARTERS: OnceLock<Result<[Rule; 2], StoreError>> = OnceLock::new();
        let aliases = STARTERS
            .get_or_init(|| {
                let copy = |original, item| {
                    let mut rule = rules()?
                        .iter()
                        .find(|r| r.item == original)
                        .ok_or(StoreError::InvalidRecord)?
                        .clone();
                    rule.item = item;
                    Ok::<_, StoreError>(rule)
                };
                Ok([
                    copy(10318999, STARTER_FIRST)?,
                    copy(10319000, STARTER_SECOND)?,
                ])
            })
            .as_ref()
            .map_err(|e| *e)?;
        return Ok(aliases.iter().find(|r| r.item == item));
    }
    Ok(rules()?.iter().find(|r| r.item == item))
}

/// Original stable route preference: an accepted independent route wins,
/// then the largest completed prefix count; ties retain original source order.
pub fn ticket_route(row: &CharacterRecord, stage: u8) -> Result<Vec<u32>, StoreError> {
    let grow = crate::completion_projection::grow(row)?;
    let Ok(profile) = raw_awakening_profile(row.job, grow & 15, stage) else {
        return Ok(Vec::new());
    };
    let Some(routes) = profile.routes else {
        return Ok(Vec::new());
    };
    let state = row.state()?;
    let active = crate::quests::accepted_ids(&state)?;
    let completed = crate::quests::ids(&state, "completed_quests")?;
    let single = crate::campaign86::single_awakening();
    if single && stage == 1 {
        let quests = crate::quests::NativeQuestCatalog::pinned()?;
        let done = completed.iter().copied().collect();
        for &id in &active {
            if crate::quests::northmyre(id)
                && quests.awakening(id) == 1
                && quests.requirements_state(id, &done)
                && quests.acceptance_character_eligible(row, id)?
            {
                return Ok(vec![id]);
            }
        }
    }
    let excluded = &catalog()?.northmyre_terminals;
    let mut best = None;
    for route in routes {
        let Some(terminal) = route.last() else {
            continue;
        };
        if excluded.contains(terminal) || completed.contains(terminal) {
            continue;
        }
        let score = (
            route.iter().any(|q| active.contains(q)),
            route.iter().filter(|q| completed.contains(q)).count(),
        );
        if best.as_ref().is_none_or(|(_, previous)| score > *previous) {
            best = Some((*route, score));
        }
    }
    Ok(best.map_or_else(Vec::new, |(route, _)| {
        if single {
            route[route.len() - 1..].to_vec()
        } else {
            route.to_vec()
        }
    }))
}
pub struct Plan {
    pub character: CharacterRecord,
    pub remaining: i64,
    pub route: Vec<u32>,
    pub newly_completed: i32,
    pub rule: &'static Rule,
}
pub fn plan(
    row: &CharacterRecord,
    slot: i32,
    ticket: i64,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    let Some(rule) = rule(ticket)? else {
        return Ok(None);
    };
    let grow = crate::completion_projection::grow(row)?;
    let Ok(profile) = raw_awakening_profile(row.job, grow & 15, rule.stage) else {
        return Ok(None);
    };
    let mut state = row.state()?;
    if slot < 3
        || i32::from(row.level) < rule.level
        || row.level < profile.raw_min_level
        || (grow >> 4) + 1 != rule.stage
        || crate::terranium_sale::locked_for_craft(&state, slot)
        || !u16::try_from(slot).is_ok_and(|slot| {
            crate::bag_protection::category_position_open(&state, slot, (rule.first, rule.last))
        })
    {
        return Ok(None);
    }
    let route = ticket_route(row, rule.stage)?;
    if route.is_empty() {
        return Ok(None);
    }
    let mut inventory = crate::period_inventory::effective_inventory(&state, now);
    let Some(index) = inventory
        .iter()
        .position(|&(s, item, count)| s == slot && item == ticket && count > 0)
    else {
        return Ok(None);
    };
    if inventory.iter().filter(|item| item.0 == slot).count() != 1
        || matches!(ticket, STARTER_FIRST | STARTER_SECOND) && inventory[index].2 != 1
    {
        return Ok(None);
    }
    if let Some(product) = rule.adventure.as_ref()
        && (inventory[index].2 != 1
            || !crate::growth_equip_ticket::adventure_usable(row, slot, product, now)?)
    {
        return Ok(None);
    }
    let old = crate::quests::ids(&state, "completed_quests")?;
    let remaining = inventory[index].2 - 1;
    if remaining > 0 {
        inventory[index].2 = remaining;
    } else {
        inventory.remove(index);
        for key in [
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
        ] {
            let Some(map) = state.get_mut(key).filter(|v| !v.is_null()) else {
                continue;
            };
            let Some(map) = map.as_object_mut() else {
                return Ok(None);
            };
            let key = slot.to_string();
            if map.get(&key).is_some_and(|v| !v.is_null()) {
                map.shift_remove(&key);
            }
        }
    }
    let mut granted = row.clone();
    granted.state_json = state.to_string();
    let next = (grow & 15) | (rule.stage << 4);
    state = crate::premium_reconcile::grant_awakening_stage(&granted, next)?.state()?;
    let mut seen = BTreeSet::new();
    let completed = old
        .iter()
        .copied()
        .chain(route.iter().copied())
        .filter(|q| seen.insert(*q))
        .collect::<Vec<_>>();
    let mut seen = BTreeSet::new();
    let accepted = crate::quests::accepted_ids(&row.state()?)?
        .into_iter()
        .filter(|q| !completed.contains(q) && seen.insert(*q))
        .collect::<Vec<_>>();
    let Some(spent) = crate::starter86::write_spend(&state, &inventory, now)? else {
        return Ok(None);
    };
    state = spent;
    state["accepted_quests"] = json!(accepted);
    state["completed_quests"] = json!(completed);
    let mut character = row.clone();
    character.state_json = crate::source_state_json::state(&state)?;
    Ok(Some(Plan {
        character,
        remaining,
        route,
        newly_completed: completed.iter().filter(|q| !old.contains(q)).count() as i32,
        rule,
    }))
}

/// Original post-command roleChanged publication. The ticket itself does not
/// grant adventure EXP or points; the owned profile still reflects its career.
pub fn adventure_change(
    snapshot: &crate::store::NativeAccountSnapshot,
    before: &CharacterRecord,
    after: &CharacterRecord,
    now: i64,
) -> Result<Vec<crate::town_entry::EntryPacket>, StoreError> {
    if before.id != after.id
        || before.account_id != after.account_id
        || before.state_json == after.state_json
        || crate::completion_projection::grow(before)? == crate::completion_projection::grow(after)?
    {
        return Ok(Vec::new());
    }
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, now)?;
    Ok(vec![crate::town_entry::EntryPacket {
        class: 0,
        opcode: 1331,
        body: profile.info_body(after.id, false)?,
        compressed: false,
    }])
}
