//! Verified ordinary C34 hand-in slice. No synthetic map, event, raid,
//! profession, pet, shared-account or max-level completion.
use crate::{
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quest_shared_cube as shared,
    quests::{NativeQuestCatalog, accepted_ids, ids},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::native_level_progression::{
    experience_for_level, level_for_experience, natural_points_for_level,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct Rewards {
    source_commit: String,
    quests: BTreeMap<u32, Option<Reward>>,
    exp_table: Vec<i64>,
    gold_table: Vec<i32>,
    item_cats: BTreeMap<i64, i32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Reward {
    lv: u8,
    exp: u32,
    diff: i64,
    epic: i32,
    ign: i32,
    gold: i64,
    fix: Vec<Vec<i64>>,
    sel: Vec<Vec<i64>>,
}
impl Rewards {
    // C# quest-rewards, 2eeba68f. Each of the 63 routes has the same
    // no-item, level-scaled award. The sixth step explicitly disables gold.
    pub(crate) fn insert_second_step(&mut self, id: u32, terminal: bool) -> Result<(), StoreError> {
        let reward = Reward {
            lv: 75,
            exp: 545256,
            diff: 110,
            epic: 0,
            ign: 1,
            gold: if terminal { -1 } else { 0 },
            fix: vec![],
            sel: vec![],
        };
        if self.quests.insert(id, Some(reward)).is_some() {
            return Err(invalid());
        }
        Ok(())
    }
}
// Exact fixed-source metadata and 83 detached source Resolve samples for
// the ordinary 10100 side dialogue. This adds no completion or reward path:
// the existing actual C34 owner/physical/accepted/ready/CAS checks still run.
const ORDINARY_SIDE_REWARD_METADATA: &[u8] =
    include_bytes!("../resources/native-entry/ordinary10100-reward.json");

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct OrdinarySideRewardWitness {
    source_commit: String,
    quest: u32,
    entry: Reward,
    exp_table_sha256: String,
    gold_table_sha256: String,
    samples: Vec<Value>,
}

fn ordinary_side_reward_witness(data: &Rewards) -> Result<OrdinarySideRewardWitness, StoreError> {
    use sha2::{Digest, Sha256};
    if format!("{:x}", Sha256::digest(ORDINARY_SIDE_REWARD_METADATA))
        != "40444536fad87198b43bedd70af2e691f895434b54458794339dc392f5b95169"
    {
        return Err(invalid());
    }
    let witness: OrdinarySideRewardWitness =
        serde_json::from_slice(ORDINARY_SIDE_REWARD_METADATA).map_err(|_| invalid())?;
    let exp = serde_json::to_vec(&data.exp_table).map_err(|_| invalid())?;
    let gold = serde_json::to_vec(&data.gold_table).map_err(|_| invalid())?;
    if witness.source_commit != data.source_commit
        || witness.quest != 10100
        || witness.entry.lv != 17
        || witness.entry.exp == 0
        || witness.entry.epic != 0
        || witness.entry.ign != 1
        || witness.entry.gold != 0
        || !witness.entry.fix.is_empty()
        || !witness.entry.sel.is_empty()
        || witness.exp_table_sha256 != format!("{:x}", Sha256::digest(exp))
        || witness.gold_table_sha256 != format!("{:x}", Sha256::digest(gold))
        || witness.samples.len() != 83
        || witness.samples.iter().enumerate().any(|(i, sample)| {
            sample["Level"].as_u64() != Some(17 + i as u64)
                || sample["Items"].as_u64() != Some(0)
                || sample["Exp"]
                    .as_u64()
                    .is_none_or(|v| v > u64::from(u32::MAX))
                || sample["Gold"]
                    .as_u64()
                    .is_none_or(|v| v > u64::from(u32::MAX))
        })
    {
        return Err(invalid());
    }
    Ok(witness)
}

// Actual fixed-source ordinary pair: two independent side NPC meetings.
// This adds only the verified numerical metadata used by the existing
// current-owner/physical/active/ready/CAS hand-in, not a new grant path.
const ORDINARY_3100_3101_METADATA: &[u8] =
    include_bytes!("../resources/native-entry/ordinary3100-3101-rewards.json");

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct OrdinaryPairWitness {
    source_commit: String,
    exp_table_sha256: String,
    gold_table_sha256: String,
    locations: Vec<[u32; 2]>,
    entries: Vec<OrdinaryPairEntry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct OrdinaryPairEntry {
    quest: u32,
    min_level: u8,
    destination: u32,
    entry: Reward,
    samples: Vec<Value>,
}

fn ordinary_pair_witness(data: &Rewards) -> Result<OrdinaryPairWitness, StoreError> {
    use sha2::{Digest, Sha256};
    if format!("{:x}", Sha256::digest(ORDINARY_3100_3101_METADATA))
        != "f5bf1074bc65d74e65eac628e641dd031ac2fefa3032219bad099a2d03bcb3b5"
    {
        return Err(invalid());
    }
    let witness: OrdinaryPairWitness =
        serde_json::from_slice(ORDINARY_3100_3101_METADATA).map_err(|_| invalid())?;
    let exp = serde_json::to_vec(&data.exp_table).map_err(|_| invalid())?;
    let gold = serde_json::to_vec(&data.gold_table).map_err(|_| invalid())?;
    if witness.source_commit != data.source_commit
        || witness.locations != [[38, 1], [68, 0]]
        || witness.exp_table_sha256 != format!("{:x}", Sha256::digest(exp))
        || witness.gold_table_sha256 != format!("{:x}", Sha256::digest(gold))
        || data.gold_table.get(30) != Some(&1512)
        || witness.entries.len() != 2
        || witness.entries.iter().zip([3100, 3101]).any(|(row, id)| {
            let entry = &row.entry;
            row.quest != id
                || row.min_level != 30
                || row.destination != 2
                || entry.lv != 30
                || entry.exp != 41258
                || entry.diff != 30
                || entry.epic != 0
                || entry.ign != 0
                || entry.gold != 0
                || !entry.fix.is_empty()
                || !entry.sel.is_empty()
                || row.samples.len() != 70
                || row.samples.iter().enumerate().any(|(i, sample)| {
                    sample["Level"].as_u64() != Some(30 + i as u64)
                        || sample["Exp"].as_u64() != Some(41258)
                        || sample["Gold"].as_u64() != Some(1512)
                        || sample["Items"].as_u64() != Some(0)
                })
        })
    {
        return Err(invalid());
    }
    Ok(witness)
}

// Exact fixed-source reward metadata for three ordinary class-side NPC
// meetings. No new award entry point; the existing actual C34 guards and
// owner-bound physical CAS remain the only way to complete these tasks.
const ORDINARY_CLASS_SIDE_METADATA: &[u8] =
    include_bytes!("../resources/native-entry/ordinary-side-three-rewards.json");
const ORDINARY_CLASS_SIDE_CASES: [(u32, u8, u8, u8); 3] =
    [(4849, 89, 3, 0), (12746, 86, 12, 1), (12791, 86, 12, 2)];

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct OrdinaryClassSideWitness {
    source_commit: String,
    entries: BTreeMap<u32, Reward>,
    exp_table_sha256: String,
    gold_table_sha256: String,
    samples: Vec<Value>,
}

fn ordinary_class_side_witness(data: &Rewards) -> Result<OrdinaryClassSideWitness, StoreError> {
    use sha2::{Digest, Sha256};
    if format!("{:x}", Sha256::digest(ORDINARY_CLASS_SIDE_METADATA))
        != "6d61f3d28e57af4badd16a3911f29231d5441fa0055a21edd8dcefcaf821bb08"
    {
        return Err(invalid());
    }
    let witness: OrdinaryClassSideWitness =
        serde_json::from_slice(ORDINARY_CLASS_SIDE_METADATA).map_err(|_| invalid())?;
    let exp = serde_json::to_vec(&data.exp_table).map_err(|_| invalid())?;
    let gold = serde_json::to_vec(&data.gold_table).map_err(|_| invalid())?;
    if witness.source_commit != data.source_commit
        || witness.entries.len() != ORDINARY_CLASS_SIDE_CASES.len()
        || witness.exp_table_sha256 != format!("{:x}", Sha256::digest(exp))
        || witness.gold_table_sha256 != format!("{:x}", Sha256::digest(gold))
        || witness.samples.len() != 39
    {
        return Err(invalid());
    }
    let mut samples = witness.samples.iter();
    for (quest, minimum, job, branch) in ORDINARY_CLASS_SIDE_CASES {
        let entry = witness.entries.get(&quest).ok_or_else(invalid)?;
        if entry.lv != minimum
            || entry.exp == 0
            || entry.ign != 0
            || entry.epic != 0
            || entry.gold != 0
            || !entry.fix.is_empty()
            || !entry.sel.is_empty()
        {
            return Err(invalid());
        }
        // Source Resolve uses the source task level's gold row because Ign=0.
        // EXP is the source fixed value; there is no item/selection reward.
        let fixed_gold = data
            .gold_table
            .get(usize::from(entry.lv))
            .copied()
            .ok_or_else(invalid)?
            .max(0) as u32;
        for level in minimum..100 {
            let sample = samples.next().ok_or_else(invalid)?;
            if sample["Quest"].as_u64() != Some(u64::from(quest))
                || sample["Level"].as_u64() != Some(u64::from(level))
                || sample["Job"].as_u64() != Some(u64::from(job))
                || sample["Branch"].as_u64() != Some(u64::from(branch))
                || sample["Exp"].as_u64() != Some(u64::from(entry.exp))
                || sample["Gold"].as_u64() != Some(u64::from(fixed_gold))
                || sample["Items"].as_u64() != Some(0)
            {
                return Err(invalid());
            }
        }
    }
    if samples.next().is_some() {
        return Err(invalid());
    }
    Ok(witness)
}

// Frozen C# TitleBook.cs a166518f and quest-rewards.json.gz 4dedd812
// (identical at fd72 and 68). The ordinary awakening ticket service already
// persists these career stages; title hand-in does not create or advance them.
const AWAKENING_TITLES: [(u32, u8, u8, i64); 2] =
    [(6761, 50, 1, 100331608), (6762, 75, 2, 100331607)];

fn catalog() -> Result<&'static Rewards, StoreError> {
    static DATA: OnceLock<Result<Rewards, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let mut data: Rewards = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/quest-complete-rewards.json"
        ))
        .map_err(|_| invalid())?;
        if data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || data.quests.len() != 112
        {
            return Err(invalid());
        }
        // Frozen C# quest-rewards.json.gz 6595 (Lv10, zero EXP/gold,
        // fixed title 26704 category1); no TitleBook section includes it.
        data.quests.insert(
            6595,
            Some(Reward {
                lv: 10,
                exp: 0,
                diff: 0,
                epic: 0,
                ign: 0,
                gold: -1,
                fix: vec![vec![26704, 1, -1, -1]],
                sel: Vec::new(),
            }),
        );
        data.item_cats.insert(26704, 1);
        // Fixed source TitleBook 6577: five genuine skill resets, Lv10,
        // exactly one ordinary title 26685 (equipment category1, worn slot17).
        // The actual reset service already commits its bounded title_actions
        // counter. No completion, counter, award, or eligibility is created
        // by the catalog; C34 still validates the current owned physical row.
        data.quests.insert(
            6577,
            Some(Reward {
                lv: 10,
                exp: 0,
                diff: 0,
                epic: 0,
                ign: 0,
                gold: -1,
                fix: vec![vec![26685, 1, -1, -1]],
                sel: Vec::new(),
            }),
        );
        data.item_cats.insert(26685, 1);
        for (id, level, _, item) in AWAKENING_TITLES {
            if data
                .quests
                .insert(
                    id,
                    Some(Reward {
                        lv: level,
                        exp: 0,
                        diff: 0,
                        epic: 0,
                        ign: 0,
                        gold: -1,
                        fix: vec![vec![item, 1, -1, -1]],
                        sel: Vec::new(),
                    }),
                )
                .is_some()
            {
                return Err(invalid());
            }
            data.item_cats.insert(item, 1);
        }
        // Frozen source Auto Daily 13050: hand-in only, no gold or choice.
        // Acceptance stays confined to the admitted district entry service.
        data.quests.insert(
            13050,
            Some(Reward {
                lv: 81,
                exp: 635516,
                diff: 50,
                epic: 0,
                ign: 0,
                gold: -1,
                fix: vec![vec![10163959, 15, -1, -1]],
                sel: Vec::new(),
            }),
        );
        // Same original hand-in material, distinct district EXP and level.
        data.quests.insert(
            13053,
            Some(Reward {
                lv: 85,
                exp: 724212,
                diff: 50,
                epic: 0,
                ign: 0,
                gold: -1,
                fix: vec![vec![10163959, 15, -1, -1]],
                sel: Vec::new(),
            }),
        );
        data.item_cats.insert(10163959, 3);
        let witness = ordinary_side_reward_witness(&data)?;
        if data.quests.insert(10100, Some(witness.entry)).is_some() {
            return Err(invalid());
        }
        let pair = ordinary_pair_witness(&data)?;
        for row in pair.entries {
            if data.quests.insert(row.quest, Some(row.entry)).is_some() {
                return Err(invalid());
            }
        }
        let class_side = ordinary_class_side_witness(&data)?;
        for (id, entry) in class_side.entries {
            if data.quests.insert(id, Some(entry)).is_some() {
                return Err(invalid());
            }
        }
        let witness = mia_reward_witness(&data)?;
        if data.quests.insert(3870, Some(witness)).is_some() {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
/// Only the actual original source 3870 ordinary reward row; no item
/// reward, selection, broader branch or authority is introduced.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct MiaRewardWitness {
    source_commit: String,
    quest: u32,
    entry: Reward,
    exp_table_sha256: String,
    gold_table_sha256: String,
}
fn mia_reward_witness(data: &Rewards) -> Result<Reward, StoreError> {
    use sha2::{Digest, Sha256};
    let raw = include_bytes!("../resources/native-entry/mia-faction-3870-reward.json");
    if format!("{:x}", Sha256::digest(raw))
        != "910892c247d73cf98138b57ceb408395f31c5e352178ecc89c28f4f77384d3d1"
    {
        return Err(invalid());
    }
    let w: MiaRewardWitness = serde_json::from_slice(raw).map_err(|_| invalid())?;
    let exp = serde_json::to_vec(&data.exp_table).map_err(|_| invalid())?;
    let gold = serde_json::to_vec(&data.gold_table).map_err(|_| invalid())?;
    if w.source_commit != "fd72e69992bcdf9cf46257469944832420df8a28"
        || w.quest != 3870
        || w.exp_table_sha256 != format!("{:x}", Sha256::digest(exp))
        || w.gold_table_sha256 != format!("{:x}", Sha256::digest(gold))
        || w.entry.lv != 85
        || w.entry.exp != 710417
        || w.entry.diff != 30
        || w.entry.epic != 1
        || w.entry.ign != 0
        || w.entry.gold != 0
        || !w.entry.fix.is_empty()
        || !w.entry.sel.is_empty()
        || data.gold_table.get(85) != Some(&7344)
    {
        return Err(invalid());
    }
    Ok(w.entry)
}

fn midline_catalog() -> Result<&'static Rewards, StoreError> {
    static DATA: OnceLock<Result<Rewards, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Rewards = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/quest-complete-midline-rewards.json"
        ))
        .map_err(|_| invalid())?;
        if data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || data.quests.len() != 244
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
impl Rewards {
    // quest-rewards.json.gz @ 2eeba68f45a1a86259722db908173d7841723825
    // Reuse the pinned curve and category table. These are side quests,
    // never prerequisites injected into the epic story graph.
    pub(crate) fn add_single_awakenings(&mut self) -> Result<(), StoreError> {
        for (id, stage) in NativeQuestCatalog::pinned()?.awakening_steps() {
            if crate::quests::northmyre(id) {
                if !self.quests.contains_key(&id) {
                    return Err(invalid());
                }
            } else if stage == 2 {
                self.insert_second_step(id, true)?;
            } else {
                let reward = Reward {
                    lv: 50,
                    exp: 180840,
                    diff: 110,
                    epic: 0,
                    ign: 1,
                    gold: -1,
                    fix: vec![],
                    sel: vec![],
                };
                if self.quests.insert(id, Some(reward)).is_some() {
                    return Err(invalid());
                }
            }
        }
        Ok(())
    }
    pub(crate) fn add_entry_quests(&mut self) -> Result<(), StoreError> {
        for (id, lv, exp, diff) in [
            (4539, 81, 623411, 30),
            (2002, 85, 710417, 30),
            (12829, 85, 765595, 110),
        ]
        .into_iter()
        .chain(
            crate::campaign86::CUBE_GATES
                .into_iter()
                .filter(|(id, _)| crate::campaign86::j_profile() && !matches!(id, 4539 | 2002))
                .map(|(id, lv)| (id, lv, 0, 0)),
        ) {
            let fix = if id == 12829 {
                vec![
                    vec![10095688, 3, -1, -1],
                    vec![10095689, 3, -1, -1],
                    vec![10095690, 3, -1, -1],
                    vec![10095687, 1, -1, -1],
                ]
            } else {
                Vec::new()
            };
            if self.quests.contains_key(&id)
                || fix.iter().any(|r| self.item_cats.get(&r[0]) != Some(&2))
            {
                return Err(invalid());
            }
            self.quests.insert(
                id,
                Some(Reward {
                    lv,
                    exp,
                    diff,
                    epic: 0,
                    ign: 1,
                    gold: -1,
                    fix,
                    sel: Vec::new(),
                }),
            );
        }
        Ok(())
    }
}

