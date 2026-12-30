// Actual #495 source-controlled prior gear/wallet, existing paid C64, C81.
// No preheld tool, natural-acquisition claim or real third-party identity.
include!("arad_box_shop_tcp.rs");

#[test]
#[ignore = "actual source #495 owner, paid C64 and C81; isolated local SQL"]
fn source_ordinary_quality81_native() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ARAD_BOX_SHOP_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    assert_eq!(source["OrdinaryQuality81"], true);
    assert_eq!(source["ControlledPriorGear"], true);
    assert_eq!(source["ControlledPriorBalance"], true);
    assert_eq!(source["Settings"]["MasterEnabled"], false);
    assert_eq!(
        (
            source["Item"].as_u64().unwrap(),
            source["Tool"].as_u64().unwrap(),
            source["Product"].as_u64().unwrap()
        ),
        (31001, 15, 100018)
    );
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let original = gear_role(&source["Initial"]);
    assert_eq!(
        (original.account_id.as_str(), original.job, original.level),
        (owner.as_str(), 2, 1)
    );
    let initial = original.state().unwrap();
    let target = u16::try_from(source["TargetSlot"].as_u64().unwrap()).unwrap();
    let material = u16::try_from(source["MaterialSlot"].as_u64().unwrap()).unwrap();
    assert_eq!(initial["cera"], 150);
    assert_eq!(initial["grow_type"], 1);
    assert!(
        initial["inventory"]
            .as_array()
            .unwrap()
            .contains(&json!([target, 31001, 1]))
    );
    assert!(
        !initial["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v[1] == 15)
    );
    let database = std::env::var("RUST_QUALITY81_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_quality81_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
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
    let entries = source["Entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    let steps = source["Steps"].as_array().unwrap();
    let buy = steps.iter().find(|s| s["Name"] == "paid-tool").unwrap();
    let adjust = steps
        .iter()
        .find(|s| s["Name"] == "quality-confirm")
        .unwrap();
    let first_time = entries[0]["Now"].as_u64().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(first_time), AtomicU64::new(1_000_000)));
    let set_time = |s: &Value| {
        let now = s["Now"].as_u64().unwrap();
        clock.0.store(now, Ordering::SeqCst);
        clock
            .1
            .store(1_000_000 + now - first_time, Ordering::SeqCst);
    };
    let path = std::path::PathBuf::from(std::env::var("CSHARP_ARAD_BOX_SHOP_JSON").unwrap())
        .with_file_name("quality81-activity.json");
    std::fs::write(&path, source["Settings"].to_string()).unwrap();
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
        Some(path),
    )
    .unwrap();
    let deny = |frames: &[Vec<u8>]| {
        assert_eq!(frames.len(), 1);
        assert_eq!((frames[0][0], op(&frames[0])), (1, 81));
        assert_eq!(&frames[0][16..], &[0, 19, 0]);
    };
    eprintln!("QUALITY81_STAGE:selection");
    let mut client = connect(auth_address, address, &entries[0]);
    for s in steps
        .iter()
        .filter(|s| s["Setup"] == true && s["Label"] == "quality81")
    {
        set_time(s);
        let opcode = s["Opcode"].as_u64().unwrap() as u16;
        let frames = client.exchange(opcode, &decode(&s["Body"]));
        if opcode == 4 {
            assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
        }
    }
    let before_buy = snapshot(&mut sql);
    let state = role_state(&before_buy);
    assert_eq!(state["cera"], 150);
    assert!(
        !state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r[1] == 15)
    );
    let request = decode(&adjust["Body"]);
    assert_eq!(request.len(), 10);
    assert_eq!(u16::from_le_bytes(request[..2].try_into().unwrap()), target);
    assert_eq!(u32::from_le_bytes(request[2..6].try_into().unwrap()), 31001);
    assert_eq!(
        u32::from_le_bytes(request[6..10].try_into().unwrap()),
        u32::from(material)
    );
    deny(&client.exchange(81, &request));
    assert_eq!(snapshot(&mut sql), before_buy);
    eprintln!("QUALITY81_STAGE:paid-tool");
    set_time(buy);
    let purchase = client.exchange(64, &decode(&buy["Body"]));
    assert!(
        purchase
            .iter()
            .any(|f| f[0] == 1 && op(f) == 64 && f[16] == 1)
    );
    let paid = snapshot(&mut sql);
    let held = role_state(&paid);
    assert_eq!(
        paid["Revision"].as_i64().unwrap() - before_buy["Revision"].as_i64().unwrap(),
        1
    );
    assert_eq!(held["inventory"], role_state(&buy["After"])["inventory"]);
    assert_eq!(held["cera"], 0);
    assert!(
        held["inventory"]
            .as_array()
            .unwrap()
            .contains(&json!([material, 15, 1]))
    );
    assert!(
        held["inventory"]
            .as_array()
            .unwrap()
            .contains(&json!([target, 31001, 1]))
    );
    assert!(held["equipment_craft"].get(target.to_string()).is_none());
    eprintln!("QUALITY81_STAGE:deselected");
    assert!(
        client
            .exchange(7, &[])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 7 && f[16] == 1)
    );
    let detached = snapshot(&mut sql);
    deny(&client.exchange(81, &request));
    assert_eq!(snapshot(&mut sql), detached);
    assert!(
        client
            .exchange(4, &[0, 0])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    let entry_pending = snapshot(&mut sql);
    deny(&client.exchange(81, &request));
    assert_eq!(snapshot(&mut sql), entry_pending);
    client.exchange(1715, &[0; 16]);
    let baseline = snapshot(&mut sql);
    let prior = role_state(&baseline);
    assert_eq!(prior["inventory"], held["inventory"]);
    assert_eq!(prior["cera"], 0);
    eprintln!("QUALITY81_STAGE:wrong-target");
    set_time(adjust);
    let mut wrong = request.clone();
    wrong[2..6].copy_from_slice(&31002u32.to_le_bytes());
    let frames = client.exchange(81, &wrong);
    deny(&frames);
    let expected = source["Wrong"].as_array().unwrap();
    assert_eq!(expected.len(), frames.len());
    for (f, e) in frames.iter().zip(expected) {
        compare_frame(f, e);
    }
    assert_eq!(snapshot(&mut sql), baseline);
    eprintln!("QUALITY81_STAGE:rollback");
    sql.query_drop("CREATE TRIGGER quality81_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated ordinary quality rollback'").unwrap();
    let fault = client.exchange(81, &request);
    sql.query_drop("DROP TRIGGER quality81_fault").unwrap();
    deny(&fault);
    assert_eq!(snapshot(&mut sql), baseline);
    eprintln!("QUALITY81_STAGE:confirm");
    let frames = client.exchange(81, &request);
    let after = snapshot(&mut sql);
    let state = role_state(&after);
    let quality = u32::try_from(
        state["equipment_craft"][target.to_string()]["Quality"]
            .as_u64()
            .unwrap(),
    )
    .unwrap();
    let source_quality = u32::try_from(source["Quality"].as_u64().unwrap()).unwrap();
    for q in [quality, source_quality] {
        assert!(q == 999_999_998 || (999_999_893..=999_999_992).contains(&q));
    }
    let expected = adjust["Frames"].as_array().unwrap();
    assert_eq!(frames.len(), 3);
    assert_eq!(frames.len(), expected.len());
    for (f, want) in frames.iter().zip(expected) {
        let mut e = decode(want);
        assert_eq!((f[0], op(f), f[15]), (e[0], op(&e), e[15]));
        assert_eq!(f[15], 0);
        if f[0] == 0 && op(f) == 14 && u16::from_le_bytes(e[19..21].try_into().unwrap()) == target {
            assert_eq!(
                u32::from_le_bytes(e[25..29].try_into().unwrap()),
                source_quality
            );
            e[25..29].copy_from_slice(&quality.to_le_bytes());
        }
        e[11..13].copy_from_slice(&f[11..13]);
        let crc = dof100_wire::checksum(&e[11..]);
        e[7..11].copy_from_slice(&crc.to_le_bytes());
        assert!(
            f == &e,
            "source exact C81/N14 except independent original quality draw"
        );
    }
    eprintln!("QUALITY81_STAGE:physical");
    let mut expected_state = prior;
    expected_state["inventory"]
        .as_array_mut()
        .unwrap()
        .retain(|r| r[0] != material);
    if expected_state["equipment_craft"].is_null() {
        expected_state["equipment_craft"] = json!({});
    }
    let mut craft = role_state(&adjust["After"])["equipment_craft"][target.to_string()].clone();
    craft["Quality"] = json!(quality);
    expected_state["equipment_craft"][target.to_string()] = craft;
    assert_eq!(state, expected_state);
    assert_eq!(
        after["Revision"].as_i64().unwrap() - baseline["Revision"].as_i64().unwrap(),
        1
    );
    for field in ["Globals", "Accounts", "Documents"] {
        assert_eq!(after[field], baseline[field]);
    }
    eprintln!("QUALITY81_STAGE:repeat");
    let repeat = client.exchange(81, &request);
    deny(&repeat);
    for (f, e) in repeat.iter().zip(source["Repeat"].as_array().unwrap()) {
        compare_frame(f, e);
    }
    assert_eq!(snapshot(&mut sql), after);
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    drop(client);
    std::thread::sleep(Duration::from_millis(1200));
    eprintln!("QUALITY81_STAGE:reconnect");
    set_time(&entries[1]);
    let mut client = connect(auth_address, address, &entries[1]);
    let mut shown = false;
    for s in steps
        .iter()
        .filter(|s| s["Setup"] == true && s["Label"] == "quality81-reconnect")
    {
        set_time(s);
        let opcode = s["Opcode"].as_u64().unwrap() as u16;
        let frames = client.exchange(opcode, &decode(&s["Body"]));
        if opcode == 4 {
            assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
        }
        for f in frames
            .iter()
            .filter(|f| f[0] == 0 && op(f) == 13 && f[15] == 0 && f.len() >= 21 && f[16] == 0)
        {
            let count = u16::from_le_bytes(f[19..21].try_into().unwrap()) as usize;
            if f.len() != 21 + 153 * count {
                continue;
            }
            if f[21..].chunks_exact(153).any(|r| {
                u16::from_le_bytes(r[..2].try_into().unwrap()) == target
                    && u32::from_le_bytes(r[2..6].try_into().unwrap()) == 31001
                    && u32::from_le_bytes(r[6..10].try_into().unwrap()) == quality
            }) {
                shown = true;
            }
        }
    }
    assert!(shown, "actual C4 main bag quality readback");
    let resumed = snapshot(&mut sql);
    let state = role_state(&resumed);
    assert_eq!(
        state["equipment_craft"][target.to_string()]["Quality"],
        quality
    );
    assert!(
        !state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r[1] == 15)
    );
    let repeat = client.exchange(81, &request);
    deny(&repeat);
    for (f, e) in repeat.iter().zip(source["FreshRepeat"].as_array().unwrap()) {
        compare_frame(f, e);
    }
    assert_eq!(snapshot(&mut sql), resumed);
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    drop(client);
    drop(game);
    drop(auth);
    println!(
        "NATIVE_QUALITY81_PASS controlled-prior=true paid-C64=true C81=true random-range=true rollback=true repeat=true reconnect=true no-extra-state=true"
    );
}
