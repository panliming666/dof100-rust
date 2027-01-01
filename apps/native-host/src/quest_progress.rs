//! Original active objective display. It neither grants items nor completes a
//! quest. Static definitions come from the fixed C# dev assembly in Actions.
use crate::{
    pet_inventory::{PetItem, read_pets},
    quests::{NativeQuestCatalog, accepted_ids, faction_visible, ids},
    store::{CharacterRecord, StoreError},
};
use serde::Deserialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

static PINNED: OnceLock<Result<NativeQuestProgressCatalog, StoreError>> = OnceLock::new();
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct NativeQuestProgressCatalog {
    schema: u32,
    source: String,
    branch: String,
    commit: String,
    kinds: BTreeMap<u32, String>,
    wisdom: BTreeSet<u32>,
    hunts: BTreeMap<u32, Hunt>,
    npc: BTreeMap<u32, Npc>,
    collections: BTreeMap<u32, Collection>,
    clears: BTreeMap<u32, Clear>,
    pet_steps: BTreeMap<u32, PetStep>,
    pet_forms: BTreeMap<u32, PetForm>,
    experts: Vec<Expert>,
    title_rules: BTreeMap<u32, Title>,
    title_history: BTreeMap<u32, PastTitle>,
    clone_craft: BTreeMap<i64, [i32; 3]>,
    equipment: Vec<[i64; 4]>,
    avatars: BTreeMap<i64, i32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Hunt {
    targets: Vec<Target>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Target {
    count: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Npc {
    data: Vec<i64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Collection {
    requirements: Vec<i64>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Clear {
    count: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PetStep {
    kind: i32,
    level: i32,
    material: i64,
    amount: i64,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PetForm {
    kind: i32,
    egg: bool,
    max: i32,
    quest: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Expert {
    id: u8,
    quests: Vec<u32>,
    material: i64,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PastTitle {
    prior: u32,
    minimum: u8,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Title {
    min_level: u8,
    count: i32,
    awakening: i32,
    items: Option<Vec<i64>>,
    worn: Option<Vec<Worn>>,
    avatars: i32,
    pets: i32,
}
#[derive(Deserialize)]
struct Worn {
    #[serde(rename = "Item1")]
    slot: i32,
    #[serde(rename = "Item2")]
    grade: i32,
    #[serde(rename = "Item3")]
    level: i32,
}

fn n(value: &Value, key: &str, default: i64) -> i64 {
    value.get(key).and_then(Value::as_i64).unwrap_or(default)
}
fn count(state: &Value, key: &str, id: u32) -> i64 {
    state
        .get(key)
        .and_then(|v| v.get(id.to_string()))
        .and_then(Value::as_i64)
        .unwrap_or(0)
}
/// Original EpicQuests.ClearRemaining uses a typed nullable Int32 read.
/// Unlike other counter families, an existing malformed or out-of-range
/// clear count is not an earned clear and must not be clamped to success.
fn clear_remaining_from_state(state: &Value, id: u32, goal: i32) -> Result<u32, StoreError> {
    let root = state.as_object().ok_or_else(invalid)?;
    let count = match root.get("quest_clear_counts") {
        None | Some(Value::Null) => 0,
        Some(section) => {
            let section = section.as_object().ok_or_else(invalid)?;
            match section.get(&id.to_string()) {
                None | Some(Value::Null) => 0,
                Some(value) => value
                    .as_i64()
                    .and_then(|n| i32::try_from(n).ok())
                    .ok_or_else(invalid)?,
            }
        }
    };
    if goal < 0 {
        return Err(invalid());
    }
    Ok(dof100_domain::native_clear_quests::source_clear_remaining(
        goal as u32,
        count,
    ))
}

fn flag(state: &Value, key: &str, id: u32) -> bool {
    state
        .get(key)
        .and_then(|v| v.get(id.to_string()))
        .and_then(Value::as_bool)
        == Some(true)
}
fn raw_equipment(state: &Value, now: i64) -> Vec<(i32, u32)> {
    let Some(rows) = state.get("equipment").and_then(Value::as_array) else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|v| {
            let numbers = v
                .as_array()?
                .iter()
                .filter_map(Value::as_i64)
                .collect::<Vec<_>>();
            if numbers.len() != 2 || !matches!(numbers[0], 0..=25 | 32) || numbers[1] <= 0 {
                return None;
            }
            if crate::craft::growth_expired(state, 65536 + numbers[0] as i32, numbers[1], now) {
                return None;
            }
            Some((numbers[0] as i32, numbers[1] as u32))
        })
        .collect()
}
fn locked(state: &Value, slot: i32) -> bool {
    ["equipment_lock", "inventory_locks", "sort_lock"]
        .iter()
        .any(|key| {
            state.get(key).filter(|v| !v.is_null()).is_some_and(|v| {
                v.as_object()
                    .is_none_or(|m| m.contains_key(&slot.to_string()))
            })
        })
}
fn bag(state: &Value, now: i64) -> Vec<(i32, i64, i64)> {
    let Some(rows) = state.get("inventory").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::<(i32, i64, i64)>::new();
    for row in rows {
        let Some(row) = row.as_array().filter(|r| r.len() >= 3) else {
            continue;
        };
        let slot = if row[0].is_number() {
            let Some(n) = row[0].as_i64().and_then(|v| i32::try_from(v).ok()) else {
                return Vec::new();
            };
            n
        } else {
            -1
        };
        let item = if row[1].is_number() {
            let Some(n) = row[1].as_i64() else {
                return Vec::new();
            };
            n
        } else {
            0
        };
        let quantity = if row[2].is_number() {
            let Some(n) = row[2].as_i64() else {
                return Vec::new();
            };
            n
        } else {
            0
        };
        if !(slot >= 3 || slot == 1 && item == 1) || item <= 0 || quantity <= 0 {
            continue;
        }
        if item >= 100000000 && crate::craft::growth_expired(state, slot, item, now) {
            continue;
        }
        if !crate::period_inventory::visible(state, slot, item, false, now) {
            continue;
        }
        let fixed = match item {
            10100115 => 369,
            10100116 => 370,
            10099773 => 371,
            10099774 => 372,
            10099775 => 373,
            10099776 => 374,
            _ => slot,
        };
        if matches!(
            item,
            10100115 | 10100116 | 10099773 | 10099774 | 10099775 | 10099776
        ) {
            if let Some(old) = out.iter_mut().find(|r| r.0 == fixed && r.1 == item) {
                old.2 = old.2.wrapping_add(quantity).min(i64::from(i32::MAX));
            } else {
                out.push((fixed, item, quantity));
            }
        } else {
            out.push((slot, item, quantity));
        }
    }
    out
}
// Worn: slot,item,period,purchase; bag: slot,item,period,purchase,count.
fn avatars(state: &Value, key: &str, worn: bool) -> Vec<Vec<i64>> {
    let Some(rows) = state.get(key).and_then(Value::as_array) else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|v| {
            let row = v
                .as_array()
                .filter(|r| r.len() >= if worn { 5 } else { 6 })?;
            let values = row
                .iter()
                .map(|v| v.as_i64().unwrap_or(0))
                .collect::<Vec<_>>();
            (values[0] >= 0
                && values[1] > 0
                && crate::avatar_inventory::valid_period(values[1], values[2])
                && (worn || values[4] > 0))
                .then_some(values)
        })
        .collect()
}
fn active_avatar(period: i64, bought: i64, now: i64) -> bool {
    period == 3 || bought.wrapping_add(crate::avatar_inventory::duration(period)) > now
}

impl NativeQuestProgressCatalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        PINNED
            .get_or_init(|| {
                let mut catalog = Self::from_source_json(include_bytes!(
                    "../resources/native-entry/quest-progress.json"
                ))?;
                if crate::campaign86::single_awakening() {
                    let gates = crate::campaign86::CUBE_GATES
                        .into_iter()
                        .filter(|_| crate::campaign86::j_profile())
                        .map(|(id, _)| (id, 1));
                    for (id, qty) in crate::quests::NativeQuestCatalog::pinned()?
                        .awakening_steps()
                        .map(|(id, _)| (id, 100))
                        .chain(gates)
                    {
                        catalog.kinds.insert(id, "collection".into());
                        catalog.npc.remove(&id);
                        catalog.clears.remove(&id);
                        catalog.wisdom.remove(&id);
                        catalog.collections.insert(
                            id,
                            Collection {
                                requirements: vec![crate::quest_shared_cube::ITEM, qty],
                            },
                        );
                    }
                }
                Ok(catalog)
            })
            .as_ref()
            .map_err(|e| *e)
    }
    pub fn from_source_json(bytes: &[u8]) -> Result<Self, StoreError> {
        if bytes.len() > 16_777_216 {
            return Err(invalid());
        }
        let data: Self = serde_json::from_slice(bytes).map_err(|_| invalid())?;
        if data.schema != 1
            || data.source != "panliming666/dof100"
            || data.branch != "dev"
            || data.commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || data.kinds.len() != 2941
            || data.equipment.len() != 217751
            || data.avatars.len() != 131790
            || data.pet_forms.len() != 1999
            || data.equipment.windows(2).any(|r| r[0][0] >= r[1][0])
            || data.pet_steps.len() != 13
            || data.kinds.values().any(|k| {
                !matches!(
                    k.as_str(),
                    "dazzlement"
                        | "faction"
                        | "trial"
                        | "title"
                        | "production"
                        | "pet"
                        | "expert"
                        | "enlightenment"
                        | "airship"
                        | "duel"
                        | "accept"
                        | "awakening"
                        | "npc"
                        | "collection"
                        | "wedding"
                        | "hunt"
                        | "clear"
                        | "children"
                        | "siroco"
                        | "wisdom"
                )
            })
        {
            return Err(invalid());
        }
        Ok(data)
    }
    pub fn is_pet_step(&self, id: u32) -> bool {
        self.pet_steps.contains_key(&id)
    }
    fn equipped<'a>(&self, pets: &'a [PetItem]) -> Result<Option<&'a PetItem>, StoreError> {
        let mut found = pets.iter().filter(|p| p.slot == 1000);
        let pet = found.next();
        if found.next().is_some() {
            return Err(invalid());
        }
        Ok(pet.filter(|p| !self.pet_forms.get(&p.item).is_some_and(|f| f.egg)))
    }
    pub(crate) fn pet_eligible(
        &self,
        row: &CharacterRecord,
        state: &Value,
        id: u32,
    ) -> Result<bool, StoreError> {
        let Some(step) = self.pet_steps.get(&id) else {
            return Ok(false);
        };
        if !row.state_json.contains("\"pet_inventory\"") {
            return Ok(false);
        }
        let pets = read_pets(row)?;
        let Some(pet) = self.equipped(&pets)?.filter(|p| p.serial > 0) else {
            return Ok(false);
        };
        let Some(form) = self.pet_forms.get(&pet.item) else {
            return Ok(false);
        };
        let serial = state
            .get("pet_quest_serial")
            .and_then(|v| v.get(id.to_string()))
            .map_or(Some(0), Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(invalid)?;
        Ok(!form.egg
            && form.quest
            && form.kind == step.kind
            && i32::from(pet.level) >= step.level
            && (serial == 0 || serial == pet.serial))
    }
    pub(crate) fn equipment(&self, item: u32) -> (i32, i32, i32) {
        self.equipment
            .binary_search_by_key(&i64::from(item), |r| r[0])
            .map(|i| {
                let r = self.equipment[i];
                (r[1] as i32, r[2] as i32, r[3] as i32)
            })
            .unwrap_or((-1, -1, 0))
    }
}
pub struct NativeQuestProgressView<'a> {
    row: &'a CharacterRecord,
    state: Value,
    accepted: Vec<u32>,
    done: Vec<u32>,
    effective: BTreeSet<u32>,
    quests: &'a NativeQuestCatalog,
    catalog: &'a NativeQuestProgressCatalog,
    bag: Vec<(i32, i64, i64)>,
    pets: Vec<PetItem>,
    now: i64,
}
impl<'a> NativeQuestProgressView<'a> {
    pub fn new(
        row: &'a CharacterRecord,
        quests: &'a NativeQuestCatalog,
        catalog: &'a NativeQuestProgressCatalog,
        now: i64,
    ) -> Result<Self, StoreError> {
        let state = row.state()?;
        // Bag reads use the same original period and per-instance resolver as
        // the outgoing inventory; expired supplies never count as quest stock.
        let accepted = accepted_ids(&state)?;
        let done = ids(&state, "completed_quests")?;
        let effective = quests.effective_completed(row)?.into_iter().collect();
        let inventory = bag(&state, now);
        let pets = read_pets(row)?;
        Ok(Self {
            row,
            state,
            accepted,
            done,
            effective,
            quests,
            catalog,
            bag: inventory,
            pets,
            now,
        })
    }
    fn requires(&self, id: u32) -> bool {
        self.quests.requirements_state(id, &self.effective)
    }
    fn eligible(&self, id: u32) -> Result<bool, StoreError> {
        self.quests.character_eligible_state(
            self.row,
            &self.state,
            id,
            &self.accepted,
            &self.effective,
        )
    }
    fn held(&self, item: i64) -> Result<i64, StoreError> {
        if item == 0 {
            return Ok(self
                .state
                .get("gold")
                .and_then(Value::as_i64)
                .and_then(|v| i32::try_from(v).ok())
                .unwrap_or(0)
                .max(0)
                .into());
        }
        self.bag
            .iter()
            .filter(|r| r.1 == item && !locked(&self.state, r.0))
            .try_fold(0i64, |sum, r| sum.checked_add(r.2).ok_or_else(invalid))
    }
    fn wisdom(&self, id: u32) -> bool {
        if !flag(&self.state, "wisdom_map_ready", id) {
            return false;
        }
        if self.catalog.wisdom.contains(&id) {
            return true;
        }
        // A map-only child can be absent from the standalone wisdom list.
        // Require a route-indexed clear and the actual active parent step.
        if id == 3054 && self.row.job == 9 {
            return false;
        }
        let Some(parent) = self.quests.parent_id(id) else {
            return false;
        };
        self.accepted.contains(&id)
            && self.accepted.contains(&parent)
            && !self.done.contains(&parent)
            && self
                .quests
                .next_accept_step(parent, &self.done.iter().copied().collect())
                == Some(id)
            && crate::campaign86::configured()
                .ok()
                .flatten()
                .is_some_and(|book| book.map_step(parent, id))
    }
    fn faction_can_progress(&self, id: u32) -> bool {
        !(3870..=3874).contains(&id)
            || (self.row.level >= 85
                && self.requires(id)
                && !self.done.iter().any(|q| (3870..=3874).contains(q))
                && faction_visible(&self.state, id, &self.accepted, &self.done))
    }
    fn npc_remaining(&self, id: u32) -> Result<u32, StoreError> {
        let min = match id {
            3923..=3925 => 86,
            4844..=4846 | 4852..=4854 => 89,
            12143 => 97,
            _ => 0,
        };
        if !self.faction_can_progress(id)
            || min > 0 && (self.row.level < min || !self.requires(id))
            || matches!(id, 8672 | 8925 | 8935) && (self.row.level < 95 || !self.requires(id))
        {
            return Ok(1);
        }
        let data = &self.catalog.npc.get(&id).ok_or_else(invalid)?.data;
        let entries = data.len().saturating_sub(1) / 2;
        let mut missing = 0i64;
        for pair in data[..entries * 2].chunks_exact(2) {
            missing = missing
                .checked_add((pair[1] - self.held(pair[0])?).max(0))
                .ok_or_else(invalid)?;
        }
        let mut mask = missing.min(511) as u32;
        if !flag(&self.state, "npc_quest_ready", id) {
            mask |= 1 << if entries == 0 { 0 } else { 9 };
        }
        Ok(mask)
    }
    fn clear(&self, id: u32) -> Result<u32, StoreError> {
        let goal = self.catalog.clears.get(&id).ok_or_else(invalid)?.count;
        clear_remaining_from_state(&self.state, id, goal)
    }
    fn title(&self, id: u32) -> Result<u32, StoreError> {
        if let Some(past) = self.catalog.title_history.get(&id) {
            return Ok(u32::from(
                self.row.level < past.minimum || !self.done.contains(&past.prior),
            ));
        }
        let Some(goal) = self
            .catalog
            .title_rules
            .get(&id)
            .filter(|q| self.row.level >= q.min_level)
        else {
            return Ok(1);
        };
        if id == 6582 {
            let worn = avatars(&self.state, "worn_avatars", true);
            let mut missing = 0;
            for slot in 0..8 {
                let found = worn.iter().filter(|v| v[0] == slot).collect::<Vec<_>>();
                if found.len() != 1 {
                    missing += 1;
                    continue;
                }
                let p = found[0];
                let craft = self.catalog.clone_craft.get(&p[1]);
                if !active_avatar(p[2], p[3], self.now)
                    || self.catalog.avatars.get(&p[1]).copied() != Some(slot as i32)
                    || !craft.is_some_and(|v| {
                        matches!(v[0], 3 | 4)
                            && v[2] == slot as i32
                            && self.row.job < 16
                            && (v[1] & (1 << self.row.job)) != 0
                    })
                {
                    missing += 1;
                }
            }
            return Ok(missing);
        }
        if goal.count > 0 {
            let have = count(&self.state, "title_actions", id);
            let have = i32::try_from(have).unwrap_or(0).max(0);
            return Ok((goal.count - have).max(0) as u32);
        }
        if goal.awakening > 0 {
            let stage = n(&self.state, "grow_type", 0) >> 4;
            return Ok(u32::from(stage < i64::from(goal.awakening) || stage > 3));
        }
        if let Some(parts) = &goal.worn {
            let worn = raw_equipment(&self.state, self.now);
            let mut missing = 0;
            for part in parts {
                let pieces = worn.iter().filter(|p| p.0 == part.slot).collect::<Vec<_>>();
                if pieces.len() != 1 {
                    missing += 1;
                    continue;
                }
                let (slot, rarity, level) = self.catalog.equipment(pieces[0].1);
                if slot != part.slot
                    || rarity < part.grade
                    || rarity == 5
                    || rarity > 7
                    || level < part.level
                {
                    missing += 1;
                }
            }
            return Ok(missing);
        }
        if let Some(items) = &goal.items {
            let mut missing = 0i64;
            for pair in items.chunks_exact(2) {
                let mut need = pair[1];
                for row in self.bag.iter().filter(|r| r.1 == pair[0] && r.2 > 0) {
                    need -= need.min(row.2);
                }
                missing += need;
            }
            return u32::try_from(missing).map_err(|_| invalid());
        }
        if goal.avatars > 0 {
            let mut need = i64::from(goal.avatars);
            for p in avatars(&self.state, "avatar_inventory", false) {
                if self.catalog.avatars.contains_key(&p[1]) && active_avatar(p[2], p[3], self.now) {
                    need -= need.min(p[4]);
                }
            }
            for p in avatars(&self.state, "worn_avatars", true) {
                if need > 0
                    && active_avatar(p[2], p[3], self.now)
                    && self.catalog.avatars.get(&p[1]).copied() == Some(p[0] as i32)
                {
                    need -= 1;
                }
            }
            return Ok(need as u32);
        }
        if goal.pets > 0 {
            let owned = self
                .pets
                .iter()
                .filter(|p| {
                    (matches!(p.slot, 0..=159 | 1000 | 1001))
                        && p.serial > 0
                        && self
                            .catalog
                            .pet_forms
                            .get(&p.item)
                            .is_some_and(|f| !f.egg && f.max > 0)
                })
                .map(|p| p.serial)
                .collect::<BTreeSet<_>>()
                .len();
            return Ok((goal.pets as usize).saturating_sub(owned) as u32);
        }
        Ok(1)
    }
    fn hunt(&self, id: u32) -> Result<u32, StoreError> {
        let hunt = self.catalog.hunts.get(&id).ok_or_else(invalid)?;
        let mut counts = vec![0i32; hunt.targets.len()];
        if id == 5154 && counts.len() == 1 && flag(&self.state, "quest_hunt_ready", id) {
            counts[0] = hunt.targets[0].count;
        }
        if let Some(rows) = self
            .state
            .get("epic_hunt_counts")
            .and_then(|v| v.get(id.to_string()))
            .and_then(Value::as_array)
        {
            for (dst, src) in counts.iter_mut().zip(rows) {
                let value = if src.is_null() {
                    0
                } else {
                    let Some(value) = src.as_i64().and_then(|v| i32::try_from(v).ok()) else {
                        break;
                    };
                    value
                };
                *dst = (*dst).max(value);
            }
        }
        if counts.len() == 1 {
            return Ok((i64::from(hunt.targets[0].count) - i64::from(counts[0]))
                .max(0)
                .min(i64::from(u32::MAX)) as u32);
        }
        if !(2..=3).contains(&counts.len())
            || hunt.targets.iter().any(|t| !(1..=511).contains(&t.count))
            || counts.iter().any(|c| *c < 0)
        {
            return Err(invalid());
        }
        let goals: Vec<u16> = hunt
            .targets
            .iter()
            .map(|target| target.count as u16)
            .collect();
        dof100_domain::native_hunts::project_remaining(&goals, &counts)
            .map(|projection| projection.packed_remaining)
            .map_err(|_| invalid())
    }
    pub fn remaining(&self, id: u32) -> Result<u32, StoreError> {
        if id == 12476 && (self.row.level < 100 || !self.requires(id)) {
            return Ok(1);
        }
        Ok(
            match self.catalog.kinds.get(&id).map_or("wisdom", String::as_str) {
                "dazzlement" => u32::from(
                    !(self.row.level >= 95
                        && self.accepted.contains(&id)
                        && self.requires(id)
                        && self
                            .state
                            .get("tower_dazzlement")
                            .and_then(|v| v.get("Tasks"))
                            .and_then(Value::as_array)
                            .is_some_and(|v| v.iter().any(|v| v.as_u64() == Some(u64::from(id))))),
                ),
                "faction" => {
                    let other = if id == 3868 { 3869 } else { 3868 };
                    let can = self.row.level >= 85
                        && self.eligible(id)?
                        && self.requires(id)
                        && self.accepted.contains(&id)
                        && !self.done.contains(&id)
                        && !(3870..=3874).contains(&(n(&self.state, "faction_choice", 0) as u32))
                        && !self
                            .accepted
                            .iter()
                            .chain(&self.done)
                            .any(|q| (3870..=3874).contains(q))
                        && !self.accepted.contains(&other)
                        && !self.done.contains(&other);
                    let answer = self
                        .state
                        .get("faction_question_answers")
                        .and_then(|v| v.get(id.to_string()))
                        .and_then(Value::as_u64);
                    u32::from(
                        !(can
                            && answer.is_some_and(|a| if id == 3868 { a <= 2 } else { a <= 1 })
                            && flag(&self.state, "wisdom_map_ready", id)),
                    )
                }
                "trial" => {
                    if self.done.contains(&id) {
                        0
                    } else {
                        let total = if id < 8740 { 10 } else { 5 };
                        (total - count(&self.state, "quest_clear_counts", id).clamp(0, total))
                            as u32
                    }
                }
                "title" => self.title(id)?,
                "production" => u32::from(
                    !(self.row.level >= if id == 10024 { 55 } else { 85 }
                        && self.accepted.contains(&id)
                        && !self.done.contains(&id)
                        && self.requires(id)
                        && count(&self.state, "quest_clear_counts", id) == 1),
                ),
                "pet" => {
                    let step = self.catalog.pet_steps.get(&id).ok_or_else(invalid)?;
                    if !self.catalog.pet_eligible(self.row, &self.state, id)? {
                        1
                    } else if step.material != 0 {
                        u32::from(self.held(step.material)? < step.amount)
                    } else if self.catalog.clears.contains_key(&id) {
                        self.clear(id)?
                    } else if self.catalog.npc.contains_key(&id) {
                        self.npc_remaining(id)?
                    } else {
                        1
                    }
                }
                "expert" => {
                    let route = self
                        .catalog
                        .experts
                        .iter()
                        .find(|p| p.quests.contains(&id))
                        .ok_or_else(invalid)?;
                    let current = self.state.get("expert_job").map_or(0, |v| n(v, "id", 0));
                    let eligible = self.row.level >= 20
                        && current
                            == if route.quests.first() == Some(&id) {
                                0
                            } else {
                                i64::from(route.id)
                            };
                    if !eligible {
                        1
                    } else if route.quests.first() == Some(&id) {
                        u32::from(self.held(3037)? < 100)
                    } else if route.material != 0 && route.quests.get(2) == Some(&id) {
                        u32::from(self.held(route.material)? < 1)
                    } else if route.quests.last() == Some(&id) {
                        u32::from(
                            self.state
                                .get("expert_job")
                                .map_or(0, |v| n(v, "practice", 0))
                                != i64::from(id),
                        )
                    } else if self.catalog.npc.contains_key(&id) {
                        self.npc_remaining(id)?
                    } else {
                        1
                    }
                }
                "enlightenment" => u32::from(!flag(&self.state, "npc_quest_ready", 12313)),
                "airship" => u32::from(
                    !(self.row.level >= 96
                        && self.done.contains(&12121)
                        && self
                            .state
                            .get("quest_airship_used")
                            .and_then(Value::as_bool)
                            == Some(true)
                        && self.wisdom(id)),
                ),
                "duel" => {
                    let goal = match id {
                        6592 => 5,
                        6593 | 6594 => 30,
                        20698 | 20701 => 15,
                        20699 | 20700 => 10,
                        _ => 0,
                    };
                    let min = match id {
                        20698..=20701 => 45,
                        4740..=4745 | 6592..=6594 => 35,
                        2675..=2678 => 85,
                        _ => 50,
                    };
                    if self.row.level < min
                        || !self.eligible(id)?
                        || !self.requires(id)
                        || !self.accepted.contains(&id)
                        || self.done.contains(&id)
                    {
                        goal.max(1) as u32
                    } else if goal > 0 {
                        (i64::from(goal)
                            - count(&self.state, "solo_duel_wins", id).clamp(0, i64::from(goal)))
                            as u32
                    } else if matches!(id, 4742 | 4744) {
                        u32::from(
                            n(&self.state, "solo_duel_grade", 0) < if id == 4742 { 1 } else { 2 },
                        )
                    } else if id == 4745 {
                        u32::from(
                            self.state
                                .get("duel_4745")
                                .map_or(0, |v| n(v, "2", 0))
                                .clamp(0, 30)
                                + self.held(2)?
                                < 30,
                        )
                    } else {
                        u32::from(!flag(&self.state, "solo_duel_drills", id))
                    }
                }
                "accept" => u32::from(!self.accepted.contains(&id)),
                "awakening" => {
                    let ready = flag(&self.state, "npc_quest_ready", id);
                    if id == 6420 {
                        let scroll = self.bag.iter().any(|r| {
                            r.1 == 10313702
                                && r.2 > 0
                                && (177..=232).contains(&r.0)
                                && !locked(&self.state, r.0)
                                && self.bag.iter().filter(|x| x.0 == r.0).count() == 1
                        });
                        u32::from(!scroll) | if ready { 0 } else { 512 }
                    } else {
                        u32::from(!ready)
                    }
                }
                "npc" => self.npc_remaining(id)?,
                "collection" => {
                    if id == 20738 && !self.requires(id) {
                        1
                    } else {
                        let req = self.catalog.collection_costs(id).ok_or_else(invalid)?;
                        let mut totals = BTreeMap::<i64, i64>::new();
                        for pair in req.chunks_exact(2) {
                            *totals.entry(pair[0]).or_default() += pair[1];
                        }
                        let mut mask = 0;
                        for (i, pair) in req.chunks_exact(2).enumerate() {
                            if self.held(pair[0])? < totals[&pair[0]] {
                                mask |= 1u32.wrapping_shl(i as u32);
                            }
                        }
                        mask
                    }
                }
                "wedding" => {
                    if self.row.level < 30 {
                        5
                    } else {
                        (5 - count(&self.state, "quest_clear_counts", 20737).clamp(0, 5)) as u32
                    }
                }
                "hunt" => self.hunt(id)?,
                "clear" => self.clear(id)?,
                "children" => {
                    if id == 355 {
                        u32::from(!self.done.contains(&2674))
                    } else {
                        u32::from(!self.quests.children_complete(id, &self.effective))
                    }
                }
                "siroco" => u32::from(!flag(&self.state, "story_map_ready", 12301)),
                "wisdom" => u32::from(!self.wisdom(id)),
                _ => return Err(invalid()),
            },
        )
    }
    /// Original 6581/6582 display reads use CharStore's typed avatar
    /// lists. Keep this N561-only until those reward claims have their own
    /// source validation; this does not alter `remaining` or claim admission.
    fn avatar_title561(&self, id: u32) -> Option<u32> {
        if !matches!(id, 6581 | 6582)
            || self.catalog.kinds.get(&id).map(String::as_str) != Some("title")
            || self.catalog.title_history.contains_key(&id)
        {
            return None;
        }
        let goal = self.catalog.title_rules.get(&id)?;
        if self.row.level < goal.min_level {
            return Some(1);
        }
        let worn = crate::avatar_inventory::read_worn(&self.state);
        if id == 6582 {
            let mut missing = 0;
            for slot in 0..8 {
                let mut found = worn.iter().filter(|a| a.slot == slot);
                let Some(a) = found.next() else {
                    missing += 1;
                    continue;
                };
                if found.next().is_some()
                    || !active_avatar(i64::from(a.period), a.started, self.now)
                    || self.catalog.avatars.get(&a.item).copied() != Some(slot)
                    || !self.catalog.clone_craft.get(&a.item).is_some_and(|v| {
                        matches!(v[0], 3 | 4)
                            && v[2] == slot
                            && self.row.job < 16
                            && (v[1] & (1 << self.row.job)) != 0
                    })
                {
                    missing += 1;
                }
            }
            return Some(missing);
        }
        let mut need = i64::from(goal.avatars);
        for a in crate::avatar_inventory::read_bag(&self.state) {
            if self
                .catalog
                .avatars
                .get(&a.item)
                .is_some_and(|slot| *slot >= 0)
                && active_avatar(i64::from(a.period), a.started, self.now)
            {
                need -= need.min(a.count);
            }
        }
        for a in worn {
            if need > 0
                && self
                    .catalog
                    .avatars
                    .get(&a.item)
                    .is_some_and(|slot| *slot >= 0 && *slot == a.slot)
                && active_avatar(i64::from(a.period), a.started, self.now)
            {
                need -= 1;
            }
        }
        Some(need as u32)
    }

    pub fn active561(&self) -> Result<Vec<u8>, StoreError> {
        let mut ids = self.quests.effective_accepted(self.row, false)?;
        ids.sort_unstable();
        let mut body = u32::try_from(ids.len())
            .map_err(|_| invalid())?
            .to_le_bytes()
            .to_vec();
        for id in ids {
            body.extend((id as u16).to_le_bytes());
            let remaining = match self.avatar_title561(id) {
                Some(value) => value,
                None => self.remaining(id)?,
            };
            body.extend(remaining.to_le_bytes());
        }
        Ok(body)
    }
}

impl NativeQuestProgressCatalog {
    pub(crate) fn ordinary_finish_costs(&self, id: u32) -> Vec<i64> {
        if let Some(npc) = self.npc.get(&id) {
            let entries = npc.data.len().saturating_sub(1) / 2;
            return npc.data[..entries * 2].to_vec();
        }
        self.collection_costs(id).unwrap_or_default().to_vec()
    }
    // The staged radio client uses 100 colourless cubes for Anton.
    // Progress and actual payment must agree, including the shared slot.
    fn collection_costs(&self, id: u32) -> Option<&[i64]> {
        if id == 12829 && crate::campaign86::anton_enabled() {
            Some(&[crate::quest_shared_cube::ITEM, 100])
        } else {
            Some(&self.collections.get(&id)?.requirements)
        }
    }
    pub(crate) fn is_npc_or_collection_objective(&self, id: u32) -> bool {
        self.npc.contains_key(&id) || self.collections.contains_key(&id)
    }
    /// C409 reads only the original return-title record, not effective story
    /// completion or any action inference. No quest facts are advanced.
    pub(crate) fn return_title_remaining(&self, row: &CharacterRecord) -> Result<u16, StoreError> {
        let state = row.state()?;
        if state
            .get("completed_quests")
            .and_then(Value::as_array)
            .is_some_and(|ids| ids.iter().any(|id| id.as_u64() == Some(6539)))
        {
            return Ok(0);
        }
        let rule = self.title_rules.get(&6539).ok_or_else(invalid)?;
        if rule.min_level != 10 || rule.count != 1 {
            return Err(invalid());
        }
        let recorded = i32::try_from(count(&state, "title_actions", 6539))
            .unwrap_or(0)
            .max(0);
        Ok((rule.count - recorded).max(0) as u16)
    }
    pub(crate) fn is_npc_objective(&self, id: u32) -> bool {
        self.npc.contains_key(&id)
    }
    pub(crate) fn reward_equipment(&self, id: u32) -> (i32, i32) {
        let (slot, rarity, _) = self.equipment(id);
        (slot, rarity)
    }
}

#[cfg(test)]
mod typed_clear_progress_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn detached_original_int32_values_keep_the_original_clamp_and_defaults() {
        for (state, expected) in [
            (json!({}), 3),
            (json!({"quest_clear_counts":null}), 3),
            (json!({"quest_clear_counts":{}}), 3),
            (json!({"quest_clear_counts":{"1":null}}), 3),
            (json!({"quest_clear_counts":{"1":i32::MIN}}), 3),
            (json!({"quest_clear_counts":{"1":-1}}), 3),
            (json!({"quest_clear_counts":{"1":0}}), 3),
            (json!({"quest_clear_counts":{"1":1}}), 2),
            (json!({"quest_clear_counts":{"1":3}}), 0),
            (json!({"quest_clear_counts":{"1":i32::MAX}}), 0),
        ] {
            let original = state.clone();
            assert_eq!(clear_remaining_from_state(&state, 1, 3).unwrap(), expected);
            assert_eq!(state, original);
        }
    }

    #[test]
    fn malformed_clear_counts_are_not_displayed_as_earned_progress() {
        // Detached field values only, not character or task state.
        for state in [
            json!({"quest_clear_counts":[]}),
            json!({"quest_clear_counts":1}),
            json!({"quest_clear_counts":{"1":"3"}}),
            json!({"quest_clear_counts":{"1":true}}),
            json!({"quest_clear_counts":{"1":[]}}),
            json!({"quest_clear_counts":{"1":{}}}),
            json!({"quest_clear_counts":{"1":1.0}}),
            json!({"quest_clear_counts":{"1":2147483648_i64}}),
            json!({"quest_clear_counts":{"1":-2147483649_i64}}),
        ] {
            assert!(clear_remaining_from_state(&state, 1, 3).is_err());
        }
    }
}

#[cfg(test)]
mod collection_catalog_labels_tests {
    use super::*;
    use dof100_domain::native_collection_quests::definition;

    #[test]
    fn original_collection_static_item_labels_and_ordinary_required() {
        // Observe only existing pinned catalog item labels; no drop or
        // material transaction or current quest is evaluated.
        let raw: Value = serde_json::from_str(include_str!(
            "../resources/native-entry/quest-progress.json"
        ))
        .unwrap();
        let rows = raw["Collections"].as_object().unwrap();
        assert_eq!(rows.len(), 397);
        let labels = rows
            .values()
            .flat_map(|row| row["Rules"].as_array().unwrap())
            .map(|rule| rule[4].as_i64().unwrap())
            .collect::<BTreeSet<_>>();
        assert_eq!(labels.len(), 75);
        let mut labels = labels;
        assert!(labels.insert(4726));
        assert!(labels.insert(4727));
        let mut probes = BTreeSet::from([i64::MIN, -1, 0, i64::from(u32::MAX), i64::MAX]);
        for item in &labels {
            probes.extend([item - 1, *item, item + 1]);
        }
        assert_eq!(probes.len(), 146);
        let mut digest = 14_695_981_039_346_656_037u64;
        fn mix(digest: &mut u64, bytes: &[u8]) {
            for byte in bytes {
                *digest = (*digest ^ u64::from(*byte)).wrapping_mul(1_099_511_628_211);
            }
        }
        for item in probes {
            mix(&mut digest, &item.to_le_bytes());
            mix(
                &mut digest,
                &u32::from(labels.contains(&item)).to_le_bytes(),
            );
        }
        assert_eq!(format!("{digest:016x}"), "0b6f74973f9dbf93");

        // Two ordinary source metadata definitions from the already
        // confirmed static sequence, not a current material or quest state.
        digest = 14_695_981_039_346_656_037;
        for quest in [3229u16, 3233] {
            let def = definition(quest).unwrap();
            let mut totals = BTreeMap::<i64, i64>::new();
            for &(item, amount) in def.requirements {
                *totals.entry(i64::from(item)).or_default() += i64::from(amount);
            }
            mix(&mut digest, &u32::from(quest).to_le_bytes());
            mix(&mut digest, &(totals.len() as u32).to_le_bytes());
            for (item, count) in totals {
                mix(&mut digest, &item.to_le_bytes());
                mix(&mut digest, &count.to_le_bytes());
            }
        }
        assert_eq!(format!("{digest:016x}"), "421adf05a6c23c2b");
    }
}

#[cfg(test)]
mod ordinary_collection_observed_progress_tests {
    use super::*;
    use serde_json::json;
    use sha2::{Digest, Sha256};
    use std::collections::BTreeMap;

    #[test]
    fn ordinary_collection_observed_progress_response() {
        let quests = NativeQuestCatalog::pinned().unwrap();
        let catalog = NativeQuestProgressCatalog::pinned().unwrap();
        let mut digest = Sha256::new();
        let mut cases = 0;
        for (level, quest, previous, item, required) in [
            (30, 3229, 3228, 10164820, 25),
            (31, 3233, 3232, 10164861, 30),
        ] {
            // Detached source-observed quantity and lock boundaries only.
            // Nothing is issued, accepted, completed or saved.
            for (first, second, is_locked, held, remaining) in [
                (required - 1, 1, false, required, 0),
                (required - 1, 1, true, required - 1, 1),
                (required, 1, true, required, 0),
            ] {
                let locks = if is_locked {
                    json!({"178": true})
                } else {
                    json!({})
                };
                let row = CharacterRecord {
                    id: 1,
                    account_id: "synthetic".into(),
                    slot: 0,
                    favorite_slot: 0,
                    name: "Local".into(),
                    level,
                    job: 9,
                    state_json: json!({
                        "level": level, "grow_type": 0,
                        "accepted_quests": [quest], "completed_quests": [previous],
                        "inventory": [[177, item, first], [178, item, second]],
                        "inventory_locks": locks,
                    })
                    .to_string(),
                    other: BTreeMap::new(),
                };
                let original = row.state_json.clone();
                assert_eq!(quests.effective_accepted(&row, false).unwrap(), vec![quest]);
                let progress =
                    NativeQuestProgressView::new(&row, quests, catalog, 1_800_000_000).unwrap();
                assert_eq!(progress.held(item).unwrap(), held);
                assert_eq!(progress.remaining(quest).unwrap(), remaining);
                digest.update(progress.active561().unwrap());
                assert_eq!(row.state_json, original);
                cases += 1;
            }
        }
        assert_eq!(cases, 6);
        println!(
            "NATIVE_ORDINARY_COLLECTION_OBSERVED_PROGRESS_PASS cases={cases} quests=2 locks=4 sha256={:x} read-only=true no-db=true no-drop=true",
            digest.finalize()
        );
    }
}

#[cfg(test)]
mod avatar_title561_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn existing_avatar_title561_uses_typed_readers_without_changing_claim_scope() {
        let quests = NativeQuestCatalog::pinned().unwrap();
        let catalog = NativeQuestProgressCatalog::pinned().unwrap();
        // The two original avatar title claims remain excluded by the
        // independent manual completion boundary; exercise only the display.
        assert!(!quests.manual_acceptance_scope(6581));
        assert!(!quests.manual_acceptance_scope(6582));
        let bag = json!([[0, 1600026, 3, 0, 2, 0]]);
        let worn = json!([[0, 42601, 3, 0, 0], [1, 42603, 3, 0, 0]]);
        let cases = [
            (bag.clone(), worn.clone(), 26u32, 6u32, true),
            (
                json!([["invalid", 1600026, 3, 0, 2, 0]]),
                worn.clone(),
                28,
                6,
                false,
            ),
            (
                json!([[0, 1600026, 3, 0, 2, 0], [1, 1600026, 3, 0, 1, i64::MAX]]),
                worn.clone(),
                28,
                6,
                false,
            ),
            (
                json!([[0, 1600026, 3, 0, 2, 0], [i64::MAX, 1600026, 3, 0, 1, 0]]),
                worn.clone(),
                28,
                6,
                false,
            ),
            (
                bag.clone(),
                json!([["invalid", 42601, 3, 0, 0], [1, 42603, 3, 0, 0]]),
                27,
                7,
                false,
            ),
            (
                bag.clone(),
                json!([[0, 42601, 3, 0, 0], [1, 42603, 3, 0, i64::MAX]]),
                28,
                8,
                false,
            ),
            (
                json!([[0, 1600026, 1, 0, 2, 0]]),
                json!([[0, 42601, 1, i64::MAX, 0], [1, 42603, 3, 0, 0]]),
                29,
                7,
                true,
            ),
            (
                bag,
                json!([[0, 42601, 3, 0, 0], [0, 42601, 3, 0, 0]]),
                26,
                8,
                true,
            ),
        ];
        for (bag, worn, avatars, clones, lawful) in cases {
            let row = CharacterRecord {
                id: 1,
                account_id: "synthetic".into(),
                slot: 0,
                favorite_slot: 0,
                name: "Local".into(),
                level: 10,
                job: 0,
                state_json: json!({
                    "level": 10,
                    "grow_type": 0,
                    "accepted_quests": [6582, 6595, 6581],
                    "completed_quests": [],
                    "avatar_inventory": bag,
                    "worn_avatars": worn,
                })
                .to_string(),
                other: BTreeMap::new(),
            };
            let original = row.state_json.clone();
            let view = NativeQuestProgressView::new(&row, quests, catalog, 1_800_000_000).unwrap();
            let mut expected = 3u32.to_le_bytes().to_vec();
            for (id, remaining) in [(6581u16, avatars), (6582, clones), (6595, 1)] {
                expected.extend(id.to_le_bytes());
                expected.extend(remaining.to_le_bytes());
            }
            assert_eq!(view.active561().unwrap(), expected);
            assert_eq!(view.active561().unwrap(), expected);
            assert_eq!(view.remaining(6595).unwrap(), 1);
            if lawful {
                assert_eq!(view.remaining(6581).unwrap(), avatars);
                assert_eq!(view.remaining(6582).unwrap(), clones);
            }
            assert_eq!(row.state_json, original);
        }
    }
}
