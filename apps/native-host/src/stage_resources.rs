//! Server-side plans from the reviewed private 86/90 package. Plans refine
//! native eligibility; they are never a substitute for an authenticated session,
//! a supported maze, or a transaction committing the original inventory.
use dof100_domain::content_stage::ContentStage;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, Read},
    path::Path,
};

mod hell;
mod starter;
pub use hell::*;
pub use starter::*;

pub(crate) fn read<T: serde::de::DeserializeOwned>(
    root: &Path,
    file: &str,
    hash: &str,
) -> io::Result<T> {
    let f = fs::File::open(root.join(file))?;
    if !f.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    let mut raw = Vec::new();
    let limit = if file == "collection95.json" && crate::campaign86::p_profile() {
        8_388_608
    } else {
        1_048_576
    };
    f.take(limit as u64 + 1).read_to_end(&mut raw)?;
    if raw.len() > limit || format!("{:x}", Sha256::digest(&raw)) != hash {
        return Err(io::Error::new(io::ErrorKind::InvalidData, file));
    }
    serde_json::from_slice(&raw).map_err(io::Error::other)
}

#[derive(Debug, Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Ordinary,
    Quest,
    LevelAcceleration,
    HellParty,
    TimeRift,
    ParticularHell,
    Tournament,
    WeddingCouple,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Gate {
    town_id: u32,
    area_id: u32,
    permission: Vec<Vec<serde_json::Value>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct EntryFile {
    routes: Vec<Route>,
    gates_by_worldmap_id: BTreeMap<u32, Vec<Gate>>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Route {
    pub town_id: Option<u32>,
    pub area_id: Option<u32>,
    pub dungeon_id: u32,
    pub worldmap_id: u32,
    pub stage: u8,
    pub minimum_level: u8,
    pub mode: Mode,
    condition: String,
    quest_id: i32,
    pub hell_quest_ids: Vec<u32>,
    pub required_item_raw: Vec<u32>,
    pub designated_difficulty: Vec<u8>,
    pub party_limit_raw: Vec<u8>,
    pub difficulty_level_raw: Vec<i32>,
    pub dungeon_path: String,
}
impl Route {
    /// Original mandatory item, independent of the additional hell-party cost.
    /// Preserve the third field for the native mode's consumption policy.
    pub fn required_item(&self) -> Option<(u32, u32, u32)> {
        match self.required_item_raw.as_slice() {
            &[id, count, flag] => Some((id, count, flag)),
            _ => None,
        }
    }
}
pub struct EntryContext<'a> {
    pub town: u32,
    pub area: u32,
    pub worldmap: u32,
    pub dungeon: u32,
    pub mode: Mode,
    pub difficulty: u8,
    pub account: ContentStage,
    pub release: ContentStage,
    pub level: u8,
    pub party_size: u8,
    pub completed: &'a BTreeSet<u32>,
    pub active: &'a BTreeSet<u32>,
}
impl Gate {
    fn allows(&self, c: &EntryContext<'_>) -> bool {
        self.town_id == c.town
            && self.area_id == c.area
            && self.permission.iter().all(|p| {
                let Some([tag, min]) = p.get(..2) else {
                    return false;
                };
                if tag != "[need level]" || min.as_u64().is_none_or(|n| n > u64::from(c.level)) {
                    return false;
                }
                match &p[2..] {
                    [] => true,
                    [start, ids @ .., end] if start == "[need quest]" && end == "[/need quest]" => {
                        ids.iter().all(|q| {
                            q.as_u64()
                                .is_some_and(|id| c.completed.contains(&(id as u32)))
                        })
                    }
                    _ => false,
                }
            })
    }
}
/// Optional, pinned operator pack. A broken installation must never turn into
/// an unrestricted or partially loaded catalog.
pub fn configured() -> Result<Option<&'static StageResources>, crate::store::StoreError> {
    use crate::store::StoreError;
    static PACK: std::sync::OnceLock<Result<Option<StageResources>, StoreError>> =
        std::sync::OnceLock::new();
    PACK.get_or_init(|| {
        std::env::var_os("DNF100_STAGE_RESOURCES")
            .map(|dir| StageResources::load(Path::new(&dir)).map_err(|_| StoreError::InvalidRecord))
            .transpose()
    })
    .as_ref()
    .map(Option::as_ref)
    .map_err(|e| *e)
}

