use super::{database, equal, packet_support, seed, source};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlStore},
};
use mysql::{Conn, prelude::Queryable};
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
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut header = [0u8; 16];
    stream.read_exact(&mut header)?;
    let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut frame = vec![0u8; size];
    frame[..16].copy_from_slice(&header);
    stream.read_exact(&mut frame[16..])?;
    Ok(frame)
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
fn compare(
    stream: &mut TcpStream,
    source: &Value,
    stage: &str,
    index: usize,
    store: &NativeMysqlStore,
    owner: &str,
) -> usize {
    let frames = source.as_array().unwrap();
    for (n, expected) in frames.iter().enumerate() {
        let expected = bytes(expected);
        let actual=frame(stream).unwrap_or_else(|error| {
            let snapshot=store.account_snapshot(owner).unwrap();
            let rows=snapshot.characters.iter().map(|row| {
                let state=row.state().unwrap();
                let guard=dof100_native_host::town_entry::validate_ordinary_entry_character_with_switch(row);
                serde_json::json!({"id":row.id,"fatigue":state["fatigue"],"limit":state["fatigue_limit"],
                    "gm_room_fatigue":state["gm_room_fatigue"],"solo_black_diamond":state["solo_black_diamond"],
                    "ordinary_entry_guard":format!("{guard:?}")})
            }).collect::<Vec<_>>();
            panic!("native C4 fault {stage} step{index} frame{n} expected=({},{}) read={error:?} revision={} actual_rows={rows:?}",expected[0],u16::from_le_bytes(expected[1..3].try_into().unwrap()),snapshot.revision)
        });
        packet_support::compare(
            actual,
            &expected,
            &format!("native C4 fault {stage} step{index} frame{n}"),
        );
    }
    frames.len()
}

