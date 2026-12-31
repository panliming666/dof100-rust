//! Developer-only cross-check of coupon metadata against two supplied
//! quest catalogs. No business operation, authority, or completion plan.
//! Only aggregate evidence is returned; input private IDs are not exposed.
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

const LIMIT: usize = 8 * 1024 * 1024;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CatalogCounts {
    pub main: usize,
    pub achievement: usize,
    pub main_with_source_exclusions: usize,
    pub achievement_max_below_cap: usize,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct InconsistentCatalog;
fn require(ok: bool) -> Result<(), InconsistentCatalog> {
    if ok { Ok(()) } else { Err(InconsistentCatalog) }
}

#[derive(Deserialize)]
struct PrivateList {
    lists: Lists,
}
#[derive(Deserialize)]
struct Lists {
    main: Vec<Main>,
    achievement: Vec<Achievement>,
}
#[derive(Deserialize)]
#[serde(untagged)]
enum Atom {
    Text(String),
    Number(i32),
}
#[derive(Deserialize)]
struct Main {
    id: u32,
    job: Vec<String>,
    level: i32,
    target: Vec<Vec<Atom>>,
}
#[derive(Deserialize)]
struct Achievement {
    id: u32,
    job: Vec<String>,
    level: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct NativeCatalog {
    schema: u32,
    rows: Vec<SourceQuest>,
}

// Explicit comparison subset, not the full source catalog schema.
#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(rename_all = "PascalCase")]
struct SourceQuest {
    id: u32,
    min: i32,
    max: i32,
    job: String,
    grade: String,
    grow: i32,
    stage: i32,
    chain: i32,
    targets: Vec<Vec<i32>>,
    non_targets: Vec<Vec<i32>>,
    previous: Vec<u32>,
    excluded: Vec<u32>,
    #[serde(default)]
    other_previous: Option<Vec<Vec<u32>>>,
}
fn decode<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, InconsistentCatalog> {
    require(bytes.len() <= LIMIT)?;
    serde_json::from_slice(bytes).map_err(|_| InconsistentCatalog)
}
fn index(rows: Vec<SourceQuest>) -> Result<BTreeMap<u32, SourceQuest>, InconsistentCatalog> {
    let mut out = BTreeMap::new();
    for row in rows {
        require(row.id != 0 && out.insert(row.id, row).is_none())?;
    }
    Ok(out)
}
fn canonical_job(tags: &[String]) -> Result<String, InconsistentCatalog> {
    match tags {
        [] => Ok(String::new()),
        [tag] if tag.len() > 2 && tag.starts_with('[') && tag.ends_with(']') => {
            Ok(format!("\x60{tag}\x60"))
        }
        _ => Err(InconsistentCatalog),
    }
}
fn canonical_targets(target: &[Vec<Atom>]) -> Result<Vec<Vec<i32>>, InconsistentCatalog> {
    // Fixed source job-index ordering, not an applicability decision.
    const JOBS: [&str; 16] = [
        "[swordman]",
        "[fighter]",
        "[gunner]",
        "[mage]",
        "[priest]",
        "[at gunner]",
        "[thief]",
        "[at fighter]",
        "[at mage]",
        "[demonic swordman]",
        "[creator mage]",
        "[at swordman]",
        "[knight]",
        "[demonic lancer]",
        "[at priest]",
        "[gun blader]",
    ];
    require(target.len() <= 1)?;
    let mut result = Vec::new();
    for group in target {
        require(!group.is_empty() && group.len() % 3 == 0)?;
        for t in group.chunks_exact(3) {
            let [Atom::Text(job), Atom::Number(branch), Atom::Number(stage)] = t else {
                return Err(InconsistentCatalog);
            };
            let index = JOBS
                .iter()
                .position(|j| *j == job)
                .ok_or(InconsistentCatalog)?;
            result.push(vec![
                i32::try_from(index).map_err(|_| InconsistentCatalog)?,
                *branch,
                *stage,
            ]);
        }
    }
    result.sort_unstable();
    Ok(result)
}
fn paired<'a>(
    id: u32,
    source: &'a BTreeMap<u32, SourceQuest>,
    native: &'a BTreeMap<u32, SourceQuest>,
) -> Result<&'a SourceQuest, InconsistentCatalog> {
    let s = source.get(&id).ok_or(InconsistentCatalog)?;
    require(native.get(&id) == Some(s))?;
    Ok(s)
}
pub(crate) fn audit_catalogs(
    private_list: &[u8],
    source: &[u8],
    native: &[u8],
    cap: i32,
    expected: (usize, usize),
) -> Result<CatalogCounts, InconsistentCatalog> {
    let list: PrivateList = decode(private_list)?;
    let source = index(decode(source)?)?;
    let native: NativeCatalog = decode(native)?;
    require(native.schema == 1)?;
    let native = index(native.rows)?;
    let Lists { main, achievement } = list.lists;
    require(main.len() == expected.0 && achievement.len() == expected.1)?;
    let mut seen = BTreeSet::new();
    let mut counts = CatalogCounts {
        main: 0,
        achievement: 0,
        main_with_source_exclusions: 0,
        achievement_max_below_cap: 0,
    };
    for q in main {
        require(seen.insert(q.id))?;
        let row = paired(q.id, &source, &native)?;
        require(
            q.level == row.min
                && row.min <= cap
                && row.max >= row.min
                && canonical_job(&q.job)? == row.job
                && matches!(
                    row.grade.as_str(),
                    "\x60[epic]\x60" | "\x60[side]\x60" | "\x60[common unique]\x60"
                ),
        )?;
        let mut actual = row.targets.clone();
        actual.sort_unstable();
        require(canonical_targets(&q.target)? == actual)?;
        if !row.non_targets.is_empty() {
            counts.main_with_source_exclusions += 1;
        }
        counts.main += 1;
    }
    for q in achievement {
        require(seen.insert(q.id))?;
        let row = paired(q.id, &source, &native)?;
        require(
            q.level == row.min
                && row.min <= cap
                && row.max >= row.min
                && canonical_job(&q.job)? == row.job
                && row.grade == "\x60[title]\x60",
        )?;
        if row.max < cap {
            counts.achievement_max_below_cap += 1;
        }
        counts.achievement += 1;
    }
    Ok(counts)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use std::io::Read;
    fn sample() -> (Value, Value, Value) {
        let list = json!({"lists":{"main":[{"id":101,"job":["[all]"],"level":1,"target":[["[mage]",1,-1]]}],"achievement":[{"id":102,"job":[],"level":10}]}});
        let source = json!([
            {"Id":101,"Min":1,"Max":100,"Job":"\x60[all]\x60","Grade":"\x60[epic]\x60","Grow":-1,"Stage":0,"Chain":0,"Targets":[[3,1,-1]],"NonTargets":[[3,2,0]],"Previous":[],"Excluded":[]},
            {"Id":102,"Min":10,"Max":40,"Job":"","Grade":"\x60[title]\x60","Grow":-1,"Stage":0,"Chain":0,"Targets":[],"NonTargets":[],"Previous":[],"Excluded":[]}
        ]);
        let native = json!({"Schema":1,"Rows":source.clone()});
        (list, source, native)
    }
    fn check(a: &Value, b: &Value, c: &Value) -> Result<CatalogCounts, InconsistentCatalog> {
        audit_catalogs(
            &serde_json::to_vec(a).unwrap(),
            &serde_json::to_vec(b).unwrap(),
            &serde_json::to_vec(c).unwrap(),
            86,
            (1, 1),
        )
    }
    #[test]
    fn comparison_retains_source_limits_and_rejects_missing_or_changed_metadata() {
        let (a, b, c) = sample();
        assert_eq!(
            check(&a, &b, &c),
            Ok(CatalogCounts {
                main: 1,
                achievement: 1,
                main_with_source_exclusions: 1,
                achievement_max_below_cap: 1
            })
        );
        for case in 0..10 {
            let (mut a, mut b, mut c) = sample();
            match case {
                0 => a["lists"]["main"][0]["id"] = json!(999),
                1 => a["lists"]["main"][0]["level"] = json!(2),
                2 => a["lists"]["main"][0]["target"] = json!([["[mage]", 2, -1]]),
                3 => c["Rows"][0]["NonTargets"] = json!([]),
                4 => c["Rows"][1]["Max"] = json!(86),
                5 => c["Rows"][0]["Grow"] = json!(0),
                6 => c["Rows"][0]["Previous"] = json!([123]),
                7 => {
                    let duplicate = b[0].clone();
                    b.as_array_mut().unwrap().push(duplicate);
                }
                8 => a["lists"]["achievement"][0]["id"] = json!(101),
                _ => c["Rows"][1]["Grade"] = json!("\x60[side]\x60"),
            }
            assert_eq!(check(&a, &b, &c), Err(InconsistentCatalog));
        }
    }
    fn input(var: &str) -> Vec<u8> {
        let path = std::env::var_os(var).unwrap_or_else(|| panic!("explicit local input required"));
        let file = std::fs::File::open(path).unwrap_or_else(|_| panic!("local input unavailable"));
        let mut data = Vec::new();
        file.take((LIMIT as u64) + 1)
            .read_to_end(&mut data)
            .unwrap_or_else(|_| panic!("local input read failed"));
        assert!(data.len() <= LIMIT, "local input too large");
        data
    }
    #[test]
    #[ignore = "explicit private local input only; no CI"]
    fn actual_catalog_pair_aggregate_only() {
        let list = input("STARTER_CATALOG_AUDIT_PRIVATE_LIST");
        let source = input("STARTER_CATALOG_AUDIT_SOURCE");
        let native = input("STARTER_CATALOG_AUDIT_NATIVE");
        let counts = audit_catalogs(&list, &source, &native, 86, (671, 208))
            .unwrap_or_else(|_| panic!("catalog projection mismatch"));
        println!(
            "STARTER_COUPON_CATALOG_MATCH main={} achievement={} main_with_source_exclusions={} achievement_max_below_cap={}",
            counts.main,
            counts.achievement,
            counts.main_with_source_exclusions,
            counts.achievement_max_below_cap
        );
    }
}
