include!("protection_authority.rs");
use dof100_native_host::{random_gift, store::StoreError};
use sha2::{Digest, Sha256};
#[path = "support/random_gift_observed.rs"]
mod random_gift_observed;

fn random_source() -> Value {
    let bytes = std::fs::read(std::env::var("CSHARP_RANDOM_GIFT_HOST_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_RANDOM_GIFT_HOST_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], true);
    source
}
#[test]
#[ignore = "actual original C160/510, positive pool, single commit, current-ID cache and lazy IO prefixes"]
fn actual_fd72_random_gift_atomic_store_and_publication() {
    let source = random_source();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 29);
    let (store, mut sql) = database("RUST_GOLDEN_CAPSULE_TEST_DATABASE", "dnf100_golden_rust_");
    let mut frame_count = 0;
    for (index, case) in cases.iter().enumerate() {
        eprintln!("RANDOM_GIFT_SQL_CASE index={index}");
        seed(&mut sql, &case["Before"]);
        let before = row(&case["SelectedBefore"]);
        let snapshot = store.account_snapshot(&before.account_id).unwrap();
        let (mut roster, mut authority) = authority_cache(&snapshot);
        check_cache(&roster, &authority, &case["CacheBefore"]);
        let now = case["NowMillis"].as_i64().unwrap() / 1000;
        let context = random_gift::Context {
            opcode: case["Opcode"].as_u64().unwrap() as u16,
            current_owner: true,
            now,
            fixed_revision: serde_json::from_value(case["FixedRevision"].clone()).unwrap(),
        };
        if case["SqlDenied"] == true {
            sql.query_drop("CREATE TRIGGER selection_deny BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic selection persistence boundary'").unwrap();
        }
        let entropy = random_gift_observed::ObservedRandomGift::new(std::slice::from_ref(case));
        let observed = dof100_native_host::game::NativeRandomGiftEntropy::observe(
            &entropy,
            &before,
            &decode(&case["Body"]),
            context.opcode,
        )
        .unwrap()
        .unwrap();
        assert_eq!(entropy.consumed(), 1);
        let outcome = random_gift::execute_observed(
            &store,
            Some(&before),
            &decode(&case["Body"]),
            &context,
            &observed,
        )
        .unwrap()
        .unwrap();
        if case["SqlDenied"] == true {
            sql.query_drop("DROP TRIGGER selection_deny").unwrap();
        }
        check_physical(&mut sql, &case["After"]);
        assert_eq!(outcome.prepared.is_some(), case["Saved"].as_bool().unwrap());
        if let Some(saved) = outcome.prepared.as_ref() {
            let selected = dof100_native_host::selection_switch::source_selected_runtime(
                &saved.snapshot,
                &saved.character,
            )
            .unwrap();
            same_row(&selected, &row(&case["Selected"]));
            let id = saved.character.id;
            *roster.iter_mut().find(|row| row.id == id).unwrap() = saved.character.clone();
            authority.insert(
                id,
                RequestedRoster::from_physical(&saved.snapshot, &saved.character).unwrap(),
            );
        } else {
            same_row(&before, &row(&case["Selected"]));
        }
        check_cache(&roster, &authority, &case["CacheAfter"]);
        let mut frames = Vec::new();
        let permitted = case["FailAt"].as_u64().map(|v| v as usize);
        let result = random_gift::publish::<StoreError>(
            outcome,
            || Ok(now),
            |packet| {
                if permitted == Some(frames.len()) {
                    return Err(StoreError::Unavailable);
                }
                frames.push(packet);
                Ok(())
            },
        );
        assert_eq!(result.is_err(), permitted.is_some());
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), expected.len());
        for (frame, expected) in frames.iter().zip(expected) {
            let raw = decode(expected);
            assert!(raw.len() >= 16);
            assert_eq!(frame.class, raw[0]);
            assert_eq!(frame.opcode, u16::from_le_bytes([raw[1], raw[2]]));
            assert_eq!(frame.body, &raw[16..]);
            assert!(!frame.compressed);
        }
        frame_count += frames.len();
        check_physical(&mut sql, &case["After"]);
    }
    println!(
        "\nNATIVE_FD72_RANDOM_GIFT_SQL_PASS cases=29 frames={frame_count} raw-state=true current-cache-only=true"
    );
}
