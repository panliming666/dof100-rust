include!("myth_light_fd72_tcp.rs");

#[test]
#[ignore = "fd72 original C19 lock recovery through real authenticated TCP; isolated MySQL"]
fn actual_fd72_custody_replay_native_tcp() {
    let data = std::fs::read(std::env::var("CSHARP_CUSTODY_REPLAY_JSON").unwrap()).unwrap();
    assert!(data.len() < 134_217_728);
    let source: Value = serde_json::from_slice(&data).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 17);
    let owner = source["Owner"].as_str().unwrap();
    let database = std::env::var("RUST_CUSTODY_REPLAY_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_custody_replay_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CUSTODY_REPLAY_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let login_password = std::env::var("RUST_CUSTODY_REPLAY_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_CUSTODY_REPLAY_MAC").unwrap();
    assert!(
        user.starts_with("cn100_audit_")
            && password.len() == 48
            && login_password.len() == 48
            && mac.len() == 12
    );
    let store = Arc::new(
        NativeMysqlStore::open(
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
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    let (mut commands, mut frames, mut saves) = (0, 0, 0);
    for (index, case) in cases
        .iter()
        .enumerate()
        .filter(|(_, v)| v["Getter"] == false && v["Stop"].as_i64() == Some(-1))
    {
        eprintln!("CUSTODY_TCP_CHECKPOINT index={index}");
        install(&mut sql, &case["Initial"]);
        let now = case["NowMillis"].as_u64().unwrap();
        let clock = Arc::new(Clock {
            now: AtomicU64::new(now),
        });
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
            clock,
            Arc::new(observed_arad::ObservedArad::new(owner, &case["EntryEntropy"]).unwrap()),
        )
        .unwrap();
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        frame(&mut stream).unwrap();
        client(
            &mut stream,
            585,
            &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
        );
        client(&mut stream, 8, &[]);
        barrier(&mut stream, false, true);
        client(&mut stream, 4, &[0, 0]);
        barrier(&mut stream, true, true);
        checkpoint(&mut sql, &case["AfterEntry"]);
        assert_eq!(
            case["Before"], case["AfterEntry"],
            "TCP cases require actual original C4 with no hidden mutation"
        );
        client(&mut stream, 19, &bytes(&case["Body"]));
        for expected in case["Frames"].as_array().unwrap() {
            let expected = bytes(expected);
            let actual = frame(&mut stream).unwrap();
            assert_eq!(
                &actual[..7],
                &expected[..7],
                "full source frame kind and size at {index}"
            );
            assert_eq!(
                &actual[13..],
                &expected[13..],
                "full source payload at {index}"
            );
            assert_eq!(
                dof100_wire::checksum(&actual[11..]).to_le_bytes(),
                actual[7..11]
            );
            frames += 1;
        }
        barrier(&mut stream, true, false);
        checkpoint(&mut sql, &case["After"]);
        let rows: Vec<String> = sql
            .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
            .unwrap();
        for (raw, original) in rows.iter().zip(case["After"]["Rows"].as_array().unwrap()) {
            let actual: CharacterRecord = serde_json::from_str(raw).unwrap();
            let original: CharacterRecord = serde_json::from_value(original.clone()).unwrap();
            assert_eq!(
                actual.state_json, original.state_json,
                "all physical raw SQL strings at {index}"
            );
        }
        if case["Saved"] == true {
            saves += 1;
        }
        commands += 1;
        drop(stream);
        server.stop();
        checkpoint(&mut sql, &case["After"]);
    }
    assert_eq!((commands, frames, saves), (13, 80, 6));
    println!(
        "\nNATIVE_FD72_CUSTODY_REPLAY_TCP_PASS commands=13 frames=80 saves=6 real-auth-c4=true raw-sql=true"
    );
}
