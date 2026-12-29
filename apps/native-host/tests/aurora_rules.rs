use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::AuthService,
    store::{AccountRecord, NativeMysqlConfig},
};
use dof100_native_host::{
    auth::PendingLogins,
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::{
    io,
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    time::Duration,
};

fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
    }
}
fn frame(stream: &mut TcpStream) -> Vec<u8> {
    let mut head = [0; 16];
    stream.read_exact(&mut head).unwrap();
    let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut out = vec![0; size];
    out[..16].copy_from_slice(&head);
    stream.read_exact(&mut out[16..]).unwrap();
    if out[15] == 0 {
        assert_eq!(dof100_wire::checksum(&out[11..]).to_le_bytes(), out[7..11]);
    }
    out
}
fn request(stream: &mut TcpStream, sequence: &mut u16, op: u16, body: &[u8]) {
    let mut bytes = vec![0; 13 + body.len()];
    bytes[0] = 1;
    bytes[1..3].copy_from_slice(&op.to_le_bytes());
    bytes[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    bytes[11..13].copy_from_slice(&sequence.to_le_bytes());
    *sequence = sequence.wrapping_add(1);
    bytes[13..].copy_from_slice(body);
    let checksum = dof100_wire::checksum(&bytes[11..]);
    bytes[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&bytes).unwrap();
}
fn barrier(stream: &mut TcpStream, seq: &mut u16) -> Vec<Vec<u8>> {
    request(stream, seq, 637, &[]);
    let mut out = Vec::new();
    for _ in 0..400 {
        let packet = frame(stream);
        if packet[..3] == [1, 125, 2] {
            return out;
        }
        out.push(packet);
    }
    panic!("missing TCP barrier")
}
fn join(
    addr: std::net::SocketAddr,
    store: Arc<NativeMysqlStore>,
    pending: Arc<PendingLogins>,
    owner: &str,
    mac: &str,
    now: u64,
    index: u8,
) -> (TcpStream, u16) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(&json!({"account":owner,"password":"economy-test-only","mac":mac}))
                .unwrap(),
            now
        )
        .unwrap()
        .status,
        200
    );
    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    frame(&mut stream);
    let mut seq = 0;
    request(
        &mut stream,
        &mut seq,
        585,
        &[&[0u8; 8][..], mac.as_bytes()].concat(),
    );
    request(&mut stream, &mut seq, 8, &[]);
    assert!(
        barrier(&mut stream, &mut seq)
            .iter()
            .any(|f| f[..3] == [0, 2, 0])
    );
    request(&mut stream, &mut seq, 4, &[index, 0]);
    assert!(
        barrier(&mut stream, &mut seq)
            .iter()
            .any(|f| f[..3] == [1, 4, 0] && f[16] == 1)
    );
    (stream, seq)
}
fn seed(sql: &mut Conn, snap: &Value) {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, raw) in snap["Accounts"].as_array().unwrap().iter().enumerate() {
        let a: AccountRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>a.id,"ordinal"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
    }
    for (ordinal, raw) in snap["Characters"].as_array().unwrap().iter().enumerate() {
        let c = row(raw);
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>c.id,"owner"=>&c.account_id,"slot"=>c.slot,"name"=>&c.name,"ordinal"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
    }
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",
        params! {"rev"=>snap["Revision"].as_i64().unwrap(),"globals"=>snap["Globals"].to_string()},
    )
    .unwrap();
    for document in snap["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",
            params! {"key"=>document["Key"].as_str().unwrap(), "revision"=>document["Revision"].as_i64().unwrap(), "payload"=>document["Payload"].to_string()}).unwrap();
    }
}
fn compare(sql: &mut Conn, expected: &Value, tag: &str) {
    let roles: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value")
        .unwrap();
    let roles: Vec<Value> = roles
        .iter()
        .map(|r| serde_json::from_str(r).unwrap())
        .collect();
    let accounts: Vec<Value> = accounts
        .iter()
        .map(|r| serde_json::from_str(r).unwrap())
        .collect();
    for (got, exp) in roles.iter().zip(expected["Characters"].as_array().unwrap()) {
        let got = row(got);
        let exp = row(exp);
        assert_eq!(
            got.state().unwrap(),
            exp.state().unwrap(),
            "{tag}: character state values {} ",
            got.id
        );
        assert_eq!(got, exp, "{tag}: entire raw character StateJson {}", got.id);
    }
    assert_eq!(
        roles.len(),
        expected["Characters"].as_array().unwrap().len()
    );
    assert_eq!(json!(accounts), expected["Accounts"], "{tag}: accounts");
    let (rev, raw): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    assert_eq!(
        rev,
        expected["Revision"].as_i64().unwrap(),
        "{tag}: world revision"
    );
    assert_eq!(
        serde_json::from_str::<Value>(&raw).unwrap(),
        expected["Globals"],
        "{tag}: globals"
    );
    assert_eq!(
        raw,
        expected["Globals"].to_string(),
        "{tag}: globals raw insertion order"
    );
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let documents: Vec<Value> = documents.into_iter().map(|(key, revision, payload)|
        json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&payload).unwrap()})).collect();
    assert_eq!(
        json!(documents),
        expected["Documents"],
        "{tag}: all document revisions and payloads"
    );
}

fn same_frames(actual: &[Vec<u8>], expected: &Value, tag: &str) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "{tag}: frame count");
    for (got, wanted) in actual.iter().zip(expected) {
        let wanted = decode(wanted);
        assert_eq!(&got[..7], &wanted[..7], "{tag}: header");
        assert_eq!(&got[13..], &wanted[13..], "{tag}: full ordered body");
    }
}

