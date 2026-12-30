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
fn idle_frames(stream: &mut TcpStream) -> Vec<Vec<u8>> {
    stream
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    let mut packets = Vec::new();
    loop {
        let mut h = [0; 16];
        match stream.read_exact(&mut h) {
            Ok(()) => {
                let size = u32::from_le_bytes(h[3..7].try_into().unwrap()) as usize;
                assert!((16..=1_048_576).contains(&size));
                let mut row = vec![0; size];
                row[..16].copy_from_slice(&h);
                stream.read_exact(&mut row[16..]).unwrap();
                if row[15] == 0 {
                    assert_eq!(dof100_wire::checksum(&row[11..]).to_le_bytes(), row[7..11]);
                }
                packets.push(row);
            }
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                break;
            }
            Err(e) => panic!("Retired old socket unexpectedly closed: {e}"),
        }
    }
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    packets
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
                &json!({"account":"seria_gold_owner","password":"economy-test-only","mac":mac})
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
        assert_eq!(frame, exp, "{tag}: Seria C21/N14/N561 exact source frame");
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
#[test]
#[ignore = "original Seria gold source and isolated actual MySQL/TCP, Actions only"]
fn actual_csharp_seria_gold_tcp() {
    use crate::terranium_sale::Context;
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("SERIA_GOLD_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let catalog = source["Catalog"].as_array().unwrap();
    assert_eq!(catalog.len(), 11);
    let expected = [
        (1106, 100, 65),
        (1112, 100, 65),
        (1107, 200, 65),
        (1113, 200, 65),
        (1108, 400, 65),
        (1114, 400, 65),
        (2680313, 100, 121),
        (2680314, 100, 121),
        (2680328, 100, 121),
        (2680329, 100, 121),
        (400330062, 1, 9),
    ];
    for (record, (item, price, start)) in catalog.iter().zip(expected) {
        assert_eq!(record["Item"], item);
        assert_eq!(record["Price"], price);
        assert_eq!(record["Start"], start);
        assert_eq!(record["Separate"], item == 400330062);
        assert_eq!(record["Maximum"], 0);
        if start == 65 {
            assert_eq!(record["Capacity"], i32::MAX);
        }
        if start == 121 {
            assert_eq!(record["Capacity"], 1000);
        }
    }
    assert_eq!(source["Commits"], 34);
    assert_eq!(source["SendFaults"], 4);
    assert_eq!(source["TcpCommits"], 6);
    assert_eq!(source["TcpQuest"], 5);
    let db = std::env::var("RUST_SERIA_GOLD_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_seria_gold_rust_")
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
    assert_eq!(cases.len(), 56);
    let mut commits = 0;
    let mut send_faults = 0;
    let mut outer_receipt = None;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        seed(&mut sql, &case["Before"]);
        let original = physical(&mut sql);
        let docs = documents(&mut sql);
        if case["Outer"].as_bool().unwrap() {
            assert!(outer_receipt.is_none());
            let frames = case["Frames"].as_array().unwrap();
            assert_eq!(frames.len(), 1);
            let f = decode(&frames[0]);
            assert_eq!(&f[..3], &[1, 21, 0]);
            assert_eq!(&f[16..], &[0, 20, 0]);
            assert_eq!(case["Before"], case["After"]);
            compare(&mut sql, &case["After"], name);
            outer_receipt = Some(case["Frames"].clone());
            continue;
        }
        let selected = case["Selected"].as_object().map(|_| row(&case["Selected"]));
        let owner = case["Owner"].as_bool().unwrap();
        let runtime = crate::room_loading::RoomRuntime {
            phase: case["Phase"].as_str().unwrap().into(),
            town: case["Town"].as_u64().unwrap() as u32,
            area: case["Area"].as_u64().unwrap() as u32,
            x: 450,
            y: 234,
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
            sql.query_drop("CREATE TRIGGER seria_gold_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated Seria source-compatible failure'").unwrap();
        }
        let outcome = crate::seria_gold_shop::execute(
            &store,
            &context,
            &decode(&case["Body"]),
            case["SelectedFixedRevision"].as_i64(),
        );
        if fault {
            sql.query_drop("DROP TRIGGER seria_gold_fault").unwrap();
        }
        let outcome = outcome.unwrap_or_else(|e| panic!("{name}: execute {e:?}"));
        let committed = case["Committed"].as_bool().unwrap();
        assert_eq!(outcome.saved.is_some(), committed, "{name}: save");
        commits += usize::from(committed);
        let mut packets = Vec::new();
        let mut attempts = 0;
        let fail = case["FailAfter"].as_i64().unwrap();
        let published = crate::seria_gold_shop::publish(outcome, now, |p| {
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
        assert_eq!(documents(&mut sql), docs, "{name}: documents");
        if !committed {
            assert_eq!(physical(&mut sql), original, "{name}: zero write");
        }
    }
    assert_eq!((commits, send_faults), (34, 4));
    eprintln!("Seria direct source physical and frames complete");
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
    let (mut stream, mut seq) = join(addr, store.clone(), pending, "aabbccddee72", now, 0);
    let steps = source["Tcp"].as_array().unwrap();
    assert_eq!(steps.len(), 16);
    let mut tcp_commits = 0;
    let mut tcp_quest = 0;
    for (index, step) in steps.iter().enumerate() {
        let code = step["Opcode"].as_u64().unwrap() as u16;
        let body = decode(&step["Body"]);
        let kind = step["Kind"].as_str().unwrap();
        let label = format!("Seria TCP {index} C{code} {kind}");
        eprintln!("{label}");
        if kind == "relog-deny" {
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
            "move" => {
                actual_packets(&frames, &step["Frames"], &label);
                assert_eq!(
                    physical(&mut sql),
                    prior,
                    "{label}: non-public room no write"
                );
                compare(&mut sql, &step["After"], &label);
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
                    if step["Quest"].as_bool().unwrap() {
                        assert_eq!(&frames.last().unwrap()[..3], &[0, 49, 2], "{label} N561");
                        tcp_quest += 1;
                    }
                } else {
                    assert_eq!(after, prior, "{label}: zero write");
                }
                compare(&mut sql, &step["After"], &label);
            }
        }
        assert_eq!(documents(&mut sql), docs, "{label}: documents");
    }
    assert_eq!((tcp_commits, tcp_quest), (6, 5));
    let roles = rows(&mut sql);
    assert_eq!(
        (
            roles[0].state().unwrap()["gold"].as_i64().unwrap(),
            held(&roles[0], 1106),
            held(&roles[0], 2680313),
            held(&roles[0], 400330062)
        ),
        (299, 12, 1001, 1)
    );
    assert_eq!(
        (
            roles[1].state().unwrap()["gold"].as_i64().unwrap(),
            held(&roles[1], 2680328)
        ),
        (0, 1)
    );
    drop(stream);
    game.stop();

    // Exercise the actual shared outer owner gate with two real TCP sessions.
    // Only the private test registry transition simulates the old queued socket;
    // production has no route to retire another peer.
    seed(&mut sql, &source["RetiredInitial"]);
    let now = source["RetiredNow"].as_u64().unwrap() * 1000;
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
    let (mut old, mut old_seq) = join(addr, store.clone(), pending.clone(), "aabbccddee73", now, 0);
    let id = rows(&mut sql)[0].id;
    {
        let _gate = game.test_services.command_gate.lock().unwrap();
        assert_eq!(
            game.test_services.online.lock().unwrap().remove(&id),
            Some(1)
        );
    }
    let (mut fresh, mut fresh_seq) = join(addr, store.clone(), pending, "aabbccddee74", now, 0);
    assert_eq!(game.test_services.online.lock().unwrap().get(&id), Some(&2));
    actual_packets(
        &idle_frames(&mut old),
        &source["RetiredPending"][0],
        "old pre-command",
    );
    actual_packets(
        &barrier(&mut fresh, &mut fresh_seq),
        &source["RetiredPending"][1],
        "new pre-command",
    );
    compare(&mut sql, &source["RetiredBefore"], "real old/new baseline");
    let before = physical(&mut sql);
    let docs = documents(&mut sql);
    let body = decode(&source["RetiredBody"]);
    request(&mut old, &mut old_seq, 21, &body);
    let denied = vec![frame(&mut old)];
    actual_packets(
        &denied,
        &source["RetiredFrames"],
        "real retired source Fail20",
    );
    actual_packets(
        &denied,
        &outer_receipt.expect("exact source outer receipt"),
        "direct original outer receipt",
    );
    assert!(idle_frames(&mut old).is_empty());
    assert_eq!(physical(&mut sql), before);
    assert_eq!(documents(&mut sql), docs);
    request(&mut fresh, &mut fresh_seq, 21, &body);
    let accepted = barrier(&mut fresh, &mut fresh_seq);
    actual_packets(
        &accepted,
        &source["NewFrames"],
        "real replacement owner source success",
    );
    compare(&mut sql, &source["RetiredAfter"], "replacement actual SQL");
    assert_eq!(physical(&mut sql).2.0, before.2.0 + 1);
    assert_eq!(rows(&mut sql)[0].state().unwrap()["gold"], 400);
    assert_eq!(documents(&mut sql), docs);
    drop(old);
    drop(fresh);
    game.stop();
    println!(
        "NATIVE_SERIA_GOLD_PASS catalog=11 cases=56 commits=34 sendFaults=4 tcp=16 tcpCommits=6 tcpQuest=5 outer=1 retiredTcp=2"
    );
}

// The existing C# SKU oracle supplies the original purchase baseline for
// all four items. The use/rollback portion exercises Rust service + MySQL;
// it makes no claim of a C# C44 oracle or client socket execution.
#[test]
#[ignore = "original Seria purchase fixture and separate empty local MySQL schema, Actions only"]
fn actual_source_seria_plain_shop_use_rollback() {
    use crate::{ordinary_recovery as recovery, terranium_sale::Context};
    use std::collections::BTreeMap;

    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("SERIA_GOLD_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());

    let db = std::env::var("RUST_SERIA_PLAIN_USE_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_seria_plain_use_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = NativeMysqlStore::initialize_empty(
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &db,
            "cn100_audit",
            password.clone(),
        )
        .unwrap(),
    )
    .unwrap();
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

    // Alter only the selected physical row's expected source snapshot by
    // one paid consumption; all other states and raw records are compared
    // by the existing SQL helper.
    let after_use = |mut image: Value, selected: &CharacterRecord, slot: u16, item: i64| {
        image["Revision"] = json!(image["Revision"].as_i64().unwrap() + 1);
        let raw = image["Characters"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|v| row(v).id == selected.id)
            .unwrap();
        let mut r = row(raw);
        let mut state = r.state().unwrap();
        let bag = state["inventory"].as_array_mut().unwrap();
        let at = bag
            .iter()
            .position(|v| v[0] == i64::from(slot) && v[1] == item)
            .unwrap();
        let left = bag[at][2].as_i64().unwrap() - 1;
        if left == 0 {
            bag.remove(at);
        } else {
            bag[at][2] = json!(left);
        }
        r.state_json = state.to_string();
        *raw = serde_json::to_value(r).unwrap();
        image
    };
    let assert_denied = |outcome: &recovery::Outcome| {
        assert!(outcome.prepared.is_none());
        assert_eq!(outcome.packets.len(), 1);
        assert_eq!(
            (outcome.packets[0].class, outcome.packets[0].opcode),
            (1, 44)
        );
        assert_eq!(&outcome.packets[0].body[..4], &[0, 20, 0, 0]);
    };
    let assert_used = |outcome: &recovery::Outcome| {
        assert!(outcome.prepared.is_some());
        assert_eq!(outcome.packets.len(), 2);
        assert_eq!(
            (outcome.packets[0].class, outcome.packets[0].opcode),
            (1, 44)
        );
        assert_eq!(outcome.packets[0].body.first(), Some(&1));
        assert_eq!(
            (outcome.packets[1].class, outcome.packets[1].opcode),
            (0, 14)
        );
    };
    for (item, price) in [(1106i64, 100), (1112, 100), (1108, 400), (1114, 400)] {
        let name = format!("sku-{item}");
        let case = cases.iter().find(|v| v["Name"] == name).unwrap();
        assert_eq!(case["Owner"], true);
        assert_eq!(case["Committed"], true);
        assert_eq!(case["SaveFault"], false);
        assert_eq!(case["Phase"], "Town");
        assert_eq!(
            (case["Town"].as_u64(), case["Area"].as_u64()),
            (Some(38), Some(1))
        );
        let selected = row(&case["Selected"]);
        let initial_count = held(&selected, item);
        let now = case["Now"].as_i64().unwrap();
        let runtime = crate::room_loading::RoomRuntime {
            phase: "Town".into(),
            town: 38,
            area: 1,
            x: 450,
            y: 234,
            ..Default::default()
        };
        seed(&mut sql, &case["Before"]);
        let docs = documents(&mut sql);
        let shop_body = decode(&case["Body"]);
        let shop = |selected: &CharacterRecord, fixed_revision| {
            crate::seria_gold_shop::execute(
                &store,
                &Context {
                    selected: Some(selected),
                    owner: true,
                    runtime: &runtime,
                    window: None,
                    now,
                },
                &shop_body,
                fixed_revision,
            )
            .unwrap()
        };
        let paid = shop(&selected, case["SelectedFixedRevision"].as_i64());
        let purchased = paid.saved.as_ref().unwrap().character.clone();
        assert_eq!(held(&purchased, item), initial_count + 1);
        let mut packets = Vec::new();
        crate::seria_gold_shop::publish(paid, now, |p| {
            packets.push(p);
            Ok(())
        })
        .unwrap();
        compare_packets(&packets, &case["Frames"], &name);
        compare(&mut sql, &case["After"], &name);
        assert_eq!(documents(&mut sql), docs);

        let use_request = |current: &CharacterRecord| {
            let state = current.state().unwrap();
            let stacks: Vec<_> = crate::tutorial_flags::inventory(&state, now)
                .into_iter()
                .filter(|r| r.1 == item)
                .collect();
            assert_eq!(stacks.len(), 1);
            let slot = u16::try_from(stacks[0].0).unwrap();
            let mut body = slot.to_le_bytes().to_vec();
            body.extend(1u32.to_le_bytes());
            body.extend(u32::try_from(item).unwrap().to_le_bytes());
            (slot, recovery::parse(&body).unwrap())
        };
        let fixed = |snapshot: &crate::store::NativeAccountSnapshot| {
            crate::selection_session::fixed_view_revision(snapshot, &selected.account_id).unwrap()
        };
        let context = |snapshot: &crate::store::NativeAccountSnapshot, current, legal| {
            recovery::Context {
                current,
                legal,
                now,
                // Same injected service-call tick throughout. Ordinary
                // untimed purchases must never create or consult a group.
                tick: 100,
                fixed_revision: fixed(snapshot),
            }
        };
        let original = store.account_snapshot(&selected.account_id).unwrap();
        let (slot, req) = use_request(&purchased);
        let before = physical(&mut sql);
        // Real pre-existing runtime cooldown values are outside the scope of
        // these no-timer items. Keep them exactly unchanged in all outcomes.
        let timers = BTreeMap::from([(0, 10000), (1, 10000), (2, 10000)]);
        let mut ready = timers.clone();
        for (owner, legal) in [(false, true), (true, false)] {
            let denied = recovery::execute(
                &store,
                Some(&purchased),
                req,
                context(&original, owner, legal),
                &mut ready,
            )
            .unwrap();
            assert_denied(&denied);
            assert_eq!(physical(&mut sql), before);
            assert_eq!(documents(&mut sql), docs);
            assert_eq!(ready, timers);
        }

        sql.query_drop("CREATE TRIGGER seria_plain_use_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated Seria consumption failure'").unwrap();
        let fault = recovery::execute(
            &store,
            Some(&purchased),
            req,
            context(&original, true, true),
            &mut ready,
        );
        sql.query_drop("DROP TRIGGER seria_plain_use_fault")
            .unwrap();
        assert_denied(&fault.unwrap());
        assert_eq!(physical(&mut sql), before);
        assert_eq!(documents(&mut sql), docs);
        assert_eq!(ready, timers);

        let used = recovery::execute(
            &store,
            Some(&purchased),
            req,
            context(&original, true, true),
            &mut ready,
        )
        .unwrap();
        assert_used(&used);
        let saved = used.prepared.unwrap();
        assert_eq!(held(&saved.character, item), initial_count);
        let mut expected = after_use(case["After"].clone(), &selected, slot, item);
        compare(&mut sql, &expected, &name);
        assert_eq!(documents(&mut sql), docs);
        assert_eq!(ready, timers);

        // Repeat the same source-backed paid purchase, not a seeded item.
        // Each use only removes one of these actual paid additions.
        let second = shop(&saved.character, fixed(&saved.snapshot));
        let purchased2 = second.saved.as_ref().unwrap().character.clone();
        assert_eq!(held(&purchased2, item), initial_count + 1);
        crate::seria_gold_shop::publish(second, now, |_| Ok(())).unwrap();
        let (slot2, req2) = use_request(&purchased2);
        assert_eq!(slot2, slot);
        let mut expected_paid = case["After"].clone();
        expected_paid["Revision"] = json!(expected["Revision"].as_i64().unwrap() + 1);
        let raw = expected_paid["Characters"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|v| row(v).id == selected.id)
            .unwrap();
        let mut r = row(raw);
        let mut state = r.state().unwrap();
        state["gold"] = json!(state["gold"].as_i64().unwrap() - price);
        r.state_json = state.to_string();
        *raw = serde_json::to_value(r).unwrap();
        compare(&mut sql, &expected_paid, &name);
        let second_snapshot = store.account_snapshot(&selected.account_id).unwrap();
        let used2 = recovery::execute(
            &store,
            Some(&purchased2),
            req2,
            context(&second_snapshot, true, true),
            &mut ready,
        )
        .unwrap();
        assert_used(&used2);
        assert_eq!(
            held(&used2.prepared.unwrap().character, item),
            initial_count
        );
        expected = after_use(expected_paid, &selected, slot2, item);
        compare(&mut sql, &expected, &name);
        assert_eq!(documents(&mut sql), docs);
        assert_eq!(ready, timers);
    }
    println!(
        "NATIVE_SERIA_PLAIN_SHOP_USE_PASS source_skus=4 paid=8 consumed=8 rollbacks=4 denied=8 untimed=true"
    );
}
