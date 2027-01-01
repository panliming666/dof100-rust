//! Pinned original numeric catalogs, separate from player state and packets.
use crate::{arad_state::AradUnit, store::StoreError};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::OnceLock;

const PINNED: &[u8] = include_bytes!("../resources/native-entry/arad-catalog.json");
static CATALOG: OnceLock<Result<AradCatalog, StoreError>> = OnceLock::new();

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AradCatalog {
    schema: u32,
    source: String,
    branch: String,
    commit: String,
    pub arad_roster: AradRosterCatalog,
    pub campaign: AradCampaignCatalog,
    pub skins: Vec<NativeSkinList>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AradRosterCatalog {
    pub level_power: i32,
    pub avatar_power: i32,
    pub jade_power: i32,
    pub mercenary_power: Vec<i32>,
    pub draw_costs: Vec<i32>,
    pub thresholds: Vec<Vec<i32>>,
    pub rewards: Vec<Vec<i32>>,
    pub normal: Vec<AradActorTemplate>,
    pub special: Vec<AradActorTemplate>,
    pub stage_experience: BTreeMap<i32, i32>,
    pub gear_power: Vec<i32>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AradActorTemplate {
    pub id: i32,
    pub job: i32,
    pub grow: i32,
    pub role: i32,
    pub attributes: Vec<i32>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AradCampaignCatalog {
    pub areas: Vec<AradArea>,
    pub raids: Vec<AradRaid>,
    pub enemies: BTreeMap<i32, Value>,
    pub cooldown: Vec<i32>,
    pub limited_items: Vec<i32>,
    #[serde(default)]
    pub formations: BTreeMap<i32, Vec<Vec<i32>>>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AradArea {
    pub region: i32,
    pub previous_region: i32,
    pub mode: i32,
    pub start: i32,
    pub powers: Vec<i32>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AradRaid {
    pub area: i32,
    pub id: i32,
    pub power: i32,
    pub excess_power: i32,
    pub monster: i32,
    pub scene: i32,
    pub position: usize,
    pub duration: i32,
    pub party_size: usize,
    pub attributes: usize,
    pub reward_group: i32,
    pub reward: i32,
    pub ruby: i32,
    #[serde(rename = "Box")]
    pub reward_box: i32,
    pub quantity: i32,
    pub rubies: i32,
    pub thresholds: Vec<i32>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct NativeSkinList {
    #[serde(rename = "Type")]
    pub kind: u8,
    pub job: u8,
    pub trained: bool,
    pub ids: Vec<i32>,
}
impl AradCatalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        CATALOG
            .get_or_init(|| Self::from_source_json(PINNED))
            .as_ref()
            .map_err(|e| *e)
    }
    pub fn from_source_json(bytes: &[u8]) -> Result<Self, StoreError> {
        if bytes.len() > 8_388_608 {
            return Err(StoreError::InvalidRecord);
        }
        let value: Self = serde_json::from_slice(bytes).map_err(|_| StoreError::InvalidRecord)?;
        if value.schema != 1
            || value.source != "panliming666/dof100"
            || value.branch != "dev"
            || value.commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || value.arad_roster.gear_power.len() % 3 != 0
            || value.arad_roster.thresholds.len() != 5
            || value.arad_roster.mercenary_power.len() != 4
        {
            return Err(StoreError::InvalidRecord);
        }
        let mut last = None;
        for row in value.arad_roster.gear_power.chunks_exact(3) {
            if row[0] > row[1] || last.is_some_and(|previous| previous >= row[0]) {
                return Err(StoreError::InvalidRecord);
            }
            last = Some(row[1]);
        }
        if value
            .arad_roster
            .thresholds
            .iter()
            .any(|v| v.windows(2).any(|p| p[0] >= p[1]))
        {
            return Err(StoreError::InvalidRecord);
        }
        Ok(value)
    }
    pub fn item_power(&self, item: u32) -> i32 {
        let Ok(item) = i32::try_from(item) else {
            return 0;
        };
        let rows = &self.arad_roster.gear_power;
        let (mut left, mut right) = (0, rows.len() / 3);
        while left < right {
            let middle = left + (right - left) / 2;
            let row = &rows[middle * 3..middle * 3 + 3];
            if item < row[0] {
                right = middle;
            } else if item > row[1] {
                left = middle + 1;
            } else {
                return row[2];
            }
        }
        0
    }
    pub fn unit_level(&self, unit: &AradUnit) -> i32 {
        let Some(index) = unit
            .grade
            .checked_sub(1)
            .and_then(|n| usize::try_from(n).ok())
        else {
            return 1;
        };
        self.arad_roster.thresholds.get(index).map_or(1, |v| {
            v.partition_point(|&xp| xp <= unit.exp.max(0)) as i32 + 1
        })
    }
    pub fn unit_power(&self, unit: &AradUnit) -> i32 {
        let base = if unit.grade == 5 {
            unit.base_power
        } else if (1..=4).contains(&unit.grade) {
            self.arad_roster.mercenary_power[(unit.grade - 1) as usize]
        } else {
            0
        };
        base.max(0) + self.arad_roster.level_power * (self.unit_level(unit) - 1)
    }
    pub fn template(&self, unit: &AradUnit) -> Option<&AradActorTemplate> {
        let rows = if matches!(unit.grade, 4 | 5) {
            &self.arad_roster.special
        } else {
            &self.arad_roster.normal
        };
        rows.iter()
            .find(|a| a.job == unit.job && a.grow == unit.grow)
    }
}

#[cfg(test)]
mod capsule_boundary_observation_tests {
    use super::*;
    use dof100_domain::native_arad_capsule_boundary::{
        SOURCE_UNIT_EXP_CAPS, observe_capsule_boundary,
    };
    use std::collections::BTreeSet;

    #[test]
    fn original_arad_capsule_boundary_matrix() {
        let catalog = AradCatalog::pinned().unwrap();
        let thresholds = &catalog.arad_roster.thresholds;
        assert_eq!(thresholds.len(), 5);
        let mut digest = 14_695_981_039_346_656_037u64;
        let mut cases = 0;
        for grade in 0i32..=6 {
            let table = if (1..=5).contains(&grade) {
                &thresholds[(grade - 1) as usize][..]
            } else {
                &[][..]
            };
            let mut samples = BTreeSet::from([i32::MIN, -1, 0, 1, i32::MAX]);
            if let Some(&cap) = table.last() {
                assert_eq!(table.len(), 49);
                assert_eq!(cap, SOURCE_UNIT_EXP_CAPS[(grade - 1) as usize]);
                for threshold in table {
                    samples.extend([threshold - 1, *threshold, threshold + 1]);
                }
                samples.extend([cap - 50_001, cap - 50_000, cap - 49_999]);
            }
            for exp in samples {
                let level = table.partition_point(|&threshold| threshold <= exp.max(0)) as i32 + 1;
                // Use the existing renderer's numeric descriptor, not a
                // live roster/member, and require the independently pinned
                // C# level matrix to agree with the actual lookup.
                for base_power in [-1, 321] {
                    let observed = AradUnit {
                        grade,
                        exp,
                        base_power,
                        ..AradUnit::default()
                    };
                    assert_eq!(catalog.unit_level(&observed), level);
                    let source_base = match grade {
                        1 => 5363,
                        2 => 5750,
                        3 => 6157,
                        4 => 6550,
                        5 => base_power.max(0),
                        _ => 0,
                    };
                    assert_eq!(catalog.unit_power(&observed), source_base + 5 * (level - 1));
                }
                let boundary = observe_capsule_boundary(grade, exp);
                let (distance, steps) = boundary.map_or((-1, -1), |v| {
                    (
                        v.remaining_exp as i32,
                        v.nonredundant_step_upper_bound as i32,
                    )
                });
                for value in [grade, exp, level, distance, steps] {
                    for byte in value.to_le_bytes() {
                        digest = (digest ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
                    }
                }
                cases += 1;
            }
        }
        assert_eq!(cases, 785);
        assert_eq!(format!("{digest:016x}"), "68a07375ea4c3c4f");
    }
}

#[cfg(test)]
mod milestone_interval_observation_tests {
    use super::*;
    use dof100_domain::native_arad_milestone_observation::{
        SOURCE_MILESTONE_LABELS, observe_milestone_interval,
    };

    #[test]
    fn original_arad_milestone_interval_matrix() {
        let catalog = AradCatalog::pinned().unwrap();
        let labels = catalog
            .arad_roster
            .rewards
            .iter()
            .map(|row| row[0])
            .collect::<Vec<_>>();
        assert_eq!(labels, SOURCE_MILESTONE_LABELS);
        let levels = [i32::MIN].into_iter().chain(0..=51).chain([i32::MAX]);
        let markers = [i32::MIN, -1].into_iter().chain(0..=51).chain([i32::MAX]);
        let mut cases = 0;
        let mut digest = 14_695_981_039_346_656_037u64;
        for grade in 0..=6 {
            for level in levels.clone() {
                for marker in markers.clone() {
                    let observed = observe_milestone_interval(grade, level, marker);
                    let expected =
                        ((1..=5).contains(&grade) && (1..=50).contains(&level)).then(|| {
                            labels
                                .iter()
                                .copied()
                                .filter(|v| marker < *v && *v <= level)
                                .collect::<Vec<_>>()
                        });
                    assert_eq!(observed, expected);
                    let count = observed.as_ref().map_or(-1, |row| row.len() as i32);
                    for value in [grade, level, marker, count]
                        .into_iter()
                        .chain(observed.into_iter().flatten())
                    {
                        for byte in value.to_le_bytes() {
                            digest = (digest ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
                        }
                    }
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 20_790);
        assert_eq!(format!("{digest:016x}"), "2983d054f1991e79");
    }
}
