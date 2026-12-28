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

fn active(value: &Value) -> dof100_native_host::skill_switch_projection::SwitchLoadout {
    dof100_native_host::skill_switch_projection::SwitchLoadout {
        skill: value["Skill"].as_u64().unwrap() as u16,
        parts: serde_json::from_value(value["Parts"].clone()).unwrap(),
    }
}
fn fault_matrix(store: &NativeMysqlStore, sql: &mut Conn, account: &AccountRecord, source: &Value) {
    use dof100_native_host::{
        selection_session::RequestedRoster,
        selection_switch::source_selected_runtime,
        skill_training::{self, ResetScope, TrainingPublication, TrainingScope},
        switch_commands,
    };
    use dof100_wire::{MessageKey, NativeServerWriter};
    let cases = source["Faults"].as_array().unwrap();
    assert_eq!(cases.len(), 8);
    let mut failures = 0;
    for case in cases {
        let op = case["Opcode"].as_u64().unwrap() as u16;
        let fail_at = case["FailAt"].as_u64().unwrap() as usize;
        let label = format!("actual outer C{op} send fault {fail_at}");
        let character = seed(sql, account, case);
        let sibling = row(&case["Sibling"]);
        let before = store.account_snapshot(&account.id).unwrap();
        let authority = RequestedRoster::from_physical(&before, &character).unwrap();
        same_row(&authority.row, row(&case["SelectedBefore"]), &label);
        assert_eq!(authority.fixed_revision, case["Token"].as_i64());
        let now = case["Now"].as_i64().unwrap();
        let body = decode(&case["Body"]);
        let mut selected = Some(character.clone());
        let mut snapshot = Some(before.clone());
        let mut roster = before.characters.clone();
        let attempts = case["Attempts"].as_array().unwrap();
        let mut writer = NativeServerWriter::new(FaultWriter {
            count: 0,
            fail_at,
            prefix: vec![],
            inspect: |index: usize, bytes: &[u8]| {
                let a = &attempts[index - 1];
                compare(
                    &[bytes.to_vec()],
                    &json!([a["Frame"]]),
                    &format!("{label} attempted {index}"),
                );
                let observed = store.account_snapshot(&account.id).unwrap();
                same_row(
                    observed
                        .characters
                        .iter()
                        .find(|r| r.id == character.id)
                        .unwrap(),
                    row(&a["Role"]),
                    &label,
                );
                same_row(
                    observed
                        .characters
                        .iter()
                        .find(|r| r.id == sibling.id)
                        .unwrap(),
                    row(&a["Sibling"]),
                    &label,
                );
                assert_eq!(observed.revision, a["Revision"].as_i64().unwrap());
                assert_eq!(observed.globals, a["Globals"]);
                assert_eq!(documents(sql), a["Documents"]);
            },
        });
        let result = (|| -> io::Result<()> {
            if op == 483 {
                let r = skill_training::execute_reset_scoped(
                    store,
                    ResetScope {
                        row: Some(&character),
                        account: Some(&account.id),
                        phase: "Town",
                        body: &body,
                        now,
                        authority: Some(&authority),
                    },
                )
                .map_err(io::Error::other)?;
                assert!(r.saved.is_some());
                r.publish_reset(
                    store,
                    &mut selected,
                    &mut snapshot,
                    &mut roster,
                    now,
                    |class, opcode, body| {
                        writer.write_packet(MessageKey { class, opcode }, body, false)
                    },
                )?;
            } else {
                assert_eq!(op, 29);
                let r = skill_training::execute_scoped(
                    store,
                    TrainingScope {
                        row: Some(&character),
                        account: Some(&account.id),
                        phase: "Town",
                        body: &body,
                        now,
                        authority: Some(&authority),
                    },
                )
                .map_err(io::Error::other)?;
                assert!(r.saved.is_some());
                r.publish_training(
                    TrainingPublication {
                        store,
                        selected: &mut selected,
                        owner_snapshot: &mut snapshot,
                        roster: &mut roster,
                        account: Some(&account.id),
                        now,
                    },
                    |class, opcode, body| {
                        writer.write_packet(MessageKey { class, opcode }, body, false)
                    },
                )?;
            }
            let after =
                source_selected_runtime(snapshot.as_ref().unwrap(), selected.as_ref().unwrap())
                    .map_err(io::Error::other)?;
            switch_commands::publish_skill_change(
                store,
                Some(&authority.row),
                Some(&after),
                "Town",
                now,
                |class, opcode, body| {
                    writer.write_packet(MessageKey { class, opcode }, body, false)
                },
            )
        })();
        if fail_at > 0 {
            failures += 1;
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::BrokenPipe);
            assert!(writer.failed());
            assert_eq!(case["TransportFailed"], true);
        } else {
            result.unwrap();
            assert!(!writer.failed());
        }
        let output = writer.into_inner();
        assert_eq!(output.count, attempts.len());
        compare(&output.prefix, &case["Frames"], &label);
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
        assert_eq!(physical.globals, case["FinalGlobals"]);
        assert_eq!(documents(sql), case["FinalDocuments"]);
        let logical = source_selected_runtime(&physical, &selected.unwrap()).unwrap();
        same_row(&logical, row(&case["SelectedAfter"]), &label);
        for a in attempts {
            same_row(&logical, row(&a["Selected"]), &label);
        }
        assert_eq!(snapshot.unwrap().revision, physical.revision);
        assert_eq!(roster, physical.characters);
    }
    assert_eq!(failures, 6);
    println!("NATIVE_SWITCH_SKILL_SYNC_FAULT_PASS cases=8 failures=6 original-prefix=true");
}
#[test]
#[ignore = "actual source C29/C483 switch notification suffix, SQL/TCP and writer failures; Actions only"]
fn actual_csharp_switch_skill_sync() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_SWITCH_SKILL_SYNC_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_SWITCH_SKILL_SYNC_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_switch_skill_sync_rust_")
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
    let deltas = source["Deltas"].as_array().unwrap();
    assert_eq!(deltas.len(), 4);
    for case in deltas {
        let packet = dof100_native_host::skill_switch_projection::change_packet(
            &active(&case["Prior"]),
            &active(&case["Next"]),
        )
        .unwrap();
        let expected = decode(&case["Body"]);
        if expected[0] == 0 {
            assert!(packet.is_none());
        } else {
            assert_eq!(packet, Some((1360, expected)));
        }
    }
    let case = &source["Normal"];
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
        join(addr, store.clone(), pending, &account, "aabbccddee91", now);
    let original = case["SelectionFrames"]
        .as_array()
        .unwrap()
        .iter()
        .map(decode)
        .collect::<Vec<_>>();
    assert_eq!(last_body(&selection, 1361), last_body(&original, 1361));
    let steps = case["Steps"].as_array().unwrap();
    assert_eq!(steps.len(), 14);
    let mut full_switch = 0;
    for step in steps {
        let label = step["Name"].as_str().unwrap();
        let op = step["Opcode"].as_u64().unwrap() as u16;
        eprintln!("C{op} {label}");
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
        assert_eq!(before.revision, step["BeforeRevision"].as_i64().unwrap());
        assert_eq!(before.globals, step["BeforeGlobals"]);
        if step["SqlFault"] == true {
            sql.query_drop("CREATE TRIGGER switch_sync_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='skill save failed'").unwrap();
        }
        let frames = command(&mut stream, &mut seq, op, &decode(&step["Body"]));
        if step["SqlFault"] == true {
            sql.query_drop("DROP TRIGGER switch_sync_fault").unwrap();
        }
        compare(&frames, &step["Frames"], label);
        if frames
            .last()
            .is_some_and(|p| p[0] == 0 && opcode(p) == 1361)
        {
            full_switch += 1;
        }
        let after = store.account_snapshot(&account.id).unwrap();
        let actual = after
            .characters
            .iter()
            .find(|r| r.id == character.id)
            .unwrap();
        same_row(actual, row(&step["AfterRole"]), label);
        same_row(
            after
                .characters
                .iter()
                .find(|r| r.id == sibling.id)
                .unwrap(),
            row(&step["AfterSibling"]),
            label,
        );
        assert_eq!(after.revision, step["AfterRevision"].as_i64().unwrap());
        assert_eq!(before.globals, after.globals);
        assert_eq!(after.globals, step["AfterGlobals"]);
        assert_eq!(before_docs, documents(&mut sql));
        assert_eq!(step["BeforeDocuments"], step["AfterDocuments"]);
        assert_eq!(
            serde_json::to_value(
                dof100_native_host::skill_switch_projection::active_switch(
                    actual,
                    (now / 1000) as i64,
                    false
                )
                .unwrap()
            )
            .unwrap(),
            step["Active"]
        );
        if step["Success"] == false {
            assert_eq!(before.characters, after.characters);
            assert_eq!(before.revision, after.revision);
        }
        if label == "reset-bound" {
            assert_eq!(actual.state().unwrap()["skill_switch_cn"]["Skill"], 38);
            assert_eq!(
                actual.state().unwrap()["skill_switch_cn"]["Parts"]
                    .as_array()
                    .unwrap()
                    .len(),
                1
            );
        }
    }
    assert_eq!(full_switch, 4);
    let final_state = store.account_snapshot(&account.id).unwrap();
    same_row(
        final_state
            .characters
            .iter()
            .find(|r| r.id == character.id)
            .unwrap(),
        row(&case["Final"]),
        "before actual restart",
    );
    assert_eq!(
        final_state.revision,
        case["FinalRevision"].as_i64().unwrap()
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
    let (stream, _, reselected) = join(addr, store.clone(), pending, &account, "aabbccddee92", now);
    let expected = case["RejoinFrames"]
        .as_array()
        .unwrap()
        .iter()
        .map(decode)
        .collect::<Vec<_>>();
    for op in [19, 1361] {
        assert_eq!(last_body(&reselected, op), last_body(&expected, op));
    }
    assert_eq!(last_body(&reselected, 1361), [38, 0, 1, 1, 12, 3, 12, 0]);
    let after = store.account_snapshot(&account.id).unwrap();
    same_row(
        after
            .characters
            .iter()
            .find(|r| r.id == character.id)
            .unwrap(),
        row(&case["RejoinPhysical"]),
        "actual relogin",
    );
    assert_eq!(after.revision, case["RejoinRevision"].as_i64().unwrap());
    assert_eq!(after.globals, case["RejoinGlobals"]);
    assert_eq!(documents(&mut sql), case["RejoinDocuments"]);
    drop(stream);
    game.stop();
    fault_matrix(&store, &mut sql, &account, &source);
    println!(
        "NATIVE_SWITCH_SKILL_SYNC_PASS commands={} N1361={full_switch} direct-N1360-shapes=4 actual-relogin=true",
        steps.len()
    );
}
