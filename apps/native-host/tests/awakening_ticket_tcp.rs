include!("protection_authority_tcp.rs");
use sha2::{Digest, Sha256};

struct EntryTime {
    owner: String,
    finished: Vec<(String, Value)>,
    mail_millis: u64,
}
struct AwakeningClock {
    millis: AtomicU64,
    entry: std::sync::Mutex<Option<EntryTime>>,
    options: mysql::Opts,
}
impl HostClock for AwakeningClock {
    fn unix_millis(&self) -> io::Result<u64> {
        let mut entry = self
            .entry
            .lock()
            .map_err(|_| io::Error::other("entry clock lock"))?;
        if let Some(stage) = entry.as_ref() {
            // Only observe this runner's owned world. Its real commit, not a
            // predicted call count or client timing, advances the Source clock.
            let mut sql = Conn::new(self.options.clone())
                .map_err(|_| io::Error::other("entry clock connection"))?;
            let raw: String = sql
                .query_first("SELECT globals_json FROM cn100_world WHERE singleton=1")
                .map_err(|_| io::Error::other("entry clock world"))?
                .ok_or_else(|| io::Error::other("entry clock missing world"))?;
            let world: Value =
                serde_json::from_str(&raw).map_err(|_| io::Error::other("entry clock JSON"))?;
            let state = world["AdventureAccounts"][&stage.owner]["ChallengeState"]
                .as_str()
                .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                .unwrap_or(Value::Null);
            if stage
                .finished
                .iter()
                .all(|(id, expected)| state["Finished"].get(id) == Some(expected))
            {
                self.millis.store(stage.mail_millis, Ordering::SeqCst);
                *entry = None;
            }
        }
        Ok(self.millis.load(Ordering::SeqCst))
    }
}
impl AwakeningClock {
    fn freeze(&self, millis: u64) {
        *self.entry.lock().unwrap() = None;
        self.millis.store(millis, Ordering::SeqCst);
    }
    fn enter(&self, before: &Value, after: &Value, owner: &str, mail_millis: u64) {
        let challenges = |physical: &Value| {
            let physical = snapshot(physical);
            let (_, raw) = physical["World"][0]
                .as_str()
                .unwrap()
                .split_once(':')
                .unwrap();
            let world: Value = serde_json::from_str(raw).unwrap();
            world["AdventureAccounts"][owner]["ChallengeState"]
                .as_str()
                .and_then(|raw| serde_json::from_str::<Value>(raw).ok())
                .unwrap_or(Value::Null)
        };
        let prior = challenges(before);
        let current = challenges(after);
        let changed = current["Finished"]
            .as_object()
            .unwrap()
            .iter()
            .filter(|(id, value)| prior["Finished"].get(id.as_str()) != Some(*value))
            .map(|(id, value)| (id.clone(), value.clone()))
            .collect::<Vec<_>>();
        if changed.is_empty() {
            self.freeze(mail_millis);
            return;
        }
        let millis = changed[0].1.as_u64().unwrap() * 1000;
        assert!(millis <= mail_millis);
        assert!(
            changed
                .iter()
                .all(|(_, value)| value.as_u64().unwrap() * 1000 == millis)
        );
        self.millis.store(millis, Ordering::SeqCst);
        *self.entry.lock().unwrap() = Some(EntryTime {
            owner: owner.to_owned(),
            finished: changed,
            mail_millis,
        });
    }
}

