// Actual original initial controlled source owner→native first C1449→actual
// visible C31 faction→actual legal C36 public region→C33/C34. Never import the
// original post-skip or faction snapshot as native authority.
include!("manual_past_skip_tcp.rs");

fn faction_case<'a>(source: &'a Value, label: &str) -> &'a Value {
    source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["Label"] == label)
        .unwrap()
}
fn faction_state(snap: &Value) -> Value {
    role(snap).state().unwrap()
}
fn no_communicator(snap: &Value) {
    let state = faction_state(snap);
    assert!(
        !state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r[1] == 10312154)
    );
    assert!(
        !state["completed_quests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|id| id == 12121 || id == 12122)
    );
}
fn source_role_matches(snap: &Value, case: &Value, side: &str) {
    assert!(
        role(snap).state().unwrap() == role(&case[side]).state().unwrap(),
        "original exact selected role state"
    );
}
fn compare_scoped_frames(actual: &[Vec<u8>], source: &Value, keys: &[(u8, u16)]) {
    let actual = actual
        .iter()
        .filter(|f| keys.contains(&(f[0], op(f))))
        .collect::<Vec<_>>();
    let expected = source["Frames"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| {
            let f = decode(f);
            keys.contains(&(f[0], op(&f)))
        })
        .collect::<Vec<_>>();
    assert_eq!(actual.len(), expected.len());
    for (a, b) in actual.into_iter().zip(expected) {
        eprintln!("MIA_FRAME:{}:{}", a[0], op(a));
        compare_frame(a, b);
    }
}
fn ack(frames: &[Vec<u8>], opcode: u16, success: bool) {
    let f = frames
        .iter()
        .filter(|f| f[0] == 1 && op(f) == opcode)
        .collect::<Vec<_>>();
    assert_eq!(f.len(), 1);
    assert_eq!(f[0][16] == 1, success);
}

