include!("wisdom_life_tcp.rs");
use dof100_native_host::auth_http::AuthHttpServer;

fn http_login(address: std::net::SocketAddr, owner: &str, now: u64) {
    let mut socket = TcpStream::connect(address).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let body = serde_json::to_vec(
        &json!({"account":owner,"password":"wisdom-fixture-only","mac":"aabbccddee73"}),
    )
    .unwrap();
    write!(socket,"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).unwrap();
    socket.write_all(&body).unwrap();
    let mut response = Vec::new();
    socket.read_to_end(&mut response).unwrap();
    assert!(
        response.starts_with(b"HTTP/1.1 200"),
        "native real reconnect HTTP login at {now}"
    );
}
fn disconnect(
    socket: TcpStream,
    server: &NativeGameServer,
    store: &NativeMysqlStore,
    owner: &str,
    id: u16,
) {
    let before = store.account_snapshot(owner).unwrap();
    socket.shutdown(std::net::Shutdown::Both).unwrap();
    drop(socket);
    let limit = std::time::Instant::now() + Duration::from_secs(15);
    while server.is_online(id).unwrap() {
        assert!(
            std::time::Instant::now() < limit,
            "old transport must actually release online ownership"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    let after = store.account_snapshot(owner).unwrap();
    assert_eq!(
        after.revision, before.revision,
        "dungeon disconnect does not refund or charge assets"
    );
    assert_eq!(
        after.characters, before.characters,
        "no loss or second payment during disconnect cleanup"
    );
}
#[test]
#[ignore = "original AuthHttpHost/GameServer real socket disconnects, fresh login and paid Wisdom reentry"]
fn actual_fd72_wisdom_abrupt_disconnect_relogin_and_reentry() {
    let path = std::env::var("CSHARP_WISDOM_FLOW_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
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
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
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
    seed(&mut sql, &source["Input"]);
    let owner = source["Owner"].as_str().unwrap();
    let id = source["Created"]["Id"].as_u64().unwrap() as u16;
    let steps = source["Steps"].as_array().unwrap();
    let clock = Arc::new(LifeClock(AtomicU64::new(steps[0]["Now"].as_u64().unwrap())));
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let server = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let auth_listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let auth_address = auth_listener.local_addr().unwrap();
    let auth = AuthHttpServer::start_with_clock(
        auth_listener,
        Arc::new(AuthService::new(store.clone(), pending)),
        clock.clone(),
    )
    .unwrap();
    let mut socket = None;
    let mut sequence = 0;
    let mut connections = 0;
    let mut entries = 0;
    let mut coin_saves = 0;
    let mut abrupt = 0;
    for case in steps {
        let name = case["Name"].as_str().unwrap();
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let now = case["Now"].as_u64().unwrap();
        clock.0.store(now, Ordering::SeqCst);
        if opcode == 4 {
            assert!(socket.is_none());
            http_login(auth_address, owner, now);
            let mut connected = TcpStream::connect(address).unwrap();
            connected
                .set_read_timeout(Some(Duration::from_secs(20)))
                .unwrap();
            frame(&mut connected);
            sequence = 0;
            command(
                &mut connected,
                &mut sequence,
                585,
                &[&[0u8; 8][..], b"aabbccddee73"].concat(),
            );
            command(&mut connected, &mut sequence, 8, &[]);
            let mut mid = Vec::new();
            mid.extend((owner.len() as u32).to_le_bytes());
            mid.extend(owner.as_bytes());
            mid.push(0);
            mid.extend(0u32.to_le_bytes());
            mid.push(0);
            mid.extend(0u32.to_le_bytes());
            mid.extend(512u32.to_le_bytes());
            mid.extend(vec![0; 512 + 12 + 2]);
            let login = command(&mut connected, &mut sequence, 1, &mid);
            assert!(login.iter().any(|p| p[0] == 1 && op(p) == 1 && p[16] == 1));
            socket = Some(connected);
            connections += 1;
        }
        let before = store.account_snapshot(owner).unwrap();
        let old = current(&store, owner, id);
        let frames = command(
            socket.as_mut().unwrap(),
            &mut sequence,
            opcode,
            &decode(&case["Body"]),
        );
        let after = store.account_snapshot(owner).unwrap();
        let saved = current(&store, owner, id);
        assert_eq!(
            after.globals["AccountFixedMaterials"][owner]["Counts"][0],
            23
        );
        assert_eq!(held(&saved, 3033), 0);
        if matches!(opcode, 40 | 41) {
            let expected = case["Frames"].as_array().unwrap();
            assert_eq!(
                frames.len(),
                expected.len(),
                "actual Source socket frame count {name}"
            );
            for (actual, expected) in frames.iter().zip(expected) {
                let expected = decode(expected);
                assert_eq!(
                    (&actual[..3], actual[15], &actual[16..]),
                    (&expected[..3], expected[15], &expected[16..]),
                    "original socket life packet {name}"
                );
            }
            let expected = case["After"]["Characters"]
                .as_array()
                .unwrap()
                .iter()
                .find(|r| r["Id"] == id)
                .unwrap();
            assert_eq!(
                saved,
                row(expected),
                "original entire physical character after actual socket life {name}"
            );
            let delta = case["After"]["Revision"].as_i64().unwrap()
                - case["Before"]["Revision"].as_i64().unwrap();
            assert_eq!(after.revision - before.revision, delta);
            coin_saves += usize::from(opcode == 41 && delta == 1);
        }
        if opcode == 16 {
            assert!(
                frames
                    .iter()
                    .any(|p| p[0] == 1 && op(p) == 16 && p[16] == 1)
            );
            assert_eq!(held(&old, 10312874) - held(&saved, 10312874), 18);
            entries += 1;
        }
        if opcode == 4 {
            assert!(frames.iter().any(|p| p[0] == 1 && op(p) == 4 && p[16] == 1));
        }
        if opcode == 42 {
            assert!(
                frames
                    .iter()
                    .any(|p| p[0] == 1 && op(p) == 42 && p[16] == 1)
            );
            assert!(!frames.iter().any(|p| op(p) == 1140));
        }
        if matches!(name, "unpaid-death" | "paid-revival") {
            disconnect(socket.take().unwrap(), &server, &store, owner, id);
            abrupt += 1;
        }
    }
    assert_eq!((connections, abrupt, entries, coin_saves), (3, 2, 3, 1));
    assert_eq!(held(&current(&store, owner, id), 1), 1);
    assert_eq!(held(&current(&store, owner, id), 10312874), 0);
    drop(socket);
    server.stop();
    auth.stop();
    println!(
        "NATIVE_FD72_WISDOM_RECONNECT_PASS connections=3 actual-http=true disconnects=2 paid-entries=3 coin-saves=1 original-life-frames=true"
    );
}
