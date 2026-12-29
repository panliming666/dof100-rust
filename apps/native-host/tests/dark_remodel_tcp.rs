include!("protection_authority_tcp.rs");
use sha2::{Digest, Sha256};
#[test]
#[ignore = "actual original HTTP/585/C8/C4, 35 selection templates and 70 complete C160 request frames"]
fn actual_fd72_dark_remodel_native_tcp() {
    let bytes = std::fs::read(std::env::var("CSHARP_DARK_REMODEL_HOST_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_DARK_REMODEL_HOST_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], true);
    run_remodel_tcp(source);
    println!(
        "\nNATIVE_FD72_DARK_REMODEL_TCP_PASS templates=35 cases=70 frames=210 c44-negative=1 reselections=69"
    );
}
fn run_remodel_tcp(data: Value) {
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 70);
    let owner = row(&cases[0]["SelectedBefore"]).account_id;
    let name = std::env::var("RUST_DARK_REMODEL_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_dark_remodel_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_BAG_PROTECTION_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let login_password = std::env::var("RUST_PROTECTION_AUTHORITY_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_PROTECTION_AUTHORITY_MAC").unwrap();
    assert!(login_password.len() == 32 && mac.len() == 12);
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
    eprintln!("DARK_REMODEL_TCP_SETUP hello");
    frame(&mut stream);
    client(
        &mut stream,
        585,
        &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
    );
    eprintln!("DARK_REMODEL_TCP_SETUP roster");
    client(&mut stream, 8, &[]);
    barrier(&mut stream, false, true);
    check_physical(&mut sql, &data["AfterRoster"]);
    eprintln!("DARK_REMODEL_TCP_SETUP selection");
    client(&mut stream, 4, &[0, 0]);
    barrier(&mut stream, true, true);
    eprintln!("DARK_REMODEL_TCP_SETUP selected");
    check_physical(&mut sql, &data["AfterEntry"]);
    client(&mut stream, 44, &decode(&data["C44Probe"]["Body"]));
    eprintln!("DARK_REMODEL_TCP_SETUP c44-negative");
    for expected in data["C44Probe"]["Frames"].as_array().unwrap() {
        compare(&frame(&mut stream), expected);
    }
    barrier(&mut stream, true, false);
    check_physical(&mut sql, &data["C44Probe"]["After"]);
    for (index, case) in cases.iter().enumerate() {
        eprintln!("DARK_REMODEL_TCP_CASE index={index}");
        clock
            .0
            .store(case["NowMillis"].as_u64().unwrap(), Ordering::SeqCst);
        check_physical(&mut sql, &case["BeforeArchive"]);
        if index != 0 {
            let snapshot = store.account_snapshot(&owner).unwrap();
            let archived = row(&case["Archive"]);
            store
                .save_native_character_no_cera_delta_stage(&snapshot, &archived)
                .unwrap();
            client(&mut stream, 7, &[]);
            barrier(&mut stream, false, true);
            client(&mut stream, 8, &[]);
            barrier(&mut stream, false, true);
            client(&mut stream, 4, &[0, 0]);
            barrier(&mut stream, true, true);
        }
        check_physical(&mut sql, &case["Before"]);
        client(&mut stream, 160, &decode(&case["Body"]));
        for expected in case["Frames"].as_array().unwrap() {
            compare(&frame(&mut stream), expected);
        }
        barrier(&mut stream, true, false);
        check_physical(&mut sql, &case["After"]);
    }
    drop(stream);
    server.stop();
    check_physical(&mut sql, &data["AfterClose"]);
}
