//! Character-list placement only. The planner never changes an account,
//! identity, character state, or the set of occupied physical slots.
use crate::store::CharacterRecord;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OrderRequest {
    pub swap: bool,
    pub before: bool,
    pub source_fixed: bool,
    pub source: u32,
    pub target_fixed: bool,
    pub target: u32,
}
impl OrderRequest {
    pub(crate) fn read(body: &[u8]) -> Option<Self> {
        if body.is_empty() || body.len() > 16 {
            return None;
        }
        let mut full = [0; 16];
        full[..body.len()].copy_from_slice(body);
        if full[0] > 1 {
            return None;
        }
        let swap = full[0] == 1;
        let offset = if swap { 1 } else { 2 };
        if (!swap && full[1] > 1)
            || full[offset] > 1
            || full[offset + 5] > 1
            || full[offset + 10..].iter().any(|&v| v != 0)
        {
            return None;
        }
        Some(Self {
            swap,
            before: !swap && full[1] == 1,
            source_fixed: full[offset] == 1,
            source: u32::from_le_bytes(full[offset + 1..offset + 5].try_into().ok()?),
            target_fixed: full[offset + 5] == 1,
            target: u32::from_le_bytes(full[offset + 6..offset + 10].try_into().ok()?),
        })
    }
}

#[derive(Clone)]
pub(crate) struct Replay {
    pub sequence: u16,
    pub account: String,
    pub request: OrderRequest,
    pub success: bool,
}