fn late_catalog() -> Result<&'static Rewards, StoreError> {
    static DATA: OnceLock<Result<Rewards, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Rewards = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/quest-complete-late-rewards.json"
        ))
        .map_err(|_| invalid())?;
        if data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || data.quests.len() != 145
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
fn shared_catalog() -> Result<&'static Rewards, StoreError> {
    static DATA: OnceLock<Result<Rewards, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Rewards = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/quest-complete-shared-cubes.json"
        ))
        .map_err(|_| invalid())?;
        if data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || data.quests.keys().copied().collect::<Vec<_>>() != [3181, 3182, 3209]
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
struct Award {
    exp: u32,
    gold: u32,
    items: Vec<(i64, i64)>,
}
fn resolve(
    data: &Rewards,
    row: &CharacterRecord,
    id: u32,
    choice: u16,
) -> Result<Option<Award>, StoreError> {
    let Some(q) = data.quests.get(&id) else {
        return Ok(None);
    };
    let Some(q) = q else {
        return Ok(Some(Award {
            exp: 0,
            gold: 0,
            items: Vec::new(),
        }));
    };
    let mut exp = q.exp;
    if exp > 0
        && q.ign != 0
        && let Some(base) = data.exp_table.get(usize::from(row.level - 1))
    {
        exp = (base * (1000 + q.diff) / 1000).max(0) as u32;
    }
    if row.level < 100 && q.epic != 0 && exp > 0 {
        exp = exp.saturating_mul(if q.lv <= 10 { 6 } else { 4 });
    }
    let gold = if q.gold > 0 && q.gold <= 2_000_000 {
        q.gold as u32
    } else if q.gold == 0 {
        data.gold_table
            .get(usize::from(if q.ign != 0 { row.level } else { q.lv }))
            .copied()
            .unwrap_or(0)
            .max(0) as u32
    } else {
        0
    };
    let raw = row
        .state()?
        .get("grow_type")
        .and_then(Value::as_u64)
        .unwrap_or(0)
        & 15;
    let branch = if matches!(row.job, 9 | 10) && raw == 1 {
        0
    } else {
        raw as i64
    };
    let matches = |r: &&Vec<i64>| {
        r.len() >= 4 && (r[2] < 0 || r[2] == i64::from(row.job)) && (r[3] < 0 || r[3] == branch)
    };
    let mut items = q
        .fix
        .iter()
        .filter(matches)
        .filter(|r| r[0] > 0 && r[1] > 0)
        .map(|r| (r[0], r[1]))
        .collect::<Vec<_>>();
    if !q.sel.is_empty() {
        let candidates = q.sel.iter().filter(matches).collect::<Vec<_>>();
        if candidates.is_empty() {
            if items.is_empty() {
                return Ok(None);
            }
        } else {
            let index = usize::from(choice);
            let chosen = candidates
                .get(index)
                .copied()
                .or_else(|| q.sel.get(index).filter(matches));
            let Some(chosen) = chosen.filter(|r| r[0] > 0 && r[1] > 0) else {
                return Ok(None);
            };
            items.push((chosen[0], chosen[1]));
        }
    }
    Ok(Some(Award { exp, gold, items }))
}
fn place(
    data: &Rewards,
    progress: &NativeQuestProgressCatalog,
    state: &Value,
    bag: &mut Vec<(i32, i64, i64)>,
    item: i64,
    count: i64,
) -> Result<bool, StoreError> {
    let cat = *data.item_cats.get(&item).ok_or_else(invalid)?;
    let (worn, rarity) = progress.reward_equipment(u32::try_from(item).map_err(|_| invalid())?);
    if rarity >= 7
        || !matches!(cat, 1..=4)
        || count <= 0
        || count > i64::from(i32::MAX)
        || crate::period_inventory::classify(item) != 0
    {
        return Ok(false);
    }
    let gear = cat == 1 || worn >= 0;
    let start = if gear {
        9
    } else {
        match cat {
            2 => 65,
            3 => 121,
            4 => 177,
            _ => return Ok(false),
        }
    };
    let end = start + 31 + crate::tutorial_flags::expansion(state);
    if !gear
        && let Some(old) = bag.iter_mut().find(|b| {
            b.1 == item
                && b.2 <= i64::from(i32::MAX) - count
                && !crate::tutorial_flags::locked(state, b.0)
                && ((start..=end).contains(&b.0) || (start == 65 && (3..=8).contains(&b.0)))
        })
    {
        old.2 += count;
        return Ok(true);
    }
    let mut used = bag.iter().map(|b| b.0).collect::<BTreeSet<_>>();
    if used.len() != bag.len() {
        return Ok(false);
    }
    let copies = if gear { count } else { 1 };
    for _ in 0..copies {
        let Some(slot) = (start..=end)
            .chain((3..=8).filter(|_| start == 65))
            .find(|s| !used.contains(s) && !crate::tutorial_flags::locked(state, *s))
        else {
            return Ok(false);
        };
        used.insert(slot);
        bag.push((slot, item, if gear { 1 } else { count }));
    }
    Ok(true)
}
fn add_exp(row: &CharacterRecord, amount: u32) -> Result<CharacterRecord, StoreError> {
    let total = row
        .effective_experience()?
        .saturating_add(u64::from(amount));
    crate::premium_reconcile::grant_growth_experience(row, total, level_for_experience(total))
}
// The original floor is resolved only for a nonempty original reward,
// after the ordinary award has updated the reached level.
fn has_source_reward(award: &Award) -> bool {
    award.exp != 0 || award.gold != 0 || !award.items.is_empty()
}

