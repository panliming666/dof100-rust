//! Actual fixed fd72 paid SKU120038 only. No preheld avatar, no C202 mutation.
include!("arad_box_shop_tcp.rs");

fn paid_connection(auth_address: SocketAddr, game_address: SocketAddr) -> Client {
    let account = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let password = std::env::var("CN100_TEST_GAME_PASSWORD").unwrap();
    let mac = std::env::var("CN100_TEST_GAME_MAC").unwrap();
    let body =
        serde_json::to_vec(&json!({"account":account,"password":password,"mac":mac})).unwrap();
    let reply = http_login(auth_address, &body);
    assert!(reply.starts_with(b"HTTP/1.1 200"));
    let stream = TcpStream::connect(game_address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut c = Client {
        stream,
        outbound: 0,
        inbound: 0,
    };
    assert_eq!(c.frame()[..3], [1, 1, 0]);
    let mut report = vec![0; 8];
    report.extend_from_slice(mac.as_bytes());
    c.send(585, &report);
    let mut mid = (account.len() as u32).to_le_bytes().to_vec();
    mid.extend_from_slice(account.as_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.extend_from_slice(&512u32.to_le_bytes());
    mid.extend_from_slice(&[0; 512 + 12 + 2]);
    assert!(
        c.exchange(1, &mid)
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1 && f[16] == 1)
    );
    assert!(c.exchange(8, &[]).iter().any(|f| f[0] == 0 && op(f) == 2));
    c
}
fn paid_scope(f: &[u8]) -> bool {
    (f[0] == 1 && op(f) == 64) || (f[0] == 0 && matches!(op(f), 53 | 916))
}
fn compare_paid(actual: &[Vec<u8>], original: &Value) {
    let actual = actual.iter().filter(|f| paid_scope(f)).collect::<Vec<_>>();
    let expected = original["Frames"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| paid_scope(&decode(f)))
        .collect::<Vec<_>>();
    assert_eq!(actual.len(), expected.len());
    for (got, want) in actual.into_iter().zip(expected) {
        compare_frame(got, want);
    }
}
fn avatar_bag_frame(f: &[u8]) -> bool {
    f[0] == 0 && op(f) == 13 && f[15] == 0 && f.get(16) == Some(&1)
}
#[test]
#[ignore = "actual fixed fd72 source prior wallet and paid avatar, isolated local SQL"]
fn source_ordinary_grade_one_avatar_paid_native() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_AVATAR_PAID_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    for flag in [
        "Complete",
        "ControlledBalanceOnly",
        "PaidOrdinaryAvatar",
        "PaidOnly",
    ] {
        assert_eq!(source[flag], true);
    }
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    assert_eq!(source["Owner"], owner);
    let original = gear_role(&source["Initial"]);
    assert_eq!(
        (original.account_id.as_str(), original.job, original.level),
        (owner.as_str(), 0, 1)
    );
    let initial = original.state().unwrap();
    assert_eq!(initial["cera"], 1320);
    assert!(
        initial
            .get("avatar_inventory")
            .is_none_or(|v| v.as_array().is_some_and(|a| a.is_empty()))
    );
    assert_eq!(world(&source["Initial"])["AccountCera"][&owner], 1320);
    let db = std::env::var("RUST_AVATAR_PAID_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_avatar_paid_rust_")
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
        &db,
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
            .db_name(Some(db))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source);
    let cases = source["Cases"].as_array().unwrap();
    let case = |label: &str| cases.iter().find(|s| s["Label"] == label).unwrap();
    let buy = case("paid-avatar");
    let expected = role_state(&buy["After"]);
    let avatar = &expected["avatar_inventory"][0];
    let timestamp = avatar[3].as_u64().unwrap();
    assert_eq!(avatar, &json!([0, 39000, 3, timestamp, 1, 0]));
    assert_eq!(expected["cera"], 0);
    assert_eq!(world(&buy["After"])["AccountCera"][&owner], 0);
    let clock = Arc::new(Clock(
        AtomicU64::new(timestamp * 1000),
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
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
        None,
    )
    .unwrap();
    eprintln!("AVATAR_PAID_STAGE:selection");
    let mut client = paid_connection(auth_address, address);
    let body = decode(&buy["Body"]);
    assert_eq!(body.len(), 19);
    assert_eq!(body[6], 3);
    assert_eq!(u32::from_le_bytes(body[7..11].try_into().unwrap()), 120038);
    // Same exact purchase cannot debit without selected current owner or while entry pending.
    let no_selection = snapshot(&mut sql);
    let denied = client.exchange(64, &body);
    assert!(
        !denied
            .iter()
            .any(|f| f[0] == 1 && op(f) == 64 && f[16] == 1)
    );
    assert_eq!(snapshot(&mut sql), no_selection);
    assert!(
        client
            .exchange(4, &[0, 0])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    let pending_selection = snapshot(&mut sql);
    let denied = client.exchange(64, &body);
    assert!(
        !denied
            .iter()
            .any(|f| f[0] == 1 && op(f) == 64 && f[16] == 1)
    );
    assert_eq!(snapshot(&mut sql), pending_selection);
    client.exchange(1715, &[0; 16]);
    let baseline = snapshot(&mut sql);
    let prior = role_state(&baseline);
    assert_eq!(prior["cera"], 1320);
    assert!(
        prior
            .get("avatar_inventory")
            .is_none_or(|v| v.as_array().is_some_and(|a| a.is_empty()))
    );
    eprintln!("AVATAR_PAID_STAGE:wrong-period");
    let wrong = case("wrong-period");
    compare_paid(&client.exchange(64, &decode(&wrong["Body"])), wrong);
    assert_eq!(snapshot(&mut sql), baseline);
    let mut wrong_ability = body.clone();
    wrong_ability[5] = 255;
    compare_paid(&client.exchange(64, &wrong_ability), wrong);
    assert_eq!(snapshot(&mut sql), baseline);
    eprintln!("AVATAR_PAID_STAGE:rollback");
    sql.query_drop("CREATE TRIGGER avatar_paid_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic avatar payment failure'").unwrap();
    let rejected = client.exchange(64, &body);
    sql.query_drop("DROP TRIGGER avatar_paid_fault").unwrap();
    compare_paid(&rejected, wrong);
    assert_eq!(snapshot(&mut sql), baseline);
    eprintln!("AVATAR_PAID_STAGE:payment");
    let bought = client.exchange(64, &body);
    compare_paid(&bought, buy);
    let paid = snapshot(&mut sql);
    let state = role_state(&paid);
    let mut desired = prior;
    desired["avatar_inventory"] = expected["avatar_inventory"].clone();
    desired["cera"] = json!(0);
    assert_eq!(state, desired);
    let mut globals = world(&baseline);
    globals["AccountCera"][&owner] = json!(0);
    assert_eq!(world(&paid), globals);
    assert_eq!(paid["Accounts"], baseline["Accounts"]);
    assert_eq!(paid["Documents"], baseline["Documents"]);
    assert_eq!(paid["Characters"].as_array().unwrap().len(), 1);
    assert_eq!(
        paid["Revision"].as_i64().unwrap() - baseline["Revision"].as_i64().unwrap(),
        1
    );
    eprintln!("AVATAR_PAID_STAGE:repeat-reconnect");
    let repeat = case("second-unfunded");
    compare_paid(&client.exchange(64, &body), repeat);
    assert_eq!(snapshot(&mut sql), paid);
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    drop(client);
    let mut fresh = paid_connection(auth_address, address);
    let selected = fresh.exchange(4, &[0, 0]);
    let ready = fresh.exchange(1715, &[0; 16]);
    assert!(
        selected
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    let source_entry = source["Entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["Label"] == "paid-fresh")
        .unwrap();
    let expected_avatar_frames = source_entry["Selection"]
        .as_array()
        .unwrap()
        .iter()
        .chain(source_entry["Ready"].as_array().unwrap())
        .filter(|v| avatar_bag_frame(&decode(v)))
        .collect::<Vec<_>>();
    let actual_avatar_frames = selected
        .iter()
        .chain(&ready)
        .filter(|f| avatar_bag_frame(f))
        .collect::<Vec<_>>();
    assert!(!expected_avatar_frames.is_empty());
    assert_eq!(actual_avatar_frames.len(), expected_avatar_frames.len());
    for (got, want) in actual_avatar_frames.into_iter().zip(expected_avatar_frames) {
        compare_frame(got, want);
    }
    let reselected = snapshot(&mut sql);
    assert_eq!(
        role_state(&reselected)["avatar_inventory"],
        expected["avatar_inventory"]
    );
    assert_eq!(role_state(&reselected)["cera"], 0);
    compare_paid(&fresh.exchange(64, &body), case("fresh-unfunded"));
    assert_eq!(snapshot(&mut sql), reselected);
    fresh.send(3, &[0]);
    assert_eq!(fresh.frame()[..3], [1, 3, 0]);
    drop(fresh);
    drop(game);
    drop(auth);
    println!(
        "NATIVE_ORDINARY_GRADE_ONE_AVATAR_PAID_PASS controlled-balance=1 paid-C64=1 ordinary-grade1=1 rollback=1 repeat=1 source-reselect=1 no-extra-state=1"
    );
}
