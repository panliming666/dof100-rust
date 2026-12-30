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
                &json!({"account":"level_gold_shop_owner","password":"economy-test-only","mac":mac})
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
        assert_eq!(frame, exp, "{tag}: Mia C21/N14/N561 exact source frame");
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
#[test]
#[ignore = "pinned ordinary gold source catalog, isolated MySQL/TCP, Actions only"]
fn actual_csharp_level_gold_tcp() {
    use crate::terranium_sale::Context;
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("LEVEL_GOLD_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let expected = [
        (1, 2, 3175, 10, 38, 0),
        (1, 2, 3161, 500, 38, 0),
        (4, 3, 3162, 5000, 39, 3),
        (4, 3, 3163, 50000, 39, 3),
        (11, 4, 3164, 100000, 40, 1),
        (29, 49, 3175, 10, 40, 0),
        (29, 49, 3161, 500, 40, 0),
        (29, 49, 3162, 5000, 40, 0),
        (29, 49, 3163, 50000, 40, 0),
        (29, 49, 3164, 100000, 40, 0),
        (5, 5, 6003, 10, 39, 4),
        (5, 5, 6002, 100, 39, 4),
        (5, 5, 6001, 360, 39, 4),
        (5, 5, 6004, 60, 39, 4),
        (5, 5, 6009, 200, 39, 4),
        (5, 5, 6005, 300, 39, 4),
        (5, 5, 6012, 510, 39, 4),
        (5, 5, 6006, 80, 39, 4),
        (5, 5, 6007, 240, 39, 4),
        (5, 5, 6008, 570, 39, 4),
        (5, 5, 6010, 340, 39, 4),
        (5, 5, 6013, 720, 39, 4),
        (154, 72, 1170, 3000, 17, 1),
        (154, 72, 1182, 3000, 17, 1),
        (154, 72, 1158, 3000, 17, 1),
        (154, 72, 1164, 3000, 17, 1),
        (154, 72, 1194, 3000, 17, 1),
        (154, 72, 1179, 3000, 17, 1),
        (154, 72, 1155, 3000, 17, 1),
        (154, 72, 1161, 3000, 17, 1),
        (154, 72, 1152, 3000, 17, 1),
        (154, 72, 1167, 3000, 17, 1),
        (154, 72, 1173, 3000, 17, 1),
        (154, 72, 1176, 3000, 17, 1),
        (154, 72, 6003, 10, 17, 1),
        (154, 72, 6002, 100, 17, 1),
        (154, 72, 6001, 360, 17, 1),
        (154, 72, 6004, 60, 17, 1),
        (154, 72, 6009, 200, 17, 1),
        (154, 72, 6005, 300, 17, 1),
        (154, 72, 6012, 510, 17, 1),
        (154, 72, 6006, 80, 17, 1),
        (154, 72, 6007, 240, 17, 1),
        (154, 72, 6008, 570, 17, 1),
        (154, 72, 6010, 340, 17, 1),
        (154, 72, 6013, 720, 17, 1),
        (124, 55, 10000224, 1000000, 11, 1),
        (72, 50, 10160931, 100000, 38, 5),
        (72, 50, 10161084, 1000000, 38, 5),
        (610, 265, 10305900, 20000, 54, 0),
    ];
    assert_eq!(
        source["BoosterHash"],
        "d35a6b3e2b09488a69c467a552dfa32853abcf5ea646044eb4b31d6e7b8ee141"
    );
    let catalog = source["Catalog"].as_array().unwrap();
    assert_eq!(catalog.len(), 50);
    for (r, (npc, shop, item, price, town, area)) in catalog.iter().zip(expected) {
        assert_eq!(
            (
                r["Npc"].as_i64().unwrap(),
                r["Shop"].as_i64().unwrap(),
                r["Item"].as_i64().unwrap(),
                r["Price"].as_i64().unwrap(),
                r["Town"].as_i64().unwrap(),
                r["Area"].as_i64().unwrap()
            ),
            (npc, shop, item, price, town, area)
        );
        assert_eq!(
            r["Capacity"],
            if item == 10305900 { 1000 } else { i32::MAX }
        );
        assert_eq!(
            r["Limit"],
            if matches!(
                item,
                1170 | 1182
                    | 1158
                    | 1164
                    | 1194
                    | 1179
                    | 1155
                    | 1161
                    | 1152
                    | 1167
                    | 1173
                    | 1176
                    | 10305900
            ) {
                1000
            } else {
                65535
            }
        );
        assert_eq!(r["Jobs"], 65535);
        let start = if matches!(item, 10000224 | 10160931) {
            121
        } else {
            65
        };
        assert_eq!(r["Start"], start);
        assert_eq!(r["End"], start + 55);
    }
    assert_eq!(source["Commits"], 83);
    assert_eq!(source["SendFaults"], 4);
    assert_eq!(source["TcpCommits"], 17);
    let db = std::env::var("RUST_LEVEL_GOLD_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_level_gold_rust_")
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
    assert_eq!(cases.len(), 103);
    let mut commits = 0;
    let mut send_faults = 0;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        seed(&mut sql, &case["Before"]);
        let before = physical(&mut sql);
        let docs = documents(&mut sql);
        let selected = case["Selected"].as_object().map(|_| row(&case["Selected"]));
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
            owner: case["Owner"].as_bool().unwrap(),
            runtime: &runtime,
            window: None,
            now,
        };
        let fault = case["SaveFault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER level_gold_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated original level gold failure'").unwrap();
        }
        let outcome = crate::level_gold_shop::execute(
            &store,
            &context,
            &decode(&case["Body"]),
            case["SelectedFixedRevision"].as_i64(),
        );
        if fault {
            sql.query_drop("DROP TRIGGER level_gold_fault").unwrap();
        }
        let outcome = outcome.unwrap_or_else(|e| panic!("{name}: execute {e:?}"));
        let committed = case["Committed"].as_bool().unwrap();
        assert_eq!(outcome.saved.is_some(), committed, "{name}: save");
        commits += usize::from(committed);
        let mut packets = Vec::new();
        let mut attempts = 0;
        let fail = case["FailAfter"].as_i64().unwrap();
        let published = crate::level_gold_shop::publish(outcome, now, |p| {
            let at = attempts;
            attempts += 1;
            if at == fail {
                return Err(StoreError::Unavailable);
            }
            packets.push(p);
            Ok(())
        });
        assert_eq!(published.is_err(), fail >= 0, "{name}: transport");
        if fail >= 0 {
            send_faults += 1;
            assert_eq!(attempts, fail + 1, "{name}");
        }
        compare_packets(&packets, &case["Frames"], name);
        compare(&mut sql, &case["After"], name);
        if !committed {
            assert_eq!(physical(&mut sql), before, "{name}: zero raw write");
        }
        assert_eq!(documents(&mut sql), docs, "{name}: documents");
    }
    assert_eq!((commits, send_faults), (83, 4));
    for (key, town, area) in [
        ("DeferredOriginal", 40, 3),
        ("DeferredApothecary", 45, 2),
        ("DeferredTowerMaterial", 44, 0),
        ("DeferredTowerBooster", 44, 0),
    ] {
        let deferred = &source[key];
        assert_eq!(
            deferred["Committed"], true,
            "actual original allows deferred parent"
        );
        assert_eq!(deferred["Town"], town);
        assert_eq!(deferred["Area"], area);
        seed(&mut sql, &deferred["Before"]);
        let prior = physical(&mut sql);
        let docs = documents(&mut sql);
        let selected = row(&deferred["Selected"]);
        let runtime = crate::room_loading::RoomRuntime {
            phase: "Town".into(),
            town: town as u32,
            area: area as u32,
            x: 5,
            y: 5,
            ..Default::default()
        };
        let context = Context {
            selected: Some(&selected),
            owner: true,
            runtime: &runtime,
            window: None,
            now: deferred["Now"].as_i64().unwrap(),
        };
        let result = crate::level_gold_shop::execute(
            &store,
            &context,
            &decode(&deferred["Body"]),
            deferred["SelectedFixedRevision"].as_i64(),
        )
        .unwrap();
        assert!(
            result.saved.is_none(),
            "deferred parent safely refuses without asset mutation"
        );
        assert_eq!(physical(&mut sql), prior);
        assert_eq!(documents(&mut sql), docs);
    }
    seed(&mut sql, &source["TcpInitial"]);
    let now = source["TcpNow"].as_u64().unwrap() * 1000;
    let clock = Arc::new(Clock(std::sync::atomic::AtomicU64::new(now)));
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
        clock.clone(),
    )
    .unwrap();
    let (mut wire, mut seq) = join(addr, store.clone(), pending, "aabbccddee76", now, 0);
    let steps = source["Tcp"].as_array().unwrap();
    assert_eq!(steps.len(), 34);
    let mut tcp_commits = 0;
    for (index, step) in steps.iter().enumerate() {
        let code = step["Opcode"].as_u64().unwrap() as u16;
        let body = decode(&step["Body"]);
        let kind = step["Kind"].as_str().unwrap();
        let label = format!("Level gold TCP {index} C{code} {kind}");
        eprintln!("{label}");
        if kind == "relog-move" || kind == "relog-sibling" {
            request(&mut wire, &mut seq, 7, &[]);
            barrier(&mut wire, &mut seq);
            request(
                &mut wire,
                &mut seq,
                4,
                &[u8::from(kind == "relog-sibling"), 0],
            );
            assert!(
                barrier(&mut wire, &mut seq)
                    .iter()
                    .any(|f| f[..3] == [1, 4, 0] && f[16] == 1),
                "{label}"
            );
        }
        actual_packets(&barrier(&mut wire, &mut seq), &step["Pending"], &label);
        let prior = physical(&mut sql);
        let docs = documents(&mut sql);
        request(&mut wire, &mut seq, code, &body);
        let frames = barrier(&mut wire, &mut seq);
        match kind {
            "move" | "relog-move" | "relog-sibling" => {
                actual_packets(&frames, &step["Frames"], &label);
                assert_eq!(physical(&mut sql), prior, "{label}: no public save");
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
                } else {
                    assert_eq!(after, prior, "{label}: no write");
                }
                compare(&mut sql, &step["After"], &label);
            }
        }
        assert_eq!(documents(&mut sql), docs, "{label}: document");
    }
    assert_eq!(tcp_commits, 17);
    drop(wire);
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
    let role_id: String = sql
        .query_first("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value LIMIT 1")
        .unwrap()
        .unwrap();
    let id = row(&serde_json::from_str(&role_id).unwrap()).id;
    let area = decode(&source["RetiredArea"]);
    request(&mut old, &mut old_seq, 36, &area);
    actual_packets(
        &barrier(&mut old, &mut old_seq),
        &source["OldMove"],
        "old actual source area",
    );
    {
        let _gate = game.test_services.command_gate.lock().unwrap();
        assert_eq!(
            game.test_services.online.lock().unwrap().remove(&id),
            Some(1)
        );
    }
    let (mut fresh, mut fresh_seq) = join(addr, store.clone(), pending, "aabbccddee74", now, 0);
    assert_eq!(game.test_services.online.lock().unwrap().get(&id), Some(&2));
    request(&mut fresh, &mut fresh_seq, 36, &area);
    actual_packets(
        &barrier(&mut fresh, &mut fresh_seq),
        &source["FreshMove"],
        "new actual source area",
    );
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
    let role: String = sql
        .query_first("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value LIMIT 1")
        .unwrap()
        .unwrap();
    assert_eq!(
        row(&serde_json::from_str(&role).unwrap()).state().unwrap()["gold"],
        490
    );
    assert_eq!(documents(&mut sql), docs);
    drop(old);
    drop(fresh);
    game.stop();
    println!(
        "NATIVE_LEVEL_GOLD_PASS catalog=50 cases=103 commits=83 sendFaults=4 tcp=34 tcpCommits=17 retiredTcp=2 deferredArea=4"
    );
}