#[cfg(test)]
pub(crate) fn campaign_handin(
    s: &NativeAccountSnapshot,
    r: &CharacterRecord,
    id: u32,
) -> Result<Option<CharacterRecord>, StoreError> {
    campaign_handin_at(s, r, id, "Town")
}

#[cfg(test)]
pub(crate) fn campaign_handin_at(
    s: &NativeAccountSnapshot,
    r: &CharacterRecord,
    id: u32,
    phase: &str,
) -> Result<Option<CharacterRecord>, StoreError> {
    let choice = if id == crate::mia_faction_prereq::QUEST {
        u16::MAX
    } else {
        0
    };
    Ok(plan_turn_in(s, r, id, choice, phase, 1798300000, &mut 0)?.map(|p| p.next))
}

#[cfg(test)]
pub(crate) fn campaign_growth(
    book: &Rewards,
    row: CharacterRecord,
    id: u32,
) -> Result<CharacterRecord, StoreError> {
    let mut a = resolve(book, &row, id, 0)?.ok_or_else(invalid)?;
    let level = row.level;
    apply_original_award_growth(row, level, &mut a, NativeQuestCatalog::pinned()?, id)
}

fn apply_original_award_growth(
    mut candidate: CharacterRecord,
    row_level: u8,
    award: &mut Award,
    quests: &NativeQuestCatalog,
    id: u32,
) -> Result<CharacterRecord, StoreError> {
    let story = crate::campaign86::configured()?.is_some();
    award.exp = crate::premium_reconcile::stage86_xp(&candidate, u64::from(award.exp))? as u32;
    if award.exp > 0 && row_level < 100 {
        candidate = add_exp(&candidate, award.exp)?;
    }
    if has_source_reward(award) {
        let floor = quests
            .story_catch_up_floor(&candidate, id)?
            .min(if story { 86 } else { 100 });
        if floor > candidate.level {
            let total = experience_for_level(floor).map_err(|_| invalid())?;
            let current = candidate.effective_experience()?;
            if total > current {
                award.exp =
                    (u64::from(award.exp) + total - current).min(u64::from(u32::MAX)) as u32;
                candidate =
                    crate::premium_reconcile::grant_growth_experience(&candidate, total, floor)?;
            }
        }
    }
    Ok(candidate)
}

// Detached restriction-only calculation for a previously resolved original
// reward; not an account qualification, current-role witness or save candidate.
#[allow(dead_code)] // Held until the verified staged transaction can supply source inputs.
fn plan_restricted_award_growth(
    mut award: Award,
    launch: dof100_domain::stage_launch_policy::StageLaunch,
    qualified: Option<dof100_domain::content_stage::ContentStage>,
    current: dof100_domain::native_level_progression::OriginalLevelXp,
    resolve_floor: impl FnOnce(
        dof100_domain::native_level_progression::OriginalLevelXp,
    ) -> Result<
        u8,
        dof100_domain::stage_launch_policy::LaunchExperienceDeferred,
    >,
) -> Result<
    (
        Award,
        dof100_domain::native_level_progression::OriginalLevelXp,
    ),
    dof100_domain::stage_launch_policy::LaunchExperienceDeferred,
