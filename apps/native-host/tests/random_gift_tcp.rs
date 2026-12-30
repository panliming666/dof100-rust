include!("protection_authority_tcp.rs");
use sha2::{Digest, Sha256};
#[path = "support/random_gift_observed.rs"]
mod random_gift_observed;

#[test]
#[ignore = "actual fd72 HTTP/585/C8/C4, selection and batch, source repeat/full/lock/SQL refusal with full state"]
fn actual_fd72_random_gift_native_tcp() {
    run_random_tcp(false);
}
#[test]
#[ignore = "actual full positive-pool first-fit then later-failed batch network and state"]
fn actual_fd72_random_gift_late_batch_tcp() {
    run_random_tcp(true);
}
fn run_random_tcp(late: bool) {
    let bytes = std::fs::read(
        std::env::var(if late {
            "CSHARP_RANDOM_GIFT_LATE_JSON"
        } else {
            "CSHARP_RANDOM_GIFT_HOST_JSON"
        })
        .unwrap(),
    )
    .unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var(if late {
            "CSHARP_RANDOM_GIFT_LATE_SHA256"
        } else {
            "CSHARP_RANDOM_GIFT_HOST_SHA256"
        })
        .unwrap()
    );
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Host"], true);
    let cases = source["Cases"].as_array().unwrap();
    if late {
        assert_eq!(source["LateBag"], true);
        assert!((1..=32).contains(&cases.len()));
        assert_eq!(cases.last().unwrap()["Saved"], false);
    } else {
        assert_eq!(cases.len(), 29);
    }
    let count = if late { cases.len() } else { 26 };
    let owner = row(&cases[0]["SelectedBefore"]).account_id;
    let database = std::env::var("RUST_GOLDEN_CAPSULE_TEST_DATABASE").unwrap();
    assert!(database.strip_prefix("dnf100_golden_rust_").is_some_and(
        |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    ));
    let user = std::env::var("RUST_GOLDEN_CAPSULE_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let login_password = std::env::var("RUST_GOLDEN_CAPSULE_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_GOLDEN_CAPSULE_MAC").unwrap();
    assert_eq!(login_password.len(), 48);
    assert_eq!(mac.len(), 12);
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
    seed(&mut sql, &source["Initial"]);
    let now = source["InitialMillis"].as_u64().unwrap();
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
    let gift_entropy = Arc::new(random_gift_observed::ObservedRandomGift::new(
        &cases[..count],
    ));
    let server = NativeGameServer::start_with_clock_and_gift_entropy(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
        Some(Arc::new(
            observed_arad::ObservedArad::new(&owner, &source["EntryEntropy"]).unwrap(),
        )),
        gift_entropy.clone(),
    )
    .unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    frame(&mut stream);
    client(
        &mut stream,
        585,
        &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
    );
    client(&mut stream, 8, &[]);
    barrier(&mut stream, false, true);
    check_physical(&mut sql, &source["AfterRoster"]);
    client(&mut stream, 4, &[0, 0]);
    barrier(&mut stream, true, true);
    check_physical(&mut sql, &source["AfterEntry"]);
    let mut frames = 0;
    for (index, case) in cases.iter().take(count).enumerate() {
        eprintln!("RANDOM_GIFT_TCP_CASE index={index}");
        assert!(case["FailAt"].is_null());
        clock
            .0
            .store(case["NowMillis"].as_u64().unwrap(), Ordering::SeqCst);
        if let Some(setup) = source["Setup"]
            .as_array()
            .unwrap()
            .iter()
            .find(|setup| setup["CaseIndex"].as_u64() == Some(index as u64))
        {
            check_physical(&mut sql, &setup["Before"]);
            let state = store.account_snapshot(&owner).unwrap();
            let id = row(&setup["Archive"]).id;
            let after_archive = snapshot(&setup["AfterArchive"]);
            let archived: CharacterRecord = after_archive["Characters"]
                .as_array()
                .unwrap()
                .iter()
                .map(|raw| serde_json::from_str::<CharacterRecord>(raw.as_str().unwrap()).unwrap())
                .find(|row| row.id == id)
                .unwrap();
            store
                .save_native_character_no_cera_delta_stage(&state, &archived)
                .unwrap();
            check_physical(&mut sql, &setup["AfterArchive"]);
            client(&mut stream, 7, &[]);
            barrier(&mut stream, false, true);
            client(&mut stream, 8, &[]);
            barrier(&mut stream, false, true);
            client(&mut stream, 4, &[0, 0]);
            barrier(&mut stream, true, true);
            check_physical(&mut sql, &setup["After"]);
        }
        check_physical(&mut sql, &case["Before"]);
        if case["SqlDenied"] == true {
            sql.query_drop("CREATE TRIGGER selection_deny BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic selection persistence boundary'").unwrap();
        }
        client(
            &mut stream,
            case["Opcode"].as_u64().unwrap() as u16,
            &decode(&case["Body"]),
        );
        for expected in case["Frames"].as_array().unwrap() {
            compare(&frame(&mut stream), expected);
            frames += 1;
        }
        barrier(&mut stream, true, false);
        if case["SqlDenied"] == true {
            sql.query_drop("DROP TRIGGER selection_deny").unwrap();
        }
        check_physical(&mut sql, &case["After"]);
    }
    assert_eq!(gift_entropy.consumed(), count);
    drop(stream);
    server.stop();
    check_physical(&mut sql, &cases[count - 1]["After"]);
    if late {
        println!(
            "\nNATIVE_FD72_RANDOM_GIFT_LATE_TCP_PASS firstFits=true lateRejected=true rollback=true cases={count} frames={frames}"
        );
    } else {
        println!(
            "\nNATIVE_FD72_RANDOM_GIFT_TCP_PASS cases=26 frames={frames} positivePool=true original-entry=true sqlFailure=true"
        );
    }
}
