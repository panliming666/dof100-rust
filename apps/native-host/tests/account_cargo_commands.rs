use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    account_cargo::{execute_capacity, publish_capacity},
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    selection_session::{RequestedRoster, fixed_view_revision},
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
struct CapacityFaultWriter {
    fail_after: usize,
    attempts: usize,
    frames: Vec<Vec<u8>>,
}
impl Write for CapacityFaultWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let index = self.attempts;
        self.attempts += 1;
        if index == self.fail_after {
            return Err(io::Error::other("Capacity TCP output failure"));
        }
        self.frames.push(bytes.to_vec());
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn same_role(got: &CharacterRecord, expected: &Value, name: &Value) {
    let mut got = got.clone();
    let mut expected: CharacterRecord = serde_json::from_value(expected.clone()).unwrap();
    got.state_json = got.state().unwrap().to_string();
    expected.state_json = expected.state().unwrap().to_string();
    assert_eq!(got, expected, "complete source physical role {name}");
}
struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn decode(v: &Value) -> Vec<u8> {
    STANDARD.decode(v.as_str().unwrap()).unwrap()
}
fn client(stream: &mut TcpStream, op: u16, body: &[u8]) {
    let mut packet = vec![0u8; 13];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&op.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet.extend(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn compare_frame(got: &[u8], exp: &[u8], name: &Value) {
    assert_eq!(&got[..7], &exp[..7], "frame key/length {name}");
    assert_eq!(&got[13..], &exp[13..], "frame body {name}");
    assert_eq!(dof100_wire::checksum(&got[11..]).to_le_bytes(), got[7..11]);
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut head = [0u8; 16];
    stream.read_exact(&mut head)?;
    let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut out = vec![0; size];
    out[..16].copy_from_slice(&head);
    stream.read_exact(&mut out[16..])?;
    Ok(out)
}
fn drain(stream: &mut TcpStream) -> Vec<Vec<u8>> {
    let mut packets = Vec::new();
    stream
        .set_read_timeout(Some(Duration::from_millis(1000)))
        .unwrap();
    loop {
        match frame(stream) {
            Ok(packet) => packets.push(packet),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                break;
            }
            Err(e) => panic!("mailbox login/entry {e}"),
        }
    }
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    packets
}

#[test]
#[ignore = "actual C# account-cargo commands and native Rust TCP with separate MySQL schema; GitHub Actions only"]
fn actual_csharp_account_cargo_capacity_through_tcp() {
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ACCOUNT_CARGO_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let name = std::env::var("RUST_ACCOUNT_CARGO_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_cargo_rust_")
            .is_some_and(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &name,
        "cn100_audit",
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(name))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    let mut compared = 0;
    for case in fixture["Cases"].as_array().unwrap() {
        for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
            sql.query_drop(format!("DELETE FROM {table}")).unwrap();
        }
        let initial = &case["Initial"];
        let account = &fixture["InitialAccount"];
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:json)",params!{"id"=>account["Id"].as_str().unwrap(),"json"=>account.to_string()}).unwrap();
        for (ordinal, row) in [&initial["Role"], &initial["Sibling"]]
            .into_iter()
            .enumerate()
        {
            let r: CharacterRecord = serde_json::from_value(row.clone()).unwrap();
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",params!{"id"=>r.id,"owner"=>&r.account_id,"slot"=>r.slot,"name"=>&r.name,"ordinal"=>ordinal as i32,"json"=>row.to_string()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:world WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"world"=>initial["Globals"].to_string()}).unwrap();
        let now = case["Now"].as_u64().unwrap() * 1000;
        let clock = Arc::new(Clock(AtomicU64::new(now)));
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        assert_eq!(
            auth.login(
                br#"{"account":"cargo_test","password":"test-cargo-only","mac":"aabbccddee10"}"#,
                now
            )
            .unwrap()
            .status,
            200
        );
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = NativeGameServer::start_with_clock(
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
        let mut stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        frame(&mut stream).unwrap();
        client(
            &mut stream,
            585,
            &[vec![0; 8], b"aabbccddee10".to_vec()].concat(),
        );
        client(&mut stream, 8, &[]);
        let _ = drain(&mut stream);
        if case["Selected"].as_bool().unwrap() {
            client(&mut stream, 4, &[0, 0]);
            let _ = drain(&mut stream);
        }
        if case["Dungeon"].as_bool().unwrap() {
            for (op, body) in [
                (1715, vec![]),
                (36, vec![38, 0, 0, 0, 1, 194, 1, 234, 0, 5]),
                (35, vec![194, 1, 74, 1, 2, 0, 0]),
                (36, vec![38, 0, 0, 0, 2, 44, 1, 250, 0, 5]),
                (16, vec![3, 0, 0, 0, 0]),
            ] {
                client(&mut stream, op, &body);
                let replies = drain(&mut stream);
                if op == 16 {
                    assert!(
                        replies.iter().any(|p| p[0] == 1
                            && u16::from_le_bytes([p[1], p[2]]) == 16
                            && p[16] == 1),
                        "actual DungeonSelect entry {}",
                        case["Name"]
                    );
                }
            }
        }
        let precursor = case["PriorFrames"].as_array().unwrap();
        if !precursor.is_empty() {
            client(&mut stream, 510, &[65, 0, 0]);
            let prior = drain(&mut stream);
            assert_eq!(
                prior.len(),
                precursor.len(),
                "actual C510 precursor response"
            );
            for (got, exp) in prior.iter().zip(precursor) {
                compare_frame(got, &decode(exp), &case["Name"]);
            }
        }
        if case["Aba"].as_bool().unwrap() {
            let mut globals = store.world_globals().unwrap();
            let next = case["Before"]["Globals"]["AccountFixedMaterials"]["cargo_test"].clone();
            assert_eq!(
                globals["AccountFixedMaterials"]["cargo_test"]["Counts"],
                next["Counts"]
            );
            assert_eq!(
                next["Revision"].as_i64().unwrap(),
                globals["AccountFixedMaterials"]["cargo_test"]["Revision"]
                    .as_i64()
                    .unwrap()
                    + 2
            );
            globals["AccountFixedMaterials"]["cargo_test"] = next;
            sql.exec_drop(
                "UPDATE cn100_world SET revision=revision+2,globals_json=:root WHERE singleton=1",
                params! {"root"=>globals.to_string()},
            )
            .unwrap();
        }
        if case["Repeat"].as_bool().unwrap() {
            client(
                &mut stream,
                case["Opcode"].as_u64().unwrap() as u16,
                &decode(&case["Body"]),
            );
            let first = drain(&mut stream);
            assert_eq!(first.len(), 3);
            assert_eq!(first[0][16], 1);
        }
        let world_before = store.world_revision().unwrap();
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("CREATE TRIGGER account_cargo_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='cargo rollback fixture'").unwrap();
        }
        client(
            &mut stream,
            case["Opcode"].as_u64().unwrap() as u16,
            &decode(&case["Body"]),
        );
        let frames = case["Frames"].as_array().unwrap();
        assert!(!frames.is_empty());
        for exp in frames {
            let exp = decode(exp);
            let got = frame(&mut stream).unwrap();
            compare_frame(&got, &exp, &case["Name"]);
            compared += 1;
        }
        assert!(
            drain(&mut stream).is_empty(),
            "no extra command response {}",
            case["Name"]
        );
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("DROP TRIGGER account_cargo_fault").unwrap();
        }
        let world_after = store.world_revision().unwrap();
        assert_eq!(
            world_after - world_before,
            case["After"]["Revision"].as_i64().unwrap()
                - case["Before"]["Revision"].as_i64().unwrap(),
            "world delta {}",
            case["Name"]
        );
        let globals = store.world_globals().unwrap();
        for key in [
            "AccountCargoCapacity",
            "AccountFixedMaterials",
            "AccountCargoItems",
        ] {
            assert_eq!(
                globals[key], case["After"]["Globals"][key],
                "source authority {key} {}",
                case["Name"]
            );
        }
        let rows = store.characters("cargo_test").unwrap();
        for (slot, key) in [(0, "Role"), (1, "Sibling")] {
            let expected: CharacterRecord =
                serde_json::from_value(case["After"][key].clone()).unwrap();
            let actual = rows.iter().find(|r| r.slot == slot).unwrap();
            for field in ["gold", "cera", "inventory", "personal_cargo_items"] {
                assert_eq!(
                    actual.state().unwrap()[field],
                    expected.state().unwrap()[field],
                    "role {key} {field} {}",
                    case["Name"]
                );
            }
            let authority = store.account_snapshot("cargo_test").unwrap();
            let view = dof100_native_host::account_cargo::account_cargo_body(
                &authority,
                actual,
                (now / 1000) as i64,
            )
            .unwrap();
            let capacity = case["After"]["Globals"]["AccountCargoCapacity"]["cargo_test"]
                .as_u64()
                .unwrap_or(0) as u16;
            assert_eq!(
                &view[1..3],
                &capacity.to_le_bytes(),
                "shared capacity after command {}",
                case["Name"]
            );
        }
        let sibling_frames = case["SiblingFrames"].as_array().unwrap();
        if !sibling_frames.is_empty() {
            client(&mut stream, 7, &[]);
            let _ = drain(&mut stream);
            client(&mut stream, 4, &[1, 0]);
            let got = drain(&mut stream)
                .into_iter()
                .filter(|p| p[0] == 0 && u16::from_le_bytes([p[1], p[2]]) == 13 && p[16] == 12)
                .collect::<Vec<_>>();
            assert_eq!(got.len(), sibling_frames.len(), "real sibling C4");
            for (packet, expected) in got.iter().zip(sibling_frames) {
                compare_frame(packet, &decode(expected), &case["Name"]);
            }
        }
        drop(stream);
        server.stop();
    }
    assert_eq!(fixture["Cases"].as_array().unwrap().len(), 27);
    assert!(compared >= 19);
    println!("NATIVE_ACCOUNT_CARGO_TCP_CSHARP_PASS frames={compared}");
    for case in fixture["TransportCases"].as_array().unwrap() {
        for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
            sql.query_drop(format!("DELETE FROM {table}")).unwrap();
        }
        let before = &case["Before"];
        let account = &fixture["InitialAccount"];
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:json)",params!{"id"=>account["Id"].as_str().unwrap(),"json"=>account.to_string()}).unwrap();
        for (ordinal, row) in [&before["Role"], &before["Sibling"]]
            .into_iter()
            .enumerate()
        {
            let r: CharacterRecord = serde_json::from_value(row.clone()).unwrap();
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",params!{"id"=>r.id,"owner"=>&r.account_id,"slot"=>r.slot,"name"=>&r.name,"ordinal"=>ordinal as i32,"json"=>row.to_string()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:world WHERE singleton=1",params!{"rev"=>before["Revision"].as_i64().unwrap(),"world"=>before["Globals"].to_string()}).unwrap();
        let snapshot = store.account_snapshot("cargo_test").unwrap();
        let selected = snapshot
            .characters
            .iter()
            .find(|r| r.slot == 0)
            .unwrap()
            .clone();
        let authority = RequestedRoster::from_physical(&snapshot, &selected).unwrap();
        assert_eq!(
            serde_json::json!(authority.fixed_revision),
            case["BeforeToken"]
        );
        let outcome = execute_capacity(
            &store,
            Some(&selected),
            Some(&authority),
            "Town",
            case["Opcode"].as_u64().unwrap() as u16,
            &[],
            case["Now"].as_i64().unwrap(),
        )
        .unwrap();
        let fail_after = case["FaultIndex"].as_u64().unwrap() as usize;
        let mut writer = dof100_wire::NativeServerWriter::new(CapacityFaultWriter {
            fail_after,
            attempts: 0,
            frames: Vec::new(),
        });
        let active = std::cell::RefCell::new(selected);
        let active_token = std::cell::Cell::new(authority.fixed_revision);
        let mut observed = 0;
        let result = publish_capacity(
            outcome,
            |saved| {
                *active.borrow_mut() = saved.character;
                active_token.set(fixed_view_revision(&saved.snapshot, "cargo_test").unwrap());
            },
            |packet| {
                let expected = &case["FaultSnapshots"][observed];
                observed += 1;
                assert_eq!(
                    store.world_revision().unwrap(),
                    expected["Revision"].as_i64().unwrap()
                );
                assert_eq!(store.world_globals().unwrap(), expected["Globals"]);
                let rows = store.characters("cargo_test").unwrap();
                same_role(
                    rows.iter().find(|r| r.slot == 0).unwrap(),
                    &expected["Role"],
                    &case["Name"],
                );
                same_role(
                    rows.iter().find(|r| r.slot == 1).unwrap(),
                    &expected["Sibling"],
                    &case["Name"],
                );
                same_role(&active.borrow(), &expected["Role"], &case["Name"]);
                let logical = dof100_native_host::selection_switch::source_selected_runtime(
                    &store.account_snapshot("cargo_test").unwrap(),
                    &active.borrow(),
                )
                .unwrap();
                assert_eq!(
                    logical.state().unwrap().to_string(),
                    serde_json::from_str::<Value>(expected["Selected"].as_str().unwrap())
                        .unwrap()
                        .to_string(),
                    "source logical Selected before send {}",
                    case["Name"]
                );

                assert_eq!(
                    serde_json::json!(active_token.get()),
                    expected["FixedRevision"]
                );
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
        assert_eq!(observed, case["WriteAttempts"].as_u64().unwrap() as usize);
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
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(sent.frames.len(), expected.len());
        for (got, exp) in sent.frames.iter().zip(expected) {
            compare_frame(got, &decode(exp), &case["Name"]);
        }
        assert_eq!(
            store.world_revision().unwrap(),
            case["After"]["Revision"].as_i64().unwrap()
        );
        assert_eq!(store.world_globals().unwrap(), case["After"]["Globals"]);
        assert_eq!(serde_json::json!(active_token.get()), case["AfterToken"]);
        same_role(&active.borrow(), &case["After"]["Role"], &case["Name"]);
    }
    assert_eq!(fixture["TransportCases"].as_array().unwrap().len(), 8);
    println!("NATIVE_ACCOUNT_CARGO_SOURCE_TRANSPORT_PASS cases=8");
    for case in fixture["ConcurrentCases"].as_array().unwrap() {
        for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
            sql.query_drop(format!("DELETE FROM {table}")).unwrap();
        }
        let initial = &case["Initial"];
        let account = &fixture["InitialAccount"];
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:json)",params!{"id"=>account["Id"].as_str().unwrap(),"json"=>account.to_string()}).unwrap();
        for (ordinal, row) in [&initial["Role"], &initial["Sibling"]]
            .into_iter()
            .enumerate()
        {
            let r: CharacterRecord = serde_json::from_value(row.clone()).unwrap();
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",params!{"id"=>r.id,"owner"=>&r.account_id,"slot"=>r.slot,"name"=>&r.name,"ordinal"=>ordinal as i32,"json"=>row.to_string()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:world WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"world"=>initial["Globals"].to_string()}).unwrap();
        let now = case["Now"].as_u64().unwrap() * 1000;
        let clock = Arc::new(Clock(AtomicU64::new(now)));
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = NativeGameServer::start_with_clock(
            listener,
            store.clone(),
            pending,
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            clock,
        )
        .unwrap();
        let connect = |slot: u8, mac: &str| {
            let login =
                serde_json::json!({"account":"cargo_test","password":"test-cargo-only","mac":mac});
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
            client(
                &mut stream,
                585,
                &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
            );
            client(&mut stream, 8, &[]);
            let _ = drain(&mut stream);
            client(&mut stream, 4, &[slot, 0]);
            let selected = drain(&mut stream);
            assert!(
                selected
                    .iter()
                    .any(|p| p[0] == 1 && u16::from_le_bytes([p[1], p[2]]) == 4 && p[16] == 1),
                "actual C4 for both native roles"
            );
            stream
        };
        let mut first = connect(0, "aabbccddee10");
        let mut second = connect(1, "aabbccddee11");
        // The first peer receives the second C4 town-presence notifications.
        // Source clears both MemoryStreams *before* issuing the concurrent
        // requests. Match that precondition without discarding responses.
        let prelude = [drain(&mut first), drain(&mut second)];
        for packet in prelude.iter().flatten() {
            let opcode = u16::from_le_bytes([packet[1], packet[2]]);
            assert!(
                !matches!((packet[0], opcode), (1, 305 | 306)),
                "no cargo command has been sent yet"
            );
            println!(
                "concurrent pre-Cargo C4 notification {}:{}",
                packet[0], opcode
            );
        }

        let before = store.world_revision().unwrap();
        let op = case["Opcode"].as_u64().unwrap() as u16;
        let barrier = std::sync::Barrier::new(2);
        let replies = std::thread::scope(|scope| {
            let a = scope.spawn(|| {
                barrier.wait();
                client(&mut first, op, &[]);
                drain(&mut first)
            });
            let b = scope.spawn(|| {
                barrier.wait();
                client(&mut second, op, &[]);
                drain(&mut second)
            });
            [a.join().unwrap(), b.join().unwrap()]
        });
        let winner = replies
            .iter()
            .position(|r| r.len() == 3 && r[0][16] == 1)
            .expect("one native winner");
        assert_eq!(replies[1 - winner].len(), 1, "one native loser");
        for (side, key) in [(winner, "WinnerFrames"), (1 - winner, "LoserFrames")] {
            let expected = case[key].as_array().unwrap();
            assert_eq!(replies[side].len(), expected.len());
            for (got, exp) in replies[side].iter().zip(expected) {
                compare_frame(got, &decode(exp), &case["Name"]);
            }
        }
        assert_eq!(store.world_revision().unwrap(), before + 1);
        assert_eq!(
            store.world_globals().unwrap()["AccountCargoCapacity"]["cargo_test"],
            case["Capacity"]
        );
        assert_eq!(
            store.world_globals().unwrap()["AccountFixedMaterials"],
            case["After"]["Globals"]["AccountFixedMaterials"]
        );
        let rows = store.characters("cargo_test").unwrap();
        for slot in [0, 1] {
            let row = rows.iter().find(|r| r.slot == slot).unwrap();
            assert_eq!(
                row.state().unwrap()["gold"],
                if usize::from(slot) == winner {
                    serde_json::json!(0)
                } else {
                    case["Charge"].clone()
                }
            );
            let gold = if usize::from(slot) == winner {
                0
            } else {
                case["Charge"].as_i64().unwrap()
            };
            let source_after = [&case["After"]["Role"], &case["After"]["Sibling"]]
                .into_iter()
                .map(|v| serde_json::from_value::<CharacterRecord>(v.clone()).unwrap())
                .find(|r| r.state().unwrap()["gold"].as_i64() == Some(gold))
                .unwrap();
            assert_eq!(
                row.state().unwrap(),
                source_after.state().unwrap(),
                "same role-independent source state for native winner/loser"
            );
        }
        drop(first);
        drop(second);
        server.stop();
    }
    assert_eq!(fixture["ConcurrentCases"].as_array().unwrap().len(), 2);
    println!("NATIVE_ACCOUNT_CARGO_CONCURRENT_CSHARP_PASS cases=2");
}
