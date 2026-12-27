use super::*;
use crate::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    time::Duration,
};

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
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:slot,:row)",params!{"id"=>character.id,"owner"=>&character.account_id,"slot"=>character.slot,"name"=>&character.name,"row"=>serde_json::to_string(&character).unwrap()}).unwrap();
    let sibling = row(&case["Sibling"]);
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:slot,:row)",params!{"id"=>sibling.id,"owner"=>&sibling.account_id,"slot"=>sibling.slot,"name"=>&sibling.name,"row"=>serde_json::to_string(&sibling).unwrap()}).unwrap();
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
        assert_eq!(p, e, "{label} packet {index}");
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
    selector: u16,
) -> (TcpStream, u16, Vec<Vec<u8>>) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":account.id,"password":"faction-test-only","mac":mac})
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
    let roster = fence(&mut stream, &mut seq, false);
    assert!(roster.iter().any(|f| f[0] == 0 && opcode(f) == 2));

    request(&mut stream, &mut seq, 4, &selector.to_le_bytes());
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
    selection.extend(fence(&mut stream, &mut seq, false));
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

fn fence(stream: &mut TcpStream, seq: &mut u16, retired: bool) -> Vec<Vec<u8>> {
    // The next real serialized command gives a definite boundary even if
    // the preceding SQL stage takes longer than an arbitrary idle timeout.
    request(stream, seq, 637, &[255]);
    let mut frames = Vec::new();
    loop {
        let f = frame(stream).expect("real serialized C637 fence");
        if f[0] == 1 && opcode(&f) == 637 {
            assert_eq!(&f[16..], &[0, if retired { 20 } else { 1 }, 0]);
            break;
        }
        frames.push(f);
        assert!(frames.len() < 1000);
    }
    frames
}

fn physical(
    store: &NativeMysqlStore,
    sql: &mut Conn,
    account: &AccountRecord,
    roles: (&CharacterRecord, &CharacterRecord),
    step: &Value,
    after: bool,
) {
    let snapshot = store.account_snapshot(&account.id).unwrap();
    let (role, sibling) = roles;
    let prefix = if after { "After" } else { "Before" };
    for (id, kind) in [(role.id, "Role"), (sibling.id, "Sibling")] {
        same_row(
            snapshot.characters.iter().find(|r| r.id == id).unwrap(),
            row(&step[format!("{prefix}{kind}")]),
            kind,
        );
    }
    assert_eq!(
        snapshot.revision,
        step[format!("{prefix}Revision")].as_i64().unwrap()
    );
    assert_eq!(snapshot.globals, step[format!("{prefix}Globals")]);
    assert_eq!(documents(sql), step[format!("{prefix}Documents")]);
}

