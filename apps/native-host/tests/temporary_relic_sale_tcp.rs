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
fn barrier(stream: &mut TcpStream, selected: bool, discard_setup_frames: bool) {
    client(stream, 637, &[]);
    loop {
        let packet = frame(stream).expect("actual read-only C637 completion barrier");
        if packet[0] == 1 && u16::from_le_bytes(packet[1..3].try_into().unwrap()) == 637 {
            let expected: &[u8] = if selected { &[0, 1, 0] } else { &[1, 0] };
            assert_eq!(&packet[16..], expected, "source C637 selected/roster ACK");
            break;
        }
        assert!(
            discard_setup_frames,
            "extra packet before the command completion barrier"
        );
    }
    silence(stream);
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
fn checkpoint(sql: &mut Conn, expected: &Value) {
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    assert_eq!(revision, expected["Revision"].as_i64().unwrap());
    assert_eq!(
        serde_json::from_str::<Value>(&globals).unwrap(),
        expected["Globals"]
    );
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    assert_eq!(rows.len(), expected["Rows"].as_array().unwrap().len());
    for (actual, expected) in rows.into_iter().zip(expected["Rows"].as_array().unwrap()) {
        let mut actual: CharacterRecord = serde_json::from_str(&actual).unwrap();
        let expected: CharacterRecord = serde_json::from_value(expected.clone()).unwrap();
        assert_eq!(
            actual.state().unwrap(),
            expected.state().unwrap(),
            "complete physical state"
        );
        actual.state_json = expected.state_json.clone();
        assert_eq!(actual, expected, "complete role metadata");
    }
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value")
        .unwrap();
    assert_eq!(
        accounts
            .into_iter()
            .map(|raw| serde_json::from_str::<Value>(&raw).unwrap())
            .collect::<Vec<_>>(),
        *expected["Accounts"].as_array().unwrap()
    );
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    assert_eq!(
        documents.len(),
        expected["Documents"].as_array().unwrap().len()
    );
    for ((key, revision, payload), expected) in documents
        .into_iter()
        .zip(expected["Documents"].as_array().unwrap())
    {
        assert_eq!(key, expected["Key"].as_str().unwrap());
        assert_eq!(revision, expected["Revision"].as_i64().unwrap());
        assert_eq!(
            serde_json::from_str::<Value>(&payload).unwrap(),
            expected["Payload"]
        );
    }
}

fn external(store: &NativeMysqlStore, owner: &str, step: &Value) {
    let before = store.account_snapshot(owner).unwrap();
    let mut row = before
        .characters
        .iter()
        .find(|row| u64::from(row.id) == step["Character"].as_u64().unwrap())
        .unwrap()
        .clone();
    let mut globals = before.globals.clone();
    let mut state = row.state().unwrap();
    match step["Kind"].as_str().unwrap() {
        "sibling" => {
            assert_eq!(row.slot, 1);
            state["inventory"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!([70, 6002, 7]));
            row.level = 60;
            row.state_json = state.to_string();
        }
        "fixed" => {
            let delta = step["Delta"].as_i64().unwrap();
            assert!(matches!(delta, -1 | 1));
            let pool = &mut globals["AccountFixedMaterials"][owner];
            pool["Counts"][0] = serde_json::json!(pool["Counts"][0].as_i64().unwrap() + delta);
            pool["Revision"] = serde_json::json!(pool["Revision"].as_i64().unwrap() + 1);
        }
        "gold" => {
            assert_eq!(step["Delta"], 1);
            state["gold"] = serde_json::json!(state["gold"].as_i64().unwrap() + 1);
            row.state_json = state.to_string();
        }
        _ => panic!("unknown isolated external operation"),
    }
    store
        .save_native_world_stage(&before, &row, &globals, true)
        .unwrap();
}

#[path = "support/entry_frame.rs"]
mod entry_frame;
#[test]
#[ignore = "actual fd72 clone visual full login/C19/C4/7 packets and isolated persistence"]
fn actual_fd72_temporary_relic_sale_full_login_fresh_reads_and_reselect_tcp() {
    let raw = std::fs::read(std::env::var("CSHARP_RELIC_SALE_NETWORK_JSON").unwrap()).unwrap();
    assert!(raw.len() <= 67_108_864);
    let source: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let fixture = &source;
    assert_eq!(fixture["Cases"].as_array().unwrap().len(), 15);
    let owner = std::env::var("RUST_RELIC_SALE_ACCOUNT").unwrap() + "_tcp";
    assert_eq!(fixture["Owner"], owner);
    let database = std::env::var("RUST_RELIC_SALE_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_relicfd72_rust_")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_RELIC_SALE_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let login_password = std::env::var("RUST_RELIC_SALE_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_RELIC_SALE_MAC").unwrap();
    assert!(
        user.starts_with("cn100_audit_")
            && password.len() == 48
            && login_password.len() == 48
            && mac.len() == 12
    );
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
    let options = OptsBuilder::new()
        .ip_or_hostname(Some("127.0.0.1"))
        .tcp_port(33360)
        .prefer_socket(false)
        .db_name(Some(database))
        .user(Some(user))
        .pass(Some(password));
    let mut sql = Conn::new(options.clone()).unwrap();
    install(&mut sql, &fixture["Initial"]);
    let now = fixture["InitialNowMillis"].as_u64().unwrap();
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
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
        Arc::new(observed_arad::ObservedArad::new(&owner, &fixture["EntryEntropy"]).unwrap()),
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
        &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
    );
    client(&mut stream, 8, &[]);
    barrier(&mut stream, false, true);
    checkpoint(&mut sql, &fixture["AfterRoster"]);
    let mut frames = 0;
    let mut sales = 0;
    let mut successes = 0;
    for case in fixture["Cases"].as_array().unwrap() {
        let name = case["Name"].as_str().unwrap();
        println!("TEMPORARY_RELIC_SALE_TCP_CASE {name}");
        clock
            .now
            .store(case["NowMillis"].as_u64().unwrap(), Ordering::SeqCst);
        checkpoint(&mut sql, &case["BeforeExternal"]);
        for step in case["ExternalSteps"].as_array().unwrap() {
            external(&store, &owner, step);
            checkpoint(&mut sql, &step["After"]);
        }
        checkpoint(&mut sql, &case["Before"]);
        if case["Name"] == "stale-raw-fresh-sale" {
            assert_eq!(case["RawMatchesCurrent"], false);
            assert_eq!(case["Success"], true);
        }
        if case["Name"] == "same-value-hidden-fresh-sale" {
            assert_eq!(case["RawMatchesCurrent"], true);
            assert_ne!(case["SelectedFixedRevision"], case["CurrentFixedRevision"]);
            assert_eq!(case["Success"], true);
        }
        let opcode = case["Opcode"].as_u64().unwrap() as u16;
        client(&mut stream, opcode, &bytes(&case["Body"]));
        for (index, expected) in case["Frames"].as_array().unwrap().iter().enumerate() {
            entry_frame::compare_entry_frame(
                frame(&mut stream).unwrap(),
                bytes(expected),
                &format!("{name}/{index}"),
            );
            frames += 1;
        }
        barrier(&mut stream, !case["SelectedAfter"].is_null(), false);
        checkpoint(&mut sql, &case["After"]);
        if let Some(success) = case["Success"].as_bool() {
            sales += 1;
            successes += usize::from(success);
            if !success {
                assert_eq!(
                    case["Before"], case["After"],
                    "rejected request must preserve complete persistence"
                );
            }
            assert_eq!(
                case["CacheBefore"], case["CacheAfter"],
                "actual ordinary sale retains every cached row/header/hidden token"
            );
        }
    }
    assert_eq!(sales, 9);
    assert_eq!(successes, 4);
    assert_eq!(frames, fixture["Frames"].as_u64().unwrap() as usize);
    let final_snapshot = store.account_snapshot(&owner).unwrap();
    for row in &final_snapshot.characters {
        assert_eq!(
            row.state().unwrap()["unknown_relic_state"]["keep+"],
            serde_json::json!([7, "售价<&", true])
        );
    }
    drop(stream);
    server.stop();
    checkpoint(&mut sql, &fixture["AfterClose"]);
    println!(
        "NATIVE_TEMPORARY_RELIC_SALE_FD72_TCP_PASS commands=15 sales=9 success=4 frames={frames}"
    );
}
