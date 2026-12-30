include!("aurora_rules.rs");
use std::sync::atomic::{AtomicU64, Ordering};
struct LifeClock(AtomicU64);
impl HostClock for LifeClock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn command(socket: &mut TcpStream, sequence: &mut u16, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
    request(socket, sequence, opcode, body);
    barrier(socket, sequence)
}
fn op(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
fn current(store: &NativeMysqlStore, owner: &str, id: u16) -> CharacterRecord {
    store
        .account_snapshot(owner)
        .unwrap()
        .characters
        .into_iter()
        .find(|r| r.id == id)
        .unwrap()
}
fn held(row: &CharacterRecord, item: i64) -> i64 {
    row.state().unwrap()["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r[1] == item)
        .map(|r| r[2].as_i64().unwrap())
        .sum()
}
#[test]
#[ignore = "actual login and paid Wisdom death/revival/return/second paid entry over one connection"]
fn actual_fd72_wisdom_life_paid_reentry_tcp() {
    let path = std::env::var("CSHARP_WISDOM_FLOW_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["LifeFlow"], true);
    let database = std::env::var("RUST_WISDOM_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_wisdom_rust_")
            .is_some_and(|s| s.len() == 23 && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_WISDOM_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_wisdom_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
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
            .db_name(Some(&database))
            .user(Some(&user))
            .pass(Some(password)),
    )
    .unwrap();
    let families = source["WisdomFlow"]["Families"].as_array().unwrap();
    let positive = source["LifePositive"] == true;
    assert_eq!(families.len(), if positive { 2 } else { 3 });
    let mut life_count = 0;
    for family in families {
        let cases = family["Commands"].as_array().unwrap();
        let select = cases.iter().find(|c| c["Name"] == "select").unwrap();
        seed(&mut sql, &select["Before"]);
        let owner = family["Owner"].as_str().unwrap();
        let id = family["Created"]["Id"].as_u64().unwrap() as u16;
        let now = select["Now"].as_u64().unwrap() * 1000;
        let clock = Arc::new(LifeClock(AtomicU64::new(now)));
        let pending = Arc::new(PendingLogins::default());
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let server = NativeGameServer::start_with_clock(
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
        let auth = AuthService::new(store.clone(), pending);
        let mac = "aabbccddee71";
        assert_eq!(
            auth.login(
                &serde_json::to_vec(
                    &json!({"account":owner,"password":"wisdom-fixture-only","mac":mac})
                )
                .unwrap(),
                now
            )
            .unwrap()
            .status,
            200
        );
        let mut socket = TcpStream::connect(address).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        frame(&mut socket);
        let mut sequence = 0;
        command(
            &mut socket,
            &mut sequence,
            585,
            &[&[0u8; 8][..], mac.as_bytes()].concat(),
        );
        command(&mut socket, &mut sequence, 8, &[]);
        let selected = command(&mut socket, &mut sequence, 4, &[0, 0]);
        assert!(
            selected
                .iter()
                .any(|p| p[0] == 1 && op(p) == 4 && p[16] == 1)
        );
        // Continue with the actual original command bodies, never importing
        // output runtime or directly setting death, coins or paid-run markers.
        let mut started = false;
        let mut entries = 0;
        for case in cases {
            if case["Name"] == "select" {
                started = true;
                continue;
            }
            if !started {
                continue;
            }
            let opcode = case["Opcode"].as_u64().unwrap() as u16;
            let body = decode(&case["Body"]);
            let before = store.account_snapshot(owner).unwrap();
            let old = current(&store, owner, id);
            if case["Name"] == "life-reenter" {
                clock.0.fetch_add(1000, Ordering::SeqCst);
            }
            let frames = command(&mut socket, &mut sequence, opcode, &body);
            let after = store.account_snapshot(owner).unwrap();
            let saved = current(&store, owner, id);
            if positive {
                assert_eq!(
                    after.globals["AccountFixedMaterials"][owner]["Counts"][0],
                    23
                );
                assert_eq!(
                    held(&saved, 3033),
                    0,
                    "fixed materials remain physical ledger only after life/reentry/reselect"
                );
            }
            if matches!(opcode, 40 | 41) {
                let expected = case["Frames"].as_array().unwrap();
                assert_eq!(
                    frames.len(),
                    expected.len(),
                    "actual TCP life frame count case={}",
                    case["Name"]
                );
                for (actual, expected) in frames.iter().zip(expected) {
                    let expected = decode(expected);
                    assert_eq!(
                        (&actual[..3], actual[15], &actual[16..]),
                        (&expected[..3], expected[15], &expected[16..]),
                        "original TCP life packet case={}",
                        case["Name"]
                    );
                }
                assert_eq!(
                    saved,
                    row(case["After"]["Characters"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|r| r["Id"] == id)
                        .unwrap()),
                    "full original physical life row"
                );
                assert_eq!(
                    after.revision - before.revision,
                    case["After"]["Revision"].as_i64().unwrap()
                        - case["Before"]["Revision"].as_i64().unwrap()
                );
                life_count += 1;
            }
            if opcode == 16 {
                assert!(
                    frames
                        .iter()
                        .any(|p| p[0] == 1 && op(p) == 16 && p[16] == 1)
                );
                assert_eq!(held(&old, 10312874) - held(&saved, 10312874), 18);
                entries += 1;
            }
            if opcode == 37 {
                assert!(frames.iter().any(|p| p[0] == 1 && op(p) == 37));
                if positive {
                    let actual = frames
                        .iter()
                        .filter(|p| op(p) == 32)
                        .map(|p| p[16..].to_vec())
                        .collect::<Vec<_>>();
                    let expected = case["Frames"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(decode)
                        .filter(|p| op(p) == 32)
                        .map(|p| p[16..].to_vec())
                        .collect::<Vec<_>>();
                    assert_eq!(
                        actual, expected,
                        "original repeated loading preserves the death notification"
                    );
                }
            }
            if positive && opcode == 45 {
                let expected = case["Frames"].as_array().unwrap();
                assert_eq!(frames.len(), expected.len());
                for (actual, expected) in frames.iter().zip(expected) {
                    let expected = decode(expected);
                    assert_eq!(
                        (&actual[..3], &actual[16..]),
                        (&expected[..3], &expected[16..]),
                        "original dead same/other cell transition"
                    );
                }
                assert_eq!(before.revision, after.revision);
            }
            if opcode == 42 {
                assert!(
                    frames
                        .iter()
                        .any(|p| p[0] == 1 && op(p) == 42 && p[16] == 1)
                );
                assert!(!frames.iter().any(|p| op(p) == 1140));
                assert_eq!(after.revision, before.revision);
            }
            if opcode == 7 {
                assert!(frames.iter().any(|p| p[0] == 1 && op(p) == 7 && p[16] == 1));
                assert_eq!(saved, old, "C7 preserves the paid coin and ledger image");
            }
            if opcode == 4 {
                assert!(frames.iter().any(|p| p[0] == 1 && op(p) == 4 && p[16] == 1));
                let source_bags = case["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .filter(|p| op(p) == 13)
                    .collect::<Vec<_>>();
                let native_bags = frames.iter().filter(|p| op(p) == 13).collect::<Vec<_>>();
                assert_eq!(native_bags.len(), source_bags.len());
                for (actual, expected) in native_bags.into_iter().zip(source_bags) {
                    assert_eq!(
                        &actual[16..],
                        &expected[16..],
                        "original positive bag after C7/C4"
                    );
                }
            }
        }
        assert_eq!(entries, 2);
        assert_eq!(held(&current(&store, owner, id), 10312874), 0);
        drop(socket);
        server.stop();
    }
    if positive {
        assert_eq!(life_count, 18);
        println!(
            "NATIVE_FD72_WISDOM_LIFE_POSITIVE_TCP_PASS families=2 paid-entries=4 life-commands=18 c7-reselect=true original13=true pool23=true"
        );
        return;
    }
    assert_eq!(life_count, 27);
    println!(
        "NATIVE_FD72_WISDOM_LIFE_TCP_PASS families=3 commands=27 paid-entries=6 full-life-frames=true coin-delta=true repeat-zero-write=true"
    );
}
