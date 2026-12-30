// Actual native first manual past action on original initial source owner.
// Never imports the genuine post-skip source role as native mutation input.
include!("arad_box_shop_tcp.rs");

fn skip_connect(auth: SocketAddr, game: SocketAddr) -> Client {
    let account = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let password = std::env::var("CN100_TEST_GAME_PASSWORD").unwrap();
    let mac = std::env::var("CN100_TEST_GAME_MAC").unwrap();
    let body =
        serde_json::to_vec(&json!({"account":account,"password":password,"mac":mac})).unwrap();
    assert!(http_login(auth, &body).starts_with(b"HTTP/1.1 200"));
    let stream = TcpStream::connect(game).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut client = Client {
        stream,
        outbound: 0,
        inbound: 0,
    };
    assert_eq!(client.frame()[..3], [1, 1, 0]);
    let mut report = vec![0; 8];
    report.extend_from_slice(mac.as_bytes());
    client.send(585, &report);
    let roster = client.exchange(8, &[]);
    assert!(roster.iter().any(|f| f[0] == 0 && op(f) == 2));
    let mut mid = (account.len() as u32).to_le_bytes().to_vec();
    mid.extend_from_slice(account.as_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.extend_from_slice(&512u32.to_le_bytes());
    mid.extend_from_slice(&[0; 512 + 12 + 2]);
    assert!(
        client
            .exchange(1, &mid)
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1 && f[16] == 1)
    );
    assert!(
        client
            .exchange(4, &[0, 0])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    client.exchange(1715, &[0; 16]);
    client
}

fn role(snap: &Value) -> CharacterRecord {
    serde_json::from_str(snap["Characters"][0].as_str().unwrap()).unwrap()
}

fn quest_packets(frames: &[Vec<u8>]) -> Vec<&Vec<u8>> {
    frames
        .iter()
        .filter(|f| f[0] == 0 && matches!(op(f), 14 | 561 | 342 | 21))
        .collect()
}

#[test]
#[ignore = "original actual source initial owner and isolated native manual past C1449"]
fn source_manual_past_skip_native() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_MIA_FACTION_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let carry: Value = serde_json::from_slice(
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
    assert_eq!(carry["Complete"], true);
    assert_eq!(carry["SourceCommit"], source["SourceCommit"]);
    assert_eq!(carry["RustCommit"], source["RustCommit"]);
    assert_eq!(carry["Owner"], source["Owner"]);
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
    let state = initial.state().unwrap();
    assert!(
        state["completed_quests"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );
    assert!(
        !state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r[1] == 10312154)
    );
    let case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["Label"] == "partial-skip")
        .unwrap();
    let observation = carry["Observations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["Label"] == "partial-skip")
        .unwrap();
    assert_eq!(case["Opcode"], 1449);
    assert_eq!(case["Saved"], true);
    assert_eq!(observation["ExactRole"], true);
    assert_eq!(observation["ExactBag"], true);
    assert!(
        observation["RepeatIds"].as_array().unwrap().is_empty(),
        "source repeat plan not empty"
    );
    let database = std::env::var("RUST_MANUAL_PAST_SKIP_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_manual_past_skip_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_audit_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let pass = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(pass.len() == 48 && pass.bytes().all(|b| b.is_ascii_hexdigit()));
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        pass.clone(),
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
            .pass(Some(pass)),
    )
    .unwrap();
    seed(&mut sql, &source);
    let clock = Arc::new(Clock(
        AtomicU64::new(case["Now"].as_u64().unwrap()),
        AtomicU64::new(1_000_000),
    ));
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
        clock,
    )
    .unwrap();
    eprintln!("MANUAL_PAST_SKIP_STAGE:selection");
    let mut client = skip_connect(auth_address, address);
    let before = snapshot(&mut sql);
    assert!(
        role(&before).state().unwrap() == role(&case["Before"]).state().unwrap(),
        "source exact initial role projection"
    );
    eprintln!("MANUAL_PAST_SKIP_STAGE:malformed");
    let invalid = client.exchange(1449, &[0]);
    assert!(quest_packets(&invalid).is_empty());
    assert!(!invalid.iter().any(|f| f[0] == 1 && op(f) == 1449));
    assert!(snapshot(&mut sql) == before, "invalid write");
    // The isolated synthetic owner has a concurrent non-reward roster
    // metadata change. Keep world revision constant to exercise physical CAS.
    eprintln!("MANUAL_PAST_SKIP_STAGE:stale");
    let old = before["Characters"][0].as_str().unwrap();
    let mut changed = role(&before);
    changed.favorite_slot = if changed.favorite_slot == 0 { 1 } else { 0 };
    sql.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id AND account_id=:owner",params!{"row"=>serde_json::to_string(&changed).unwrap(),"id"=>changed.id,"owner"=>&owner}).unwrap();
    let stale = snapshot(&mut sql);
    assert_eq!(stale["Revision"], before["Revision"]);
    let denied = client.exchange(1449, &[]);
    assert!(
        quest_packets(&denied).is_empty() && !denied.iter().any(|f| f[0] == 1 && op(f) == 1449)
    );
    assert!(
        snapshot(&mut sql) == stale,
        "stale request wrote or resynchronized"
    );
    sql.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id AND account_id=:owner",params!{"row"=>old,"id"=>changed.id,"owner"=>&owner}).unwrap();
    assert!(
        snapshot(&mut sql) == before,
        "exact isolated stale fixture restoration"
    );
    eprintln!("MANUAL_PAST_SKIP_STAGE:rollback");
    sql.query_drop("CREATE TRIGGER manual_past_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated manual past rollback'").unwrap();
    let failed = client.exchange(1449, &[]);
    sql.query_drop("DROP TRIGGER manual_past_fault").unwrap();
    assert!(!failed.iter().any(|f| f[0] == 1 && op(f) == 1449));
    assert!(
        quest_packets(&failed)
            .iter()
            .map(|f| op(f))
            .eq([561, 342, 21])
    );
    assert!(snapshot(&mut sql) == before, "atomic rollback");
    eprintln!("MANUAL_PAST_SKIP_STAGE:actual");
    let actual = client.exchange(1449, &[]);
    assert!(!actual.iter().any(|f| f[0] == 1 && op(f) == 1449));
    let saved = snapshot(&mut sql);
    assert_eq!(
        saved["Revision"].as_i64().unwrap(),
        before["Revision"].as_i64().unwrap() + 1
    );
    assert!(
        role(&saved).state().unwrap() == role(&case["After"]).state().unwrap(),
        "source exact actual role"
    );
    for name in ["Accounts", "Globals", "Documents"] {
        assert!(
            saved[name] == before[name],
            "unrelated physical world changed"
        );
    }
    let state = role(&saved).state().unwrap();
    assert!(
        state["completed_quests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|id| id == 3868)
    );
    assert!(
        !state["completed_quests"]
            .as_array()
            .unwrap()
            .iter()
            .any(|id| id == 12121
                || id == 12122
                || id.as_u64().is_some_and(|id| (3870..=3874).contains(&id)))
    );
    assert!(
        !state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r[1] == 10312154)
    );
    let expected = case["Frames"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| {
            let f = decode(f);
            f[0] == 0 && matches!(op(&f), 14 | 561 | 342 | 21)
        })
        .collect::<Vec<_>>();
    let packets = quest_packets(&actual);
    assert_eq!(packets.len(), expected.len());
    for (a, b) in packets.into_iter().zip(expected) {
        compare_frame(a, b);
    }
    eprintln!("MANUAL_PAST_SKIP_STAGE:repeat");
    let repeat = client.exchange(1449, &[]);
    assert!(!repeat.iter().any(|f| f[0] == 1 && op(f) == 1449));
    assert!(
        quest_packets(&repeat)
            .iter()
            .map(|f| op(f))
            .eq([561, 342, 21])
    );
    assert!(snapshot(&mut sql) == saved, "repeat wrote");
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    drop(client);
    game.stop();
    auth.stop();
    println!(
        "NATIVE_MANUAL_PAST_SKIP_PASS partial=1 exact-role=1 exact-frame=1 rollback=1 invalid=1 stale=1 repeat=1 communicator=0"
    );
}
