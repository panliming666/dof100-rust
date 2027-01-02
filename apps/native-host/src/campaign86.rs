//! Optional private PVF campaign. The index is data, never authority to grant a
//! quest, select an arbitrary map, or replace an existing specialised handler.
#[cfg(test)]
mod early_tests;
mod live;
mod objectives;
mod route;
pub(crate) mod second;
#[cfg(test)]
mod tests;
use crate::{
    ordinary3_entry::{Ordinary3Cell, Ordinary3Layout},
    quest_complete::Rewards,
    quests::{self, NativeQuestCatalog},
    store::{CharacterRecord, StoreError},
};
pub(crate) mod expedition;
pub(crate) use live::{award, boss, requested};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::OnceLock,
};

const HASH: &str = "980deff3a250963be58a48d0b9699da085967d6c182af243f98d8d5aa07a83da";
const INVALID: StoreError = StoreError::InvalidRecord;

#[derive(Deserialize)]
pub struct Node {
    pub level: u8,
    pub kind: String,
    pub sub: i32,
    pub data: Vec<i64>,
    npc: Vec<(u32, u32)>,
    pub hunt: Vec<Hunt>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Hunt {
    pub dungeon: i32,
    pub monster: i32,
    pub count: u32,
    pub kind: i32,
    pub boss_only: bool,
    pub difficulty: i32,
    pub dungeons: Option<Vec<u32>>,
    pub area: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Room {
    pub id: u32,
    pub monsters: Vec<[u32; 6]>,
    pub enemies: BTreeSet<u32>,
    #[serde(default)]
    pub teams: BTreeMap<u32, u32>,
    #[serde(default)]
    pub indexes: BTreeMap<u32, u32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Step {
    parent: u32,
    sub_quest: u32,
    map_id: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Door {
    gate: u32,
    level: u32,
    active: Vec<u32>,
    finished: Vec<u32>,
    lock_quest: u32,
    difficulty_mask: u32,
    fixed_difficulty: i32,
    start_cost: u32,
    party: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Gate {
    id: u32,
    level: u32,
    finished: u32,
    alternative: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Location {
    town: u32,
    area: u32,
    gate: Gate,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Entry {
    dungeon: u32,
    door: Option<Door>,
    clear_experience: Vec<u32>,
    layouts: Vec<Ordinary3Layout>,
}
#[derive(Default, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Directory {
    gates: Vec<Location>,
    entries: Vec<Entry>,
}
#[derive(Deserialize)]
pub struct Campaign {
    collections: BTreeMap<u32, objectives::Collection>,
    objects: Vec<[u32; 5]>,
    destinations: Vec<[i32; 7]>,
    pub nodes: BTreeMap<u32, Node>,
    pub rooms: BTreeMap<u32, Room>,
    grids: BTreeMap<u32, Vec<String>>,
    pub(crate) awards: Rewards,
    steps: Vec<Step>,
    ranges: BTreeMap<u32, Vec<i32>>,
    #[serde(skip)]
    directory: Directory,
    #[serde(skip)]
    second: second::Catalog,
}
/// The independent client profile keeps original IDs and awakening rewards,
/// but replaces the material and dungeon objectives with one shared payment.
pub const SINGLE_PVF: &str = "E3E50D5E769FC4363C5317002B6CA9535B139543A12A0A186EF7B14114C9FA04";
pub const J_PVF: &str = "9ED0EC04E15ACAC395CCC868A1AFFFA7EEB4663849DE44B3D586B33DCB39C2E1";
pub const K_PVF: &str = "C6DCA0B2B10E2CA803654BD198CE451FE68C3E667FDE4B5AB951E2DE40C6E427";
pub const L_PVF: &str = "433C7E0BA26AE009C8ED2CDB7F17453BE9A2D0A442478021D6DDF1379FF0106E";
pub const M_PVF: &str = "C7D70DC238F65C58ADC81BE84C8BC364D931EE59781ACA9664D3A823F58341D3";
pub const N_PVF: &str = "A6C71A25C1D14866966CCF39CB26FD4F5E987991D71D130C8BA9EAFDC2666241";

pub const T_PVF: &str = "B531FAC7B1F71DAC2A26240D30FF521AE201EB26D356D87B443CB6B25828B378";

pub fn t_profile() -> bool {
    static T: OnceLock<bool> = OnceLock::new();
    *T.get_or_init(|| {
        std::env::var_os("DNF100_STORY86_DIR").is_some()
            && std::env::var("DNF100_PVF_SHA256").is_ok_and(|v| v.eq_ignore_ascii_case(T_PVF))
    })
}

pub const S_PVF: &str = "88C6B9DD0E685E7BD564265483230D98C2DD210F5798244660085D418D6EA8F3";

pub fn s_profile() -> bool {
    static S: OnceLock<bool> = OnceLock::new();
    *S.get_or_init(|| {
        t_profile()
            || std::env::var_os("DNF100_STORY86_DIR").is_some()
                && std::env::var("DNF100_PVF_SHA256").is_ok_and(|v| v.eq_ignore_ascii_case(S_PVF))
    })
}

pub const R_PVF: &str = "AE338435FD91B680173369A5B8FA8786E2510D3D4CEE78852AC2F6EAED23794F";

pub fn r_profile() -> bool {
    static R: OnceLock<bool> = OnceLock::new();
    *R.get_or_init(|| {
        s_profile()
            || std::env::var_os("DNF100_STORY86_DIR").is_some()
                && std::env::var("DNF100_PVF_SHA256").is_ok_and(|v| v.eq_ignore_ascii_case(R_PVF))
    })
}

pub const Q_PVF: &str = "9DF5544FEB1087736BDB7032500DB7BDCF2286FD3429C17EF7A6E86C9B0DC216";

pub fn q_profile() -> bool {
    static Q: OnceLock<bool> = OnceLock::new();
    *Q.get_or_init(|| {
        r_profile()
            || std::env::var_os("DNF100_STORY86_DIR").is_some()
                && std::env::var("DNF100_PVF_SHA256").is_ok_and(|v| v.eq_ignore_ascii_case(Q_PVF))
    })
}

pub const P_PVF: &str = "7634E34F9CA9DFB4426B73463D3864458117AC566646E349D6015CF16938676D";

pub fn p_profile() -> bool {
    static P: OnceLock<bool> = OnceLock::new();
    *P.get_or_init(|| {
        q_profile()
            || std::env::var_os("DNF100_STORY86_DIR").is_some()
                && std::env::var("DNF100_PVF_SHA256").is_ok_and(|v| v.eq_ignore_ascii_case(P_PVF))
    })
}

pub const O_PVF: &str = "EC30D8B5777DEA97227204ACB372A3D8A5A826EF71071E542ECB9DD6F3ECAF4A";

pub fn o_profile() -> bool {
    static O: OnceLock<bool> = OnceLock::new();
    *O.get_or_init(|| {
        p_profile()
            || std::env::var_os("DNF100_STORY86_DIR").is_some()
                && std::env::var("DNF100_PVF_SHA256").is_ok_and(|v| v.eq_ignore_ascii_case(O_PVF))
    })
}

pub fn n_profile() -> bool {
    static N: OnceLock<bool> = OnceLock::new();
    *N.get_or_init(|| {
        o_profile()
            || std::env::var_os("DNF100_STORY86_DIR").is_some()
                && std::env::var("DNF100_PVF_SHA256").is_ok_and(|v| v.eq_ignore_ascii_case(N_PVF))
    })
}

/// K and its successors retain J's campaign and shop indexes and use
/// the fixed rental package and the native jar redemption.
pub fn k_profile() -> bool {
    static K: OnceLock<bool> = OnceLock::new();
    *K.get_or_init(|| {
        std::env::var_os("DNF100_STORY86_DIR").is_some()
            && std::env::var("DNF100_PVF_SHA256").is_ok_and(|v| {
                v.eq_ignore_ascii_case(K_PVF)
                    || v.eq_ignore_ascii_case(L_PVF)
                    || v.eq_ignore_ascii_case(M_PVF)
                    || n_profile()
            })
    })
}
pub fn j_profile() -> bool {
    static PROFILE: OnceLock<bool> = OnceLock::new();
    *PROFILE.get_or_init(|| {
        k_profile()
            || std::env::var_os("DNF100_STORY86_DIR").is_some()
                && std::env::var("DNF100_PVF_SHA256").is_ok_and(|v| v.eq_ignore_ascii_case(J_PVF))
    })
}
// Only the regional unlocks and Operation Hope. Region gates and ticket
// charges still apply when selecting a dungeon.
pub(crate) const CUBE_GATES: [(u32, u8); 7] = [
    (6880, 71),
    (4391, 77),
    (4539, 81),
    (2002, 85),
    (2900, 86),
    (6080, 90),
    (6170, 86),
];
pub(crate) fn cube_gate(id: u32) -> bool {
    j_profile() && CUBE_GATES.iter().any(|q| q.0 == id)
}
pub fn single_awakening() -> bool {
    static PROFILE: OnceLock<bool> = OnceLock::new();
    *PROFILE.get_or_init(|| {
        j_profile()
            || std::env::var_os("DNF100_STORY86_DIR").is_some()
                && std::env::var("DNF100_PVF_SHA256")
                    .is_ok_and(|v| v.eq_ignore_ascii_case(SINGLE_PVF))
    })
}
pub(crate) fn awakening_cost(id: u32) -> bool {
    single_awakening()
        && crate::quests::NativeQuestCatalog::pinned()
            .is_ok_and(|q| matches!(q.awakening(id), 1 | 2))
}
pub fn configured() -> Result<Option<&'static Campaign>, StoreError> {
    static BOOK: OnceLock<Result<Option<Campaign>, StoreError>> = OnceLock::new();
    BOOK.get_or_init(|| {
        std::env::var_os("DNF100_STORY86_DIR")
            .map(|root| Campaign::load(Path::new(&root)))
            .transpose()
    })
    .as_ref()
    .map(Option::as_ref)
    .map_err(|e| *e)
}

mod release;
pub(crate) use release::allows_dungeon;
pub use release::{anton_enabled, validate_release};

pub(crate) fn capped_exp(row: &CharacterRecord, amount: u32) -> Result<u32, StoreError> {
    Ok(crate::premium_reconcile::stage86_remaining(row)?.min(u64::from(amount)) as u32)
}
impl Campaign {
    pub fn load(root: &Path) -> Result<Self, StoreError> {
        let mut book: Self = if single_awakening() {
            crate::stage_resources::read(
                root,
                "story86-cubes.json",
                "76a67dc41078b02fda643001f78dd23d03bf39e974e39b35c0943980613f9323",
            )
        } else {
            crate::stage_resources::read(root, "story86.json", HASH)
        }
        .map_err(|_| INVALID)?;
        let mut dir: Directory =
            Directory::deserialize(crate::ordinary_catalog::source_directory()?)
                .map_err(|_| INVALID)?;
        if single_awakening() {
            book.awards.add_single_awakenings()?;
        } else {
            book.install_second_awakening()?;
        }
        let mut seen = BTreeSet::new();
        for entry in &mut dir.entries {
            entry.layouts.retain(|l| book.grids.contains_key(&l.quest));
            for l in &entry.layouts {
                let grid = &book.grids[&l.quest];
                if !seen.insert(l.quest)
                    || !book.nodes.contains_key(&l.quest)
                    || entry.dungeon != l.dungeon
                    || l.maze == 255
                    || [l.first, l.boss, l.target]
                        .iter()
                        .any(|id| *id != 0 && !l.rooms.iter().any(|c| c.id == *id))
                    || l.rooms.iter().any(|c| {
                        !book.rooms.contains_key(&c.id)
                            || grid
                                .get(c.y as usize)
                                .is_none_or(|r| r.len() <= 2 * c.x as usize)
                    })
                {
                    return Err(INVALID);
                }
            }
        }
        for entry in &mut dir.entries {
            entry.layouts.sort_by_key(|l| l.secondary);
        }
        dir.entries.retain(|e| !e.layouts.is_empty());
        if seen.len() != book.grids.len()
            || seen.is_empty()
            || book.rooms.iter().any(|(&id, r)| {
                id != r.id
                    || r.enemies
                        .iter()
                        .any(|uid| !r.monsters.iter().any(|m| m[0] == *uid))
            })
        {
            return Err(INVALID);
        }
        book.awards.add_entry_quests()?;
        book.directory = dir;
        Ok(book)
    }
    pub(crate) fn auto_step(&self, parent: u32, id: u32) -> bool {
        crate::quest_complete::event_step(id) || self.map_step(parent, id)
    }
    pub(crate) fn map_step(&self, parent: u32, id: u32) -> bool {
        self.steps
            .iter()
            .any(|s| s.parent == parent && s.sub_quest == id)
    }
    pub fn meeting(&self, id: u32) -> Option<&[(u32, u32)]> {
        let n = self.nodes.get(&id)?;
        if !matches!(n.kind.as_str(), "[meet npc]" | "[seek n meet npc]") {
            return None;
        }
        if matches!(id, 3634 | 3688) || (id == 3287 && n.data == [45]) {
            return Some(&[]);
        }
        if id == 3152 && n.data == [2] {
            return Some(&[(38, 1), (68, 0)]);
        }
        if (3618..=3694).contains(&id) {
            match n.data.last() {
                Some(126) => return Some(&[(11, 0)]),
                Some(122) => return Some(&[(11, 1)]),
                _ => {}
            }
        }
        (!n.npc.is_empty()).then_some(&n.npc)
    }
    pub(crate) fn rectangle(&self, id: u32) -> Option<(u16, [i32; 6])> {
        let n = self.nodes.get(&id)?;
        if n.kind != "[reach the range]" {
            return None;
        }
        Some((
            n.level.into(),
            self.ranges.get(&id)?.as_slice().try_into().ok()?,
        ))
    }
    pub fn layout(&self, q: u32) -> Option<&Ordinary3Layout> {
        self.directory
            .entries
            .iter()
            .flat_map(|e| &e.layouts)
            .find(|l| l.quest == q)
    }
    pub fn select(
        &self,
        row: &CharacterRecord,
        town: u32,
        area: u32,
        dungeon: u32,
        difficulty: u8,
    ) -> Result<Option<(&Ordinary3Layout, u8)>, StoreError> {
        if matches!(dungeon, 123 | 124) {
            return self.select_tournament(row, dungeon, difficulty);
        }
        let Some(e) = self.directory.entries.iter().find(|e| e.dungeon == dungeon) else {
            return Ok(None);
        };
        let state = row.state()?;
        let accepted = quests::accepted_ids(&state)?;
        let catalog = NativeQuestCatalog::pinned()?;
        let done: BTreeSet<_> = catalog.effective_completed(row)?.into_iter().collect();
        let level = u32::from(row.level);
        let (gate, diff) = if let Some(door) = &e.door {
            if difficulty > 4
                || door.difficulty_mask & (1 << difficulty) == 0
                || (door.party != 0 && !(dungeon == 5100 && door.party == 1))
                || door.start_cost != 1
                || level < door.level
                || (!door.active.is_empty() && !door.active.iter().any(|q| accepted.contains(q)))
                || (!door.finished.is_empty() && !door.finished.iter().any(|q| done.contains(q)))
                || (door.lock_quest != 0 && done.contains(&door.lock_quest))
            {
                return Ok(None);
            }
            (
                door.gate,
                u8::try_from(door.fixed_difficulty).unwrap_or(difficulty),
            )
        } else if dungeon == 11 && difficulty == 0 {
            (185, 0)
        } else {
            return Ok(None);
        };
        if !self.directory.gates.iter().any(|g| {
            g.gate.id == gate
                && g.town == town
                && g.area == area
                && level >= g.gate.level
                && (g.gate.finished == 0
                    || done.contains(&g.gate.finished)
                    || (g.gate.alternative != 0 && done.contains(&g.gate.alternative)))
        }) {
            return Ok(None);
        }
        for l in &e.layouts {
            let id = l.quest;
            if !awakening_cost(id)
                && accepted.contains(&id)
                && (dungeon != 5100 || self.current_second_step(row, id)?)
                && !done.contains(&id)
                && row.level >= self.nodes[&id].level
                && catalog.requirements_state(id, &done)
                && catalog.acceptance_character_eligible(row, id)?
            {
                return Ok(Some((l, diff)));
            }
        }
        Ok(None)
    }
}
