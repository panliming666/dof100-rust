//! Original two-group elite-party display, preserving unavailable positions.
use crate::store::{NativeAccountSnapshot, StoreError};
use dof100_domain::FatigueDay;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Selections {
    groups: BTreeMap<i32, Party>,
    day: i32,
    deployed: BTreeMap<i32, i32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Party {
    members: Vec<Option<Member>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Member {
    character: i32,
    skills: Vec<i32>,
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
pub fn elite1762_body(snapshot: &NativeAccountSnapshot, now: i64) -> Result<Vec<u8>, StoreError> {
    if !(0..=253_402_271_999).contains(&now)
        || snapshot
            .characters
            .iter()
            .any(|r| r.account_id != snapshot.account.id)
    {
        return Err(invalid());
    }
    let stored = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|v| v.get(&snapshot.account.id))
        .and_then(|v| v.get("EliteState"));
    let stored = stored
        .map_or(Some(""), serde_json::Value::as_str)
        .ok_or_else(invalid)?;
    let mut state = if stored.is_empty() {
        Selections::default()
    } else {
        serde_json::from_str::<Option<Selections>>(stored)
            .map_err(|_| invalid())?
            .unwrap_or_default()
    };
    let today = i32::try_from(FatigueDay::from_unix_seconds(now).ordinal() + 719_162)
        .map_err(|_| invalid())?;
    if state.day < today {
        state.day = today;
        state.deployed.clear();
    }
    const FLAGS: [u8; 16] = [62, 30, 62, 62, 30, 30, 30, 30, 62, 2, 2, 62, 30, 30, 30, 30];
    let mut candidates = BTreeMap::new();
    for row in &snapshot.characters {
        let raw = row.state()?;
        let grow = raw
            .get("grow_type")
            .map_or(Some(0), serde_json::Value::as_u64)
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(invalid)?;
        let branch = if matches!(row.job, 9 | 10) {
            1
        } else {
            grow & 15
        };
        let stage = grow >> 4 & 7;
        if row.level == 100
            && matches!(stage, 2 | 3)
            && branch < 8
            && FLAGS
                .get(usize::from(row.job))
                .is_some_and(|&mask| mask & (1 << branch) != 0)
        {
            candidates.insert(
                i32::from(row.id),
                i32::from(row.job) * 16 + i32::from(branch),
            );
        }
    }
    let mut out = vec![0; 1 + 2 * 0x213];
    out[0] = 2;
    let mut used = BTreeSet::new();
    for group in 1..=2i32 {
        let block = &mut out[1 + (group as usize - 1) * 0x213..1 + group as usize * 0x213];
        block[13..15].copy_from_slice(&(group as u16).to_le_bytes());
        block[35..51].fill(255);
        let mut jobs = BTreeSet::new();
        let Some(party) = state.groups.get(&group) else {
            continue;
        };
        for (index, member) in party.members.iter().take(3).enumerate() {
            let Some(member) = member else { continue };
            let Some(&job) = candidates.get(&member.character) else {
                continue;
            };
            if state
                .deployed
                .get(&member.character)
                .copied()
                .unwrap_or(group)
                != group
                || used.contains(&member.character)
                || !jobs.insert(job)
            {
                continue;
            }
            used.insert(member.character);
            let slot = index + 1;
            block[35 + slot * 4..39 + slot * 4].copy_from_slice(&member.character.to_le_bytes());
            for (index, skill) in member.skills.iter().take(30).enumerate() {
                let at = 51 + 4 * (slot * 30 + index);
                block[at..at + 4].copy_from_slice(&skill.to_le_bytes());
            }
        }
    }
    Ok(out)
}
