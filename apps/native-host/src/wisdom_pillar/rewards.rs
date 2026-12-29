//! Admission-time reward calculation from the original immutable pools/rules.
//! The caller owns entropy and freezes the returned plan before any rendering.
use super::{RewardPlan, invalid, metadata};
use crate::{
    ordinary3_combat::{DrawKind, LootRandom},
    store::StoreError,
};
use serde::Deserialize;

#[derive(Clone, Copy)]
pub struct RewardSettings {
    pub jewel_bonus: bool,
    pub epic_factor: i32,
    pub epic_percent: i32,
    pub mythic_percent: i32,
}
impl Default for RewardSettings {
    fn default() -> Self {
        Self {
            jewel_bonus: false,
            epic_factor: 1,
            epic_percent: 100,
            mythic_percent: 100,
        }
    }
}
#[derive(Deserialize)]
struct PoolItem {
    #[serde(rename = "Id")]
    id: i64,
    #[serde(rename = "Weight")]
    weight: i64,
}
fn next(random: &mut impl LootRandom, bound: i64) -> Result<i64, StoreError> {
    if bound <= 0 {
        return Err(invalid());
    }
    let value = random.draw(DrawKind::NextInt64, 0, bound)?;
    if !(0..bound).contains(&value) {
        return Err(invalid());
    }
    Ok(value)
}
fn field(value: &serde_json::Value, key: &str) -> Result<i64, StoreError> {
    value[key].as_i64().ok_or_else(invalid)
}
fn pick(
    random: &mut impl LootRandom,
    pool: &[PoolItem],
    rewards: &mut Vec<(i64, i64)>,
) -> Result<(), StoreError> {
    let total = pool.iter().try_fold(0i64, |sum, row| {
        sum.checked_add(row.weight).ok_or_else(invalid)
    })?;
    let mut ticket = next(random, total)?;
    for row in pool {
        if ticket < row.weight {
            rewards.push((row.id, 1));
            return Ok(());
        }
        ticket -= row.weight;
    }
    Err(invalid())
}
/// Original positive conditional binomial. No clamp or substitute draw is used.
// The original comparison predicates accept NaN; Range::contains does not.
#[allow(clippy::manual_range_contains)]
pub fn epic_count(attempts: i32, hit_probability: f64, roll: f64) -> Result<i32, StoreError> {
    if !(1..=64).contains(&attempts)
        || hit_probability <= 0.0
        || hit_probability > 1.0
        || roll < 0.0
        || roll >= 1.0
    {
        return Err(invalid());
    }
    if hit_probability == 1.0 {
        return Ok(attempts);
    }
    let miss = (1.0 - hit_probability).powf(1.0 / f64::from(attempts));
    let mut probability = 1.0 - hit_probability;
    let mut target = roll * hit_probability;
    for count in 1..attempts {
        probability *= f64::from(attempts - count + 1) / f64::from(count) * (1.0 - miss) / miss;
        if target < probability {
            return Ok(count);
        }
        target -= probability;
    }
    Ok(attempts)
}
pub fn prepare(
    difficulty: u8,
    settings: RewardSettings,
    random: &mut impl LootRandom,
) -> Result<RewardPlan, StoreError> {
    let data = metadata()?;
    let cfg = &data["Rules"];
    let scale = field(cfg, "scale")?;
    let rates = &cfg["rates"];
    let mut epic = field(rates, "epicWeight")?;
    let mut mythic = field(rates, "mythicWeight")?;
    let mut gold = field(rates, "goldPillarWeight")?;
    let mut companion = rates
        .get("rainbowEpicWeight")
        .map_or(Ok(epic), |v| v.as_i64().ok_or_else(invalid))?;
    if (settings.jewel_bonus || settings.epic_factor == 2)
        && scale > 0
        && epic > 0
        && epic <= scale
        && mythic >= 0
        && mythic < scale
        && companion >= 0
        && companion <= scale
    {
        let maximum = scale - mythic + mythic * companion / scale;
        epic = maximum.min(
            epic * if settings.epic_factor == 2 { 2 } else { 1 }
                + if settings.jewel_bonus {
                    50000 * scale / 1_000_000
                } else {
                    0
                },
        );
    }
    let quantity_weight = epic;
    let adjusted = settings.epic_percent != 100 || settings.mythic_percent != 100;
    if adjusted {
        epic = scale.min(epic * i64::from(settings.epic_percent) / 100);
        mythic = scale.min(mythic * i64::from(settings.mythic_percent) / 100);
        companion = epic;
        gold = (scale.min(gold * i64::from(settings.epic_percent) / 100))
            .min((scale - mythic) * epic / scale);
    }
    let normal_epic = epic * scale - gold * scale - mythic * companion;
    let normal_scale = (scale - mythic - gold) * scale;
    if scale <= 0
        || epic < 0
        || (!adjusted && epic == 0)
        || epic > scale
        || mythic < 0
        || gold < 0
        || companion < 0
        || companion > scale
        || normal_scale < 0
        || (!adjusted && normal_scale == 0)
        || normal_epic < 0
        || normal_epic > normal_scale
    {
        return Err(invalid());
    }
    let roll = next(random, scale)?;
    let rainbow = roll < mythic;
    let pillar_type = if rainbow {
        6
    } else if roll < mythic + gold {
        3
    } else {
        0
    };
    let epic_hit = if rainbow {
        next(random, scale)? < companion
    } else {
        pillar_type == 3 || next(random, normal_scale)? < normal_epic
    };
    let pool = |key: &str| {
        serde_json::from_value::<Vec<PoolItem>>(data["Pools"][key].clone()).map_err(|_| invalid())
    };
    let mut rewards = Vec::new();
    if rainbow {
        pick(random, &pool("3")?, &mut rewards)?;
    }
    if epic_hit {
        let trials = cfg["epic"]["trials"].as_array().ok_or_else(invalid)?;
        let total = trials.iter().try_fold(0i64, |sum, row| {
            sum.checked_add(field(row, "weight")?).ok_or_else(invalid)
        })?;
        let mut ticket = next(random, total)?;
        let mut attempts = 0;
        for trial in trials {
            let weight = field(trial, "weight")?;
            if ticket < weight {
                attempts = i32::try_from(field(trial, "attempts")?).map_err(|_| invalid())?;
                break;
            }
            ticket -= weight;
        }
        let quantity = epic_count(
            attempts,
            quantity_weight as f64 / scale as f64,
            next(random, 1i64 << 53)? as f64 / (1i64 << 53) as f64,
        )?;
        let mut epics = pool("2")?;
        epics.extend(pool("1")?);
        for _ in 0..quantity {
            pick(random, &epics, &mut rewards)?;
        }
    }
    for material in cfg["materials"].as_array().ok_or_else(invalid)? {
        if material
            .get("condition")
            .is_some_and(|condition| condition.as_str() != Some("always"))
            && !rainbow
        {
            continue;
        }
        if next(random, scale)? >= field(material, "weight")? {
            continue;
        }
        let range = &material["quantities"][usize::from(difficulty != 0)];
        let min = field(range, "minimum")?;
        let max = field(range, "maximum")?;
        rewards.push((
            field(material, "itemId")?,
            min + next(random, max - min + 1)?,
        ));
    }
    Ok(RewardPlan {
        native_type: if rainbow {
            6
        } else if epic_hit {
            3
        } else {
            0
        },
        pillar_type,
        rewards,
    })
}
