// Keep existing TCP framing/auth/import/assertions unchanged. This exact
// adds the fd72 real guaranteed-mode chain and uses its own schema namespace.
include!("aurora_rules.rs");

#[test]
#[ignore = "actual fd72 full dispatch + isolated unique-avatar TCP"]
fn actual_fd72_unique_avatar_guaranteed_tcp_chain() {
    use std::sync::atomic::{AtomicU64, Ordering};
    struct ChainClock(AtomicU64);
    impl HostClock for ChainClock {
        fn unix_millis(&self) -> io::Result<u64> {
            Ok(self.0.load(Ordering::SeqCst))
        }
    }
    let path = std::env::var("CSHARP_UNIQUE_AVATAR_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let database = std::env::var("RUST_UNIQUE_AVATAR_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_unique_rust_")
            .is_some_and(|v| v.len() == 23 && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_UNIQUE_AVATAR_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_unique_")
            .is_some_and(|v| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let configuration = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &user,
            password.clone(),
        )
        .unwrap()
    };
    let store = Arc::new(match NativeMysqlStore::initialize_empty(configuration()) {
        Ok(store) => store,
        Err(dof100_native_host::store::StoreError::AlreadyInitialized) => {
            NativeMysqlStore::open(configuration()).unwrap()
        }
        Err(error) => panic!("unique isolated schema initialization: {error}"),
    });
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
    let families = source["Network"]["Families"].as_array().unwrap();
    assert_eq!(families.len(), 4);
    let mut total = 0;
    let mut exact = 0;
    for (family_index, family) in families.iter().enumerate() {
        eprintln!("FIXTURE_CHECKPOINT unique_tcp index={}", family_index * 100);
        seed(&mut sql, &family["Initial"]);
        let steps = family["Steps"].as_array().unwrap();
        assert_eq!(steps.len(), 10);
        let now = steps[0]["Now"].as_u64().unwrap() * 1000;
        let clock = Arc::new(ChainClock(AtomicU64::new(now)));
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let pending = Arc::new(PendingLogins::default());
        let game = NativeGameServer::start_with_clock(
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
        let (mut socket, mut sequence) = join(
            address,
            store.clone(),
            pending,
            family["Owner"].as_str().unwrap(),
            "aabbccddee86",
            now,
            0,
        );
        compare(
            &mut sql,
            &family["Selected"],
            "unique initial C4 persistence",
        );
        for (step_index, step) in steps.iter().enumerate() {
            eprintln!(
                "FIXTURE_CHECKPOINT unique_tcp index={}",
                family_index * 100 + step_index + 1
            );
            let name = step["Name"].as_str().unwrap();
            let opcode = step["Opcode"].as_u64().unwrap() as u16;
            clock
                .0
                .store(step["Now"].as_u64().unwrap() * 1000, Ordering::SeqCst);
            compare(
                &mut sql,
                &step["Before"],
                "unique before actual TCP command",
            );
            request(&mut socket, &mut sequence, opcode, &decode(&step["Body"]));
            let actual = barrier(&mut socket, &mut sequence);
            if opcode == 4 {
                // C4's existing separate suite owns its unrelated session and
                // random packets; here prove actual success, the complete
                // avatar inventory snapshot and all durable state on reselect.
                assert!(actual.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
                let filter = |frames: &[Vec<u8>]| {
                    frames
                        .iter()
                        .filter(|f| f.len() > 16 && f[..3] == [0, 13, 0] && f[16] == 1)
                        .map(|f| json!(STANDARD.encode(f)))
                        .collect::<Vec<_>>()
                };
                let expected = step["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .collect::<Vec<_>>();
                let got = filter(&actual).iter().map(decode).collect::<Vec<_>>();
                same_frames(&got, &json!(filter(&expected)), name);
            } else if opcode == 7 {
                assert!(actual.iter().any(|f| f[..3] == [1, 7, 0]));
            } else {
                same_frames(&actual, &step["Frames"], name);
                exact += 1;
            }
            compare(&mut sql, &step["After"], name);
            total += 1;
            if step["Saved"] == true && opcode == 1787 {
                assert_eq!(actual[0][16..18], [1, 1]);
                assert_eq!(
                    step["After"]["Revision"].as_i64().unwrap(),
                    step["Before"]["Revision"].as_i64().unwrap() + 1
                );
            }
        }
        drop(socket);
        game.stop();
    }
    assert_eq!(total, 40);
    assert_eq!(exact, 28);
    println!("\nNATIVE_FD72_UNIQUE_AVATAR_TCP_PASS families=4 steps=40 exact-command-batches=28");
}