#[test]
#[ignore = "eleven actual original C4 independent SQL fault stages and fresh physical re-login; GitHub Actions only"]
fn actual_csharp_selection_independent_faults_native_tcp() {
    let source = source();
    let cases = source["Game"]["SelectionFailures"]["TcpCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 11);
    for case in cases {
        run(case, true);
    }
}
#[test]
#[ignore = "additional native C4 migration, shared quest and account/guild world failures; GitHub Actions only"]
fn actual_csharp_selection_additional_faults_native_tcp() {
    let source = source();
    let cases = source["Game"]["SelectionFailures"]["ExtraTcpCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 7);
    for case in cases {
        run(case, true);
    }
}
#[test]
#[ignore = "remaining actual C4 perk, fragment and grave document independent failures; GitHub Actions only"]
fn actual_csharp_selection_remaining_faults_native_tcp() {
    let source = source();
    let cases = source["Game"]["SelectionFailures"]["RemainingTcpCases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 3);
    for case in cases {
        if case["Stage"] == "Perks" {
            let row: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
            assert_eq!(
                row.state().unwrap()["gm_room_fatigue"],
                serde_json::json!({"extra":32,"baseLeft":156})
            );
            let guard =
                dof100_native_host::town_entry::validate_ordinary_entry_character_with_switch;
            assert!(
                guard(&row).is_ok(),
                "original successful native Perks ledger admitted"
            );
            for invalid in [
                serde_json::json!("bad"),
                serde_json::json!({"extra":"32","baseLeft":156}),
                serde_json::json!({"extra":157,"baseLeft":156}),
                serde_json::json!({"extra":32,"baseLeft":-1}),
                serde_json::json!({"extra":32,"baseLeft":156,"spentAboveLimit":-1}),
                serde_json::json!({"extra":32,"baseLeft":156,"unimplemented":true}),
            ] {
                let mut malformed = row.clone();
                let mut state = malformed.state().unwrap();
                state["gm_room_fatigue"] = invalid;
                malformed.state_json = state.to_string();
                assert!(
                    guard(&malformed).is_err(),
                    "unsupported fatigue ledger remains refused"
                );
            }
        }
        run(case, false);
    }
}

// These four names belong only to this fixture's isolated test schema.
// Clean them on unwind as well as success so one genuine assertion failure
// cannot poison later independent source gates.
struct FaultFixtureCleanup {
    sql: Conn,
    done: bool,
}
impl FaultFixtureCleanup {
    fn clean(&mut self) -> Result<(), mysql::Error> {
        for statement in [
            "DROP TRIGGER IF EXISTS selection_native_fault",
            "DROP TRIGGER IF EXISTS selection_native_fault_world",
            "DROP TABLE IF EXISTS selection_native_fault_audit",
            "DROP TABLE IF EXISTS selection_native_fault_attempts",
        ] {
            self.sql.query_drop(statement)?;
        }
        self.done = true;
        Ok(())
    }
}
impl Drop for FaultFixtureCleanup {
    fn drop(&mut self) {
        if !self.done
            && let Err(error) = self.clean()
        {
            eprintln!("selection fault fixture cleanup: {error}");
        }
    }
}

// The original source samples CreatedAt and ExpiresAt independently:
// AuctionHouse.cs QueueAuctionMail calls AuctionNow() twice.  Native uses
// the injected C4 request clock.  Compare the independently verified clocks
// only for one newly created, owned highest-level letter.  Retain both
// exact observed values for every later physical checkpoint.
#[derive(Debug)]
struct NewMailClock {
    id: u64,
    native_created: i64,
    source_created: i64,
    source_expires: i64,
}

fn mails(documents: &Value) -> &[Value] {
    documents
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["Key"] == "auction-mailbox")
        .and_then(|d| d["Payload"]["Mails"].as_array())
        .map_or(&[][..], Vec::as_slice)
}
fn receipt(documents: &Value, owner: &str, id: u16) -> bool {
    let key = format!("{owner}/{id}");
    documents
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["Key"] == "auction-mailbox")
        .and_then(|d| d["Payload"]["Level100Deliveries"].as_array())
        .is_some_and(|receipts| receipts.iter().any(|r| r.as_str() == Some(key.as_str())))
}
#[derive(Debug, Eq, PartialEq)]
struct MailExpectation {
    marker: bool,
    receipt: bool,
    legacy: bool,
    old_clocks: Vec<(u64, i64, i64)>,
}
impl MailExpectation {
    fn from_physical(documents: &Value, row: &CharacterRecord) -> Self {
        let owner = &row.account_id;
        let id = row.id;
        let legacy = mails(documents).iter().any(|m| {
            m["ToCharId"].as_u64() == Some(u64::from(id))
                && m["ToAccount"].as_str() == Some(owner.as_str())
                && m["Sender"] == "赛丽亚"
                && m["Title"] == "满级奖励：最高天装备"
                && m["Items"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|item| item["ItemId"] == 10313658 && item["Count"] == 1)
        });
        Self {
            marker: row.state().unwrap()["level100_highest_mail_sent"] == true,
            receipt: receipt(documents, owner, id),
            legacy,
            old_clocks: mails(documents)
                .iter()
                .map(|m| {
                    (
                        m["Id"].as_u64().unwrap(),
                        m["CreatedAt"].as_i64().unwrap(),
                        m["ExpiresAt"].as_i64().unwrap(),
                    )
                })
                .collect(),
        }
    }
    fn must_create(&self) -> bool {
        !self.marker && !self.receipt && !self.legacy
    }
    fn assert_old_clocks(&self, documents: &Value, stage: &str, label: &str) {
        for (id, created, expires) in &self.old_clocks {
            let m = mails(documents)
                .iter()
                .find(|m| m["Id"].as_u64() == Some(*id))
                .unwrap_or_else(|| panic!("{stage} {label} old source mail ID {id} not retained"));
            assert_eq!(
                m["CreatedAt"], *created,
                "{stage} {label} old mail ID {id} CreatedAt"
            );
            assert_eq!(
                m["ExpiresAt"], *expires,
                "{stage} {label} old mail ID {id} ExpiresAt"
            );
        }
    }
}

fn compare_document_clocks(
    operations: &[Value],
    index: usize,
    stage: &str,
    owner: &str,
    role: u16,
    observed: &mut Option<NewMailClock>,
    docs: &Value,
) -> Value {
    let op = &operations[index];
    let mut expected = op["Documents"].clone();
    let previous = operations[..index]
        .iter()
        .rev()
        .find(|v| v["Kind"] == "checkpoint");
    let before = previous.map_or(&[][..], |v| mails(&v["Documents"]));
    let new: Vec<_> = mails(&expected)
        .iter()
        .filter(|m| {
            m["ToCharId"].as_u64() == Some(u64::from(role))
                && m["ToAccount"].as_str() == Some(owner)
                && m["Sender"] == "赛丽亚"
                && m["Title"] == "满级奖励：最高天装备"
                && !before.iter().any(|old| old["Id"] == m["Id"])
        })
        .collect();
    if previous.is_some() && !new.is_empty() {
        assert!(observed.is_none(), "{stage} duplicate highest-level mail");
        assert_eq!(new.len(), 1, "{stage} original highest-level mail");
        let request = operations[..index]
            .iter()
            .rev()
            .take_while(|v| v["Kind"] != "checkpoint")
            .find(|v| {
                matches!(v["Kind"].as_str(), Some("exchange" | "close-exchange"))
                    && bytes(&v["Request"]).starts_with(&[1, 4, 0])
            })
            .expect("new highest-level mail must follow actual C4");
        let request_seconds = i64::try_from(request["Now"].as_u64().unwrap() / 1000).unwrap();
        let checkpoint_seconds = i64::try_from(op["Now"].as_u64().unwrap() / 1000).unwrap();
        let mail = new[0];
        let created = mail["CreatedAt"].as_i64().unwrap();
        let expires = mail["ExpiresAt"].as_i64().unwrap();
        let expiry_base = expires - 30 * 86400;
        assert!((0..=1).contains(&(expiry_base - created)));
        for sampled in [created, expiry_base] {
            assert!((0..=3).contains(&(sampled - request_seconds)));
            assert!(sampled <= checkpoint_seconds);
            assert_eq!(
                dof100_native_host::journey::service_day(sampled).unwrap(),
                dof100_native_host::journey::service_day(request_seconds).unwrap()
            );
            assert_eq!(sampled / 3600, request_seconds / 3600);
        }
        let mail_id = mail["Id"].as_u64().unwrap();
        println!(
            "NATIVE_SELECTION_NEW_MAIL_CLOCK_PASS stage={stage} request={request_seconds} source-created={created} source-expiry-base={expiry_base} checkpoint={checkpoint_seconds} native-clock={request_seconds}"
        );
        *observed = Some(NewMailClock {
            id: mail_id,
            native_created: request_seconds,
            source_created: created,
            source_expires: expires,
        });
    }
    if let Some(clock) = observed {
        let actual = mails(docs)
            .iter()
            .find(|m| m["Id"].as_u64() == Some(clock.id))
            .expect("new highest-level mail retained on physical storage");
        let expected_mail = expected
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|d| d["Key"] == "auction-mailbox")
            .unwrap()["Payload"]["Mails"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|m| m["Id"].as_u64() == Some(clock.id))
            .expect("original new highest-level mail retained");
        for m in [&*expected_mail, actual] {
            assert_eq!(m["ToCharId"].as_u64(), Some(u64::from(role)));
            assert_eq!(m["ToAccount"].as_str(), Some(owner));
            assert_eq!(m["Sender"], "赛丽亚");
            assert_eq!(m["Title"], "满级奖励：最高天装备");
        }
        assert_eq!(expected_mail["CreatedAt"], clock.source_created);
        assert_eq!(expected_mail["ExpiresAt"], clock.source_expires);
        assert_eq!(actual["CreatedAt"], clock.native_created);
        assert_eq!(actual["ExpiresAt"], clock.native_created + 30 * 86400);
        expected_mail["CreatedAt"] = Value::from(clock.native_created);
        expected_mail["ExpiresAt"] = Value::from(clock.native_created + 30 * 86400);
    }
    expected
}
fn run(case: &Value, original_fault_set: bool) {
    let stage = case["Stage"].as_str().unwrap();
    if !original_fault_set {
        assert!(matches!(
            stage,
            "Perks" | "LegacyFragments" | "GraveDocument"
        ));
        let input: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        assert_eq!(input.state().unwrap()["level100_highest_mail_sent"], true);
    }
    let id = case["TargetId"].as_u64().unwrap() as u16;
    let (store, mut sql) = database();
    // Declared before the live hosts: they stop on unwind before cleanup.
    let mut cleanup = FaultFixtureCleanup {
        sql: database().1,
        done: false,
    };
    let (initial, initial_rows) = seed(&mut sql, case);
    let owner = initial.account.id;
    let expected_mail = MailExpectation::from_physical(
        &case["DocumentsBefore"],
        initial_rows.iter().find(|row| row.id == id).unwrap(),
    );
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
    let mut connection: Option<TcpStream> = None;
    let mut compared = 0usize;
    let mut selections = 0;
    let mut exits = 0;
    let mut checkpoints = 0;
    let mut restarts = 0;
    let mut closed_faults = 0;
    let mut actual_attempts = 0;
    let operations = case["Operations"].as_array().unwrap();
    let mut mail_clock = None;
    let mut final_documents = None;
    for (index, op) in operations.iter().enumerate() {
        clock
            .now
            .store(op["Now"].as_u64().unwrap(), Ordering::SeqCst);
        clock
            .tick
            .store(op["Tick"].as_i64().unwrap(), Ordering::SeqCst);
        match op["Kind"].as_str().unwrap() {
            "http" => assert_eq!(
                http(auth_address, &bytes(&op["Body"])),
                bytes(&op["Response"])
            ),
            "connect" => {
                let mut stream = connect(address);
                compared += compare(&mut stream, &op["Responses"], stage, index, &store, &owner);
                connection = Some(stream);
            }
            "send" | "exchange" | "close-exchange" => {
                let stream = connection.as_mut().unwrap();
                let request = bytes(&op["Request"]);
                for part in request.chunks(3) {
                    stream.write_all(part).unwrap();
                }
                if request[..3] == [1, 4, 0] {
                    selections += 1;
                }
                if op["Responses"].is_array() {
                    compared += compare(stream, &op["Responses"], stage, index, &store, &owner);
                }
                if op["Kind"] == "close-exchange" {
                    closed(stream, stage);
                    connection = None;
                    closed_faults += 1;
                } else if request[..3] == [1, 3, 0] {
                    closed(stream, stage);
                    connection = None;
                    exits += 1;
                }
            }
            "audit-on" => {
                sql.query_drop("CREATE TABLE selection_native_fault_attempts (field VARCHAR(32)) ENGINE=MyISAM").unwrap();
                sql.query_drop("CREATE TABLE selection_native_fault_audit (ordinal_value BIGINT NOT NULL AUTO_INCREMENT PRIMARY KEY,revision BIGINT NOT NULL,globals_json LONGTEXT NOT NULL,role_json LONGTEXT NOT NULL) ENGINE=InnoDB").unwrap();
                sql.query_drop(format!("CREATE TRIGGER selection_native_fault_world AFTER UPDATE ON cn100_world FOR EACH ROW INSERT INTO selection_native_fault_audit(revision,globals_json,role_json) SELECT NEW.revision,NEW.globals_json,snapshot_json FROM cn100_characters WHERE character_id={id}")).unwrap();
            }
            "fault-on" => {
                let (table, condition) = if case["RejectDocument"] == true {
                    (
                        "cn100_documents",
                        if stage == "GraveDocument" {
                            format!(
                                "OLD.document_key='auction-mailbox' AND JSON_EXTRACT(OLD.payload,'$.Festivals.{owner}.Grave.Due.\"{id}\"') IS NOT NULL AND JSON_EXTRACT(NEW.payload,'$.Festivals.{owner}.Grave.Due.\"{id}\"') IS NULL"
                            )
                        } else {
                            "OLD.document_key='auction-mailbox'".to_owned()
                        },
                    )
                } else if case["WorldFault"] == true {
                    (
                        "cn100_world",
                        case["Predicate"].as_str().unwrap().to_owned(),
                    )
                } else {
                    (
                        "cn100_characters",
                        format!(
                            "OLD.character_id={id} AND ({})",
                            case["Predicate"].as_str().unwrap()
                        ),
                    )
                };
                sql.query_drop(format!("CREATE TRIGGER selection_native_fault BEFORE UPDATE ON {table} FOR EACH ROW BEGIN IF {condition} THEN INSERT INTO selection_native_fault_attempts VALUES('attempt'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual native C4 independent save rejected'; END IF; END")).unwrap();
            }
            "fault-off" => {
                sql.query_drop("DROP TRIGGER IF EXISTS selection_native_fault")
                    .unwrap();
            }
            "restart-host" => {
                assert!(connection.is_none());
                auth.stop();
                game.stop();
                store = Arc::new(database().0);
                (auth, auth_address, game, address) = start(Arc::clone(&store));
                restarts += 1;
            }
            "checkpoint" => {
                let snapshot = store.account_snapshot(&owner).unwrap();
                let label = op["Label"].as_str().unwrap();
                assert_eq!(
                    snapshot.revision,
                    op["Revision"].as_i64().unwrap(),
                    "{stage} {label} actual revision"
                );
                assert_eq!(
                    snapshot.globals, op["Globals"],
                    "{stage} {label} actual globals"
                );
                let raw: Vec<String> = sql
                    .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
                    .unwrap();
                let rows: Vec<CharacterRecord> = raw
                    .iter()
                    .map(|r| serde_json::from_str(r).unwrap())
                    .collect();
                let expected: Vec<CharacterRecord> =
                    serde_json::from_value(op["Rows"].clone()).unwrap();
                assert_eq!(rows.len(), expected.len());
                for (row, expected) in rows.iter().zip(&expected) {
                    equal(row, expected, &format!("{stage} {label} physical row"));
                }
                if snapshot.revision == initial.revision {
                    assert_eq!(
                        rows, initial_rows,
                        "{stage} zero-write raw physical source state"
                    );
                }
                let docs:Vec<(String,i64,String)>=sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap();
                let docs:Vec<Value>=docs.into_iter().map(|(key, revision, raw)|serde_json::json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&raw).unwrap()})).collect();
                let docs = Value::Array(docs);
                if label == "initial" {
                    assert_eq!(
                        MailExpectation::from_physical(
                            &docs,
                            rows.iter().find(|row| row.id == id).unwrap()
                        ),
                        expected_mail,
                        "{stage} actual initial receipt/legacy/marker"
                    );
                }
                expected_mail.assert_old_clocks(&docs, stage, label);
                expected_mail.assert_old_clocks(&op["Documents"], stage, label);
                let expected_documents = compare_document_clocks(
                    operations,
                    index,
                    stage,
                    &owner,
                    id,
                    &mut mail_clock,
                    &docs,
                );
                assert_eq!(
                    docs, expected_documents,
                    "{stage} {label} actual document boundary"
                );
                final_documents = Some(docs.clone());
                let attempts: u64 = sql
                    .query_first("SELECT COUNT(*) FROM selection_native_fault_attempts")
                    .unwrap()
                    .unwrap();
                assert_eq!(
                    attempts,
                    op["Attempts"].as_u64().unwrap(),
                    "{stage} actual rejected storage attempts"
                );
                if label == "fault-result" {
                    assert!(
                        attempts > 0,
                        "{stage} cannot treat early unsupported admission as source fault"
                    );
                    actual_attempts = attempts;
                }
                let saves:Vec<(i64,String,String)>=sql.query("SELECT revision,globals_json,role_json FROM selection_native_fault_audit ORDER BY ordinal_value").unwrap();
                let source_saves = op["WorldSaves"].as_array().unwrap();
                assert_eq!(
                    saves.len(),
                    source_saves.len(),
                    "{stage} {label} actual independent committed stages"
                );
                for ((revision, globals, row), source) in saves.into_iter().zip(source_saves) {
                    assert_eq!(revision, source["Revision"].as_i64().unwrap());
                    assert_eq!(
                        serde_json::from_str::<Value>(&globals).unwrap(),
                        source["Globals"]
                    );
                    equal(
                        &serde_json::from_str::<CharacterRecord>(&row).unwrap(),
                        &serde_json::from_value::<CharacterRecord>(source["Row"].clone()).unwrap(),
                        &format!("{stage} {label} source independent save"),
                    );
                }
                checkpoints += 1;
            }
            kind => panic!("unexpected actual native C4 fault stage operation {kind}"),
        }
    }
    assert_eq!(selections, 2);
    assert_eq!(checkpoints, 4);
    assert_eq!(restarts, 1);
    assert_eq!(
        closed_faults,
        usize::from(case["FirstClosed"].as_bool().unwrap())
    );
    assert_eq!(exits + closed_faults, 2);
    assert!(connection.is_none() && actual_attempts > 0);
    let snapshot = store.account_snapshot(&owner).unwrap();
    assert_eq!(snapshot.revision, case["AfterRevision"].as_i64().unwrap());
    assert_eq!(snapshot.globals, case["AfterGlobals"]);
    let raw: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    let rows: Vec<CharacterRecord> = raw
        .iter()
        .map(|r| serde_json::from_str(r).unwrap())
        .collect();
    let expected: Vec<CharacterRecord> = serde_json::from_value(case["AfterRows"].clone()).unwrap();
    assert_eq!(rows.len(), expected.len());
    for (row, expected) in rows.iter().zip(&expected) {
        equal(
            row,
            expected,
            "actual native C4 final recovered physical row",
        );
    }
    game.stop();
    auth.stop();
    let final_row = rows.iter().find(|row| row.id == id).unwrap();
    assert!(
        final_row.level >= 100,
        "{stage} must reach original highest-level eligibility"
    );
    assert_eq!(
        final_row.state().unwrap()["level100_highest_mail_sent"],
        true,
        "{stage} final original recipient marker"
    );
    let actual_final_docs: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let actual_final_docs=Value::Array(actual_final_docs.into_iter().map(|(key,revision,raw)|serde_json::json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&raw).unwrap()})).collect());
    let expected_final_docs = final_documents.expect("physical final mailbox witness");
    assert_eq!(
        actual_final_docs, expected_final_docs,
        "{stage} latest physical mailbox unchanged after final C4/exit"
    );
    expected_mail.assert_old_clocks(&actual_final_docs, stage, "final");
    if !expected_mail.marker {
        assert!(
            receipt(&actual_final_docs, &owner, id),
            "{stage} durable receipt survives final retry"
        );
    }
    assert_eq!(
        mail_clock.is_some(),
        expected_mail.must_create(),
        "{stage} new highest-level mail depends on original initial marker/receipt/legacy"
    );
    println!(
        "NATIVE_SELECTION_MAIL_RECEIPT_WITNESS_PASS stage={stage} initial-marker={} initial-receipt={} initial-legacy={} old-mails={} final-marker=true final-receipt={} new-mail={}",
        expected_mail.marker,
        expected_mail.receipt,
        expected_mail.legacy,
        expected_mail.old_clocks.len(),
        receipt(&actual_final_docs, &owner, id),
        usize::from(mail_clock.is_some())
    );
    cleanup.clean().unwrap();
    println!(
        "NATIVE_SELECTION_NATIVE_FAULT_TCP_CSHARP_PASS stage={stage} attempts={actual_attempts} closed={closed_faults} frames={compared} checkpoints={checkpoints} actual-sql=true fresh-host=true"
    );
}