> {
    use dof100_domain::stage_launch_policy::{LaunchExperienceDeferred as D, StageLaunch};
    if matches!(launch, StageLaunch::Legacy) {
        return Err(D::LaterStagePolicy);
    }
    let earned = launch.compare_verified_exp(qualified, current, u64::from(award.exp))?;
    let reached = earned.original.after;
    let floor = if has_source_reward(&award) {
        resolve_floor(reached)?
    } else {
        0
    };
    let after = launch.compare_verified_quest_floor(qualified, reached, floor)?;
    award.exp = u32::try_from(after.original.after.total_exp() - current.total_exp())
        .map_err(|_| D::InvalidSourceQuestFloor)?;
    Ok((award, after.original.after))
}

pub(crate) fn event_step(id: u32) -> bool {
    matches!(
        id,
        3609 | 3610
            | 5149
            | 3613
            | 3472
            | 3474
            | 3817
            | 3680
            | 3687
            | 3688
            | 3689
            | 3693
            | 3763
            | 3767
    )
}

pub(crate) fn event_parent(id: u32) -> bool {
    NativeQuestCatalog::pinned()
        .is_ok_and(|catalog| catalog.all_steps(id).iter().copied().any(event_step))
        && crate::campaign86::configured()
            .ok()
            .flatten()
            .is_some_and(|book| book.nodes.contains_key(&id))
}

// LevelStory.ResumeStoryEventAsync retries one earned event on a parent
// interaction. A map-only step still needs its own room completion event.
pub(crate) fn resume_story_event(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    parent: u32,
    phase: &str,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    if phase != "Town" || row.level > 86 || !event_parent(parent) {
        return Ok(None);
    }
    let catalog = NativeQuestCatalog::pinned()?;
    let done = ids(&row.state()?, "completed_quests")?
        .into_iter()
        .collect();
    if !catalog
        .next_accept_step(parent, &done)
        .is_some_and(|step| event_step(step) && catalog.parent_id(step) == Some(parent))
    {
        return Ok(None);
    }
    advance_story_step(snapshot, row, parent, now)
}

// C# LevelStory.EventStep and map-only children have no separate turn-in
// NPC. Apply the same costs/rewards to the in-flight row, never save twice.
pub(crate) fn advance_story_step(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    parent: u32,
    now: i64,
) -> Result<Option<CharacterRecord>, StoreError> {
    let Some(book) = crate::campaign86::configured()? else {
        return Ok(None);
    };
    let catalog = NativeQuestCatalog::pinned()?;
    let state = row.state()?;
    let accepted = accepted_ids(&state)?;
    let done = ids(&state, "completed_quests")?.into_iter().collect();
    let Some(step) = catalog.next_accept_step(parent, &done) else {
        return Ok(None);
    };
    if (parent == 3146 && (step != 3054 || !crate::quests::starter_history(row, step)?))
        || !book.nodes.contains_key(&parent)
        || !book.auto_step(parent, step)
        || !accepted.contains(&parent)
        || !accepted.contains(&step)
        || done.contains(&parent)
        || !catalog.requirements_state(parent, &done)
        || !catalog.acceptance_character_eligible(row, parent)?
    {
        return Ok(None);
    }
    let projected = crate::inventory::runtime_row(snapshot, row, now)?;
    if NativeQuestProgressView::new(
        &projected,
        catalog,
        NativeQuestProgressCatalog::pinned()?,
        now,
    )?
    .remaining(step)?
        != 0
    {
        return Ok(None);
    }
    if parent == 3146 {
        // Source FinishMapStep: the terminal step has no quest reward.
        // The prior Toby event was committed by the object handler.
        let mut active = accepted;
        let mut completed = ids(&state, "completed_quests")?;
        if !catalog.acceptance_character_eligible(row, step)?
            || !catalog.finish_step_allowed(step, &active.iter().copied().collect(), &done)
            || !catalog.requirements_state(step, &done)
        {
            return Ok(None);
        }
        completed.push(step);
        active.retain(|q| *q != step);
        let mut next = state;
        next["accepted_quests"] = json!(active);
        next["completed_quests"] = json!(completed);
        clear_objective_flags(&mut next, step);
        let mut candidate = row.clone();
        candidate.state_json = next.to_string();
        return crate::selection_switch::commit_projection(snapshot, row, &candidate, now)
            .map(Some);
    }
    // Evaluate against this same transaction's intermediate inventory.
    let mut staged = snapshot.clone();
    let prior = staged
        .characters
        .iter_mut()
        .find(|c| c.id == row.id && c.account_id == row.account_id)
        .ok_or_else(invalid)?;
    *prior = row.clone();
    Ok(plan(&staged, row, step, u16::MAX, "Town", now, &mut 0)?.map(|r| r.next))
}
fn clear_objective_flags(next: &mut Value, id: u32) {
    for key in [
        "npc_quest_ready",
        "epic_hunt_counts",
        "quest_hunt_ready",
        "wisdom_map_ready",
        "quest_clear_counts",
        "quest_last_clear_day",
    ] {
        if let Some(map) = next.get_mut(key).and_then(Value::as_object_mut) {
            map.shift_remove(&id.to_string());
        }
    }
}
struct Candidate {
    next: CharacterRecord,
    exp: u32,
    capped_adventure: Option<Value>,
}
// When a ready child was the last missing objective, evaluate its parent
// against the post-cost row. Keep the original snapshot for the single CAS.
// A still-incomplete parent gets a failure ACK but retains the earned step.
fn plan_turn_in(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    id: u32,
    choice: u16,
    phase: &str,
    now: i64,
    missing: &mut usize,
) -> Result<Option<Candidate>, StoreError> {
    let Some(next) = resume_story_event(snapshot, row, id, phase, now)? else {
        return plan(snapshot, row, id, choice, phase, now, missing);
    };
    let mut staged = snapshot.clone();
    let prior = staged
        .characters
        .iter_mut()
        .find(|r| *r == row)
        .ok_or(StoreError::RevisionConflict)?;
    *prior = next.clone();
    Ok(
        plan(&staged, &next, id, choice, phase, now, missing)?.or(Some(Candidate {
            next,
            exp: 0,
            capped_adventure: None,
        })),
    )
}

