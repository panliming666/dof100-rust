//! Actual fixed fd72 #529 paid horn, local generated owner and peer scopes.
include!("arad_box_shop_tcp.rs");
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
const LABELS: [&str; 4] = ["SENDER", "ALLOWED", "BLOCKED", "ROSTER"];
fn owner(label: &str) -> String {
    std::env::var(format!("CN100_HORN_{label}_OWNER")).unwrap()
}
fn horn_role(snapshot: &Value, who: &str) -> CharacterRecord {
    snapshot["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| serde_json::from_str::<CharacterRecord>(r.as_str().unwrap()).unwrap())
        .find(|r| r.account_id == who)
        .unwrap()
}
fn state(snapshot: &Value, who: &str) -> Value {
    horn_role(snapshot, who).state().unwrap()
}
fn connect_horn(auth: SocketAddr, game: SocketAddr, label: &str) -> Client {
    let account = owner(label);
    let password = std::env::var("CN100_TEST_GAME_PASSWORD").unwrap();
    let mac = std::env::var(format!("CN100_HORN_{label}_MAC")).unwrap();
    assert!(
        account
            .strip_prefix("fixture_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    assert!(mac.len() == 12 && mac.bytes().all(|b| b.is_ascii_hexdigit()));
    let body =
        serde_json::to_vec(&json!({"account":account,"password":password,"mac":mac})).unwrap();
    assert!(http_login(auth, &body).starts_with(b"HTTP/1.1 200"));
    let stream = TcpStream::connect(game).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut c = Client {
        stream,
        outbound: 0,
        inbound: 0,
    };
    assert_eq!(c.frame()[..3], [1, 1, 0]);
    let mut report = vec![0; 8];
    report.extend_from_slice(mac.as_bytes());
    c.send(585, &report);
    let mut mid = (account.len() as u32).to_le_bytes().to_vec();
    mid.extend_from_slice(account.as_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.extend_from_slice(&512u32.to_le_bytes());
    mid.extend_from_slice(&[0; 512 + 12 + 2]);
    assert!(
        c.exchange(1, &mid)
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1 && f[16] == 1)
    );
    assert!(c.exchange(8, &[]).iter().any(|f| f[0] == 0 && op(f) == 2));
    assert!(
        c.exchange(4, &[0, 0])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    c.exchange(1715, &[0; 16]);
    c
}
fn probe(c: &mut Client) -> Vec<Vec<u8>> {
    c.send(637, &[]);
    c.until_barrier()
}
fn drain(peers: &mut BTreeMap<&'static str, Client>) {
    for c in peers.values_mut() {
        probe(c);
    }
}
fn all_frames(
    peers: &mut BTreeMap<&'static str, Client>,
    frames: Vec<Vec<u8>>,
) -> BTreeMap<&'static str, Vec<Vec<u8>>> {
    let mut out = BTreeMap::from([("SENDER", frames)]);
    for (label, c) in peers {
        if *label != "SENDER" {
            out.insert(*label, probe(c));
        }
    }
    out
}
fn horn_scope(f: &[u8]) -> bool {
    (f[0] == 1 && matches!(op(f), 44 | 64))
        || (f[0] == 0 && matches!(op(f), 14 | 53 | 118 | 488 | 561 | 916))
}
fn compare_observed(got: &BTreeMap<&'static str, Vec<Vec<u8>>>, source: &Value) {
    for label in LABELS {
        let a = got[label]
            .iter()
            .filter(|f| horn_scope(f))
            .collect::<Vec<_>>();
        let b = source["Frames"][label]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| horn_scope(&decode(f)))
            .collect::<Vec<_>>();
        assert_eq!(
            a.len(),
            b.len(),
            "scoped packet count for generated role {label}"
        );
        for (x, y) in a.into_iter().zip(b) {
            let expected = decode(y);
            if x[15] == 0 && expected[15] == 0 {
                let first = x.iter().zip(&expected).enumerate().find_map(|(i, (a, b))| {
                    (i != 7 && i != 8 && i != 9 && i != 10 && i != 11 && i != 12 && a != b)
                        .then_some(i)
                });
                if x.len() != expected.len() || first.is_some() {
                    eprintln!(
                        "HORN_FRAME_DIAG:opcode={} actual-len={} source-len={} first-offset={}",
                        op(x),
                        x.len(),
                        expected.len(),
                        first.unwrap_or(x.len().min(expected.len()))
                    );
                }
            }
            compare_frame(x, y);
        }
    }
}
fn sender_case(
    peers: &mut BTreeMap<&'static str, Client>,
    source: &Value,
) -> BTreeMap<&'static str, Vec<Vec<u8>>> {
    drain(peers);
    let op = source["Opcode"].as_u64().unwrap() as u16;
    let frames = peers
        .get_mut("SENDER")
        .unwrap()
        .exchange(op, &decode(&source["Body"]));
    all_frames(peers, frames)
}
fn others_unchanged(before: &Value, after: &Value, sender: &str) {
    assert_eq!(before["Accounts"], after["Accounts"]);
    assert_eq!(before["Documents"], after["Documents"]);
    assert_eq!(before["Characters"].as_array().unwrap().len(), 4);
    assert_eq!(after["Characters"].as_array().unwrap().len(), 4);
    for label in ["ALLOWED", "BLOCKED", "ROSTER"] {
        let who = owner(label);
        assert_ne!(who, sender);
        assert_eq!(horn_role(before, &who), horn_role(after, &who));
    }
}
fn add_block(name: &str) -> Vec<u8> {
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let bytes = codec.encode_text(name).unwrap();
    let mut body = (bytes.len() as u32).to_le_bytes().to_vec();
    body.extend(bytes);
    body.push(99);
    body.extend(0u32.to_le_bytes());
    body
}
#[test]
#[ignore = "actual original paid source horn and isolated generated same-server peers"]
fn source_ordinary_horn_native() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ORDINARY_HORN_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    for flag in [
        "Complete",
        "ControlledLevelBalanceOnly",
        "ActualPaidHorn",
        "LocalSyntheticPeersOnly",
    ] {
        assert_eq!(source[flag], true);
    }
    for label in LABELS {
        assert_eq!(source["Owners"][label], owner(label));
    }
    let sender = owner("SENDER");
    let original = horn_role(&source["Initial"], &sender);
    assert_eq!((original.job, original.level), (0, 50));
    assert_eq!(original.state().unwrap()["cera"], 130);
    let db = std::env::var("RUST_ORDINARY_HORN_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_ordinary_horn_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_audit_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &db,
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
            .db_name(Some(db))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source);
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_address = listener.local_addr().unwrap();
    let auth = AuthHttpServer::start(
        listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
    )
    .unwrap();
    // Actual wall and monotonic clock, no fabricated timer or recipient state.
    eprintln!("HORN_STAGE:selection");
    let mut peers = BTreeMap::new();
    for label in LABELS {
        peers.insert(label, connect_horn(auth_address, address, label));
    }
    drain(&mut peers);
    eprintln!("HORN_STAGE:peer-block");
    let rev = snapshot(&mut sql)["Revision"].as_i64().unwrap();
    let blocked = peers
        .get_mut("BLOCKED")
        .unwrap()
        .exchange(118, &add_block(&original.name));
    assert!(
        blocked
            .iter()
            .any(|f| f[0] == 1 && op(f) == 118 && f[16] == 1)
    );
    let blocked_snap = snapshot(&mut sql);
    assert_eq!(blocked_snap["Revision"].as_i64().unwrap(), rev + 1);
    assert!(
        !dof100_native_host::social_state::private_message_allowed(
            &world(&blocked_snap),
            &sender,
            &owner("BLOCKED")
        )
        .unwrap()
    );
    assert!(
        dof100_native_host::social_state::private_message_allowed(
            &world(&blocked_snap),
            &sender,
            &owner("ALLOWED")
        )
        .unwrap()
    );
    assert!(
        peers
            .get_mut("ROSTER")
            .unwrap()
            .exchange(7, &[])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 7 && f[16] == 1)
    );
    drain(&mut peers);
    let cases = source["Cases"].as_array().unwrap();
    let case = |label: &str| cases.iter().find(|s| s["Label"] == label).unwrap();
    eprintln!("HORN_STAGE:paid-horn");
    let before = snapshot(&mut sql);
    let prior = state(&before, &sender);
    assert_eq!(prior["cera"], 130);
    assert!(
        !prior["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r[1] == 490709218)
    );
    compare_observed(
        &sender_case(&mut peers, case("paid-horn")),
        case("paid-horn"),
    );
    let paid = snapshot(&mut sql);
    let held = state(&paid, &sender);
    let source_paid = state(&case("paid-horn")["After"], &sender);
    let mut expected = prior;
    expected["cera"] = json!(0);
    expected["inventory"] = source_paid["inventory"].clone();
    assert_eq!(held, expected);
    let mut globals = world(&before);
    globals["AccountCera"][&sender] = json!(0);
    assert_eq!(world(&paid), globals);
    others_unchanged(&before, &paid, &sender);
    assert_eq!(
        paid["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
        1
    );
    eprintln!("HORN_STAGE:negative");
    for label in ["wrong-action", "blank-text", "wrong-slot"] {
        eprintln!("HORN_NEGATIVE:{label}");
        let c = case(label);
        compare_observed(&sender_case(&mut peers, c), c);
        assert_eq!(snapshot(&mut sql), paid);
    }
    eprintln!("HORN_STAGE:rollback");
    sql.query_drop("CREATE TRIGGER ordinary_horn_native_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='synthetic ordinary horn failure'").unwrap();
    let rollback = case("rollback");
    let refused = sender_case(&mut peers, rollback);
    sql.query_drop("DROP TRIGGER ordinary_horn_native_fault")
        .unwrap();
    compare_observed(&refused, rollback);
    assert_eq!(snapshot(&mut sql), paid);
    eprintln!("HORN_STAGE:local-speech");
    let speech = case("local-speech-and-duplicate");
    let body = decode(&speech["Body"]);
    assert_eq!(body[0], 62);
    drain(&mut peers);
    let c = peers.get_mut("SENDER").unwrap();
    c.send(17, &body);
    c.send(17, &body);
    let echo = probe(c);
    let observed = all_frames(&mut peers, echo);
    compare_observed(&observed, speech);
    assert_eq!(
        observed["SENDER"]
            .iter()
            .filter(|f| f[0] == 0 && op(f) == 118)
            .count(),
        1
    );
    assert_eq!(
        observed["ALLOWED"]
            .iter()
            .filter(|f| f[0] == 0 && op(f) == 118)
            .count(),
        1
    );
    for label in ["BLOCKED", "ROSTER"] {
        assert!(!observed[label].iter().any(|f| f[0] == 0 && op(f) == 118));
    }
    let after = snapshot(&mut sql);
    let source_after = state(&speech["After"], &sender);
    let mut expected = held;
    expected["inventory"] = source_after["inventory"].clone();
    expected["title_actions"] = source_after["title_actions"].clone();
    assert_eq!(state(&after, &sender), expected);
    assert_eq!(expected["title_actions"]["6598"], 1);
    assert_eq!(expected["cera"], 0);
    assert!(
        !expected["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r[1] == 490709218)
    );
    assert_eq!(world(&after), world(&paid));
    others_unchanged(&paid, &after, &sender);
    assert_eq!(
        after["Revision"].as_i64().unwrap() - paid["Revision"].as_i64().unwrap(),
        1
    );
    eprintln!("HORN_STAGE:depleted-reselect");
    std::thread::sleep(Duration::from_millis(550));
    let depleted = case("depleted");
    compare_observed(&sender_case(&mut peers, depleted), depleted);
    assert_eq!(snapshot(&mut sql), after);
    let c = peers.get_mut("SENDER").unwrap();
    assert!(
        c.exchange(7, &[])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 7 && f[16] == 1)
    );
    assert!(
        c.exchange(4, &[0, 0])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    c.exchange(1715, &[0; 16]);
    let reselected = snapshot(&mut sql);
    assert_eq!(state(&reselected, &sender)["title_actions"]["6598"], 1);
    assert_eq!(
        state(&reselected, &sender)["inventory"],
        expected["inventory"]
    );
    let depleted = case("reselect-depleted");
    compare_observed(&sender_case(&mut peers, depleted), depleted);
    assert_eq!(snapshot(&mut sql), reselected);
    eprintln!("HORN_STAGE:relogin");
    let mut c = peers.remove("SENDER").unwrap();
    c.send(3, &[0]);
    assert_eq!(c.frame()[..3], [1, 3, 0]);
    drop(c);
    peers.insert("SENDER", connect_horn(auth_address, address, "SENDER"));
    let resumed = snapshot(&mut sql);
    assert_eq!(state(&resumed, &sender)["title_actions"]["6598"], 1);
    assert_eq!(state(&resumed, &sender)["inventory"], expected["inventory"]);
    let depleted = case("relogin-depleted");
    compare_observed(&sender_case(&mut peers, depleted), depleted);
    assert_eq!(snapshot(&mut sql), resumed);
    drop(peers);
    drop(game);
    drop(auth);
    println!(
        "NATIVE_ORDINARY_HORN_PASS controlled-level=50 controlled-balance=130 paid-C64=1 C17=1 local-echo=1 allowed-peer=1 blocked=0 roster=0 title-delta=1 rollback=1 duplicate-zero=1 depleted-zero=1 reselect=1 relogin=1"
    );
}
