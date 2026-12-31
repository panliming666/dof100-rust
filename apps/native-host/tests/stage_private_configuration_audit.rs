//! Explicit private local aggregate audits; never load at service startup or CI.
#[path = "../src/stage_dungeon_metadata.rs"]
mod stage_dungeon_metadata;
#[path = "../src/stage_nonraid_projection_audit.rs"]
mod stage_nonraid_projection_audit;
#[path = "../src/stage_nonraid_set_consistency.rs"]
mod stage_nonraid_set_consistency;
#[path = "../src/stage_normal_openlist_audit.rs"]
mod stage_normal_openlist_audit;
#[path = "../src/stage_starter_header.rs"]
mod stage_starter_header;
#[path = "../src/stage_worldmap_preconditions.rs"]
mod stage_worldmap_preconditions;
#[path = "../src/starter_coupon_catalog_consistency.rs"]
mod starter_coupon_catalog_consistency;
#[path = "../src/starter_coupon_manifest_audit.rs"]
mod starter_coupon_manifest_audit;

use crate::{
    stage_dungeon_metadata::DungeonMetadataCatalog, stage_starter_header::inspect_starter_header,
};
use std::{
    collections::BTreeMap,
    fs::File,
    io::Read,
    path::{Path, PathBuf},
};

const MAX_BYTES: u64 = 16 * 1024 * 1024;

fn local_file(env: &str) -> PathBuf {
    std::env::var_os(env)
        .map(PathBuf::from)
        .unwrap_or_else(|| panic!("explicit private input required"))
}

fn bounded_bytes(path: &Path) -> Vec<u8> {
    let mut bytes = Vec::new();
    File::open(path)
        .unwrap_or_else(|_| panic!("private input unavailable"))
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .unwrap_or_else(|_| panic!("private input unreadable"));
    assert!(
        bytes.len() as u64 <= MAX_BYTES,
        "private input exceeds limit"
    );
    bytes
}

#[test]
#[ignore = "explicit local private configuration only; aggregate outputs"]
fn private_starter_header_aggregate_only() {
    let raw = bounded_bytes(&local_file("DNF100_PRIVATE_STARTER_RULES_PATH"));
    let text = std::str::from_utf8(&raw).unwrap_or_else(|_| panic!("private input not UTF-8"));
    let observation =
        inspect_starter_header(text).unwrap_or_else(|_| panic!("private starter header invalid"));
    println!(
        "PRIVATE_STARTER_HEADER_PASS declared={} equipment_days={} box_days={} missing={}",
        observation.declared_pool_count,
        observation.equipment_rental_days,
        observation.box_rental_days,
        observation.missing.len()
    );
}

#[test]
#[ignore = "explicit local private configuration only; aggregate outputs"]
fn private_catalog_worldmap_cross_reference_aggregate_only() {
    let cat = DungeonMetadataCatalog::parse_json(&bounded_bytes(&local_file(
        "DNF100_PRIVATE_DUNGEON_CATALOG_PATH",
    )))
    .unwrap_or_else(|_| panic!("private catalog invalid"));
    let maps = stage_worldmap_preconditions::decode(&bounded_bytes(&local_file(
        "DNF100_PRIVATE_WORLDMAP_PATH",
    )))
    .unwrap_or_else(|_| panic!("private worldmap invalid"));
    assert!(
        cat.source_sha256() == maps.source_sha256,
        "private source fingerprint mismatch"
    );
    assert!(
        !cat.note().trim().is_empty(),
        "private catalog provenance note missing"
    );
    let mut registered = BTreeMap::new();
    for row in cat.rows() {
        for entry in &row.worldmap_entries {
            *registered
                .entry((entry.worldmap_id, row.id, entry.required_quest_id))
                .or_insert(0usize) += 1;
        }
    }
    let mut known = BTreeMap::new();
    let mut unresolved = 0usize;
    let mut complex = 0usize;
    let mut total = 0usize;
    for row in &maps.worldmaps {
        for entry in &row.entries {
            total += 1;
            if entry.required_quest_id.is_none() {
                complex += 1;
            }
            let worldmap = u32::try_from(row.worldmap_id)
                .unwrap_or_else(|_| panic!("private worldmap invalid"));
            let dungeon = u32::try_from(entry.dungeon_id)
                .unwrap_or_else(|_| panic!("private dungeon invalid"));
            if cat.by_id(dungeon).is_some() {
                *known
                    .entry((worldmap, dungeon, entry.required_quest_id.map(i64::from)))
                    .or_insert(0usize) += 1;
            } else {
                unresolved += 1;
            }
        }
    }
    assert!(known == registered, "private cross-reference mismatch");
    let linked: usize = known.values().sum();
    assert_eq!(linked + unresolved, total, "private aggregate mismatch");
    println!(
        "PRIVATE_CATALOG_WORLDMAP_PASS catalog={} maps={} entries={total} complex={complex} linked={linked} unresolved={unresolved}",
        cat.rows().len(),
        maps.worldmaps.len()
    );
}

#[test]
#[ignore = "explicit local private non-raid projection only; aggregate outputs"]
fn private_nonraid_projection_aggregate_only() {
    let input = bounded_bytes(&local_file("DNF100_PRIVATE_NONRAID_PROJECTION_PATH"));
    let result = stage_nonraid_projection_audit::audit_nonraid_projection(&input)
        .unwrap_or_else(|_| panic!("private nonraid projection invalid"));
    println!(
        "PRIVATE_NONRAID_PROJECTION_PASS tiers={} links={} equipment_rows={} slots_per_tier={}",
        result.tiers,
        result.nonraid_task_links,
        result.equipment_rows,
        result.distinct_slots_per_tier
    );
}
