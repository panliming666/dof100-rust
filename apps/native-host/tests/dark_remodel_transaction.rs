include!("protection_authority.rs");
use dof100_native_host::{dark_remodel, store::StoreError};
use sha2::{Digest, Sha256};

fn remodel_host_source() -> Value {
    let bytes = std::fs::read(std::env::var("CSHARP_DARK_REMODEL_HOST_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_DARK_REMODEL_HOST_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], true);
    source
}
fn check_remodel_frames(actual: &[dof100_native_host::town_entry::EntryPacket], expected: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.iter().zip(expected) {
        let raw = decode(expected);
        assert!(raw.len() >= 16);
        assert_eq!(actual.class, raw[0]);
        assert_eq!(actual.opcode, u16::from_le_bytes([raw[1], raw[2]]));
        assert_eq!(actual.body, &raw[16..]);
        assert!(!actual.compressed);
    }
}
#[test]
#[ignore = "actual Source70 C160 saves and complete lazy frames with full physical state and current-ID cache"]
fn actual_fd72_dark_remodel_atomic_store_and_publication() {
    let source = remodel_host_source();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 70);
    let (store, mut sql) = database("RUST_DARK_REMODEL_DATABASE", "dnf100_dark_remodel_rust_");
    for (index, case) in cases.iter().enumerate() {
        eprintln!("DARK_REMODEL_SQL_CASE index={index}");
        seed(&mut sql, &case["Before"]);
        let before = row(&case["SelectedBefore"]);
        let snapshot = store.account_snapshot(&before.account_id).unwrap();
        let (mut roster, mut authority) = authority_cache(&snapshot);
        check_cache(&roster, &authority, &case["CacheBefore"]);
        let now = case["NowMillis"].as_i64().unwrap() / 1000;
        let context = dark_remodel::Context {
            opcode: 160,
            current_owner: true,
            phase: "Town",
            now,
            tick: 0,
            ready_at: None,
            fixed_revision: serde_json::from_value(case["FixedRevision"].clone()).unwrap(),
        };
        let outcome =
            dark_remodel::execute(&store, Some(&before), &decode(&case["Body"]), &context)
                .unwrap()
                .unwrap();
        let saved = outcome.prepared.as_ref().unwrap();
        check_physical(&mut sql, &case["After"]);
        let selected = dof100_native_host::selection_switch::source_selected_runtime(
            &saved.snapshot,
            &saved.character,
        )
        .unwrap();
        same_row(&selected, &row(&case["Selected"]));
        let id = saved.character.id;
        let slot = roster.iter_mut().find(|row| row.id == id).unwrap();
        *slot = saved.character.clone();
        authority.insert(
            id,
            RequestedRoster::from_physical(&saved.snapshot, &saved.character).unwrap(),
        );
        check_cache(&roster, &authority, &case["CacheAfter"]);
        let mut frames = Vec::new();
        dark_remodel::publish::<StoreError>(
            outcome,
            || Ok(now),
            |packet| {
                frames.push(packet);
                Ok(())
            },
        )
        .unwrap();
        check_remodel_frames(&frames, &case["Frames"]);
        check_physical(&mut sql, &case["After"]);
    }
    println!(
        "\nNATIVE_FD72_DARK_REMODEL_SQL_PASS cases=70 saves=70 frames=210 raw-state=true current-cache-only=true"
    );
}
