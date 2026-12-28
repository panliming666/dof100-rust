//! Fixed ordinary two-input avatar craft catalogue. Read-only source data;
//! no item mutation, acquisition, request registration, or randomness here.
use crate::store::StoreError;
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{collections::HashSet, io::Read, sync::OnceLock};

const SOURCE: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const HASH: &str = "fda2389f7d0704a538208db7c6756fd625e4ed6cfda7c12ba1f042a2d4b79d32";
const RULE_DIGEST: &str = "ac68cc5099be275d";
const SIZE: usize = 500_139;
const COMPRESSED_SIZE: usize = 96_489;
const ENCODED: [&str; 5] = [
    include_str!("../resources/native-entry/avatar-c99-static-1.b64"),
    include_str!("../resources/native-entry/avatar-c99-static-2.b64"),
    include_str!("../resources/native-entry/avatar-c99-static-3.b64"),
    include_str!("../resources/native-entry/avatar-c99-static-4.b64"),
    include_str!("../resources/native-entry/avatar-c99-static-5.b64"),
];

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
pub struct Tool {
    pub item: u32,
    pub kind: String,
    pub need: u8,
    pub start: u16,
    pub end: u16,
    pub capacity: u32,
    pub separate: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
pub struct Formula {
    pub job: u8,
    pub part: u8,
    pub base: u16,
    pub upper: u16,
    pub rates: [[u16; 3]; 3],
    pub standard: Vec<u16>,
    pub advanced: Vec<[u32; 2]>,
    pub rare: Vec<[u32; 2]>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
pub struct Catalog {
    schema: u8,
    source_commit: String,
    rule_digest: String,
    tools: Vec<Tool>,
    material_ranges: Vec<[u32; 5]>,
    formulas: Vec<Formula>,
}

impl Catalog {
    pub fn pinned() -> Result<&'static Self, StoreError> {
        static P: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
        P.get_or_init(load).as_ref().map_err(|e| *e)
    }

    pub fn tool(&self, item: u32) -> Option<(usize, &Tool)> {
        self.tools
            .iter()
            .enumerate()
            .find(|(_, tool)| tool.item == item)
    }

    /// Source exact job, part and combinable grade of an already known template.
    /// The caller must independently establish actual ownership and eligibility.
    pub fn material(&self, job: u8, item: u32) -> Option<(u8, u8)> {
        if job >= 16 {
            return None;
        }
        let index = self.material_ranges.partition_point(|row| row[1] < item);
        let &[lo, hi, part, basic, advanced] = self.material_ranges.get(index)?;
        if !(lo..=hi).contains(&item) {
            return None;
        }
        let bit = 1u32 << job;
        if basic & bit != 0 {
            Some((part as u8, 1))
        } else if advanced & bit != 0 {
            Some((part as u8, 2))
        } else {
            None
        }
    }

