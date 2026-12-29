include!("bag_protection.rs");

fn sort_source() -> Value {
    let bytes = std::fs::read(std::env::var("CSHARP_SORT_REPLAY_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    let data: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        data["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(data["Cases"].as_array().unwrap().len(), 10);
    data
}
fn run_sort(
    store: &NativeMysqlStore,
    selected: &CharacterRecord,
    case: &Value,
) -> dof100_native_host::personal_cargo_sort::SortResult {
    let body = decode(&case["Body"]);
    let now = case["NowMillis"].as_i64().unwrap() / 1000;
    if let Some(request) = dof100_native_host::main_bag_sort::request(&body) {
        dof100_native_host::main_bag_sort::execute(
            store,
            Some(selected),
            "Town",
            request,
            now,
            None,
        )
        .unwrap()
        .unwrap()
    } else {
        let order = dof100_native_host::personal_cargo_sort::request(&body).unwrap();
        dof100_native_host::personal_cargo_sort::execute(store, Some(selected), "Town", order, now)
            .unwrap()
            .unwrap()
    }
}

#[test]
#[ignore = "fd72 actual C20 success/negative/lazy send prefix; isolated MySQL"]
fn actual_fd72_sort_lock_replay_sql_and_publication() {
    let source = sort_source();
    let (store, mut sql) = database("RUST_SORT_REPLAY_DATABASE", "dnf100_sort_replay_rust_");
    let mut saved = 0;
    let mut io = 0;
    let mut total = 0;
    for (index, case) in source["Cases"].as_array().unwrap().iter().enumerate() {
        seed(&mut sql, &case["Before"]);
        let selected = row(&case["SelectedBefore"]);
        let result = run_sort(&store, &selected, case);
        assert_eq!(
            result.prepared.is_some(),
            case["Saved"] == true,
            "save {index}"
        );
        saved += usize::from(result.prepared.is_some());
        let after = result
            .prepared
            .as_ref()
            .map_or_else(|| selected.clone(), |prepared| prepared.character.clone());
        same_row(&after, &row(&case["SelectedAfter"]));
        let mut emitted = Vec::new();
        let stop = case["Stop"].as_i64().unwrap();
        let mut count = 0i64;
        let mut emit=|packet:dof100_native_host::town_entry::EntryPacket|->Result<(),dof100_native_host::store::StoreError>{
            let at=count;count+=1;if at==stop {return Err(dof100_native_host::store::StoreError::Unavailable)}
            emitted.push(packet);Ok(())
        };
        let mut failure = None;
        for packet in result.packets {
            if let Err(error) = emit(dof100_native_host::town_entry::EntryPacket {
                class: packet.class,
                opcode: packet.opcode,
                body: packet.body.clone(),
                compressed: packet.compressed,
            }) {
                failure = Some(error);
                break;
            }
            if let Err(error) = dof100_native_host::bag_sort_replay::after_ack(
                case["List"] == 0,
                &packet,
                || Ok(after.clone()),
                &mut emit,
            ) {
                failure = Some(error);
                break;
            }
        }
        assert_eq!(failure.is_some(), !case["Error"].is_null(), "IO {index}");
        io += usize::from(failure.is_some());
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(emitted.len(), expected.len(), "prefix {index}");
        for (actual, original) in emitted.iter().zip(expected) {
            let original = decode(original);
            assert_eq!(actual.class, original[0], "class {index}");
            assert_eq!(
                actual.opcode,
                u16::from_le_bytes([original[1], original[2]]),
                "opcode {index}"
            );
            assert_eq!(actual.body, &original[16..], "body {index}");
        }
        total += emitted.len();
        check_physical(&mut sql, &case["After"]);
    }
    assert_eq!((saved, io, total), (5, 4, 29));
    println!("\nNATIVE_SORT_REPLAY_SQL_PASS cases=10 saves=5 io=4 frames=29 source-prefix=true");
}
