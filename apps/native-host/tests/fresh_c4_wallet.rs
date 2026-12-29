use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::store::{
    AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError,
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::sync::Arc;
fn source() -> Value {
    let bytes = std::fs::read(std::env::var("CSHARP_FRESH_C4_WALLET_JSON").unwrap()).unwrap();
    assert!(bytes.len() <= 67_108_864);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    source
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn snapshot(value: &Value) -> Value {
    serde_json::from_str(value.as_str().unwrap()).unwrap()
}
fn seed(sql: &mut Conn, input: &Value) {
    let input = snapshot(input);
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, raw) in input["Accounts"].as_array().unwrap().iter().enumerate() {
        let record: AccountRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>&record.id,"ordinal"=>ordinal,"row"=>raw.as_str().unwrap()}).unwrap();
    }
    for (ordinal, raw) in input["Characters"].as_array().unwrap().iter().enumerate() {
        let record: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>record.id,"owner"=>&record.account_id,"slot"=>record.slot,"name"=>&record.name,"ordinal"=>ordinal,"row"=>raw.as_str().unwrap()}).unwrap();
    }
    for raw in input["Documents"].as_array().unwrap() {
        let parts: Vec<_> = raw.as_str().unwrap().splitn(3, ':').collect();
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>parts[0],"revision"=>parts[1].parse::<i64>().unwrap(),"payload"=>parts[2]}).unwrap();
    }
    let (revision, globals) = input["World"][0].as_str().unwrap().split_once(':').unwrap();
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>revision.parse::<i64>().unwrap(),"globals"=>globals},
    )
    .unwrap();
}
fn same_row(actual: &CharacterRecord, expected: &CharacterRecord) {
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    assert_eq!(
        actual.state_json, expected.state_json,
        "exact physical and selected source raw strings"
    );
    let mut actual = actual.clone();
    let mut expected = expected.clone();
    actual.state_json.clear();
    expected.state_json.clear();
    assert_eq!(actual, expected);
}
fn physical(sql: &mut Conn) -> Value {
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let world: Vec<String> = sql
        .query("SELECT CONCAT(revision,':',globals_json) FROM cn100_world")
        .unwrap();
    let docs: Vec<String> = sql.query("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key").unwrap();
    serde_json::json!({"Accounts":accounts,"Characters":rows,"World":world,"Documents":docs})
}
fn check_physical(sql: &mut Conn, expected: &Value) {
    let expected = snapshot(expected);
    let actual = physical(sql);
    assert_eq!(actual["Accounts"], expected["Accounts"]);
    assert_eq!(actual["Documents"], expected["Documents"]);
    let rows = actual["Characters"].as_array().unwrap();
    let originals = expected["Characters"].as_array().unwrap();
    assert_eq!(rows.len(), originals.len());
    for (actual, expected) in rows.iter().zip(originals) {
        same_row(
            &serde_json::from_str(actual.as_str().unwrap()).unwrap(),
            &serde_json::from_str(expected.as_str().unwrap()).unwrap(),
        );
    }
    let (rev, raw) = actual["World"][0]
        .as_str()
        .unwrap()
        .split_once(':')
        .unwrap();
    let (original_rev, original) = expected["World"][0]
        .as_str()
        .unwrap()
        .split_once(':')
        .unwrap();
    assert_eq!(rev, original_rev);
    let observed: Value = serde_json::from_str(raw).unwrap();
    let original: Value = serde_json::from_str(original).unwrap();
    if observed != original {
        for key in observed
            .as_object()
            .unwrap()
            .keys()
            .chain(original.as_object().unwrap().keys())
            .collect::<std::collections::BTreeSet<_>>()
        {
            if observed.get(key) != original.get(key) {
                eprintln!("FRESH_C4_WALLET_WORLD_DIFF field={key}");
                if let (Some(a), Some(b)) = (
                    observed.get(key).and_then(Value::as_object),
                    original.get(key).and_then(Value::as_object),
                ) {
                    for (actor, record) in a {
                        if let (Some(a), Some(b)) =
                            (record.as_object(), b.get(actor).and_then(Value::as_object))
                        {
                            for field in a
                                .keys()
                                .chain(b.keys())
                                .collect::<std::collections::BTreeSet<_>>()
                            {
                                if a.get(field) != b.get(field) {
                                    let equivalent =
                                        a.get(field)
                                            .and_then(Value::as_str)
                                            .and_then(|v| serde_json::from_str::<Value>(v).ok())
                                            .zip(b.get(field).and_then(Value::as_str).and_then(
                                                |v| serde_json::from_str::<Value>(v).ok(),
                                            ))
                                            .is_some_and(|(a, b)| a == b);
                                    eprintln!(
                                        "FRESH_C4_WALLET_WORLD_DETAIL field={key}.{field} json-value-equivalent={equivalent}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(observed, original);
}

use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
#[path = "support/observed_arad.rs"]
mod observed_arad;
struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn client(stream: &mut TcpStream, op: u16, body: &[u8]) {
    let mut packet = vec![0; 13];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&op.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet.extend(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn frame(stream: &mut TcpStream) -> Vec<u8> {
    let mut head = [0; 16];
    stream.read_exact(&mut head).unwrap();
    let len = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&len));
    let mut out = vec![0; len];
    out[..16].copy_from_slice(&head);
    stream.read_exact(&mut out[16..]).unwrap();
    if out[15] == 1 {
        // Native compressed notifications use the original integrity sentinel.
        assert_eq!(out[0], 0);
        assert_eq!(&out[7..11], &1u32.to_le_bytes());
        assert_eq!(&out[11..15], &[0; 4]);
    } else {
        assert_eq!(dof100_wire::checksum(&out[11..]).to_le_bytes(), out[7..11]);
    }
    out
}
fn barrier(stream: &mut TcpStream, selected: bool, discard: bool) -> Vec<Vec<u8>> {
    client(stream, 637, &[]);
    let mut frames = Vec::new();
    loop {
        let p = frame(stream);
        if p[0] == 1 && u16::from_le_bytes(p[1..3].try_into().unwrap()) == 637 {
            assert_eq!(
                &p[16..],
                if selected {
                    &[0, 1, 0][..]
                } else {
                    &[1, 0][..]
                }
            );
            break;
        }
        assert!(
            discard,
            "unexpected command suffix before real C637 barrier"
        );
        frames.push(p);
    }
    stream
        .set_read_timeout(Some(Duration::from_millis(250)))
        .unwrap();
    let mut b = [0];
    let err = stream.read(&mut b).unwrap_err();
    assert!(matches!(
        err.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    ));
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frames
}
fn compare(actual: &[u8], original: &Value) {
    let expected = decode(original);
    if expected[0] == 0 && expected[1..3] == 1u16.to_le_bytes() {
        assert_eq!(&actual[..7], &expected[..7]);
        assert_eq!(&actual[13..16], &expected[13..16]);
        let decode_body = |raw: &[u8]| {
            raw[16..]
                .iter()
                .map(|v| v.rotate_right(2) ^ 0xb5)
                .collect::<Vec<_>>()
        };
        let mut a = decode_body(actual);
        let b = decode_body(&expected);
        assert_eq!(a.len(), 28);
        assert_eq!(b.len(), 28);
        let seconds = |body: &[u8]| {
            assert!(body[13..17].iter().all(|v| v & 0x80 != 0));
            assert!(body[17] < 0x80);
            body[13..18]
                .iter()
                .enumerate()
                .fold(0u32, |value, (index, v)| {
                    value | u32::from(v & 0x7f) << (7 * index)
                })
        };
        assert!(
            seconds(&a).abs_diff(seconds(&b)) <= 3,
            "original live channel timestamp"
        );
        a[13..18].copy_from_slice(&b[13..18]);
        assert_eq!(a, b, "all channel fields, with bounded live timestamp");
        return;
    }
    if expected[15] == 1 {
        assert_eq!(&actual[..3], &expected[..3]);
        assert_eq!(&actual[7..16], &expected[7..16]);
        let unpack = |raw: &[u8]| {
            let mut decoder = flate2::read::ZlibDecoder::new(&raw[16..]);
            let mut plain = Vec::new();
            decoder
                .by_ref()
                .take(1_048_577)
                .read_to_end(&mut plain)
                .unwrap();
            assert!(plain.len() <= 1_048_576);
            assert_eq!(decoder.total_in() as usize, raw.len() - 16);
            plain
        };
        assert_eq!(
            unpack(actual),
            unpack(&expected),
            "complete original inflated notification body"
        );
        return;
    }
    assert_eq!(&actual[..7], &expected[..7]);
    assert_eq!(&actual[13..], &expected[13..]);
}

#[test]
#[ignore = "fd72 original new-account full C4 and first SaveFile missing wallet; isolated MySQL"]
fn actual_fd72_fresh_c4_missing_wallet() {
    let source = source();
    let owner = std::env::var("RUST_FRESH_C4_WALLET_ACCOUNT").unwrap();
    let login_password = std::env::var("RUST_FRESH_C4_WALLET_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_FRESH_C4_WALLET_MAC").unwrap();
    assert!(login_password.len() == 32 && mac.len() == 12);
    let name = std::env::var("RUST_FRESH_C4_WALLET_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_fresh_c4_wallet_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_FRESH_C4_WALLET_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &name,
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
            .db_name(Some(name))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source["EntryInput"]);
    let now = source["EntryMillis"].as_u64().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(now)));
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
        Arc::new(observed_arad::ObservedArad::new(&owner, &source["EntryEntropy"]).unwrap()),
    )
    .unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frame(&mut stream);
    client(
        &mut stream,
        585,
        &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
    );
    client(&mut stream, 8, &[]);
    barrier(&mut stream, false, true);
    check_physical(&mut sql, &source["AfterRoster"]);
    sql.query_drop("CREATE TABLE cn100_fresh_c4_observer (ordinal BIGINT AUTO_INCREMENT PRIMARY KEY,world_revision BIGINT NOT NULL,wallet_present BOOL NOT NULL,login_recorded BOOL NOT NULL,challenge_recorded BOOL NOT NULL,arad_recorded BOOL NOT NULL) ENGINE=MEMORY").unwrap();
    sql.query_drop("CREATE TRIGGER cn100_fresh_c4_observe AFTER UPDATE ON cn100_world FOR EACH ROW INSERT INTO cn100_fresh_c4_observer(world_revision,wallet_present,login_recorded,challenge_recorded,arad_recorded) VALUES (NEW.revision,JSON_EXTRACT(NEW.globals_json,'$.AccountCera.bag_protection') IS NOT NULL,COALESCE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.bag_protection.LoginDay')>=0,FALSE),COALESCE(LENGTH(JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.bag_protection.ChallengeState')))>0,FALSE),COALESCE(LENGTH(JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.bag_protection.AradState')))>0,FALSE))").unwrap();
    let before = store.account_snapshot(&owner).unwrap();
    let current = before
        .characters
        .iter()
        .find(|row| row.slot == 0)
        .unwrap()
        .clone();
    let mut changed = current.clone();
    let mut state = changed.state().unwrap();
    state["cera"] = serde_json::json!(1);
    changed.state_json = state.to_string();
    assert!(matches!(
        store.save_native_world_no_cera_delta_stage(&before, &changed, &before.globals, true),
        Err(StoreError::InvalidRecord)
    ));
    let mut edited = before.globals.clone();
    edited["AccountCera"][&owner] = serde_json::json!(0);
    assert!(matches!(
        store.save_native_world_no_cera_delta_stage(&before, &current, &edited, true),
        Err(StoreError::InvalidRecord)
    ));
    let mut foreign = current.clone();
    foreign.account_id.push_str("_foreign");
    assert!(matches!(
        store.save_native_world_no_cera_delta_stage(&before, &foreign, &before.globals, true),
        Err(StoreError::InvalidRecord)
    ));
    sql.query_drop("CREATE TRIGGER cn100_fresh_wallet_reject BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated fresh wallet rollback'").unwrap();
    let noop = store
        .save_native_world_no_cera_delta_stage(&before, &current, &before.globals, false)
        .unwrap();
    assert_eq!(noop.snapshot.revision, before.revision);
    assert_eq!(noop.snapshot.globals, before.globals);
    let mut attempted = before.globals.clone();
    attempted["AdventureAccounts"][&owner] =
        dof100_native_host::adventure_account::note_login(None, (now / 1000) as i64).unwrap();
    assert!(matches!(
        store.save_native_world_no_cera_delta_stage(&before, &current, &attempted, true),
        Err(StoreError::Unavailable)
    ));
    check_physical(&mut sql, &source["AfterRoster"]);
    sql.query_drop("DROP TRIGGER cn100_fresh_wallet_reject")
        .unwrap();
    client(&mut stream, 4, &[0, 0]);
    let initial_frames = barrier(&mut stream, true, true);
    let originals = source["EntryFrames"].as_array().unwrap();
    assert_eq!(originals.len(), 117);
    assert_eq!(
        initial_frames.len(),
        originals.len(),
        "complete first C4 frame count"
    );
    for (index, (actual, original)) in initial_frames.iter().zip(originals).enumerate() {
        eprintln!(
            "FRESH_C4_WALLET_INITIAL_C4_FRAME index={index} opcode={}",
            u16::from_le_bytes(actual[1..3].try_into().unwrap())
        );
        compare(actual, original);
    }
    let writes:Vec<(i64,bool,bool,bool,bool)>=sql.query("SELECT world_revision,wallet_present,login_recorded,challenge_recorded,arad_recorded FROM cn100_fresh_c4_observer ORDER BY ordinal").unwrap();
    let original_writes = source["EntrySaveAudit"].as_array().unwrap();
    assert_eq!(writes.len(), 3);
    assert_eq!(original_writes.len(), 3);
    for ((revision, wallet, login, challenge, arad), original) in writes.iter().zip(original_writes)
    {
        assert_eq!(*revision, original["Revision"].as_i64().unwrap());
        assert_eq!(*wallet, original["WalletPresent"].as_bool().unwrap());
        assert_eq!(*login, original["LoginRecorded"].as_bool().unwrap());
        assert_eq!(*challenge, original["ChallengeRecorded"].as_bool().unwrap());
        assert_eq!(*arad, original["AradRecorded"].as_bool().unwrap());
    }
    sql.query_drop("DROP TRIGGER cn100_fresh_c4_observe")
        .unwrap();
    check_physical(&mut sql, &source["AfterEntry"]);
    assert_eq!(source["EntryFrames"].as_array().unwrap().len(), 117);
    drop(stream);
    server.stop();
    check_physical(&mut sql, &source["AfterEntry"]);
    println!(
        "\nNATIVE_FRESH_C4_WALLET_PASS frames=117 saves=3 source-first-wallet=true no-op=1 denied=3 rollback=1"
    );
}
