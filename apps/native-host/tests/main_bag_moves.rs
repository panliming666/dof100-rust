use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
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
fn drain(stream: &mut TcpStream) -> Vec<Vec<u8>> {
    let mut frames = Vec::new();
    stream
        .set_read_timeout(Some(Duration::from_millis(1000)))
        .unwrap();
    loop {
        match frame(stream) {
            Ok(raw) => frames.push(raw),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                break;
            }
            Err(e) => panic!("main bag entry {e}"),
        }
    }
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frames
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
fn compare(got: &[u8], exp: &[u8], name: &Value) {
    assert_eq!(&got[..7], &exp[..7], "frame key/length {name}");
    assert_eq!(&got[13..], &exp[13..], "frame body {name}");
    assert_eq!(dof100_wire::checksum(&got[11..]).to_le_bytes(), got[7..11]);
}

#[test]
#[ignore = "actual C# C19 main-bag dispatch and Rust native TCP/MySQL; GitHub Actions only"]
fn actual_csharp_main_bag_moves_through_tcp() {
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_MAIN_BAG_MOVE_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(fixture["Cases"].as_array().unwrap().len(), 129);
    let name = std::env::var("RUST_MAIN_BAG_MOVE_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_bagmove_rust_")
            .is_some_and(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let sql_user = std::env::var("RUST_MAIN_BAG_MOVE_SQL_USER").unwrap();
    let owner = std::env::var("RUST_MAIN_BAG_MOVE_TEST_ACCOUNT").unwrap();
    let login_password = std::env::var("RUST_MAIN_BAG_MOVE_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_MAIN_BAG_MOVE_TEST_MAC").unwrap();
    let temporary = |value: &str, prefix: &str, len: usize| {
        value.strip_prefix(prefix).is_some_and(|s| {
            s.len() == len
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
    };
    assert!(
        temporary(&sql_user, "cn100_audit_", 12)
            && temporary(&owner, "bagmove_", 8)
            && temporary(&password, "", 48)
            && temporary(&login_password, "", 48)
            && temporary(&mac, "", 12),
        "temporary isolated credentials required"
    );
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &name,
        &sql_user,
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
            .user(Some(sql_user))
            .pass(Some(password)),
    )
    .unwrap();
    let initial = &fixture["Initial"];
    let account = &fixture["InitialAccount"];
    assert_eq!(account["Id"], owner);
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:json)",
        params! {"id"=>account["Id"].as_str().unwrap(),"json"=>account.to_string()},
    )
    .unwrap();
    for (ordinal, key) in ["Role", "Sibling"].iter().enumerate() {
        let row = &initial[*key];
        let r: CharacterRecord = serde_json::from_value(row.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
            params!{"id"=>r.id,"owner"=>&r.account_id,"slot"=>r.slot,"name"=>&r.name,"ordinal"=>ordinal as i32,"json"=>row.to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:world WHERE singleton=1",
        params!{"rev"=>initial["Revision"].as_i64().unwrap(),"world"=>initial["Globals"].to_string()}).unwrap();
    let now = fixture["Cases"][0]["Now"].as_u64().unwrap() * 1000;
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
        clock.clone(),
    )
    .unwrap();
    let connect = || {
        assert_eq!(
            auth.login(
                &serde_json::to_vec(&json!({"account":owner,"password":login_password,"mac":mac}))
                    .unwrap(),
                clock.0.load(Ordering::SeqCst)
            )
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
        stream
    };
    let mut stream = connect();
    let mut selected = false;
    let mut compared = 0;
    let mut selected_frames = 0;
    for case in fixture["Cases"].as_array().unwrap() {
        println!("MAIN_BAG_MOVE_CASE {}", case["Name"].as_str().unwrap());
        clock
            .0
            .store(case["Now"].as_u64().unwrap() * 1000, Ordering::SeqCst);
        if case["Reconnect"].as_bool().unwrap() {
            if selected {
                client(&mut stream, 7, &[]);
                let _ = drain(&mut stream);
            }
            stream = connect();
            selected = false;
        }
        if case["Select"].as_bool().unwrap() {
            if selected {
                client(&mut stream, 7, &[]);
                let _ = drain(&mut stream);
            }
            client(&mut stream, 4, &[0, 0]);
            let actual = drain(&mut stream)
                .into_iter()
                .filter(|f| {
                    f[0] == 0 && u16::from_le_bytes([f[1], f[2]]) == 13 && f.get(16) == Some(&0)
                })
                .collect::<Vec<_>>();
            let expected = case["SelectedFrames"].as_array().unwrap();
            assert_eq!(
                actual.len(),
                expected.len(),
                "C4 main bag count {}",
                case["Name"]
            );
            for (got, exp) in actual.iter().zip(expected) {
                compare(got, &decode(exp), &case["Name"]);
                selected_frames += 1;
            }
            selected = true;
        }
        if case["Aba"].as_bool().unwrap() {
            // Replay the source's independent sibling pool commits, not a
            // fabricated C19 reply. TCP still uses the old C4 hidden token.
            let mut globals = world(&mut sql);
            let prior = &globals["AccountFixedMaterials"][owner.as_str()];
            let next = &case["Before"]["Globals"]["AccountFixedMaterials"][owner.as_str()];
            assert_eq!(prior["Counts"], next["Counts"]);
            assert_eq!(
                next["Revision"].as_i64().unwrap(),
                prior["Revision"].as_i64().unwrap() + 2
            );
            globals["AccountFixedMaterials"][owner.as_str()] = next.clone();
            sql.exec_drop(
                "UPDATE cn100_world SET revision=revision+2,globals_json=:root WHERE singleton=1",
                params! {"root"=>globals.to_string()},
            )
            .unwrap();
        }
        let before_world = world(&mut sql);
        assert_eq!(
            before_world["AccountFixedMaterials"],
            case["Before"]["Globals"]["AccountFixedMaterials"]
        );
        let world_before = store.world_revision().unwrap();
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("CREATE TRIGGER bag_move_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='main bag rollback fixture'").unwrap();
        }
        client(&mut stream, 19, &decode(&case["Body"]));
        for exp in case["Frames"].as_array().unwrap() {
            let got = frame(&mut stream).unwrap();
            compare(&got, &decode(exp), &case["Name"]);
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
            sql.query_drop("DROP TRIGGER bag_move_fault").unwrap();
        }
        assert_eq!(
            store.world_revision().unwrap() - world_before,
            case["After"]["Revision"].as_i64().unwrap()
                - case["Before"]["Revision"].as_i64().unwrap(),
            "world delta {}",
            case["Name"]
        );
        assert_eq!(
            world(&mut sql),
            before_world,
            "no unrelated globals {}",
            case["Name"]
        );
        for key in ["Role", "Sibling"] {
            let expected: CharacterRecord =
                serde_json::from_value(case["After"][key].clone()).unwrap();
            assert_eq!(
                normalized(role(&mut sql, expected.id)),
                normalized(expected),
                "physical character {key} {}",
                case["Name"]
            );
        }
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
            "account unchanged {}",
            case["Name"]
        );
    }
    drop(stream);
    server.stop();
    assert_eq!(
        compared,
        fixture["Cases"]
            .as_array()
            .unwrap()
            .iter()
            .map(|case| case["Frames"].as_array().unwrap().len())
            .sum::<usize>()
    );
    assert_eq!(selected_frames, 9);
    println!("NATIVE_MAIN_BAG_MOVE_TCP_CSHARP_PASS frames={compared} reselect={selected_frames}");
}
