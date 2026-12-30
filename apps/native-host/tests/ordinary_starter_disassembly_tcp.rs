// Reuse the original isolated SQL/auth/TCP fixture helpers. The selected
// test starts with the source-created role, not a pre-held material grant.
include!("arad_box_shop_tcp.rs");

#[test]
#[ignore = "actual source-created ordinary shoulder C19/C36/C26; isolated MySQL Actions only"]
fn source_ordinary_starter_disassembly_native() {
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
    assert_eq!(source["OrdinaryStarterDisassembly"], true);
    assert_eq!(source["Settings"]["MasterEnabled"], false);
    assert_eq!(source["Item"], 14400);
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let steps = source["Steps"].as_array().unwrap();
    let find = |name: &str| steps.iter().find(|step| step["Name"] == name).unwrap();
    let moved = find("ordinary-unequip");
    let town = find("ordinary-town");
    let spent = find("ordinary-disassembly");
    let slot = u16::try_from(source["Destination"].as_u64().unwrap()).unwrap();
    assert!((9..=40).contains(&slot));
    let original = gear_role(&source["Initial"]);
    assert_eq!(
        (original.account_id.as_str(), original.job, original.level),
        (owner.as_str(), 2, 1)
    );
    let state = original.state().unwrap();
    assert_eq!(state["grow_type"], 1);
    assert!(
        state["equipment"]
            .as_array()
            .unwrap()
            .contains(&json!([12, 14400]))
    );
    assert!(
        !state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r[1] == 14400)
    );
    let database = std::env::var("RUST_STARTER_DISASSEMBLY_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_starter_disassembly_rust_")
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
    let world =
        |snap: &Value| serde_json::from_str::<Value>(snap["Globals"].as_str().unwrap()).unwrap();
    let entries = source["Entries"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    let first_time = entries[0]["Now"].as_u64().unwrap();
    let activity_path =
        std::path::PathBuf::from(std::env::var("CSHARP_ARAD_BOX_SHOP_JSON").unwrap())
            .with_file_name("starter-disassembly-activity.json");
    std::fs::write(&activity_path, source["Settings"].to_string()).unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(first_time), AtomicU64::new(1_000_000)));
    let set_time = |step: &Value| {
        let now = step["Now"].as_u64().unwrap();
        clock.0.store(now, Ordering::SeqCst);
        clock
            .1
            .store(1_000_000 + now - first_time, Ordering::SeqCst);
    };
    let pending = Arc::new(PendingLogins::default());
    let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = auth_listener.local_addr().unwrap();
    let auth = AuthHttpServer::start_with_clock(
        auth_listener,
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
        Some(activity_path),
    )
    .unwrap();
    eprintln!("STARTER_DISASSEMBLY_STAGE:selection");
    let mut client = connect(auth_address, address, &entries[0]);
    for setup in steps
        .iter()
        .filter(|s| s["Setup"] == true && s["Label"] == "starter-disassembly")
    {
        set_time(setup);
        let opcode = setup["Opcode"].as_u64().unwrap() as u16;
        let frames = client.exchange(opcode, &decode(&setup["Body"]));
        if opcode == 4 {
            assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
        }
    }
    eprintln!("STARTER_DISASSEMBLY_STAGE:unequip");
    set_time(moved);
    let frames = client.exchange(19, &decode(&moved["Body"]));
    assert!(
        frames
            .iter()
            .any(|f| f[0] == 1 && op(f) == 19 && f[16] == 1)
    );
    let held = snapshot(&mut sql);
    let state = role_state(&held);
    assert!(
        state["inventory"]
            .as_array()
            .unwrap()
            .contains(&json!([slot, 14400, 1]))
    );
    assert!(
        !state["equipment"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r[0] == 12 || r[1] == 14400)
    );
    assert_eq!(state["equipment"], role_state(&moved["After"])["equipment"]);
    eprintln!("STARTER_DISASSEMBLY_STAGE:town");
    set_time(town);
    let frames = client.exchange(36, &decode(&town["Body"]));
    let arrival = frames.iter().find(|f| f[0] == 0 && op(f) == 23).unwrap();
    assert_eq!(u32::from_le_bytes(arrival[18..22].try_into().unwrap()), 40);
    assert_eq!(arrival[22], 1);
    let native_town = snapshot(&mut sql);
    let before_state = role_state(&native_town);
    assert!(
        before_state["inventory"]
            .as_array()
            .unwrap()
            .contains(&json!([slot, 14400, 1]))
    );
    let before_world = world(&native_town);
    let pool = &before_world["AccountFixedMaterials"][&owner];
    assert_eq!(pool["Counts"], json!(vec![0i64; 12]));
    let request = decode(&spent["Body"]);
    assert_eq!(
        request,
        [0, 255, 255, 11, 0, 0, 0, 1, slot as u8, (slot >> 8) as u8]
    );
    let duplicate = vec![
        0,
        255,
        255,
        11,
        0,
        0,
        0,
        2,
        slot as u8,
        (slot >> 8) as u8,
        slot as u8,
        (slot >> 8) as u8,
    ];
    set_time(spent);
    eprintln!("STARTER_DISASSEMBLY_STAGE:invalid");
    let invalid = client.exchange(26, &duplicate);
    let invalid_source = source["Invalid"].as_array().unwrap();
    assert_eq!(invalid.len(), invalid_source.len());
    for (f, expected) in invalid.iter().zip(invalid_source) {
        compare_frame(f, expected);
    }
    assert_eq!(snapshot(&mut sql), native_town);
    eprintln!("STARTER_DISASSEMBLY_STAGE:rollback");
    sql.query_drop("CREATE TRIGGER starter_disassembly_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated starter disassembly rollback'").unwrap();
    let fault = client.exchange(26, &request);
    sql.query_drop("DROP TRIGGER starter_disassembly_fault")
        .unwrap();
    assert!(
        fault
            .iter()
            .any(|f| f[0] == 1 && op(f) == 26 && f[16..] == [0, 20, 0])
    );
    assert_eq!(snapshot(&mut sql), native_town);
    eprintln!("STARTER_DISASSEMBLY_STAGE:actual");
    let actual = client.exchange(26, &request);
    let actual_ack = actual.iter().find(|f| f[0] == 1 && op(f) == 26).unwrap();
    assert_eq!(actual_ack.len(), 44);
    let quantity = u32::from_le_bytes(actual_ack[30..34].try_into().unwrap());
    assert!((5..=10).contains(&quantity));
    let expected = spent["Frames"].as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    // Source and native draw their own trusted random range. Normalize
    // only the one original 3037 quantity, not a slot, id, flag or result.
    let source_quantity = u32::try_from(source["Quantity"].as_u64().unwrap()).unwrap();
    assert!((5..=10).contains(&source_quantity));
    for (f, want) in actual.iter().zip(expected) {
        let mut expected = decode(want);
        assert_eq!((f[0], op(f)), (expected[0], op(&expected)));
        assert_eq!((f[15], expected[15]), (0, 0));
        if f[0] == 1 && op(f) == 26 {
            assert_eq!(
                u32::from_le_bytes(expected[30..34].try_into().unwrap()),
                source_quantity
            );
            expected[30..34].copy_from_slice(&quantity.to_le_bytes());
        }
        if f[0] == 0 && op(f) == 13 {
            let count = u16::from_le_bytes(expected[19..21].try_into().unwrap()) as usize;
            assert_eq!(expected.len(), 21 + 153 * count);
            let mut found = 0;
            for row in expected[21..].chunks_exact_mut(153) {
                if u16::from_le_bytes(row[0..2].try_into().unwrap()) == 367 {
                    assert_eq!(u32::from_le_bytes(row[2..6].try_into().unwrap()), 3037);
                    assert_eq!(
                        u32::from_le_bytes(row[6..10].try_into().unwrap()),
                        source_quantity
                    );
                    row[6..10].copy_from_slice(&quantity.to_le_bytes());
                    found += 1;
                }
            }
            assert_eq!(found, 1);
        }
        expected[11..13].copy_from_slice(&f[11..13]);
        let checksum = dof100_wire::checksum(&expected[11..]);
        expected[7..11].copy_from_slice(&checksum.to_le_bytes());
        assert!(
            f == &expected,
            "exact source C26 publication except original independent draw"
        );
    }
    eprintln!("STARTER_DISASSEMBLY_STAGE:physical");
    let after = snapshot(&mut sql);
    assert_eq!(
        after["Revision"].as_i64().unwrap() - native_town["Revision"].as_i64().unwrap(),
        1
    );
    let mut expected_world = before_world.clone();
    expected_world["AccountFixedMaterials"][&owner]["Revision"] =
        json!(pool["Revision"].as_i64().unwrap() + 1);
    expected_world["AccountFixedMaterials"][&owner]["Counts"][4] = json!(quantity);
    expected_world["AccountFixedMaterials"][&owner]["Counts"][6] = json!(1);
    assert_eq!(world(&after), expected_world);
    for field in ["Accounts", "Documents"] {
        assert_eq!(after[field], native_town[field]);
    }
    let mut expected_state = before_state;
    let rows = expected_state["inventory"].as_array_mut().unwrap();
    rows.retain(|r| r[0] != slot);
    if let Some(meta) = expected_state
        .get_mut("durability")
        .and_then(Value::as_object_mut)
    {
        meta.shift_remove(&slot.to_string());
    }
    assert_eq!(role_state(&after), expected_state);
    let mut source_after = world(&spent["After"]);
    source_after["AccountFixedMaterials"][&owner]["Counts"][4] = json!(quantity);
    // Native may have original selection revision differences; compare
    // exact source fixed wallet, not a synthetic preseeded native result.
    assert_eq!(
        world(&after)["AccountFixedMaterials"][&owner],
        source_after["AccountFixedMaterials"][&owner]
    );
    eprintln!("STARTER_DISASSEMBLY_STAGE:repeat");
    let repeated = client.exchange(26, &request);
    let repeat_source = source["Repeat"].as_array().unwrap();
    assert_eq!(repeated.len(), repeat_source.len());
    for (f, want) in repeated.iter().zip(repeat_source) {
        compare_frame(f, want);
    }
    assert_eq!(snapshot(&mut sql), after);
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    drop(client);
    std::thread::sleep(Duration::from_millis(1200));
    eprintln!("STARTER_DISASSEMBLY_STAGE:reconnect");
    set_time(&entries[1]);
    let mut client = connect(auth_address, address, &entries[1]);
    for setup in steps
        .iter()
        .filter(|s| s["Setup"] == true && s["Label"] == "starter-disassembly-reconnect")
    {
        set_time(setup);
        let opcode = setup["Opcode"].as_u64().unwrap() as u16;
        let frames = client.exchange(opcode, &decode(&setup["Body"]));
        if opcode == 4 {
            assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
        }
    }
    let resumed = snapshot(&mut sql);
    assert_eq!(
        world(&resumed)["AccountFixedMaterials"],
        expected_world["AccountFixedMaterials"]
    );
    assert!(
        !role_state(&resumed)["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r[0] == slot || r[1] == 14400 || r[1] == 3037 || r[1] == 10100115)
    );
    let projected = store.account_snapshot(&owner).unwrap();
    let selected = projected
        .characters
        .iter()
        .find(|r| r.id == original.id)
        .unwrap();
    let inventory = dof100_native_host::inventory::main_bag_body(
        &projected,
        selected,
        (clock.0.load(Ordering::SeqCst) / 1000) as i64,
    )
    .unwrap();
    let count = u16::from_le_bytes(inventory[3..5].try_into().unwrap()) as usize;
    assert_eq!(inventory.len(), 5 + 153 * count);
    for (slot, item, qty) in [(367u16, 3037u32, quantity), (369, 10100115, 1)] {
        assert_eq!(
            inventory[5..]
                .chunks_exact(153)
                .filter(|r| u16::from_le_bytes(r[0..2].try_into().unwrap()) == slot
                    && u32::from_le_bytes(r[2..6].try_into().unwrap()) == item
                    && u32::from_le_bytes(r[6..10].try_into().unwrap()) == qty)
                .count(),
            1
        );
    }
    client.send(3, &[0]);
    assert_eq!(client.frame()[..3], [1, 3, 0]);
    drop(client);
    drop(game);
    drop(auth);
    println!(
        "NATIVE_STARTER_DISASSEMBLY_PASS C19=true C36=true C26=true rollback=true repeat=true reconnect=true fixed-atomic=true"
    );
}