fn plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    id: u32,
    choice: u16,
    phase: &str,
    now: i64,
    missing_equipment: &mut usize,
) -> Result<Option<Candidate>, StoreError> {
    let entry = (crate::campaign86::cube_gate(id) || matches!(id, 4539 | 2002 | 12829))
        && crate::campaign86::configured()?.is_some();
    if entry
        && (phase != "Town"
            || row.level > 86
            || (id == 12829
                && (!crate::campaign86::anton_enabled()
                    || !ids(&row.state()?, "completed_quests")?.contains(&3779))))
    {
        return Ok(None);
    }
    let single = crate::campaign86::awakening_cost(id);
    if single && (phase != "Town" || row.level > 86) {
        return Ok(None);
    }
    let is_shared = shared::delta(id).is_some();
    let data = if single || crate::campaign86::cube_gate(id) {
        &crate::campaign86::configured()?.ok_or_else(invalid)?.awards
    } else if matches!(id, 3181 | 3182 | 3209) {
        shared_catalog()?
    } else if catalog()?.quests.contains_key(&id) {
        catalog()?
    } else if midline_catalog()?.quests.contains_key(&id) {
        midline_catalog()?
    } else if late_catalog()?.quests.contains_key(&id) {
        late_catalog()?
    } else if let Some(book) = crate::campaign86::configured()?
        && (entry || book.nodes.contains_key(&id))
    {
        &book.awards
    } else {
        late_catalog()?
    };
    let globals = if is_shared {
        let Some(globals) = shared::updated_globals(snapshot, &row.account_id, id)? else {
            return Ok(None);
        };
        Some(globals)
    } else {
        None
    };
    let logical = if is_shared {
        crate::selection_switch::source_selected_runtime(snapshot, row)?
    } else {
        row.clone()
    };
    let quests = NativeQuestCatalog::pinned()?;
    let progress = NativeQuestProgressCatalog::pinned()?;
    let capped_daily = row.level == 100 && matches!(id, 13050 | 13053);
    // Exact ordinary title cases only. C31 already accepts the original
    // title catalog through its plain path; no new generic route is opened.
    let awakening_title = AWAKENING_TITLES.iter().find(|entry| entry.0 == id);
    let ordinary_title = matches!(id, 6577 | 6595) || awakening_title.is_some();
    if (row.level >= 100 && !ordinary_title && !capped_daily)
        || !data.quests.contains_key(&id)
        || !(matches!(id, 13050 | 13053)
            || ordinary_title
            || quests.manual_acceptance_scope(id)
            || crate::campaign86::configured()?.is_some_and(|b| b.second_step(id))
            || id == 3273 && crate::campaign86::configured()?.is_some())
        || (progress.is_npc_objective(id) && phase != "Town")
    {
        return Ok(None);
    }
    // Only the native host's default-closed activity profile is implemented.
    // An account with an existing pass document must await atomic pass credit.
    if snapshot
        .globals
        .get("BattlePass")
        .and_then(|v| v.get(&row.account_id))
        .is_some_and(|v| !v.is_null())
    {
        return Ok(None);
    }
    let state = logical.state()?;
    if id == 3150
        && (phase != "Town"
            || !(crate::quests::starter_history(row, id)?
                || crate::story3150_archive::handin_ready_observed(&state, row.job, row.level)))
    {
        return Ok(None);
    }
    if id == crate::mia_faction_prereq::QUEST
        && (phase != "Town"
            || choice != u16::MAX
            || !crate::mia_faction_prereq::eligible(&logical, now, true)?)
    {
        return Ok(None);
    }
    if state.get("blade_song").is_some_and(|v| !v.is_null()) {
        return Ok(None);
    }
    if let Some((_, level, stage, _)) = awakening_title {
        let Ok(grow) = crate::completion_projection::grow(&logical) else {
            return Ok(None);
        };
        if row.level < *level || !(*stage..=3).contains(&(grow >> 4)) {
            return Ok(None);
        }
    }
    let mut active = accepted_ids(&state)?;
    let mut done = ids(&state, "completed_quests")?;
    let flags = done.iter().copied().collect::<BTreeSet<_>>();
    if !active.contains(&id)
        || flags.contains(&id)
        || !quests.acceptance_character_eligible(row, id)?
        || !quests.finish_step_allowed(id, &active.iter().copied().collect(), &flags)
        || ((single
            || ordinary_title
            || crate::campaign86::configured()?.is_some_and(|book| book.nodes.contains_key(&id)))
            && !quests.requirements_state(id, &flags))
        || (matches!(id, 3100 | 3101)
            && (!(30..100).contains(&row.level)
                || !quests.requirements_state(id, &flags)
                || state["npc_quest_ready"]
                    .get(id.to_string())
                    .and_then(Value::as_bool)
                    != Some(true)))
        || (id == 4875
            && (!quests.requirements_state(id, &flags)
                || !(crate::quests::starter_history(row, id)?
                    || crate::story3148_archive::meeting_current(Some(snapshot), row, true)?)))
    {
        return Ok(None);
    }
    if let Some(book) = crate::campaign86::configured()?
        && book.second_step(id)
        && (!book.current_second_step(row, id)?
            || (progress.is_npc_objective(id) && !flags.contains(&3616)))
    {
        return Ok(None);
    }
    let runtime = crate::inventory::runtime_row(snapshot, row, now)?;
    let view = NativeQuestProgressView::new(&runtime, quests, progress, now)?;
    if view.remaining(id)? != 0 {
        return Ok(None);
    }
    let Some(mut award) = resolve(data, row, id, choice)? else {
        return Ok(None);
    };
    let base = award.exp;
    if row.level <= 94
        && state
            .get("adventure_quest_exp_until")
            .and_then(Value::as_i64)
            .is_some_and(|v| v > now)
    {
        award.exp = (u64::from(base) * 110 / 100).min(u64::from(u32::MAX)) as u32;
    }
    if crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?.active(84, now)
    {
        award.exp = award
            .exp
            .saturating_add((u64::from(base) * 20 / 100) as u32);
    }
    // Quest progress reads the full account view. Ordinary story settlement
    // must only write the physical inventory. Shared balances are projected
    // in slots 363..374 and are settled through their own transaction.
    let physical_story = !is_shared
        && row.level <= 86
        && (entry
            || crate::campaign86::configured()?.is_some_and(|book| book.nodes.contains_key(&id)));
    let original = if physical_story {
        crate::tutorial_flags::inventory(&state, now)
    } else {
        crate::tutorial_flags::inventory(&runtime.state()?, now)
    };
    let mut bag = original.clone();
    let mut gold = crate::ordinary3_pickup::wallet(&state, "gold");
    let prior_gold = gold;
    let costs = progress.ordinary_finish_costs(id);
    if id == 3150
        && (!costs.is_empty()
            || award.items.len() != 3
            || award.items.iter().copied().collect::<BTreeSet<_>>()
                != BTreeSet::from([(20008, 1), (22006, 1), (24007, 1)]))
    {
        return Ok(None);
    }
    if id == crate::mia_faction_prereq::QUEST
        && (base != 2_841_668
            || (row.level == 96 && award.exp != base)
            || award.gold != 7_344
            || !award.items.is_empty()
            || !costs.is_empty())
    {
        return Ok(None);
    }
    // Original TitleBook.CorrectReward and zero-cost checks for these exact
    // fixed titles. Existing receipt and balance logic remains unchanged.
    let fixed_title = if id == 6577 {
        Some(26685)
    } else {
        awakening_title.map(|entry| entry.3)
    };
    if let Some(item) = fixed_title
        && (!costs.is_empty()
            || award.exp != 0
            || award.gold != 0
            || award.items.as_slice() != [(item, 1)]
            || data.item_cats.get(&item) != Some(&1)
            || progress
                .reward_equipment(u32::try_from(item).map_err(|_| invalid())?)
                .0
                != 17)
    {
        return Ok(None);
    }
    for pair in costs.chunks_exact(2) {
        let (item, mut owed) = (pair[0], pair[1]);
        if item < 0 || owed <= 0 {
            return Ok(None);
        }
        if item == 0 {
            let Ok(n) = i32::try_from(owed) else {
                return Ok(None);
            };
            let Some(next) = gold.checked_sub(n).filter(|x| *x >= 0) else {
                return Ok(None);
            };
            gold = next;
            continue;
        }
        // Shared material authority is intentionally not a physical bag cost.
        for index in (0..bag.len()).rev() {
            if owed == 0 {
                break;
            }
            if bag[index].1 != item || crate::tutorial_flags::locked(&state, bag[index].0) {
                continue;
            }
            if (363..=374).contains(&bag[index].0) && !shared::pays(id, item, bag[index].0) {
                return Ok(None);
            }
            let used = bag[index].2.min(owed);
            owed -= used;
            bag[index].2 -= used;
            if bag[index].2 == 0 {
                bag.remove(index);
            }
        }
        if owed != 0 {
            return Ok(None);
        }
    }
    if !costs.len().is_multiple_of(2) {
        return Ok(None);
    }
    let Some(after_gold) = i32::try_from(award.gold)
        .ok()
        .and_then(|v| gold.checked_add(v))
    else {
        return Ok(None);
    };
    let mut next = state.clone();
    for &(slot, _, _) in &original {
        if !bag.iter().any(|b| b.0 == slot)
            && !crate::tutorial_flags::clear_position(&mut next, &state, slot, false, now)
        {
            return Ok(None);
        }
    }
    for (index, &(item, count)) in award.items.iter().enumerate() {
        let placed = if is_shared && item == shared::ITEM {
            shared::reward_cube(&state, &mut bag, count)
        } else {
            place(data, progress, &state, &mut bag, item, count)?
        };
        if !placed {
            let gear = |item: i64| {
                data.item_cats.get(&item) == Some(&1)
                    || progress.reward_equipment(item as u32).0 >= 0
            };
            let occupied = bag.iter().map(|b| b.0).collect::<BTreeSet<_>>();
            if gear(item)
                && award.items[index..].iter().all(|&(i, c)| c == 1 && gear(i))
                && occupied.len() == bag.len()
                && (9..=40 + crate::tutorial_flags::expansion(&state)).all(|slot| {
                    occupied.contains(&slot) || crate::tutorial_flags::locked(&state, slot)
                })
            {
                *missing_equipment = award.items.len() - index;
            }
            return Ok(None);
        }
    }
    // Share the completion's atomic inventory + quest save. A full consumable
    // tab leaves the quest active so the player can clear space and retry.
    let starter = id == 3145 && crate::starter86::enabled();
    if starter && !crate::starter86::issue(&state, &mut bag)? {
        return Ok(None);
    }
    if starter || !costs.is_empty() || !award.items.is_empty() {
        if !is_shared && bag.iter().any(|b| (363..=374).contains(&b.0)) {
            return Ok(None);
        }
        if award.items.is_empty() && !starter {
            next = crate::period_inventory::write_remaining_inventory(&next, &bag, now)?;
        } else {
            let Some(received) =
                crate::tutorial_flags::write_received_untimed(&logical, next, &bag, now, |item| {
                    (data.item_cats.contains_key(&item) || starter && item == 498000001)
                        .then(|| crate::repair_catalog::max_durability(item as u32).ok())
                        .flatten()
                })?
            else {
                return Ok(None);
            };
            next = received.state()?;
        }
    }
    if after_gold != prior_gold {
        next["gold"] = json!(after_gold);
    }
    done.push(id);
    let children = quests.finish_children(id);
    active.retain(|q| *q != id && !children.contains(q));
    quests.append_accept_steps(&mut active, &done.iter().copied().collect());
    next["accepted_quests"] = json!(active);
    next["completed_quests"] = json!(done);
    if id == 6170 && crate::campaign86::j_profile() {
        next["ex_equip_slot_stat"] = json!(crate::growth_equip_ticket::slot_stat(&next) | 16);
    }
    if matches!(id, 13050 | 13053) {
        let day = dof100_domain::FatigueDay::from_unix_seconds(now).ordinal();
        next["quest_daily_day"] = json!(crate::store::fatigue_day(day));
    }
    clear_objective_flags(&mut next, id);
    let mut candidate = row.clone();
    candidate.state_json = next.to_string();
    // Northmyre's branch-specific clear grants first awakening on the
    // pre-reward level. A ticket user keeps their existing stage and ranks.
    if (single || physical_story && crate::quests::northmyre(id)) && quests.awakening(id) == 1 {
        let grow = crate::completion_projection::grow(row)?;
        if grow >> 4 == 0 {
            if row.level < 50 {
                return Ok(None);
            }
            candidate = crate::premium_reconcile::grant_awakening_stage(&candidate, grow | 0x10)?;
        }
    }
    if (single || physical_story) && quests.awakening(id) == 2 {
        let grow = crate::completion_projection::grow(row)?;
        if grow >> 4 != 1 || row.level < 75 {
            return Ok(None);
        }
        candidate =
            crate::premium_reconcile::grant_awakening_stage(&candidate, (grow & 15) | 0x20)?;
    }
    candidate = apply_original_award_growth(candidate, row.level, &mut award, quests, id)?;
    if candidate.level >= 100
        && !capped_daily
        && (!ordinary_title || row.level != 100 || award.exp != 0 || award.gold != 0)
    {
        return Ok(None);
    }
    candidate = if let Some(globals) = globals.as_ref() {
        shared::physical_after(row, &candidate, snapshot, globals, now)?
    } else {
        let projected = crate::selection_switch::commit_projection(snapshot, row, &candidate, now)?;
        if id == crate::mia_faction_prereq::QUEST && projected != candidate {
            return Ok(None);
        }
        projected
    };
    // Original characters already at Lv100 contribute the earned quest EXP
    // to the account and eligible character mastery, not ordinary row EXP.
    // The resulting account document must be committed with the item and
    // daily receipt, and the C34 ACK's ordinary experience is zero.
    let capped_adventure = if capped_daily {
        Some(crate::tutorial_combat::credit_capped_experience(
            snapshot,
            row,
            u64::from(award.exp),
            now,
        )?)
    } else {
        None
    };
    Ok(Some(Candidate {
        next: candidate,
        exp: if capped_daily { 0 } else { award.exp },
        capped_adventure,
    }))
}