#[test]
#[ignore = "actual original source initial owner ordinary native faction C31/C36/C33/C34 local isolated MySQL"]
fn source_mia_faction_native() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_MIA_FACTION_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let carried: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_MANUAL_PAST_CARRY_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    assert_eq!(source["ControlledLevelOnly"], true);
    assert_eq!(carried["Complete"], true);
    assert_eq!(carried["SourceCommit"], source["SourceCommit"]);
    assert_eq!(carried["RustCommit"], source["RustCommit"]);
    assert_eq!(carried["Owner"], source["Owner"]);
    assert_eq!(
        carried["FactionReward"],
        json!({"Quest":3870,"Exp":2841668,"Gold":7344,"Items":0,"ActualRole":true,"ActualMeet":true})
    );
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    assert_eq!(source["Owner"], owner);
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let initial = role(&source["Initial"]);
    assert_eq!(initial.account_id, owner);
    assert_eq!(initial.level, 96);
    assert_eq!(initial.job, 0);
    let initial_state = initial.state().unwrap();
    assert!(
        initial_state["completed_quests"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );
    assert!(
        !initial_state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r[1] == 10312154)
    );
    let database = std::env::var("RUST_MIA_FACTION_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_mia_faction_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_audit_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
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
    seed(&mut sql, &source);
    let partial = faction_case(&source, "partial-skip");
    let first_time = partial["Now"].as_u64().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(first_time), AtomicU64::new(1_000_000)));
    let clock_at = |case: &Value| {
        let time = case["Now"].as_u64().unwrap();
        clock.0.store(time, Ordering::SeqCst);
        clock
            .1
            .store(1_000_000 + time - first_time, Ordering::SeqCst);
    };
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = listener.local_addr().unwrap();
    let auth = AuthHttpServer::start_with_clock(
        listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
        clock.clone(),
    )
    .unwrap();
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
        clock.clone(),
    )
    .unwrap();
    eprintln!("MIA_STAGE:partial");
    let mut client = skip_connect(auth_address, address);
    let selected = snapshot(&mut sql);
    source_role_matches(&selected, partial, "Before");
    let frames = client.exchange(1449, &[]);
    assert!(!frames.iter().any(|f| f[0] == 1 && op(f) == 1449));
    let partial_saved = snapshot(&mut sql);
    source_role_matches(&partial_saved, partial, "After");
    assert_eq!(
        partial_saved["Revision"].as_i64().unwrap(),
        selected["Revision"].as_i64().unwrap() + 1
    );
    no_communicator(&partial_saved);
    let state = faction_state(&partial_saved);
    assert!(
        state["completed_quests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == 3868)
    );
    assert!(
        state["completed_quests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v == 3779)
    );
    assert!(state["faction_choice"].is_null());
    let accept = faction_case(&source, "faction-accept");
    let meet = faction_case(&source, "faction-meet");
    let hand = faction_case(&source, "faction-hand-in");
    let meet_body = decode(&meet["Body"]);
    let hand_body = decode(&hand["Body"]);
    eprintln!("MIA_STAGE:unaccepted");
    ack(&client.exchange(33, &meet_body), 33, false);
    ack(&client.exchange(34, &hand_body), 34, false);
    assert!(snapshot(&mut sql) == partial_saved);
    eprintln!("MIA_STAGE:accept");
    clock_at(accept);
    source_role_matches(&partial_saved, accept, "Before");
    let accepted = client.exchange(31, &decode(&accept["Body"]));
    ack(&accepted, 31, true);
    let accepted_saved = snapshot(&mut sql);
    source_role_matches(&accepted_saved, accept, "After");
    assert_eq!(
        accepted_saved["Revision"].as_i64().unwrap(),
        partial_saved["Revision"].as_i64().unwrap() + 1
    );
    let state = faction_state(&accepted_saved);
    assert_eq!(state["faction_choice"], 3870);
    assert!(
        state["accepted_quests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|q| q == 3870)
    );
    assert!(
        !state["completed_quests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|q| q.as_u64().is_some_and(|q| (3870..=3874).contains(&q)))
    );
    no_communicator(&accepted_saved);
    // A different branch cannot replace the genuinely selected 3870.
    ack(&client.exchange(31, &[0, 0, 0x1f, 0x0f]), 31, false);
    ack(&client.exchange(33, &meet_body), 33, false);
    assert!(snapshot(&mut sql) == accepted_saved);
    eprintln!("MIA_STAGE:movement");
    for label in ["login-exit", "faction-move"] {
        let c = faction_case(&source, label);
        let frames = client.exchange(36, &decode(&c["Body"]));
        assert!(frames.iter().any(|f| f[0] == 0 && op(f) == 23));
        assert!(frames.iter().any(|f| f[0] == 0 && op(f) == 24));
        let moved = snapshot(&mut sql);
        source_role_matches(&moved, c, "After");
    }
    let moved = snapshot(&mut sql);
    source_role_matches(&moved, meet, "Before");
    ack(&client.exchange(34, &hand_body), 34, false);
    assert!(snapshot(&mut sql) == moved);
    eprintln!("MIA_STAGE:meet-rollback");
    clock_at(meet);
    sql.query_drop("CREATE TRIGGER mia_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated mia rollback'").unwrap();
    ack(&client.exchange(33, &meet_body), 33, false);
    sql.query_drop("DROP TRIGGER mia_fault").unwrap();
    assert!(snapshot(&mut sql) == moved);
    eprintln!("MIA_STAGE:meet");
    let met = client.exchange(33, &meet_body);
    ack(&met, 33, true);
    let met_saved = snapshot(&mut sql);
    source_role_matches(&met_saved, meet, "After");
    assert_eq!(
        met_saved["Revision"].as_i64().unwrap(),
        moved["Revision"].as_i64().unwrap() + 1
    );
    compare_scoped_frames(&met, meet, &[(1, 33), (0, 561)]);
    assert_eq!(faction_state(&met_saved)["npc_quest_ready"]["3870"], true);
    no_communicator(&met_saved);
    ack(&client.exchange(33, &meet_body), 33, true);
    assert!(snapshot(&mut sql) == met_saved);
    eprintln!("MIA_STAGE:stale");
    // Concurrent ordinary non-reward roster metadata only, never task,
    // inventory, readiness or reward. Restore exact fixture after denial.
    let old = met_saved["Characters"][0].as_str().unwrap();
    let mut changed = role(&met_saved);
    changed.favorite_slot = if changed.favorite_slot == 0 { 1 } else { 0 };
    sql.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id AND account_id=:owner",params!{"row"=>serde_json::to_string(&changed).unwrap(),"id"=>changed.id,"owner"=>&owner}).unwrap();
    let stale = snapshot(&mut sql);
    ack(&client.exchange(34, &hand_body), 34, false);
    assert!(snapshot(&mut sql) == stale);
    sql.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id AND account_id=:owner",params!{"row"=>old,"id"=>changed.id,"owner"=>&owner}).unwrap();
    assert!(snapshot(&mut sql) == met_saved);
    eprintln!("MIA_STAGE:hand-rollback");
    clock_at(hand);
    source_role_matches(&met_saved, hand, "Before");
    sql.query_drop("CREATE TRIGGER mia_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated mia rollback'").unwrap();
    ack(&client.exchange(34, &hand_body), 34, false);
    sql.query_drop("DROP TRIGGER mia_fault").unwrap();
    assert!(snapshot(&mut sql) == met_saved);
    eprintln!("MIA_STAGE:hand");
    let handed = client.exchange(34, &hand_body);
    ack(&handed, 34, true);
    let hand_saved = snapshot(&mut sql);
    source_role_matches(&hand_saved, hand, "After");
    assert_eq!(
        hand_saved["Revision"].as_i64().unwrap(),
        met_saved["Revision"].as_i64().unwrap() + 1
    );
    let done = faction_state(&hand_saved);
    assert_eq!(
        done["completed_quests"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|q| q.as_u64().is_some_and(|q| (3870..=3874).contains(&q)))
            .count(),
        1
    );
    assert!(
        done["completed_quests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|q| q == 3870)
    );
    assert!(done["npc_quest_ready"]["3870"].is_null());
    no_communicator(&hand_saved);
    for field in ["Accounts", "Globals", "Documents"] {
        assert!(
            hand_saved[field] == met_saved[field],
            "unrelated physical world changed"
        );
    }
    compare_scoped_frames(
        &handed,
        hand,
        &[(0, 14), (0, 37), (1, 34), (0, 561), (0, 342), (0, 21)],
    );
    eprintln!("MIA_STAGE:repeat");
    ack(&client.exchange(34, &hand_body), 34, false);
    assert!(snapshot(&mut sql) == hand_saved);
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    drop(client);
    game.stop();
    auth.stop();
    println!(
        "NATIVE_MIA_FACTION_PASS partial=1 accept=3870 move=2 meet=1 hand=1 exp=2841668 gold=7344 rollback=2 stale=1 repeat=2 communicator=0"
    );
}