fn observed_step(
    store: &NativeMysqlStore,
    sql: &mut Conn,
    account: &AccountRecord,
    roles: (&CharacterRecord, &CharacterRecord),
    stream: &mut TcpStream,
    seq: &mut u16,
    step: &Value,
    retired: bool,
) {
    let label = step["Name"].as_str().unwrap();
    let op = step["Opcode"].as_u64().unwrap() as u16;
    eprintln!("C{op} {label}");
    physical(store, sql, account, roles, step, false);
    if step["SqlFault"] == true {
        sql.query_drop("CREATE TRIGGER faction_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original faction SQL failure'").unwrap();
    }
    request(stream, seq, op, &decode(&step["Body"]));
    let frames = fence(stream, seq, retired);
    if step["SqlFault"] == true {
        sql.query_drop("DROP TRIGGER faction_fault").unwrap();
    }
    compare(&frames, &step["Frames"], label);
    physical(store, sql, account, roles, step, true);
    if label == "npc331-area" {
        assert_eq!(step["Town"], 22);
        assert_eq!(step["Area"], 3);
        let area = frames
            .iter()
            .find(|f| f[0] == 0 && opcode(f) == 23)
            .expect("actual source NPC331 area");
        assert_eq!(u32::from_le_bytes(area[18..22].try_into().unwrap()), 22);
    }
}
#[test]
#[ignore = "actual source NPC331 C33 questionnaire SQL/TCP; Actions only"]
fn actual_csharp_faction_question_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_FACTION_QUESTION_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_FACTION_QUESTION_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_faction_question_rust_")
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
    assert_eq!(cases.len(), 5);
    // Source artifact's real C1715-only skill order commit is the
    // narrow cache refresh authority. The exact same historical read or
    // same-value newer hidden token may not create one.
    let heartbeat = cases.iter().find(|c| c["Positive"] == true).unwrap()["Steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["Name"] == "heartbeat")
        .unwrap();
    let prior = crate::store::NativeAccountSnapshot {
        account: account.clone(),
        revision: heartbeat["BeforeRevision"].as_i64().unwrap(),
        globals: heartbeat["BeforeGlobals"].clone(),
        characters: vec![
            row(&heartbeat["BeforeRole"]),
            row(&heartbeat["BeforeSibling"]),
        ],
    };
    let mut after = crate::store::NativeAccountSnapshot {
        account: account.clone(),
        revision: heartbeat["AfterRevision"].as_i64().unwrap(),
        globals: heartbeat["AfterGlobals"].clone(),
        characters: vec![
            row(&heartbeat["AfterRole"]),
            row(&heartbeat["AfterSibling"]),
        ],
    };
    let view =
        crate::town_movement::resume::SelectedResumeView::capture(&prior, &prior.characters[0])
            .unwrap()
            .unwrap();
    let refreshed = crate::town_movement::resume::after_completion_reorder(
        &prior,
        &prior.characters[0],
        &view,
        &after,
        &after.characters[0],
    )
    .unwrap()
    .expect("actual source reorder authority");
    assert!(
        refreshed
            .authorized(&after, &after.characters[0])
            .unwrap()
            .is_some()
    );
    assert!(
        crate::town_movement::resume::after_completion_reorder(
            &prior,
            &prior.characters[0],
            &view,
            &prior,
            &prior.characters[0]
        )
        .unwrap()
        .is_none()
    );
    let token = after.globals["AccountFixedMaterials"][&account.id]["Revision"]
        .as_i64()
        .unwrap();
    after.globals["AccountFixedMaterials"][&account.id]["Revision"] = json!(token + 2);
    assert!(
        crate::town_movement::resume::after_completion_reorder(
            &prior,
            &prior.characters[0],
            &view,
            &after,
            &after.characters[0]
        )
        .unwrap()
        .is_none()
    );
    let mut commands = 0;
    for case in cases {
        let role = seed(&mut sql, &account, case);
        let sibling = row(&case["Sibling"]);
        let now = case["Now"].as_u64().unwrap() * 1000;
        let selector = u16::from_le_bytes(decode(&case["SelectionBody"]).try_into().unwrap());
        let pending = Arc::new(PendingLogins::default());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock(
            listener,
            store.clone(),
            pending.clone(),
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            Arc::new(Clock(now)),
        )
        .unwrap();
        let (mut main, mut ms, selected) = join(
            addr,
            store.clone(),
            pending.clone(),
            &account,
            "aabbccddee61",
            now,
            selector,
        );
        let source_selection = case["SelectionFrames"]
            .as_array()
            .unwrap()
            .iter()
            .map(decode)
            .collect::<Vec<_>>();
        assert_eq!(last_body(&selected, 19), last_body(&source_selection, 19));
        let question = case["Question"].as_u64().unwrap();
        for step in case["Steps"].as_array().unwrap() {
            observed_step(
                &store,
                &mut sql,
                &account,
                (&role, &sibling),
                &mut main,
                &mut ms,
                step,
                false,
            );
            commands += 1;
            if step["Name"] == "choose" {
                let saved = row(&step["AfterRole"]).state().unwrap();
                assert_eq!(
                    saved["faction_question_answers"][question.to_string()],
                    case["Answer"]
                );
                assert_eq!(saved["wisdom_map_ready"][question.to_string()], true);
                assert!(
                    !saved["completed_quests"]
                        .as_array()
                        .unwrap()
                        .contains(&json!(question))
                );
                assert_eq!(
                    step["AfterRevision"].as_i64().unwrap(),
                    step["BeforeRevision"].as_i64().unwrap() + 1
                );
            }
        }
        let final_state = store.account_snapshot(&account.id).unwrap();
        same_row(
            final_state
                .characters
                .iter()
                .find(|r| r.id == role.id)
                .unwrap(),
            row(&case["Final"]),
            "original answer",
        );
        assert_eq!(
            final_state.revision,
            case["FinalRevision"].as_i64().unwrap()
        );
        assert_eq!(final_state.globals, case["FinalWorld"]);
        assert_eq!(documents(&mut sql), case["FinalDocuments"]);
        {
            let _gate = game.test_services.command_gate.lock().unwrap();
            assert!(
                game.test_services
                    .online
                    .lock()
                    .unwrap()
                    .remove(&role.id)
                    .is_some()
            );
        }
        let (mut live, mut ls, reselected) = join(
            addr,
            store.clone(),
            pending.clone(),
            &account,
            "aabbccddee62",
            now,
            selector,
        );
        let source_selection = case["RejoinFrames"]
            .as_array()
            .unwrap()
            .iter()
            .map(decode)
            .collect::<Vec<_>>();
        assert_eq!(last_body(&reselected, 19), last_body(&source_selection, 19));
        assert!(fence(&mut main, &mut ms, true).is_empty());
        for step in case["RejoinSteps"].as_array().unwrap() {
            let retired = step["Name"] == "retired";
            let (stream, seq) = if retired {
                (&mut main, &mut ms)
            } else {
                (&mut live, &mut ls)
            };
            observed_step(
                &store,
                &mut sql,
                &account,
                (&role, &sibling),
                stream,
                seq,
                step,
                retired,
            );
            commands += 1;
        }
        drop(main);
        drop(live);
        game.stop();
    }
    let completed = source["CompletedCases"].as_array().unwrap();
    assert_eq!(completed.len(), 5);
    for case in completed {
        let role = seed(&mut sql, &account, case);
        let sibling = row(&case["Sibling"]);
        let source_finish = case["SourceC34Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(decode)
            .collect::<Vec<_>>();
        assert!(
            source_finish
                .iter()
                .any(|p| p[0] == 1 && opcode(p) == 34 && p[16] == 1)
        );
        let question = case["Question"].as_u64().unwrap();
        let chosen = case["Chosen"].as_u64().unwrap() as u32;
        assert!(
            role.state().unwrap()["completed_quests"]
                .as_array()
                .unwrap()
                .contains(&json!(question))
        );
        let now = case["Now"].as_u64().unwrap() * 1000;
        let selector = u16::from_le_bytes(decode(&case["SelectionBody"]).try_into().unwrap());
        let pending = Arc::new(PendingLogins::default());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock(
            listener,
            store.clone(),
            pending.clone(),
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            Arc::new(Clock(now)),
        )
        .unwrap();
        let (mut stream, mut seq, selected) = join(
            addr,
            store.clone(),
            pending,
            &account,
            "aabbccddee63",
            now,
            selector,
        );
        let expected = case["SelectionFrames"]
            .as_array()
            .unwrap()
            .iter()
            .map(decode)
            .collect::<Vec<_>>();
        assert_eq!(last_body(&selected, 21), last_body(&expected, 21));
        let current = store.account_snapshot(&account.id).unwrap();
        let selected_role = current.characters.iter().find(|r| r.id == role.id).unwrap();
        let events = std::collections::BTreeSet::new();
        let available = crate::quests::NativeQuestCatalog::pinned()
            .unwrap()
            .available(
                selected_role,
                &crate::quests::QuestEnvironment {
                    visible_events: &events,
                    sanctuary_week: -1,
                },
            )
            .unwrap();
        assert!(available.contains(&chosen));
        assert!(
            (3870..=3874)
                .filter(|id| *id != chosen)
                .all(|id| !available.contains(&id))
        );
        for step in case["Steps"].as_array().unwrap() {
            observed_step(
                &store,
                &mut sql,
                &account,
                (&role, &sibling),
                &mut stream,
                &mut seq,
                step,
                false,
            );
            commands += 1;
        }
        drop(stream);
        game.stop();
    }
    fault_matrix(&store, &mut sql, &account, &source);
    wrong_phase(&store, &mut sql, &account, &source);
    stale(&store, &mut sql, &account, &source);
    println!(
        "NATIVE_FACTION_QUESTION_PASS cases=5 completed-source-C34=5 commands={commands} real-NPC331=true"
    );
}

struct FactionFaultWriter<F> {
    count: usize,
    fail_at: usize,
    inspect: F,
    prefix: Vec<Vec<u8>>,
}
impl<F: FnMut(usize, &[u8])> Write for FactionFaultWriter<F> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.count += 1;
        (self.inspect)(self.count, bytes);
        if self.count == self.fail_at {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "actual C33 writer failure",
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
    use crate::{
        faction_question::{self, Scope},
        selection_session::RequestedRoster,
        selection_switch::source_selected_runtime,
    };
    use dof100_wire::{MessageKey, NativeServerWriter};
    let cases = source["Faults"].as_array().unwrap();
    assert_eq!(cases.len(), 30);
    let mut fails = 0;
    for case in cases {
        let label = format!(
            "actual C33 fault {} positive={} fail={}",
            case["Kind"], case["Positive"], case["FailAt"]
        );
        let role = seed(sql, account, case);
        let sibling = row(&case["Sibling"]);
        let before = store.account_snapshot(&account.id).unwrap();
        let authority = RequestedRoster::from_physical(&before, &role).unwrap();
        same_row(&authority.row, row(&case["SelectedBefore"]), &label);
        assert_eq!(authority.fixed_revision, case["Token"].as_i64());
        assert_eq!(
            case["Admission"].as_array().unwrap().last().unwrap()["Town"],
            22
        );
        assert_eq!(
            case["Admission"].as_array().unwrap().last().unwrap()["Area"],
            3
        );
        if case["Kind"] == "completed" {
            assert!(
                case["SourceC34Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .any(|p| p[0] == 1 && opcode(&p) == 34 && p[16] == 1)
            );
        }
        if case["SqlFault"] == true {
            sql.query_drop("CREATE TRIGGER faction_send_sql BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='original faction before send SQL fault'").unwrap();
        }
        let result = faction_question::execute(
            store,
            Scope {
                selected: Some(&role),
                authority: Some(&authority),
                account: Some(&account.id),
                current: true,
                phase: "Town",
                town: 22,
                area: 3,
                now: case["Now"].as_i64().unwrap(),
                body: &decode(&case["Body"]),
            },
        )
        .unwrap();
        assert_eq!(result.saved.is_some(), case["Save"] == true);
        let (selected, snapshot) = if let Some(saved) = result.saved {
            (saved.character, saved.snapshot)
        } else {
            (role.clone(), before.clone())
        };
        let logical = source_selected_runtime(&snapshot, &selected).unwrap();
        let attempts = case["Attempts"].as_array().unwrap();
        let fail_at = case["FailAt"].as_u64().unwrap() as usize;
        let mut writer = NativeServerWriter::new(FactionFaultWriter {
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
                        .find(|r| r.id == role.id)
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
            },
        });
        let published = faction_question::publish(result.packets, |p| {
            writer.write_packet(
                MessageKey {
                    class: p.class,
                    opcode: p.opcode,
                },
                &p.body,
                p.compressed,
            )
        });
        if fail_at > 0 {
            fails += 1;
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
        if case["SqlFault"] == true {
            sql.query_drop("DROP TRIGGER faction_send_sql").unwrap();
        }
        let final_state = store.account_snapshot(&account.id).unwrap();
        same_row(
            final_state
                .characters
                .iter()
                .find(|r| r.id == role.id)
                .unwrap(),
            row(&case["Final"]),
            &label,
        );
        same_row(
            final_state
                .characters
                .iter()
                .find(|r| r.id == sibling.id)
                .unwrap(),
            row(&case["FinalSibling"]),
            &label,
        );
        assert_eq!(
            final_state.revision,
            case["FinalRevision"].as_i64().unwrap()
        );
        assert_eq!(final_state.globals, case["FinalGlobals"]);
        assert_eq!(documents(sql), case["FinalDocuments"]);
        same_row(
            &source_selected_runtime(&final_state, &selected).unwrap(),
            row(&case["SelectedAfter"]),
            &label,
        );
    }
    assert_eq!(fails, 18);
    println!("NATIVE_FACTION_QUESTION_FAULT_PASS cases=30 send-failures=18");
}
fn enter_case(
    store: &Arc<NativeMysqlStore>,
    sql: &mut Conn,
    account: &AccountRecord,
    case: &Value,
) -> (
    NativeGameServer,
    Arc<PendingLogins>,
    std::net::SocketAddr,
    CharacterRecord,
    CharacterRecord,
    TcpStream,
    u16,
    u64,
) {
    let seed_case = &case["Seed"];
    let role = seed(sql, account, seed_case);
    let sibling = row(&seed_case["Sibling"]);
    let now = seed_case["Now"].as_u64().unwrap() * 1000;
    let selector = u16::from_le_bytes(decode(&seed_case["SelectionBody"]).try_into().unwrap());
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(Clock(now)),
    )
    .unwrap();
    let (mut stream, mut seq, selected) = join(
        addr,
        store.clone(),
        pending.clone(),
        account,
        "aabbccddee64",
        now,
        selector,
    );
    let expected = seed_case["SelectionFrames"]
        .as_array()
        .unwrap()
        .iter()
        .map(decode)
        .collect::<Vec<_>>();
    assert_eq!(last_body(&selected, 19), last_body(&expected, 19));
    for step in case["Admission"].as_array().unwrap() {
        observed_step(
            store,
            sql,
            account,
            (&role, &sibling),
            &mut stream,
            &mut seq,
            step,
            false,
        );
    }
    (game, pending, addr, role, sibling, stream, seq, now)
}
fn wrong_phase(
    store: &Arc<NativeMysqlStore>,
    sql: &mut Conn,
    account: &AccountRecord,
    source: &Value,
) {
    let cases = source["WrongPhase"].as_array().unwrap();
    assert_eq!(cases.len(), 2);
    for case in cases {
        let (game, _, _, role, sibling, mut stream, mut seq, _) =
            enter_case(store, sql, account, case);
        for step in case["Movement"].as_array().unwrap() {
            observed_step(
                store,
                sql,
                account,
                (&role, &sibling),
                &mut stream,
                &mut seq,
                step,
                false,
            );
        }
        request(&mut stream, &mut seq, 16, &[3, 0, 0, 0, 0]);
        let entered = fence(&mut stream, &mut seq, false);
        compare(
            &[entered
                .iter()
                .find(|p| p[0] == 1 && opcode(p) == 16)
                .unwrap()
                .clone()],
            &json!([case["EnterAck"]]),
            "actual ordinary C16",
        );
        assert_eq!(
            entered
                .iter()
                .find(|p| p[0] == 1 && opcode(p) == 16)
                .unwrap()[16],
            1
        );
        for key in ["BeforeLoad", "AfterLoad"] {
            if key == "AfterLoad" {
                request(&mut stream, &mut seq, 37, &[]);
                let loaded = fence(&mut stream, &mut seq, false);
                compare(
                    &[loaded
                        .iter()
                        .find(|p| p[0] == 1 && opcode(p) == 37)
                        .unwrap()
                        .clone()],
                    &json!([case["LoadAck"]]),
                    "actual ordinary C37",
                );
                assert_eq!(
                    loaded
                        .iter()
                        .find(|p| p[0] == 1 && opcode(p) == 37)
                        .unwrap()[16],
                    1
                );
            }
            let step = &case[key];
            assert_eq!(
                step["Phase"],
                if key == "BeforeLoad" {
                    "DungeonSelect"
                } else {
                    "Dungeon"
                }
            );
            let before = store.account_snapshot(&account.id).unwrap();
            let docs = documents(sql);
            request(&mut stream, &mut seq, 33, &decode(&step["Body"]));
            let out = fence(&mut stream, &mut seq, false);
            compare(&out, &step["Frames"], key);
            assert_eq!(out.len(), 1);
            assert_eq!(&out[0][16..], &[0, 7, 0]);
            let after = store.account_snapshot(&account.id).unwrap();
            assert_eq!(before.characters, after.characters);
            assert_eq!(before.globals, after.globals);
            assert_eq!(before.revision, after.revision);
            assert_eq!(docs, documents(sql));
            for field in ["Role", "Sibling", "Globals", "Revision", "Documents"] {
                assert_eq!(
                    step[format!("Before{field}")],
                    step[format!("After{field}")]
                );
            }
        }
        drop(stream);
        game.stop();
    }
    println!("NATIVE_FACTION_QUESTION_WRONG_PHASE_PASS cases=2 phases=2");
}
fn inject_aba(store: &NativeMysqlStore, sql: &mut Conn, account: &AccountRecord, step: &Value) {
    let before = store.account_snapshot(&account.id).unwrap();
    let old = &before.globals["AccountFixedMaterials"][&account.id];
    let new = &step["BeforeGlobals"]["AccountFixedMaterials"][&account.id];
    assert_eq!(old["Counts"], new["Counts"]);
    assert_eq!(
        new["Revision"].as_i64().unwrap(),
        old["Revision"].as_i64().unwrap() + 2
    );
    let sibling = row(&step["BeforeSibling"]);
    sql.exec_drop(
        "UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id",
        params! {"row"=>serde_json::to_string(&sibling).unwrap(),"id"=>sibling.id},
    )
    .unwrap();
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>step["BeforeRevision"].as_i64().unwrap(),"globals"=>step["BeforeGlobals"].to_string()}).unwrap();
}
fn stale(store: &Arc<NativeMysqlStore>, sql: &mut Conn, account: &AccountRecord, source: &Value) {
    let case = &source["Stale"];
    let (game, pending, addr, role, sibling, mut main, mut ms, now) =
        enter_case(store, sql, account, case);
    let step = &case["Write"];
    inject_aba(store, sql, account, step);
    assert_eq!(&decode(&step["Frames"][0])[16..], &[0, 7, 0]);
    assert_eq!(step["BeforeRevision"], step["AfterRevision"]);
    observed_step(
        store,
        sql,
        account,
        (&role, &sibling),
        &mut main,
        &mut ms,
        step,
        false,
    );
    {
        let _gate = game.test_services.command_gate.lock().unwrap();
        assert!(
            game.test_services
                .online
                .lock()
                .unwrap()
                .remove(&role.id)
                .is_some()
        );
    }
    let (mut live, mut ls, reselected) = join(
        addr,
        store.clone(),
        pending,
        account,
        "aabbccddee65",
        now,
        0,
    );
    let source_selection = case["RejoinFrames"]
        .as_array()
        .unwrap()
        .iter()
        .map(decode)
        .collect::<Vec<_>>();
    assert_eq!(last_body(&reselected, 19), last_body(&source_selection, 19));
    for step in case["Moves"].as_array().unwrap() {
        observed_step(
            store,
            sql,
            account,
            (&role, &sibling),
            &mut live,
            &mut ls,
            step,
            false,
        );
    }
    let step = &case["Retry"];
    assert_eq!(decode(&step["Frames"][0])[16], 1);
    assert_eq!(
        step["AfterRevision"].as_i64().unwrap(),
        step["BeforeRevision"].as_i64().unwrap() + 1
    );
    observed_step(
        store,
        sql,
        account,
        (&role, &sibling),
        &mut live,
        &mut ls,
        step,
        false,
    );
    let step = &case["Same"];
    inject_aba(store, sql, account, step);
    assert_eq!(decode(&step["Frames"][0])[16], 1);
    assert_eq!(step["BeforeRevision"], step["AfterRevision"]);
    observed_step(
        store,
        sql,
        account,
        (&role, &sibling),
        &mut live,
        &mut ls,
        step,
        false,
    );
    drop(main);
    drop(live);
    game.stop();
    println!("NATIVE_FACTION_QUESTION_STALE_PASS same-value-ABA=actual");
}