pub struct FinishResult {
    pub saved: Option<PreparedSessionCommand>,
    pub quest: u32,
    pub exp: u32,
    pub missing_equipment: usize,
    pub failure_code: u8,
    pub shared_before: Option<(NativeAccountSnapshot, CharacterRecord)>,
    pub feedback: Option<String>,
}
pub fn execute(
    store: &NativeMysqlStore,
    row: Option<&CharacterRecord>,
    account: Option<&str>,
    current: bool,
    phase: &str,
    body: &[u8],
    now: i64,
) -> Result<FinishResult, StoreError> {
    execute_scoped(
        store,
        FinishScope {
            row,
            account,
            current,
            phase,
            body,
            now,
            selected_snapshot: None,
        },
    )
}
pub struct FinishScope<'a> {
    pub row: Option<&'a CharacterRecord>,
    pub account: Option<&'a str>,
    pub current: bool,
    pub phase: &'a str,
    pub body: &'a [u8],
    pub now: i64,
    pub selected_snapshot: Option<&'a NativeAccountSnapshot>,
}
pub fn execute_scoped(
    store: &NativeMysqlStore,
    scope: FinishScope<'_>,
) -> Result<FinishResult, StoreError> {
    let FinishScope {
        row,
        account,
        current,
        phase,
        body,
        now,
        selected_snapshot,
    } = scope;
    let fail = || FinishResult {
        saved: None,
        quest: 0,
        exp: 0,
        missing_equipment: 0,
        failure_code: 7,
        shared_before: None,
        feedback: None,
    };
    if row.is_some() && (!current || row.is_some_and(|r| Some(r.account_id.as_str()) != account)) {
        return Ok(FinishResult {
            failure_code: 20,
            ..fail()
        });
    }
    let (Some(row), Some(account), Some(raw)) = (row, account, body.get(2..4)) else {
        return Ok(fail());
    };
    if !current || row.account_id != account {
        return Ok(fail());
    }
    let id = u32::from(u16::from_le_bytes(raw.try_into().expect("two bytes")));
    let choice = body.get(4..6).map_or(u16::MAX, |v| {
        u16::from_le_bytes(v.try_into().expect("two bytes"))
    });
    let is_mia = id == crate::mia_faction_prereq::QUEST;
    if is_mia && !crate::mia_faction_prereq::exact_finish(body) {
        return Ok(fail());
    }
    let is_shared = shared::delta(id).is_some();
    let feedback = if is_shared {
        let Some(scope) = selected_snapshot else {
            return Ok(fail());
        };
        shared::feedback(id, row, scope, now).ok().flatten()
    } else {
        None
    };
    let mut missing_equipment = 0;
    let attempt = (|| {
        let snapshot = store.account_snapshot(account)?;
        let physical = if is_shared || shared::paid_parent(id) {
            let scope = selected_snapshot.ok_or(StoreError::RevisionConflict)?;
            shared::physical_selected(scope, &snapshot, row)?
        } else if is_mia {
            let expected = selected_snapshot.ok_or(StoreError::RevisionConflict)?;
            let cached = expected
                .characters
                .iter()
                .find(|r| r.id == row.id && r.account_id == account)
                .ok_or(StoreError::RevisionConflict)?;
            if !crate::manual_past_skip::same_physical_authority(expected, &snapshot, cached)
                || (row != cached
                    && crate::selection_switch::source_selected_runtime(expected, cached)? != *row)
            {
                return Err(StoreError::RevisionConflict);
            }
            cached.clone()
        } else {
            if !snapshot.characters.iter().any(|r| r == row) {
                return Err(StoreError::RevisionConflict);
            }
            row.clone()
        };
        let Some(candidate) = plan_turn_in(
            &snapshot,
            &physical,
            id,
            choice,
            phase,
            now,
            &mut missing_equipment,
        )?
        else {
            return Ok(None);
        };
        let payment = if is_shared {
            Some(id)
        } else {
            shared::payment(&physical, &candidate.next)?
        };
        let saved = if let Some(cost) = payment {
            store.save_native_quest_cube_stage(&snapshot, &candidate.next, cost)?
        } else if let Some(globals) = candidate.capped_adventure.as_ref() {
            store.save_native_quest_adventure_stage(&snapshot, &candidate.next, globals, id)?
        } else {
            store.save_native_character_no_cera_delta_stage(&snapshot, &candidate.next)?
        };
        Ok(Some(FinishResult {
            saved: Some(saved),
            quest: id,
            exp: candidate.exp,
            missing_equipment: 0,
            failure_code: 7,
            shared_before: payment.is_some().then_some((snapshot, physical)),
            feedback: None,
        }))
    })();
    match attempt {
        Ok(Some(value)) => Ok(value),
        Ok(None) => Ok(FinishResult {
            quest: id,
            missing_equipment,
            feedback,
            ..fail()
        }),
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
            Ok(FinishResult { feedback, ..fail() })
        }
        Err(StoreError::InvalidRecord) if is_shared || is_mia => {
            Ok(FinishResult { feedback, ..fail() })
        }
        Err(error) => Err(error),
    }
}
pub fn packets(
    before: &CharacterRecord,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    quest: u32,
    exp: u32,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    packets_with_pool(before, snapshot, row, quest, exp, now, None)
}
pub(crate) fn quest_item_changes(
    prior: &CharacterRecord,
    after: &CharacterRecord,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let packet = |class, opcode, body, compressed| EntryPacket {
        class,
        opcode,
        body,
        compressed,
    };
    let mut result = Vec::new();
    let old = crate::inventory::rows_at(&prior.state()?, now)?;
    let state = after.state()?;
    let bag = crate::inventory::rows_at(&state, now)?;
    let slots = old
        .iter()
        .chain(bag.iter())
        .map(|i| i.0)
        .collect::<BTreeSet<_>>();
    for slot in slots {
        let a = old.iter().find(|i| i.0 == slot);
        let b = bag.iter().find(|i| i.0 == slot);
        if a == b {
            continue;
        }
        let (item, count) = b.map_or((i64::from(u32::MAX), 0), |v| (v.1, v.2));
        let durability = crate::repair_catalog::max_durability(item as u32)?;
        result.push(packet(
            0,
            14,
            crate::ordinary3_pickup::item_update(&state, slot, item, count, durability)?,
            false,
        ));
    }
    let gold = crate::ordinary3_pickup::wallet(&state, "gold");
    if gold != crate::ordinary3_pickup::wallet(&prior.state()?, "gold") {
        result.push(packet(
            0,
            14,
            dof100_wire::GoldWallet14::new(gold as u32)
                .map_err(|_| invalid())?
                .encode()
                .to_vec(),
            false,
        ));
    }
    Ok(result)
}