pub struct StageResources {
    entries: EntryFile,
    pub hell: HellCatalog,
    pub starter: StarterCatalog,
}
impl StageResources {
    pub fn load(dir: &Path) -> io::Result<Self> {
        let entries = read(
            dir,
            "entry-routes.json",
            "346b539d8f38382d7a89878992598d5065c734cc5a0b6892dffac6a2a5d87a83",
        )?;
        Ok(Self {
            entries,
            hell: HellCatalog::load(dir)?,
            starter: StarterCatalog::load(dir)?,
        })
    }
    pub fn coverage(&self, stage: ContentStage) -> (usize, usize) {
        let mut ids = BTreeSet::new();
        let mut linked = BTreeSet::new();
        for r in &self.entries.routes {
            if r.stage <= stage.max_level() {
                ids.insert(r.dungeon_id);
                if r.town_id.is_some() && r.area_id.is_some() {
                    linked.insert(r.dungeon_id);
                }
            }
        }
        (linked.len(), ids.len())
    }
    /// Match the full tuple. A route with no current gate is metadata only.
    pub fn resolve(&self, c: &EntryContext<'_>) -> Option<&Route> {
        let cap = c.account.max_level().min(c.release.max_level()).min(90);
        if c.level == 0
            || c.level > cap
            || c.party_size == 0
            || c.party_size > 4
            || c.difficulty > 4
            || !self
                .entries
                .gates_by_worldmap_id
                .get(&c.worldmap)?
                .iter()
                .any(|g| g.allows(c))
        {
            return None;
        }
        self.entries.routes.iter().find(|r| {
            r.dungeon_id == c.dungeon
                && r.worldmap_id == c.worldmap
                && r.town_id == Some(c.town)
                && r.area_id == Some(c.area)
                && r.mode == c.mode
                && r.stage <= cap
                && c.level >= r.minimum_level
                && r.party_limit_raw.first().is_none_or(|m| c.party_size <= *m)
                && (r.designated_difficulty.is_empty()
                    || r.designated_difficulty.contains(&c.difficulty))
                && r.hell_quest_ids.iter().all(|q| c.completed.contains(q))
                && match r.condition.as_str() {
                    "none" => r.quest_id == -1,
                    "[in progress]" => c.active.contains(&(r.quest_id as u32)),
                    // The 95 inferno gate accepts the regional hell quest for
                    // the introduction. It still requires the region itself.
                    "[is clear quest]" if r.mode == Mode::TimeRift && r.quest_id == 10108 => {
                        c.completed.contains(&2002)
                    }
                    "required_quest" | "[is clear quest]" => {
                        c.completed.contains(&(r.quest_id as u32))
                    }
                    _ => false,
                }
        })
    }
    pub fn routes(&self) -> &[Route] {
        &self.entries.routes
    }
}

fn draw<'a, T>(
    rows: &'a [T],
    weight: impl Fn(&T) -> u32,
    rng: &mut impl FnMut(u32) -> u32,
) -> Option<&'a T> {
    let total = rows
        .iter()
        .try_fold(0u32, |sum, item| sum.checked_add(weight(item)))?;
    if total == 0 {
        return None;
    }
    let mut roll = rng(total);
    for row in rows {
        let w = weight(row);
        if roll < w {
            return Some(row);
        }
        roll -= w
    }
    None
}

#[cfg(test)]
mod tests {
    use super::draw;

    #[test]
    fn weighted_draw_uses_half_open_intervals_and_checked_total() {
        let weights = [2, 0, 3];
        for (roll, expected) in [
            (0, Some(&2)),
            (1, Some(&2)),
            (2, Some(&3)),
            (4, Some(&3)),
            (5, None),
        ] {
            assert_eq!(
                draw(&weights, |&x| x, &mut |n| {
                    assert_eq!(n, 5);
                    roll
                }),
                expected
            );
        }
        for weights in [[0, 0], [u32::MAX, 1]] {
            assert!(draw(&weights, |&x| x, &mut |_| panic!("invalid total")).is_none());
        }
    }
}
