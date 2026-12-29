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
fn drain(stream: &mut TcpStream, selected: bool) {
    // A quiet socket can occur while cold C4 resources are still loading.
    // C637 is a read-only, single-reply command processed after the preceding
    // C8/C7/C4. Its reply also verifies selected versus roster state. No C64
    // response or persistence assertion is filtered by this setup barrier.
    client(stream, 637, &[]);
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    let mut settled = false;
    for _ in 0..10_000 {
        let packet = frame(stream).expect("cargo expansion login/entry barrier");
        if packet[0] == 1 && u16::from_le_bytes([packet[1], packet[2]]) == 637 {
            assert_eq!(
                &packet[16..],
                if selected {
                    &[0, 1, 0][..]
                } else {
                    &[1, 0][..]
                }
            );
            assert_eq!(
                dof100_wire::checksum(&packet[11..]).to_le_bytes(),
                packet[7..11]
            );
            settled = true;
            break;
        }
    }
    assert!(settled, "bounded C637 prelude completion");
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
}

fn world(sql: &mut Conn) -> Value {
    let raw: String = sql
        .query_first("SELECT globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    serde_json::from_str(&raw).unwrap()
}
fn role(sql: &mut Conn, id: u16) -> CharacterRecord {
    let raw: String = sql
        .exec_first(
            "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id",
            params! {"id"=>id},
        )
        .unwrap()
        .unwrap();
    serde_json::from_str(&raw).unwrap()
}
fn normalized(mut row: CharacterRecord) -> CharacterRecord {
    row.state_json = row.state().unwrap().to_string();
    row
}

#[test]
#[ignore = "actual C# personal cargo expansion and native TCP/MySQL; GitHub Actions only"]
fn actual_csharp_personal_cargo_expansion_through_tcp() {
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_PERSONAL_EXPANSION_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(fixture["Cases"].as_array().unwrap().len(), 30);
    let name = std::env::var("RUST_PERSONAL_EXPANSION_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_expand_rust_")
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
    let initial = &fixture["Initial"];
    let accounts = fixture["Accounts"].as_array().unwrap();
    for (ordinal, account) in accounts.iter().enumerate() {
        sql.exec_drop(
            "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)",
            params! {"id"=>account["Id"].as_str().unwrap(),"ordinal"=>ordinal as i32,"json"=>account.to_string()},
        ).unwrap();
    }
    for (ordinal, key) in ["Role", "Sibling", "Other"].iter().enumerate() {
        let row = &initial[*key];
        let r: CharacterRecord = serde_json::from_value(row.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
            params! {"id"=>r.id,"owner"=>&r.account_id,"slot"=>r.slot,"name"=>&r.name,"ordinal"=>ordinal as i32,"json"=>row.to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:world WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"world"=>initial["Globals"].to_string()}).unwrap();
    // Explicit debit stage never accepts an unchanged balance, nonpositive
    // cost or a role belonging to another owner. These direct checks augment
    // the real TCP source cases, not a substitute for them.
    let baseline = store.account_snapshot("expand_test").unwrap();
    let owner_row = &baseline.characters[0];
    let unrelated = store.account_snapshot("expand_other").unwrap();
    assert!(
        store
            .save_native_cera_debit_stage(&baseline, owner_row, 0)
            .is_err()
    );
    assert!(
        store
            .save_native_cera_debit_stage(&baseline, owner_row, -60)
            .is_err()
    );
    assert!(
        store
            .save_native_cera_debit_stage(&baseline, owner_row, 60)
            .is_err()
    );
    assert!(
        store
            .save_native_cera_debit_stage(&baseline, &unrelated.characters[0], 60)
            .is_err()
    );
    assert_eq!(store.world_revision().unwrap(), baseline.revision);
    let now = fixture["Cases"][0]["Now"].as_u64().unwrap() * 1000;
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            br#"{"account":"expand_test","password":"test-expansion-only","mac":"aabbccddee10"}"#,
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
    drain(&mut stream, false);
    let mut selected = false;
    let mut compared = 0;
    for case in fixture["Cases"].as_array().unwrap() {
        clock
            .0
            .store(case["Now"].as_u64().unwrap() * 1000, Ordering::SeqCst);
        let slot = case["Select"].as_i64().unwrap();
        if slot >= 0 {
            if selected {
                client(&mut stream, 7, &[]);
                drain(&mut stream, false);
            }
            client(&mut stream, 4, &[slot as u8, 0]);
            drain(&mut stream, true);
            selected = true;
        }
        let before_world = world(&mut sql);
        assert_eq!(
            before_world["AccountCera"], case["Before"]["Globals"]["AccountCera"],
            "baseline owner ledger {}",
            case["Name"]
        );
        let world_before = store.world_revision().unwrap();
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("CREATE TRIGGER personal_expand_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='cargo expansion rollback fixture'").unwrap();
        }
        client(&mut stream, 64, &decode(&case["Body"]));
        for exp in case["Frames"].as_array().unwrap() {
            let exp = decode(exp);
            let got = frame(&mut stream).unwrap();
            assert_eq!(&got[..7], &exp[..7], "frame key/length {}", case["Name"]);
            assert_eq!(&got[13..], &exp[13..], "frame body {}", case["Name"]);
            assert_eq!(dof100_wire::checksum(&got[11..]).to_le_bytes(), got[7..11]);
            compared += 1;
        }
        stream
            .set_read_timeout(Some(Duration::from_millis(300)))
            .unwrap();
        let e = frame(&mut stream).unwrap_err();
        assert!(
            matches!(
                e.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ),
            "no extra frame {}",
            case["Name"]
        );
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("DROP TRIGGER personal_expand_fault")
                .unwrap();
        }
        assert_eq!(
            store.world_revision().unwrap() - world_before,
            case["After"]["Revision"].as_i64().unwrap()
                - case["Before"]["Revision"].as_i64().unwrap(),
            "world delta {}",
            case["Name"]
        );
        let after_world = world(&mut sql);
        assert_eq!(
            after_world["AccountCera"], case["After"]["Globals"]["AccountCera"],
            "shared Cera ledger {}",
            case["Name"]
        );
        let mut before_world = before_world;
        let mut after_world = after_world;
        before_world.as_object_mut().unwrap().remove("AccountCera");
        after_world.as_object_mut().unwrap().remove("AccountCera");
        assert_eq!(
            before_world, after_world,
            "no unrelated global mutation {}",
            case["Name"]
        );
        for key in ["Role", "Sibling", "Other"] {
            let expected: CharacterRecord =
                serde_json::from_value(case["After"][key].clone()).unwrap();
            let actual = role(&mut sql, expected.id);
            assert_eq!(
                normalized(actual),
                normalized(expected),
                "physical role {key} {}",
                case["Name"]
            );
        }
        for account in accounts {
            let raw: String = sql
                .exec_first(
                    "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:id",
                    params! {"id"=>account["Id"].as_str().unwrap()},
                )
                .unwrap()
                .unwrap();
            assert_eq!(
                &serde_json::from_str::<Value>(&raw).unwrap(),
                account,
                "account physical row {}",
                case["Name"]
            );
        }
    }
    drop(stream);
    server.stop();
    assert_eq!(compared, 77);
    println!("NATIVE_PERSONAL_EXPANSION_TCP_CSHARP_PASS frames={compared}");
}