// Reuse the original C# shop oracle's exact paid 1000-stack case. The
// consumption portion is a Rust service/SQL test, not a C# C44 or TCP oracle.
#[test]
#[ignore = "existing source gold fixture and dedicated empty local MySQL schema, Actions only"]
fn actual_source_shop_snake_use_rollback() {
    use crate::{ordinary_recovery as recovery, terranium_sale::Context};
    use std::collections::BTreeMap;

    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("LEVEL_GOLD_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["Name"] == "fish-quantity-exact")
        .unwrap();
    assert_eq!(case["Committed"], true);
    assert_eq!(case["Owner"], true);
    assert_eq!(case["SaveFault"], false);
    assert_eq!(case["Phase"], "Town");
    let selected = row(&case["Selected"]);
    let now = case["Now"].as_i64().unwrap();
    let runtime = crate::room_loading::RoomRuntime {
        phase: "Town".into(),
        town: case["Town"].as_u64().unwrap() as u32,
        area: case["Area"].as_u64().unwrap() as u32,
        x: case["X"].as_i64().unwrap() as i32,
        y: case["Y"].as_i64().unwrap() as i32,
        ..Default::default()
    };
    assert_eq!((runtime.town, runtime.area), (54, 0));

    // This test cannot share the original shop test's schema and never drops
    // any schema: store initialization refuses nonempty databases.
    let db = std::env::var("RUST_SNAKE_USE_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_snake_use_rust_")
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

    seed(&mut sql, &case["Before"]);
    let docs = documents(&mut sql);
    let shop = crate::level_gold_shop::execute(
        &store,
        &Context {
            selected: Some(&selected),
            owner: true,
            runtime: &runtime,
            window: None,
            now,
        },
        &decode(&case["Body"]),
        case["SelectedFixedRevision"].as_i64(),
    )
    .unwrap();
    let purchased = shop.saved.as_ref().unwrap().character.clone();
    let mut shop_packets = Vec::new();
    crate::level_gold_shop::publish(shop, now, |p| {
        shop_packets.push(p);
        Ok(())
    })
    .unwrap();
    compare_packets(&shop_packets, &case["Frames"], "snake original purchase");
    compare(&mut sql, &case["After"], "snake original purchase");
    assert_eq!(documents(&mut sql), docs);
    let original = store.account_snapshot(&purchased.account_id).unwrap();
    let view = purchased.state().unwrap();
    let stacks: Vec<_> = crate::tutorial_flags::inventory(&view, now)
        .into_iter()
        .filter(|r| r.1 == 10305900)
        .collect();
    assert_eq!(stacks.len(), 1);
    let (slot, _, count) = stacks[0];
    assert_eq!(count, 1000);
    assert_eq!(view["gold"], 0);

    let slot = u16::try_from(slot).unwrap();
    let mut use_body = slot.to_le_bytes().to_vec();
    use_body.extend(1u32.to_le_bytes());
    use_body.extend(10305900u32.to_le_bytes());
    let use_item = recovery::parse(&use_body).unwrap();
    let context = |snapshot: &crate::store::NativeAccountSnapshot, tick| recovery::Context {
        current: true,
        legal: true,
        now,
        tick,
        fixed_revision: crate::selection_session::fixed_view_revision(
            snapshot,
            &purchased.account_id,
        )
        .unwrap(),
    };
    let mut ready = BTreeMap::new();
    let before = physical(&mut sql);

    // Fail the actual world-revision UPDATE inside the store transaction,
    // not a detached helper. The same held item can immediately retry.
    sql.query_drop("CREATE TRIGGER snake_use_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated snake use failure'").unwrap();
    let fault = recovery::execute(
        &store,
        Some(&purchased),
        use_item,
        context(&original, 100),
        &mut ready,
    );
    sql.query_drop("DROP TRIGGER snake_use_fault").unwrap();
    let fault = fault.unwrap();
    let assert_denied = |o: &recovery::Outcome| {
        assert!(o.prepared.is_none());
        assert_eq!(o.packets.len(), 1);
        assert_eq!((o.packets[0].class, o.packets[0].opcode), (1, 44));
        assert_eq!(&o.packets[0].body[..4], &[0, 20, 0, 0]);
    };
    assert_denied(&fault);
    assert!(ready.is_empty());
    assert_eq!(physical(&mut sql), before);
    assert_eq!(documents(&mut sql), docs);

    let used = recovery::execute(
        &store,
        Some(&purchased),
        use_item,
        context(&original, 100),
        &mut ready,
    )
    .unwrap();
    assert_eq!(used.packets.len(), 2);
    assert_eq!((used.packets[0].class, used.packets[0].opcode), (1, 44));
    assert_eq!(used.packets[0].body.first(), Some(&1));
    assert_eq!((used.packets[1].class, used.packets[1].opcode), (0, 14));
    assert_eq!(ready, BTreeMap::from([(10, 10100)]));
    let prepared = used.prepared.unwrap();

    // Check the entire saved owner/other-character state: only the physical
    // purchased stack changes, one world revision, no wallet or document write.
    let mut expected = case["After"].clone();
    expected["Revision"] = json!(original.revision + 1);
    let raw = expected["Characters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|v| row(v).id == purchased.id)
        .unwrap();
    let mut expected_row = row(raw);
    let mut state = expected_row.state().unwrap();
    let target = state["inventory"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r[0] == i64::from(slot) && r[1] == 10305900)
        .unwrap();
    target[2] = json!(999);
    expected_row.state_json = state.to_string();
    *raw = serde_json::to_value(expected_row).unwrap();
    compare(&mut sql, &expected, "snake committed consumption");
    assert_eq!(documents(&mut sql), docs);
    let after = physical(&mut sql);
    let persisted = store.account_snapshot(&purchased.account_id).unwrap();
    assert_eq!(persisted.revision, prepared.snapshot.revision);

    let repeat = recovery::execute(
        &store,
        Some(&prepared.character),
        use_item,
        context(&prepared.snapshot, 10099),
        &mut ready,
    )
    .unwrap();
    assert_denied(&repeat);
    assert_eq!(ready, BTreeMap::from([(10, 10100)]));
    assert_eq!(physical(&mut sql), after);
    assert_eq!(documents(&mut sql), docs);
    println!("NATIVE_SNAKE_SHOP_USE_PASS paid=1000 used=1 held=999 rollback=true cooldown=true");
}

// Reuse exactly the twelve original paid NPC5/5 source SKU snapshots.
// #473 independently confirmed all twelve original C44 operations as
// ordinary last-copy consumption with no extra effect; this regression
// exercises the corresponding real local Rust shop/use and SQL boundary.
#[test]
#[ignore = "original level gold source fixture and separate empty local SQL schema, Actions only"]
fn actual_source_level600x_shop_use_rollback() {
    use crate::{ordinary_recovery as recovery, terranium_sale::Context};
    use std::collections::BTreeMap;

    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("LEVEL_GOLD_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let db = std::env::var("RUST_LEVEL600X_USE_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_level600x_use_rust_")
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
    let assert_denied = |outcome: &recovery::Outcome| {
        assert!(outcome.prepared.is_none());
        assert_eq!(outcome.packets.len(), 1);
        assert_eq!(
            (outcome.packets[0].class, outcome.packets[0].opcode),
            (1, 44)
        );
        assert_eq!(&outcome.packets[0].body[..4], &[0, 20, 0, 0]);
    };

    for (item, price) in [
        (6001i64, 360),
        (6002, 100),
        (6003, 10),
        (6004, 60),
        (6005, 300),
        (6006, 80),
        (6007, 240),
        (6008, 570),
        (6009, 200),
        (6010, 340),
        (6012, 510),
        (6013, 720),
    ] {
        let name = format!("sku-5-{item}");
        let case = cases.iter().find(|v| v["Name"] == name).unwrap();
        assert_eq!(case["Owner"], true);
        assert_eq!(case["Committed"], true);
        assert_eq!(case["SaveFault"], false);
        assert_eq!(case["Phase"], "Town");
        let selected = row(&case["Selected"]);
        let now = case["Now"].as_i64().unwrap();
        assert!(
            !crate::tutorial_flags::inventory(&selected.state().unwrap(), now)
                .iter()
                .any(|r| r.1 == item),
            "no preheld source test item"
        );
        let runtime = crate::room_loading::RoomRuntime {
            phase: "Town".into(),
            town: case["Town"].as_u64().unwrap() as u32,
            area: case["Area"].as_u64().unwrap() as u32,
            x: case["X"].as_i64().unwrap() as i32,
            y: case["Y"].as_i64().unwrap() as i32,
            ..Default::default()
        };
        assert_eq!((runtime.town, runtime.area), (39, 4));
        seed(&mut sql, &case["Before"]);
        let docs = documents(&mut sql);
        let offer = crate::level_gold_shop::execute(
            &store,
            &Context {
                selected: Some(&selected),
                owner: true,
                runtime: &runtime,
                window: None,
                now,
            },
            &decode(&case["Body"]),
            case["SelectedFixedRevision"].as_i64(),
        )
        .unwrap();
        let purchased = offer.saved.as_ref().unwrap().character.clone();
        let mut packets = Vec::new();
        crate::level_gold_shop::publish(offer, now, |p| {
            packets.push(p);
            Ok(())
        })
        .unwrap();
        compare_packets(&packets, &case["Frames"], &name);
        compare(&mut sql, &case["After"], &name);
        assert_eq!(documents(&mut sql), docs);
        let state = purchased.state().unwrap();
        assert_eq!(
            selected.state().unwrap()["gold"].as_i64().unwrap() - state["gold"].as_i64().unwrap(),
            price
        );
        let stacks: Vec<_> = crate::tutorial_flags::inventory(&state, now)
            .into_iter()
            .filter(|r| r.1 == item)
            .collect();
        assert_eq!(stacks.len(), 1);
        assert_eq!(stacks[0].2, 1);
        let slot = u16::try_from(stacks[0].0).unwrap();
        let mut body = slot.to_le_bytes().to_vec();
        body.extend(1u32.to_le_bytes());
        body.extend(u32::try_from(item).unwrap().to_le_bytes());
        let req = recovery::parse(&body).unwrap();
        let context =
            |snapshot: &crate::store::NativeAccountSnapshot, current, legal| recovery::Context {
                current,
                legal,
                now,
                tick: 100,
                fixed_revision: crate::selection_session::fixed_view_revision(
                    snapshot,
                    &selected.account_id,
                )
                .unwrap(),
            };
        let original = store.account_snapshot(&selected.account_id).unwrap();
        let before = physical(&mut sql);
        let timers = BTreeMap::from([(0, 10000), (1, 10000), (2, 10000), (10, 10000)]);
        let mut ready = timers.clone();
        for (owner, legal) in [(false, true), (true, false)] {
            let rejected = recovery::execute(
                &store,
                Some(&purchased),
                req,
                context(&original, owner, legal),
                &mut ready,
            )
            .unwrap();
            assert_denied(&rejected);
            assert_eq!(physical(&mut sql), before);
            assert_eq!(documents(&mut sql), docs);
            assert_eq!(ready, timers);
        }
        sql.query_drop("CREATE TRIGGER level600x_use_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated original 600x consumption failure'").unwrap();
        let fault = recovery::execute(
            &store,
            Some(&purchased),
            req,
            context(&original, true, true),
            &mut ready,
        );
        sql.query_drop("DROP TRIGGER level600x_use_fault").unwrap();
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
        assert_eq!(used.packets.len(), 2);
        assert_eq!((used.packets[0].class, used.packets[0].opcode), (1, 44));
        let mut ack = vec![1];
        ack.extend(slot.to_le_bytes());
        ack.push(0);
        ack.extend(1u32.to_le_bytes());
        ack.extend(u32::try_from(item).unwrap().to_le_bytes());
        assert_eq!(used.packets[0].body, ack);
        assert_eq!((used.packets[1].class, used.packets[1].opcode), (0, 14));
        let prepared = used.prepared.unwrap();
        assert_eq!(ready, timers);

        // Independent expected last-copy removal: no other source field,
        // account, sibling, global, wallet or document is allowed to change.
        let mut expected = case["After"].clone();
        expected["Revision"] = json!(original.revision + 1);
        let raw = expected["Characters"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|v| row(v).id == selected.id)
            .unwrap();
        let mut expected_row = row(raw);
        let mut state = expected_row.state().unwrap();
        let rows = state["inventory"].as_array_mut().unwrap();
        let at = rows
            .iter()
            .position(|r| r[0] == i64::from(slot) && r[1] == item && r[2] == 1)
            .unwrap();
        rows.remove(at);
        expected_row.state_json = state.to_string();
        *raw = serde_json::to_value(expected_row).unwrap();
        compare(&mut sql, &expected, &name);
        assert_eq!(documents(&mut sql), docs);
        let saved = physical(&mut sql);
        let persisted = store.account_snapshot(&selected.account_id).unwrap();
        assert_eq!(persisted.revision, prepared.snapshot.revision);
        let repeat = recovery::execute(
            &store,
            Some(&prepared.character),
            req,
            context(&persisted, true, true),
            &mut ready,
        )
        .unwrap();
        assert_denied(&repeat);
        assert_eq!(ready, timers);
        assert_eq!(physical(&mut sql), saved);
        assert_eq!(documents(&mut sql), docs);
    }
    println!(
        "NATIVE_LEVEL600X_SHOP_USE_PASS source_skus=12 paid=12 consumed=12 rollbacks=12 denied=36 untimed=true"
    );
}