#[test]
#[ignore = "actual C1 Source aurora chains and native TCP, explicitly isolated MySQL"]
fn actual_csharp_c1_aurora_moves_tcp() {
    let path = std::env::var("CSHARP_AURORA_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Qualification"].as_array().unwrap().len(), 384);
    let families = source["Network"]["Families"].as_array().unwrap();
    assert_eq!(families.len(), 16);
    assert_eq!(source["Network"]["Steps"], 352);
    assert_eq!(source["Network"]["Commits"], 160);
    assert_eq!(source["Network"]["HeroCommits"], 20);
    let db = std::env::var("RUST_AURORA_DATABASE").unwrap();
    assert!(db.strip_prefix("dnf100_aurora_rust_").is_some_and(
        |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    ));
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let user = std::env::var("RUST_AURORA_SQL_USER").unwrap_or_else(|_| "cn100_audit".into());
    assert!(
        user == "cn100_audit"
            || user
                .strip_prefix("cn100_aurora_")
                .is_some_and(|suffix| suffix.len() == 12
                    && suffix
                        .bytes()
                        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
    );
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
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
            .db_name(Some(db))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    let mut commits = 0;
    let mut hero_commits = 0;
    for (job, family) in families.iter().enumerate() {
        assert_eq!(family["Job"], job);
        seed(&mut sql, &family["Initial"]);
        let now = family["Now"].as_u64().unwrap() * 1000;
        let pending = Arc::new(PendingLogins::default());
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let game = NativeGameServer::start_with_clock(
            listener,
            store.clone(),
            pending.clone(),
            NativeGameConfig {
                public_address: Ipv4Addr::LOCALHOST,
                relay_port: 20181,
                roster_slots: 50,
            },
            Arc::new(Clock(now)),
        )
        .unwrap();
        let (mut socket, mut sequence) = join(
            address,
            store.clone(),
            pending,
            family["Owner"].as_str().unwrap(),
            "aabbccddee62",
            now,
            0,
        );
        compare(&mut sql, &family["Selected"], "initial real C4");
        let steps = family["Steps"].as_array().unwrap();
        assert_eq!(steps.len(), 22);
        for step in steps {
            let name = step["Name"].as_str().unwrap();
            let saved = step["Saved"].as_bool().unwrap();
            let hero = step["HeroChanged"].as_bool().unwrap();
            if saved {
                assert_eq!(
                    step["CoreRevision"].as_i64().unwrap(),
                    step["Before"]["Revision"].as_i64().unwrap() + 1
                );
                assert_eq!(step["CoreAfter"]["Revision"], step["CoreRevision"]);
                assert_eq!(
                    step["After"]["Revision"].as_i64().unwrap(),
                    step["CoreRevision"].as_i64().unwrap() + i64::from(hero)
                );
            } else {
                assert!(step["CoreRevision"].is_null() && step["CoreAfter"].is_null());
                assert!(!hero);
            }
            if name == "remove-after-relog" {
                compare(&mut sql, &family["BeforeRelog"], "before C7");
                request(&mut socket, &mut sequence, 7, &[]);
                assert!(
                    barrier(&mut socket, &mut sequence)
                        .iter()
                        .any(|frame| frame[..3] == [1, 7, 0])
                );
                request(&mut socket, &mut sequence, 4, &[0, 0]);
                let relog = barrier(&mut socket, &mut sequence);
                assert!(
                    relog
                        .iter()
                        .any(|frame| frame[..3] == [1, 4, 0] && frame[16] == 1)
                );
                // Full C4 includes unrelated source random/session packets. Its
                // persisted physical authority and all aura bag/worn packets
                // are compared without deriving input from any output.
                let containers = |frames: &[Vec<u8>]| {
                    frames
                        .iter()
                        .filter(|frame| {
                            frame.len() > 16 && frame[..3] == [0, 13, 0] && frame[16] == 1
                        })
                        .cloned()
                        .collect::<Vec<_>>()
                };
                let wanted = family["Relog"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .collect::<Vec<_>>();
                let wanted: Vec<Value> = containers(&wanted)
                    .iter()
                    .map(|frame| json!(STANDARD.encode(frame)))
                    .collect();
                same_frames(
                    &containers(&relog),
                    &json!(wanted),
                    "reselect aura inventory",
                );
                compare(&mut sql, &family["AfterRelog"], "after real C7/C4");
            }
            compare(&mut sql, &step["Before"], name);
            let fault = step["SqlFault"].as_bool().unwrap();
            if fault {
                sql.query_drop("CREATE TRIGGER aurora_move_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated aurora failure'").unwrap();
            }
            request(&mut socket, &mut sequence, 19, &decode(&step["Body"]));
            let actual = barrier(&mut socket, &mut sequence);
            if fault {
                sql.query_drop("DROP TRIGGER aurora_move_fault").unwrap();
            }
            same_frames(&actual, &step["Frames"], name);
            assert_eq!(
                actual
                    .iter()
                    .filter(|frame| frame[..3] == [0, 88, 7])
                    .count(),
                usize::from(hero)
            );
            assert_eq!(
                actual
                    .iter()
                    .filter(|frame| frame[..3] == [0, 87, 7])
                    .count(),
                usize::from(hero)
            );
            compare(&mut sql, &step["After"], name);
            commits += usize::from(saved);
            hero_commits += usize::from(hero);
        }
        request(&mut socket, &mut sequence, 7, &[]);
        barrier(&mut socket, &mut sequence);
        compare(&mut sql, &family["Final"], "final C7");
        drop(socket);
        game.stop();
    }
    assert_eq!(commits, 160);
    assert_eq!(hero_commits, 20);
    println!("\nNATIVE_C1_AURORA_MOVES_TCP_PASS families=16 steps=352 commits=160");
}
