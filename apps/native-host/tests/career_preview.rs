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
fn terranium_physical(sql: &mut Conn) -> Vec<Vec<String>> {
    [
        "SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value",
        "SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",
        "SELECT CONCAT(revision,':',globals_json) FROM cn100_world ORDER BY singleton",
        "SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key",
    ]
    .into_iter()
    .map(|query| sql.query(query).unwrap())
    .collect()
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
    eprintln!("native preview fixture select {mac}");
    request(&mut stream, &mut seq, 4, &[0, 0]);
    assert!(
        drain_to_idle(&mut stream)
            .iter()
            .any(|f| f[0] == 1 && opcode(f) == 4 && f[16] == 1)
    );
    (stream, seq, roster)
}

/// Except original town-resume bookkeeping, all physical role fields are
/// invariant across practice. No quest, skill, inventory, fatigue, reward,
/// equipment or other role-state field is normalized away.
fn invariant(before: &CharacterRecord, after: &CharacterRecord, location: bool) {
    let mut b = before.state().unwrap();
    let mut a = after.state().unwrap();
    if location {
        b.as_object_mut().unwrap().remove("last_public_town");
        a.as_object_mut().unwrap().remove("last_public_town");
    }
    assert_eq!(b, a);
    let mut copy = after.clone();
    copy.state_json = before.state_json.clone();
    assert_eq!(&copy, before);
}
#[test]
#[ignore = "pinned source career preview and real native TCP/MySQL parity; Actions only"]
fn actual_csharp_career_preview() {
    run_preview(false);
}
#[test]
#[ignore = "actual pinned source active Journey preview and fresh client session on same server; Actions only"]
fn actual_csharp_career_preview_master_live() {
    run_preview(true);
}
fn run_preview(active_live: bool) {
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
    let mut gates = 0;
    for gate in source["Gates"].as_array().unwrap() {
        use dof100_native_host::{
            career_preview::{self, Action},
            room_loading::RoomRuntime,
        };
        let runtime = RoomRuntime {
            phase: gate["Phase"].as_str().unwrap().to_owned(),
            dungeon_id: gate["Dungeon"].as_u64().unwrap() as u32,
            map_id: gate["Map"].as_u64().unwrap() as u32,
            ..RoomRuntime::default()
        };
        let op = gate["Opcode"].as_u64().unwrap() as u16;
        assert_eq!(
            career_preview::route(
                &runtime,
                gate["Current"].as_bool().unwrap(),
                gate["Party"].as_u64().unwrap() as u32,
                gate["Special"].as_bool().unwrap(),
                op,
                &decode(&gate["Body"])
            ),
            Action::Reject,
            "source gate {}",
            gate["Name"]
        );
        assert_eq!(gate["Handled"], true);
        assert_eq!(gate["Frames"].as_array().unwrap().len(), 1);
        let frame = decode(&gate["Frames"][0]);
        assert_eq!((frame[0], opcode(&frame)), (1, op));
        assert_eq!(&frame[16..], &[0, 20, 0]);
        gates += 1;
    }
    assert_eq!(gates, 10);
    let mut commands = 0;
    let mut open_commands = 0;
    let mut terranium_checks = [0; 2];
    assert_eq!(source["TerraniumChecks"], 36);
    for case in source["Cases"].as_array().unwrap() {
        let character = seed(&mut sql, &account, case);
        let now = case["Now"].as_u64().unwrap() * 1000;
        let schedule = if case["Settings"].is_null() {
            None
        } else {
            let schedule = JourneySchedule::from_json(&case["Settings"].to_string()).unwrap();
            assert!(schedule.enabled, "actual source master open setting");
            Some(schedule)
        };
        let pending = Arc::new(PendingLogins::default());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let game = start_game(
            listener,
            store.clone(),
            pending.clone(),
            now,
            schedule.as_ref(),
        );
        let (mut stream, mut seq, roster) = join(
            addr,
            store.clone(),
            pending.clone(),
            &account,
            "aabbccddee77",
            now,
        );
        eprintln!(
            "native preview fixture selected variant {}",
            case["Variant"]
        );
        if schedule.is_some() {
            check_active_visibility(&roster, &case["SelectionFrames"]);
        }
        for step in case["Steps"].as_array().unwrap() {
            let op = step["Opcode"].as_u64().unwrap() as u16;
            let body = decode(&step["Body"]);
            let before = store.account_snapshot(&account.id).unwrap();
            let before_docs = documents(&mut sql);
            let label = format!("variant {} command {} C{op}", case["Variant"], commands);
            eprintln!("{label}");
            let terranium_before =
                matches!(op, 21 | 22 | 707 | 885).then(|| terranium_physical(&mut sql));
            request(&mut stream, &mut seq, op, &body);
            let frames = drain_to_idle(&mut stream);
            compare(&frames, &step["Frames"], &label);
            if let Some(physical) = terranium_before {
                let phase = match step["BeforeRuntime"]["Phase"].as_str().unwrap() {
                    "DungeonSelect" => 0,
                    "Dungeon" => 1,
                    other => panic!("Unexpected preview phase {other}"),
                };
                assert_eq!(frames.len(), 1, "{label}");
                assert_eq!(frames[0][0], 1, "{label}");
                assert_eq!(opcode(&frames[0]), op, "{label}");
                assert_eq!(&frames[0][16..], &[0, 20, 0], "{label}");
                assert_eq!(
                    terranium_physical(&mut sql),
                    physical,
                    "{label}: raw account, bag, world and documents unchanged"
                );
                terranium_checks[phase] += 1;
            }
            let after = store.account_snapshot(&account.id).unwrap();
            assert_eq!(
                before_docs,
                documents(&mut sql),
                "native preview did not write any SQL document {label}"
            );
            assert_eq!(
                step["DocumentsBefore"], step["DocumentsAfter"],
                "source preview did not write any SQL document {label}"
            );
            assert_eq!(
                step["ShownBefore"], step["ShownAfter"],
                "source Shown unchanged {label}"
            );
            if schedule.is_some() {
                open_commands += 1;
            }
            let location = op == 42
                || op == 16
                    && step["Runtime"]["Phase"] == "DungeonSelect"
                    && step["BeforeRuntime"]["Phase"] == "Town";
            invariant(
                &row(&step["PhysicalBefore"]),
                &row(&step["PhysicalAfter"]),
                location,
            );
            invariant(
                before
                    .characters
                    .iter()
                    .find(|r| r.id == character.id)
                    .unwrap(),
                after
                    .characters
                    .iter()
                    .find(|r| r.id == character.id)
                    .unwrap(),
                location,
            );
            assert_eq!(before.globals, after.globals, "Rust world {label}");
            assert_eq!(
                step["GlobalsBefore"], step["GlobalsAfter"],
                "source world {label}"
            );
            assert_eq!(
                before.characters.iter().find(|r| r.id != character.id),
                after.characters.iter().find(|r| r.id != character.id),
                "sibling {label}"
            );
            if !location {
                assert_eq!(before.revision, after.revision, "Rust no write {label}");
                assert_eq!(
                    step["RevisionBefore"], step["RevisionAfter"],
                    "source no write {label}"
                );
            }
            commands += 1;
        }
        let saved = store.account_snapshot(&account.id).unwrap();
        let saved_docs = documents(&mut sql);
        drop(stream);
        // Keep the original persisted-process-restart test. A distinct test
        // path verifies the original client's normal same-live-world relogin.
        let (stream, roster, game) = if schedule.is_some() && active_live {
            std::thread::sleep(Duration::from_millis(600));
            let (stream, _, roster) = join(
                addr,
                store.clone(),
                pending.clone(),
                &account,
                "aabbccddee78",
                now,
            );
            (stream, roster, game)
        } else {
            game.stop();
            let pending = Arc::new(PendingLogins::default());
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let game = start_game(
                listener,
                store.clone(),
                pending.clone(),
                now,
                schedule.as_ref(),
            );
            let (stream, _, roster) =
                join(addr, store.clone(), pending, &account, "aabbccddee78", now);
            (stream, roster, game)
        };
        let after = store.account_snapshot(&account.id).unwrap();
        if schedule.is_some() {
            let (frames, physical, docs) = if active_live {
                (
                    &case["RejoinFrames"],
                    &case["RejoinPhysical"],
                    &case["RejoinDocuments"],
                )
            } else {
                (
                    &case["RestartFrames"],
                    &case["RestartPhysical"],
                    &case["RestartDocuments"],
                )
            };
            check_active_visibility(&roster, frames);
            invariant(&row(&case["Final"]), &row(physical), true);
            assert_eq!(
                case["FinalDocuments"], *docs,
                "source actual re-login document invariance"
            );
            assert_eq!(
                saved_docs,
                documents(&mut sql),
                "native actual re-login document invariance"
            );
        }
        invariant(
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
        drop(stream);
        game.stop();
    }
    assert!(commands >= 80);
    assert!(
        open_commands >= 40,
        "actual source/native master-open preview route"
    );
    assert_eq!(terranium_checks, [18, 18]);
    println!(
        "NATIVE_CAREER_PREVIEW_PASS commands={commands} master-open={open_commands} all-docs=unchanged C4/15/16/37/191/42=actual TCP SQL=actual relogin=actual active-live={active_live} terranium=36"
    );
}
