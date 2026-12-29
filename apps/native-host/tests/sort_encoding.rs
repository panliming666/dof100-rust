include!("sort_replay.rs");
#[path = "support/sort_encoding.rs"]
mod encoding;

#[test]
#[ignore = "fd72 actual C20 retained alias and exact physical string; isolated MySQL"]
fn actual_fd72_sort_saved_state_encoding_sql() {
    let source = encoding::source();
    let case = &source["Cases"][0];
    let (store, mut sql) = database("RUST_SORT_REPLAY_DATABASE", "dnf100_sort_encoding_rust_");
    seed(&mut sql, &case["Before"]);
    let selected = row(&case["SelectedBefore"]);
    let result = run_sort(&store, &selected, case);
    let saved = result.prepared.unwrap();
    assert_eq!(case["Saved"], true);
    let expected = row(&case["SelectedAfter"]);
    // Confirm this is serialization, not a concealed item/state difference.
    assert_eq!(saved.character.state().unwrap(), expected.state().unwrap());
    same_row(&saved.character, &expected);
    check_physical(&mut sql, &case["After"]);
    let mut emitted = Vec::new();
    for packet in result.packets {
        emitted.push((packet.class, packet.opcode, packet.body.clone()));
        dof100_native_host::bag_sort_replay::after_ack(
            true,
            &packet,
            || Ok(saved.character.clone()),
            |packet| {
                emitted.push((packet.class, packet.opcode, packet.body));
                Ok::<_, dof100_native_host::store::StoreError>(())
            },
        )
        .unwrap();
    }
    let original = case["Frames"].as_array().unwrap();
    assert_eq!(emitted.len(), 6);
    for (actual, original) in emitted.iter().zip(original) {
        let original = decode(original);
        assert_eq!(actual.0, original[0]);
        assert_eq!(
            actual.1,
            u16::from_le_bytes(original[1..3].try_into().unwrap())
        );
        assert_eq!(actual.2, &original[16..]);
    }
    println!("\nNATIVE_SORT_ENCODING_SQL_PASS cases=1 saves=1 frames=6 raw=true");
}
