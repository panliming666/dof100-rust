// Keep the existing private SQL/transport harness and its old ignored exact.
// This target executes only the new c1a8d2 dedicated C102 source evidence.
include!("skill_training.rs");
use dof100_native_host::creature_hatch::{self, HatchPublication, HatchScope};

#[test]
#[ignore = "new CSharp C102 hatch, original writer/defaults and actual SQL/TCP; Actions only"]
fn actual_csharp_creature_hatch_sql_and_native_tcp() {
    let path = std::env::var("CSHARP_CREATURE_HATCH_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(source["Schema"], 1);
    assert_eq!(source["SourceCommit"], "c1a8d2be81b08db83ca07f8595bc9188253f1f09");
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    // Reusing the previous resolved map is justified by actual new-source
    // equality of every egg rule and threshold, rather than by an old label.
    let catalog: Value = serde_json::from_slice(include_bytes!("../resources/native-entry/pet-hatch.json")).unwrap();
    assert_eq!(catalog["Thresholds"], source["Metadata"]["Thresholds"]);
    assert_eq!(catalog["Eggs"], source["Metadata"]["Eggs"]);
    assert_eq!(source["Metadata"]["Eggs"].as_object().unwrap().len(), 568);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 29);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_CREATURE_HATCH_DATABASE").unwrap();
    assert!(
        database.strip_prefix("dnf100_creature_hatch_rust_")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(), &database, "cn100_audit", password.clone(),
    ).unwrap()).unwrap());
    let mut sql = connect(&database, &password);
    let mut saves = 0;
    let mut error_prefixes = 0;
    for case in cases {
        let label = case["Name"].as_str().unwrap();
        let before = seed(&mut sql, &account, case);
        let mut selected = (!case["SelectedBefore"].is_null()).then(|| row(&case["SelectedBefore"]));
        let mut roster: Vec<CharacterRecord> = serde_json::from_value(case["RosterBefore"].clone()).unwrap();
        let mut snapshot = None;
        let mut accepted = Vec::new();
        if case["Fault"] == true {
            sql.query_drop("CREATE TRIGGER creature_hatch_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic Rust C102 rejected'").unwrap();
        }
        let result = creature_hatch::execute(&store, HatchScope {
            selected: selected.as_ref(), current_owner: case["CurrentOwner"].as_bool().unwrap(),
            phase: case["Phase"].as_str().unwrap(), now: case["Now"].as_i64().unwrap(), fixed_revision: None,
        }, &decode(&case["Body"])).unwrap();
        if case["Fault"] == true {
            sql.query_drop("DROP TRIGGER creature_hatch_fault").unwrap();
        }
        saves += usize::from(result.saved.is_some());
        let expected = case["Frames"].as_array().unwrap();
        let mut sent = Vec::new();
        let published = result.publish(HatchPublication {
            selected: &mut selected, owner_snapshot: &mut snapshot, roster: &mut roster, accepted: &mut accepted,
        }, |class, opcode, body| {
            expected_frame(body, &expected[sent.len()], class, opcode);
            sent.push((class, opcode));
            Ok(())
        });
        assert_eq!(published.is_err(), !case["Error"].is_null(), "source exception prefix {label}");
        assert_eq!(sent.len(), expected.len(), "all original frames {label}");
        if published.is_err() {
            assert_eq!(sent, vec![(1, 102), (0, 13)]);
            error_prefixes += 1;
        }
        assert_eq!(store.world_revision().unwrap(), case["AfterRevision"].as_i64().unwrap(), "actual commits {label}");
        assert_eq!(store.world_globals().unwrap(), case["AfterGlobals"], "all globals {label}");
        let actual = store.characters(&account.id).unwrap();
        let after: Vec<CharacterRecord> = serde_json::from_value(case["AfterRows"].clone()).unwrap();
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
        let source_roster: Vec<CharacterRecord> = serde_json::from_value(case["RosterAfter"].clone()).unwrap();
        assert_eq!(roster.len(), source_roster.len());
        for (actual, original) in roster.iter().zip(source_roster) {
            same(actual.clone(), original);
        }
        assert_eq!(json!(accepted), case["AcceptedAfter"]);
        if !case["Repeated"].is_null() {
            let result = creature_hatch::execute(&store, HatchScope {
                selected: selected.as_ref(), current_owner: true, phase: "Town",
                now: case["Now"].as_i64().unwrap(), fixed_revision: None,
            }, &decode(&case["Body"])).unwrap();
            assert!(result.saved.is_none());
            let mut repeated = Vec::new();
            result.publish(HatchPublication {
                selected: &mut selected, owner_snapshot: &mut snapshot, roster: &mut roster, accepted: &mut accepted,
            }, |class, opcode, body| {
                expected_frame(body, &case["Repeated"]["Frames"][repeated.len()], class, opcode);
                repeated.push((class, opcode)); Ok(())
            }).unwrap();
            assert_eq!(repeated, vec![(1, 102)]);
            assert_eq!(store.world_revision().unwrap(), case["Repeated"]["AfterRevision"].as_i64().unwrap());
            assert_eq!(store.characters(&account.id).unwrap(), actual, "repeat raw durable state");
        }
    }
    assert_eq!(saves, 9);
    assert_eq!(error_prefixes, 1);
    let initial = &cases[0];
    seed(&mut sql, &account, initial);
    let now = initial["Now"].as_u64().unwrap() * 1000;
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(auth.login(&serde_json::to_vec(&json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":"aabbccddee77"})).unwrap(), now).unwrap().status, 200);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(listener, store.clone(), pending,
        NativeGameConfig { public_address: Ipv4Addr::LOCALHOST, relay_port: 20181, roster_slots: 50 },
        Arc::new(Clock(now))).unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    stream.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
    let _welcome = frame(&mut stream).unwrap();
    let mut sequence = 0;
    request(&mut stream, &mut sequence, 585, &[&[0u8; 8][..], b"aabbccddee77"].concat());
    request(&mut stream, &mut sequence, 8, &[]);
    assert!(drain_to_idle(&mut stream).iter().any(|frame| frame[0] == 0 && opcode(frame) == 2));
    request(&mut stream, &mut sequence, 4, &[0, 0]);
    assert!(drain_to_idle(&mut stream).iter().any(|frame| frame[0] == 1 && opcode(frame) == 4 && frame[16] == 1));
    let revision = store.world_revision().unwrap();
    request(&mut stream, &mut sequence, 102, &decode(&initial["Body"]));
    let frames = drain_to_idle(&mut stream);
    assert_eq!(frames.len(), 3);
    for (actual, original) in frames.iter().zip(initial["Frames"].as_array().unwrap()) {
        let original = decode(original);
        assert_eq!(&actual[..3], &original[..3]);
        assert_eq!(&actual[16..], &original[16..]);
    }
    assert_eq!(store.world_revision().unwrap(), revision + 1);
    let saved = store.characters(&account.id).unwrap();
    let expected: Vec<CharacterRecord> = serde_json::from_value(initial["AfterRows"].clone()).unwrap();
    assert_eq!(saved[0].state().unwrap()["pet_inventory"], expected[0].state().unwrap()["pet_inventory"]);
    let revision = store.world_revision().unwrap();
    request(&mut stream, &mut sequence, 102, &decode(&initial["Body"]));
    let frames = drain_to_idle(&mut stream);
    assert_eq!(frames.len(), 1);
    assert_eq!(&frames[0][16..], &[0, 0, 0]);
    assert_eq!(store.world_revision().unwrap(), revision);
    assert_eq!(store.characters(&account.id).unwrap(), saved);
    sql.query_drop("CREATE TRIGGER creature_hatch_tcp_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic native C102 rejected'").unwrap();
    request(&mut stream, &mut sequence, 102, &[7, 1, 0]);
    let frames = drain_to_idle(&mut stream);
    sql.query_drop("DROP TRIGGER creature_hatch_tcp_fault").unwrap();
    assert_eq!(frames.len(), 1);
    assert_eq!(&frames[0][16..], &[0, 0, 0]);
    assert_eq!(store.world_revision().unwrap(), revision);
    assert_eq!(store.characters(&account.id).unwrap(), saved);
    request(&mut stream, &mut sequence, 7, &[]);
    assert!(drain_to_idle(&mut stream).iter().any(|frame| frame[0] == 1 && opcode(frame) == 7));
    request(&mut stream, &mut sequence, 4, &[1, 0]);
    assert!(drain_to_idle(&mut stream).iter().any(|frame| frame[0] == 1 && opcode(frame) == 4 && frame[16] == 1));
    request(&mut stream, &mut sequence, 102, &[7, 0, 0]);
    let sibling = cases.iter().find(|case| case["Name"] == "sibling-role").unwrap();
    let frames = drain_to_idle(&mut stream);
    assert_eq!(frames.len(), 3);
    for (actual, original) in frames.iter().zip(sibling["Frames"].as_array().unwrap()) {
        let original = decode(original);
        assert_eq!(&actual[..3], &original[..3]);
        assert_eq!(&actual[16..], &original[16..]);
    }
    let final_rows = store.characters(&account.id).unwrap();
    let expected: Vec<CharacterRecord> = serde_json::from_value(sibling["AfterRows"].clone()).unwrap();
    assert_eq!(final_rows[0].state().unwrap()["pet_inventory"], saved[0].state().unwrap()["pet_inventory"]);
    assert_eq!(final_rows[1].state().unwrap()["pet_inventory"], expected[1].state().unwrap()["pet_inventory"]);
    drop(stream);
    game.stop();
    println!("NATIVE_CREATURE_HATCH_SOURCE_PASS cases=29 saves=9 eggs=568 error-prefixes=1 opcode=102 tcp=hatch,repeat,sql-failure,cross-character source=c1a8d2");
}
