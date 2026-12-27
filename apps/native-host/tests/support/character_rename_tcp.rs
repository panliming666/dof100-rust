use super::{database, equal, packet_support, seed, source};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlStore},
};
use mysql::{Conn, params, prelude::Queryable};
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicI64, AtomicU64, Ordering},
    },
    time::Duration,
};

struct Clock {
    now: AtomicU64,
    tick: AtomicI64,
}
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.now.load(Ordering::SeqCst))
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.tick.load(Ordering::SeqCst))
    }
}
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn connect(address: SocketAddr) -> TcpStream {
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    stream
}
fn http(address: SocketAddr, body: &[u8]) -> Vec<u8> {
    let mut stream = connect(address);
    write!(
        stream,
        "POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )
    .unwrap();
    stream.write_all(body).unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).unwrap();
    response
}
fn frame(stream: &mut TcpStream, context: &str) -> Vec<u8> {
    let mut header = [0u8; 16];
    stream
        .read_exact(&mut header)
        .unwrap_or_else(|e| panic!("{context} header: {e:?}"));
    let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut frame = vec![0u8; size];
    frame[..16].copy_from_slice(&header);
    stream
        .read_exact(&mut frame[16..])
        .unwrap_or_else(|e| panic!("{context} body: {e:?}"));
    frame
}
fn closed(stream: &mut TcpStream, stage: &str) {
    let mut byte = [0];
    match stream.read(&mut byte) {
        Ok(0) => {}
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted
            ) => {}
        other => panic!("original C4 close boundary {stage}: {other:?}"),
    }
}
fn compare(stream: &mut TcpStream, source: &Value, stage: &str, index: usize) -> usize {
    let frames = source.as_array().unwrap();
    for (n, expected) in frames.iter().enumerate() {
        packet_support::compare(
            frame(
                stream,
                &format!(
                    "native character rename {stage} step{index} frame{n} expected-key={:?}",
                    &bytes(expected)[..3]
                ),
            ),
            &bytes(expected),
            &format!("native character rename {stage} step{index} frame{n}"),
        );
    }
    frames.len()
}

struct RenameFixtureCleanup {
    sql: Conn,
    done: bool,
}
impl RenameFixtureCleanup {
    fn clean(&mut self) -> Result<(), mysql::Error> {
        self.sql
            .query_drop("DROP TRIGGER IF EXISTS character_rename_fault")?;
        self.sql
            .query_drop("DROP TABLE IF EXISTS character_rename_attempts")?;
        self.done = true;
        Ok(())
    }
}
impl Drop for RenameFixtureCleanup {
    fn drop(&mut self) {
        if !self.done
            && let Err(error) = self.clean()
        {
            eprintln!("character rename fixture cleanup: {error}");
        }
    }
}

