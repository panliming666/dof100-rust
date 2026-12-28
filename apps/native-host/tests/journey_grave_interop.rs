#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    journey_schedule::JourneySchedule,
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    time::Duration,
};
#[path = "support/entry_frame.rs"]
mod entry_frame;

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn connect(database: &str, password: &str) -> Conn {
    Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap()
}
fn seed(sql: &mut Conn, account: &AccountRecord, case: &Value) -> CharacterRecord {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for doc in case["BeforeDocuments"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>doc["Key"].as_str().unwrap(),"revision"=>doc["Revision"].as_i64().unwrap(),"payload"=>doc["Raw"].as_str().unwrap()}).unwrap();
    }
    let character = row(&case["BeforeRole"]);
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:row)",
        params! {"owner"=>&account.id,"row"=>serde_json::to_string(account).unwrap()},
    )
    .unwrap();
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,0,:row)",params!{"id"=>character.id,"owner"=>&character.account_id,"slot"=>character.slot,"name"=>&character.name,"row"=>serde_json::to_string(&character).unwrap()}).unwrap();
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>case["BeforeRevision"].as_i64().unwrap(),"globals"=>case["BeforeGlobals"].to_string()}).unwrap();
    character
}
fn documents(sql: &mut Conn) -> Value {
    let docs: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    Value::Array(docs.into_iter().map(|(key,revision,payload)|json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&payload).unwrap(),"Raw":payload})).collect())
}
fn start_game(
    listener: TcpListener,
    store: Arc<NativeMysqlStore>,
    pending: Arc<PendingLogins>,
    now: u64,
    schedule: Option<&JourneySchedule>,
) -> NativeGameServer {
    let config = NativeGameConfig {
        public_address: Ipv4Addr::LOCALHOST,
        relay_port: 20181,
        roster_slots: 50,
    };
    if let Some(schedule) = schedule {
        NativeGameServer::start_with_journey_schedule(
            listener,
            store,
            pending,
            config,
            Arc::new(Clock(now)),
            schedule.clone(),
        )
        .unwrap()
    } else {
        NativeGameServer::start_with_clock(listener, store, pending, config, Arc::new(Clock(now)))
            .unwrap()
    }
}
fn check_active_visibility(roster: &[Vec<u8>], source_selection: &Value) {
    let native = roster
        .iter()
        .find(|f| f[0] == 0 && opcode(f) == 108)
        .unwrap();
    let source = source_selection
        .as_array()
        .unwrap()
        .iter()
        .map(decode)
        .find(|f| f[0] == 0 && opcode(f) == 108)
        .unwrap();
    let raw = |f: &[u8]| {
        assert_eq!(f[15], 1);
        let mut body = Vec::new();
        flate2::read::ZlibDecoder::new(&f[16..])
            .read_to_end(&mut body)
            .unwrap();
        body
    };
    let source_raw = raw(&source);
    assert_eq!(
        raw(native),
        source_raw,
        "real master-open source visibility"
    );
    let count = u16::from_le_bytes(source_raw[..2].try_into().unwrap()) as usize;
    let ids = (0..count)
        .map(|idx| {
            let at = 2 + 15 * idx;
            u16::from_le_bytes(source_raw[at..at + 2].try_into().unwrap())
        })
        .collect::<Vec<_>>();
    assert!(
        ids.contains(&312) && ids.contains(&389),
        "real visible Journey keys"
    );
}
fn compare(packets: &[Vec<u8>], expected: &Value, label: &str) {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        packets.len(),
        expected.len(),
        "{label} actual={:?} source={:?}",
        packets
            .iter()
            .map(|p| (p[0], opcode(p)))
            .collect::<Vec<_>>(),
        expected
            .iter()
            .map(|p| {
                let p = decode(p);
                (p[0], opcode(&p))
            })
            .collect::<Vec<_>>()
    );
    for (index, (p, e)) in packets.iter().zip(expected).enumerate() {
        let e = decode(e);
        let mut p = p.clone();
        assert_eq!(p[..3], e[..3], "{label} packet {index}");
        assert_eq!(
            dof100_wire::checksum(&p[11..]),
            u32::from_le_bytes(p[7..11].try_into().unwrap()),
            "{label} frame checksum"
        );
        assert_eq!(
            dof100_wire::checksum(&e[11..]),
            u32::from_le_bytes(e[7..11].try_into().unwrap()),
            "{label} source frame checksum"
        );
        if p[0] == 0 && opcode(&p) == 29 {
            for frame in [&p, &e] {
                assert_eq!(frame.len(), 39);
                assert!(u32::from_le_bytes(frame[19..23].try_into().unwrap()) < i32::MAX as u32);
            }
            p[19..23].copy_from_slice(&e[19..23]);
        }
        // Actual C4 fixture starts with a real login/roster transport while
        // source is an already authenticated connection. Only normalize the
        // transport sequence and independently verified checksum.
        assert_eq!(
            &p[13..16],
            &e[13..16],
            "{label} reserved/compression header"
        );
        p[11..13].copy_from_slice(&e[11..13]);
        let checksum = dof100_wire::checksum(&p[11..]);
        p[7..11].copy_from_slice(&checksum.to_le_bytes());
        entry_frame::compare_entry_frame(p, e, &format!("{label} packet {index}"));
    }
}
struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
    }
    // All source operations in the fixture share one civil-clock sample.
    // Socket silence probes must not create artificial activity duration.
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(1000)
    }
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut header = [0; 16];
    stream.read_exact(&mut header)?;
    let size = i32::from_le_bytes(header[3..7].try_into().unwrap());
    assert!((16..=1_048_576).contains(&size));
    let mut result = vec![0; size as usize];
    result[..16].copy_from_slice(&header);
    stream.read_exact(&mut result[16..])?;
    Ok(result)
}
fn request(stream: &mut TcpStream, sequence: &mut u16, opcode: u16, body: &[u8]) {
    let mut packet = vec![0; 13 + body.len()];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&opcode.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as i32).to_le_bytes());
    packet[11..13].copy_from_slice(&sequence.to_le_bytes());
    *sequence = sequence.wrapping_add(1);
    packet[13..].copy_from_slice(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn drain_to_idle(stream: &mut TcpStream) -> Vec<Vec<u8>> {
    let mut frames = Vec::new();
    stream
        .set_read_timeout(Some(Duration::from_millis(1000)))
        .unwrap();
    loop {
        match frame(stream) {
            Ok(f) => frames.push(f),
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                break;
            }
            Err(err) => panic!(
                "unexpected TCP closure: {err}; exact emitted class/opcode prefix {:?}",
                frames
                    .iter()
                    .map(|frame| (frame[0], opcode(frame)))
                    .collect::<Vec<_>>()
            ),
        }
        assert!(frames.len() < 1000);
    }
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frames
}
fn opcode(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}

