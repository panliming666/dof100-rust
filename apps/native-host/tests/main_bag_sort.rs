use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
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
fn drain(stream: &mut TcpStream) {
    stream
        .set_read_timeout(Some(Duration::from_millis(1000)))
        .unwrap();
    loop {
        match frame(stream) {
            Ok(_) => {}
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
}

#[test]
#[ignore = "actual C# main sort and Rust native TCP with independent MySQL; GitHub Actions only"]
fn actual_csharp_main_sort_through_tcp() {
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_MAIN_SORT_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let name = std::env::var("RUST_MAIN_SORT_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_sort_rust_")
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
    for variant in 0..12 {
        let cases = fixture["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["Variant"] == variant)
            .collect::<Vec<_>>();
        assert!(!cases.is_empty());
        for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
            sql.query_drop(format!("DELETE FROM {table}")).unwrap();
        }
        let initial = &cases[0]["Initial"];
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
        let now = cases[0]["Now"].as_u64().unwrap() * 1000;
        let clock = Arc::new(Clock(AtomicU64::new(now)));
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        assert_eq!(
            auth.login(
                br#"{"account":"sort_test","password":"test-sort-only","mac":"aabbccddee10"}"#,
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
        drain(&mut stream);
        client(&mut stream, 4, &[0, 0]);
        drain(&mut stream);
        for case in cases {
            clock
                .0
                .store(case["Now"].as_u64().unwrap() * 1000, Ordering::SeqCst);
            if case["Reselect"].as_bool().unwrap() {
                client(&mut stream, 7, &[]);
                drain(&mut stream);
                client(&mut stream, 4, &[0, 0]);
                drain(&mut stream);
            }
            if case["StaleFixed"].as_bool().unwrap() {
                let mut world = store.world_globals().unwrap();
                let old = world["AccountFixedMaterials"]["sort_test"]["Revision"]
                    .as_i64()
                    .unwrap();
                let actual =
                    case["Before"]["Globals"]["AccountFixedMaterials"]["sort_test"]["Revision"]
                        .as_i64()
                        .unwrap();
                assert_eq!(actual, old + 2);
                world["AccountFixedMaterials"]["sort_test"]["Revision"] = serde_json::json!(actual);
                sql.exec_drop("UPDATE cn100_world SET revision=revision+2,globals_json=:world WHERE singleton=1",params!{"world"=>world.to_string()}).unwrap();
            }
            let world_before = store.world_revision().unwrap();
            if case["Fault"].as_bool().unwrap() {
                sql.query_drop("CREATE TRIGGER main_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='sort rollback fixture'").unwrap();
            }
            client(&mut stream, 20, &decode(&case["Body"]));
            let frames = case["Frames"].as_array().unwrap();
            assert!(!frames.is_empty());
            if variant == 7 {
                // The preexisting conservative C4 parser rejects the unknown
                // field. Confirm TCP remains closed and does not write.
                let got = frame(&mut stream).unwrap();
                assert_eq!(
                    got[16..],
                    dof100_native_host::main_bag_sort::ack(false).body
                );
                assert_eq!(store.world_revision().unwrap(), world_before);
                let row = store
                    .characters("sort_test")
                    .unwrap()
                    .into_iter()
                    .find(|r| r.slot == 0)
                    .unwrap();
                let result = dof100_native_host::main_bag_sort::execute(
                    &store,
                    Some(&row),
                    "Town",
                    dof100_native_host::main_bag_sort::request(&decode(&case["Body"])).unwrap(),
                    case["Now"].as_i64().unwrap(),
                    None,
                )
                .unwrap()
                .unwrap();
                assert!(result.prepared.is_some());
                assert_eq!(result.packets.len(), frames.len());
                for (got, exp) in result.packets.iter().zip(frames) {
                    let exp = decode(exp);
                    assert_eq!(got.class, exp[0]);
                    assert_eq!(
                        got.opcode,
                        u16::from_le_bytes(exp[1..3].try_into().unwrap())
                    );
                    assert_eq!(got.body, exp[16..]);
                    compared += 1;
                }
            } else {
                for exp in frames {
                    let exp = decode(exp);
                    let got = frame(&mut stream).unwrap();
                    assert_eq!(&got[..7], &exp[..7], "frame key/length {}", case["Name"]);
                    assert_eq!(&got[13..], &exp[13..], "frame body {}", case["Name"]);
                    assert_eq!(dof100_wire::checksum(&got[11..]).to_le_bytes(), got[7..11]);
                    compared += 1;
                }
            }
            if case["Fault"].as_bool().unwrap() {
                sql.query_drop("DROP TRIGGER main_sort_fault").unwrap();
            }
            assert_eq!(
                store.world_revision().unwrap() - world_before,
                case["After"]["Revision"].as_i64().unwrap()
                    - case["Before"]["Revision"].as_i64().unwrap(),
                "world delta {}",
                case["Name"]
            );
            let rows = store.characters("sort_test").unwrap();
            for (slot, key) in [(0, "Role"), (1, "Sibling")] {
                let expected: CharacterRecord =
                    serde_json::from_value(case["After"][key].clone()).unwrap();
                let actual = rows.iter().find(|r| r.slot == slot).unwrap();
                assert_eq!(
                    actual.state().unwrap(),
                    expected.state().unwrap(),
                    "complete persisted sort state {key} {}",
                    case["Name"]
                );
                for field in [
                    "inventory",
                    "unsealed",
                    "durability",
                    "equipment_craft",
                    "change_ability",
                    "adventure_item_expiry",
                ] {
                    assert_eq!(
                        actual.state().unwrap()[field].to_string(),
                        expected.state().unwrap()[field].to_string(),
                        "physical property order {field} {}",
                        case["Name"]
                    );
                }
            }
        }
        drop(stream);
        server.stop();
    }
    assert!(compared >= 15);
    println!("NATIVE_MAIN_SORT_TCP_CSHARP_PASS frames={compared}");
}
