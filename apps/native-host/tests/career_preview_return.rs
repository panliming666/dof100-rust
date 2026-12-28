#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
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
    let character = row(&case["PhysicalBefore"]);
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:row)",
        params! {"owner"=>&account.id,"row"=>serde_json::to_string(account).unwrap()},
    )
    .unwrap();
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,0,:row)",params!{"id"=>character.id,"owner"=>&character.account_id,"slot"=>character.slot,"name"=>&character.name,"row"=>serde_json::to_string(&character).unwrap()}).unwrap();
    let sibling = row(&case["Sibling"]);
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,1,:row)",params!{"id"=>sibling.id,"owner"=>&sibling.account_id,"slot"=>sibling.slot,"name"=>&sibling.name,"row"=>serde_json::to_string(&sibling).unwrap()}).unwrap();
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>case["BeforeRevision"].as_i64().unwrap(),"globals"=>case["BeforeGlobals"].to_string()}).unwrap();
    character
}
fn documents(sql: &mut Conn) -> Value {
    let docs: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    Value::Array(docs.into_iter().map(|(key,revision,payload)|json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&payload).unwrap(),"Raw":payload})).collect())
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
        assert_eq!(&p[13..16], &e[13..16], "{label} reserved/compression");
        if p[15] == 1 {
            assert_eq!(p[0], 0);
            assert_eq!(&p[7..15], &e[7..15], "{label} original compressed header");
            let decompress = |frame: &[u8]| {
                let mut result = Vec::new();
                flate2::read::ZlibDecoder::new(&frame[16..])
                    .read_to_end(&mut result)
                    .unwrap();
                result
            };
            assert_eq!(
                decompress(&p),
                decompress(&e),
                "{label} exact decompressed contents"
            );
            continue;
        }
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
) -> (TcpStream, u16, Vec<Vec<u8>>) {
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
    request(&mut stream, &mut seq, 4, &[0, 0]);
    // A loaded source character sends the selection tail N1605/N1606/N1.
    // Do not mistake a temporary pause in C4 for a completed login.
    let mut selection = Vec::new();
    loop {
        let f = frame(&mut stream).expect("actual selection terminal N1605/N1606/N1");
        selection.push(f);
        if selection.len() >= 3
            && selection[selection.len() - 3..]
                .iter()
                .map(|f| (f[0], opcode(f)))
                .eq([(0, 1605), (0, 1606), (0, 1)])
        {
            break;
        }
        assert!(selection.len() < 1000);
    }
    assert!(
        drain_to_idle(&mut stream).is_empty(),
        "unexpected selection suffix"
    );
    assert!(
        selection
            .iter()
            .any(|f| f[0] == 1 && opcode(f) == 4 && f[16] == 1)
    );
    (stream, seq, selection)
}