    pub fn formula(&self, job: u8, part: u8) -> Option<&Formula> {
        self.formulas
            .iter()
            .find(|formula| formula.job == job && formula.part == part)
    }
}

impl Formula {
    pub fn rare_rate(&self, tool_index: usize, advanced_inputs: usize) -> Option<u16> {
        self.rates.get(tool_index)?.get(advanced_inputs).copied()
    }
}

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn valid_pool(pool: &[[u32; 2]]) -> bool {
    let mut ids = HashSet::new();
    !pool.is_empty()
        && pool
            .iter()
            .all(|&[item, weight]| item > 0 && weight > 0 && ids.insert(item))
        && pool
            .iter()
            .try_fold(0u32, |sum, row| sum.checked_add(row[1]))
            .is_some()
}

fn load() -> Result<Catalog, StoreError> {
    let encoded = ENCODED.into_iter().flat_map(str::lines).collect::<String>();
    let compressed = STANDARD.decode(encoded).map_err(|_| invalid())?;
    if compressed.len() != COMPRESSED_SIZE {
        return Err(invalid());
    }
    let mut bytes = Vec::with_capacity(SIZE);
    flate2::read::GzDecoder::new(compressed.as_slice())
        .take((SIZE + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| invalid())?;
    if bytes.len() != SIZE || format!("{:x}", Sha256::digest(&bytes)) != HASH {
        return Err(invalid());
    }
    let catalog: Catalog = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    if catalog.schema != 1
        || catalog.source_commit != SOURCE
        || catalog.rule_digest != RULE_DIGEST
        || catalog.tools.len() != 3
        || catalog.material_ranges.len() != 14_964
        || catalog.formulas.len() != 128
    {
        return Err(invalid());
    }
    for (tool, (id, kind)) in
        catalog
            .tools
            .iter()
            .zip([(21, "normal"), (899, "gold"), (490704046, "master")])
    {
        if tool.item != id
            || tool.kind != kind
            || tool.need != 2
            || tool.start != 65
            || tool.end != 120
            || tool.capacity != i32::MAX as u32
            || tool.separate
        {
            return Err(invalid());
        }
    }

    let mut last = 0;
    let mut totals = [0u64; 2];
    for &[lo, hi, part, basic, advanced] in &catalog.material_ranges {
        if lo <= last
            || hi < lo
            || part >= 8
            || basic > 65535
            || advanced > 65535
            || (basic == 0) == (advanced == 0)
        {
            return Err(invalid());
        }
        last = hi;
        totals[usize::from(advanced != 0)] += u64::from(hi - lo) + 1;
    }
    if totals != [5654, 71726] {
        return Err(invalid());
    }

    let mut pairs = HashSet::new();
    let mut counts = [0usize; 3];
    for f in &catalog.formulas {
        if f.job >= 16
            || f.part >= 8
            || !pairs.insert((f.job, f.part))
            || f.standard.is_empty()
            || f.standard.iter().collect::<HashSet<_>>().len() != f.standard.len()
            || !valid_pool(&f.advanced)
            || !valid_pool(&f.rare)
        {
            return Err(invalid());
        }
        for (row, offset) in f.rates.iter().zip([0u32, 200, 900]) {
            for (n, &rate) in row.iter().enumerate() {
                if u32::from(rate) != u32::from(f.base) + offset + n as u32 * u32::from(f.upper)
                    || !(950..=2500).contains(&rate)
                {
                    return Err(invalid());
                }
            }
        }
        if f.advanced
            .iter()
            .any(|&[item, _]| catalog.material(f.job, item) != Some((f.part, 2)))
        {
            return Err(invalid());
        }
        counts[0] += f.advanced.len();
        counts[1] += f.rare.len();
        counts[2] += f.standard.len();
    }
    if counts != [2662, 384, 2158] {
        return Err(invalid());
    }
    Ok(catalog)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_source_catalog_has_actual_ordered_pools_and_rates() {
        let c = Catalog::pinned().unwrap();
        let f = c.formula(0, 0).unwrap();
        assert_eq!(f.advanced[0], [39086, 1000]);
        assert_eq!(f.rare[0], [401550100, 300]);
        assert_eq!(
            f.rates,
            [[950, 1275, 1600], [1150, 1475, 1800], [1850, 2175, 2500]]
        );
        assert_eq!(f.rare_rate(2, 2), Some(2500));
        assert_eq!(f.rare_rate(3, 2), None);
        assert_eq!(f.rare_rate(0, 3), None);
        assert_eq!(c.tool(21).unwrap().0, 0);
        assert_eq!(c.tool(899).unwrap().0, 1);
        assert_eq!(c.tool(490704046).unwrap().0, 2);
        assert!(c.tool(490700411).is_none());
    }

    #[test]
    fn fixed_material_lookup_rejects_wrong_job_grade_and_unknown() {
        let c = Catalog::pinned().unwrap();
        assert_eq!(c.material(0, 39000), Some((0, 1)));
        assert_eq!(c.material(0, 39020), Some((0, 2)));
        assert_eq!(c.material(0, 39028), None);
        assert_eq!(c.material(1, 39000), None);
        assert_eq!(c.material(16, 39000), None);
        assert_eq!(c.material(0, u32::MAX), None);
        assert!(c.formula(16, 0).is_none());
        assert!(c.formula(0, 8).is_none());
    }
}
