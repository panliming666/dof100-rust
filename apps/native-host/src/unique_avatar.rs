//! c1 C1787 request and deterministic transition components.
//! The host supplies free random choices; no client field is a random seed.
use crate::store::StoreError;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};

mod plan;
pub use plan::{UpgradePlan, plan};
mod service;
use crate::source_state_json as source_json;
pub use service::{Context, Outcome, execute, execute_with_random, publish};

const SOURCE: &str = "c1a8d2be81b08db83ca07f8595bc9188253f1f09";
const HASH: &str = "866408d60f9e96d4c030cce94234f71955f6ffdc4857fb47378d3c8bc60574fa";

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct Product {
    pub season: u8,
    pub job: u8,
    pub part: u8,
    pub clone: bool,
    pub item: i64,
    pub entry: ProductEntry,
    pub selectable: BTreeSet<i32>,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct ProductEntry {
    pub grade: u8,
    pub jobs: u16,
    pub part: u8,
    #[serde(rename = "Clone")]
    pub clone_item: i64,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RareInput {
    pub item: i64,
    pub grade: u8,
    pub part: u8,
    pub jobs: u16,
    pub clone_item: i64,
    pub season_one: bool,
    pub season_two: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Resource {
    schema: u8,
    source_commit: String,
    products: Vec<Product>,
    rare_inputs: Vec<RareInput>,
    advanced_ranges: Vec<[i32; 6]>,
    advanced_rejected: BTreeSet<i64>,
    season_two: BTreeSet<i64>,
    belts: Vec<Value>,
    emblems: Vec<u32>,
    reward_bands: RewardBands,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RewardBands {
    mode0: Vec<[i32; 3]>,
    mode1: Vec<[i32; 3]>,
}
pub struct Catalog {
    raw: Value,
    products: BTreeMap<(u8, u8, u8, bool), Product>,
    rare: BTreeMap<i64, RareInput>,
    advanced: Vec<[i32; 6]>,
    advanced_rejected: BTreeSet<i64>,
    season_two: BTreeSet<i64>,
    emblems: Vec<u32>,
    bands: RewardBands,
}
impl Catalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
        DATA.get_or_init(|| {
            let bytes = include_bytes!("../resources/native-entry/unique-avatar-catalog.json");
            if format!("{:x}", Sha256::digest(bytes)) != HASH {
                return Err(StoreError::InvalidRecord);
            }
            let resource: Resource =
                serde_json::from_slice(bytes).map_err(|_| StoreError::InvalidRecord)?;
            if resource.schema != 1
                || resource.source_commit != SOURCE
                || resource.products.len() != 512
                || resource.rare_inputs.len() != 3270
                || resource.advanced_ranges.len() != 17523
                || resource.season_two.len() != 256
                || resource.belts.len() != 42
                || resource.emblems.len() != 40
                || resource
                    .advanced_ranges
                    .windows(2)
                    .any(|pair| pair[0][1] >= pair[1][0])
                || resource.advanced_ranges.iter().any(|range| {
                    range[0] <= 0
                        || range[1] < range[0]
                        || range[2] <= 0
                        || range[2] > 65535
                        || !(0..8).contains(&range[3])
                        || range[4] != 2
                })
            {
                return Err(StoreError::InvalidRecord);
            }
            let mut products = BTreeMap::new();
            for product in resource.products {
                if !(1..=2).contains(&product.season)
                    || product.job >= 16
                    || product.part >= 8
                    || product.item <= 0
                    || product.entry.grade != 4
                    || product.entry.part != product.part
                    || product.entry.jobs & (1 << product.job) == 0
                    || product.selectable.is_empty()
                    || product
                        .selectable
                        .iter()
                        .any(|option| !(0..255).contains(option))
                    || products
                        .insert(
                            (product.season, product.job, product.part, product.clone),
                            product,
                        )
                        .is_some()
                {
                    return Err(StoreError::InvalidRecord);
                }
            }
            let mut rare = BTreeMap::new();
            for entry in resource.rare_inputs {
                if entry.item <= 0
                    || entry.grade != 3
                    || entry.part >= 8
                    || entry.jobs == 0
                    || !entry.season_one
                    || entry.season_two != resource.season_two.contains(&entry.item)
                    || rare.insert(entry.item, entry).is_some()
                {
                    return Err(StoreError::InvalidRecord);
                }
            }
            for bands in [&resource.reward_bands.mode0, &resource.reward_bands.mode1] {
                if bands.first().map(|band| band[0]) != Some(0)
                    || bands.last().map(|band| band[1]) != Some(10000)
                    || bands.windows(2).any(|pair| pair[0][1] != pair[1][0])
                    || bands.iter().any(|band| band[0] >= band[1] || band[2] <= 0)
                {
                    return Err(StoreError::InvalidRecord);
                }
            }
            Ok(Self {
                raw: serde_json::from_slice(bytes).map_err(|_| StoreError::InvalidRecord)?,
                products,
                rare,
                advanced: resource.advanced_ranges,
                advanced_rejected: resource.advanced_rejected,
                season_two: resource.season_two,
                emblems: resource.emblems,
                bands: resource.reward_bands,
            })
        })
        .as_ref()
        .map_err(|error| *error)
    }
    pub fn metadata(&self) -> &Value {
        &self.raw
    }
    pub fn product(&self, season: i32, job: u8, part: u8, clone: bool) -> Option<&Product> {
        let season = u8::try_from(season).ok()?;
        self.products.get(&(season, job, part, clone))
    }
    /// This is the original season predicate alone, not inventory eligibility.
    pub fn season_allows(&self, season: i32, item: i64) -> bool {
        season == 1 || season == 2 && self.season_two.contains(&item)
    }
    pub fn rare_input(&self, season: i32, job: u8, item: i64) -> Option<&RareInput> {
        let entry = self.rare.get(&item)?;
        (job < 16 && entry.jobs & (1 << job) != 0 && self.season_allows(season, item))
            .then_some(entry)
    }
    /// The original advanced materials may have a different part from the
    /// target and from each other. Their existing ability is not revalidated.
    pub fn advanced_part(&self, job: u8, item: i64) -> Option<u8> {
        if job >= 16
            || item <= 0
            || item > i64::from(i32::MAX)
            || self.advanced_rejected.contains(&item)
        {
            return None;
        }
        let index = self
            .advanced
            .partition_point(|range| i64::from(range[0]) <= item)
            .checked_sub(1)?;
        let range = self.advanced[index];
        (item <= i64::from(range[1]) && range[2] & (1 << job) != 0).then_some(range[3] as u8)
    }
    pub fn crystal_position(&self, stage: i32, slot: i32) -> bool {
        let extra = stage.clamp(0, 3) * 8;
        (3..=8).contains(&slot)
            || (65..=96 + extra).contains(&slot)
            || (121..=152 + extra).contains(&slot)
    }
    /// Called only for a failed mode0/1 attempt. The original mode0 never
    /// draws an emblem index; a supplied unused index does not affect it.
    pub fn failure_reward(
        &self,
        mode: Mode,
        amount_roll: i32,
        emblem_index: usize,
    ) -> Option<(u32, i64)> {
        if !(0..10000).contains(&amount_roll) {
            return None;
        }
        let (bands, item) = match mode {
            Mode::Crystal => (&self.bands.mode0, 490706389),
            Mode::AdvancedAvatars => (&self.bands.mode1, *self.emblems.get(emblem_index)?),
            Mode::Guaranteed => return None,
        };
        let band = bands
            .iter()
            .find(|band| band[0] <= amount_roll && amount_roll < band[1])?;
        Some((item, i64::from(band[2])))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Crystal,
    AdvancedAvatars,
    Guaranteed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    pub mode: Mode,
    pub material: i32,
    pub first: i32,
    pub second: i32,
    pub target: i32,
    pub product: i32,
    pub ability: i32,
    pub season: i32,
}
impl Request {
    /// Original UpgradeAvatar reads eight signed ints after thirteen opaque
    /// bytes. Every slot is range checked before mode2 replaces target=first.
    pub fn parse(body: &[u8]) -> Option<Self> {
        if body.len() != 45 {
            return None;
        }
        let values: [i32; 8] = std::array::from_fn(|index| {
            i32::from_le_bytes(
                body[13 + index * 4..17 + index * 4]
                    .try_into()
                    .expect("fixed C1787 request length"),
            )
        });
        let mode = match values[0] {
            0 => Mode::Crystal,
            1 => Mode::AdvancedAvatars,
            2 => Mode::Guaranteed,
            _ => return None,
        };
        let mut value = Self {
            mode,
            material: values[1],
            first: values[2],
            second: values[3],
            target: values[4],
            product: values[5],
            ability: values[6],
            season: values[7],
        };
        if !(0..255).contains(&value.ability)
            || !(1..=2).contains(&value.season)
            || value.product <= 0
            || [value.material, value.first, value.second, value.target]
                .iter()
                .any(|slot| !(-1..=479).contains(slot))
            || mode == Mode::AdvancedAvatars && value.material != -1
            || mode != Mode::Crystal && value.first == value.second
        {
            return None;
        }
        if mode == Mode::Guaranteed {
            value.target = value.first;
        }
        Some(value)
    }
    pub fn crystals(self) -> i64 {
        match self.mode {
            Mode::Crystal => 1,
            Mode::AdvancedAvatars => 0,
            Mode::Guaranteed => 12,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transition {
    pub upgraded: bool,
    pub gauge: i32,
}
/// This is only the original account transition. Production calls it after
/// source avatar/material checks, retaining their failure/save ordering.
pub fn transition(mode: Mode, gauge: i32, roll: i32) -> Option<Transition> {
    if !(0..=4).contains(&gauge) || !(0..10000).contains(&roll) {
        return None;
    }
    let upgraded = mode == Mode::Guaranteed || roll < if gauge == 4 { 1000 } else { 500 };
    let gauge = if mode == Mode::Guaranteed {
        gauge
    } else if upgraded || gauge == 4 {
        0
    } else {
        gauge + 1
    };
    Some(Transition { upgraded, gauge })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_string_encoder_keeps_numeric_exponents_and_json_values() {
        let value = serde_json::json!({"number":1e30,"text":"+\"<>&'`中文😀\u{001b}"});
        let encoded = super::source_json::state(&value).unwrap();
        assert!(encoded.contains(&format!("\"number\":{}", value["number"])));
        assert!(encoded.contains("\\u002B\\u0022\\u003C\\u003E\\u0026\\u0027\\u0060"));
        assert!(encoded.contains("\\u4E2D\\u6587\\uD83D\\uDE00\\u001B"));
        assert_eq!(serde_json::from_str::<Value>(&encoded).unwrap(), value);
    }
    fn body(values: [i32; 8]) -> Vec<u8> {
        let mut body = vec![0xff; 13];
        for value in values {
            body.extend(value.to_le_bytes());
        }
        body
    }
    #[test]
    fn request_retains_opaque_prefix_and_mode_specific_ignored_fields() {
        let original = body([0, -1, -1, -1, -1, 401550235, 254, 1]);
        let request = Request::parse(&original).unwrap();
        assert_eq!(request.crystals(), 1);
        let guaranteed = Request::parse(&body([2, 65, 1, 2, 479, 401550235, 0, 2])).unwrap();
        assert_eq!(guaranteed.target, 1);
        assert_eq!(guaranteed.crystals(), 12);
        assert!(Request::parse(&body([2, 65, 1, 2, 480, 401550235, 0, 2])).is_none());
        assert!(Request::parse(&body([1, 65, 1, 2, 3, 401550235, 0, 1])).is_none());
        assert!(Request::parse(&body([1, -1, 1, 1, 3, 401550235, 0, 1])).is_none());
        assert_eq!(
            Request::parse(&body([1, -1, 1, 2, 3, 401550235, 0, 1]))
                .unwrap()
                .crystals(),
            0
        );
        assert!(Request::parse(&original[..44]).is_none());
    }
    #[test]
    fn all_gauges_and_rolls_keep_guaranteed_mode_energy_and_exact_thresholds() {
        for mode in [Mode::Crystal, Mode::AdvancedAvatars, Mode::Guaranteed] {
            for gauge in 0..=4 {
                for roll in 0..10000 {
                    let result = transition(mode, gauge, roll).unwrap();
                    assert_eq!(
                        result.upgraded,
                        mode == Mode::Guaranteed || roll < if gauge == 4 { 1000 } else { 500 }
                    );
                    assert_eq!(
                        result.gauge,
                        if mode == Mode::Guaranteed {
                            gauge
                        } else if result.upgraded || gauge == 4 {
                            0
                        } else {
                            gauge + 1
                        }
                    );
                }
            }
            for (gauge, roll) in [(-1, 0), (5, 0), (0, -1), (0, 10000)] {
                assert!(transition(mode, gauge, roll).is_none());
            }
        }
    }

    #[test]
    fn source_artifact_products_have_existing_native_wear_and_option_models() {
        let native = crate::skill_switch_projection::SkillSwitchCatalog::pinned().unwrap();
        let catalog = Catalog::pinned().unwrap();
        for product in catalog.products.values() {
            let row = crate::store::CharacterRecord {
                id: 1,
                account_id: "unique_model".into(),
                slot: 0,
                name: "Unique".into(),
                level: 1,
                job: product.job,
                state_json: "{}".into(),
                favorite_slot: 0,
                other: BTreeMap::new(),
            };
            assert_eq!(
                native.avatar_slot(product.item),
                Some(product.part),
                "artifact target model {}",
                product.item
            );
            for ability in &product.selectable {
                assert!(
                    native.avatar_allowed(&row, product.item, product.part, *ability),
                    "artifact wear model item={} job={} option={ability}",
                    product.item,
                    product.job
                );
            }
        }
    }
}