pub(crate) fn plan(
    owner: &str,
    roster: &[CharacterRecord],
    request: &OrderRequest,
) -> Option<Vec<CharacterRecord>> {
    if owner.is_empty()
        || roster
            .iter()
            .any(|row| row.account_id != owner || row.id == 0)
        || roster.windows(2).any(|pair| pair[0].slot >= pair[1].slot)
        || roster
            .iter()
            .map(|row| row.id)
            .collect::<BTreeSet<_>>()
            .len()
            != roster.len()
        || request.target_fixed && !(1..=5).contains(&request.target)
    {
        return None;
    }
    let mut rows = roster.to_vec();
    let mut favorites: BTreeMap<u16, u8> = rows
        .iter()
        .filter(|row| row.favorite_slot != 0)
        .map(|row| (row.id, row.favorite_slot))
        .collect();
    let find = |favorite: bool, slot: u32| {
        if favorite {
            rows.iter().position(|row| {
                slot != 0
                    && favorites
                        .get(&row.id)
                        .is_some_and(|v| u32::from(*v) == slot)
            })
        } else {
            usize::try_from(slot)
                .ok()
                .filter(|&index| index < rows.len())
        }
    };
    let source = find(request.source_fixed, request.source)?;
    let target = find(request.target_fixed, request.target);
    let moved = rows[source].id;
    match target {
        None if request.target_fixed => {
            favorites.insert(moved, request.target as u8);
        }
        None => return None,
        Some(target) if request.swap || request.target_fixed => {
            let other = rows[target].id;
            let source_favorite = favorites.get(&moved).copied().unwrap_or(0);
            let target_favorite = favorites.get(&other).copied().unwrap_or(0);
            rows.swap(source, target);
            favorites.remove(&moved);
            favorites.remove(&other);
            if target_favorite != 0 {
                favorites.insert(moved, target_favorite);
            }
            if source_favorite != 0 && moved != other {
                favorites.insert(other, source_favorite);
            }
        }
        Some(mut target) => {
            if request.source_fixed {
                favorites.remove(&moved);
            }
            if source != target {
                if !request.before {
                    target += 1;
                }
                if source < target {
                    target -= 1;
                }
                let moved = rows.remove(source);
                rows.insert(target, moved);
            }
        }
    }
    for (row, slot) in rows.iter_mut().zip(roster.iter().map(|row| row.slot)) {
        row.slot = slot;
        row.favorite_slot = favorites.get(&row.id).copied().unwrap_or(0);
    }
    Some(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(id: u16, slot: u16, favorite_slot: u8) -> CharacterRecord {
        CharacterRecord {
            id,
            account_id: "owner".to_owned(),
            slot,
            name: format!("Role{id}"),
            level: 1,
            job: 0,
            state_json: format!("{{ \"value\" : {id} }}"),
            favorite_slot,
            other: Default::default(),
        }
    }
    fn request(
        swap: bool,
        before: bool,
        source_fixed: bool,
        source: u32,
        target_fixed: bool,
        target: u32,
    ) -> OrderRequest {
        OrderRequest {
            swap,
            before,
            source_fixed,
            source,
            target_fixed,
            target,
        }
    }
    fn view(rows: &[CharacterRecord]) -> Vec<(u16, u16, u8)> {
        rows.iter()
            .map(|row| (row.id, row.slot, row.favorite_slot))
            .collect()
    }
    #[test]
    fn order_preserves_ids_slots_and_character_bytes() {
        let rows = vec![row(1, 0, 2), row(2, 3, 0), row(3, 5, 4)];
        let changed = plan("owner", &rows, &request(true, false, false, 0, false, 2)).unwrap();
        assert_eq!(view(&changed), vec![(3, 0, 2), (2, 3, 0), (1, 5, 4)]);
        for item in &changed {
            let original = rows.iter().find(|r| r.id == item.id).unwrap();
            assert_eq!(item.state_json, original.state_json);
            assert_eq!(item.name, original.name);
        }
        let inserted = plan("owner", &rows, &request(false, true, false, 2, false, 0)).unwrap();
        assert_eq!(view(&inserted), vec![(3, 0, 4), (1, 3, 2), (2, 5, 0)]);
        let removed = plan("owner", &rows, &request(false, false, true, 2, false, 2)).unwrap();
        assert_eq!(view(&removed), vec![(2, 0, 0), (3, 3, 4), (1, 5, 0)]);
        let favorite = plan("owner", &rows, &request(false, false, false, 1, true, 1)).unwrap();
        assert_eq!(view(&favorite), vec![(1, 0, 2), (2, 3, 1), (3, 5, 4)]);
        assert!(plan("other", &rows, &request(true, false, false, 0, false, 2)).is_none());
        assert!(plan("owner", &rows, &request(false, false, false, 0, true, 6)).is_none());
        assert!(plan("owner", &rows, &request(false, false, false, 9, false, 0)).is_none());
    }
    #[test]
    fn order_layouts_validate_absolute_lengths_and_padding() {
        let swap = [1, 0, 1, 0, 0, 0, 1, 3, 0, 0, 0];
        assert_eq!(
            OrderRequest::read(&swap),
            Some(request(true, false, false, 1, true, 3))
        );
        let insert = [0, 1, 1, 2, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(
            OrderRequest::read(&insert),
            Some(request(false, true, true, 2, false, 0))
        );
        let mut padded = insert.to_vec();
        padded.extend([0, 0, 1]);
        assert!(OrderRequest::read(&padded).is_none());
        assert!(OrderRequest::read(&[]).is_none());
        assert!(OrderRequest::read(&[0; 17]).is_none());
    }
}

#[cfg(test)]
mod source_tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};
    use serde_json::Value;
    #[test]
    #[ignore = "requires pinned source planner output from isolated focused CI"]
    fn character_order_source_parity() {
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_ROLE_ORDER_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
        );
        let cases = source["Cases"].as_array().unwrap();
        assert_eq!(cases.len(), 19);
        for case in cases {
            let before: Vec<CharacterRecord> =
                serde_json::from_value(case["Before"].clone()).unwrap();
            let data = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let changed =
                OrderRequest::read(&data).and_then(|request| plan("owner", &before, &request));
            let target: Option<Vec<CharacterRecord>> =
                serde_json::from_value(case["After"].clone()).unwrap();
            assert_eq!(changed, target, "{}", case["Name"]);
            for after in changed.into_iter().flatten() {
                let old = before.iter().find(|row| row.id == after.id).unwrap();
                assert_eq!(after.state_json, old.state_json);
                assert_eq!(after.account_id, old.account_id);
            }
        }
        println!("NATIVE_CHARACTER_ORDER_SOURCE_PASS cases={}", cases.len());
    }
}
