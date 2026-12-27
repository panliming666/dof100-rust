use super::*;
use crate::{
    auth::AuthService,
    store::{AccountRecord, NativeMysqlConfig},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::io::{Read, Write};

fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
struct Clock(std::sync::atomic::AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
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
    mac: &str,
    now: u64,
    index: u8,
) -> (TcpStream, u16) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":"ron_shop_owner","password":"economy-test-only","mac":mac})
            )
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
}
fn compare_packets(actual: &[crate::town_entry::EntryPacket], expected: &Value, tag: &str) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len(), "{tag}: frames");
    for (got, exp) in actual.iter().zip(expected) {
        let exp = decode(exp);
        let frame = dof100_wire::encode_native_server_packet(
            MessageKey {
                class: got.class,
                opcode: got.opcode,
            },
            u16::from_le_bytes(exp[11..13].try_into().unwrap()),
            &got.body,
            got.compressed,
        )
        .unwrap();
        assert_eq!(frame, exp, "{tag}: Ron C21/N14/N561 exact source frame");
    }
}

fn actual_packets(actual: &[Vec<u8>], expected: &Value, name: &str) {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        actual.len(),
        expected.len(),
        "{name}: number of frames actual={:?} source={:?}",
        actual
            .iter()
            .map(|f| (f[0], u16::from_le_bytes([f[1], f[2]])))
            .collect::<Vec<_>>(),
        expected
            .iter()
            .map(|v| {
                let f = decode(v);
                (f[0], u16::from_le_bytes([f[1], f[2]]))
            })
            .collect::<Vec<_>>()
    );
    for (got, exp) in actual.iter().zip(expected) {
        let exp = decode(exp);
        assert_eq!(&got[..7], &exp[..7], "{name}: header");
        assert_eq!(&got[13..], &exp[13..], "{name}: body");
    }
}
fn physical(sql: &mut Conn) -> (Vec<String>, Vec<String>, (i64, String)) {
    (
        sql.query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
            .unwrap(),
        sql.query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value")
            .unwrap(),
        sql.query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
            .unwrap()
            .unwrap(),
    )
}
fn documents(sql: &mut Conn) -> Vec<String> {
    sql.query("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key").unwrap()
}
fn rows(sql: &mut Conn) -> Vec<CharacterRecord> {
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    rows.iter()
        .map(|r| serde_json::from_str(r).unwrap())
        .collect()
}

