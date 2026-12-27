use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    account_cargo::{execute_capacity, publish_capacity},
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    selection_session::{RequestedRoster, fixed_view_revision, source_selected_runtime},
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        Arc, Barrier,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
const OWNER: &str = "cargo_legacy_test";
const FOREIGN: &str = "cargo_legacy_other";
struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
struct FaultWriter {
    fail_after: usize,
    attempts: usize,
    frames: Vec<Vec<u8>>,
}
impl Write for FaultWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let index = self.attempts;
        self.attempts += 1;
        if index == self.fail_after {
            return Err(io::Error::other("Actual native capacity writer fault"));
        }
        self.frames.push(bytes.to_vec());
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn send(stream: &mut TcpStream, op: u16, body: &[u8]) {
    let mut packet = vec![0; 13];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&op.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet.extend_from_slice(body);
    let check = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&check.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut h = [0; 16];
    stream.read_exact(&mut h)?;
    let len = u32::from_le_bytes(h[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&len));
    let mut out = vec![0; len];
    out[..16].copy_from_slice(&h);
    stream.read_exact(&mut out[16..])?;
    Ok(out)
}
fn drain(stream: &mut TcpStream, idle_ms: u64) -> Vec<Vec<u8>> {
    let mut packets = Vec::new();
    stream
        .set_read_timeout(Some(Duration::from_millis(idle_ms)))
        .unwrap();
    loop {
        match frame(stream) {
            Ok(p) => packets.push(p),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                return packets;
            }
            Err(e) => panic!("Unexpected native peer closure {e}"),
        }
    }
}
fn decode(v: &Value) -> Vec<u8> {
    STANDARD.decode(v.as_str().unwrap()).unwrap()
}
fn key(frame: &[u8]) -> (u8, u16) {
    (frame[0], u16::from_le_bytes([frame[1], frame[2]]))
}
fn compare(got: &[u8], expected: &[u8], label: &Value) {
    assert_eq!(&got[..7], &expected[..7], "frame key and length {label}");
    assert_eq!(&got[13..], &expected[13..], "complete native body {label}");
    assert_eq!(got[15], 0, "only ordinary command frames compared here");
    assert_eq!(dof100_wire::checksum(&got[11..]).to_le_bytes(), got[7..11]);
    assert_eq!(
        dof100_wire::checksum(&expected[11..]).to_le_bytes(),
        expected[7..11]
    );
}
fn compare_frames(got: &[Vec<u8>], expected: &Value, label: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        got.len(),
        expected.len(),
        "complete request response stream {label}"
    );
    for (g, e) in got.iter().zip(expected) {
        compare(g, &decode(e), label);
    }
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn normalized(mut row: CharacterRecord) -> CharacterRecord {
    row.state_json = row.state().unwrap().to_string();
    row
}
fn world(sql: &mut Conn) -> Value {
    let (rev, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    json!({"Revision":rev,"Globals":serde_json::from_str::<Value>(&globals).unwrap(),
        "Role":serde_json::from_str::<Value>(&rows[0]).unwrap(),"Sibling":serde_json::from_str::<Value>(&rows[1]).unwrap(),"Foreign":serde_json::from_str::<Value>(&rows[2]).unwrap()})
}
fn seed(sql: &mut Conn, state: &Value, accounts: &[Value]) {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, account) in accounts.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)",params!{"id"=>account["Id"].as_str().unwrap(),"ordinal"=>ordinal as i32,"json"=>account.to_string()}).unwrap();
    }
    for (ordinal, field) in ["Role", "Sibling", "Foreign"].into_iter().enumerate() {
        let source = &state[field];
        let r = row(source);
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>r.id,"owner"=>&r.account_id,"slot"=>r.slot,"name"=>&r.name,"ordinal"=>ordinal as i32,"row"=>source.to_string()}).unwrap();
    }
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:rev,globals_json=:world WHERE singleton=1",
        params! {"rev"=>state["Revision"].as_i64().unwrap(),"world"=>state["Globals"].to_string()},
    )
    .unwrap();
}
fn rows_equal(actual: &Value, source: &Value, label: &Value) {
    for field in ["Role", "Sibling", "Foreign"] {
        assert_eq!(
            normalized(row(&actual[field])),
            normalized(row(&source[field])),
            "physical Source {field} {label}"
        );
    }
}
fn authority_equal(actual: &Value, source: &Value, label: &Value) {
    for field in [
        "AccountCargoCapacity",
        "AccountCargoItems",
        "AccountFixedMaterials",
        "AccountFixedMaterialBlocks",
    ] {
        assert_eq!(
            actual["Globals"][field], source["Globals"][field],
            "source shared authority {field} {label}"
        );
    }
}
fn fixed_rows(role: &Value) -> Vec<String> {
    let state = row(role).state().unwrap();
    let mut out = state["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| {
            v[0].as_i64().is_some_and(|n| (363..=374).contains(&n))
                || v[1].as_i64().is_some_and(|item| {
                    dof100_domain::native_shared_materials::SharedMaterialKind::ALL
                        .iter()
                        .any(|k| i64::from(k.item()) == item)
                })
        })
        .map(Value::to_string)
        .collect::<Vec<_>>();
    out.sort();
    out
}
fn fixed_preserved(before: &Value, after: &Value, label: &Value) {
    for field in ["Role", "Sibling", "Foreign"] {
        assert_eq!(
            fixed_rows(&before[field]),
            fixed_rows(&after[field]),
            "immutable legacy physical fixed instances {field} {label}"
        );
    }
    assert_eq!(
        before["Globals"]["AccountFixedMaterials"],
        after["Globals"]["AccountFixedMaterials"]
    );
    assert!(
        after["Globals"]["AccountFixedMaterials"]
            .get(OWNER)
            .is_none()
    );
    assert_eq!(
        before["Globals"]["AccountFixedMaterialBlocks"],
        after["Globals"]["AccountFixedMaterialBlocks"]
    );
    assert_eq!(
        before["Globals"]["AccountFixedMaterials"][FOREIGN],
        after["Globals"]["AccountFixedMaterials"][FOREIGN]
    );
}
fn connect(
    address: std::net::SocketAddr,
    auth: &AuthService<NativeMysqlStore>,
    now: u64,
    mac: &str,
) -> (TcpStream, Vec<Vec<u8>>) {
    let login = json!({"account":OWNER,"password":"cargo-legacy-password","mac":mac});
    assert_eq!(
        auth.login(login.to_string().as_bytes(), now)
            .unwrap()
            .status,
        200
    );
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frame(&mut stream).unwrap();
    send(
        &mut stream,
        585,
        &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
    );
    send(&mut stream, 8, &[]);
    let roster = drain(&mut stream, 1200);
    (stream, roster)
}
fn check_roster(actual: &[Vec<u8>], expected: &Value, label: &Value) {
    let got = actual
        .iter()
        .filter(|f| key(f) == (0, 173))
        .collect::<Vec<_>>();
    let source = expected
        .as_array()
        .unwrap()
        .iter()
        .map(decode)
        .filter(|f| key(f) == (0, 173))
        .collect::<Vec<_>>();
    assert_eq!((got.len(), source.len()), (1, 1), "real C8 account options");
    compare(got[0], &source[0], label);
}
fn select(peer: &mut TcpStream, slot: u8, expected: &Value, label: &Value) {
    send(peer, 4, &[slot, 0]);
    let got = drain(peer, 3500);
    assert!(
        got.iter().any(|p| key(p) == (1, 4) && p[16] == 1),
        "actual C4 was not admitted {label}"
    );
    if let Some(expected) = expected.as_array() {
        let interesting = |p: &[u8]| {
            key(p) == (1, 4)
                || (key(p) == (0, 13) && p.get(16).is_some_and(|v| matches!(*v, 0 | 12)))
        };
        let source = expected
            .iter()
            .map(decode)
            .filter(|p| interesting(p))
            .collect::<Vec<_>>();
        let actual = got.iter().filter(|p| interesting(p)).collect::<Vec<_>>();
        assert_eq!(
            actual.len(),
            source.len(),
            "C4 exact relevant inventory/capacity frames {label}"
        );
        for (actual, expected) in actual.into_iter().zip(source) {
            compare(actual, &expected, label);
        }
    }
}
fn dungeon(peer: &mut TcpStream, label: &Value) {
    for (op, body) in [
        (1715, vec![]),
        (36, vec![38, 0, 0, 0, 1, 194, 1, 234, 0, 5]),
        (35, vec![194, 1, 74, 1, 2, 0, 0]),
        (36, vec![38, 0, 0, 0, 2, 44, 1, 250, 0, 5]),
        (16, vec![3, 0, 0, 0, 0]),
    ] {
        send(peer, op, &body);
        let frames = drain(peer, 1200);
        if op == 16 {
            assert!(
                frames.iter().any(|p| key(p) == (1, 16) && p[16] == 1),
                "actual C16 wrong phase prerequisite {label}"
            );
        }
    }
}
fn start(
    store: &Arc<NativeMysqlStore>,
    now: u64,
) -> (
    NativeGameServer,
    AuthService<NativeMysqlStore>,
    std::net::SocketAddr,
    Arc<Clock>,
) {
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    (game, auth, address, clock)
}
fn command_success(frames: &[Vec<u8>], op: u16) -> bool {
    frames
        .first()
        .is_some_and(|f| key(f) == (1, op) && f[16] == 1)
}
#[test]
#[ignore = "Actual CSharp legacy alias gold capacity, native TCP/MySQL and production send-prefix faults; GitHub Actions only"]
fn actual_legacy_gold_capacity_through_native_tcp() {
    let path = std::env::var("CSHARP_ACCOUNT_CARGO_SOURCE_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    let db = std::env::var("RUST_ACCOUNT_CARGO_TEST_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_cargo_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                "cn100_audit",
                password.clone(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&db))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    let accounts = source["Accounts"].as_array().unwrap();
    let cases = source["Cases"].as_array().unwrap();
    let mut command_frames = 0;
    let mut reselects = 0;
    let mut observations = Vec::new();
    let native_path = std::path::Path::new(&path).with_file_name("native-observed.json");
    for case in cases {
        let label = &case["Name"];
        let initial = &case["Initial"];
        seed(&mut sql, initial, accounts);
        let now = case["Now"].as_u64().unwrap() * 1000;
        let (game, auth, address, _clock) = start(&store, now);
        let (mut peer, roster) = connect(address, &auth, now, "aabbccddee10");
        check_roster(&roster, &case["Roster"], label);
        let slot = case["Select"].as_i64().unwrap();
        if slot >= 0 {
            select(&mut peer, slot as u8, &case["SelectedFrames"], label);
        }
        if case["Dungeon"].as_bool().unwrap() {
            dungeon(&mut peer, label);
        }
        if case["Stale"].as_bool().unwrap() {
            let ext = &case["ExternalBefore"];
            let after = &case["Before"];
            let current = world(&mut sql);
            rows_equal(&current, ext, label);
            authority_equal(&current, ext, label);
            assert_eq!(
                ext["Globals"], after["Globals"],
                "source independent ordinary grant has no account-pool change"
            );
            let changed = row(&after[if slot == 0 { "Role" } else { "Sibling" }]);
            sql.exec_drop(
                "UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id",
                params! {"row"=>serde_json::to_string(&changed).unwrap(),"id"=>changed.id},
            )
            .unwrap();
            let delta = after["Revision"].as_i64().unwrap() - ext["Revision"].as_i64().unwrap();
            assert_eq!(delta, 1);
            sql.query_drop("UPDATE cn100_world SET revision=revision+1 WHERE singleton=1")
                .unwrap();
            // The TCP peer retains its older selected physical snapshot.
        }
        let op = case["Opcode"].as_u64().unwrap() as u16;
        if case["Repeat"].as_bool().unwrap() {
            send(&mut peer, op, &decode(&case["Body"]));
            let first = drain(&mut peer, 1200);
            compare_frames(&first, &case["First"], label);
            command_frames += first.len();
        }
        let before = world(&mut sql);
        rows_equal(&before, &case["Before"], label);
        authority_equal(&before, &case["Before"], label);
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("CREATE TRIGGER legacy_cargo_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='legacy gold rollback'").unwrap();
        }
        send(&mut peer, op, &decode(&case["Body"]));
        let got = drain(&mut peer, 1200);
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("DROP TRIGGER legacy_cargo_fault").unwrap();
        }
        let after = world(&mut sql);
        observations.push(json!({"Name":label,"NativeBefore":before,"NativeAfter":after,"NativeFrames":got.iter().map(|p|STANDARD.encode(p)).collect::<Vec<_>>()}));
        std::fs::write(
            &native_path,
            serde_json::to_vec_pretty(&observations).unwrap(),
        )
        .unwrap();
        compare_frames(&got, &case["Frames"], label);
        command_frames += got.len();
        rows_equal(&after, &case["After"], label);
        authority_equal(&after, &case["After"], label);
        fixed_preserved(&before, &after, label);
        assert_eq!(
            after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
            case["After"]["Revision"].as_i64().unwrap()
                - case["Before"]["Revision"].as_i64().unwrap(),
            "actual source SaveFile boundary {label}"
        );
        if !case["Expected"].as_bool().unwrap() {
            assert_eq!(before, after, "no failed legacy command mutation {label}");
        }
        if !case["ReselectFrames"].as_array().unwrap().is_empty() {
            send(&mut peer, 7, &[]);
            let _ = drain(&mut peer, 1200);
            select(&mut peer, (1 - slot) as u8, &case["ReselectFrames"], label);
            reselects += 1;
            let reselected = world(&mut sql);
            rows_equal(&reselected, &case["AfterReselect"], label);
            authority_equal(&reselected, &case["AfterReselect"], label);
            fixed_preserved(&after, &reselected, label);
        }
        drop(peer);
        game.stop();
    }
    assert_eq!(cases.len(), 26);
    assert_eq!(reselects, 2);
    println!(
        "NATIVE_LEGACY_GOLD_CAPACITY_TCP_CSHARP_PASS cases=26 frames={command_frames} sibling_reselects={reselects}"
    );
    for case in source["Transport"].as_array().unwrap() {
        let label = &case["Name"];
        seed(&mut sql, &case["Before"], accounts);
        let snapshot = store.account_snapshot(OWNER).unwrap();
        let selected = snapshot
            .characters
            .iter()
            .find(|r| r.slot == 0)
            .unwrap()
            .clone();
        let requested = RequestedRoster::from_physical(&snapshot, &selected).unwrap();
        assert_eq!(requested.fixed_revision, None);
        let outcome = execute_capacity(
            &store,
            Some(&selected),
            Some(&requested),
            "Town",
            case["Opcode"].as_u64().unwrap() as u16,
            &[],
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        let active = RefCell::new(selected);
        let token = Cell::new(requested.fixed_revision);
        let mut observed = 0;
        let mut writer = dof100_wire::NativeServerWriter::new(FaultWriter {
            fail_after: case["FaultIndex"].as_u64().unwrap() as usize,
            attempts: 0,
            frames: Vec::new(),
        });
        let result = publish_capacity(
            outcome,
            |saved| {
                *active.borrow_mut() = saved.character;
                token.set(fixed_view_revision(&saved.snapshot, OWNER).unwrap());
            },
            |packet| {
                let expected = &case["Checkpoints"][observed];
                observed += 1;
                let actual = world(&mut sql);
                rows_equal(&actual, &expected["State"], label);
                authority_equal(&actual, &expected["State"], label);
                fixed_preserved(&case["Before"], &actual, label);
                assert_eq!(actual["Revision"], expected["State"]["Revision"]);
                let logical = source_selected_runtime(
                    &store.account_snapshot(OWNER).unwrap(),
                    &active.borrow(),
                )
                .unwrap();
                assert_eq!(
                    logical.state().unwrap().to_string(),
                    serde_json::from_str::<Value>(expected["Selected"].as_str().unwrap())
                        .unwrap()
                        .to_string(),
                    "logical selected at actual write {label}"
                );
                assert_eq!(json!(token.get()), expected["Token"]);
                writer.write_packet(
                    dof100_wire::MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    &packet.body,
                    packet.compressed,
                )
            },
        );
        assert!(result.is_err() && writer.failed());
        assert_eq!(observed, case["Attempts"].as_u64().unwrap() as usize);
        assert!(
            writer
                .write_packet(
                    dof100_wire::MessageKey {
                        class: 1,
                        opcode: case["Opcode"].as_u64().unwrap() as u16
                    },
                    &[1],
                    false
                )
                .is_err()
        );
        let sent = writer.into_inner();
        assert_eq!(sent.attempts, observed);
        compare_frames(&sent.frames, &case["Frames"], label);
        let after = world(&mut sql);
        rows_equal(&after, &case["After"], label);
        authority_equal(&after, &case["After"], label);
        fixed_preserved(&case["Before"], &after, label);
        assert_eq!(after["Revision"], case["After"]["Revision"]);
        assert_eq!(token.get(), None);
    }
    assert_eq!(source["Transport"].as_array().unwrap().len(), 8);
    println!("NATIVE_LEGACY_GOLD_CAPACITY_TRANSPORT_CSHARP_PASS cases=8");
    for case in source["ProtectedMaterial"].as_array().unwrap() {
        let label = &case["Name"];
        seed(&mut sql, &case["Initial"], accounts);
        let now = case["Now"].as_u64().unwrap() * 1000;
        let (game, auth, address, _clock) = start(&store, now);
        let (mut peer, _) = connect(address, &auth, now, "aabbccddee10");
        select(&mut peer, 0, &case["SelectedFrames"], label);
        let before = world(&mut sql);
        rows_equal(&before, &case["Before"], label);
        authority_equal(&before, &case["Before"], label);
        assert!(
            command_success(
                &case["SourceFrames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .collect::<Vec<_>>(),
                306
            ),
            "source old isolated material spend is explicitly unsupported"
        );
        send(&mut peer, 306, &[]);
        let got = drain(&mut peer, 1200);
        assert_eq!(got.len(), 1);
        assert_eq!(key(&got[0]), (1, 306));
        assert_eq!(&got[0][16..], &[0, 20, 0]);
        assert_eq!(
            world(&mut sql),
            before,
            "blocked fixed-material spend may never consume or synthesize a pool {label}"
        );
        drop(peer);
        game.stop();
    }
    assert_eq!(source["ProtectedMaterial"].as_array().unwrap().len(), 2);
    println!(
        "NATIVE_LEGACY_MATERIAL_PROTECTIVE_REJECT_OBSERVED cases=2 source_positive=true parity=false"
    );
    for case in source["Concurrent"].as_array().unwrap() {
        let label = &case["Name"];
        seed(&mut sql, &case["Initial"], accounts);
        let now = case["Now"].as_u64().unwrap() * 1000;
        let (game, auth, address, _clock) = start(&store, now);
        let (mut first, _) = connect(address, &auth, now, "aabbccddee10");
        select(&mut first, 0, &Value::Null, label);
        let (mut second, _) = connect(address, &auth, now, "aabbccddee11");
        select(&mut second, 1, &Value::Null, label);
        let prelude = [drain(&mut first, 1200), drain(&mut second, 1200)];
        for p in prelude.iter().flatten() {
            assert!(
                !matches!(key(p), (1, 305 | 306)),
                "no capacity requests sent before barrier"
            );
        }
        let before = world(&mut sql);
        let op = case["Opcode"].as_u64().unwrap() as u16;
        let barrier = Barrier::new(2);
        let replies = std::thread::scope(|scope| {
            let a = scope.spawn(|| {
                barrier.wait();
                send(&mut first, op, &[]);
                drain(&mut first, 1200)
            });
            let b = scope.spawn(|| {
                barrier.wait();
                send(&mut second, op, &[]);
                drain(&mut second, 1200)
            });
            [a.join().unwrap(), b.join().unwrap()]
        });
        let winner = replies
            .iter()
            .position(|f| command_success(f, op))
            .expect("one current-role winner");
        assert_eq!(replies[1 - winner].len(), 1);
        compare_frames(&replies[1 - winner], &case["LoserFrames"], label);
        // Actual source concurrent winner can differ. Each exact source role
        // has an independently executed same-input successful request; use
        // that real source outcome, never synthesize a role's bag packet.
        let (winner_name, field) = match (op, winner) {
            (305, 0) => ("create-repeat", "First"),
            (305, 1) => ("create-sibling-owner", "Frames"),
            (306, 0) => ("upgrade-repeat", "First"),
            (306, 1) => ("upgrade-sibling-owner", "Frames"),
            _ => unreachable!(),
        };
        let expected = cases.iter().find(|c| c["Name"] == winner_name).unwrap();
        compare_frames(&replies[winner], &expected[field], label);
        let after = world(&mut sql);
        fixed_preserved(&before, &after, label);
        assert_eq!(
            after["Revision"].as_i64().unwrap(),
            before["Revision"].as_i64().unwrap() + 1
        );
        assert_eq!(
            after["Globals"]["AccountCargoCapacity"][OWNER],
            case["Capacity"]
        );
        let a = row(&after["Role"]).state().unwrap()["gold"]
            .as_i64()
            .unwrap();
        let b = row(&after["Sibling"]).state().unwrap()["gold"]
            .as_i64()
            .unwrap();
        assert_eq!(a + b, case["Charge"].as_i64().unwrap());
        assert_eq!(if winner == 0 { a } else { b }, 0);
        for field in [if winner == 0 { "Sibling" } else { "Role" }, "Foreign"] {
            assert_eq!(
                normalized(row(&before[field])),
                normalized(row(&after[field])),
                "independent losing/foreign role"
            );
        }
        drop(first);
        drop(second);
        game.stop();
    }
    assert_eq!(source["Concurrent"].as_array().unwrap().len(), 2);
    println!("NATIVE_LEGACY_GOLD_CAPACITY_CONCURRENT_CSHARP_PASS cases=2");
}
