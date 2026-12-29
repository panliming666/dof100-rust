//! Original C4 account quest and story-book synchronization.
use crate::{
    quests::{accepted_ids, ids},
    selection_switch::commit_projection,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::OnceLock;

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    commit: String,
    rows: Vec<Quest>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Quest {
    id: u32,
    account_wide: bool,
    book_item: u32,
}
static CATALOG: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    CATALOG
        .get_or_init(|| {
            let value: Catalog =
                serde_json::from_str(include_str!("../resources/native-entry/quest-catalog.json"))
                    .map_err(|_| invalid())?;
            if value.commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f" {
                return Err(invalid());
            }
            Ok(value)
        })
        .as_ref()
        .map_err(Clone::clone)
}
pub fn shared_quest_ids() -> Result<BTreeSet<u32>, StoreError> {
    Ok(catalog()?
        .rows
        .iter()
        .filter(|q| q.account_wide)
        .map(|q| q.id)
        .chain([8895, 8896, 9758, 9759])
        .collect())
}
pub fn story_quest_ids() -> Result<BTreeSet<u32>, StoreError> {
    Ok(catalog()?
        .rows
        .iter()
        .filter(|q| q.book_item != 0)
        .map(|q| q.id)
        .collect())
}
fn account_int(account: Option<&Value>, key: &str) -> Result<i32, StoreError> {
    account.and_then(|a| a.get(key)).map_or(Ok(0), |v| {
        v.as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .ok_or_else(invalid)
    })
}
fn distinct(values: impl IntoIterator<Item = u32>) -> Vec<u32> {
    let mut seen = BTreeSet::new();
    values.into_iter().filter(|v| seen.insert(*v)).collect()
}
fn books(
    row: &CharacterRecord,
    valid: &BTreeSet<u32>,
    projected: bool,
) -> Result<BTreeSet<u32>, StoreError> {
    if !projected && !row.state_json.contains("\"story_books\"") {
        return Ok(BTreeSet::new());
    }
    Ok(ids(&row.state()?, "story_books")?
        .into_iter()
        .filter(|v| valid.contains(v))
        .collect())
}
/// Roster is physical authority; fixed-material projection affects only the
/// original literal-key story-book gate, never the returned physical bag.
pub fn synchronize_account_quests(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<(CharacterRecord, bool), StoreError> {
    if row.account_id != snapshot.account.id {
        return Err(invalid());
    }
    let mut roster = snapshot
        .characters
        .iter()
        .filter(|r| r.account_id == row.account_id)
        .collect::<Vec<_>>();
    roster.sort_by_key(|r| r.slot);
    if !roster.iter().any(|r| r.id == row.id) {
        return Err(invalid());
    }
    let shared_ids = shared_quest_ids()?;
    let mut shared = Vec::new();
    for member in &roster {
        let member = if member.id == row.id { row } else { *member };
        shared.extend(
            ids(&member.state()?, "completed_quests")?
                .into_iter()
                .filter(|id| shared_ids.contains(id)),
        );
    }
    let adventure = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|v| v.get(&row.account_id))
        .filter(|v| !v.is_null());
    if adventure.is_some_and(|v| !v.is_object()) {
        return Err(invalid());
    }
    for (key, first, count) in [
        ("TreeQuests", 9758, 2),
        ("NeoQuests", 8891, 3),
        ("SanctuaryQuests", 17000, 5),
    ] {
        let mask = account_int(adventure, key)?;
        shared.extend(
            (0..count)
                .filter(|n| mask & (1 << n) != 0)
                .map(|n| first + n),
        );
    }
    let shared = distinct(shared);
    let valid_books = story_quest_ids()?;
    let projected = snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(|v| v.get(&row.account_id))
        .and_then(|v| v.get("Counts"))
        .and_then(Value::as_array)
        .is_some_and(|counts| counts.iter().any(|v| v.as_i64().is_some_and(|v| v > 0)));
    let mut all_books = BTreeSet::new();
    for member in roster {
        let member = if member.id == row.id { row } else { member };
        all_books.extend(books(member, &valid_books, projected)?);
    }
    let mut state = row.state()?;
    let completed = ids(&state, "completed_quests")?;
    let accepted = accepted_ids(&state)?;
    let mut changed = false;
    if shared.iter().any(|v| !completed.contains(v)) || accepted.iter().any(|v| shared.contains(v))
    {
        state["accepted_quests"] = json!(distinct(
            accepted.iter().copied().filter(|v| !shared.contains(v))
        ));
        state["completed_quests"] = json!(distinct(
            completed.into_iter().chain(shared.iter().copied())
        ));
        changed = true;
    }
    if !shared.contains(&17004) && accepted.contains(&17004) {
        let mask = account_int(adventure, "SanctuaryKills")?;
        if mask != 0 {
            let mut next = state.clone();
            if !next.get("epic_hunt_counts").is_some_and(Value::is_object) {
                next["epic_hunt_counts"] = json!({});
            }
            if !next["epic_hunt_counts"]
                .get("17004")
                .is_some_and(Value::is_array)
            {
                next["epic_hunt_counts"]["17004"] = json!([0, 0, 0]);
            }
            let counts = next["epic_hunt_counts"]["17004"]
                .as_array_mut()
                .ok_or_else(invalid)?;
            if counts.len() == 3 {
                let mut hunt_changed = false;
                for (index, value) in counts.iter_mut().enumerate() {
                    if mask & (1 << index) == 0 {
                        continue;
                    }
                    let count = if value.is_null() {
                        0
                    } else {
                        value
                            .as_i64()
                            .and_then(|n| i32::try_from(n).ok())
                            .ok_or_else(invalid)?
                    };
                    if count < 1 {
                        *value = json!(1);
                        hunt_changed = true;
                    }
                }
                if hunt_changed {
                    state = next;
                    changed = true;
                }
            }
        }
    }
    if !all_books.is_empty() && !all_books.is_subset(&books(row, &valid_books, projected)?) {
        state["story_books"] = json!(all_books);
        changed = true;
    }
    if !changed {
        return Ok((row.clone(), false));
    }
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok((commit_projection(snapshot, row, &next, now)?, true))
}

