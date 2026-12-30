// Reuse existing isolated physical MySQL fixture and native TCP helpers.
// The only admitted initial authority is the actual #484 source snapshot.
include!("arad_box_shop_tcp.rs");

fn potion_state(snap: &Value) -> Value {
    let row: CharacterRecord =
        serde_json::from_str(snap["Characters"][0].as_str().unwrap()).unwrap();
    row.state().unwrap()
}
fn total(state: &Value, item: i64) -> i64 {
    state["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r[1].as_i64() == Some(item))
        .map(|r| r[2].as_i64().unwrap())
        .sum()
}
fn title_count(state: &Value) -> i64 {
    state["title_actions"]["6579"].as_i64().unwrap_or(0)
}
fn potion_connect(auth: SocketAddr, game: SocketAddr) -> Client {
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
fn potion_reply(frames: &[Vec<u8>], opcode: u16, success: bool) {
    let ack = frames
        .iter()
        .filter(|f| f[0] == 1 && op(f) == opcode)
        .collect::<Vec<_>>();
    assert_eq!(ack.len(), 1);
    assert_eq!(ack[0][16] == 1, success);
}
fn potion_frames(frames: &[Vec<u8>], case: &Value) {
    let expected = case["Frames"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| {
            let f = decode(v);
            (f[0] == 1 && op(&f) == 44) || (f[0] == 0 && op(&f) == 14)
        })
        .collect::<Vec<_>>();
    let actual = frames
        .iter()
        .filter(|f| (f[0] == 1 && op(f) == 44) || (f[0] == 0 && op(f) == 14))
        .collect::<Vec<_>>();
    assert_eq!(actual.len(), expected.len());
    for (actual, expected) in actual.into_iter().zip(expected) {
        compare_frame(actual, expected);
    }
}
fn potion_atomic(source: &Value, native: &Value, now: u64) {
    let actual = potion_state(native);
    let expected = potion_state(source);
    assert_eq!(total(&actual, 2600020), total(&expected, 2600020));
    assert_eq!(title_count(&actual), title_count(&expected));
    assert_eq!(actual["completed_quests"], expected["completed_quests"]);
    assert_eq!(actual["accepted_quests"], expected["accepted_quests"]);
    assert_eq!(
        actual["potion_cooldowns"]["354"].as_i64(),
        Some((now as i64) + 1_200_000)
    );
}
#[test]
#[ignore = "actual original #484 paid recipe, original held item use and native current owner TCP, isolated local MySQL only"]
fn source_ordinary_kept_potion_native() {
    const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_KEPT_POTION_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(source["SourceCommit"], SOURCE);
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    assert_eq!(source["ControlledExpiredInput"], true);
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    assert_eq!(source["Owner"], owner);
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 5);
    for (case, label) in
        cases
            .iter()
            .zip(["learn", "craft", "expired-use", "repeat", "fresh-repeat"])
    {
        assert_eq!(case["Label"], label);
    }
    let initial = potion_state(&source["Initial"]);
    assert_eq!(total(&initial, 2600074), 1);
    assert_eq!(total(&initial, 2610024), 20);
    assert_eq!(total(&initial, 2610035), 4);
    assert_eq!(total(&initial, 2600020), 0);
    assert_eq!(title_count(&initial), 0);
    let expired = initial["potion_cooldowns"]["354"].as_i64().unwrap();
    let first_time = cases[0]["Now"].as_u64().unwrap();
    assert!(expired < first_time as i64);
    let database = std::env::var("RUST_KEPT_POTION_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_kept_potion_rust_")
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
    let clock = Arc::new(Clock(AtomicU64::new(first_time), AtomicU64::new(1_000_000)));
    let start = || {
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
        (auth, game, auth_address, address)
    };
    let set_clock = |t: u64| {
        clock.0.store(t, Ordering::SeqCst);
        clock.1.store(1_000_000 + t - first_time, Ordering::SeqCst);
    };
    let (auth, game, auth_address, address) = start();
    eprintln!("KEPT_POTION_STAGE:selection");
    let mut client = potion_connect(auth_address, address);
    let entry = snapshot(&mut sql);
    let state = potion_state(&entry);
    assert_eq!(total(&state, 2600074), 1);
    assert_eq!(total(&state, 2610024), 20);
    assert_eq!(total(&state, 2610035), 4);
    assert_eq!(total(&state, 2600020), 0);
    assert_eq!(state["potion_cooldowns"]["354"], expired);
    assert_eq!(title_count(&state), 0);
    let use_body = decode(&cases[2]["Body"]);
    eprintln!("KEPT_POTION_STAGE:unheld");
    let absent = client.exchange(44, &use_body);
    potion_reply(&absent, 44, false);
    assert_eq!(snapshot(&mut sql), entry);
    eprintln!("KEPT_POTION_STAGE:learn");
    let learn = client.exchange(44, &decode(&cases[0]["Body"]));
    potion_reply(&learn, 44, true);
    let learned = snapshot(&mut sql);
    let state = potion_state(&learned);
    assert_eq!(total(&state, 2600074), 0);
    assert_eq!(
        state["expert_job"]["recipes"],
        potion_state(&cases[0]["After"])["expert_job"]["recipes"]
    );
    assert_eq!(total(&state, 2600020), 0);
    assert_eq!(title_count(&state), 0);
    assert_eq!(state["potion_cooldowns"]["354"], expired);
    assert_eq!(
        learned["Revision"].as_i64().unwrap(),
        entry["Revision"].as_i64().unwrap() + 1
    );
    eprintln!("KEPT_POTION_STAGE:craft");
    set_clock(cases[1]["Now"].as_u64().unwrap());
    let craft = client.exchange(238, &decode(&cases[1]["Body"]));
    potion_reply(&craft, 238, true);
    let crafted = snapshot(&mut sql);
    let state = potion_state(&crafted);
    let expected = potion_state(&cases[1]["After"]);
    assert_eq!(state["inventory"], expected["inventory"]);
    assert_eq!(total(&state, 2600020), 2);
    assert_eq!(total(&state, 2610024), 0);
    assert_eq!(total(&state, 2610035), 0);
    assert_eq!(state["expert_job"]["level"], 6);
    assert!((474..=476).contains(&state["expert_job"]["exp"].as_i64().unwrap()));
    assert_eq!(title_count(&state), 0);
    assert_eq!(state["potion_cooldowns"]["354"], expired);
    assert_eq!(
        crafted["Revision"].as_i64().unwrap(),
        learned["Revision"].as_i64().unwrap() + 1
    );

    // The actual selected role now owns both genuine products with the
    // original expired timer. Exercise both authority gates before allowing
    // the normal selected login-room use.
    eprintln!("KEPT_POTION_STAGE:deselected");
    assert!(
        client
            .exchange(7, &[])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 7 && f[16] == 1)
    );
    let deselected = snapshot(&mut sql);
    let refused = client.exchange(44, &use_body);
    potion_reply(&refused, 44, false);
    assert!(
        !refused
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 14 | 561))
    );
    assert_eq!(snapshot(&mut sql), deselected);
    eprintln!("KEPT_POTION_STAGE:entry-pending");
    assert!(
        client
            .exchange(4, &[0, 0])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    let pending = snapshot(&mut sql);
    let pending_state = potion_state(&pending);
    assert_eq!(total(&pending_state, 2600020), 2);
    assert_eq!(title_count(&pending_state), 0);
    assert_eq!(pending_state["potion_cooldowns"]["354"], expired);
    let refused = client.exchange(44, &use_body);
    potion_reply(&refused, 44, false);
    assert!(
        !refused
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 14 | 561))
    );
    assert_eq!(snapshot(&mut sql), pending);
    client.exchange(1715, &[0; 16]);
    let crafted = snapshot(&mut sql);
    let ready = potion_state(&crafted);
    assert_eq!(total(&ready, 2600020), 2);
    assert_eq!(title_count(&ready), 0);
    assert_eq!(ready["potion_cooldowns"]["354"], expired);
    eprintln!("KEPT_POTION_STAGE:selected-room-ready");
    eprintln!("KEPT_POTION_STAGE:rollback");
    let use_time = cases[2]["Now"].as_u64().unwrap();
    set_clock(use_time);
    sql.query_drop("CREATE TRIGGER kept_potion_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated kept potion rollback'").unwrap();
    let failed = client.exchange(44, &use_body);
    sql.query_drop("DROP TRIGGER kept_potion_fault").unwrap();
    potion_reply(&failed, 44, false);
    assert!(
        !failed
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 14 | 561))
    );
    assert_eq!(snapshot(&mut sql), crafted);

    eprintln!("KEPT_POTION_STAGE:consume");
    let consumed = client.exchange(44, &use_body);
    potion_reply(&consumed, 44, true);
    potion_frames(&consumed, &cases[2]);
    assert!(!consumed.iter().any(|f| f[0] == 0 && op(f) == 561));
    let saved = snapshot(&mut sql);
    potion_atomic(&cases[2]["After"], &saved, use_time);
    let mut expected_state = potion_state(&crafted);
    let slot = u16::from_le_bytes(use_body[..2].try_into().unwrap());
    let rows = expected_state["inventory"].as_array_mut().unwrap();
    let target = rows
        .iter_mut()
        .find(|r| r[0] == slot && r[1] == 2600020)
        .unwrap();
    assert_eq!(target[2], 2);
    target[2] = json!(1);
    expected_state["potion_cooldowns"]["354"] = json!(use_time + 1_200_000);
    if expected_state["title_actions"].is_null() {
        expected_state["title_actions"] = json!({});
    }
    expected_state["title_actions"]["6579"] = json!(1);
    assert_eq!(potion_state(&saved), expected_state);
    assert_eq!(
        saved["Revision"].as_i64().unwrap(),
        crafted["Revision"].as_i64().unwrap() + 1
    );
    for field in ["Globals", "Accounts", "Documents"] {
        assert_eq!(saved[field], crafted[field]);
    }

    eprintln!("KEPT_POTION_STAGE:repeat");
    set_clock(cases[3]["Now"].as_u64().unwrap());
    let repeat = client.exchange(44, &decode(&cases[3]["Body"]));
    potion_reply(&repeat, 44, false);
    potion_frames(&repeat, &cases[3]);
    assert_eq!(snapshot(&mut sql), saved);
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    drop(client);
    drop(game);
    drop(auth);
    eprintln!("KEPT_POTION_STAGE:relogin");
    let fresh_time = cases[4]["Now"].as_u64().unwrap();
    set_clock(fresh_time);
    let (auth, game, auth_address, address) = start();
    let mut client = potion_connect(auth_address, address);
    let resumed = snapshot(&mut sql);
    let state = potion_state(&resumed);
    assert_eq!(title_count(&state), 1);
    assert_eq!(total(&state, 2600020), 1);
    assert_eq!(state["potion_cooldowns"]["354"], use_time + 1_200_000);
    let repeated = client.exchange(44, &decode(&cases[4]["Body"]));
    potion_reply(&repeated, 44, false);
    potion_frames(&repeated, &cases[4]);
    assert_eq!(snapshot(&mut sql), resumed);
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    drop(client);
    drop(game);
    drop(auth);
    println!(
        "NATIVE_KEPT_POTION_PASS recipe=2600074 crafted=2 consumed=1 rollback=1 deselected-deny=1 entry-pending-deny=1 immediate-deny=1 fresh-deny=1 key=354 delay=1200000 title-count=1"
    );
}
