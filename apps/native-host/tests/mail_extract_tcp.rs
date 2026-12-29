include!("mail_extract.rs");
use dof100_native_host::store::StoreError;
use std::sync::atomic::{AtomicU64, Ordering};
struct MailClock(AtomicU64);
impl HostClock for MailClock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}

#[test]
#[ignore = "authenticated C95 Source18 through the existing production route, preserving warm retry/cache and SQL failure boundaries"]
fn actual_fd72_mail_extract_all_denied_partial_and_warm_retry_tcp() {
    let path = std::env::var("CSHARP_MAIL_EXTRACT_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = source["MailExtract"]["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    let database = std::env::var("RUST_MAIL_EXTRACT_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_mailextract_rust_")
            .is_some_and(|v| v.len() == 23 && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_MAIL_EXTRACT_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_mailextract_")
            .is_some_and(|v| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let cfg = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &user,
            password.clone(),
        )
        .unwrap()
    };
    let store = Arc::new(match NativeMysqlStore::initialize_empty(cfg()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(cfg()).unwrap(),
        Err(e) => panic!("isolated initialize {e:?}"),
    });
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
    let mut current: Option<(NativeGameServer, TcpStream, u16, Arc<MailClock>)> = None;
    for (index, case) in cases.iter().enumerate() {
        let warm = matches!(index, 1 | 9 | 16);
        if !warm {
            if let Some((game, socket, _, _)) = current.take() {
                drop(socket);
                game.stop();
            }
            seed(&mut sql, &case["Before"]);
            let now = case["Now"].as_u64().unwrap() * 1000;
            let pending = Arc::new(PendingLogins::default());
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let clock = Arc::new(MailClock(AtomicU64::new(now)));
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
            let (socket, sequence) = join(
                address,
                store.clone(),
                pending,
                "mailextract_owner",
                "aabbccddee97",
                now,
                0,
            );
            current = Some((game, socket, sequence, clock));
        }
        compare(
            &mut sql,
            &case["Before"],
            &format!("actual authenticated source input {index}"),
        );
        let fault = case["Fault"].as_str().unwrap();
        match fault {
            "world"=>sql.query_drop("CREATE TRIGGER mailextract_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated mail role failure'").unwrap(),
            "document"=>sql.query_drop("CREATE TRIGGER mailextract_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated mail header failure'").unwrap(),
            ""=>{},_=>panic!("original source failure")
        }
        let (_, socket, sequence, clock) = current.as_mut().unwrap();
        clock
            .0
            .store(case["Now"].as_u64().unwrap() * 1000, Ordering::SeqCst);
        request(socket, sequence, 95, &decode(&case["Body"]));
        let frames = barrier(socket, sequence);
        if !fault.is_empty() {
            sql.query_drop("DROP TRIGGER mailextract_fault").unwrap();
        }
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(
            frames.len(),
            expected.len(),
            "entire production C95 batch {index} {}",
            case["Name"]
        );
        for (at, (actual, expected)) in frames.iter().zip(expected).enumerate() {
            let expected = decode(expected);
            assert_eq!(
                &actual[..3],
                &expected[..3],
                "production C95 kind {index}/{at}"
            );
            assert_eq!(actual[15], expected[15], "compression {index}/{at}");
            assert_eq!(actual.len(), expected.len(), "frame length {index}/{at}");
            assert_eq!(
                &actual[16..],
                &expected[16..],
                "entire production C95 body {index}/{at} {}",
                case["Name"]
            );
        }
        compare(
            &mut sql,
            &case["After"],
            &format!("entire production C95 durable image {index}"),
        );
    }
    if let Some((game, socket, _, _)) = current.take() {
        drop(socket);
        game.stop();
    }
    println!("\nNATIVE_FD72_MAIL_EXTRACT_TCP_PASS cases=18 warm-retries=3 full-bodies=true");
}
