//! Original #511 paid single permanent ordinary grade-one item39000 only.
//! The old generic avatar families remain unchanged; no C202 mutation here.
use super::{Outcome, Plan, Request, cera, existing_rows, reject, success_packets};
use crate::{
    selection_session::{RequestedRoster, fixed_view_revision},
    selection_switch::{commit_projection, source_selected_physical},
    store::{CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
};
use serde_json::{Value, json};

const PRODUCT: u32 = 120038;
const ITEM: i64 = 39000;
const COST: i64 = 1320;
const PERIOD: u8 = 3;

pub(crate) fn parse_request(body: &[u8]) -> Option<Request> {
    if body.len() != 19
        || body[0] != 0
        || body[1..5] != [0, 1, 0, 0]
        || body[11..].iter().any(|&v| v != 0)
        || u32::from_le_bytes(body[7..11].try_into().ok()?) != PRODUCT
    {
        return None;
    }
    Some(Request {
        product: PRODUCT,
        period: body[6],
        ability: body[5],
    })
}

fn empty_bag(state: &Value) -> bool {
    // The actual ordinary source fixture is a new, unexpanded wardrobe.
    // Unknown or contradictory avatar metadata is not treated as empty.
    existing_rows(state).is_some_and(|rows| rows.is_empty())
        && state
            .get("worn_avatars")
            .is_none_or(|v| v.as_array().is_some_and(|a| a.is_empty()))
        && state
            .get("avatar_expansion_stage")
            .is_none_or(|v| v.as_i64() == Some(0))
        && [
            "avatar_locks",
            "avatar_dyes",
            "avatar_emblems",
            "avatar_sockets",
        ]
        .iter()
        .all(|k| state.get(*k).is_none_or(Value::is_null))
        && crate::avatar_inventory::extra_slots(state) == 0
}
fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: Request,
    now: i64,
) -> Result<Option<Plan>, StoreError> {
    let amount = cera(Some(row));
    if row.account_id != snapshot.account.id
        || !snapshot.characters.iter().any(|r| r == row)
        || snapshot.globals["AccountCera"][row.account_id.as_str()].as_i64() != Some(amount)
        || amount < COST
        || request.product != PRODUCT
        || request.period != PERIOD
        || request.ability != 0
        || row.job != 0
        || row.level != 1
        || now < 0
        || crate::avatar_c99_catalog::Catalog::pinned()?.material(row.job, ITEM as u32)
            != Some((0, 1))
    {
        return Ok(None);
    }
    let mut state = row.state()?;
    if state
        .get("grow_type")
        .is_some_and(|v| v.as_i64() != Some(0))
        || !empty_bag(&state)
    {
        return Ok(None);
    }
    // Actual original source C64 creates a new slot-zero permanent instance.
    // The only two changed role fields are the paid wallet and owned avatar.
    state["avatar_inventory"] = json!([[0, ITEM, PERIOD, now, 1, 0]]);
    state["cera"] = json!(amount - COST);
    let mut next = row.clone();
    next.state_json = state.to_string();
    if commit_projection(snapshot, row, &next, now)? != next {
        return Ok(None);
    }
    Ok(Some(Plan {
        character: next,
        product: PRODUCT,
        item: ITEM,
        cost: COST,
        slot: 0,
        purchased_at: now,
        ability: 0,
    }))
}

pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&RequestedRoster>,
    current: bool,
    original_town: bool,
    request: Request,
    now: i64,
) -> Result<Outcome, StoreError> {
    let Some(selected) = selected.filter(|_| current && original_town) else {
        return Ok(reject(PRODUCT, 20, 0));
    };
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
            return Ok(reject(PRODUCT, 20, 0));
        }
        Err(error) => return Err(error),
    };
    if !crate::ordinary3_card_session::selected_matches_current(&snapshot, selected)?
        || !requested.is_some_and(|old| {
            old.row.id == selected.id
                && old.row.account_id == selected.account_id
                && old.row.state_json == selected.state_json
                && fixed_view_revision(&snapshot, &selected.account_id).ok()
                    == Some(old.fixed_revision)
        })
    {
        return Ok(reject(PRODUCT, 20, 0));
    }
    let physical = source_selected_physical(&snapshot, selected)?;
    let amount = cera(Some(&physical));
    if snapshot.account.id != physical.account_id
        || !snapshot.characters.iter().any(|r| r == &physical)
        || physical.state()?.get("cera").and_then(Value::as_i64) != Some(amount)
        || selected.state()?.get("cera").and_then(Value::as_i64) != Some(amount)
        || snapshot.globals["AccountCera"][physical.account_id.as_str()].as_i64() != Some(amount)
    {
        return Ok(reject(PRODUCT, 20, 0));
    }
    if request.period != PERIOD || request.ability != 0 {
        return Ok(reject(PRODUCT, 20, amount));
    }
    if amount < COST {
        return Ok(reject(PRODUCT, 11, amount));
    }
    let planned = match plan(&snapshot, &physical, request, now) {
        Ok(Some(p)) => p,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(reject(PRODUCT, 20, amount)),
        Err(error) => return Err(error),
    };
    // Precompute source exact ACK/N916/N53 before the one durable Cera CAS.
    let packets = success_packets(&planned, amount)?;
    let saved = match store.save_native_cera_debit_stage(&snapshot, &planned.character, COST) {
        Ok(saved) => saved,
        Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
        Err(_) => return Ok(reject(PRODUCT, 20, amount)),
    };
    Ok(Outcome {
        prepared: Some(saved),
        packets,
        publication_failure: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grade_one_parser_preserves_old_generic_negative() {
        let mut body = [0u8; 19];
        body[2] = 1;
        body[6] = 3;
        body[7..11].copy_from_slice(&PRODUCT.to_le_bytes());
        assert!(parse_request(&body).is_some());
        assert!(super::super::parse_request(&body).is_none());
        for at in [0, 1, 2, 3, 4, 11, 12, 13, 14, 15, 16, 17, 18] {
            let mut bad = body;
            bad[at] ^= 1;
            assert!(parse_request(&bad).is_none());
        }
        for product in [120036u32, 120037, 120039, 120041, 120002, 999999] {
            let mut bad = body;
            bad[7..11].copy_from_slice(&product.to_le_bytes());
            assert!(parse_request(&bad).is_none());
        }
        body[6] = 1;
        assert_eq!(parse_request(&body).unwrap().period, 1);
        body[5] = 255;
        assert_eq!(parse_request(&body).unwrap().ability, 255);
        assert!(parse_request(&body[..18]).is_none());
    }
    #[test]
    fn source_empty_wardrobe_does_not_clear_unknown_state() {
        assert!(empty_bag(&json!({})));
        assert!(empty_bag(
            &json!({"avatar_inventory":[],"worn_avatars":[],"avatar_expansion_stage":0})
        ));
        for bad in [
            json!({"avatar_inventory":null}),
            json!({"avatar_inventory":[[0,39000,3,1,1,0]]}),
            json!({"avatar_inventory":[[]]}),
            json!({"avatar_inventory":{}}),
            json!({"worn_avatars":[[]]}),
            json!({"avatar_expansion_stage":1}),
            json!({"avatar_locks":{"0":true}}),
            json!({"avatar_dyes":{"00":{}}}),
            json!({"avatar_emblems":{}}),
            json!({"avatar_sockets":[]}),
        ] {
            assert!(!empty_bag(&bad));
        }
    }
}
