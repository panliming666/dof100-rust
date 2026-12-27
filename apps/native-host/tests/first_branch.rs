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
    unselected: Option<&Value>,
) -> (TcpStream, u16, Vec<Vec<u8>>) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":account.id,"password":"branch-test-only","mac":mac})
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
    eprintln!("native branch fixture auth roster {mac}");
    request(
        &mut stream,
        &mut seq,
        585,
        &[&[0u8; 8][..], mac.as_bytes()].concat(),
    );
    request(&mut stream, &mut seq, 8, &[]);
    let roster = drain_to_idle(&mut stream);
    assert!(roster.iter().any(|f| f[0] == 0 && opcode(f) == 2));
    if let Some(expected) = unselected {
        let body = (1..=13).map(|x| x * 7).chain([1]).collect::<Vec<u8>>();
        let frames = command(&mut stream, &mut seq, 1880, &body);
        compare(&frames, expected, "real unselected original C1880");
    }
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

fn check_step(
    store: &NativeMysqlStore,
    sql: &mut Conn,
    stream: &mut TcpStream,
    seq: &mut u16,
    roles: (&AccountRecord, &CharacterRecord, &CharacterRecord),
    step: &Value,
) {
    let (account, character, sibling) = roles;
    let label = step["Name"].as_str().unwrap();
    let op = step["Opcode"].as_u64().unwrap() as u16;
    eprintln!("C{op} {label}");
    if step["Stale"] == true {
        let existing = store.account_snapshot(&account.id).unwrap();
        let prior = &existing.globals["AccountFixedMaterials"][&account.id];
        let changed = &step["BeforeGlobals"]["AccountFixedMaterials"][&account.id];
        assert_eq!(prior["Counts"], changed["Counts"]);
        assert_ne!(prior["Revision"], changed["Revision"]);
        assert!(step["BeforeRevision"].as_i64().unwrap() > existing.revision);
        sql.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id",params!{"row"=>serde_json::to_string(&row(&step["BeforeSibling"])).unwrap(),"id"=>sibling.id}).unwrap();
        sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>step["BeforeRevision"].as_i64().unwrap(),"globals"=>step["BeforeGlobals"].to_string()}).unwrap();
    }
    let before = store.account_snapshot(&account.id).unwrap();
    let docs = documents(sql);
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
        "{label} original before revision"
    );
    assert_eq!(
        before.globals, step["BeforeGlobals"],
        "{label} original before world"
    );
    if step["SqlFault"] == true {
        sql.query_drop("CREATE TRIGGER branch_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='branch source SQL failure'").unwrap();
    }
    let frames = command(stream, seq, op, &decode(&step["Body"]));
    if step["SqlFault"] == true {
        sql.query_drop("DROP TRIGGER branch_fault").unwrap();
    }
    compare(&frames, &step["Frames"], label);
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
    assert_eq!(
        after.revision,
        step["AfterRevision"].as_i64().unwrap(),
        "{label} original after revision"
    );
    assert_eq!(
        after.globals, step["AfterGlobals"],
        "{label} original after world"
    );
    assert_eq!(docs, documents(sql));
    assert_eq!(step["BeforeDocuments"], step["AfterDocuments"]);
    if step["Success"] == false || label.contains("repeat") {
        assert_eq!(before.characters, after.characters);
        assert_eq!(before.revision, after.revision);
    }
    if label.contains("actual") {
        assert_eq!(step["FileLogicalMatches"], true);
        let logical =
            dof100_native_host::selection_switch::source_selected_runtime(&after, actual).unwrap();
        same_row(
            &logical,
            row(&step["SelectedAfter"]),
            "actual in-memory source Arad projection",
        );
        let state = actual.state().unwrap();
        assert_eq!(state["grow_type"], 1);
        assert_eq!(state["sp_spent"], 0);
        assert!(
            state["skills"]
                .as_array()
                .unwrap()
                .iter()
                .any(|r| r[0] == 12 && r[1] == 1)
        );
        assert_eq!(
            before.globals["AccountFixedMaterials"],
            after.globals["AccountFixedMaterials"]
        );
        assert!(frames.iter().any(|p| p[0] == 0 && opcode(p) == 1331));
    }
}

