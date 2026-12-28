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
    eprintln!("native switch fixture auth roster {mac}");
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
fn last_body(frames: &[Vec<u8>], op: u16) -> Vec<u8> {
    frames
        .iter()
        .rev()
        .find(|f| f[0] == 0 && opcode(f) == op)
        .unwrap_or_else(|| panic!("missing real N{op}"))[16..]
        .to_vec()
}

fn command(stream: &mut TcpStream, seq: &mut u16, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
    request(stream, seq, op, body);
    // The next real serialized command gives a definite boundary even if
    // the preceding SQL stage takes longer than an arbitrary idle timeout.
    request(stream, seq, 637, &[255]);
    let mut frames = Vec::new();
    loop {
        let f = frame(stream).expect("real serialized C637 fence");
        if f[0] == 1 && opcode(&f) == 637 {
            assert_eq!(&f[16..], &[0, 1, 0]);
            break;
        }
        frames.push(f);
        assert!(frames.len() < 1000);
    }
    frames
}

struct FaultWriter<F> {
    count: usize,
    fail_at: usize,
    inspect: F,
    prefix: Vec<Vec<u8>>,
}
impl<F: FnMut(usize, &[u8])> Write for FaultWriter<F> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.count += 1;
        (self.inspect)(self.count, bytes);
        if self.count == self.fail_at {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "actual switch writer injected failure",
            ));
        }
        self.prefix.push(bytes.to_vec());
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn actual_fault_matrix(
    store: &NativeMysqlStore,
    sql: &mut Conn,
    account: &AccountRecord,
    source: &Value,
) {
    use dof100_native_host::{
        selection_session::RequestedRoster,
        selection_switch::source_selected_runtime,
        switch_commands::{self, SwitchScope},
    };
    use dof100_wire::{MessageKey, NativeServerWriter};
    let cases = source["FaultCases"].as_array().unwrap();
    assert_eq!(cases.len(), 19);
    let mut failures = 0;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        let fail_at = case["FailAt"].as_u64().unwrap() as usize;
        let label = format!("{name} fail={fail_at}");
        let character = seed(sql, account, case);
        let sibling = row(&case["Sibling"]);
        let before = store.account_snapshot(&account.id).unwrap();
        let authority = RequestedRoster::from_physical(&before, &character).unwrap();
        same_row(&authority.row, row(&case["SelectedBefore"]), &label);
        assert_eq!(authority.fixed_revision, case["Token"].as_i64());
        if case["SqlFault"] == true {
            sql.query_drop("CREATE TRIGGER switch_commands_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='switch send SQL failure'").unwrap();
        }
        let result = switch_commands::execute(
            store,
            SwitchScope {
                selected: Some(&character),
                authority: Some(&authority),
                account: Some(&account.id),
                current: true,
                phase: "Town",
                body: &decode(&case["Body"]),
                now: case["Now"].as_i64().unwrap(),
            },
        )
        .unwrap();
        if case["SqlFault"] == true {
            sql.query_drop("DROP TRIGGER switch_commands_fault")
                .unwrap();
        }
        let wrote = result.saved.is_some();
        assert_eq!(
            wrote,
            case["FinalRevision"].as_i64().unwrap() != before.revision,
            "{label}"
        );
        let mut selected = Some(character.clone());
        let mut snapshot = Some(before.clone());
        let mut roster = before.characters.clone();
        let attempts = case["Attempts"].as_array().unwrap();
        let mut writer = NativeServerWriter::new(FaultWriter {
            count: 0,
            fail_at,
            prefix: Vec::new(),
            inspect: |index: usize, bytes: &[u8]| {
                let a = &attempts[index - 1];
                assert_eq!(
                    bytes,
                    decode(&a["Frame"]),
                    "{label} attempted frame {index}"
                );
                let physical = store.account_snapshot(&account.id).unwrap();
                same_row(
                    physical
                        .characters
                        .iter()
                        .find(|r| r.id == character.id)
                        .unwrap(),
                    row(&a["Role"]),
                    &label,
                );
                same_row(
                    physical
                        .characters
                        .iter()
                        .find(|r| r.id == sibling.id)
                        .unwrap(),
                    row(&a["Sibling"]),
                    &label,
                );
                assert_eq!(physical.revision, a["Revision"].as_i64().unwrap());
                assert_eq!(physical.globals, a["Globals"]);
                assert_eq!(documents(sql), a["Documents"]);
            },
        });
        let published = result.publish(
            &mut selected,
            &mut snapshot,
            &mut roster,
            |class, opcode, body| writer.write_packet(MessageKey { class, opcode }, body, false),
        );
        if fail_at > 0 {
            failures += 1;
            assert_eq!(published.unwrap_err().kind(), io::ErrorKind::BrokenPipe);
            assert!(writer.failed());
            assert_eq!(case["TransportFailed"], true);
        } else {
            published.unwrap();
            assert!(!writer.failed());
        }
        let output = writer.into_inner();
        assert_eq!(output.count, attempts.len());
        let expected = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(decode)
            .collect::<Vec<_>>();
        assert_eq!(output.prefix, expected);
        let physical = store.account_snapshot(&account.id).unwrap();
        same_row(
            physical
                .characters
                .iter()
                .find(|r| r.id == character.id)
                .unwrap(),
            row(&case["Final"]),
            &label,
        );
        same_row(
            physical
                .characters
                .iter()
                .find(|r| r.id == sibling.id)
                .unwrap(),
            row(&case["FinalSibling"]),
            &label,
        );
        assert_eq!(physical.revision, case["FinalRevision"].as_i64().unwrap());
        assert_eq!(physical.globals, case["FinalWorld"]);
        assert_eq!(documents(sql), case["FinalDocuments"]);
        let selected = if wrote {
            source_selected_runtime(&physical, &selected.unwrap()).unwrap()
        } else {
            authority.row
        };
        same_row(&selected, row(&case["SelectedAfter"]), &label);
        for a in attempts {
            same_row(&selected, row(&a["Selected"]), &label);
        }
        assert_eq!(
            snapshot.unwrap().revision,
            if wrote {
                physical.revision
            } else {
                before.revision
            }
        );
        assert_eq!(
            roster,
            if wrote {
                physical.characters
            } else {
                before.characters
            }
        );
    }
    assert_eq!(failures, 14);
    println!(
        "NATIVE_SWITCH_FAULT_PASS cases={} failures={failures} actual-writer=actual source-order=exact",
        cases.len()
    );
}
#[test]
#[ignore = "actual CSharp C1421 SQL/TCP parity; Actions only"]
fn actual_csharp_switch_commands() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_SWITCH_COMMANDS_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_SWITCH_COMMANDS_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_switch_commands_rust_")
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
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    let mut count = 0;
    let mut commits = 0;
    let mut rejects = 0;
    for (i, case) in cases.iter().enumerate() {
        let character = seed(&mut sql, &account, case);
        let sibling = row(&case["Sibling"]);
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
            join(addr, store.clone(), pending, &account, "aabbccddee81", now);
        let original = case["SelectionFrames"]
            .as_array()
            .unwrap()
            .iter()
            .map(decode)
            .collect::<Vec<_>>();
        assert_eq!(last_body(&selection, 1361), last_body(&original, 1361));
        let steps = case["Steps"].as_array().unwrap();
        for step in steps {
            let label = step["Name"].as_str().unwrap();
            eprintln!("C1421 {label}");
            let body = decode(&step["Body"]);
            if step["Stale"] == true {
                // The source fixture performs two actual sibling SetCube
                // operations, returning the balance to its original value
                // while advancing the hidden material revision. Replay only
                // that committed external authority, never the cached role.
                let existing = store.account_snapshot(&account.id).unwrap();
                let current = existing.globals["AccountFixedMaterials"][&account.id].clone();
                let changed = &step["BeforeGlobals"]["AccountFixedMaterials"][&account.id];
                assert_eq!(current["Counts"], changed["Counts"]);
                assert_ne!(current["Revision"], changed["Revision"]);
                assert!(step["BeforeRevision"].as_i64().unwrap() > existing.revision);
                let sibling_before = row(&step["BeforeSibling"]);
                sql.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id",params!{"row"=>serde_json::to_string(&sibling_before).unwrap(),"id"=>sibling.id}).unwrap();
                sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>step["BeforeRevision"].as_i64().unwrap(),"globals"=>step["BeforeGlobals"].to_string()}).unwrap();
            }
            let before = store.account_snapshot(&account.id).unwrap();
            let before_docs = documents(&mut sql);
            same_row(
                before
                    .characters
                    .iter()
                    .find(|r| r.id == character.id)
                    .unwrap(),
                row(&step["BeforeRole"]),
                label,
            );
            same_row(
                before
                    .characters
                    .iter()
                    .find(|r| r.id == sibling.id)
                    .unwrap(),
                row(&step["BeforeSibling"]),
                label,
            );
            assert_eq!(
                before.revision,
                step["BeforeRevision"].as_i64().unwrap(),
                "{label} original SQL revision"
            );
            assert_eq!(
                before.globals, step["BeforeGlobals"],
                "{label} original world"
            );
            if step["Fault"] == true {
                sql.query_drop("CREATE TRIGGER switch_commands_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='switch save failed'").unwrap();
            }
            let frames = command(&mut stream, &mut seq, 1421, &body);
            if step["Fault"] == true {
                sql.query_drop("DROP TRIGGER switch_commands_fault")
                    .unwrap();
            }
            compare(&frames, &step["Frames"], label);
            let after = store.account_snapshot(&account.id).unwrap();
            same_row(
                after
                    .characters
                    .iter()
                    .find(|r| r.id == character.id)
                    .unwrap(),
                row(&step["AfterRole"]),
                label,
            );
            same_row(
                after
                    .characters
                    .iter()
                    .find(|r| r.id == sibling.id)
                    .unwrap(),
                row(&step["AfterSibling"]),
                label,
            );
            assert_eq!(before.globals, after.globals, "{label} world unchanged");
            assert_eq!(after.globals, step["AfterGlobals"], "{label} source world");
            assert_eq!(before_docs, documents(&mut sql), "{label} docs unchanged");
            assert_eq!(step["BeforeDocuments"], step["AfterDocuments"]);
            let delta =
                step["AfterRevision"].as_i64().unwrap() - step["BeforeRevision"].as_i64().unwrap();
            assert_eq!(
                after.revision - before.revision,
                delta,
                "{label} original commit boundary"
            );
            assert_eq!(after.revision, step["AfterRevision"].as_i64().unwrap());
            assert_eq!(frames[0][16] == 1, step["Success"].as_bool().unwrap());
            if step["Success"] == false {
                assert_eq!(
                    before.characters, after.characters,
                    "{label} failed physical mutation"
                );
                assert_eq!(delta, 0);
                rejects += 1;
            } else if delta == 1 {
                commits += 1;
            }
            let active = dof100_native_host::skill_switch_projection::active_switch(
                after
                    .characters
                    .iter()
                    .find(|r| r.id == character.id)
                    .unwrap(),
                (now / 1000) as i64,
                false,
            )
            .unwrap();
            assert_eq!(
                serde_json::to_value(active).unwrap(),
                step["Active"],
                "{label} live bound instance"
            );
            count += 1;
        }
        let final_snapshot = store.account_snapshot(&account.id).unwrap();
        assert_eq!(
            final_snapshot.revision,
            case["FinalRevision"].as_i64().unwrap()
        );
        same_row(
            final_snapshot
                .characters
                .iter()
                .find(|r| r.id == character.id)
                .unwrap(),
            row(&case["Final"]),
            "physical final before reconnect",
        );
        drop(stream);
        game.stop();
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
        let (mut stream, mut seq, reselected) =
            join(addr, store.clone(), pending, &account, "aabbccddee82", now);
        let source_reselected = case["RejoinFrames"]
            .as_array()
            .unwrap()
            .iter()
            .map(decode)
            .collect::<Vec<_>>();
        assert_eq!(
            last_body(&reselected, 1361),
            last_body(&source_reselected, 1361)
        );
        if i == 0 {
            assert_eq!(last_body(&reselected, 1361)[2], 25);
            let frames = command(&mut stream, &mut seq, 1421, &[38, 0, 12, 49, 255, 255]);
            compare(&frames, &case["RetryFrames"], "fresh authority retry");
        }
        let after = store.account_snapshot(&account.id).unwrap();
        same_row(
            after
                .characters
                .iter()
                .find(|r| r.id == character.id)
                .unwrap(),
            row(&case["RejoinPhysical"]),
            "actual source restored C4",
        );
        assert_eq!(after.globals, case["RejoinGlobals"]);
        assert_eq!(after.revision, case["RejoinRevision"].as_i64().unwrap());
        assert_eq!(documents(&mut sql), case["RejoinDocuments"]);
        drop(stream);
        game.stop();
    }
    actual_fault_matrix(&store, &mut sql, &account, &source);
    assert!(commits >= 50);
    assert!(rejects >= 10);
    println!(
        "NATIVE_SWITCH_COMMANDS_PASS commands={count} commits={commits} rejected={rejects} real-CAS=actual relogin=actual"
    );
}
