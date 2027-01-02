//! C44 contract items and campaign C160 premium boosters. C1956 and the
//! activity-615 jar shop have separate authorization and persistence paths.
mod service;
use crate::{
    period_inventory,
    premium_state::PremiumView,
    store::{CharacterRecord, StoreError},
    tutorial_flags,
};
use serde_json::{Value, json};
pub use service::{Context, Outcome, execute, publish};
pub(crate) use service::{execute_booster, publish_craft_changes};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub item: i64,
    pub kind: u8,
    pub seconds: i64,
}
pub fn rule(item: i64) -> Option<Rule> {
    if crate::campaign86::r_profile()
        && let Some(rule) = event_contract(item)
    {
        return Some(rule);
    }
    contract_rule(item, crate::campaign86::k_profile())
}
// FreshRoot PremiumContracts: production IDs only, never the Cera preview row.
fn event_contract(item: i64) -> Option<Rule> {
    let kind = match item {
        33 => 22,
        45 => 27,
        2660410 | 2660411 => 84,
        10000389 => 97,
        _ => return None,
    };
    Some(Rule {
        item,
        kind,
        seconds: if item == 2660411 { 15 } else { 7 } * 86400,
    })
}
#[test]
fn starter86_event_contract_terms() {
    for (id, kind, days) in [
        (33, 22, 7),
        (45, 27, 7),
        (2660410, 84, 7),
        (2660411, 84, 15),
        (10000389, 97, 7),
    ] {
        assert_eq!(
            event_contract(id),
            Some(Rule {
                item: id,
                kind,
                seconds: days * 86400
            })
        );
    }
    assert_eq!(event_contract(490700021), None);
}
fn contract_rule(item: i64, growth: bool) -> Option<Rule> {
    let (kind, seconds) = match item {
        31 => (22, 259_200),
        44 => (27, 259_200),
        2660409 => (84, 259_200),
        10000388 => (97, 259_200),
        30 if growth => (22, 86_400),
        43 if growth => (27, 86_400),
        2660703 if growth => (84, 86_400),
        10000391 if growth => (97, 86_400),
        _ => return None,
    };
    Some(Rule {
        item,
        kind,
        seconds,
    })
}
#[derive(Clone, Debug)]
pub struct Request {
    pub slot: i32,
    pub instance: u32,
    pub item: i64,
    pub compact: bool,
    pub original: Vec<u8>,
}
pub enum Read {
    Request(Request),
    /// Rejection by the original generic/compact reader precedes the
    /// dedicated jar handler and therefore has no activity feedback.
    Rejected,
}
/// Returns None for other item families/lists, preserving their routing.
pub fn read(
    row: Option<&CharacterRecord>,
    body: &[u8],
    current: bool,
    now: i64,
) -> Result<Option<Read>, StoreError> {
    let compact = body.len() == 10;
    if !compact && body.len() < 11 {
        return Ok(None);
    }
    let slot = i32::from(u16::from_le_bytes(
        body[..2]
            .try_into()
            .map_err(|_| StoreError::InvalidRecord)?,
    ));
    let (list, instance, code) = if compact {
        (
            0,
            u32::from_le_bytes(body[2..6].try_into().unwrap()),
            u32::from_le_bytes(body[6..10].try_into().unwrap()),
        )
    } else {
        (
            body[2],
            u32::from_le_bytes(body[3..7].try_into().unwrap()),
            u32::from_le_bytes(body[7..11].try_into().unwrap()),
        )
    };
    if list != 0 {
        return Ok(None);
    }
    // HandleUseStackableAsync rejects a zero compact code before looking at
    // the held item. This still applies after the prior use emptied its slot.
    if compact && code == 0 {
        return Ok(Some(Read::Rejected));
    }
    if !current || row.is_none() {
        return Ok(rule(i64::from(code)).map(|_| Read::Rejected));
    }
    let row = row.expect("selected source reader");
    let state = row.state()?;
    let inventory = period_inventory::effective_inventory(&state, now);
    let held = inventory.iter().find(|item| item.0 == slot && item.2 > 0);
    if rule(i64::from(code)).is_none() && held.is_none_or(|held| rule(held.1).is_none()) {
        return Ok(None);
    }
    if compact && (code == 0 || tutorial_flags::locked(&state, slot)) || !compact && body.len() < 15
    {
        return Ok(Some(Read::Rejected));
    }
    let Some(held) = held else {
        return Ok(Some(Read::Rejected));
    };
    if rule(held.1).is_none()
        || code != 0 && i64::from(code) != held.1
        || inventory.iter().filter(|item| item.0 == slot).count() != 1
    {
        return Ok(Some(Read::Rejected));
    }
    // Original PetProgress.Definition is absent for all contract IDs, so
    // compact normalization cannot redirect this family to pet list seven.
    Ok(Some(Read::Request(Request {
        slot,
        instance,
        item: held.1,
        compact,
        original: body.to_vec(),
    })))
}
pub struct Plan {
    pub character: CharacterRecord,
    pub globals: Value,
}
fn extension(
    globals: &Value,
    owner: &str,
    rule: Rule,
    now: i64,
) -> Result<Option<Value>, StoreError> {
    // Source clones its byte-key dictionary, retaining insertion order while
    // canonicalizing old numeric aliases. byte JSON keys reject signs/spaces.
    let source = globals
        .get("PremiumExpirations")
        .and_then(|book| book.get(owner))
        .filter(|v| !v.is_null());
    let mut entries: Vec<(u8, i64)> = Vec::new();
    if let Some(source) = source {
        for (key, value) in source.as_object().ok_or(StoreError::InvalidRecord)? {
            if key.is_empty() || !key.bytes().all(|b| b.is_ascii_digit()) {
                return Err(StoreError::InvalidRecord);
            }
            let key = key.parse::<u8>().map_err(|_| StoreError::InvalidRecord)?;
            let value = value.as_i64().ok_or(StoreError::InvalidRecord)?;
            if let Some(prior) = entries.iter_mut().find(|entry| entry.0 == key) {
                prior.1 = value;
            } else {
                entries.push((key, value));
            }
        }
    }
    let previous = entries
        .iter()
        .find(|entry| entry.0 == rule.kind)
        .map_or(0, |entry| entry.1);
    let Some(next) = previous.max(now).checked_add(rule.seconds) else {
        return Ok(None);
    };
    if let Some(prior) = entries.iter_mut().find(|entry| entry.0 == rule.kind) {
        prior.1 = next;
    } else {
        entries.push((rule.kind, next));
    }
    let mut result = serde_json::Map::new();
    for (key, value) in entries {
        result.insert(key.to_string(), json!(value));
    }
    Ok(Some(Value::Object(result)))
}
/// Source PrepareBagRemoval -> WithInventory -> CommitPremiumGift candidate.
/// No DropMissingSwitchItems and no receipt-writer uniqueness constraint.
pub fn plan(
    globals: &Value,
    row: &CharacterRecord,
    request: &Request,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    let Some(character) = consume(row, request, now, 1)? else {
        return Ok(None);
    };
    finish(globals, row, request, now, character, 1)
}
fn consume(
    row: &CharacterRecord,
    request: &Request,
    now: i64,
    count: u32,
) -> Result<Option<CharacterRecord>, StoreError> {
    if !(1..=100).contains(&count) || rule(request.item).is_none() {
        return Ok(None);
    }
    let state = row.state()?;
    let extra = tutorial_flags::expansion(&state);
    if !((3..=8).contains(&request.slot) || (65..=96 + extra).contains(&request.slot))
        || tutorial_flags::locked(&state, request.slot)
    {
        return Ok(None);
    }
    let mut inventory = period_inventory::effective_inventory(&state, now);
    if inventory
        .iter()
        .filter(|item| item.0 == request.slot)
        .count()
        != 1
    {
        return Ok(None);
    }
    let Some(at) = inventory.iter().position(|item| {
        item.0 == request.slot && item.1 == request.item && item.2 >= i64::from(count)
    }) else {
        return Ok(None);
    };
    let mut next = state.clone();
    inventory[at].2 -= i64::from(count);
    if inventory[at].2 == 0 {
        inventory.remove(at);
        if !tutorial_flags::clear_position(&mut next, &state, request.slot, false, now) {
            return Ok(None);
        }
    }
    let next = period_inventory::write_effective_inventory(&next, &inventory, now)?;
    // A malformed unrelated expiry can roll back WithInventory while a slot
    // cleanup has already changed StateJson. Never credit an unspent contract.
    if crate::campaign86::k_profile() {
        let mut actual = period_inventory::effective_inventory(&next, now);
        actual.sort_unstable();
        inventory.sort_unstable();
        if actual != inventory {
            return Ok(None);
        }
    }
    let mut character = row.clone();
    character.state_json = next.to_string();
    if character.state_json == row.state_json {
        return Ok(None);
    }
    Ok(Some(character))
}
fn finish(
    globals: &Value,
    row: &CharacterRecord,
    request: &Request,
    now: i64,
    character: CharacterRecord,
    count: u32,
) -> Result<Option<Plan>, StoreError> {
    let Some(mut rule) = rule(request.item) else {
        return Ok(None);
    };
    rule.seconds = rule
        .seconds
        .checked_mul(i64::from(count))
        .ok_or(StoreError::InvalidRecord)?;
    let Some(expires) = extension(globals, &row.account_id, rule, now)? else {
        return Ok(None);
    };
    let mut globals = globals.clone();
    let owners = globals
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .entry("PremiumExpirations")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?;
    owners.insert(row.account_id.clone(), expires);
    // Read through the existing presenter as a consistency check only; it
    // never grants services and does not change source dictionary ordering.
    PremiumView::read(&globals, &row.account_id)?;
    Ok(Some(Plan { character, globals }))
}

