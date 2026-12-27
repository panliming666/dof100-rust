//! Ordinary dungeon 3 input-backed loot. C39/C43 orchestration is added separately.
use crate::store::StoreError;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::OnceLock;
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct LootItem {
    pub item: i64,
    pub count: i64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawKind {
    NextMax,
    NextRange,
    NextInt64,
}
impl DrawKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::NextMax => "NextMax",
            Self::NextRange => "NextRange",
            Self::NextInt64 => "NextInt64",
        }
    }
}
/// The host owns this source; incoming client bytes never provide draws.
pub trait LootRandom {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError>;
}
pub struct TrustedLootRandom;
impl LootRandom for TrustedLootRandom {
    fn draw(&mut self, _kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        let span = u64::try_from(
            max.checked_sub(min)
                .filter(|v| *v > 0)
                .ok_or_else(invalid)?,
        )
        .map_err(|_| invalid())?;
        let limit = u64::MAX - u64::MAX % span;
        loop {
            let mut bytes = [0; 8];
            getrandom::fill(&mut bytes).map_err(|_| invalid())?;
            let value = u64::from_le_bytes(bytes);
            if value < limit {
                return min
                    .checked_add(i64::try_from(value % span).map_err(|_| invalid())?)
                    .ok_or_else(invalid);
            }
        }
    }
}
fn draw(
    random: &mut impl LootRandom,
    kind: DrawKind,
    min: i64,
    max: i64,
) -> Result<i64, StoreError> {
    let value = random.draw(kind, min, max)?;
    if value < min || value >= max {
        return Err(invalid());
    }
    Ok(value)
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Rules {
    rates: Vec<i32>,
    rarity: Vec<i32>,
    r#type: Vec<f64>,
    difficulty: Vec<f64>,
    party: Vec<f64>,
    gold: [i32; 3],
    range: [i32; 3],
    gear: Vec<[i32; 5]>,
    stacks: Vec<[i32; 3]>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct WorldMaterial {
    item: i64,
    min: i32,
    max: i32,
    rate: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct StackWeight {
    item: i32,
    weight: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct IndependentItem {
    id: i64,
    r0: i32,
    r1: i32,
    r2: i32,
    r3: i32,
    r4: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Independent {
    monster: u32,
    rows: Vec<IndependentItem>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BookRule {
    rate: i32,
    pool: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BookSource {
    monster: u32,
    rows: Vec<BookRule>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BookChoice {
    item: i64,
    weight: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BookPool {
    id: i32,
    total: i32,
    choices: Vec<BookChoice>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Books {
    sources: Vec<BookSource>,
    pools: Vec<BookPool>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    schema: u8,
    source_commit: String,
    dungeon: u32,
    level: i32,
    story_drop_without_accepted: bool,
    rules: Rules,
    stack_weights: Vec<StackWeight>,
    world_materials: Vec<WorldMaterial>,
    independent: Vec<Independent>,
    books: Books,
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let data: Catalog = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/ordinary3-combat-catalog.json"
        ))
        .map_err(|_| invalid())?;
        if data.schema != 1
            || data.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || data.dungeon != 3
            || data.level != 5
            || !data.story_drop_without_accepted
            || data.rules.rates.len() != 7
            || data.rules.rarity.len() != 8
            || data.rules.r#type.len() != 20
            || data.rules.difficulty.len() != 25
            || data.rules.party.len() != 20
            || data.rules.gear.len() != 192
            || data.rules.stacks.len() != 2
            || data.world_materials.len() != 6
        {
            return Err(invalid());
        }
        Ok(data)
    })
    .as_ref()
    .map_err(|e| *e)
}
pub fn combat_metadata() -> Result<Value, StoreError> {
    serde_json::from_slice(include_bytes!(
        "../resources/native-entry/ordinary3-combat-catalog.json"
    ))
    .map_err(|_| invalid())
}
#[derive(Clone, Copy)]
pub struct LootContext {
    pub level: i32,
    pub kind: i32,
    pub difficulty: i32,
    pub members: i32,
    pub monster: u32,
    pub allow_items: bool,
    pub equipment_percent: i32,
    pub world_percent: i32,
}
fn category(
    data: &Catalog,
    context: &LootContext,
    category: usize,
    random: &mut impl LootRandom,
) -> Result<bool, StoreError> {
    let mut probability = f64::from(data.rules.rates[category + 2])
        * data.rules.r#type[category * 4 + context.kind.clamp(0, 3) as usize]
        * data.rules.difficulty[category * 5 + context.difficulty.clamp(0, 4) as usize]
        * data.rules.party[category * 4 + (context.members.clamp(1, 4) - 1) as usize];
    if category == 2 && context.equipment_percent != 100 {
        probability = (probability * f64::from(context.equipment_percent) / 100.0).min(10000.0);
    }
    Ok((draw(random, DrawKind::NextMax, 0, 10000)? as f64) < probability.floor())
}
fn rarity(data: &Catalog, random: &mut impl LootRandom) -> Result<i32, StoreError> {
    let value = draw(random, DrawKind::NextRange, 1, 1000001)?;
    Ok(data
        .rules
        .rarity
        .iter()
        .position(|limit| value <= i64::from(*limit))
        .map_or(-1, |i| i as i32))
}
fn stack(
    data: &Catalog,
    rows: &[&[i32; 3]],
    random: &mut impl LootRandom,
) -> Result<i64, StoreError> {
    let weight = |item: i32| {
        data.stack_weights
            .iter()
            .find(|row| row.item == item)
            .map_or(0, |row| row.weight)
    };
    if rows.first().is_some_and(|r| r[2] == 0) {
        let total = rows.iter().try_fold(0i32, |total, row| {
            total.checked_add(weight(row[0])).ok_or_else(invalid)
        })?;
        if total > 0 && rows.iter().all(|r| weight(r[0]) > 0) {
            let mut value = draw(random, DrawKind::NextMax, 0, i64::from(total))?;
            for row in rows {
                value -= i64::from(weight(row[0]));
                if value < 0 {
                    return Ok(i64::from(row[0]));
                }
            }
            return Err(invalid());
        }
    }
    let index = usize::try_from(draw(random, DrawKind::NextMax, 0, rows.len() as i64)?)
        .map_err(|_| invalid())?;
    Ok(i64::from(rows[index][0]))
}
/// Exact source category order, weighted draws, world rows, independent cards,
/// and book provider. The pinned six-room placements all have monster level 5.
pub fn roll_loot(
    context: &LootContext,
    random: &mut impl LootRandom,
) -> Result<Vec<LootItem>, StoreError> {
    if context.level != 5 || context.equipment_percent < 0 || context.world_percent < 0 {
        return Err(invalid());
    }
    let data = catalog()?;
    let rules = &data.rules;
    let mut loot = Vec::new();
    let min = 1.max(context.level - rules.range[1]);
    let end = context.level + rules.range[2];
    if category(data, context, 0, random)? {
        let gold = rules.gold;
        let delta = draw(
            random,
            DrawKind::NextRange,
            i64::from(-gold[2]),
            i64::from(gold[2]) + 1,
        )?;
        let count = (i64::from(gold[1]) * (100 + delta) / 100).max(1);
        loot.push(LootItem { item: 0, count });
    }
    if !context.allow_items {
        return Ok(loot);
    }
    if category(data, context, 1, random)? {
        let rarity = rarity(data, random)?;
        let pool = rules
            .stacks
            .iter()
            .filter(|r| r[1] >= min && r[1] < end)
            .collect::<Vec<_>>();
        let mut matches = pool
            .iter()
            .copied()
            .filter(|r| r[2] == rarity)
            .collect::<Vec<_>>();
        if matches.is_empty() {
            matches = pool.iter().copied().filter(|r| r[2] == 0).collect();
        }
        if !matches.is_empty() {
            loot.push(LootItem {
                item: stack(data, &matches, random)?,
                count: 1,
            });
        }
    }
    if category(data, context, 2, random)? {
        let rarity = rarity(data, random)?;
        let pool = rules
            .gear
            .iter()
            .filter(|r| r[3] == rarity && r[1] >= min && r[1] < end)
            .collect::<Vec<_>>();
        let total = pool.iter().try_fold(0i64, |total, row| {
            total.checked_add(i64::from(row[4])).ok_or_else(invalid)
        })?;
        if total > 0 {
            let mut value = draw(random, DrawKind::NextInt64, 0, total)?;
            for row in pool {
                value -= i64::from(row[4]);
                if value < 0 {
                    loot.push(LootItem {
                        item: i64::from(row[0]),
                        count: 1,
                    });
                    break;
                }
            }
        }
    }
    for world in &data.world_materials {
        if context.level >= world.min && context.level <= world.max {
            let rate = (i64::from(world.rate) * i64::from(context.world_percent) / 100).min(10000);
            if draw(random, DrawKind::NextMax, 0, 10000)? < rate {
                loot.push(LootItem {
                    item: world.item,
                    count: 1,
                });
            }
        }
    }
    if let Some(source) = data
        .independent
        .iter()
        .find(|source| source.monster == context.monster)
    {
        for row in &source.rows {
            let rate = match context.difficulty {
                0 => row.r0,
                1 => row.r1,
                2 => row.r2,
                3 => row.r3,
                4 => row.r4,
                _ => 0,
            };
            if rate > 0 && draw(random, DrawKind::NextMax, 0, 1000000)? < i64::from(rate) {
                loot.push(LootItem {
                    item: row.id,
                    count: 1,
                });
            }
        }
    }
    if let Some(source) = data
        .books
        .sources
        .iter()
        .find(|source| source.monster == context.monster)
    {
        for row in &source.rows {
            if draw(random, DrawKind::NextMax, 0, 1000000)? >= i64::from(row.rate) {
                continue;
            }
            let pool = data
                .books
                .pools
                .iter()
                .find(|pool| pool.id == row.pool)
                .ok_or_else(invalid)?;
            let mut value = draw(random, DrawKind::NextMax, 0, i64::from(pool.total))?;
            for choice in &pool.choices {
                value -= i64::from(choice.weight);
                if value < 0 {
                    loot.push(LootItem {
                        item: choice.item,
                        count: 1,
                    });
                    break;
                }
            }
        }
    }
    Ok(loot)
}
