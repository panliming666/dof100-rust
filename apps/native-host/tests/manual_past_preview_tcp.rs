// Actual read-only native C1422 on original controlled Lv96 source owner,
// never imports the source post-skip state or invokes native C1449.
include!("arad_box_shop_tcp.rs");

fn preview_connect(auth: SocketAddr, game: SocketAddr) -> Client {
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

#[test]
#[ignore = "original generated owner and local isolated native TCP C1422"]
fn source_manual_past_preview_native() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_MIA_FACTION_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    assert_eq!(source["ControlledLevelOnly"], true);
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    assert_eq!(source["Owner"], owner);
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let initial: CharacterRecord =
        serde_json::from_str(source["Initial"]["Characters"][0].as_str().unwrap()).unwrap();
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
        .find(|c| c["Label"] == "partial-preview")
        .unwrap();
    assert!(case["Before"] == case["After"]);
    let source_ack = case["Frames"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| {
            let f = decode(f);
            f[0] == 1 && op(&f) == 1422
        })
        .unwrap();
    assert_eq!(&decode(source_ack)[16..], &[1]);
    let database = std::env::var("RUST_MANUAL_PAST_PREVIEW_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_manual_past_preview_rust_")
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
    let mut client = preview_connect(auth_address, address);
    let before = snapshot(&mut sql);
    for body in [&[0u8; 4][..], &[0u8; 4][..], &[0, 0, 0, 1][..], &[][..]] {
        let frames = client.exchange(1422, body);
        let replies: Vec<_> = frames
            .iter()
            .filter(|f| f[0] == 1 && op(f) == 1422)
            .collect();
        assert_eq!(replies.len(), 1);
        if body == [0u8; 4] {
            compare_frame(replies[0], source_ack);
        } else {
            assert_eq!(&replies[0][16..], &[0, 7, 0]);
        }
        assert!(
            snapshot(&mut sql) == before,
            "preview changed physical world"
        );
    }
    drop(client);
    game.stop();
    auth.stop();
    println!("NATIVE_MANUAL_PAST_PREVIEW_PASS valid=2 invalid=2 writes=0 source-frame=1");
}
