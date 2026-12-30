// Reuse existing isolated physical MySQL fixture and native TCP helpers.
// The only admitted initial authority is the actual #496 source snapshot.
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
fn no_durable_timer(state: &Value) -> bool {
    state.get("potion_cooldowns").is_none_or(Value::is_null)
}
fn consume_expected(before: &Value, body: &[u8], count: i64) -> Value {
    let mut state = potion_state(before);
    let slot = u16::from_le_bytes(body[..2].try_into().unwrap());
    let rows = state["inventory"].as_array_mut().unwrap();
    let at = rows
        .iter()
        .position(|r| r[0] == slot && r[1] == 2600021)
        .unwrap();
    assert_eq!(rows[at][2], count);
    if count == 1 {
        rows.remove(at);
    } else {
        rows[at][2] = json!(count - 1);
    }
    let old = title_count(&state);
    if state["title_actions"].is_null() {
        state["title_actions"] = json!({});
    }
    state["title_actions"]["6579"] = json!(old + 1);
    state
}
#[test]
#[ignore = "actual original #496 paid recipe, original held item use and native current owner TCP, isolated local MySQL only"]
fn source_ordinary_session_potion_native() {
    const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_SESSION_POTION_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(source["SourceCommit"], SOURCE);
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    assert_eq!(source["ControlledHeldInputs"], true);
    assert_eq!(source["SessionTimerOnly"], true);
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    assert_eq!(source["Owner"], owner);
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 5);
    for (case, label) in cases
        .iter()
        .zip(["learn", "craft", "first-use", "repeat", "fresh-use"])
    {
        assert_eq!(case["Label"], label);
    }
    let initial = potion_state(&source["Initial"]);
    assert_eq!(total(&initial, 2600075), 1);
    assert_eq!(total(&initial, 2610024), 20);
    assert_eq!(total(&initial, 2610037), 20);
    assert_eq!(total(&initial, 2600021), 0);
    assert_eq!(title_count(&initial), 0);
    assert!(no_durable_timer(&initial));
    let first_time = cases[0]["Now"].as_u64().unwrap();
    let database = std::env::var("RUST_SESSION_POTION_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_session_potion_rust_")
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
    eprintln!("SESSION_POTION_STAGE:selection");
    let mut client = potion_connect(auth_address, address);
    let entry = snapshot(&mut sql);
    let state = potion_state(&entry);
    assert_eq!(total(&state, 2600075), 1);
    assert_eq!(total(&state, 2610024), 20);
    assert_eq!(total(&state, 2610037), 20);
    assert_eq!(total(&state, 2600021), 0);
    assert!(no_durable_timer(&state));
    assert_eq!(title_count(&state), 0);
    let use_body = decode(&cases[2]["Body"]);
    eprintln!("SESSION_POTION_STAGE:unheld");
    let absent = client.exchange(44, &use_body);
    potion_reply(&absent, 44, false);
    assert_eq!(snapshot(&mut sql), entry);
    eprintln!("SESSION_POTION_STAGE:learn");
    let learn = client.exchange(44, &decode(&cases[0]["Body"]));
    potion_reply(&learn, 44, true);
    let learned = snapshot(&mut sql);
    let state = potion_state(&learned);
    assert_eq!(total(&state, 2600075), 0);
    assert_eq!(
        state["expert_job"]["recipes"],
        potion_state(&cases[0]["After"])["expert_job"]["recipes"]
    );
    assert_eq!(total(&state, 2600021), 0);
    assert_eq!(title_count(&state), 0);
    assert!(no_durable_timer(&state));
    assert_eq!(
        learned["Revision"].as_i64().unwrap(),
        entry["Revision"].as_i64().unwrap() + 1
    );
    eprintln!("SESSION_POTION_STAGE:craft");
    set_clock(cases[1]["Now"].as_u64().unwrap());
    let craft = client.exchange(238, &decode(&cases[1]["Body"]));
    potion_reply(&craft, 238, true);
    let crafted = snapshot(&mut sql);
    let state = potion_state(&crafted);
    let expected = potion_state(&cases[1]["After"]);
    assert_eq!(state["inventory"], expected["inventory"]);
    assert_eq!(total(&state, 2600021), 2);
    assert_eq!(total(&state, 2610024), 0);
    assert_eq!(total(&state, 2610037), 0);
    assert_eq!(state["expert_job"]["level"], 7);
    assert!((587..=589).contains(&state["expert_job"]["exp"].as_i64().unwrap()));
    assert_eq!(title_count(&state), 0);
    assert!(no_durable_timer(&state));
    assert_eq!(
        crafted["Revision"].as_i64().unwrap(),
        learned["Revision"].as_i64().unwrap() + 1
    );

    eprintln!("SESSION_POTION_STAGE:rollback");
    let use_time = cases[2]["Now"].as_u64().unwrap();
    set_clock(use_time);
    sql.query_drop("CREATE TRIGGER session_potion_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated session potion rollback'").unwrap();
    let failed = client.exchange(44, &use_body);
    sql.query_drop("DROP TRIGGER session_potion_fault").unwrap();
    potion_reply(&failed, 44, false);
    assert!(
        !failed
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 14 | 561))
    );
    assert_eq!(snapshot(&mut sql), crafted);

    eprintln!("SESSION_POTION_STAGE:consume");
    let consumed = client.exchange(44, &use_body);
    potion_reply(&consumed, 44, true);
    potion_frames(&consumed, &cases[2]);
    assert!(!consumed.iter().any(|f| f[0] == 0 && op(f) == 561));
    let saved = snapshot(&mut sql);
    assert_eq!(
        potion_state(&saved),
        consume_expected(&crafted, &use_body, 2)
    );
    assert_eq!(
        title_count(&potion_state(&saved)),
        title_count(&potion_state(&cases[2]["After"]))
    );
    assert!(no_durable_timer(&potion_state(&saved)));
    assert_eq!(
        saved["Revision"].as_i64().unwrap(),
        crafted["Revision"].as_i64().unwrap() + 1
    );
    for field in ["Globals", "Accounts", "Documents"] {
        assert_eq!(saved[field], crafted[field]);
    }

    eprintln!("SESSION_POTION_STAGE:repeat");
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
    eprintln!("SESSION_POTION_STAGE:relogin");
    let fresh_time = cases[4]["Now"].as_u64().unwrap();
    set_clock(fresh_time);
    let (auth, game, auth_address, address) = start();
    let mut client = potion_connect(auth_address, address);
    let resumed = snapshot(&mut sql);
    let state = potion_state(&resumed);
    assert_eq!(title_count(&state), 1);
    assert_eq!(total(&state, 2600021), 1);
    assert!(no_durable_timer(&state));
    // The actual source run did not elapse the original ten-minute cooldown.
    // With unchanged trusted monotonic sample, fresh authenticated C4 is
    // what permits the second already-held item, not a timer bypass.
    assert!(fresh_time >= use_time && fresh_time - use_time < 600_000);
    let fresh_body = decode(&cases[4]["Body"]);
    eprintln!("SESSION_POTION_STAGE:fresh-use");
    let used = client.exchange(44, &fresh_body);
    potion_reply(&used, 44, true);
    potion_frames(&used, &cases[4]);
    assert!(!used.iter().any(|f| f[0] == 0 && op(f) == 561));
    let final_state = snapshot(&mut sql);
    assert_eq!(
        potion_state(&final_state),
        consume_expected(&resumed, &fresh_body, 1)
    );
    assert_eq!(
        title_count(&potion_state(&final_state)),
        title_count(&potion_state(&cases[4]["After"]))
    );
    assert_eq!(title_count(&potion_state(&final_state)), 2);
    assert_eq!(total(&potion_state(&final_state), 2600021), 0);
    assert!(no_durable_timer(&potion_state(&final_state)));
    assert_eq!(
        final_state["Revision"].as_i64().unwrap(),
        resumed["Revision"].as_i64().unwrap() + 1
    );
    for field in ["Globals", "Accounts", "Documents"] {
        assert_eq!(final_state[field], resumed[field]);
    }
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    drop(client);
    drop(game);
    drop(auth);
    println!(
        "NATIVE_SESSION_POTION_PASS recipe=2600075 crafted=2 consumed=2 rollback=1 immediate-deny=1 fresh-use=1 durable-timer=0 key=13 delay=600000 title-count=2"
    );
}