fn held(row: &CharacterRecord, item: i64) -> i64 {
    row.state().unwrap()["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r[1] == item)
        .map(|r| r[2].as_i64().unwrap())
        .sum()
}
fn used(row: &CharacterRecord) -> i64 {
    row.state().unwrap()["gathering_ron_490012794"]
        .as_i64()
        .unwrap_or(0)
}
#[test]
#[ignore = "pinned original Gathering Ron source and isolated actual MySQL/TCP, Actions only"]
fn actual_csharp_gathering_ron_tcp() {
    use crate::terranium_sale::Context;
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("GATHERING_RON_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(
        source["Hashes"],
        json!([
            "aa0b7e29ccd5feeab47c5ffd5cd640052083b6104d58c6da7e52a27a17d2c333",
            "1d01f51dd195939a93a9b53e319e25dbe36ed3a2bba312f88df450b04615df04"
        ])
    );
    assert_eq!(source["Commits"], 27);
    assert_eq!(source["SendFaults"], 4);
    assert_eq!(source["TcpCommits"], 7);
    let db = std::env::var("RUST_GATHERING_RON_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_gathering_ron_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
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
            .db_name(Some(db))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 55);
    let mut commits = 0;
    let mut send_faults = 0;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        seed(&mut sql, &case["Before"]);
        let docs = documents(&mut sql);
        let original = physical(&mut sql);
        let selected = case["Selected"].as_object().map(|_| row(&case["Selected"]));
        let owner = case["Authed"].as_bool().unwrap();
        let runtime = crate::room_loading::RoomRuntime {
            phase: case["Phase"].as_str().unwrap().into(),
            town: case["Town"].as_u64().unwrap() as u32,
            area: case["Area"].as_u64().unwrap() as u32,
            x: case["X"].as_i64().unwrap() as i32,
            y: case["Y"].as_i64().unwrap() as i32,
            ..Default::default()
        };
        let now = case["Now"].as_i64().unwrap();
        let context = Context {
            selected: selected.as_ref(),
            owner,
            runtime: &runtime,
            window: None,
            now,
        };
        let fault = case["SaveFault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER ron_shop_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated Ron source-compatible failure'").unwrap();
        }
        let outcome = crate::gathering_ron::execute(
            &store,
            &context,
            &decode(&case["Body"]),
            case["SelectedFixedRevision"].as_i64(),
        );
        if fault {
            sql.query_drop("DROP TRIGGER ron_shop_fault").unwrap();
        }
        let outcome = outcome.unwrap_or_else(|e| panic!("{name}: execute {e:?}"));
        let committed = case["Committed"].as_bool().unwrap();
        assert_eq!(outcome.saved.is_some(), committed, "{name}: save");
        commits += usize::from(committed);
        let mut packets = Vec::new();
        let mut attempts = 0;
        let fail = case["FailAfter"].as_i64().unwrap();
        let published = crate::gathering_ron::publish(outcome, now, |p| {
            let at = attempts;
            attempts += 1;
            if at == fail {
                return Err(StoreError::Unavailable);
            }
            packets.push(p);
            Ok(())
        });
        assert_eq!(published.is_err(), fail >= 0, "{name}: send fault");
        if fail >= 0 {
            send_faults += 1;
            assert_eq!(attempts, fail + 1, "{name}");
        }
        compare_packets(&packets, &case["Frames"], name);
        compare(&mut sql, &case["After"], name);
        assert_eq!(documents(&mut sql), docs, "{name}: document writes");
        if !committed {
            assert_eq!(physical(&mut sql), original, "{name}: zero write");
        }
    }
    assert_eq!((commits, send_faults), (27, 4));
    eprintln!("Ron direct source physical and frames complete");
    seed(&mut sql, &source["TcpInitial"]);
    let now = source["TcpNow"].as_u64().unwrap() * 1000;
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(Clock(std::sync::atomic::AtomicU64::new(now))),
    )
    .unwrap();
    let (mut stream, mut seq) = join(addr, store.clone(), pending, "aabbccddee71", now, 0);
    eprintln!("Ron actual C4 accepted");
    assert!(!game.test_services.town_resume.contains_public_region(62, 0));
    let steps = source["Tcp"].as_array().unwrap();
    assert_eq!(steps.len(), 20);
    assert_eq!(source["TransientNoWrites"], 5);
    assert_eq!(source["Restores"], 3);
    assert_eq!(source["PublicWrites"], 2);
    assert_eq!(source["PublicNoWrite"], 1);
    let mut tcp_commits = 0;
    let mut transient = 0;
    let mut restores = 0;
    let mut public_writes = 0;
    let mut public_no_write = 0;
    for (index, step) in steps.iter().enumerate() {
        let code = step["Opcode"].as_u64().unwrap() as u16;
        let body = decode(&step["Body"]);
        let kind = step["Kind"].as_str().unwrap();
        let label = format!("Ron TCP {index} C{code} {kind}");
        eprintln!("{label}");
        if kind == "relog-restore" {
            request(&mut stream, &mut seq, 7, &[]);
            barrier(&mut stream, &mut seq);
            request(&mut stream, &mut seq, 4, &[0, 0]);
            assert!(
                barrier(&mut stream, &mut seq)
                    .iter()
                    .any(|f| f[..3] == [1, 4, 0] && f[16] == 1),
                "{label}"
            );
        }
        actual_packets(&barrier(&mut stream, &mut seq), &step["Pending"], &label);
        let prior = physical(&mut sql);
        let docs = documents(&mut sql);
        request(&mut stream, &mut seq, code, &body);
        let frames = barrier(&mut stream, &mut seq);
        match kind {
            "move" | "walk" => {
                actual_packets(&frames, &step["Frames"], &label);
                assert_eq!(
                    physical(&mut sql),
                    prior,
                    "{label}: transient town is not saved"
                );
                compare(&mut sql, &step["After"], &label);
                transient += 1;
            }
            "restore" | "relog-restore" => {
                actual_packets(&frames, &step["Frames"], &label);
                compare(&mut sql, &step["After"], &label);
                let after = physical(&mut sql);
                if after.2.0 == prior.2.0 + 1 {
                    public_writes += 1;
                } else {
                    assert_eq!(after, prior, "{label}: unchanged original public exit");
                    public_no_write += 1;
                }
                restores += 1;
            }
            "switch" => {
                let actual: Vec<_> = frames
                    .iter()
                    .filter(|f| f[..3] == [1, 4, 0])
                    .cloned()
                    .collect();
                let expected = Value::Array(
                    step["Frames"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|f| decode(f)[..3] == [1, 4, 0])
                        .cloned()
                        .collect(),
                );
                assert_eq!(actual.len(), 1, "{label}");
                assert_eq!(actual[0][16], 1, "{label}");
                actual_packets(&actual, &expected, &label);
            }
            _ => {
                actual_packets(&frames, &step["Frames"], &label);
                let after = physical(&mut sql);
                if kind == "commit" {
                    tcp_commits += 1;
                    assert_eq!(after.2.0, prior.2.0 + 1, "{label}");
                } else {
                    assert_eq!(after, prior, "{label}: zero write");
                }
                compare(&mut sql, &step["After"], &label);
            }
        }
        assert_eq!(documents(&mut sql), docs, "{label}: documents");
    }
    assert_eq!(
        (
            tcp_commits,
            transient,
            restores,
            public_writes,
            public_no_write
        ),
        (7, 5, 3, 2, 1)
    );
    let roles = rows(&mut sql);
    assert_eq!(
        (
            used(&roles[0]),
            held(&roles[0], 10309367),
            held(&roles[0], 490012794),
            held(&roles[0], 490012797)
        ),
        (40, 928, 6, 5)
    );
    assert_eq!(
        (
            used(&roles[1]),
            held(&roles[1], 10309367),
            held(&roles[1], 490012794),
            held(&roles[1], 490012797)
        ),
        (40, 1000, 5, 3)
    );
    for role in &roles {
        let state = role.state().unwrap();
        assert_eq!(state["last_public_town"]["Town"], 54);
        assert_eq!(state["last_public_town"]["Area"], 1);
    }
    drop(stream);
    game.stop();
    println!(
        "NATIVE_GATHERING_RON_PASS cases=55 commits=27 sendFaults=4 tcp=20 tcpCommits=7 transient=5 restores=3 publicWrites=2 publicNoWrite=1"
    );
}
