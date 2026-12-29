// The original 352-command exact is retained unchanged and remains ignored.
// This exact adds a separately seeded late-save failure and reconnect proof.
include!("aurora_rules.rs");

fn prefix_until_closed(stream: &mut TcpStream) -> Vec<Vec<u8>> {
    let mut frames = Vec::new();
    loop {
        let mut head = [0; 16];
        match stream.read_exact(&mut head) {
            Ok(()) => {}
            Err(error) => {
                assert!(
                    matches!(
                        error.kind(),
                        io::ErrorKind::UnexpectedEof
                            | io::ErrorKind::ConnectionReset
                            | io::ErrorKind::ConnectionAborted
                    ),
                    "post failure closes instead of timing out"
                );
                return frames;
            }
        }
        let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&head);
        stream.read_exact(&mut frame[16..]).unwrap();
        assert_eq!(frame[15], 0);
        assert_eq!(
            dof100_wire::checksum(&frame[11..]).to_le_bytes(),
            frame[7..11]
        );
        frames.push(frame);
        assert!(frames.len() < 16);
    }
}

#[test]
#[ignore = "actual original late Arad world trigger and native disconnect/restart/reselect, isolated MySQL"]
fn actual_csharp_aurora_post_hero_failure_keeps_core_prefix() {
    let path = std::env::var("CSHARP_AURORA_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let case = &source["Network"]["PostFailure"];
    assert_eq!(case["Owner"], "aurora_post_failure");
    assert!(!case["Error"].is_null());
    assert_eq!(case["Frames"].as_array().unwrap().len(), 5);
    assert_eq!(case["CoreAfter"], case["After"]);
    assert_eq!(
        case["After"]["Revision"].as_i64().unwrap(),
        case["Before"]["Revision"].as_i64().unwrap() + 1
    );
    let database = std::env::var("RUST_AURORA_DATABASE").unwrap();
    assert!(database.strip_prefix("dnf100_aurora_rust_").is_some_and(
        |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    ));
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let user = std::env::var("RUST_AURORA_SQL_USER").unwrap();
    assert!(
        user == "cn100_audit"
            || user
                .strip_prefix("cn100_aurora_")
                .is_some_and(|suffix| suffix.len() == 12
                    && suffix
                        .bytes()
                        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
    );
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &user,
            password.clone(),
        )
        .unwrap()
    };
    let store = Arc::new(match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(dof100_native_host::store::StoreError::AlreadyInitialized) => {
            NativeMysqlStore::open(config()).unwrap()
        }
        Err(error) => panic!("isolated post failure initialization: {error:?}"),
    });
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
    seed(&mut sql, &case["Initial"]);
    let now = case["Now"].as_u64().unwrap() * 1000;
    let make_server = || {
        let pending = Arc::new(PendingLogins::default());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock(
            listener,
            store.clone(),
            pending.clone(),
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            Arc::new(Clock(now)),
        )
        .unwrap();
        (game, address, pending)
    };
    let (game, address, pending) = make_server();
    let (mut socket, mut sequence) = join(
        address,
        store.clone(),
        pending,
        "aurora_post_failure",
        "aabbccddee64",
        now,
        0,
    );
    compare(&mut sql, &case["Before"], "actual C4 before late failure");
    sql.query_drop("CREATE TRIGGER aurora_post_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN IF NOT (JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.aurora_post_failure.AradState')) <=> JSON_UNQUOTE(JSON_EXTRACT(OLD.globals_json,'$.AdventureAccounts.aurora_post_failure.AradState'))) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated post hero failure'; END IF; END").unwrap();
    request(&mut socket, &mut sequence, 19, &decode(&case["Body"]));
    let frames = prefix_until_closed(&mut socket);
    sql.query_drop("DROP TRIGGER aurora_post_fault").unwrap();
    same_frames(
        &frames,
        &case["Frames"],
        "committed C19 prefix before independent hero failure",
    );
    compare(
        &mut sql,
        &case["After"],
        "late hero rollback preserves all core SQL",
    );
    assert!(
        frames
            .iter()
            .all(|frame| frame[..3] != [0, 88, 7] && frame[..3] != [0, 87, 7])
    );
    drop(socket);
    game.stop();
    // Restart uses the same authoritative SQL, without importing any Source
    // output. This proves durable reselect/retry; same-process online-registry
    // cleanup is deliberately outside this added failure case.
    let (game, address, pending) = make_server();
    let (mut socket, mut sequence) = join(
        address,
        store.clone(),
        pending,
        "aurora_post_failure",
        "aabbccddee65",
        now,
        0,
    );
    compare(&mut sql, &case["AfterRelog"], "durable reconnect C4");
    let before = store.world_revision().unwrap();
    request(&mut socket, &mut sequence, 19, &decode(&case["Body"]));
    let repeated = barrier(&mut socket, &mut sequence);
    same_frames(
        &repeated,
        &case["Repeated"],
        "repeated moved instance after reconnect",
    );
    assert_eq!(store.world_revision().unwrap(), before);
    compare(&mut sql, &case["Final"], "zero-write repeated request");
    drop(socket);
    game.stop();
    println!(
        "\nNATIVE_C1_AURORA_POST_FAILURE_PASS cases=1 core-committed=true hero-rolled-back=true prefix=5 repeat=zero-write"
    );
}
