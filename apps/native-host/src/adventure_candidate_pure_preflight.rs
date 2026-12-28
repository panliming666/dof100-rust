//! Synthetic F178 display calculations only, no real qualification or store.
use super::*;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;

fn row(id: u16, slot: u16, job: u8, level: u8, grow: u8) -> CharacterRecord {
    CharacterRecord {
        id,
        account_id: "synthetic".into(),
        slot,
        favorite_slot: 0,
        name: format!("Local{id}"),
        level,
        job,
        state_json: json!({
            "level": level,
            "grow_type": grow,
            "equipment": [],
            "completed_quests": []
        })
        .to_string(),
        other: BTreeMap::new(),
    }
}

#[test]
fn same_source_candidate_projection() {
    let rows = [
        row(1, 2, 0, 90, 0x21),
        row(2, 1, 0, 100, 0x31),
        row(3, 3, 0, 100, 0x31),
        row(4, 4, 0, 89, 0x31),
        row(5, 5, 0, 100, 0x11),
        row(6, 6, 0, 95, 0x35),
        row(7, 7, 1, 100, 0x35),
        row(8, 8, 9, 95, 0x30),
        row(9, 9, 10, 90, 0x20),
        row(10, 10, 2, 90, 0x22),
    ];
    let originals: Vec<_> = rows.iter().map(|r| r.state_json.clone()).collect();
    let requests = [
        ([0, 0x21], 3),
        ([0, 0x31], 2),
        ([0, 0x41], 0),
        ([0, 0x25], 1),
        ([1, 0x25], 0),
        ([9, 0x2f], 1),
        ([10, 0x32], 0),
        ([10, 0x20], 1),
        ([2, 0x22], 1),
        ([0, 0x20], 0),
    ];
    let mut digest = Sha256::new();
    let mut total = 0;
    for (request, expected) in requests {
        let found = candidate_rows(&rows, "synthetic", &request).unwrap();
        assert_eq!(found.len(), expected);
        digest.update(candidates_body(&rows, "synthetic", 99, &request, 1_800_000_000).unwrap());
        total += found.len();
    }
    assert_eq!(
        rows.iter()
            .map(|r| r.state_json.clone())
            .collect::<Vec<_>>(),
        originals
    );
    // Defensive Rust-only check: an incorrect caller roster must be rejected.
    // The source owner-scope belongs to its store, not to the pure projection.
    let mut foreign = rows.clone();
    foreign[0].account_id = "foreign-synthetic".into();
    assert!(candidates_body(&foreign, "synthetic", 99, &[0, 0x21], 1_800_000_000).is_err());
    println!(
        "NATIVE_CANDIDATE_PURE_PREFLIGHT_PASS cases={} matches={total} sha256={:x} read-only=true no-db=true",
        requests.len(),
        digest.finalize()
    );
}
