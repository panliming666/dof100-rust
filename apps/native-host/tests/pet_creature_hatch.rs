// Keep the existing private SQL/transport harness and its old ignored exact.
// This target executes only the new c1a8d2 dedicated C102 source evidence.
include!("skill_training.rs");
use dof100_native_host::creature_hatch::{self, HatchPublication, HatchScope};

fn drain_hatch(stream: &mut TcpStream, sequence: &mut u16, selected: bool) -> Vec<Vec<u8>> {
    // The real read-only C637 reply follows every publication from the prior
    // request; a quiet socket interval cannot prove that C4/C102 has finished.
    request(stream, sequence, 637, &[]);
    let mut frames = Vec::new();
    for _ in 0..1000 {
        let packet = frame(stream).unwrap();
        if packet[0] == 1 && opcode(&packet) == 637 {
            assert_eq!(
                &packet[16..],
                if selected {
                    &[0, 1, 0][..]
                } else {
                    &[1, 0][..]
                },
                "original C637 completion barrier"
            );
            return frames;
        }
        frames.push(packet);
    }
    panic!("missing bounded C637 completion barrier");
}

fn hatch_tcp_frames(actual: &[Vec<u8>], expected: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        actual.len(),
        expected.len(),
        "complete original frame batch"
    );
    for (actual, expected) in actual.iter().zip(expected) {
        let expected = decode(expected);
        let sequence = u16::from_le_bytes(actual[11..13].try_into().unwrap());
        let expected = encode_native_server_packet(
            MessageKey {
                class: expected[0],
                opcode: opcode(&expected),
            },
            sequence,
            &expected[16..],
            false,
        )
        .unwrap();
        assert_eq!(actual, &expected, "complete source frame on native TCP");
    }
}