#[test]
#[ignore = "real C135 existing qualification/replay/stale/atomic SQL failures, reservations and relog; Actions only"]
fn actual_csharp_character_rename_native_tcp() {
    let source = source();
    let case = &source["Game"]["SelectionWarm"]["CharacterRenameTcpCase"];
    let (store, mut sql) = database();
    let mut cleanup = RenameFixtureCleanup {
        sql: database().1,
        done: false,
    };
    let (initial, initial_rows) = seed(&mut sql, case);
    let owner = initial.account.id;
    let mut store = Arc::new(store);
    let clock = Arc::new(Clock {
        now: AtomicU64::new(0),
        tick: AtomicI64::new(0),
    });
    let start = |store: Arc<NativeMysqlStore>| {
        let pending = Arc::new(PendingLogins::default());
        let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let auth_address = auth_listener.local_addr().unwrap();
        let auth = AuthHttpServer::start_with_clock(
            auth_listener,
            Arc::new(AuthService::new(Arc::clone(&store), Arc::clone(&pending))),
            clock.clone(),
        )
        .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock(
            listener,
            store,
            pending,
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            clock.clone(),
        )
        .unwrap();
        (auth, auth_address, game, address)
    };
    let (mut auth, mut auth_address, mut game, mut address) = start(Arc::clone(&store));
    let mut connection: Option<(TcpStream, usize)> = None;
    let mut suspended: Option<(TcpStream, usize)> = None;
    let mut compared = 0;
    let mut selections = 0;
    let mut exits = 0;
    let mut checkpoints = 0;
    let mut restarts = 0;
    let mut connections = 0;
    let mut swaps = 0;
    let mut actual_attempts = 0;
    let mut rename_success = 0;
    let mut rename_rejected = 0;
    let mut changes = 0;
    let mut changed_id = None;
    let mut rename_observed = false;
    let mut last_physical: Option<(i64, Value, Vec<String>, Value)> = None;
    let operations = case["Operations"].as_array().unwrap();
    for (index, op) in operations.iter().enumerate() {
        let original_ms = op["Now"].as_u64().unwrap();
        let mut command_ms = original_ms;
        if let Some(id) = op["TargetId"].as_u64().filter(|id| *id > 0) {
            let next = &operations[index + 1];
            assert_eq!(next["Kind"], "checkpoint");
            let sample = op["Sample"].as_u64().unwrap();
            assert!((original_ms / 1000..=next["Now"].as_u64().unwrap() / 1000).contains(&sample));
            assert!(sample - original_ms / 1000 <= 3);
            assert_eq!(sample / 3600, original_ms / 3_600_000);
            let row = next["Rows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["Id"].as_u64() == Some(id))
                .unwrap();
            assert_eq!(row["Name"], op["NewName"]);
            let state: Value = serde_json::from_str(row["StateJson"].as_str().unwrap()).unwrap();
            let archive = &state["character_rename"];
            assert_eq!(archive["Source"], 0);
            assert_eq!(archive["Granted"], 0);
            assert_eq!(archive["NextAllowed"], sample + 90 * 86400);
            assert_eq!(
                archive["Reserved"][op["OldName"].as_str().unwrap()],
                sample + 180 * 86400
            );
            command_ms = command_ms.max(sample * 1000);
        }
        clock.now.store(command_ms, Ordering::SeqCst);
        clock
            .tick
            .store(op["Tick"].as_i64().unwrap(), Ordering::SeqCst);
        eprintln!(
            "NATIVE_CHARACTER_RENAME_TRACE step={index} kind={} label={}",
            op["Kind"], op["Label"]
        );
        match op["Kind"].as_str().unwrap() {
            "http" => assert_eq!(
                http(auth_address, &bytes(&op["Body"])),
                bytes(&op["Response"])
            ),
            "connect" => {
                let mut stream = connect(address);
                connections += 1;
                compared += compare(&mut stream, &op["Responses"], "rename", index);
                connection = Some((stream, connections));
            }
            "send" | "exchange" => {
                let (stream, _) = connection.as_mut().unwrap();
                let request = bytes(&op["Request"]);
                for part in request.chunks(3) {
                    stream.write_all(part).unwrap();
                }
                if request[..3] == [1, 4, 0] {
                    selections += 1;
                }
                if request[..3] == [1, 135, 0] {
                    let responses = op["Responses"].as_array().unwrap();
                    assert_eq!(responses.len(), 1);
                    let response = bytes(&responses[0]);
                    assert_eq!(&response[..3], &[1, 135, 0]);
                    let success = op["Success"].as_bool().unwrap();
                    if success {
                        rename_success += 1;
                        assert_eq!(&response[16..], &[1]);
                    } else {
                        rename_rejected += 1;
                        assert_eq!(&response[16..], &[0, 19, 0]);
                    }
                    changed_id = op["TargetId"].as_u64().filter(|id| *id > 0);
                    if changed_id.is_some() {
                        changes += 1;
                    }
                    rename_observed = true;
                }
                if op["Responses"].is_array() {
                    compared += compare(stream, &op["Responses"], "rename", index);
                }
                if request[..3] == [1, 3, 0] {
                    closed(stream, "character rename");
                    connection = None;
                    exits += 1;
                }
            }
            "suspend-connection" => {
                assert!(connection.is_some() && suspended.is_none());
                suspended = connection.take();
            }
            "swap-connection" => {
                assert!(connection.is_some() && suspended.is_some());
                std::mem::swap(&mut connection, &mut suspended);
                swaps += 1;
            }
            "resume-connection" => {
                assert!(connection.is_none() && suspended.is_some());
                connection = suspended.take();
            }
            "audit-on" => sql
                .query_drop(
                    "CREATE TABLE character_rename_attempts (field VARCHAR(32)) ENGINE=MyISAM",
                )
                .unwrap(),
            "fault-on" => {
                let id = op["Id"].as_u64().unwrap();
                let (table, verb, predicate) = match op["Operation"].as_str().unwrap() {
                    "role" => (
                        "cn100_characters",
                        "UPDATE",
                        format!("NEW.character_id={id}"),
                    ),
                    "world" => ("cn100_world", "UPDATE", "TRUE".to_owned()),
                    other => panic!("unexpected source rename fault {other}"),
                };
                sql.query_drop(format!("CREATE TRIGGER character_rename_fault BEFORE {verb} ON {table} FOR EACH ROW BEGIN IF {predicate} THEN INSERT INTO character_rename_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='native rename persistence failure'; END IF; END")).unwrap();
            }
            "fault-off" => sql
                .query_drop("DROP TRIGGER IF EXISTS character_rename_fault")
                .unwrap(),
            "restart-host" => {
                assert!(connection.is_none() && suspended.is_none());
                auth.stop();
                game.stop();
                store = Arc::new(database().0);
                (auth, auth_address, game, address) = start(Arc::clone(&store));
                restarts += 1;
            }
            "checkpoint" => {
                let label = op["Label"].as_str().unwrap();
                let snapshot = store.account_snapshot(&owner).unwrap();
                assert_eq!(
                    snapshot.revision,
                    op["Revision"].as_i64().unwrap(),
                    "{label} world revision"
                );
                assert_eq!(snapshot.globals, op["Globals"], "{label} physical globals");
                let physical: Vec<(u16,String,u16,String,i64,String)>=sql.query(
                    "SELECT character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json FROM cn100_characters ORDER BY ordinal_value"
                ).unwrap();
                let rows: Vec<CharacterRecord> = physical
                    .iter()
                    .enumerate()
                    .map(|(i, (id, owner, slot, name, ordinal, raw))| {
                        let role: CharacterRecord = serde_json::from_str(raw).unwrap();
                        assert_eq!(
                            (*id, owner, *slot, name, *ordinal),
                            (role.id, &role.account_id, role.slot, &role.name, i as i64)
                        );
                        role
                    })
                    .collect();
                let expected: Vec<CharacterRecord> =
                    serde_json::from_value(op["Rows"].clone()).unwrap();
                assert_eq!(rows.len(), expected.len());
                for (role, expected) in rows.iter().zip(&expected) {
                    equal(role, expected, &format!("C135 {label} physical record"));
                    let old = initial_rows.iter().find(|row| row.id == role.id).unwrap();
                    if old.account_id != owner {
                        assert_eq!(role, old, "C135 foreign row untouched");
                    }
                }
                assert_eq!(
                    snapshot
                        .characters
                        .iter()
                        .map(|r| r.slot)
                        .collect::<Vec<_>>(),
                    vec![0, 2, 3, 4, 5, 6, 7]
                );
                let docs:Vec<(String,i64,String)>=sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap();
                let docs=Value::Array(docs.into_iter().map(|(key,revision,raw)|serde_json::json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&raw).unwrap()})).collect());
                assert_eq!(docs, op["Documents"], "{label} actual documents");
                let raw_rows = physical.iter().map(|r| r.5.clone()).collect::<Vec<_>>();
                if rename_observed {
                    let (rev, globals, raw, old_docs) = last_physical.as_ref().unwrap();
                    assert_eq!(&snapshot.globals, globals, "{label} globals");
                    assert_eq!(&docs, old_docs, "{label} docs");
                    if let Some(target_id) = changed_id {
                        assert_eq!(snapshot.revision, *rev + 1, "{label} world increment");
                        for ((actual, prior), row) in raw_rows.iter().zip(raw).zip(&rows) {
                            if u64::from(row.id) != target_id {
                                assert_eq!(
                                    actual, prior,
                                    "{label} untouched physical record {}",
                                    row.id
                                );
                                continue;
                            }
                            let mut prior: Value = serde_json::from_str(prior).unwrap();
                            let mut actual: Value = serde_json::from_str(actual).unwrap();
                            prior.as_object_mut().unwrap().remove("Name");
                            actual.as_object_mut().unwrap().remove("Name");
                            let mut old_state: Value =
                                serde_json::from_str(prior["StateJson"].as_str().unwrap()).unwrap();
                            let mut new_state: Value =
                                serde_json::from_str(actual["StateJson"].as_str().unwrap())
                                    .unwrap();
                            prior.as_object_mut().unwrap().remove("StateJson");
                            actual.as_object_mut().unwrap().remove("StateJson");
                            assert_eq!(prior, actual, "{label} raw unrelated row metadata");
                            old_state
                                .as_object_mut()
                                .unwrap()
                                .remove("character_rename");
                            new_state
                                .as_object_mut()
                                .unwrap()
                                .remove("character_rename");
                            assert_eq!(old_state, new_state, "{label} every unrelated state field");
                        }
                    } else {
                        assert_eq!(
                            (snapshot.revision, &raw_rows),
                            (*rev, raw),
                            "{label} exact no-write"
                        );
                    }
                    rename_observed = false;
                    changed_id = None;
                }
                last_physical = Some((snapshot.revision, snapshot.globals.clone(), raw_rows, docs));
                let attempts: u64 = sql
                    .query_first("SELECT COUNT(*) FROM character_rename_attempts")
                    .unwrap()
                    .unwrap();
                assert_eq!(
                    attempts,
                    op["Attempts"].as_u64().unwrap(),
                    "{label} actual storage attempts"
                );
                actual_attempts = attempts;
                checkpoints += 1;
            }
            other => panic!("unknown original character rename operation {other}"),
        }
    }
    assert_eq!(
        (connections, exits, selections, restarts, swaps),
        (3, 3, 2, 1, 2)
    );
    assert_eq!(actual_attempts, 2);
    assert_eq!((rename_success, changes), (5, 4));
    assert!(rename_rejected >= 22);
    assert!(connection.is_none() && suspended.is_none());
    assert_eq!(
        checkpoints,
        operations
            .iter()
            .filter(|o| o["Kind"] == "checkpoint")
            .count()
    );
    assert!(checkpoints >= 20);
    let final_world = store.account_snapshot(&owner).unwrap();
    assert_eq!(
        final_world.revision,
        case["AfterRevision"].as_i64().unwrap()
    );
    assert_eq!(final_world.globals, case["AfterGlobals"]);
    game.stop();
    auth.stop();
    cleanup.clean().unwrap();
    println!(
        "NATIVE_CHARACTER_RENAME_CSHARP_TCP_PASS frames={compared} checkpoints={checkpoints} success={rename_success} rejected={rename_rejected} actual-renames={changes} attempts={actual_attempts} same-owner-stale=true parsed-replay=true physical-name-only=true ninety-180-days=true social-id-unchanged=true fresh-host=true actual-http-tcp=true"
    );
}
