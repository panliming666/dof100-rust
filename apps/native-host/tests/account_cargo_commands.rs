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
        drain(&mut stream);
        client(&mut stream, 4, &[0, 0]);
        drain(&mut stream);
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
            assert_eq!(&got[..7], &exp[..7], "frame key/length {}", case["Name"]);
            assert_eq!(&got[13..], &exp[13..], "frame body {}", case["Name"]);
            assert_eq!(dof100_wire::checksum(&got[11..]).to_le_bytes(), got[7..11]);
            compared += 1;
        }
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
        drop(stream);
        server.stop();
    }
    assert!(compared >= 19);
    println!("NATIVE_ACCOUNT_CARGO_TCP_CSHARP_PASS frames={compared}");
}