struct BranchFaultWriter<F> {
    count: usize,
    fail_at: usize,
    inspect: F,
    prefix: Vec<Vec<u8>>,
}
impl<F: FnMut(usize, &[u8])> Write for BranchFaultWriter<F> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.count += 1;
        (self.inspect)(self.count, bytes);
        if self.count == self.fail_at {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "actual C1880 writer failure",
            ));
        }
        self.prefix.push(bytes.to_vec());
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn fault_matrix(store: &NativeMysqlStore, sql: &mut Conn, account: &AccountRecord, source: &Value) {
    use dof100_native_host::{
        adventure_session::AdventureSession,
        branch_command::{self, BranchScope},
        quest_abandon::ConfiguredQuestActivity,
        selection_session::RequestedRoster,
        selection_switch::source_selected_runtime,
    };
    use dof100_wire::{MessageKey, NativeServerWriter};
    let cases = source["Faults"].as_array().unwrap();
    assert_eq!(cases.len(), 19);
    let mut failures = 0;
    let mut sql_faults = 0;
    for case in cases {
        let fail_at = case["FailAt"].as_u64().unwrap() as usize;
        let sql_fault = case["SqlFault"].as_bool().unwrap();
        let label = format!(
            "actual C1880 positive={} send failure {fail_at} arad SQL {sql_fault}",
            case["Positive"]
        );
        let character = seed(sql, account, case);
        let sibling = row(&case["Sibling"]);
        let before = store.account_snapshot(&account.id).unwrap();
        let authority = RequestedRoster::from_physical(&before, &character).unwrap();
        same_row(&authority.row, row(&case["SelectedBefore"]), &label);
        assert_eq!(authority.fixed_revision, case["Token"].as_i64());
        let now = case["Now"].as_i64().unwrap();
        let mut cache = AdventureSession::from_snapshot(&before, character.id, now).unwrap();
        let activity = ConfiguredQuestActivity {
            visible_events: Default::default(),
            sanctuary_week: -1,
        };
        let result = branch_command::execute(
            store,
            BranchScope {
                selected: Some(&character),
                authority: Some(&authority),
                account: Some(&account.id),
                phase: "Town",
                current_owner: true,
                body: &decode(&case["Body"]),
                now,
                blade_song_open: false,
                audience: branch_command::BranchAudience::Solo,
                adventure: Some(&cache),
                guild: (0, 0),
                activity: &activity,
            },
        )
        .unwrap();
        let saved = result.saved.unwrap();
        let selected = saved.character;
        let mut snapshot = saved.snapshot;
        let logical = source_selected_runtime(&snapshot, &selected).unwrap();
        let attempts = case["Attempts"].as_array().unwrap();
        let mut triggered = false;
        let mut writer = NativeServerWriter::new(BranchFaultWriter {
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
                same_row(&logical, row(&a["Selected"]), &label);
                if sql_fault && index == 5 {
                    sql.query_drop("CREATE TRIGGER branch_arad_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original Arad second-stage SQL fault'").unwrap();
                    triggered = true;
                }
            },
        });
        let published = (|| -> io::Result<()> {
            for packet in result.packets {
                writer.write_packet(
                    MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    &packet.body,
                    packet.compressed,
                )?;
            }
            branch_command::publish_adventure(
                store,
                &mut snapshot,
                &mut cache,
                &selected,
                now,
                |packet| {
                    writer.write_packet(
                        MessageKey {
                            class: packet.class,
                            opcode: packet.opcode,
                        },
                        &packet.body,
                        packet.compressed,
                    )
                },
                |_, _| Ok(()),
            )
        })();
        if sql_fault {
            sql_faults += 1;
            assert_eq!(published.unwrap_err().kind(), io::ErrorKind::Other);
            assert!(!writer.failed());
        } else if fail_at > 0 {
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
        compare(&output.prefix, &case["Frames"], &label);
        drop(output);
        if triggered {
            sql.query_drop("DROP TRIGGER branch_arad_fault").unwrap();
        }
        assert_eq!(triggered, sql_fault);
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
        same_row(
            &source_selected_runtime(&physical, &selected).unwrap(),
            row(&case["SelectedAfter"]),
            &label,
        );
        assert_eq!(snapshot.revision, physical.revision);
        assert_eq!(snapshot.globals, physical.globals);
        if fail_at == 0 && !sql_fault {
            let expected = AdventureSession::from_snapshot(&physical, character.id, now).unwrap();
            assert_eq!(cache.progress, expected.progress);
            assert_eq!(cache.challenges, expected.challenges);
        }
    }
    assert_eq!(failures, 16);
    assert_eq!(sql_faults, 1);
    println!("NATIVE_FIRST_BRANCH_FAULT_PASS cases=19 send-failures=16 arad-sql-failure=actual");
}
#[test]
#[ignore = "actual source first branch C1880 complete initial branch SQL/TCP; Actions only"]
fn actual_csharp_first_branch() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_FIRST_BRANCH_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let matrix = source["Matrix"].as_array().unwrap();
    assert_eq!(matrix.len(), 61);
    let mut paid = 0;
    for case in matrix {
        let role = row(&case["Before"]);
        let branch = case["Branch"].as_u64().unwrap() as u8;
        let label = format!("actual source branch {} / {branch}", role.job);
        let next = dof100_native_host::premium_reconcile::grant_first_branch(&role, branch)
            .unwrap()
            .unwrap();
        same_row(&next, row(&case["After"]), &label);
        assert_eq!(
            case["AfterRevision"].as_i64().unwrap(),
            case["BeforeRevision"].as_i64().unwrap() + 1
        );
        if case["Paid"].as_i64().unwrap() > 0 {
            paid += 1;
        }
    }
    assert!(paid > 0);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_FIRST_BRANCH_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_first_branch_rust_")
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
    assert_eq!(cases.len(), 3);
    let mut commands = 0;
    let mut real_changes = 0;
    for case in cases {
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
        let (mut stream, mut seq, selection) = join(
            addr,
            store.clone(),
            pending,
            &account,
            "aabbccddee95",
            now,
            Some(&case["Unselected"]),
        );
        let source_selection = case["SelectionFrames"]
            .as_array()
            .unwrap()
            .iter()
            .map(decode)
            .collect::<Vec<_>>();
        assert_eq!(last_body(&selection, 19), last_body(&source_selection, 19));
        for step in case["Steps"].as_array().unwrap() {
            check_step(
                &store,
                &mut sql,
                &mut stream,
                &mut seq,
                (&account, &character, &sibling),
                step,
            );
            commands += 1;
            if step["Name"] == "actual-first-branch" {
                real_changes += 1;
            }
        }
        let final_state = store.account_snapshot(&account.id).unwrap();
        same_row(
            final_state
                .characters
                .iter()
                .find(|r| r.id == character.id)
                .unwrap(),
            row(&case["Final"]),
            "before actual process restart",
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
        let (mut stream, mut seq, reselected) = join(
            addr,
            store.clone(),
            pending,
            &account,
            "aabbccddee96",
            now,
            None,
        );
        let expected = case["RejoinFrames"]
            .as_array()
            .unwrap()
            .iter()
            .map(decode)
            .collect::<Vec<_>>();
        for op in [19, 1361] {
            assert_eq!(last_body(&reselected, op), last_body(&expected, op));
        }
        if !case["Retry"].is_null() {
            check_step(
                &store,
                &mut sql,
                &mut stream,
                &mut seq,
                (&account, &character, &sibling),
                &case["Retry"],
            );
            commands += 1;
            real_changes += 1;
        }
        let after = store.account_snapshot(&account.id).unwrap();
        same_row(
            after
                .characters
                .iter()
                .find(|r| r.id == character.id)
                .unwrap(),
            row(&case["RejoinPhysical"]),
            "actual source relogin",
        );
        assert_eq!(after.revision, case["RejoinRevision"].as_i64().unwrap());
        assert_eq!(after.globals, case["RejoinGlobals"]);
        assert_eq!(documents(&mut sql), case["RejoinDocuments"]);
        drop(stream);
        game.stop();
    }
    assert_eq!(real_changes, 3);
    fault_matrix(&store, &mut sql, &account, &source);
    println!(
        "NATIVE_FIRST_BRANCH_PASS matrix=61 paid={paid} commands={commands} actual-adventure=true actual-relogin=true"
    );
}
