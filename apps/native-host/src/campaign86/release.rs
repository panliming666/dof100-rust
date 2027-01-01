//! An upper bound on existing entry handlers, never an admission grant.
//! The standalone package has no 90+ reward tables or account migration.
use super::{Campaign, INVALID, StoreError, configured};
use std::{env, sync::OnceLock};

fn switches(stage: Option<&str>, anton: Option<&str>) -> Result<bool, StoreError> {
    if !matches!(stage, None | Some("86")) {
        return Err(INVALID);
    }
    match anton {
        None | Some("0") => Ok(false),
        Some("1") => Ok(true),
        _ => Err(INVALID),
    }
}

fn release() -> Result<bool, StoreError> {
    static VALUE: OnceLock<Result<bool, StoreError>> = OnceLock::new();
    *VALUE.get_or_init(|| {
        let stage = env::var_os("DNF100_STORY86_STAGE");
        let anton = env::var_os("DNF100_STORY86_ANTON");
        switches(
            stage
                .as_ref()
                .map(|v| v.to_str().ok_or(INVALID))
                .transpose()?,
            anton
                .as_ref()
                .map(|v| v.to_str().ok_or(INVALID))
                .transpose()?,
        )
    })
}

pub fn validate_release() -> Result<(), StoreError> {
    release()?;
    if super::single_awakening() {
        crate::game::collection95::validate()?;
        crate::ordinary_gear_wear::validate_epic_wear()?;
    }
    // The level-86 Silent City maps contain level 88/89 monsters.
    // Classify by the pinned entry record, not the monster level.
    if let Some(pack) = crate::stage_resources::configured()? {
        for id in [
            3, 5, 6, 7, 8, 9, 1000, 101, 102, 103, 104, 190, 191, 192, 193, 194,
        ] {
            if !pack.routes().iter().any(|r| {
                r.dungeon_id == id
                    && r.stage == 86
                    && r.mode == crate::stage_resources::Mode::Ordinary
            }) {
                return Err(INVALID);
            }
        }
    }
    Ok(())
}

pub fn anton_enabled() -> bool {
    release() == Ok(true) && matches!(configured(), Ok(Some(_)))
}

fn registered(book: &Campaign, dungeon: u32) -> bool {
    // Never send a later special map to its handler, even if the same ID
    // occurs in a story reference. 5100 still requires a live quest.
    !matches!(
        dungeon,
        9501 | 9502 | 9503 | 9507 | crate::wisdom_pillar::DUNGEON
    ) && (crate::ordinary_catalog::native_ordinary(dungeon)
        || matches!(dungeon, 123 | 124 | 5100)
        || (super::j_profile() && dungeon == 8523)
        || book.directory.entries.iter().any(|e| e.dungeon == dungeon))
}

pub(crate) fn allows_dungeon(dungeon: u32) -> Result<bool, StoreError> {
    Ok(configured()?.is_none_or(|book| registered(book, dungeon)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_loot_and_cards_stay_within_85_equipment() {
        let catalog = crate::quest_progress::NativeQuestProgressCatalog::pinned().unwrap();
        let check = |id: &serde_json::Value| {
            let id = u32::try_from(id.as_u64().unwrap()).unwrap();
            let (slot, _, level) = catalog.equipment(id);
            assert!(
                slot >= 0 && (0..=85).contains(&level),
                "item {id} requires {level}"
            );
        };
        for id in [
            3, 5, 6, 7, 8, 9, 1000, 101, 102, 103, 104, 190, 191, 192, 193, 194,
        ] {
            let data = if id == 3 {
                crate::ordinary3_combat::combat_metadata().unwrap()
            } else {
                serde_json::from_slice(crate::ordinary_catalog::additional(id).unwrap().1.metadata)
                    .unwrap()
            };
            for row in data["Rules"]["Gear"].as_array().unwrap() {
                check(&row[0]);
            }
        }
        let data = crate::ordinary3_settlement::metadata().unwrap();
        for pool in data["CardPools"].as_array().unwrap() {
            if pool["Level"].as_u64().unwrap() <= 86 {
                for item in pool["Items"].as_array().unwrap() {
                    check(item);
                }
            }
        }
    }

    #[test]
    fn release_requires_implemented_stage_and_explicit_raid() {
        assert!(!switches(None, None).unwrap());
        assert!(switches(Some("86"), Some("1")).unwrap());
        for invalid in ["90", "95", "100", "0", ""] {
            assert!(switches(Some(invalid), Some("1")).is_err());
        }
        assert!(switches(Some("86"), Some("true")).is_err());
    }

    #[test]
    #[ignore = "requires private AradForge story86 index"]
    fn stage_checks_take_priority_over_payment() {
        let book = configured().unwrap().unwrap();
        for id in [3, 101, 104, 190, 194, 5100] {
            assert!(allows_dungeon(id).unwrap(), "{id}");
        }
        for entry in &book.directory.entries {
            assert!(registered(book, entry.dungeon), "overlap {}", entry.dungeon);
        }
        for id in [
            9501,
            9502,
            9503,
            9507,
            crate::wisdom_pillar::DUNGEON,
            u32::MAX,
        ] {
            assert!(!allows_dungeon(id).unwrap(), "{id}");
        }
    }
}
