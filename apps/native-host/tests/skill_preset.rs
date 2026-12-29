// Reuse the existing isolated SQL and native transport harness. Its original
// 68d38 test remains ignored; this target invokes only the new c1a8d2 exact.
include!("skill_training.rs");

#[test]
fn preset_clamps_only_the_requested_direction_and_keeps_single_edits_strict() {
    use skill_training::planned_rank;
    assert_eq!(planned_rank(7, 255, true, 7, 10, false), None);
    assert_eq!(planned_rank(7, 255, true, 7, 10, true), Some(7));
    assert_eq!(planned_rank(9, 255, true, 7, 10, true), Some(7));
    assert_eq!(planned_rank(0, 255, true, 7, 10, true), Some(0));
    assert_eq!(planned_rank(7, 255, false, 7, 10, false), None);
    assert_eq!(planned_rank(7, 255, false, 7, 10, true), Some(10));
    assert_eq!(planned_rank(12, 1, false, 7, 10, true), Some(12));
    assert_eq!(planned_rank(7, 1, false, 7, 10, true), Some(8));
}

fn preset_seed(sql: &mut Conn, account: &AccountRecord, case: &Value) {
    let mut input = case.clone();
    input["BeforeRows"] = json!([case["PhysicalBefore"].clone()]);
    seed(sql, account, &input);
}

fn preset_barrier(
    stream: &mut TcpStream,
    sequence: &mut u16,
    selected: bool,
    checkpoint: &str,
) -> Vec<Vec<u8>> {
    // C4 ACK can precede later SQL/appearance output. A quiet interval does
    // not prove completion; the real C637 reply follows the prior command.
    request(stream, sequence, 637, &[]);
    let mut frames = Vec::new();
    for _ in 0..1000 {
        let packet = frame(stream).expect("bounded native C637 frame");
        if packet[0] == 1 && opcode(&packet) == 637 {
            assert_eq!(
                &packet[16..],
                if selected {
                    &[0, 1, 0][..]
                } else {
                    &[1, 0][..]
                },
                "original C637 completion ACK checkpoint={checkpoint}"
            );
            println!(
                "FIXTURE_CHECKPOINT skill_preset_{checkpoint} index={}",
                frames.len()
            );
            return frames;
        }
        frames.push(packet);
    }
    panic!("bounded native C637 completion missing checkpoint={checkpoint}");
}