pub fn packets_with_pool(
    before: &CharacterRecord,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    quest: u32,
    exp: u32,
    now: i64,
    prior_snapshot: Option<&NativeAccountSnapshot>,
) -> Result<Vec<EntryPacket>, StoreError> {
    let packet = |class, opcode, body, compressed| EntryPacket {
        class,
        opcode,
        body,
        compressed,
    };
    let prior = if let Some(prior) = prior_snapshot {
        crate::selection_switch::source_selected_runtime(prior, before)?
    } else {
        before.clone()
    };
    let after = if prior_snapshot.is_some() {
        crate::selection_switch::source_selected_runtime(snapshot, row)?
    } else {
        row.clone()
    };
    let mut result = quest_item_changes(&prior, &after, now)?;
    let state = after.state()?;
    if exp > 0 {
        let bonus = state
            .get("gm_sp")
            .and_then(Value::as_i64)
            .and_then(|v| i32::try_from(v).ok())
            .map_or(0, i64::from);
        let spent = state
            .get("sp_spent")
            .and_then(Value::as_i64)
            .unwrap_or(0)
            .max(0);
        let sp = ((i64::from(
            natural_points_for_level(row.level)
                .map_err(|_| invalid())?
                .sp,
        ) + bonus)
            .clamp(0, 65535)
            - spent)
            .max(0) as u16;
        let body = dof100_wire::PreparedNativeExperience37::new(Some(
            dof100_wire::ObservedNativeExperience37 {
                level: row.level,
                stored_experience: row.effective_experience()?,
                available_sp: sp,
            },
        ))
        .map_err(|_| invalid())?
        .body()
        .to_vec();
        result.push(packet(0, 37, body, false));
    }
    let awakened = (crate::campaign86::awakening_cost(quest)
        || crate::quests::northmyre(quest)
        || crate::campaign86::configured()?.is_some_and(|b| b.second_step(quest)))
        && crate::completion_projection::grow(before)? != crate::completion_projection::grow(row)?;
    let mut awakening_ack = None;
    if row.level > before.level || awakened {
        let contract = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?
            .skill_contract(now);
        if awakened {
            let mut ack = crate::completion_projection::awakening_ack(
                row,
                quest,
                crate::completion_projection::grow(row)? >> 4,
                contract,
            )?;
            ack[4..8].copy_from_slice(&exp.to_le_bytes());
            awakening_ack = Some(ack);
        }
        result.push(packet(
            0,
            19,
            crate::skills::skill19_body(row, crate::skills::NativeTpCatalog::pinned()?, contract)?,
            false,
        ));
    }
    if event_parent(quest) && !ids(&state, "completed_quests")?.contains(&quest) {
        result.extend(
            crate::quest_accept::snapshot_packets(snapshot, row, now)?
                .into_iter()
                .filter(|p| p.opcode != 345),
        );
        result.push(packet(1, 34, vec![0, 7, 0], false));
        return Ok(result);
    }
    let ack = awakening_ack.unwrap_or_else(|| {
        let mut ack = vec![1];
        ack.extend((quest as u16).to_le_bytes());
        ack.push(0);
        ack.extend(exp.to_le_bytes());
        ack.extend([0; 3]);
        ack
    });
    result.push(packet(1, 34, ack, false));
    result.extend(
        crate::quest_accept::snapshot_packets(snapshot, row, now)?
            .into_iter()
            .filter(|p| p.opcode != 345),
    );
    Ok(result)
}

pub fn failure_packets(result: &FinishResult) -> Result<Vec<EntryPacket>, StoreError> {
    let mut packets = vec![EntryPacket {
        class: 1,
        opcode: 34,
        body: vec![0, result.failure_code, 0],
        compressed: false,
    }];
    if result.missing_equipment > 0
        && matches!(result.quest, 3145 | 3146 | 3149 | 3150 | 3151 | 3169 | 3170)
    {
        crate::mailbox_commands::activity(
            &mut packets,
            &format!(
                "装备栏还差 {} 格。任务进度已保留，腾出空位后可再次交付。",
                result.missing_equipment
            ),
            true,
        )?;
    }
    if let Some(feedback) = result.feedback.as_ref() {
        crate::mailbox_commands::activity(&mut packets, feedback, true)?;
    }
    Ok(packets)
}

#[cfg(test)]
mod legacy_smoke_13050;

#[cfg(test)]
mod ordinary_10100_reward_tests {
    use super::*;
    use crate::store::AccountRecord;

    fn detached(level: u8, state: Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "detached-side-reward".into(),
            slot: 0,
            name: "fixture".into(),
            level,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        }
    }

    #[test]
    fn source_side_reward_10100_matches_all_actual_level_samples() {
        let data = catalog().unwrap();
        let witness = ordinary_side_reward_witness(data).unwrap();
        for sample in witness.samples {
            let level = u8::try_from(sample["Level"].as_u64().unwrap()).unwrap();
            // This is an empty detached numeric view for the original reward
            // rule, not a task, role grant, actual completion or save.
            let row = detached(level, json!({}));
            let reward = resolve(data, &row, 10100, 0).unwrap().unwrap();
            assert_eq!(u64::from(reward.exp), sample["Exp"].as_u64().unwrap());
            assert_eq!(u64::from(reward.gold), sample["Gold"].as_u64().unwrap());
            assert!(reward.items.is_empty());
        }
    }

    #[test]
    fn ordinary_10100_still_requires_legal_active_ready_task() {
        // Detached rejection tests only; no actual player or persisted task.
        let active = json!({
            "accepted_quests": [10100],
            "completed_quests": [],
            "inventory": []
        });
        let ready = json!({
            "accepted_quests": [10100],
            "completed_quests": [],
            "npc_quest_ready": {"10100": true},
            "inventory": []
        });
        let mut no_active = ready.clone();
        no_active["accepted_quests"] = json!([]);
        let mut completed = no_active.clone();
        completed["completed_quests"] = json!([10100]);
        for (level, phase, state) in [
            (17, "Town", active),
            (17, "Town", no_active),
            (17, "Town", completed),
            // Minimum level governs new offers, not previously accepted tasks.
            // No synthetic completion is attempted for an under-level active row.
            (100, "Town", ready.clone()),
            (17, "Dungeon", ready),
        ] {
            let row = detached(level, state);
            let snapshot = NativeAccountSnapshot {
                revision: 1,
                account: AccountRecord {
                    id: row.account_id.clone(),
                    created: 0,
                    password_hash: None,
                    other: BTreeMap::new(),
                },
                globals: json!({
                    "AccountFixedMaterials": {
                        (row.account_id.clone()): {
                            "Version": 1, "Revision": 0,
                            "Counts": [0,0,0,0,0,0,0,0,0,0,0,0]
                        }
                    }
                }),
                characters: vec![row.clone()],
            };
            let mut missing = 0;
            assert!(
                plan(&snapshot, &row, 10100, 0, phase, 1798300000, &mut missing)
                    .unwrap()
                    .is_none()
            );
            assert_eq!(snapshot.characters, vec![row]);
            assert_eq!(snapshot.revision, 1);
        }
    }
    #[test]
    fn source_ordinary_pair_matches_all_140_original_numeric_samples() {
        let data = catalog().unwrap();
        let witness = ordinary_pair_witness(data).unwrap();
        for row in witness.entries {
            for sample in row.samples {
                let level = u8::try_from(sample["Level"].as_u64().unwrap()).unwrap();
                // Pure detached numeric reward calculation, not a role or
                // an accepted/ready task, actual hand-in, or save.
                let actor = detached(level, json!({}));
                let reward = resolve(data, &actor, row.quest, 0).unwrap().unwrap();
                assert_eq!(u64::from(reward.exp), sample["Exp"].as_u64().unwrap());
                assert_eq!(u64::from(reward.gold), sample["Gold"].as_u64().unwrap());
                assert!(reward.items.is_empty());
            }
        }
    }

    #[test]
    fn ordinary_pair_still_rejects_unready_or_outside_supported_current_role() {
        for id in [3100u32, 3101] {
            let active = json!({"accepted_quests":[id],"completed_quests":[],"inventory":[]});
            let mut ready = active.clone();
            ready["npc_quest_ready"] = json!({(id.to_string()):true});
            let mut no_active = ready.clone();
            no_active["accepted_quests"] = json!([]);
            let mut completed = no_active.clone();
            completed["completed_quests"] = json!([id]);
            for (level, phase, state) in [
                (30, "Town", active),
                (30, "Town", no_active),
                (30, "Town", completed),
                (29, "Town", ready.clone()),
                (100, "Town", ready.clone()),
                (30, "Dungeon", ready),
            ] {
                // Detached rejected plans only, no actual task or save.
                let row = detached(level, state);
                let snapshot = NativeAccountSnapshot {
                    revision: 1,
                    account: AccountRecord {
                        id: row.account_id.clone(),
                        created: 0,
                        password_hash: None,
                        other: BTreeMap::new(),
                    },
                    globals: json!({"AccountFixedMaterials":{(row.account_id.clone()):{
                        "Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]
                    }}}),
                    characters: vec![row.clone()],
                };
                let mut missing = 0;
                assert!(
                    plan(&snapshot, &row, id, 0, phase, 1798300000, &mut missing)
                        .unwrap()
                        .is_none()
                );
                assert!(snapshot.characters == vec![row] && snapshot.revision == 1);
            }
        }
    }
    #[test]
    fn original_3148_ordinary_hand_in_catalog_row_is_not_a_new_grant() {
        let catalog = catalog().unwrap();
        let row = catalog.quests.get(&3148).unwrap().as_ref().unwrap();
        assert_eq!(row.lv, 8);
        assert_eq!(row.exp, 2732);
        assert_eq!(row.epic, 1);
        assert_eq!(row.ign, 0);
        assert_eq!(row.gold, 0);
        assert!(row.fix.is_empty() && row.sel.is_empty());
        assert_eq!(catalog.gold_table[8], 317);
    }
    #[test]
    fn original_4875_meeting_hand_in_catalog_row_is_not_a_new_grant() {
        let catalog = catalog().unwrap();
        let row = catalog.quests.get(&4875).unwrap().as_ref().unwrap();
        assert_eq!(row.lv, 8);
        assert_eq!(row.exp, 1012);
        assert_eq!(row.epic, 1);
        assert_eq!(row.ign, 0);
        assert_eq!(row.gold, 0);
        assert!(row.fix.is_empty() && row.sel.is_empty());
        assert_eq!(catalog.gold_table[8], 317);
    }
    #[test]
    fn original_3149_fixed_job9_reward_is_existing_source_catalog_only() {
        let data = catalog().unwrap();
        let row = data.quests.get(&3149).unwrap().as_ref().unwrap();
        assert_eq!(row.lv, 11);
        assert_eq!(row.exp, 6680);
        assert_eq!(row.epic, 1);
        assert_eq!(row.ign, 0);
        assert_eq!(row.gold, -1);
        assert_eq!(row.fix.len(), 378);
        assert!(row.sel.is_empty());
        let branch: Vec<_> = row.fix.iter().filter(|r| r[2] == 9 && r[3] == -1).collect();
        assert_eq!(branch.len(), 6);
        assert!(
            branch
                .iter()
                .all(|r| r[1] == 1 && data.item_cats.get(&r[0]) == Some(&1))
        );
    }
}

