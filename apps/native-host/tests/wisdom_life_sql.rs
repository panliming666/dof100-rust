include!("aurora_rules.rs");
#[path = "support/wisdom_runtime.rs"]
mod wisdom_runtime;
use dof100_native_host::wisdom_pillar::{life, session::State};

fn runtime_equal(actual: &dof100_native_host::room_loading::RoomRuntime, value: &Value) {
    wisdom_runtime::compare(actual, value);
    assert_eq!(actual.player_dead, value["PlayerDead"].as_bool().unwrap());
    assert_eq!(
        actual.paid_revival_entry_ticks,
        value["PaidRevivalEntryTicks"].as_i64().unwrap()
    );
    assert_eq!(
        actual.dungeon_entered_at_ticks,
        value["DungeonEnteredAtTicks"].as_i64().unwrap()
    );
    assert_eq!(
        serde_json::to_value(&actual.potion_ready_at).unwrap(),
        value["PotionReadyAt"]
    );
}
#[test]
#[ignore = "actual fd72 paid Wisdom entry/death/coin revival/second paid entry"]
fn actual_fd72_wisdom_life_original_sql() {
    let path = std::env::var("CSHARP_WISDOM_FLOW_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["LifeFlow"], true);
    let io_mode = source["LifePublication"] == true;
    let fault_mode = source["LifeFaults"] == true;
    let positive = source["LifePositive"] == true;
    let families = source["WisdomFlow"]["Families"].as_array().unwrap();
    assert_eq!(
        families.len(),
        if positive {
            2
        } else if io_mode {
            5
        } else {
            3
        }
    );
    let database = std::env::var("RUST_WISDOM_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_wisdom_rust_")
            .is_some_and(|s| s.len() == 23 && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_WISDOM_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_wisdom_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = NativeMysqlStore::initialize_empty(
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &user,
            password.clone(),
        )
        .unwrap(),
    )
    .unwrap();
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&database))
            .user(Some(&user))
            .pass(Some(password)),
    )
    .unwrap();
    let mut commands = 0;
    let mut saves = 0;
    let mut notifications = 0;
    for family in families {
        for case in family["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["Opcode"] == 40 || c["Opcode"] == 41)
        {
            seed(&mut sql, &case["Before"]);
            let selected = row(&case["Row"]);
            let snapshot = store.account_snapshot(&selected.account_id).unwrap();
            if positive {
                assert_eq!(case["RawMatchesCurrent"], true);
                let physical = snapshot
                    .characters
                    .iter()
                    .find(|r| r.id == selected.id)
                    .unwrap();
                assert_eq!(
                    dof100_native_host::selection_switch::source_selected_runtime(
                        &snapshot, physical
                    )
                    .unwrap(),
                    selected
                );
                assert!(
                    selected.state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|r| r[0] == 363 && r[1] == 3033 && r[2] == 23)
                );
                assert!(
                    !physical.state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|r| r[1] == 3033)
                );
                assert_eq!(
                    snapshot.globals["AccountFixedMaterials"][selected.account_id.as_str()]["Counts"]
                        [0],
                    23
                );
            }
            let fault = family["LifeFault"]
                .as_u64()
                .filter(|_| case["Name"] == "life-store-fault");
            if let Some(index @ 0..=1) = fault {
                let trigger = if index == 0 {
                    format!(
                        "BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated wisdom life role'; END IF; END",
                        selected.id
                    )
                } else {
                    "AFTER UPDATE ON cn100_world FOR EACH ROW BEGIN IF NEW.revision<>OLD.revision THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated wisdom life world'; END IF; END".to_owned()
                };
                sql.query_drop(format!("CREATE TRIGGER wisdom_life_fault {trigger}"))
                    .unwrap();
            }
            if fault == Some(2) {
                assert_eq!(case["RawMatchesCurrent"], false);
                assert!(
                    !dof100_native_host::ordinary3_card_session::selected_matches_current(
                        &snapshot, &selected
                    )
                    .unwrap()
                );
            }
            let state = State {
                snapshot,
                selected,
                runtime: wisdom_runtime::read(&case["RuntimeBefore"]),
            };
            let body = decode(&case["Body"]);
            let expected = case["Published"].as_array().unwrap();
            let mut delivered = 0;
            let result = life::execute(
                &store,
                state,
                case["Opcode"].as_u64().unwrap() as u16,
                &body,
                true,
                case["Now"].as_i64().unwrap(),
                |publication| {
                    if case["Name"] == "life-publication"
                        && delivered as u64 >= family["LifeStop"].as_u64().unwrap()
                    {
                        return Err(dof100_native_host::store::StoreError::Unavailable);
                    }
                    let expected = &expected[delivered];
                    let frame = decode(&expected["Frame"]);
                    let packet = publication.packet;
                    assert_eq!(
                        (packet.class, packet.opcode),
                        (
                            frame[0],
                            u16::from_le_bytes(frame[1..3].try_into().unwrap())
                        )
                    );
                    assert!(!packet.compressed);
                    assert_eq!(
                        packet.body,
                        frame[16..],
                        "original life packet case={} frame={delivered}",
                        case["Name"]
                    );
                    compare(
                        &mut sql,
                        &expected["State"]["Sql"],
                        "original life per-frame physical/world",
                    );
                    assert_eq!(
                        publication.state.selected,
                        row(&expected["State"]["Selected"])
                    );
                    runtime_equal(&publication.state.runtime, &expected["State"]["Runtime"]);
                    if packet.opcode == 32 {
                        notifications += 1;
                    }
                    delivered += 1;
                    Ok(())
                },
            );
            if fault.is_some_and(|f| f < 2) {
                sql.query_drop("DROP TRIGGER wisdom_life_fault").unwrap();
            }
            assert_eq!(
                result.error.is_some(),
                !case["Error"].is_null(),
                "case={} native={:?}",
                case["Name"],
                result.error
            );
            assert_eq!(
                result.transport_failed,
                case["RuntimeAfter"]["TransportFailed"].as_bool().unwrap()
            );
            assert_eq!(result.caught_save, fault.is_some_and(|f| f < 2));
            assert_eq!(delivered, expected.len());
            assert_eq!(result.state.selected, row(&case["SelectedAfter"]));
            runtime_equal(&result.state.runtime, &case["RuntimeAfter"]);
            compare(
                &mut sql,
                &case["After"],
                "original life final physical/world",
            );
            let delta = case["After"]["Revision"].as_u64().unwrap()
                - case["Before"]["Revision"].as_u64().unwrap();
            assert_eq!(u64::from(result.saved), delta, "original exact save count");
            saves += usize::from(result.saved);
            commands += 1;
        }
    }
    if positive {
        assert_eq!((commands, saves, notifications), (18, 2, 6));
        println!(
            "NATIVE_FD72_WISDOM_LIFE_POSITIVE_SQL_PASS families=2 commands=18 pool23=true full-raw-state=true repeat-zero-write=true"
        );
        return;
    }
    if io_mode {
        assert_eq!((commands, saves, notifications), (19, 4, 6));
        println!(
            "NATIVE_FD72_WISDOM_LIFE_IO_PASS families=5 commands=19 caught32=true committed-prefix=true full-frames=true full-state=true"
        );
        return;
    }
    if fault_mode {
        assert_eq!((commands, saves, notifications), (15, 2, 5));
        println!(
            "NATIVE_FD72_WISDOM_LIFE_FAULT_PASS families=3 commands=15 raw-cas=true real-rollback=true retry-once=true"
        );
        return;
    }
    assert_eq!((commands, saves, notifications), (27, 2, 8));
    println!(
        "NATIVE_FD72_WISDOM_LIFE_SQL_PASS families=3 commands=27 saves=2 full-frames=true full-state=true canonical-coins=true"
    );
}
