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
    sync::Arc,
    time::Duration,
};
struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
    }
}
fn client(stream: &mut TcpStream, op: u16, body: &[u8]) -> io::Result<()> {
    let mut packet = vec![0; 13];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&op.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet.extend_from_slice(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet)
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
fn drain(stream: &mut TcpStream) -> (Vec<Vec<u8>>, Option<String>) {
    let mut out = Vec::new();
    stream
        .set_read_timeout(Some(Duration::from_millis(1200)))
        .unwrap();
    loop {
        match frame(stream) {
            Ok(p) => out.push(p),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                return (out, None);
            }
            Err(e) => return (out, Some(e.to_string())),
        }
    }
}
fn world(sql: &mut Conn) -> Value {
    let (rev, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    json!({"Revision":rev,"Globals":serde_json::from_str::<Value>(&globals).unwrap(),"Role":serde_json::from_str::<Value>(&rows[0]).unwrap(),"Sibling":serde_json::from_str::<Value>(&rows[1]).unwrap()})
}
fn encoded(packets: &[Vec<u8>]) -> Vec<String> {
    packets.iter().map(|p| STANDARD.encode(p)).collect()
}
fn success(packets: &[Vec<u8>], opcode: u16) -> bool {
    packets.iter().any(|p| {
        p.len() > 16 && p[0] == 1 && u16::from_le_bytes([p[1], p[2]]) == opcode && p[16] == 1
    })
}
#[test]
#[ignore = "Legacy compatibility gap probe only; separate actual CSharp/MySQL and native TCP/MySQL on Actions"]
fn observe_legacy_account_cargo_admission() {
    let src_path = std::env::var("CSHARP_ACCOUNT_CARGO_SOURCE_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(&src_path).unwrap()).unwrap();
    let database = std::env::var("RUST_ACCOUNT_CARGO_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_cargo_rust_")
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
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&database))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    let initial = &source["Initial"];
    let account = &initial["Account"];
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:json)",
        params! {"id"=>account["Id"].as_str().unwrap(),"json"=>account.to_string()},
    )
    .unwrap();
    for (ordinal, row) in [&initial["Role"], &initial["Sibling"]]
        .into_iter()
        .enumerate()
    {
        let r: CharacterRecord = serde_json::from_value(row.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",params!{"id"=>r.id,"owner"=>&r.account_id,"slot"=>r.slot,"name"=>&r.name,"ordinal"=>ordinal as i32,"json"=>row.to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:world WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"world"=>initial["Globals"].to_string()}).unwrap();
    let initial_native = world(&mut sql);
    assert_eq!(initial_native["Globals"], initial["Globals"]);
    assert_eq!(initial_native["Role"], initial["Role"]);
    let now = source["Now"].as_u64().unwrap() * 1000;
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let status=auth.login(br#"{"account":"cargo_legacy_test","password":"cargo-legacy-password","mac":"aabbccddee10"}"#,now).unwrap().status;
    let mut select = Vec::new();
    let mut create = Vec::new();
    let mut select_error = None;
    let mut create_error = None;
    let before;
    let after;
    if status == 200 {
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
            Arc::new(Clock(now)),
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
        )
        .unwrap();
        client(&mut stream, 8, &[]).unwrap();
        let _ = drain(&mut stream);
        match client(&mut stream, 4, &[0, 0]) {
            Ok(()) => {
                (select, select_error) = drain(&mut stream);
            }
            Err(e) => select_error = Some(e.to_string()),
        }
        before = world(&mut sql);
        if select_error.is_none() {
            match client(&mut stream, 305, &[]) {
                Ok(()) => {
                    (create, create_error) = drain(&mut stream);
                }
                Err(e) => create_error = Some(e.to_string()),
            }
        }
        after = world(&mut sql);
        drop(stream);
        server.stop();
    } else {
        before = world(&mut sql);
        after = world(&mut sql);
    }
    let native_select = success(&select, 4);
    let native_create = success(&create, 305);
    if !native_create {
        assert_eq!(
            before, after,
            "A legacy feature rejection must not mutate assets"
        );
    }
    let report = json!({"SourceReachedTown":source["ReachedTown"],"SourceC305Success":source["C305Success"],"NativeAuthStatus":status,"NativeC4Success":native_select,"NativeC305Success":native_create,"Initial":initial_native,"Before":before,"After":after,"C4Frames":encoded(&select),"C305Frames":encoded(&create),"SelectTransportError":select_error,"CreateTransportError":create_error});
    let target = std::path::Path::new(&src_path).with_file_name("native-legacy-observed.json");
    std::fs::write(target, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    println!(
        "NATIVE_CARGO_LEGACY_PROBE_OBSERVED sourceTown={} sourceC305={} nativeC4={native_select} nativeC305={native_create} auth={status}",
        source["ReachedTown"], source["C305Success"]
    );
}
