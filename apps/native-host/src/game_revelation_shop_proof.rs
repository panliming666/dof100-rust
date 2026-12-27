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
                &json!({"account":"revelation_shop_owner","password":"economy-test-only","mac":mac})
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
fn bought(row: &CharacterRecord, item: i64) -> i64 {
    row.state().unwrap()["chantri_mia_purchases"][item.to_string()]
        .as_i64()
        .unwrap_or(0)
}
fn jar_body() -> Vec<u8> {
    let mut body = 10318088u32.to_le_bytes().to_vec();
    body.extend(1u32.to_le_bytes());
    body.extend(100000350u32.to_le_bytes());
    body.extend(100000606u32.to_le_bytes());
    body.push(0);
    body
}
#[test]
#[ignore = "pinned Mia 13 source offers, isolated actual MySQL/TCP and week boundary, Actions only"]
fn actual_csharp_mia_shop_tcp() {
    use crate::terranium_sale::Context;
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("MIA_SHOP_SOURCE_JSON").unwrap()).unwrap(),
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
            "9774a4ed83c6dba0880aa01e68649bb7eb767506f9180d153f61be0638b02ea3",
            "c30046fc0c6033837dc2ce2f4b044adec60dee3d1748172b8e4570e101b37eab",
            "554a183f08ab6301d4fbdbadc00174c92d2dded0556c30a516404d455d5fbccb",
            "6d040d424301c4a3a69a961f4f5b124f432de9e1043c7fc07823cc9f8e5399fb",
            "a4c146b7cc65d9679fe896ef70339e47d5bf87aaa44ecb9016bfb320f1c107d1",
            "eab6c58f3c7b9e98e3e0e1b2431547abe6bdf4ced723c2c2740503798009f263",
            "7b52413b9f39e5f396b00d5d87a0ab9499f183846f9be1dd1fcfd37fcef4b8a7",
            "a45a858322bb3433feb8012030d3f883683fbc80c624c05ca5bd2c435b08bbff"
        ])
    );
    let rows_catalog = source["Catalog"].as_array().unwrap();
    assert_eq!(rows_catalog.len(), 13);
    let expected = [
        (10318088, 10318087, 615, 1, 100, 0),
        (10318089, 10318087, 19, 30, 0, 0),
        (10318090, 10318087, 10, 60, 0, 0),
        (10318091, 10318087, 20, 40, 0, 0),
        (10318092, 10318087, 14, 0, 0, 0),
        (10318080, 10318087, 482, 0, 0, 0),
        (10318082, 10318087, 482, 0, 0, 0),
        (10318084, 10318087, 482, 0, 0, 0),
        (10318086, 10318087, 482, 0, 0, 0),
        (10318128, 10318089, 1, 0, 0, 10318089),
        (10318129, 10318090, 1, 0, 0, 10318090),
        (10318130, 10318091, 1, 0, 0, 10318091),
        (10318131, 10318092, 1, 0, 0, 0),
    ];
    for (r, (item, currency, count, limit, stones, restores)) in rows_catalog.iter().zip(expected) {
        assert_eq!(r["Item"], item);
        assert_eq!(r["Currency"], currency);
        assert_eq!(r["Count"], count);
        assert_eq!(r["Limit"], limit);
        assert_eq!(r["Stones"], stones);
        assert_eq!(r["Restores"], restores);
        assert_eq!(r["Start"], 65);
        assert_eq!(
            r["Capacity"],
            if matches!(item, 10318080 | 10318082 | 10318084 | 10318086) {
                1000
            } else {
                i32::MAX
            }
        );
    }
    let week = source["Week"].as_i64().unwrap();
    assert_eq!(
        crate::revelation_shop::week(source["BoundaryBefore"].as_i64().unwrap()).unwrap(),
        source["BeforeWeek"].as_i64().unwrap()
    );
    assert_eq!(
        crate::revelation_shop::week(source["BoundaryAfter"].as_i64().unwrap()).unwrap(),
        source["AfterWeek"].as_i64().unwrap()
    );
    assert_eq!(
        source["AfterWeek"].as_i64().unwrap(),
        source["BeforeWeek"].as_i64().unwrap() + 1
    );
    assert_eq!(source["Commits"], 43);
    assert_eq!(source["SendFaults"], 4);
    assert_eq!(source["TcpCommits"], 8);
    let db = std::env::var("RUST_MIA_SHOP_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_mia_shop_rust_")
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
    assert_eq!(cases.len(), 76);
    let mut commits = 0;
    let mut send_faults = 0;
    let mut earlier_jar_frames = None;
    let mut expired_jar_frames = None;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        if name == "jar-expired-original-stock" {
            expired_jar_frames = Some(case["Frames"].clone());
        }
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
        assert_eq!(crate::revelation_shop::week(now).unwrap(), week);
        let context = Context {
            selected: selected.as_ref(),
            owner: case["Owner"].as_bool().unwrap(),
            runtime: &runtime,
            window: None,
            now,
        };
        let fault = case["SaveFault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER mia_shop_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated original Mia failure'").unwrap();
        }
        let outcome = crate::revelation_shop::execute(
            &store,
            &context,
            &decode(&case["Body"]),
            case["SelectedFixedRevision"].as_i64(),
        );
        if fault {
            sql.query_drop("DROP TRIGGER mia_shop_fault").unwrap();
        }
        let outcome = outcome.unwrap_or_else(|e| panic!("{name}: execute {e:?}"));
        let committed = case["Committed"].as_bool().unwrap();
        assert_eq!(outcome.saved.is_some(), committed, "{name}: save");
        commits += usize::from(committed);
        let mut packets = Vec::new();
        let mut attempts = 0;
        let fail = case["FailAfter"].as_i64().unwrap();
        let published = crate::revelation_shop::publish(outcome, now, |p| {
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
        if name == "jar-prior-week" {
            earlier_jar_frames = Some(case["Frames"].clone());
        }
    }
    assert_eq!((commits, send_faults), (43, 4));
    // Source's actual BuyRevelationItem accepts controlled time; source direct
    // the Mia ledger follows that time. The source's internal WithInventory
    // is tied to actual wall time, not its controlled argument, while native
    // uses one clock. Both timestamps are independently asserted against the
    // source's exact DungeonCountsWeek outputs. Identical stock uses original
    // actual prior-week C21 receipt bytes (the week itself is not on wire).
    seed(&mut sql, &source["FutureBefore"]);
    let future = row(&source["FutureSelected"]);
    let future_now = source["FutureNow"].as_i64().unwrap();
    assert_eq!(crate::revelation_shop::week(future_now).unwrap(), week + 1);
    let runtime = crate::room_loading::RoomRuntime {
        phase: "Town".into(),
        town: 92,
        area: 0,
        x: 566,
        y: 150,
        ..Default::default()
    };
    let context = Context {
        selected: Some(&future),
        owner: true,
        runtime: &runtime,
        window: None,
        now: future_now,
    };
    let outcome = crate::revelation_shop::execute(
        &store,
        &context,
        &jar_body(),
        source["FutureSelectedFixedRevision"].as_i64(),
    )
    .unwrap();
    assert!(outcome.saved.is_some());
    let mut packets = Vec::new();
    crate::revelation_shop::publish(outcome, future_now, |p| {
        packets.push(p);
        Ok(())
    })
    .unwrap();
    compare_packets(
        &packets,
        &earlier_jar_frames.expect("actual current-week source jar response"),
        "actual controlled-source future receipt",
    );
    let mut future_expected = source["FutureAfter"].clone();
    let expected_role = future_expected["Characters"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|v| row(v).id == future.id)
        .unwrap();
    let mut expected_row = row(expected_role);
    let mut future_state = expected_row.state().unwrap();
    assert_eq!(
        future_state["special_item_inventory_week"], source["SourceInventoryWeek"],
        "original actual WithInventory wall-clock stamp"
    );
    assert_ne!(source["SourceInventoryWeek"], source["FutureInventoryWeek"]);
    future_state["special_item_inventory_week"] = source["FutureInventoryWeek"].clone();
    expected_row.state_json = future_state.to_string();
    *expected_role = serde_json::to_value(expected_row).unwrap();
    compare(
        &mut sql,
        &future_expected,
        "original source controlled next-week SQL with exact source future week stamp",
    );
    eprintln!("Mia direct and original next-week source SQL passed");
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
    assert_eq!(steps.len(), 21);
    let mut tcp_commits = 0;
    for (index, step) in steps.iter().enumerate() {
        let code = step["Opcode"].as_u64().unwrap() as u16;
        let body = decode(&step["Body"]);
        let kind = step["Kind"].as_str().unwrap();
        let label = format!("Mia TCP {index} C{code} {kind}");
        eprintln!("{label}");
        if kind == "relog-deny" {
            request(&mut wire, &mut seq, 7, &[]);
            barrier(&mut wire, &mut seq);
            request(&mut wire, &mut seq, 4, &[0, 0]);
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
            "move" | "walk" => {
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
    assert_eq!(tcp_commits, 8);
    let final_roles = rows(&mut sql);
    assert_eq!(bought(&final_roles[0], 10318088), week);
    assert_eq!(bought(&final_roles[0], 10318089), 30);
    assert_eq!(bought(&final_roles[1], 10318088), week);
    // Actual native server clock crosses the source-verified next weekly day.
    // Separate the ordinary daily refresh before sending the shop request.
    clock.0.store(now + 7 * 86_400_000, Ordering::SeqCst);
    let _daily_refresh = barrier(&mut wire, &mut seq);
    let prior = rows(&mut sql)[1].clone();
    let future_now = (now / 1000 + 7 * 86_400) as i64;
    let before_state = prior.state().unwrap();
    assert_eq!(
        held(&prior, 10318088),
        1,
        "old weekly jar still physically present"
    );
    assert_eq!(
        before_state["special_item_inventory_week"],
        source["SourceInventoryWeek"]
    );
    let effective_count = |s: &Value| {
        crate::period_inventory::effective_inventory(s, future_now)
            .iter()
            .filter(|i| i.1 == 10318088)
            .map(|i| i.2)
            .sum::<i64>()
    };
    assert_eq!(
        effective_count(&before_state),
        0,
        "old-week jar no longer effective"
    );
    let raw = physical(&mut sql);
    let docs = documents(&mut sql);
    request(&mut wire, &mut seq, 21, &jar_body());
    let frames = barrier(&mut wire, &mut seq);
    assert_eq!(frames.first().unwrap()[..3], [1, 21, 0]);
    assert_eq!(frames[0][16], 1);
    actual_packets(
        &frames,
        &expired_jar_frames.expect("actual original expired jar source receipt"),
        "future TCP source expired jar receipt",
    );
    let after = rows(&mut sql)[1].clone();
    assert_eq!(
        (
            bought(&after, 10318088),
            held(&prior, 10318087) - held(&after, 10318087),
            held(&prior, 10312876) - held(&after, 10312876),
            held(&after, 10318088),
            effective_count(&after.state().unwrap())
        ),
        (week + 1, 615, 100, 1, 1)
    );
    let mut expected_state = before_state;
    for item in expected_state["inventory"].as_array_mut().unwrap() {
        if item[0] == 121 {
            item[2] = json!(item[2].as_i64().unwrap() - 615);
        } else if item[0] == 123 {
            item[2] = json!(item[2].as_i64().unwrap() - 100);
        }
    }
    expected_state["chantri_mia_purchases"]["10318088"] = json!(week + 1);
    expected_state["special_item_inventory_week"] = source["FutureInventoryWeek"].clone();
    let mut expected_row = prior;
    expected_row.state_json = expected_state.to_string();
    assert_eq!(
        after, expected_row,
        "future TCP exact physical role and untouched fields"
    );
    let physical_after = physical(&mut sql);
    assert_eq!(physical_after.0[0], raw.0[0], "other role untouched");
    assert_eq!(physical_after.1, raw.1, "account untouched");
    assert_eq!(physical_after.2.1, raw.2.1, "global fixed pool untouched");
    assert_eq!(physical_after.2.0, raw.2.0 + 1);
    assert_eq!(documents(&mut sql), docs);
    drop(wire);
    game.stop();
    println!(
        "NATIVE_MIA_SHOP_PASS catalog=13 cases=76 commits=43 sendFaults=4 tcp=21 tcpCommits=8 sourceFuture=1 weekBoundary=1 nativeFuture=1"
    );
}
