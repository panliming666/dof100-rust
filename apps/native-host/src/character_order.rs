//! Ordinary original C295 roster placement. Display indices are never role IDs.
use crate::store::CharacterRecord;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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
        let mut full = [0u8; 16];
        full[..body.len()].copy_from_slice(body);
        if full[0] > 1 {
            return None;
        }
        let swap = full[0] == 1;
        let offset = if swap { 1 } else { 2 };
        if (!swap && full[1] > 1)
            || full[offset] > 1
            || full[offset + 5] > 1
            || full[offset + 10..].iter().any(|&byte| byte != 0)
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

pub(crate) fn plan(
    roster: &[CharacterRecord],
    request: OrderRequest,
) -> Option<Vec<CharacterRecord>> {
    if request.target_fixed && !(1..=5).contains(&request.target) {
        return None;
    }
    let mut rows = roster.to_vec();
    let mut favorites: BTreeMap<_, _> = rows
        .iter()
        .filter(|row| row.favorite_slot != 0)
        .map(|row| (row.id, row.favorite_slot))
        .collect();
    let find = |fixed, value| {
        if fixed {
            rows.iter().position(|row| {
                value != 0 && u32::from(favorites.get(&row.id).copied().unwrap_or(0)) == value
            })
        } else {
            usize::try_from(value).ok().filter(|&i| i < rows.len())
        }
    };
    let source = find(request.source_fixed, request.source)?;
    let target = find(request.target_fixed, request.target);
    if target.is_none() && !request.target_fixed {
        return None;
    }
    let moved = rows[source].id;
    if let Some(mut target) = target {
        if request.swap || request.target_fixed {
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
        } else {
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
                let role = rows.remove(source);
                rows.insert(target, role);
            }
        }
    } else {
        favorites.insert(moved, u8::try_from(request.target).ok()?);
    }
    let mut slots: Vec<_> = roster.iter().map(|row| row.slot).collect();
    slots.sort_unstable();
    for (row, slot) in rows.iter_mut().zip(slots) {
        row.slot = slot;
        row.favorite_slot = favorites.get(&row.id).copied().unwrap_or(0);
    }
    Some(rows)
}

#[derive(Clone, Debug)]
pub(crate) struct Replay {
    pub sequence: u16,
    pub owner: String,
    pub request: OrderRequest,
    pub success: bool,
}
