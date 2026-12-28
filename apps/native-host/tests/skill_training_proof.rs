#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::{
    native_awakening_source_metadata::raw_awakening_profile,
    native_skill_source_metadata::original_skill_source_metadata,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    selection_session::RequestedRoster,
    selection_switch::source_selected_runtime,
    skill_training::{self, TrainingPublication, TrainingScope},
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
    },
};
use dof100_wire::{MessageKey, NativeServerWriter};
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
fn same(actual: CharacterRecord, mut expected: CharacterRecord) {
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    expected.state_json = actual.state_json.clone();
    assert_eq!(actual, expected);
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
fn scope(account: &AccountRecord, case: &Value, prefix: &str) -> NativeAccountSnapshot {
    NativeAccountSnapshot {
        account: account.clone(),
        revision: case[format!("{prefix}Revision")].as_i64().unwrap(),
        globals: case[format!("{prefix}Globals")].clone(),
        characters: serde_json::from_value(case[format!("{prefix}Rows")].clone()).unwrap(),
    }
}
fn seed(sql: &mut Conn, snapshot: &NativeAccountSnapshot) {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let account = &snapshot.account;
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:row)",
        params! {"owner"=>&account.id,"row"=>serde_json::to_string(account).unwrap()},
    )
    .unwrap();
    for (i, c) in snapshot.characters.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>c.id,"owner"=>&c.account_id,"slot"=>c.slot,"name"=>&c.name,"ordinal"=>i as i32,"row"=>serde_json::to_string(c).unwrap()}).unwrap();
    }
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>snapshot.revision,"globals"=>snapshot.globals.to_string()},
    )
    .unwrap();
}
fn equal_snapshot(got: &NativeAccountSnapshot, want: &NativeAccountSnapshot) {
    assert_eq!(got.revision, want.revision);
    assert_eq!(got.globals, want.globals);
    assert_eq!(
        serde_json::to_value(&got.account).unwrap(),
        serde_json::to_value(&want.account).unwrap()
    );
    assert_eq!(got.characters.len(), 16);
    for (got, want) in got
        .characters
        .iter()
        .cloned()
        .zip(want.characters.iter().cloned())
    {
        same(got, want);
    }
}
struct TrainingWriter<F> {
    count: usize,
    fail_at: usize,
    inspect: F,
    prefix: Vec<Vec<u8>>,
}
impl<F: FnMut(usize, &[u8])> Write for TrainingWriter<F> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.count += 1;
        (self.inspect)(self.count, bytes);
        if self.count == self.fail_at {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "reset send fixture",
            ));
        }
        self.prefix.push(bytes.to_vec());
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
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
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frames.push(frame(stream).unwrap());
    stream
        .set_read_timeout(Some(Duration::from_millis(1000)))
        .unwrap();
    loop {
        match frame(stream) {
            Ok(frame) => frames.push(frame),
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                break;
            }
            Err(err) => panic!("unexpected TCP closure: {err}"),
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

fn check_directory(source: &Value) {
    let directory = source["Directory"].as_object().unwrap();
    assert_eq!(directory.len(), 16);
    let tp: Value =
        serde_json::from_slice(include_bytes!("../resources/native-entry/tp-costs.json")).unwrap();
    let mut count = 0;
    for job in 0..16u8 {
        let job_key = job.to_string();
        let rows = directory[&job_key].as_object().unwrap();
        let actual: Vec<u16> = (0..=u16::MAX)
            .filter(|&id| original_skill_source_metadata(job, id).is_ok())
            .collect();
        let mut expected: Vec<u16> = rows.keys().map(|s| s.parse().unwrap()).collect();
        expected.sort_unstable();
        assert_eq!(actual, expected, "source directory career {job}");
        for id in actual {
            let row = &rows[&id.to_string()];
            let raw = original_skill_source_metadata(job, id).unwrap();
            for (name, actual) in [
                ("Growth", raw.growth),
                ("Max", raw.maximum),
                ("Cost", raw.cost),
                ("Required", raw.required),
                ("Interval", raw.interval),
                ("Prereq", raw.prerequisites),
            ] {
                assert_eq!(row[name], json!(actual), "skill {job}/{id}/{name}");
            }
            assert_eq!(row["Active"], raw.active, "skill {job}/{id}/Active");
            let source_tp = &row["Tp"];
            let actual_tp = &tp["Rows"][&job_key][id.to_string()];
            if source_tp.as_array().unwrap().is_empty() {
                assert!(actual_tp.is_null());
            } else {
                assert_eq!(actual_tp, source_tp);
            }
            count += 1;
        }
    }
    assert_eq!(count, 3755);
    let profiles = source["Profiles"].as_array().unwrap();
    assert_eq!(profiles.len(), 195);
    for value in profiles {
        let job = value["Job"].as_u64().unwrap() as u8;
        let branch = value["Branch"].as_u64().unwrap() as u8;
        let stage = value["Stage"].as_u64().unwrap() as u8;
        let raw = raw_awakening_profile(job, branch, stage).unwrap();
        assert_eq!(value["Skills"], json!(raw.skills));
        assert_eq!(value["Selectable"], json!(raw.selectable));
        assert_eq!(value["Quests"], json!(raw.quests));
        assert_eq!(value["MinLevel"], json!(raw.raw_min_level));
        assert_eq!(value["Routes"], json!(raw.routes));
    }
}
fn join(
    store: Arc<NativeMysqlStore>,
    account: &AccountRecord,
    mac: &str,
    now: u64,
) -> (NativeGameServer, TcpStream, u16, Vec<Vec<u8>>) {
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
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
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(Clock(now)),
    )
    .unwrap();
    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let _welcome = frame(&mut stream).unwrap();
    let mut seq = 0;
    request(
        &mut stream,
        &mut seq,
        585,
        &[&[0u8; 8][..], mac.as_bytes()].concat(),
    );
    request(&mut stream, &mut seq, 8, &[]);
    assert!(
        drain_to_idle(&mut stream)
            .iter()
            .any(|f| f[0] == 0 && opcode(f) == 2)
    );
    request(&mut stream, &mut seq, 4, &[0, 0]);
    let entry = drain_to_idle(&mut stream);
    assert!(
        entry
            .iter()
            .any(|f| f[0] == 1 && opcode(f) == 4 && f[16] == 1)
    );
    (game, stream, seq, entry)
}
fn case_named<'a>(cases: &'a [Value], name: &str) -> &'a Value {
    cases
        .iter()
        .find(|c| c["Name"] == name && c["FailAt"] == 0)
        .unwrap()
}
fn tcp_case(stream: &mut TcpStream, sequence: &mut u16, case: &Value) -> Vec<Vec<u8>> {
    request(stream, sequence, 29, &decode(&case["Body"]));
    let frames = drain_to_idle(stream);
    let expected = case["Frames"].as_array().unwrap();
    assert_eq!(frames.len(), expected.len());
    for (f, e) in frames.iter().zip(expected) {
        let e = decode(e);
        assert_eq!(&f[..3], &e[..3]);
        assert_eq!(&f[16..], &e[16..]);
    }
    frames
}
#[test]
#[ignore = "actual source C29 full skill and awakening directory, MySQL, every send boundary and native TCP; Actions only"]
fn actual_csharp_training_full_proof_sql_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_SKILL_TRAINING_PROOF_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Schema"], 1);
    check_directory(&source);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_SKILL_TRAINING_PROOF_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_skill_training_proof_rust_")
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
    assert_eq!(cases.len(), 589);
    let mut normals = 0;
    let mut faults = 0;
    let mut profiles = 0;
    let mut tp_profiles = 0;
    let mut saves = 0;
    let mut extra_views = 0;
    for case in cases {
        let label = case["Name"].as_str().unwrap();
        let fail_at = case["FailAt"].as_u64().unwrap() as usize;
        let cached = scope(&account, case, "SelectedSnapshot");
        let before = scope(&account, case, "Before");
        let after = scope(&account, case, "After");
        let selected = (!case["SelectedBefore"].is_null()).then(|| row(&case["SelectedBefore"]));
        let physical = selected.as_ref().map(|r| {
            cached
                .characters
                .iter()
                .find(|p| p.id == r.id)
                .unwrap()
                .clone()
        });
        let authority = physical
            .as_ref()
            .map(|r| RequestedRoster::from_physical(&cached, r).unwrap());
        if let Some(a) = authority.as_ref() {
            same(a.row.clone(), selected.clone().unwrap());
            assert_eq!(a.fixed_revision, case["SelectedToken"].as_i64());
        }
        let views =
            if fail_at == 0 && (label.starts_with("positive-") || label.starts_with("zero-")) {
                extra_views += 1;
                vec![physical.clone(), selected.clone()]
            } else {
                vec![physical.clone()]
            };
        for (i, view) in views.into_iter().enumerate() {
            eprintln!("case {label} fail_at={fail_at} view={i}");
            seed(&mut sql, &before);
            let sql_fault = case["Fault"].as_bool().unwrap();
            if sql_fault {
                sql.query_drop("CREATE TRIGGER training_proof_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='C29 save failed'").unwrap();
            }
            let now = case["Now"].as_i64().unwrap();
            let body = decode(&case["Body"]);
            let result = skill_training::execute_scoped(
                &store,
                TrainingScope {
                    row: view.as_ref(),
                    account: Some(&account.id),
                    phase: case["Phase"].as_str().unwrap(),
                    body: &body,
                    now,
                    authority: authority.as_ref(),
                },
            )
            .unwrap();
            if sql_fault {
                sql.query_drop("DROP TRIGGER training_proof_fault").unwrap();
            }
            let wrote = result.saved.is_some();
            assert_eq!(wrote, after.revision != before.revision, "{label}");
            if i == 0 {
                if wrote {
                    saves += 1;
                }
                if fail_at == 0 {
                    normals += 1;
                    if label.starts_with("profile-") {
                        profiles += 1;
                    }
                    if label.starts_with("tp-career-") {
                        tp_profiles += 1;
                    }
                } else {
                    faults += 1;
                }
            }
            let mut live = view;
            let mut owner_snapshot = Some(cached.clone());
            let mut roster = cached.characters.clone();
            let attempts = case["Attempts"].as_array().unwrap();
            let mut writer = NativeServerWriter::new(TrainingWriter {
                count: 0,
                fail_at,
                prefix: Vec::new(),
                inspect: |index: usize, bytes: &[u8]| {
                    let a = &attempts[index - 1];
                    assert_eq!(bytes, decode(&a["Frame"]), "{label} send {index}");
                    let observed = store.account_snapshot(&account.id).unwrap();
                    equal_snapshot(
                        &observed,
                        &NativeAccountSnapshot {
                            account: account.clone(),
                            revision: a["Revision"].as_i64().unwrap(),
                            globals: a["Globals"].clone(),
                            characters: serde_json::from_value(a["Rows"].clone()).unwrap(),
                        },
                    );
                },
            });
            let published = result.publish_training(
                TrainingPublication {
                    store: &store,
                    selected: &mut live,
                    owner_snapshot: &mut owner_snapshot,
                    roster: &mut roster,
                    account: Some(&account.id),
                    now,
                },
                |class, opcode, body| {
                    writer.write_packet(MessageKey { class, opcode }, body, false)
                },
            );
            if fail_at > 0 {
                assert_eq!(published.unwrap_err().kind(), io::ErrorKind::BrokenPipe);
                assert!(writer.failed());
                assert!(case["TransportFailed"].as_bool().unwrap());
                assert!(
                    writer
                        .write_packet(
                            MessageKey {
                                class: 1,
                                opcode: 29
                            },
                            &[1],
                            false
                        )
                        .is_err()
                );
            } else {
                published.unwrap();
                assert!(!writer.failed());
            }
            let output = writer.into_inner();
            assert_eq!(output.count, attempts.len());
            let expected: Vec<Vec<u8>> = case["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(decode)
                .collect();
            assert_eq!(output.prefix, expected);
            let physical = store.account_snapshot(&account.id).unwrap();
            equal_snapshot(&physical, &after);
            assert_eq!(
                owner_snapshot.as_ref().unwrap().revision,
                if wrote {
                    after.revision
                } else {
                    cached.revision
                }
            );
            if wrote {
                assert_eq!(roster.len(), after.characters.len());
                for (actual, expected) in
                    roster.iter().cloned().zip(after.characters.iter().cloned())
                {
                    same(actual, expected);
                }
            } else {
                assert_eq!(roster, cached.characters);
            }
            if let Some(row) = live {
                let selected_logical = if wrote {
                    source_selected_runtime(&physical, &row).unwrap()
                } else {
                    selected.clone().unwrap()
                };
                same(
                    selected_logical.clone(),
                    row_from_case(case, "SelectedAfter"),
                );
                for a in attempts {
                    same(selected_logical.clone(), row_from_case(a, "Selected"));
                }
            } else {
                assert!(case["SelectedAfter"].is_null());
                assert!(attempts.iter().all(|a| a["Selected"].is_null()));
            }
        }
    }
    assert_eq!(normals, 478);
    assert_eq!(faults, 111);
    assert_eq!(profiles, 390);
    assert_eq!(tp_profiles, 32);
    assert_eq!(extra_views, 9);
    assert_eq!(saves, 506);
    let initial = case_named(cases, "positive-learn");
    seed(&mut sql, &scope(&account, initial, "SelectedSnapshot"));
    let now = initial["Now"].as_u64().unwrap() * 1000;
    let (game, mut stream, mut seq, _) = join(store.clone(), &account, "aabbccddee77", now);
    let fresh = store.account_snapshot(&account.id).unwrap();
    let stale_case = case_named(cases, "positive-stale-same");
    let source_before =
        &stale_case["SelectedSnapshotGlobals"]["AccountFixedMaterials"][&account.id];
    let source_after = &stale_case["BeforeGlobals"]["AccountFixedMaterials"][&account.id];
    assert_eq!(source_before["Counts"], source_after["Counts"]);
    let delta =
        source_after["Revision"].as_i64().unwrap() - source_before["Revision"].as_i64().unwrap();
    assert_eq!(delta, 2);
    let mut globals = fresh.globals.clone();
    let pool = &mut globals["AccountFixedMaterials"][&account.id];
    pool["Revision"] = json!(pool["Revision"].as_i64().unwrap() + delta);
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:rev,globals_json=:g WHERE singleton=1",
        params! {"rev"=>fresh.revision+delta,"g"=>globals.to_string()},
    )
    .unwrap();
    let stale = store.account_snapshot(&account.id).unwrap();
    tcp_case(&mut stream, &mut seq, stale_case);
    equal_snapshot(&store.account_snapshot(&account.id).unwrap(), &stale);
    drop(stream);
    game.stop();
    let reopened = Arc::new(
        NativeMysqlStore::open(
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
    let (game, mut stream, mut seq, _) =
        join(reopened.clone(), &account, "aabbccddee78", now + 1000);
    tcp_case(&mut stream, &mut seq, initial);
    let saved = reopened.account_snapshot(&account.id).unwrap();
    let state = saved.characters[0].state().unwrap();
    let expected = row_from_case(initial, "SelectedAfter").state().unwrap();
    for field in ["skills", "sp_spent", "skill_commands"] {
        assert_eq!(state[field], expected[field]);
    }
    drop(stream);
    game.stop();
    let (game, mut stream, mut seq, entry) =
        join(reopened.clone(), &account, "aabbccddee79", now + 2000);
    let panel = entry.iter().find(|f| f[0] == 0 && opcode(f) == 19).unwrap();
    assert_eq!(&panel[16..], &decode(&initial["Frames"][1])[16..]);
    let loaded = reopened.account_snapshot(&account.id).unwrap();
    assert_eq!(
        loaded.characters[0].state().unwrap()["skills"],
        state["skills"]
    );
    // A legitimate repeat is another paid rank, not a deduplicated request.
    request(&mut stream, &mut seq, 29, &decode(&initial["Body"]));
    let repeat = drain_to_idle(&mut stream);
    assert_eq!(repeat.len(), 2);
    assert_eq!(repeat[0][16], 1);
    let twice = reopened.account_snapshot(&account.id).unwrap();
    assert_eq!(twice.revision, loaded.revision + 1);
    let refund = case_named(cases, "positive-refund");
    let expected = row_from_case(refund, "SelectedBefore").state().unwrap();
    for field in ["skills", "sp_spent"] {
        assert_eq!(twice.characters[0].state().unwrap()[field], expected[field]);
    }
    tcp_case(&mut stream, &mut seq, refund);
    let refunded = reopened.account_snapshot(&account.id).unwrap();
    let expected = row_from_case(refund, "SelectedAfter").state().unwrap();
    for field in ["skills", "sp_spent"] {
        assert_eq!(
            refunded.characters[0].state().unwrap()[field],
            expected[field]
        );
    }
    drop(stream);
    game.stop();
    println!(
        "NATIVE_SKILL_TRAINING_PROOF_PASS cases=589 normals={normals} sends-failed={faults} saves={saves} profiles={profiles} tp-profiles={tp_profiles} directory=3755 extra-views={extra_views} stale-tcp=true relogin=true"
    );
}
fn row_from_case(case: &Value, key: &str) -> CharacterRecord {
    row(&case[key])
}

#[path = "support/native_beast_tcp.rs"]
mod native_beast_tcp;