#[cfg(test)]
#[test]
fn starter86_jar_one_day_contracts_preserve_days() {
    for (day, three, kind) in [
        (30, 31, 22),
        (43, 44, 27),
        (2660703, 2660409, 84),
        (10000391, 10000388, 97),
    ] {
        assert!(contract_rule(day, false).is_none());
        for (item, seconds) in [(day, 86_400), (three, 259_200)] {
            let r = contract_rule(item, true).unwrap();
            assert_eq!((r.kind, r.seconds), (kind, seconds));
            let mut globals = json!({});
            globals["PremiumExpirations"]["account"][kind.to_string()] = json!(300);
            let entries = extension(&globals, "account", r, 200).unwrap().unwrap();
            assert_eq!(entries[kind.to_string()], 300 + seconds);
            if rule(item).is_none() {
                continue;
            }
            let mut row = crate::ordinary_hell::tests::fixture(json!([[65, item, 2]]))
                .characters
                .remove(0);
            row.account_id = "account".into();
            let mut body = vec![65, 0, 0, 0, 0, 0, 0];
            body.extend((item as u32).to_le_bytes());
            body.extend([0; 4]);
            let Some(Read::Request(request)) = read(Some(&row), &body, true, 200).unwrap() else {
                panic!("C44")
            };
            if crate::campaign86::k_profile() {
                let mut broken = row.clone();
                let mut state = broken.state().unwrap();
                state["adventure_item_expiry"] = json!({"65":["bad",0]});
                broken.state_json = serde_json::to_string_pretty(&state).unwrap();
                assert!(plan(&globals, &broken, &request, 200).unwrap().is_none());
            }
            let result = plan(&globals, &row, &request, 200).unwrap().unwrap();
            assert_eq!(result.globals["PremiumExpirations"]["account"], entries);
            assert_eq!(
                result.character.state().unwrap()["inventory"],
                json!([[65, item, 1]])
            );
        }
    }
}