#[test]
#[ignore = "new CSharp dev multi-skill presets, isolated MySQL and native TCP; Actions only"]
fn actual_csharp_skill_presets_sql_and_native_tcp() {
    let path = std::env::var("CSHARP_SKILL_PRESET_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(source["Schema"], 1);
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let ranks = source["Ranks"].as_array().unwrap();
    assert_eq!(ranks.len(), 1008);
    for rank in ranks {
        assert_eq!(
            skill_training::planned_rank(
                rank["Current"].as_i64().unwrap() as i32,
                rank["Requested"].as_i64().unwrap() as i32,
                rank["Refund"].as_bool().unwrap(),
                rank["Floor"].as_i64().unwrap() as i32,
                rank["Cap"].as_i64().unwrap() as i32,
                rank["Batch"].as_bool().unwrap(),
            ),
            rank["Target"].as_i64().map(|rank| rank as i32),
            "original PlannedRank {rank}"
        );
    }
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 12);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_SKILL_PRESET_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_skill_preset_rust_")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                "cn100_audit",
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let mut sql = connect(&database, &password);
    let mut saves = 0;
    for case in cases {
        let label = case["Name"].as_str().unwrap();
        preset_seed(&mut sql, &account, case);
        let mut selected = Some(row(&case["SelectedBefore"]));
        let mut roster = vec![selected.as_ref().unwrap().clone()];
        let mut snapshot = None;
        let before = store.characters(&account.id).unwrap();
        if case["Fault"] == true {
            sql.query_drop("CREATE TRIGGER skill_preset_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic Rust preset rejected'").unwrap();
        }
        let result = skill_training::execute(
            &store,
            selected.as_ref(),
            Some(&account.id),
            "Town",
            &decode(&case["Body"]),
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        if case["Fault"] == true {
            sql.query_drop("DROP TRIGGER skill_preset_fault").unwrap();
        }
        let frames = case["Frames"].as_array().unwrap();
        let mut sent = Vec::new();
        result
            .publish_training(
                skill_training::TrainingPublication {
                    store: &store,
                    selected: &mut selected,
                    owner_snapshot: &mut snapshot,
                    roster: &mut roster,
                    account: Some(&account.id),
                    now: case["Now"].as_i64().unwrap(),
                },
                |class, opcode, body| {
                    expected_frame(body, &frames[sent.len()], class, opcode);
                    sent.push((class, opcode));
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(sent, vec![(1, 29), (0, 19)]);
        assert_eq!(
            store.world_revision().unwrap(),
            case["AfterRevision"].as_i64().unwrap(),
            "{label}"
        );
        assert_eq!(
            store.world_globals().unwrap(),
            case["AfterGlobals"],
            "{label}"
        );
        same(
            store.characters(&account.id).unwrap().remove(0),
            row(&case["PhysicalAfter"]),
        );
        same(
            selected.as_ref().unwrap().clone(),
            row(&case["SelectedAfter"]),
        );
        if case["BeforeRevision"] == case["AfterRevision"] {
            assert_eq!(
                store.characters(&account.id).unwrap(),
                before,
                "raw failed preset {label}"
            );
        } else {
            saves += 1;
        }
        if !case["Repeated"].is_null() {
            let repeated = skill_training::execute(
                &store,
                selected.as_ref(),
                Some(&account.id),
                "Town",
                &decode(&case["Body"]),
                case["Now"].as_i64().unwrap(),
            )
            .unwrap();
            let mut sent = Vec::new();
            repeated
                .publish_training(
                    skill_training::TrainingPublication {
                        store: &store,
                        selected: &mut selected,
                        owner_snapshot: &mut snapshot,
                        roster: &mut roster,
                        account: Some(&account.id),
                        now: case["Now"].as_i64().unwrap(),
                    },
                    |class, opcode, body| {
                        expected_frame(
                            body,
                            &case["Repeated"]["Frames"][sent.len()],
                            class,
                            opcode,
                        );
                        sent.push((class, opcode));
                        Ok(())
                    },
                )
                .unwrap();
            assert_eq!(sent, vec![(1, 29), (0, 19)]);
            assert_eq!(
                store.world_revision().unwrap(),
                case["Repeated"]["AfterRevision"].as_i64().unwrap()
            );
            assert_eq!(
                store.world_globals().unwrap(),
                case["Repeated"]["AfterGlobals"]
            );
            same(
                store.characters(&account.id).unwrap().remove(0),
                row(&case["Repeated"]["PhysicalAfter"]),
            );
        }
    }
    assert_eq!(saves, 4);
    let initial = &cases[0];
    preset_seed(&mut sql, &account, initial);
    let now = initial["Now"].as_u64().unwrap() * 1000;
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(auth.login(&serde_json::to_vec(&json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":"aabbccddee77"})).unwrap(), now).unwrap().status, 200);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(Clock(now)),
    )
    .unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let _welcome = frame(&mut stream).unwrap();
    let mut sequence = 0;
    request(
        &mut stream,
        &mut sequence,
        585,
        &[&[0u8; 8][..], b"aabbccddee77"].concat(),
    );
    request(&mut stream, &mut sequence, 8, &[]);
    assert!(
        preset_barrier(&mut stream, &mut sequence, false, "roster")
            .iter()
            .any(|frame| frame[0] == 0 && opcode(frame) == 2)
    );
    request(&mut stream, &mut sequence, 4, &[0, 0]);
    assert!(
        preset_barrier(&mut stream, &mut sequence, true, "selection")
            .iter()
            .any(|frame| frame[0] == 1 && opcode(frame) == 4 && frame[16] == 1)
    );
    for (attempt, expected) in [initial, &initial["Repeated"]].into_iter().enumerate() {
        let revision = store.world_revision().unwrap();
        request(&mut stream, &mut sequence, 29, &decode(&initial["Body"]));
        let frames = preset_barrier(
            &mut stream,
            &mut sequence,
            true,
            if attempt == 0 { "training" } else { "repeat" },
        );
        assert_eq!(frames.len(), 2);
        for (actual, original) in frames.iter().zip(expected["Frames"].as_array().unwrap()) {
            let original = decode(original);
            assert_eq!(&actual[..3], &original[..3]);
            assert_eq!(&actual[16..], &original[16..]);
        }
        assert_eq!(
            store.world_revision().unwrap(),
            revision + 1,
            "C29 deltas train again rather than deduplicate"
        );
        let actual = store
            .characters(&account.id)
            .unwrap()
            .remove(0)
            .state()
            .unwrap();
        let original = row(&expected["PhysicalAfter"]).state().unwrap();
        assert_eq!(actual["skills"], original["skills"]);
        assert_eq!(actual["sp_spent"], original["sp_spent"]);
    }
    let saved = store.characters(&account.id).unwrap().remove(0);
    let revision = store.world_revision().unwrap();
    let single = cases
        .iter()
        .find(|case| case["Name"] == "single-cap-still-rejected")
        .unwrap();
    request(&mut stream, &mut sequence, 29, &decode(&single["Body"]));
    let rejected = preset_barrier(&mut stream, &mut sequence, true, "single_rejected");
    assert_eq!(rejected.len(), 2);
    assert_eq!(&rejected[0][16..], &[0, 217, 0]);
    assert_eq!(
        &rejected[1][16..],
        &decode(&initial["Repeated"]["Frames"][1])[16..]
    );
    assert_eq!(store.world_revision().unwrap(), revision);
    assert_eq!(store.characters(&account.id).unwrap()[0], saved);
    sql.query_drop("CREATE TRIGGER skill_preset_tcp_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic native preset rejected'").unwrap();
    request(&mut stream, &mut sequence, 29, &decode(&initial["Body"]));
    let rejected = preset_barrier(&mut stream, &mut sequence, true, "save_rejected");
    sql.query_drop("DROP TRIGGER skill_preset_tcp_fault")
        .unwrap();
    assert_eq!(rejected.len(), 2);
    assert_eq!(&rejected[0][16..], &[0, 217, 0]);
    assert_eq!(
        &rejected[1][16..],
        &decode(&initial["Repeated"]["Frames"][1])[16..]
    );
    assert_eq!(store.world_revision().unwrap(), revision);
    assert_eq!(store.characters(&account.id).unwrap()[0], saved);
    drop(stream);
    game.stop();
    println!(
        "NATIVE_SKILL_PRESET_SOURCE_PASS cases=12 ranks=1008 saves={saves} opcode=29 tcp=clamp,repeat,single-reject,sql-failure source=c1a8d2"
    );
}