#[cfg(test)]
mod ordinary_class_side_reward_tests {
    use super::*;
    use crate::store::AccountRecord;

    fn detached(level: u8, job: u8, state: Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "detached-class-side-reward".into(),
            slot: 0,
            name: "fixture".into(),
            level,
            job,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        }
    }

    #[test]
    fn source_class_side_rewards_match_all_actual_level_samples() {
        let data = catalog().unwrap();
        let original = ordinary_class_side_witness(data).unwrap();
        let catalog = NativeQuestCatalog::pinned().unwrap();
        for sample in original.samples {
            let id = u32::try_from(sample["Quest"].as_u64().unwrap()).unwrap();
            let level = u8::try_from(sample["Level"].as_u64().unwrap()).unwrap();
            let job = u8::try_from(sample["Job"].as_u64().unwrap()).unwrap();
            let branch = u8::try_from(sample["Branch"].as_u64().unwrap()).unwrap();
            // Detached numeric career sample, no accepted or ready state.
            let row = detached(level, job, json!({"grow_type":branch}));
            assert!(catalog.acceptance_character_eligible(&row, id).unwrap());
            let reward = resolve(data, &row, id, 0).unwrap().unwrap();
            assert_eq!(u64::from(reward.exp), sample["Exp"].as_u64().unwrap());
            assert_eq!(u64::from(reward.gold), sample["Gold"].as_u64().unwrap());
            assert!(reward.items.is_empty());
        }
    }

    #[test]
    fn ordinary_class_side_rewards_reject_unready_or_wrong_career() {
        for (id, level, job, branch) in ORDINARY_CLASS_SIDE_CASES {
            let active = json!({"grow_type":branch,"accepted_quests":[id],"completed_quests":[],"inventory":[]});
            let mut ready = active.clone();
            ready["npc_quest_ready"][id.to_string()] = json!(true);
            let mut no_active = ready.clone();
            no_active["accepted_quests"] = json!([]);
            let mut done = no_active.clone();
            done["completed_quests"] = json!([id]);
            let mut wrong_branch = ready.clone();
            wrong_branch["grow_type"] = json!(if branch == 1 { 2 } else { 1 });
            let mut cases = vec![
                (level, job, "Town", active),
                (level, job, "Town", no_active),
                (level, job, "Town", done),
                (level, if job == 3 { 4 } else { 3 }, "Town", ready.clone()),
                (level, job, "Dungeon", ready.clone()),
                (100, job, "Town", ready.clone()),
            ];
            if job == 12 {
                cases.push((level, job, "Town", wrong_branch));
            }
            // No detached successful task completion is attempted; real
            // current-role authorization and CAS stay in execute_scoped.
            for (level, job, phase, state) in cases {
                let row = detached(level, job, state);
                let snapshot = NativeAccountSnapshot {
                    revision: 1,
                    account: AccountRecord {
                        id: row.account_id.clone(),
                        created: 0,
                        password_hash: None,
                        other: BTreeMap::new(),
                    },
                    globals: json!({"AccountFixedMaterials":{(row.account_id.clone()):{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
                    characters: vec![row.clone()],
                };
                let mut missing = 0;
                assert!(
                    plan(&snapshot, &row, id, 0, phase, 1798300000, &mut missing)
                        .unwrap()
                        .is_none()
                );
                assert!(snapshot.characters == vec![row] && snapshot.revision == 1);
            }
        }
    }
}

#[cfg(test)]
mod title_awakening;
#[cfg(test)]
mod title_skill_reset;

#[cfg(test)]
mod restricted_ordinary_quest_award_tests {
    use super::*;
    use dof100_domain::{
        content_stage::ContentStage::{Level86, Level90},
        native_level_progression::OriginalLevelXp,
        stage_launch_policy::{LaunchExperienceDeferred as D, StageLaunch},
    };

    #[test]
    fn source_award_and_later_floor_share_one_effective_86_or_90_ceiling() {
        for stage in [Level86, Level90] {
            let cap = experience_for_level(stage.max_level()).unwrap();
            let before = OriginalLevelXp::restore(stage.max_level() - 1, cap - 10).unwrap();
            let award = Award {
                exp: 4,
                gold: 317,
                items: vec![(1, 2), (3, 1)],
            };
            let (after, level) = plan_restricted_award_growth(
                award,
                StageLaunch::Staged {
                    release_highest: Level90,
                },
                Some(stage),
                before,
                |reached| {
                    assert_eq!(reached.total_exp(), cap - 6);
                    // Original BoardAirship successor floor (not a simulated
                    // completed quest or authorized character).
                    Ok(96)
                },
            )
            .unwrap();
            assert_eq!(after.exp, 10);
            assert_eq!(after.gold, 317);
            assert_eq!(after.items, vec![(1, 2), (3, 1)]);
            assert_eq!(level.total_exp(), cap);
            assert_eq!(level.level(), stage.max_level());
        }
    }

    #[test]
    fn at_cap_nonexperience_reward_still_has_its_original_fields() {
        let cap = experience_for_level(86).unwrap();
        let before = OriginalLevelXp::restore(86, cap).unwrap();
        let launch = StageLaunch::Staged {
            release_highest: Level90,
        };
        for exp in [0, 11] {
            let (after, level) = plan_restricted_award_growth(
                Award {
                    exp,
                    gold: 317,
                    items: vec![(1, 1)],
                },
                launch,
                Some(Level86),
                before,
                |reached| {
                    assert_eq!(reached, before);
                    Ok(96)
                },
            )
            .unwrap();
            assert_eq!(after.exp, 0);
            assert_eq!(after.gold, 317);
            assert_eq!(after.items, vec![(1, 1)]);
            assert_eq!(level, before);
        }
        let (empty, level) = plan_restricted_award_growth(
            Award {
                exp: 0,
                gold: 0,
                items: Vec::new(),
            },
            launch,
            Some(Level86),
            before,
            |_| panic!("an empty source reward does not resolve a floor"),
        )
        .unwrap();
        assert!(!has_source_reward(&empty));
        assert_eq!(level, before);
        assert!(matches!(
            plan_restricted_award_growth(
                Award {
                    exp: 1,
                    gold: 0,
                    items: Vec::new(),
                },
                launch,
                None,
                before,
                |_| panic!("unknown qualification must defer before floor"),
            ),
            Err(D::MissingQualification)
        ));
    }
}

#[cfg(test)]
mod late_mainline_static;
