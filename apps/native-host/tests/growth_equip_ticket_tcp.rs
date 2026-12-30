include!("protection_authority_tcp.rs");
use sha2::{Digest, Sha256};

#[test]
#[ignore = "original HTTP/585/C8/C4 and 17 equipment-slot tickets through actual C44 and C507"]
fn actual_fd72_equipment_slot_ticket_native_tcp() {
    let bytes = std::fs::read(std::env::var("CSHARP_GROWTH_EQUIP_HOST_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_GROWTH_EQUIP_HOST_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], true);
    assert_eq!(source["Cases"].as_array().unwrap().len(), 34);
    run_equipment_ticket_tcp(source);
    println!(
        "\nNATIVE_FD72_GROWTH_EQUIP_TICKET_TCP_PASS rules=17 saves=34 frames=340 repeats=34 reselect=33"
    );
}
fn run_equipment_ticket_tcp(data: Value) {
    let cases = data["Cases"].as_array().unwrap();
    let owner = row(&cases[0]["SelectedBefore"]).account_id;
    let name = std::env::var("RUST_GROWTH_EQUIP_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_growth_equip_rust_")
            .is_some_and(|tail| !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_BAG_PROTECTION_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let login_password = std::env::var("RUST_PROTECTION_AUTHORITY_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_PROTECTION_AUTHORITY_MAC").unwrap();
    assert_eq!(login_password.len(), 32);
    assert_eq!(mac.len(), 12);
    let store = Arc::new(
        NativeMysqlStore::open(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &name,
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
            .db_name(Some(name))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &data["Initial"]);
    let now = data["InitialMillis"].as_u64().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &serde_json::json!({"account":owner,"password":login_password,"mac":mac})
            )
            .unwrap(),
            now
        )
        .unwrap()
        .status,
        200
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = NativeGameServer::start_with_clock_and_arad_entropy(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
        Arc::new(observed_arad::ObservedArad::new(&owner, &data["EntryEntropy"]).unwrap()),
    )
    .unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frame(&mut stream);
    eprintln!("GROWTH_EQUIP_TCP_SETUP roster");
    client(
        &mut stream,
        585,
        &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
    );
    client(&mut stream, 8, &[]);
    barrier(&mut stream, false, true);
    check_equipment_physical(&mut sql, &data["AfterRoster"]);
    eprintln!("GROWTH_EQUIP_TCP_SETUP selection");
    // Replay the original send-time clock, rather than the earlier HTTP clock.
    // The real level-100 C4 creates this mail; all persisted document bytes below
    // retain exact values, including both CreatedAt and ExpiresAt.
    let entry_documents = snapshot(&data["AfterEntry"]);
    let mailbox = entry_documents["Documents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap())
        .find_map(|v| v.strip_prefix("auction-mailbox:"))
        .unwrap();
    let (_, payload) = mailbox.split_once(':').unwrap();
    let mailbox: Value = serde_json::from_str(payload).unwrap();
    let entry_seconds = mailbox["Mails"][0]["CreatedAt"].as_u64().unwrap();
    assert!(entry_seconds >= now / 1000 && entry_seconds - now / 1000 < 60);
    clock.0.store(entry_seconds * 1000, Ordering::SeqCst);
    client(&mut stream, 4, &[0, 0]);
    barrier(&mut stream, true, true);
    check_equipment_physical(&mut sql, &data["AfterEntry"]);
    for (index, case) in cases.iter().enumerate() {
        eprintln!("GROWTH_EQUIP_TCP_CASE index={index}");
        clock
            .0
            .store(case["NowMillis"].as_u64().unwrap(), Ordering::SeqCst);
        check_equipment_physical(&mut sql, &case["BeforeArchive"]);
        if index != 0 {
            let snapshot = store.account_snapshot(&owner).unwrap();
            store
                .save_native_character_no_cera_delta_stage(&snapshot, &row(&case["Archive"]))
                .unwrap();
            client(&mut stream, 7, &[]);
            barrier(&mut stream, false, true);
            client(&mut stream, 8, &[]);
            barrier(&mut stream, false, true);
            client(&mut stream, 4, &[0, 0]);
            barrier(&mut stream, true, true);
        }
        check_equipment_physical(&mut sql, &case["Before"]);
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        let body = decode(&case["Body"]);
        client(&mut stream, opcode, &body);
        for expected in case["Frames"].as_array().unwrap() {
            compare(&frame(&mut stream), expected);
        }
        barrier(&mut stream, true, false);
        check_equipment_physical(&mut sql, &case["After"]);
        client(&mut stream, opcode, &body);
        for expected in case["RepeatFrames"].as_array().unwrap() {
            compare(&frame(&mut stream), expected);
        }
        barrier(&mut stream, true, false);
        check_equipment_physical(&mut sql, &case["AfterRepeat"]);
    }
    drop(stream);
    server.stop();
    check_equipment_physical(&mut sql, &data["AfterClose"]);
}

fn check_equipment_physical(sql: &mut Conn, original: &Value) {
    let mut expected = snapshot(original);
    for document in expected["Documents"].as_array_mut().unwrap() {
        let mut parts = document.as_str().unwrap().splitn(3, ':');
        let key = parts.next().unwrap();
        let revision = parts.next().unwrap();
        let payload = parts.next().unwrap();
        if key == "auction-mailbox" {
            // This typed document uses the existing native UTF-8 JSON writer.
            // Translate only JSON string escaping; retain every field, order,
            // number, mail timestamp, key and revision. Role raw CAS strings,
            // world authority and all other document bytes remain untouched.
            let payload: Value = serde_json::from_str(payload).unwrap();
            *document = Value::String(format!("{key}:{revision}:{payload}"));
        }
    }
    check_physical(sql, &Value::String(expected.to_string()));
}
