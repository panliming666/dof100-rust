// Actual original #525 current-owner normal founder prior, independent native
// HTTP/TCP + disposable SQL. Import source BeforeAuth only; never the paid
// envelope, guild membership, receipt, or post-payment state.
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
struct Clock(AtomicU64, AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.1.load(Ordering::SeqCst) as i64)
    }
}
impl Clock {
    fn at(&self, seconds: u64) {
        let next = seconds * 1000;
        let old = self.0.swap(next, Ordering::SeqCst);
        self.1
            .fetch_add(next.saturating_sub(old).max(1), Ordering::SeqCst);
    }
}
struct Client {
    stream: TcpStream,
    outbound: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0u8; 16];
        self.stream.read_exact(&mut head).unwrap();
        let len = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&len));
        let mut f = vec![0; len];
        f[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut f[16..]).unwrap();
        if f[15] == 0 {
            assert_eq!(dof100_wire::checksum(&f[11..]).to_le_bytes(), f[7..11]);
        }
        f
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let mut frame = vec![1];
        frame.extend(opcode.to_le_bytes());
        frame.extend((13u32 + body.len() as u32).to_le_bytes());
        frame.extend([0; 4]);
        frame.extend(self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        frame.extend(body);
        let sum = dof100_wire::checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&sum.to_le_bytes());
        self.stream.write_all(&frame).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        self.send(469, &[]);
        let mut out = vec![];
        for _ in 0..500 {
            let f = self.frame();
            if key(&f, 0, 402) {
                return out;
            }
            out.push(f);
        }
        panic!("native barrier missing")
    }
}
fn op(f: &[u8]) -> u16 {
    u16::from_le_bytes(f[1..3].try_into().unwrap())
}
fn key(f: &[u8], class: u8, code: u16) -> bool {
    f[0] == class && op(f) == code
}
fn decode(v: &Value) -> Vec<u8> {
    STANDARD.decode(v.as_str().unwrap()).unwrap()
}
fn body(f: &[u8]) -> &[u8] {
    assert_eq!(f[15], 0);
    &f[16..]
}
fn ack(frames: &[Vec<u8>], code: u16) -> &[u8] {
    body(frames.iter().find(|f| key(f, 1, code)).unwrap())
}
fn join(auth: SocketAddr, game: SocketAddr, owner: &str, password: &str, mac: &str) -> Client {
    let req = serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac})).unwrap();
    let mut http = TcpStream::connect(auth).unwrap();
    http.set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    write!(http,"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",req.len()).unwrap();
    http.write_all(&req).unwrap();
    let mut response = Vec::new();
    http.read_to_end(&mut response).unwrap();
    assert!(response.starts_with(b"HTTP/1.1 200"));
    let stream = TcpStream::connect(game).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut client = Client {
        stream,
        outbound: 0,
    };
    assert!(key(&client.frame(), 1, 1));
    let mut report = vec![0; 8];
    report.extend(mac.as_bytes());
    client.send(585, &report);
    client.send(8, &[]);
    let mut roster = false;
    for _ in 0..30 {
        let f = client.frame();
        if key(&f, 0, 2) {
            roster = true;
        }
        if key(&f, 0, 1767) {
            break;
        }
    }
    assert!(roster);
    let mut mid = (owner.len() as u32).to_le_bytes().to_vec();
    mid.extend(owner.as_bytes());
    mid.push(0);
    mid.extend(0u32.to_le_bytes());
    mid.push(0);
    mid.extend(0u32.to_le_bytes());
    mid.extend(512u32.to_le_bytes());
    mid.extend([0; 526]);
    client.send(1, &mid);
    let f = client.frame();
    assert!(key(&f, 1, 1) && f[16] == 1);
    client.send(4, &[0, 0]);
    client.send(469, &[]);
    let mut seen = 0;
    let mut selected = false;
    for _ in 0..500 {
        let f = client.frame();
        if key(&f, 1, 4) && f[16] == 1 {
            selected = true;
        }
        if key(&f, 0, 402) {
            seen += 1;
            if seen == 2 {
                break;
            }
        }
    }
    assert!(selected && seen == 2);
    client.exchange(1715, &[0; 16]);
    client
}
fn exit(mut client: Client) {
    client.send(3, &[0]);
    assert!(key(&client.frame(), 1, 3));
    assert_eq!(client.stream.read(&mut [0u8; 1]).unwrap(), 0);
}
fn capture(sql: &mut Conn) -> Value {
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let characters: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let (rev, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    json!({"Revision":rev,"Globals":serde_json::from_str::<Value>(&globals).unwrap(),"Accounts":accounts.into_iter().map(|s|serde_json::from_str::<Value>(&s).unwrap()).collect::<Vec<_>>(),"Characters":characters.into_iter().map(|s|serde_json::from_str::<Value>(&s).unwrap()).collect::<Vec<_>>(),"Documents":documents.into_iter().map(|(k,r,p)|json!({"Key":k,"Revision":r,"Payload":serde_json::from_str::<Value>(&p).unwrap()})).collect::<Vec<_>>()})
}
fn seed(sql: &mut Conn, initial: &Value) {
    assert_eq!(initial["Accounts"].as_array().unwrap().len(), 1);
    assert_eq!(initial["Characters"].as_array().unwrap().len(), 1);
    let raw = &initial["Accounts"][0];
    let account: AccountRecord = serde_json::from_value(raw.clone()).unwrap();
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:raw)",
        params! {"id"=>account.id,"raw"=>raw.to_string()},
    )
    .unwrap();
    let raw = &initial["Characters"][0];
    let row: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,0,:raw)",params!{"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"raw"=>raw.to_string()}).unwrap();
    for doc in initial["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:rev,:raw)",params!{"key"=>doc["Key"].as_str().unwrap(),"rev"=>doc["Revision"].as_i64().unwrap(),"raw"=>doc["Payload"].to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].to_string()}).unwrap();
}
fn row(s: &Value) -> CharacterRecord {
    serde_json::from_value(s["Characters"][0].clone()).unwrap()
}
fn held(s: &Value) -> Vec<Value> {
    row(s).state().unwrap()["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r[1] == 490003266)
        .cloned()
        .collect()
}
fn normalized_book(s: &Value) -> Value {
    let mut book = s["Globals"]["Guilds"].clone();
    if book.is_null() {
        return book;
    }
    for group in book["Groups"].as_object_mut().unwrap().values_mut() {
        let receipts = group["Extension"]["Receipts"]
            .as_object()
            .unwrap()
            .values()
            .cloned()
            .collect::<Vec<_>>();
        group["Extension"]["Receipts"] = json!(receipts);
    }
    book
}
fn compare_source_frames(actual: &[Vec<u8>], original: &Value, keys: &[(u8, u16)]) {
    let observed = actual
        .iter()
        .filter(|f| keys.contains(&(f[0], op(f))))
        .collect::<Vec<_>>();
    let expected = original["Frames"]
        .as_array()
        .unwrap()
        .iter()
        .map(decode)
        .filter(|f| keys.contains(&(f[0], op(f))))
        .collect::<Vec<_>>();
    assert_eq!(
        observed.len(),
        expected.len(),
        "source bounded packets count"
    );
    for (a, b) in observed.into_iter().zip(expected) {
        assert_eq!((a[0], op(a)), (b[0], op(&b)));
        assert_eq!(body(a), body(&b), "source bounded packet body");
    }
}
fn same_unrelated(before: &Value, after: &Value, label: &str) {
    for field in ["Accounts", "Documents"] {
        assert_eq!(before[field], after[field]);
    }
    let mut b = before["Globals"].clone();
    let mut a = after["Globals"].clone();
    if label == "buy" {
        let owner = row(before).account_id;
        let mut wallet = b["AccountCera"].clone();
        assert_eq!(wallet[&owner], 5000);
        wallet[&owner] = json!(0);
        assert_eq!(a["AccountCera"], wallet);
        b.as_object_mut().unwrap().remove("AccountCera");
        a.as_object_mut().unwrap().remove("AccountCera");
    } else {
        b.as_object_mut().unwrap().remove("Guilds");
        a.as_object_mut().unwrap().remove("Guilds");
    }
    assert_eq!(b, a);
    let br = row(before);
    let ar = row(after);
    let mut old = br.state().unwrap();
    let mut new = ar.state().unwrap();
    let mut identity = br.clone();
    identity.state_json = ar.state_json.clone();
    assert_eq!(identity, ar);
    if label == "create" {
        old.as_object_mut().unwrap().remove("gold");
        new.as_object_mut().unwrap().remove("gold");
    }
    if matches!(label, "buy" | "send") {
        let old_bag = old.as_object_mut().unwrap().remove("inventory").unwrap();
        let new_bag = new.as_object_mut().unwrap().remove("inventory").unwrap();
        let other = |v: &Value| {
            v.as_array()
                .unwrap()
                .iter()
                .filter(|r| r[1] != 490003266)
                .cloned()
                .collect::<Vec<_>>()
        };
        assert_eq!(other(&old_bag), other(&new_bag));
        if label == "buy" {
            old.as_object_mut().unwrap().remove("cera");
            new.as_object_mut().unwrap().remove("cera");
        }
    }
    assert_eq!(old, new);
}
#[test]
#[ignore = "actual #525 original owner paid envelope, isolated native TCP and SQL"]
fn actual_fd72_first_guild_envelope_send() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("F079_SOURCE_RECEIPT").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Complete"], true);
    assert_eq!(source["ActualSourceTcp"], true);
    assert_eq!(source["LegacyPlainNoSpentLedger"], true);
    assert_eq!(
        source["Scope"],
        "original-plain-paid-own-envelope-send-only"
    );
    let owner = std::env::var("F079_OWNER").unwrap();
    let pw = std::env::var("F079_PASSWORD").unwrap();
    let mac = std::env::var("F079_MAC").unwrap();
    assert_eq!(source["Owner"], owner);
    let database = std::env::var("F079_NATIVE_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_f079_envelope_rust_")
            .is_some_and(|s| s.len() == 23 && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("F079_SQL_USER").unwrap();
    let pass = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(
        user.strip_prefix("cn100_f079_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        pass.clone(),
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
            .pass(Some(pass)),
    )
    .unwrap();
    let initial = &source["BeforeAuth"];
    assert_eq!(row(initial).account_id, owner);
    assert!(held(initial).is_empty());
    assert_eq!(row(initial).state().unwrap()["cera"], 5000);
    assert_eq!(initial["Globals"]["AccountCera"][&owner], 5000);
    assert!(initial["Globals"]["Guilds"].is_null());
    seed(&mut sql, initial);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 13);
    let clock = Arc::new(Clock(
        AtomicU64::new(cases[0]["At"].as_u64().unwrap() * 1000),
        AtomicU64::new(0),
    ));
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_addr = auth_listener.local_addr().unwrap();
    let auth = AuthHttpServer::start_with_clock(
        auth_listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
        clock.clone(),
    )
    .unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let mut client = join(auth_addr, addr, &owner, &pw, &mac);
    for (i, case) in cases.iter().enumerate() {
        let label = case["Label"].as_str().unwrap();
        if i == 2 || i == 10 {
            exit(client);
            clock.at(case["At"].as_u64().unwrap());
            client = join(auth_addr, addr, &owner, &pw, &mac);
        }
        // Exact observed source current service time; source expiry is bound
        // to the actual source send commit, not a fabricated live clock.
        let at = match label {
            "create" => case["After"]["Globals"]["Guilds"]["Groups"]["1"]["Created"]
                .as_u64()
                .unwrap(),
            "send" => case["After"]["Globals"]["Guilds"]["Groups"]["1"]["Extension"]["Envelopes"]
                [0]["Ends"]
                .as_u64()
                .unwrap()
                - 86400,
            _ => case["At"].as_u64().unwrap(),
        };
        clock.at(at);
        eprintln!("F079_NATIVE_STAGE:{label}");
        let before = capture(&mut sql);
        if case["Fault"] == true {
            sql.query_drop("CREATE TRIGGER f079_native_fault AFTER UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated native envelope rollback'").unwrap();
        }
        let opcode = u16::try_from(case["Opcode"].as_u64().unwrap()).unwrap();
        let actual = client.exchange(opcode, &decode(&case["Body"]));
        if case["Fault"] == true {
            sql.query_drop("DROP TRIGGER f079_native_fault").unwrap();
        }
        let after = capture(&mut sql);
        let writes = case["After"]["Revision"].as_i64().unwrap()
            - case["Before"]["Revision"].as_i64().unwrap();
        assert_eq!(
            after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
            writes,
            "source write count"
        );
        if writes == 0 {
            assert_eq!(before, after, "source rejection/read-only no write");
        } else {
            same_unrelated(&before, &after, label);
        }
        match label {
            "create" => {
                assert_eq!(row(&after).state().unwrap()["gold"], 200000);
                assert_eq!(normalized_book(&after), normalized_book(&case["After"]));
            }
            "buy" => {
                assert_eq!(held(&after), held(&case["After"]));
                assert_eq!(row(&after).state().unwrap()["cera"], 0);
                assert_eq!(after["Globals"]["AccountCera"][&owner], 0);
                assert_eq!(after["Globals"]["Guilds"], before["Globals"]["Guilds"]);
                compare_source_frames(&actual, case, &[(1, 64), (0, 916), (0, 53)]);
            }
            "buy-rollback" | "buy-depleted" => {
                compare_source_frames(&actual, case, &[(1, 64), (0, 53)]);
            }
            "send" => {
                assert!(held(&after).is_empty());
                assert_eq!(row(&after).state().unwrap()["cera"], 0);
                assert_eq!(normalized_book(&after), normalized_book(&case["After"]));
                let e = &after["Globals"]["Guilds"]["Groups"]["1"]["Extension"]["Envelopes"][0];
                assert_eq!(e["Total"], 4000);
                assert_eq!(e["Shares"], 5);
                assert_eq!(e["Takes"].as_array().unwrap().len(), 0);
                compare_source_frames(
                    &actual,
                    case,
                    &[
                        (1, 1297),
                        (0, 14),
                        (0, 127),
                        (0, 70),
                        (0, 283),
                        (0, 1819),
                        (0, 1821),
                        (0, 1912),
                        (0, 1914),
                        (1, 352),
                    ],
                );
            }
            "unheld-send" | "invalid-shares" | "send-rollback" | "send-repeat" | "fresh-repeat" => {
                assert_eq!(ack(&actual, 1297), &[0, 34, 0, 0, 0, 0, 0]);
                compare_source_frames(&actual, case, &[(1, 1297), (0, 488)]);
            }
            "fresh-list" | "fresh-history" => {
                compare_source_frames(&actual, case, &[(1, opcode)]);
                assert!(held(&after).is_empty());
                assert_eq!(normalized_book(&after), normalized_book(&case["After"]));
            }
            "create-quote" => {
                assert!(!actual.iter().any(|f| key(f, 1, 17)));
            }
            _ => panic!("unexpected source label"),
        }
    }
    exit(client);
    game.stop();
    auth.stop();
    println!(
        "NATIVE_F079_ENVELOPE_SEND_PASS paid=5000 held-debit=1 shares=5 locked=4000 writes=3 rollback=2 recipient-claim=false legacy-spent=0"
    );
}