fn join(
    addr: std::net::SocketAddr,
    store: Arc<NativeMysqlStore>,
    pending: Arc<PendingLogins>,
    account: &AccountRecord,
    mac: &str,
    now: u64,
) -> (TcpStream, u16, Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":mac})
            )
            .unwrap(),
            now
        )
        .unwrap()
        .status,
        200
    );
    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let _welcome = frame(&mut stream).unwrap();
    let mut seq = 0;
    eprintln!("native preview fixture auth roster {mac}");
    request(
        &mut stream,
        &mut seq,
        585,
        &[&[0u8; 8][..], mac.as_bytes()].concat(),
    );
    request(&mut stream, &mut seq, 8, &[]);
    let roster = drain_to_idle(&mut stream);
    assert!(roster.iter().any(|f| f[0] == 0 && opcode(f) == 2));
    eprintln!("native preview fixture select {mac}");
    request(&mut stream, &mut seq, 4, &[0, 0]);
    let selection = drain_to_idle(&mut stream);
    assert!(
        selection
            .iter()
            .any(|f| f[0] == 1 && opcode(f) == 4 && f[16] == 1)
    );
    (stream, seq, roster, selection)
}

fn grave_range(frames: &[Vec<u8>]) -> std::ops::Range<usize> {
    let start = frames
        .iter()
        .rposition(|f| f[0] == 0 && opcode(f) == 1772)
        .unwrap()
        + 1;
    let end = start
        + frames[start..]
            .iter()
            .position(|f| f[0] == 0 && opcode(f) == 1596)
            .unwrap();
    start..end
}
fn selected_source_frames(source: &[Vec<u8>]) -> Value {
    Value::Array(
        source
            .iter()
            .map(|f| Value::String(STANDARD.encode(f)))
            .collect(),
    )
}
#[test]
#[ignore = "actual original source active Journey existing ledger and independent Grave delivery on C4; Actions only"]
fn actual_csharp_journey_grave_interop() {
    use dof100_native_host::{mailbox, store::StoreError};
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_CAREER_PREVIEW_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_CAREER_PREVIEW_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_career_preview_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                "cn100_audit",
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let mut sql = connect(&database, &password);
    let character = seed(&mut sql, &account, &source);
    let before = &source["BeforeDocuments"][0]["Payload"];
    let expected = &source["AfterDocuments"][0]["Payload"];
    let prior_journey = &before["Festivals"][&account.id]["Journey"];
    assert_eq!(
        prior_journey,
        &expected["Festivals"][&account.id]["Journey"]
    );
    assert!(prior_journey["Version"].as_i64().unwrap() > 0);
    let now = source["Now"].as_i64().unwrap();
    let plan = mailbox::prepare_mail(Some(before), &character, now).unwrap();
    assert_eq!(
        plan.document.as_ref(),
        Some(expected),
        "actual original independent Grave delivery document"
    );
    assert!(
        plan.notifications
            .grave
            .as_ref()
            .is_some_and(|notice| !notice.pending)
    );
    assert_eq!(
        plan.notifications.festival.as_ref().unwrap()["Journey"],
        *prior_journey
    );
    // The narrow allowance must not turn malformed/unknown Journey shapes,
    // future or unreadable books, or any other unsupported activity into
    // a permissive mailbox admission path.
    for (label, key, value) in [
        ("malformed", "Progress", json!("bad")),
        ("short-progress", "Progress", json!([0])),
        ("unknown", "FutureField", json!(1)),
        ("negative-power", "Power", json!(-1)),
        (
            "future-day",
            "Day",
            json!(dof100_native_host::journey::service_day(now).unwrap() + 1),
        ),
    ] {
        let mut damaged = before.clone();
        damaged["Festivals"][&account.id]["Journey"][key] = value;
        assert!(
            matches!(
                mailbox::prepare_mail(Some(&damaged), &character, now),
                Err(StoreError::InvalidRecord)
            ),
            "{label}"
        );
    }
    let mut unsupported = before.clone();
    unsupported["Festivals"][&account.id]["FlowerCount"] = json!(1);
    assert!(
        matches!(
            mailbox::prepare_mail(Some(&unsupported), &character, now),
            Err(StoreError::InvalidRecord)
        ),
        "other activity still explicitly closed"
    );
    assert_eq!(
        documents(&mut sql),
        source["BeforeDocuments"],
        "pure refusal does not write"
    );

    let schedule = JourneySchedule::from_json(&source["Settings"].to_string()).unwrap();
    assert!(schedule.enabled);
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = start_game(
        listener,
        store.clone(),
        pending.clone(),
        now as u64 * 1000,
        Some(&schedule),
    );
    let (stream, _, roster, selection) = join(
        addr,
        store.clone(),
        pending,
        &account,
        "aabbccddee77",
        now as u64 * 1000,
    );
    check_active_visibility(&roster, &source["Frames"]);
    let source_frames = source["Frames"]
        .as_array()
        .unwrap()
        .iter()
        .map(decode)
        .collect::<Vec<_>>();
    let expected_grave = selected_source_frames(&source_frames[grave_range(&source_frames)]);
    compare(
        &selection[grave_range(&selection)],
        &expected_grave,
        "actual C4 Grave mail recovery",
    );
    let expected_journey = source_frames
        .iter()
        .filter(|f| f[0] == 0 && matches!(opcode(f), 1292 | 1785))
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(expected_journey.len(), 2);
    let actual_journey = selection
        .iter()
        .filter(|f| f[0] == 0 && matches!(opcode(f), 1292 | 1785))
        .cloned()
        .collect::<Vec<_>>();
    compare(
        &actual_journey,
        &selected_source_frames(&expected_journey),
        "actual C4 preserved active Journey window",
    );
    let after_docs = documents(&mut sql);
    assert_eq!(after_docs.as_array().unwrap().len(), 1);
    assert_eq!(
        after_docs[0]["Revision"],
        source["AfterDocuments"][0]["Revision"]
    );
    assert_eq!(after_docs[0]["Payload"], *expected);
    assert_eq!(
        after_docs[0]["Payload"]["Festivals"][&account.id]["Journey"],
        *prior_journey
    );
    let after = store.account_snapshot(&account.id).unwrap();
    let mut row_expected = row(&source["AfterRole"]);
    let row_actual = after
        .characters
        .iter()
        .find(|r| r.id == character.id)
        .unwrap();
    assert_eq!(row_actual.state().unwrap(), row_expected.state().unwrap());
    row_expected.state_json = row_actual.state_json.clone();
    assert_eq!(row_actual, &row_expected);
    assert_eq!(after.globals, source["AfterGlobals"]);
    assert_eq!(after.revision, source["AfterRevision"].as_i64().unwrap());
    drop(stream);
    game.stop();
    println!(
        "NATIVE_JOURNEY_GRAVE_INTEROP_PASS C4=actual TCP Journey=unchanged Grave=actual source-mail bad-shapes=rejected SQL=actual"
    );
}