#[test]
#[ignore = "original creation/EXP/first-ticket prerequisites, actual HTTP/C4 and all nine awakening products"]
fn actual_fd72_awakening_ticket_native_tcp() {
    let bytes = std::fs::read(std::env::var("CSHARP_AWAKENING_TICKET_HOST_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        std::env::var("CSHARP_AWAKENING_TICKET_HOST_SHA256").unwrap()
    );
    let data: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        data["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(data["Host"], true);
    assert_eq!(data["LegacyEntry"], false);
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    let owner = row(&cases[0]["SelectedBefore"]).account_id;
    let database = std::env::var("RUST_AWAKENING_TICKET_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_awakening_ticket_rust_")
            .is_some_and(|tail| !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_BAG_PROTECTION_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let login = std::env::var("RUST_PROTECTION_AUTHORITY_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_PROTECTION_AUTHORITY_MAC").unwrap();
    assert_eq!(login.len(), 32);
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
    let options: mysql::Opts = OptsBuilder::new()
        .ip_or_hostname(Some("127.0.0.1"))
        .tcp_port(33360)
        .prefer_socket(false)
        .db_name(Some(database))
        .user(Some(user))
        .pass(Some(password))
        .into();
    let mut sql = Conn::new(options.clone()).unwrap();
    seed(&mut sql, &data["Initial"]);
    let now = data["InitialMillis"].as_u64().unwrap();
    let clock = Arc::new(AwakeningClock {
        millis: AtomicU64::new(now),
        entry: std::sync::Mutex::new(None),
        options,
    });
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            &serde_json::to_vec(&serde_json::json!({"account":owner,"password":login,"mac":mac}))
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
    client(
        &mut stream,
        585,
        &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
    );
    client(&mut stream, 8, &[]);
    barrier(&mut stream, false, true);
    check_physical(&mut sql, &data["AfterRoster"]);
    let (mut total, mut negatives, mut repeats) = (0, 0, 0);
    for (index, case) in cases.iter().enumerate() {
        eprintln!("AWAKENING_TICKET_TCP_CASE index={index}");
        check_physical(&mut sql, &case["BeforeEntry"]);
        if index != 0 {
            client(&mut stream, 7, &[]);
            barrier(&mut stream, false, true);
            client(&mut stream, 8, &[]);
            barrier(&mut stream, false, true);
        }
        let target = row(&case["Input"]);
        let after_entry = snapshot(&case["AfterEntry"]);
        let mailbox = after_entry["Documents"]
            .as_array()
            .unwrap()
            .iter()
            .find_map(|raw| raw.as_str().unwrap().strip_prefix("auction-mailbox:"))
            .unwrap();
        let (_, payload) = mailbox.split_once(':').unwrap();
        let mailbox: Value = serde_json::from_str(payload).unwrap();
        let mail = mailbox["Mails"]
            .as_array()
            .unwrap()
            .iter()
            .find(|mail| mail["ToCharId"].as_u64() == Some(u64::from(target.id)))
            .unwrap();
        clock.enter(
            &case["BeforeEntry"],
            &case["AfterEntry"],
            &owner,
            mail["CreatedAt"].as_u64().unwrap() * 1000,
        );
        client(&mut stream, 4, &target.slot.to_le_bytes());
        barrier(&mut stream, true, true);
        check_physical(&mut sql, &case["AfterEntry"]);
        assert!(
            clock.entry.lock().unwrap().is_none(),
            "actual challenge commit advanced the Source clock before mail"
        );
        clock.freeze(case["NowMillis"].as_u64().unwrap());
        check_physical(&mut sql, &case["Before"]);
        for denied in case["Negatives"].as_array().unwrap() {
            client(
                &mut stream,
                denied["Opcode"].as_u64().unwrap() as u16,
                &decode(&denied["Body"]),
            );
            for expected in denied["Frames"].as_array().unwrap() {
                compare(&frame(&mut stream), expected);
            }
            barrier(&mut stream, true, false);
            check_physical(&mut sql, &case["Before"]);
            negatives += 1;
        }
        let body = decode(&case["Body"]);
        client(&mut stream, 507, &body);
        for expected in case["Frames"].as_array().unwrap() {
            compare(&frame(&mut stream), expected);
            total += 1;
        }
        barrier(&mut stream, true, false);
        check_physical(&mut sql, &case["After"]);
        client(&mut stream, 507, &body);
        for expected in case["RepeatFrames"].as_array().unwrap() {
            compare(&frame(&mut stream), expected);
        }
        barrier(&mut stream, true, false);
        check_physical(&mut sql, &case["AfterRepeat"]);
        repeats += 1;
    }
    client(&mut stream, 7, &[]);
    barrier(&mut stream, false, true);
    check_physical(&mut sql, &data["AfterClose"]);
    drop(stream);
    server.stop();
    assert_eq!((total, negatives, repeats), (254, 54, 18));
    println!(
        "\nNATIVE_FD72_AWAKENING_TICKET_TCP_PASS rules=9 saves=18 frames=254 negatives=54 repeats=18 selections=18"
    );
}