#[cfg(test)]
mod story_catalog_label_tests {
    use super::*;

    #[test]
    fn original_ordinary_story_book_catalog_membership() {
        // Read the already pinned metadata. No role, quest state, item
        // instance, use, availability, completion or acceptance is observed.
        let mut pairs = catalog()
            .unwrap()
            .rows
            .iter()
            .filter(|row| row.book_item != 0)
            .map(|row| (row.id, row.book_item))
            .collect::<Vec<_>>();
        pairs.sort_unstable();
        let quests = story_quest_ids().unwrap();
        let items = pairs
            .iter()
            .map(|(_, item)| i64::from(*item))
            .collect::<BTreeSet<_>>();
        assert_eq!(pairs.len(), 53);
        assert_eq!(quests.len(), 53);
        assert_eq!(items.len(), 53);
        let mut item_probes = BTreeSet::from([i64::MIN, -1, 0, i64::from(u32::MAX), i64::MAX]);
        let mut quest_probes = BTreeSet::from([0, u32::MAX]);
        for &(quest, item) in &pairs {
            let item = i64::from(item);
            item_probes.extend([item - 1, item, item + 1]);
            quest_probes.extend([quest - 1, quest, quest + 1]);
        }
        assert_eq!(item_probes.len(), 66);
        assert_eq!(quest_probes.len(), 63);
        let mut digest = 14_695_981_039_346_656_037u64;
        let mut mix = |bytes: &[u8]| {
            for byte in bytes {
                digest = (digest ^ u64::from(*byte)).wrapping_mul(1_099_511_628_211);
            }
        };
        for (quest, item) in pairs {
            mix(&quest.to_le_bytes());
            mix(&item.to_le_bytes());
        }
        for item in item_probes {
            let known = u32::from(items.contains(&item));
            mix(&item.to_le_bytes());
            mix(&known.to_le_bytes());
        }
        for quest in quest_probes {
            let known = u32::from(quests.contains(&quest));
            mix(&quest.to_le_bytes());
            mix(&known.to_le_bytes());
        }
        assert_eq!(format!("{digest:016x}"), "31dd2812818b233c");
    }
}