fn same_row(actual: &CharacterRecord, mut expected: CharacterRecord, label: &str) {
    assert_eq!(
        actual.state().unwrap(),
        expected.state().unwrap(),
        "role source {label}"
    );
    expected.state_json = actual.state_json.clone();
    assert_eq!(actual, &expected, "physical role {label}");
}
fn unchanged_except_location(before: &CharacterRecord, after: &CharacterRecord, location: bool) {
    let mut a = before.state().unwrap();
    let mut b = after.state().unwrap();
    if location {
        a.as_object_mut().unwrap().remove("last_public_town");
        b.as_object_mut().unwrap().remove("last_public_town");
    }
    assert_eq!(a, b, "no other role field changed");
    let mut copy = after.clone();
    copy.state_json = before.state_json.clone();
    assert_eq!(&copy, before);
}
fn last_body(frames: &[Vec<u8>], op: u16) -> Vec<u8> {
    frames
        .iter()
        .rev()
        .find(|f| f[0] == 0 && opcode(f) == op)
        .unwrap_or_else(|| panic!("missing real N{op}"))[16..]
        .to_vec()
}
#[test]
#[ignore = "actual source public career preview return with nonempty switch, source wrong-map and real native TCP; Actions only"]
fn actual_csharp_career_preview_return() {
    use dof100_native_host::{
        career_preview::{self as preview, Action},
        room_loading::RoomRuntime,
    };
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_CAREER_PREVIEW_RETURN_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let wrong = source["WrongMap"].as_array().unwrap();
    assert_eq!(wrong.len(), 2);
    for case in wrong {
        let runtime = RoomRuntime {
            phase: case["Phase"].as_str().unwrap().to_owned(),
            dungeon_id: case["Dungeon"].as_u64().unwrap() as u32,
            map_id: case["Map"].as_u64().unwrap() as u32,
            ..RoomRuntime::default()
        };
        assert_ne!(runtime.map_id, preview::ROOM);
        let op = case["Opcode"].as_u64().unwrap() as u16;
        let body = decode(&case["Body"]);
        assert_eq!(case["Handled"], true);
        assert_eq!(case["Current"], true);
        let action = preview::route(&runtime, true, 0, false, op, &body);
        if op == 37 {
            assert_eq!(action, Action::Silent);
            assert!(case["Frames"].as_array().unwrap().is_empty());
        } else {
            assert_eq!(op, 191);
            assert_eq!(action, Action::State);
            let expected = decode(&case["Frames"][0]);
            let packet = preview::actor_state(case["Id"].as_u64().unwrap() as u16, &body);
            assert_eq!(
                (packet.class, packet.opcode),
                (expected[0], opcode(&expected))
            );
            assert_eq!(packet.body, expected[16..]);
        }
        assert_eq!(case["Before"], case["After"]);
        assert_eq!(case["BeforeRevision"], case["AfterRevision"]);
        assert_eq!(case["BeforeDocuments"], case["AfterDocuments"]);
    }
    let case = &source["Public"];
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_CAREER_PREVIEW_RETURN_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_career_preview_return_rust_")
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
    let character = seed(&mut sql, &account, case);
    let now = case["Now"].as_u64().unwrap() * 1000;
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let config = NativeGameConfig {
        public_address: Ipv4Addr::LOCALHOST,
        relay_port: 20181,
        roster_slots: 50,
    };
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        config.clone(),
        Arc::new(Clock(now)),
    )
    .unwrap();
    let (mut stream, mut seq, selection) =
        join(addr, store.clone(), pending, &account, "aabbccddee77", now);
    let original = case["SelectionFrames"]
        .as_array()
        .unwrap()
        .iter()
        .map(decode)
        .collect::<Vec<_>>();
    for op in [19, 1361] {
        assert_eq!(
            last_body(&selection, op),
            last_body(&original, op),
            "real original selected {op}"
        );
    }
    assert!(last_body(&selection, 1361).len() > 3, "not an empty switch");
    let mut steps = 0;
    let mut public_saves = 0;
    let mut returned = None;
    for step in case["Steps"].as_array().unwrap() {
        let op = step["Opcode"].as_u64().unwrap() as u16;
        let body = decode(&step["Body"]);
        let label = format!("public39 C{op} #{steps}");
        eprintln!("{label}");
        let before = store.account_snapshot(&account.id).unwrap();
        let before_docs = documents(&mut sql);
        request(&mut stream, &mut seq, op, &body);
        let frames = drain_to_idle(&mut stream);
        compare(&frames, &step["Frames"], &label);
        let after = store.account_snapshot(&account.id).unwrap();
        let actual_before = before
            .characters
            .iter()
            .find(|r| r.id == character.id)
            .unwrap();
        let actual_after = after
            .characters
            .iter()
            .find(|r| r.id == character.id)
            .unwrap();
        let source_before = row(&step["BeforeRole"]);
        let source_after = row(&step["AfterRole"]);
        // Every permitted public location save is the original independent
        // SQL resume point; nothing else in the role may change during preview.
        let location = op == 36 || op == 16 || op == 42;
        if !step["Setup"].as_bool().unwrap() {
            unchanged_except_location(actual_before, actual_after, location);
            unchanged_except_location(&source_before, &source_after, location);
        }
        same_row(actual_after, source_after.clone(), &label);
        assert_eq!(
            before.characters.iter().find(|r| r.id != character.id),
            after.characters.iter().find(|r| r.id != character.id),
            "{label} sibling"
        );
        assert_eq!(
            step["BeforeSibling"], step["AfterSibling"],
            "{label} source sibling"
        );
        assert_eq!(
            before.globals, after.globals,
            "{label} no unrelated world change"
        );
        assert_eq!(
            step["BeforeGlobals"], step["AfterGlobals"],
            "{label} source world"
        );
        assert_eq!(
            before_docs,
            documents(&mut sql),
            "{label} no document mutation"
        );
        assert_eq!(
            step["BeforeDocuments"], step["AfterDocuments"],
            "{label} source no document mutation"
        );
        let delta =
            step["AfterRevision"].as_i64().unwrap() - step["BeforeRevision"].as_i64().unwrap();
        assert_eq!(
            after.revision - before.revision,
            delta,
            "{label} source SQL boundary"
        );
        if op == 16 && delta == 1 {
            public_saves += 1;
            assert_eq!(
                actual_after.state().unwrap()["last_public_town"],
                json!({"Town":39,"Area":0,"X":650,"Y":220,"Dir":5})
            );
        }
        if op == 37 {
            assert!(
                !frames
                    .iter()
                    .any(|f| f[0] == 0 && matches!(opcode(f), 19 | 1361)),
                "preview must not overwrite local skills"
            );
        }
        if op == 42 {
            let area = last_body(&frames, 23);
            assert_eq!(u32::from_le_bytes(area[2..6].try_into().unwrap()), 39);
            assert_eq!(area[6], 0);
            assert_eq!(u16::from_le_bytes(area[7..9].try_into().unwrap()), 650);
            assert_eq!(u16::from_le_bytes(area[9..11].try_into().unwrap()), 220);
            for op in [19, 1361] {
                assert_eq!(
                    last_body(&frames, op),
                    last_body(&selection, op),
                    "real skill/switch after C42"
                );
            }
            returned = Some(frames);
        }
        steps += 1;
    }
    assert_eq!(public_saves, 1);
    let returned = returned.unwrap();
    let saved = store.account_snapshot(&account.id).unwrap();
    let saved_docs = documents(&mut sql);
    drop(stream);
    game.stop();
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        config.clone(),
        Arc::new(Clock(now)),
    )
    .unwrap();
    let (mut stream, mut seq, reselected) =
        join(addr, store.clone(), pending, &account, "aabbccddee78", now);
    let source_reselected = case["RejoinFrames"]
        .as_array()
        .unwrap()
        .iter()
        .map(decode)
        .collect::<Vec<_>>();
    for op in [19, 1361] {
        assert_eq!(last_body(&reselected, op), last_body(&returned, op));
        assert_eq!(
            last_body(&reselected, op),
            last_body(&source_reselected, op)
        );
    }
    let after = store.account_snapshot(&account.id).unwrap();
    unchanged_except_location(
        saved
            .characters
            .iter()
            .find(|r| r.id == character.id)
            .unwrap(),
        after
            .characters
            .iter()
            .find(|r| r.id == character.id)
            .unwrap(),
        true,
    );
    assert_eq!(
        after
            .characters
            .iter()
            .find(|r| r.id == character.id)
            .unwrap()
            .state()
            .unwrap()["last_public_town"],
        json!({"Town":39,"Area":0,"X":650,"Y":220,"Dir":5})
    );
    same_row(
        after
            .characters
            .iter()
            .find(|r| r.id == character.id)
            .unwrap(),
        row(&case["RejoinPhysical"]),
        "actual persisted source relogin",
    );
    assert_eq!(documents(&mut sql), saved_docs);
    assert_eq!(case["FinalDocuments"], case["RejoinDocuments"]);
    let interrupted = &case["Abrupt"];
    // After ordinary real relogin, enter the client-only practice room a
    // second time. Deliberately close this live TCP in Dungeon without C42.
    let abrupt_steps = interrupted["Steps"].as_array().unwrap();
    assert_eq!(abrupt_steps.len(), 6);
    for step in abrupt_steps {
        let op = step["Opcode"].as_u64().unwrap() as u16;
        let label = format!("interrupted preview C{op}");
        let before = store.account_snapshot(&account.id).unwrap();
        let before_docs = documents(&mut sql);
        request(&mut stream, &mut seq, op, &decode(&step["Body"]));
        let frames = drain_to_idle(&mut stream);
        compare(&frames, &step["Frames"], &label);
        let after = store.account_snapshot(&account.id).unwrap();
        assert_eq!(before.characters, after.characters, "{label} physical rows");
        assert_eq!(before.globals, after.globals, "{label} world");
        assert_eq!(before.revision, after.revision, "{label} no SQL revision");
        assert_eq!(before_docs, documents(&mut sql), "{label} docs");
        assert_eq!(step["BeforeRole"], step["AfterRole"]);
        assert_eq!(step["BeforeSibling"], step["AfterSibling"]);
        assert_eq!(step["BeforeGlobals"], step["AfterGlobals"]);
        assert_eq!(step["BeforeRevision"], step["AfterRevision"]);
        assert_eq!(step["BeforeDocuments"], step["AfterDocuments"]);
        same_row(
            after
                .characters
                .iter()
                .find(|r| r.id == character.id)
                .unwrap(),
            row(&step["AfterRole"]),
            &label,
        );
    }
    let before_close = store.account_snapshot(&account.id).unwrap();
    let before_close_docs = documents(&mut sql);
    assert_eq!(interrupted["BeforeClose"], interrupted["AfterClose"]);
    assert_eq!(
        interrupted["BeforeCloseRevision"],
        interrupted["AfterCloseRevision"]
    );
    assert_eq!(
        interrupted["BeforeCloseWorld"],
        interrupted["AfterCloseWorld"]
    );
    assert_eq!(
        interrupted["BeforeCloseDocs"],
        interrupted["AfterCloseDocs"]
    );
    drop(stream);
    game.stop();
    let after_close = store.account_snapshot(&account.id).unwrap();
    assert_eq!(before_close.characters, after_close.characters);
    assert_eq!(before_close.globals, after_close.globals);
    assert_eq!(before_close.revision, after_close.revision);
    assert_eq!(before_close_docs, documents(&mut sql));
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        config,
        Arc::new(Clock(now)),
    )
    .unwrap();
    let (stream, _, again) = join(addr, store.clone(), pending, &account, "aabbccddee79", now);
    let original = interrupted["RestartFrames"]
        .as_array()
        .unwrap()
        .iter()
        .map(decode)
        .collect::<Vec<_>>();
    for op in [19, 1361] {
        assert_eq!(
            last_body(&again, op),
            last_body(&reselected, op),
            "skills/switch after actual interrupted preview"
        );
        assert_eq!(
            last_body(&again, op),
            last_body(&original, op),
            "source interrupted restart"
        );
    }
    let last = store.account_snapshot(&account.id).unwrap();
    same_row(
        last.characters
            .iter()
            .find(|r| r.id == character.id)
            .unwrap(),
        row(&interrupted["RestartPhysical"]),
        "source interrupted restart row",
    );
    assert_eq!(documents(&mut sql), before_close_docs);
    assert_eq!(interrupted["BeforeCloseDocs"], interrupted["RestartDocs"]);
    assert_eq!(interrupted["BeforeCloseWorld"], interrupted["RestartWorld"]);
    assert_eq!(last.characters, before_close.characters);
    assert_eq!(last.globals, before_close.globals);
    assert_eq!(
        last.revision - before_close.revision,
        interrupted["RestartRevision"].as_i64().unwrap()
            - interrupted["BeforeCloseRevision"].as_i64().unwrap()
    );
    drop(stream);
    game.stop();
    println!(
        "NATIVE_CAREER_PREVIEW_ABORT_PASS live=6 source-close=actual TCP-drop=actual restart=actual no-C42=actual"
    );
    println!(
        "NATIVE_CAREER_PREVIEW_RETURN_PASS commands={steps} actual-public39=real nonempty-skill-switch=real source-wrongmap=2 SQL=real relogin=real"
    );
}
