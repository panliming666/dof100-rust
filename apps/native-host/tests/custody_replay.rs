include!("myth_light_fd72.rs");

#[test]
#[ignore = "fd72 original C19 custody lock/getter/send boundaries; isolated MySQL"]
fn actual_fd72_custody_replay_sql_prefixes() {
    use dof100_native_host::{
        custody_replay::{self, Route},
        store::StoreError,
    };
    let data = std::fs::read(std::env::var("CSHARP_CUSTODY_REPLAY_JSON").unwrap()).unwrap();
    assert!(data.len() < 134_217_728);
    let source: Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let database = std::env::var("RUST_CUSTODY_REPLAY_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_custody_replay_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|c| c.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CUSTODY_REPLAY_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &user,
            password.clone(),
        )
        .unwrap()
    };
    let store = match NativeMysqlStore::initialize_empty(config()) {
        Ok(v) => v,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(e) => panic!("isolated schema: {e}"),
    };
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 17);
    let (mut saves, mut getters, mut io_faults, mut frame_count) = (0, 0, 0, 0);
    for (index, case) in cases.iter().enumerate() {
        eprintln!("CUSTODY_NATIVE_CHECKPOINT index={index}");
        install(&mut sql, &case["Before"]);
        let selected: CharacterRecord =
            serde_json::from_value(case["SelectedBefore"].clone()).unwrap();
        let body = decode(&case["Body"]);
        let now = case["NowMillis"].as_i64().unwrap() / 1000;
        let snapshot = store.account_snapshot(&selected.account_id).unwrap();
        let physical = snapshot
            .characters
            .iter()
            .find(|r| r.id == selected.id)
            .unwrap();
        let requested = RequestedRoster {
            row: selected.clone(),
            fixed_revision: case["FixedRevision"].as_i64(),
        };
        assert_eq!(
            dof100_native_host::myth_light_fd72::authorized_physical(
                &snapshot, &selected, &requested
            )
            .unwrap()
            .unwrap()
            .state_json,
            physical.state_json,
            "exact physical inverse with original cached raw input"
        );
        for kind in 0..7 {
            let mut old = requested.clone();
            let mut changed = selected.clone();
            if kind == 0 {
                old.fixed_revision = old.fixed_revision.map(|v| v + 1);
            } else if kind == 1 {
                old.row.state_json.push(' ');
            } else if kind == 4 {
                old.row.id += 1;
            } else if kind == 5 {
                old.row.account_id.push_str("_foreign");
            } else {
                let mut state = changed.state().unwrap();
                if kind == 2 {
                    let amount = state["inventory"][0][2].as_i64().unwrap();
                    state["inventory"][0][2] = serde_json::json!(amount + 1);
                } else if kind == 6 {
                    let rows = state["inventory"].as_array_mut().unwrap();
                    let ordinary = rows
                        .iter()
                        .enumerate()
                        .filter(|(_, row)| !matches!(row[0].as_i64(), Some(363..=374)))
                        .map(|(i, _)| i)
                        .collect::<Vec<_>>();
                    if ordinary.len() < 2 {
                        continue;
                    }
                    rows.swap(ordinary[0], ordinary[1]);
                } else {
                    state["new_unknown_authority"] = serde_json::json!(true);
                }
                // All synthetic state text is ASCII. Keep the original
                // default encoder's plus escape, so rejection exercises the
                // raw authority comparison rather than a formatter mismatch.
                changed.state_json = state.to_string().replace('+', "\\u002B");
                old.row = changed.clone();
            }
            assert!(
                dof100_native_host::myth_light_fd72::authorized_physical(&snapshot, &changed, &old)
                    .unwrap()
                    .is_none(),
                "unchanged hidden/raw/nonfixed-order/unknown-field fences"
            );
        }
        let (prepared, packets, failure) =
            if dof100_native_host::account_cargo_moves::confirmed_box_request(&body) {
                let out = dof100_native_host::account_cargo_moves::execute_confirmed_boxes(
                    &store,
                    Some(&selected),
                    Some(&requested),
                    true,
                    "Town",
                    dof100_native_host::account_cargo_moves::parse_request(&body).unwrap(),
                    now,
                )
                .unwrap()
                .unwrap();
                (out.prepared, out.packets, out.publication_failure)
            } else {
                let out = execute(&store, &selected, &requested, &body, now);
                (out.prepared, out.packets, out.publication_failure)
            };
        checkpoint(&mut sql, &case["After"]);
        let rows: Vec<String> = sql
            .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
            .unwrap();
        for (actual, expected) in rows.iter().zip(case["After"]["Rows"].as_array().unwrap()) {
            let actual: CharacterRecord = serde_json::from_str(actual).unwrap();
            let expected: CharacterRecord = serde_json::from_value(expected.clone()).unwrap();
            assert_eq!(
                actual.state_json, expected.state_json,
                "all raw physical strings"
            );
        }
        let current = {
            prepared
                .as_ref()
                .map(|p| source_selected_runtime(&p.snapshot, &p.character).unwrap())
                .unwrap_or(selected.clone())
        };
        let expected_selected: CharacterRecord =
            serde_json::from_value(case["SelectedAfter"].clone()).unwrap();
        assert_eq!(
            current, expected_selected,
            "exact logical selected after source action"
        );
        let accepted = packets
            .first()
            .is_some_and(|p| p.class == 1 && p.opcode == 19 && p.body.first() == Some(&1));
        let route = if case["Custody"] == 0 {
            Route::Main
        } else {
            Route::Storage
        };
        let stop = case["Stop"].as_i64().unwrap();
        let expected = case["Frames"].as_array().unwrap();
        let mut count = 0;
        let mut emit =
            |packet: dof100_native_host::town_entry::EntryPacket| -> Result<(), StoreError> {
                if stop >= 0 && count == stop as usize {
                    return Err(StoreError::Unavailable);
                }
                let original = decode(&expected[count]);
                assert_eq!(packet.class, original[0]);
                assert_eq!(
                    packet.opcode,
                    u16::from_le_bytes([original[1], original[2]])
                );
                assert_eq!(packet.body, &original[16..]);
                assert!(!packet.compressed);
                count += 1;
                Ok(())
            };
        let actual = (|| {
            for packet in packets {
                let retained = dof100_native_host::town_entry::EntryPacket {
                    class: packet.class,
                    opcode: packet.opcode,
                    body: packet.body.clone(),
                    compressed: packet.compressed,
                };
                emit(packet)?;
                custody_replay::after_main(
                    route,
                    accepted,
                    &retained,
                    || Ok(current.clone()),
                    &mut emit,
                )?;
            }
            if let Some(e) = failure {
                return Err(e);
            }
            Ok::<(), StoreError>(())
        })();
        assert_eq!(
            count,
            expected.len(),
            "complete original prefix count at {index}"
        );
        if case["Getter"] == true {
            assert_eq!(case["Error"], "InvalidOperationException");
            assert_eq!(actual, Err(StoreError::InvalidRecord));
            getters += 1;
        } else if stop >= 0 {
            assert_eq!(case["Error"], "IOException");
            assert_eq!(actual, Err(StoreError::Unavailable));
            io_faults += 1;
        } else {
            assert!(case["Error"].is_null());
            assert_eq!(actual, Ok(()));
        }
        if case["Saved"] == true {
            saves += 1;
        }
        frame_count += count;
        checkpoint(&mut sql, &case["After"]);
    }
    assert_eq!((saves, getters, io_faults, frame_count), (10, 2, 2, 86));
    println!(
        "\nNATIVE_FD72_CUSTODY_REPLAY_SQL_PASS cases=17 saves=10 getter=2 io=2 frames=86 raw-cas=true"
    );
}
