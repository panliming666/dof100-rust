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

#[path = "support/observed_arad.rs"]
mod observed_arad;

struct Clock {
    now: AtomicU64,
}
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.now.load(Ordering::SeqCst))
    }
}
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn client(stream: &mut TcpStream, opcode: u16, body: &[u8]) {
    let mut packet = vec![0; 13];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&opcode.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet.extend(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut head = [0; 16];
    stream.read_exact(&mut head)?;
    let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut packet = vec![0; size];
    packet[..16].copy_from_slice(&head);
    stream.read_exact(&mut packet[16..])?;
    Ok(packet)
}
fn silence(stream: &mut TcpStream) {
    stream
        .set_read_timeout(Some(Duration::from_millis(350)))
        .unwrap();
    let error = frame(stream).unwrap_err();
    assert!(matches!(
        error.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    ));
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
}
fn command(stream: &mut TcpStream, opcode: u16, body: &[u8], selected: bool) -> Vec<Vec<u8>> {
    client(stream, opcode, body);
    client(stream, 637, &[]);
    let mut frames = Vec::new();
    loop {
        let packet = frame(stream).unwrap();
        if packet[0] == 1 && u16::from_le_bytes(packet[1..3].try_into().unwrap()) == 637 {
            assert_eq!(
                &packet[16..],
                if selected {
                    &[0, 1, 0][..]
                } else {
                    &[1, 0][..]
                }
            );
            break;
        }
        frames.push(packet);
    }
    silence(stream);
    frames
}
fn install(sql: &mut Conn, checkpoint: &Value) {
    for table in ["cn100_characters", "cn100_accounts", "cn100_documents"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, account) in checkpoint["Accounts"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)", params! {"id"=>account["Id"].as_str().unwrap(),"ordinal"=>ordinal as i32,"json"=>account.to_string()}).unwrap();
    }
    for (ordinal, raw) in checkpoint["Rows"].as_array().unwrap().iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)", params! {"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal as i32,"json"=>raw.to_string()}).unwrap();
    }
    for document in checkpoint["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)", params! {"key"=>document["Key"].as_str().unwrap(),"revision"=>document["Revision"].as_i64().unwrap(),"payload"=>document["Payload"].to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1", params! {"revision"=>checkpoint["Revision"].as_i64().unwrap(),"globals"=>checkpoint["Globals"].to_string()}).unwrap();
}
fn capture(sql: &mut Conn) -> Value {
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    let mut value = serde_json::json!({"Revision":revision,"Globals":serde_json::from_str::<Value>(&globals).unwrap()});
    for (table, key) in [("cn100_characters", "Rows"), ("cn100_accounts", "Accounts")] {
        let rows: Vec<String> = sql
            .query(format!(
                "SELECT snapshot_json FROM {table} ORDER BY ordinal_value"
            ))
            .unwrap();
        value[key] = Value::Array(
            rows.iter()
                .map(|raw| serde_json::from_str(raw).unwrap())
                .collect(),
        );
    }
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    value["Documents"]=Value::Array(documents.into_iter().map(|(key,revision,payload)|serde_json::json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&payload).unwrap()})).collect());
    value
}
fn gold(snapshot: &Value) -> i64 {
    let row: CharacterRecord = serde_json::from_value(snapshot["Rows"][0].clone()).unwrap();
    row.state().unwrap()["gold"].as_i64().unwrap_or(0)
}
fn observed_gold(frames: &[Vec<u8>]) -> Option<(u32, u32)> {
    for frame in frames {
        if frame[0] != 0
            || u16::from_le_bytes(frame[1..3].try_into().unwrap()) != 38
            || frame.len() < 20
        {
            continue;
        }
        let rows = usize::from(u16::from_le_bytes(frame[18..20].try_into().unwrap()));
        for index in 0..rows {
            let at = 20 + 161 * index;
            if at + 14 > frame.len() {
                continue;
            }
            let item = u32::from_le_bytes(frame[at + 6..at + 10].try_into().unwrap());
            let count = u32::from_le_bytes(frame[at + 10..at + 14].try_into().unwrap());
            if item == 0 && count > 0 {
                return Some((
                    u32::from_le_bytes(frame[at..at + 4].try_into().unwrap()),
                    count,
                ));
            }
        }
    }
    None
}
#[test]
#[ignore = "actual fd72 C43 after real Native C39/C45/C37/C42/C7; source and native use their own original RNG"]
fn actual_fd72_stale_ground_socket_preserves_and_retries_native_published_instance() {
    let raw = std::fs::read(std::env::var("CSHARP_STALE_GROUND_NETWORK_JSON").unwrap()).unwrap();
    assert!(raw.len() < 67_108_864);
    let source: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let rejected = source["Steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|step| step["Reject"] == true)
        .collect::<Vec<_>>();
    assert_eq!(rejected.len(), 4);
    let owner = std::env::var("RUST_STALE_GROUND_ACCOUNT").unwrap();
    assert_eq!(source["Owner"], owner);
    let database = std::env::var("RUST_STALE_GROUND_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_groundfd72_rust_")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_STALE_GROUND_SQL_USER").unwrap();
    assert!(user.starts_with("cn100_audit_"));
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert_eq!(password.len(), 48);
    let login_password = std::env::var("RUST_STALE_GROUND_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_STALE_GROUND_MAC").unwrap();
    assert_eq!(login_password.len(), 48);
    assert_eq!(mac.len(), 12);
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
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
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    install(&mut sql, &source["Initial"]);
    let now = source["InitialNowMillis"].as_u64().unwrap();
    let clock = Arc::new(Clock {
        now: AtomicU64::new(now),
    });
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &serde_json::json!({"account":owner,"password":login_password,"mac":mac})
            )
            .unwrap(),
            now
        )
        .unwrap()
        .status,
        200
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = NativeGameServer::start_with_clock_and_arad_entropy(
        listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
        Arc::new(observed_arad::ObservedArad::new(&owner, &source["EntryEntropy"]).unwrap()),
    )
    .unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frame(&mut stream).unwrap();
    command(
        &mut stream,
        585,
        &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
        false,
    );
    command(&mut stream, 8, &[], false);
    command(&mut stream, 4, &[0, 0], true);
    command(&mut stream, 36, &bytes(&source["AreaBody"]), true);
    command(&mut stream, 16, &[3, 0, 0, 0, 0], true);
    command(&mut stream, 37, &[], true);
    let rooms = source["Rooms"].as_array().unwrap();
    let first = rooms.first().unwrap();
    let second = &rooms[1];
    let mut ground = None;
    for attempt in 0..24 {
        for actor in first["Actors"].as_array().unwrap() {
            let frames = command(
                &mut stream,
                39,
                &(actor.as_u64().unwrap() as u32).to_le_bytes(),
                true,
            );
            ground = ground.or_else(|| observed_gold(&frames));
        }
        if ground.is_some() {
            break;
        }
        assert!(
            attempt < 23,
            "bounded original legal entries must actually publish; never inject ground"
        );
        command(&mut stream, 42, &[], true);
        command(&mut stream, 36, &bytes(&source["AreaBody"]), true);
        command(&mut stream, 16, &[3, 0, 0, 0, 0], true);
        command(&mut stream, 37, &[], true);
    }
    let (key, count) =
        ground.expect("real Native C39/N38 gold instance; no injected ground authority");
    command(&mut stream, 45, &[1, 1], true);
    command(&mut stream, 37, &[], true);
    let reject = |name: &str, selected: bool, stream: &mut TcpStream, sql: &mut Conn| {
        println!("STALE_GROUND_NATIVE_TCP_CASE {name}");
        let expected = rejected.iter().find(|step| step["Name"] == name).unwrap();
        assert_eq!(expected["Before"], expected["After"]);
        assert_eq!(expected["Runtime"], expected["RuntimeAfter"]);
        let before = capture(sql);
        let frames = command(stream, 43, &key.to_le_bytes(), selected);
        assert_eq!(frames.len(), 1, "complete source C43 failure prefix");
        let source = bytes(&expected["Frames"][0]);
        assert_eq!(&frames[0][..7], &source[..7]);
        assert_eq!(&frames[0][13..16], &source[13..16]);
        assert_eq!(&frames[0][16..], &source[16..]);
        assert_eq!(
            dof100_wire::checksum(&frames[0][11..]),
            u32::from_le_bytes(frames[0][7..11].try_into().unwrap())
        );
        assert_eq!(
            capture(sql),
            before,
            "no asset, receipt, header or world write on rejected C43"
        );
    };
    reject("old-map-rejected", true, &mut stream, &mut sql);
    for actor in second["Actors"].as_array().unwrap() {
        command(
            &mut stream,
            39,
            &(actor.as_u64().unwrap() as u32).to_le_bytes(),
            true,
        );
    }
    command(&mut stream, 45, &[0, 1], true);
    command(&mut stream, 37, &[], true);
    let before = capture(&mut sql);
    let frames = command(&mut stream, 43, &key.to_le_bytes(), true);
    assert!(frames.iter().any(|frame| frame[0] == 1
        && u16::from_le_bytes(frame[1..3].try_into().unwrap()) == 43
        && frame[16..] == [1]));
    let after = capture(&mut sql);
    assert_eq!(
        gold(&after) - gold(&before),
        i64::from(count),
        "same published instance remains pickable after map rejection"
    );
    let repeat = command(&mut stream, 43, &key.to_le_bytes(), true);
    assert!(repeat.iter().any(|frame| frame[0] == 1
        && u16::from_le_bytes(frame[1..3].try_into().unwrap()) == 43
        && frame[16..] == [1]));
    assert_eq!(capture(&mut sql), after, "repeat cannot credit twice");
    command(&mut stream, 42, &[], true);
    reject("town-stale-rejected", true, &mut stream, &mut sql);
    command(&mut stream, 7, &[], false);
    reject("unselected-stale-rejected", false, &mut stream, &mut sql);
    command(&mut stream, 4, &[0, 0], true);
    reject("reselected-stale-rejected", true, &mut stream, &mut sql);
    drop(stream);
    server.stop();
    println!(
        "NATIVE_STALE_GROUND_TCP_PASS rejected=4 retry=actual-room-return source-ground=actual39 native-ground=actual39"
    );
}