#[test]
#[ignore = "new CSharp C102 hatch, original writer/defaults and actual SQL/TCP; Actions only"]
fn actual_csharp_creature_hatch_sql_and_native_tcp() {
    let path = std::env::var("CSHARP_CREATURE_HATCH_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(source["Schema"], 1);
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    // Reusing the previous resolved map is justified by actual new-source
    // equality of every egg rule and threshold, rather than by an old label.
    let catalog: Value =
        serde_json::from_slice(include_bytes!("../resources/native-entry/pet-hatch.json")).unwrap();
    assert_eq!(catalog["Thresholds"], source["Metadata"]["Thresholds"]);
    assert_eq!(catalog["Eggs"], source["Metadata"]["Eggs"]);
    assert_eq!(source["Metadata"]["Eggs"].as_object().unwrap().len(), 568);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 30);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_CREATURE_HATCH_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_creature_hatch_rust_")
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
    let mut error_prefixes = 0;
    for (index, case) in cases.iter().enumerate() {
        println!("FIXTURE_CHECKPOINT creature_hatch_case index={index}");
        let label = case["Name"].as_str().unwrap();
        let before = seed(&mut sql, &account, case);
        let mut selected =
            (!case["SelectedBefore"].is_null()).then(|| row(&case["SelectedBefore"]));
        let mut roster: Vec<CharacterRecord> =
            serde_json::from_value(case["RosterBefore"].clone()).unwrap();
        let mut snapshot = None;
        let mut accepted = Vec::new();
        if case["Fault"] == true {
            sql.query_drop("CREATE TRIGGER creature_hatch_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic Rust C102 rejected'").unwrap();
        }
        let result = creature_hatch::execute(
            &store,
            HatchScope {
                selected: selected.as_ref(),
                current_owner: case["CurrentOwner"].as_bool().unwrap(),
                phase: case["Phase"].as_str().unwrap(),
                now: case["Now"].as_i64().unwrap(),
                fixed_revision: case["FixedRevision"].as_i64(),
            },
            &decode(&case["Body"]),
        )
        .unwrap();
        if case["Fault"] == true {
            sql.query_drop("DROP TRIGGER creature_hatch_fault").unwrap();
        }
        saves += usize::from(result.saved.is_some());
        let expected = case["Frames"].as_array().unwrap();
        let mut sent = Vec::new();
        let published = result.publish(
            HatchPublication {
                selected: &mut selected,
                owner_snapshot: &mut snapshot,
                roster: &mut roster,
                accepted: &mut accepted,
            },
            |class, opcode, body| {
                expected_frame(body, &expected[sent.len()], class, opcode);
                sent.push((class, opcode));
                Ok(())
            },
        );
        assert_eq!(
            published.is_err(),
            !case["Error"].is_null(),
            "source exception prefix {label}"
        );
        assert_eq!(sent.len(), expected.len(), "all original frames {label}");
        if published.is_err() {
            assert_eq!(sent, vec![(1, 102), (0, 13)]);
            error_prefixes += 1;
        }
        assert_eq!(
            store.world_revision().unwrap(),
            case["AfterRevision"].as_i64().unwrap(),
            "actual commits {label}"
        );
        assert_eq!(
            store.world_globals().unwrap(),
            case["AfterGlobals"],
            "all globals {label}"
        );
        let actual = store.characters(&account.id).unwrap();
        let after: Vec<CharacterRecord> =
            serde_json::from_value(case["AfterRows"].clone()).unwrap();
        assert_eq!(actual.len(), after.len());
        for (actual, original) in actual.iter().zip(after) {
            same(actual.clone(), original);
        }
        if case["BeforeRevision"] == case["AfterRevision"] {
            assert_eq!(actual, before, "raw rejected state {label}");
        }
        if let Some(selected) = selected.as_ref() {
            same(selected.clone(), row(&case["SelectedAfter"]));
        } else {
            assert!(case["SelectedAfter"].is_null());
        }
        let source_roster: Vec<CharacterRecord> =
            serde_json::from_value(case["RosterAfter"].clone()).unwrap();
        assert_eq!(roster.len(), source_roster.len());
        for (actual, original) in roster.iter().zip(source_roster) {
            same(actual.clone(), original);
        }
        assert_eq!(json!(accepted), case["AcceptedAfter"]);
        if !case["Repeated"].is_null() {
            let result = creature_hatch::execute(
                &store,
                HatchScope {
                    selected: selected.as_ref(),
                    current_owner: true,
                    phase: "Town",
                    now: case["Now"].as_i64().unwrap(),
                    fixed_revision: case["FixedRevision"].as_i64(),
                },
                &decode(&case["Body"]),
            )
            .unwrap();
            assert!(result.saved.is_none());
            let mut repeated = Vec::new();
            result
                .publish(
                    HatchPublication {
                        selected: &mut selected,
                        owner_snapshot: &mut snapshot,
                        roster: &mut roster,
                        accepted: &mut accepted,
                    },
                    |class, opcode, body| {
                        expected_frame(
                            body,
                            &case["Repeated"]["Frames"][repeated.len()],
                            class,
                            opcode,
                        );
                        repeated.push((class, opcode));
                        Ok(())
                    },
                )
                .unwrap();
            assert_eq!(repeated, vec![(1, 102)]);
            assert_eq!(
                store.world_revision().unwrap(),
                case["Repeated"]["AfterRevision"].as_i64().unwrap()
            );
            assert_eq!(
                store.characters(&account.id).unwrap(),
                actual,
                "repeat raw durable state"
            );
        }
        if !case["Followup"].is_null() {
            let followup = &case["Followup"];
            let current = store.account_snapshot(&account.id).unwrap();
            let selected_authority = selected.as_ref().map(|row| {
                dof100_native_host::selection_session::RequestedRoster {
                    row: row.clone(),
                    fixed_revision: case["FixedRevision"].as_i64(),
                }
            });
            assert_eq!(
                current.revision,
                followup["BeforeRevision"].as_i64().unwrap()
            );
            let result = skill_training::execute_reset_scoped(
                &store,
                skill_training::ResetScope {
                    row: selected.as_ref(),
                    account: Some(&account.id),
                    phase: "Town",
                    body: &decode(&followup["Body"]),
                    now: case["Now"].as_i64().unwrap(),
                    authority: selected_authority.as_ref(),
                },
            )
            .unwrap();
            assert!(result.saved.is_some(), "original reset saves after C102");
            let mut reset_frames = Vec::new();
            result
                .publish_reset(
                    &store,
                    &mut selected,
                    &mut snapshot,
                    &mut roster,
                    case["Now"].as_i64().unwrap(),
                    |class, opcode, body| {
                        expected_frame(
                            body,
                            &followup["Frames"][reset_frames.len()],
                            class,
                            opcode,
                        );
                        reset_frames.push((class, opcode));
                        Ok(())
                    },
                )
                .unwrap();
            assert_eq!(reset_frames, vec![(0, 19), (1, 483)]);
            assert_eq!(
                store.world_revision().unwrap(),
                followup["AfterRevision"].as_i64().unwrap()
            );
            assert_eq!(store.world_globals().unwrap(), followup["AfterGlobals"]);
            let expected: Vec<CharacterRecord> =
                serde_json::from_value(followup["AfterRows"].clone()).unwrap();
            let actual = store.characters(&account.id).unwrap();
            assert_eq!(actual.len(), expected.len());
            for (actual, expected) in actual.iter().zip(expected) {
                same(actual.clone(), expected);
            }
            // The old reset publisher adopts physical rows; compare its
            // selected runtime view with the original logical source row.
            let selected_view = dof100_native_host::selection_switch::source_selected_runtime(
                snapshot.as_ref().unwrap(),
                selected.as_ref().unwrap(),
            )
            .unwrap();
            same(selected_view, row(&followup["SelectedAfter"]));
            let expected_roster: Vec<CharacterRecord> =
                serde_json::from_value(followup["RosterAfter"].clone()).unwrap();
            assert_eq!(roster.len(), expected_roster.len());
            for (actual, expected) in roster.iter().zip(expected_roster) {
                let actual = dof100_native_host::selection_switch::source_selected_runtime(
                    snapshot.as_ref().unwrap(),
                    actual,
                )
                .unwrap();
                same(actual, expected);
            }
            assert_eq!(json!(accepted), followup["AcceptedAfter"]);
        }
    }
    assert_eq!(saves, 10);
    assert_eq!(error_prefixes, 1);
    let publication_cases = source["PublicationCases"].as_array().unwrap();
    assert_eq!(publication_cases.len(), 6);
    for (index, case) in publication_cases.iter().enumerate() {
        println!("FIXTURE_CHECKPOINT creature_hatch_publication index={index}");
        let before = seed(&mut sql, &account, case);
        let mut selected = Some(row(&case["SelectedBefore"]));
        let mut roster = before.clone();
        let mut snapshot = None;
        let mut accepted = Vec::new();
        let result = creature_hatch::execute(
            &store,
            HatchScope {
                selected: selected.as_ref(),
                current_owner: true,
                phase: "Town",
                now: case["Now"].as_i64().unwrap(),
                fixed_revision: case["FixedRevision"].as_i64(),
            },
            &decode(&case["Body"]),
        )
        .unwrap();
        assert!(result.saved.is_some());
        let fail_at = case["FailAt"].as_u64().unwrap() as usize;
        let mut attempts = 0;
        let mut sent = 0;
        let published = result.publish_native(
            HatchPublication {
                selected: &mut selected,
                owner_snapshot: &mut snapshot,
                roster: &mut roster,
                accepted: &mut accepted,
            },
            |class, opcode, body| {
                let original = &case["Attempts"][attempts];
                expected_frame(body, &original["Frame"], class, opcode);
                let expected_rows: Vec<CharacterRecord> =
                    serde_json::from_value(original["Rows"].clone()).unwrap();
                let actual = store.characters(&account.id).unwrap();
                assert_eq!(actual.len(), expected_rows.len());
                for (actual, expected) in actual.iter().zip(expected_rows) {
                    same(actual.clone(), expected);
                }
                assert_eq!(store.world_globals().unwrap(), original["Globals"]);
                assert_eq!(
                    store.world_revision().unwrap(),
                    original["Revision"].as_i64().unwrap()
                );
                attempts += 1;
                if attempts == fail_at {
                    return Err(io::Error::other("fixture hatch publication failure"));
                }
                expected_frame(body, &case["Frames"][sent], class, opcode);
                sent += 1;
                Ok(())
            },
        );
        assert!(published.is_err());
        assert_eq!(case["TransportFailed"], true);
        assert_eq!(attempts, fail_at);
        assert_eq!(sent, fail_at - 1);
        assert_eq!(sent, case["Frames"].as_array().unwrap().len());
        assert_eq!(
            store.world_revision().unwrap(),
            case["AfterRevision"].as_i64().unwrap()
        );
        assert_eq!(store.world_globals().unwrap(), case["AfterGlobals"]);
        let actual = store.characters(&account.id).unwrap();
        assert_eq!(selected.as_ref(), Some(&actual[0]));
        assert_eq!(roster[0], actual[0]);
        assert_eq!(roster[1], before[1]);
        let expected_rows: Vec<CharacterRecord> =
            serde_json::from_value(case["AfterRows"].clone()).unwrap();
        assert_eq!(actual.len(), expected_rows.len());
        for (actual, expected) in actual.iter().zip(expected_rows) {
            same(actual.clone(), expected);
        }
        let logical = dof100_native_host::selection_switch::source_selected_runtime(
            snapshot.as_ref().unwrap(),
            selected.as_ref().unwrap(),
        )
        .unwrap();
        same(logical, row(&case["SelectedAfter"]));
        assert_eq!(json!(accepted), case["AcceptedAfter"]);
    }
    // The production publisher adopts physical rows even though the source
    // session and packet views include the positive account-fixed pool.
    for name in ["positive-fixed-pool", "null-name-after-ack-bag"] {
        let case = cases.iter().find(|case| case["Name"] == name).unwrap();
        let before = seed(&mut sql, &account, case);
        let mut selected = Some(row(&case["SelectedBefore"]));
        let mut roster = before.clone();
        let mut snapshot = None;
        let mut accepted = Vec::new();
        let result = creature_hatch::execute(
            &store,
            HatchScope {
                selected: selected.as_ref(),
                current_owner: true,
                phase: "Town",
                now: case["Now"].as_i64().unwrap(),
                fixed_revision: case["FixedRevision"].as_i64(),
            },
            &decode(&case["Body"]),
        )
        .unwrap();
        assert!(result.saved.is_some());
        let mut sent = Vec::new();
        let published = result.publish_native(
            HatchPublication {
                selected: &mut selected,
                owner_snapshot: &mut snapshot,
                roster: &mut roster,
                accepted: &mut accepted,
            },
            |class, opcode, body| {
                expected_frame(body, &case["Frames"][sent.len()], class, opcode);
                sent.push((class, opcode));
                Ok(())
            },
        );
        assert_eq!(published.is_err(), !case["Error"].is_null());
        assert_eq!(sent.len(), case["Frames"].as_array().unwrap().len());
        let actual = store.characters(&account.id).unwrap();
        assert_eq!(
            selected.as_ref(),
            Some(&actual[0]),
            "physical native Selected"
        );
        assert_eq!(
            roster[0], actual[0],
            "only the selected cache row is adopted"
        );
        assert_eq!(roster[1], before[1], "sibling raw cache remains unchanged");
        assert_eq!(snapshot.as_ref().unwrap().characters, actual);
        assert_eq!(json!(accepted), case["AcceptedAfter"]);
        if name == "null-name-after-ack-bag" {
            assert_eq!(sent, vec![(1, 102), (0, 13)]);
            assert_eq!(
                store.world_revision().unwrap(),
                case["AfterRevision"].as_i64().unwrap()
            );
        } else {
            assert_eq!(sent, vec![(1, 102), (0, 13), (0, 105)]);
            assert_ne!(
                selected.as_ref().unwrap().state().unwrap()["inventory"],
                row(&case["SelectedAfter"]).state().unwrap()["inventory"],
                "source logical pool is distinct from native physical Selected"
            );
        }
    }
    for (index, name) in ["plain", "positive-fixed-pool"].iter().enumerate() {
        println!("FIXTURE_CHECKPOINT creature_hatch_tcp index={index}");
        let initial = cases.iter().find(|case| case["Name"] == *name).unwrap();
        seed(&mut sql, &account, initial);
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
            drain_hatch(&mut stream, &mut sequence, false)
                .iter()
                .any(|frame| frame[0] == 0 && opcode(frame) == 2)
        );
        request(&mut stream, &mut sequence, 102, &decode(&initial["Body"]));
        let frames = drain_hatch(&mut stream, &mut sequence, false);
        assert_eq!(frames.len(), 1);
        assert_eq!(
            (frames[0][0], opcode(&frames[0]), &frames[0][16..]),
            (1, 102, &[0, 0, 0][..])
        );
        request(&mut stream, &mut sequence, 4, &[0, 0]);
        assert!(
            drain_hatch(&mut stream, &mut sequence, true)
                .iter()
                .any(|frame| frame[0] == 1 && opcode(frame) == 4 && frame[16] == 1)
        );
        let revision = store.world_revision().unwrap();
        request(&mut stream, &mut sequence, 102, &decode(&initial["Body"]));
        let frames = drain_hatch(&mut stream, &mut sequence, true);
        assert_eq!(frames.len(), 3);
        hatch_tcp_frames(&frames, &initial["Frames"]);
        assert_eq!(store.world_revision().unwrap(), revision + 1);
        let saved = store.characters(&account.id).unwrap();
        let expected: Vec<CharacterRecord> =
            serde_json::from_value(initial["AfterRows"].clone()).unwrap();
        assert_eq!(
            saved[0].state().unwrap()["pet_inventory"],
            expected[0].state().unwrap()["pet_inventory"]
        );
        let revision = store.world_revision().unwrap();
        request(&mut stream, &mut sequence, 102, &decode(&initial["Body"]));
        let frames = drain_hatch(&mut stream, &mut sequence, true);
        hatch_tcp_frames(&frames, &initial["Repeated"]["Frames"]);
        assert_eq!(frames.len(), 1);
        assert_eq!(&frames[0][16..], &[0, 0, 0]);
        assert_eq!(store.world_revision().unwrap(), revision);
        assert_eq!(store.characters(&account.id).unwrap(), saved);
        sql.query_drop("CREATE TRIGGER creature_hatch_tcp_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic native C102 rejected'").unwrap();
        request(&mut stream, &mut sequence, 102, &[7, 1, 0]);
        let frames = drain_hatch(&mut stream, &mut sequence, true);
        sql.query_drop("DROP TRIGGER creature_hatch_tcp_fault")
            .unwrap();
        assert_eq!(frames.len(), 1);
        assert_eq!(
            (frames[0][0], opcode(&frames[0]), &frames[0][16..]),
            (1, 102, &[0, 0, 0][..])
        );
        assert_eq!(store.world_revision().unwrap(), revision);
        assert_eq!(store.characters(&account.id).unwrap(), saved);
        let followup = &initial["Followup"];
        let revision = store.world_revision().unwrap();
        request(&mut stream, &mut sequence, 483, &decode(&followup["Body"]));
        let frames = drain_hatch(&mut stream, &mut sequence, true);
        hatch_tcp_frames(&frames, &followup["Frames"]);
        let reset_writes = followup["AfterRevision"].as_i64().unwrap()
            - followup["BeforeRevision"].as_i64().unwrap();
        assert_eq!(
            store.world_revision().unwrap(),
            revision + reset_writes,
            "source independent reset save after native C102"
        );
        let reset = store.characters(&account.id).unwrap();
        assert_eq!(
            reset[0].state().unwrap()["pet_inventory"],
            saved[0].state().unwrap()["pet_inventory"]
        );
        request(&mut stream, &mut sequence, 7, &[]);
        assert!(
            drain_hatch(&mut stream, &mut sequence, false)
                .iter()
                .any(|frame| frame[0] == 1 && opcode(frame) == 7)
        );
        request(&mut stream, &mut sequence, 4, &[1, 0]);
        assert!(
            drain_hatch(&mut stream, &mut sequence, true)
                .iter()
                .any(|frame| frame[0] == 1 && opcode(frame) == 4 && frame[16] == 1)
        );
        request(&mut stream, &mut sequence, 102, &[7, 0, 0]);
        let sibling = cases
            .iter()
            .find(|case| case["Name"] == "sibling-role")
            .unwrap();
        let frames = drain_hatch(&mut stream, &mut sequence, true);
        assert_eq!(frames.len(), 3);
        hatch_tcp_frames(&frames, &sibling["Frames"]);
        let final_rows = store.characters(&account.id).unwrap();
        let expected: Vec<CharacterRecord> =
            serde_json::from_value(sibling["AfterRows"].clone()).unwrap();
        assert_eq!(
            final_rows[0].state().unwrap()["pet_inventory"],
            saved[0].state().unwrap()["pet_inventory"]
        );
        assert_eq!(
            final_rows[1].state().unwrap()["pet_inventory"],
            expected[1].state().unwrap()["pet_inventory"]
        );
        if *name == "positive-fixed-pool" {
            let snapshot = store.account_snapshot(&account.id).unwrap();
            assert_eq!(
                snapshot.globals["AccountFixedMaterials"][&account.id]["Counts"][0],
                23
            );
            for physical in &snapshot.characters {
                assert!(
                    !physical.state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|item| item[1] == 3033),
                    "fixed materials remain absent from every physical role"
                );
            }
        }
        drop(stream);
        game.stop();
    }
    println!(
        "NATIVE_CREATURE_HATCH_SOURCE_PASS cases=30 publications=6 saves=10 eggs=568 error-prefixes=1 opcode=102 tcp=hatch,repeat,sql-failure,reset483,cross-character,positive-fixed source=c1a8d2"
    );
}
