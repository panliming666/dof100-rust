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
                &json!({"account":"terranium_sale_owner","password":"economy-test-only","mac":mac})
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
        assert_eq!(frame, exp, "{tag}: Terranium C22/N13 exact source frame");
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
fn rows(sql: &mut Conn) -> Vec<CharacterRecord> {
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    rows.iter()
        .map(|r| serde_json::from_str(r).unwrap())
        .collect()
}
fn stone(row: &CharacterRecord) -> i64 {
    row.state().unwrap()["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v[1] == 10158700)
        .map(|v| v[2].as_i64().unwrap())
        .sum()
}
fn gold(row: &CharacterRecord) -> i64 {
    row.state().unwrap()["gold"].as_i64().unwrap()
}
fn sold(row: &CharacterRecord) -> i64 {
    row.state().unwrap()["terranium_sale_count"]
        .as_i64()
        .unwrap_or(0)
}
fn sale_body(slot: u16, count: u32) -> Vec<u8> {
    let mut b = 609u32.to_le_bytes().to_vec();
    b.extend(u32::MAX.to_le_bytes());
    b.extend([1, 0]);
    b.extend(slot.to_le_bytes());
    b.extend(count.to_le_bytes());
    b.extend((u32::from(slot) + count).wrapping_mul(2).to_le_bytes());
    b
}
#[test]
#[ignore = "original F239 Terranium source window and account quota, native multi-client TCP; Actions only"]
fn actual_csharp_terranium_sale_tcp() {
    use crate::terranium_sale::{self, Context};
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("TERRANIUM_SALE_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Commits"], 14);
    assert_eq!(source["SendFaults"], 2);
    let db = std::env::var("RUST_TERRANIUM_SALE_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_terranium_sale_rust_")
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
    assert_eq!(cases.len(), 43);
    let mut commits = 0;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        seed(&mut sql, &case["Before"]);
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
        let mut window = None;
        let context = Context {
            selected: selected.as_ref(),
            owner,
            runtime: &runtime,
            window: None,
            now,
        };
        let mut packets = Vec::new();
        if case["Open"].as_bool().unwrap() {
            if let Some(p) = terranium_sale::query(
                &store,
                &context,
                &mut window,
                case["QueryOp"].as_u64().unwrap() as u16,
                &decode(&case["QueryBody"]),
            )
            .unwrap()
            {
                packets.push(p);
            }
        }
        compare_packets(&packets, &case["QueryFrames"], name);
        compare(
            &mut sql,
            &case["Before"],
            &format!("{name} query read-only"),
        );
        if case["InvalidateWindow"].as_bool().unwrap() {
            let mut clear = Vec::new();
            if let Some(p) =
                terranium_sale::query(&store, &context, &mut window, 885, &123u32.to_le_bytes())
                    .unwrap()
            {
                clear.push(p);
            }
            compare_packets(&clear, &case["ClearFrames"], name);
            compare(
                &mut sql,
                &case["Before"],
                &format!("{name} invalidating query read-only"),
            );
        }
        let sale_now = if case["StaleWindow"].as_bool().unwrap() {
            now + 86400
        } else {
            now
        };
        let context = Context {
            selected: selected.as_ref(),
            owner,
            runtime: &runtime,
            window: window.as_ref(),
            now: sale_now,
        };
        let fault = case["SaveFault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER terranium_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated terranium save failure'").unwrap();
        }
        let outcome = crate::sale::execute_with_terranium(
            &store,
            selected.as_ref(),
            owner,
            &decode(&case["Body"]),
            sale_now,
            Some(&context),
        );
        if fault {
            sql.query_drop("DROP TRIGGER terranium_fault").unwrap();
        }
        let outcome = outcome.unwrap_or_else(|e| panic!("{name}: execute {e:?}"));
        let committed = case["Committed"].as_bool().unwrap();
        assert_eq!(outcome.saved.is_some(), committed, "{name} save");
        assert_eq!(outcome.update_roster, committed);
        if case["StaleFresh"].as_bool().unwrap() {
            let saved = outcome.saved.as_ref().unwrap();
            assert_eq!(
                crate::quests::accepted_ids(&saved.character.state().unwrap()).unwrap(),
                vec![3181]
            );
        }
        commits += usize::from(committed);
        let mut packets = Vec::new();
        let mut attempts = 0;
        let fail = case["FailAfter"].as_i64().unwrap();
        let published = crate::sale::publish(outcome, sale_now, |p| {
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
            assert_eq!(attempts, fail + 1);
        }
        compare_packets(&packets, &case["Frames"], name);
        compare(&mut sql, &case["After"], name);
    }
    assert_eq!(commits, 14);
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
    let (mut first, mut first_seq) =
        join(addr, store.clone(), pending.clone(), "aabbccddee61", now, 0);
    let (mut second, mut second_seq) =
        join(addr, store.clone(), pending.clone(), "aabbccddee62", now, 1);
    let steps = source["Tcp"].as_array().unwrap();
    assert_eq!(steps.len(), 14);
    for (index, step) in steps.iter().enumerate() {
        if index == 11 {
            compare(
                &mut sql,
                &source["BeforeConcurrent"],
                "actual source race baseline",
            );
            let before = rows(&mut sql);
            let (_, _, world_before) = physical(&mut sql);
            let request_body = sale_body(121, 40);
            std::thread::scope(|threads| {
                threads.spawn(|| request(&mut first, &mut first_seq, 22, &request_body));
                threads.spawn(|| request(&mut second, &mut second_seq, 22, &request_body));
            });
            let f = barrier(&mut first, &mut first_seq);
            let s = barrier(&mut second, &mut second_seq);
            let native = [f, s];
            let winners = native
                .iter()
                .enumerate()
                .filter(|(_, f)| f.len() == 2 && f[0][16] == 1)
                .map(|(i, _)| i)
                .collect::<Vec<_>>();
            assert_eq!(winners.len(), 1, "actual concurrent same-account cap");
            let winner = winners[0];
            let lost = 1 - winner;
            assert_eq!(native[lost].len(), 3);
            assert_eq!(native[lost][0][16], 0);
            let source_race = source["Race"].as_array().unwrap();
            let source_winner = source_race
                .iter()
                .position(|f| f.as_array().unwrap().len() == 2)
                .unwrap();
            actual_packets(
                &native[lost],
                &source_race[1 - source_winner],
                "race rejected packet",
            );
            let after = rows(&mut sql);
            assert_eq!(sold(&after[0]) + sold(&after[1]), 70);
            assert_eq!(stone(&before[winner]) - stone(&after[winner]), 40);
            assert_eq!(gold(&after[winner]) - gold(&before[winner]), 40 * 6666);
            assert_eq!(sold(&after[winner]) - sold(&before[winner]), 40);
            assert_eq!(
                after[lost], before[lost],
                "concurrent losing role did not change"
            );
            let (_, _, world_after) = physical(&mut sql);
            assert_eq!(world_after.0, world_before.0 + 1);
            assert_eq!(world_after.1, world_before.1);
            if winner == source_winner {
                actual_packets(
                    &native[winner],
                    &source_race[source_winner],
                    "race winning packet",
                );
                compare(
                    &mut sql,
                    &source["AfterConcurrent"],
                    "source race same winner",
                );
            } else {
                let expected_gold = gold(&after[winner]) as u32;
                let ack = &native[winner][0][16..];
                let mut want = vec![1];
                want.extend(expected_gold.to_le_bytes());
                want.extend(1u32.to_le_bytes());
                want.push(0);
                want.extend(121u16.to_le_bytes());
                want.extend(40u32.to_le_bytes());
                assert_eq!(ack, &want);
                assert_eq!(&native[winner][1][..3], &[0, 13, 0]);
            }
        }
        let peer = step["Peer"].as_str().unwrap();
        let code = step["Opcode"].as_u64().unwrap() as u16;
        let (wire, seq) = if peer == "Second" {
            (&mut second, &mut second_seq)
        } else {
            (&mut first, &mut first_seq)
        };
        if peer == "Relog" {
            request(wire, seq, 7, &[]);
            barrier(wire, seq);
            request(wire, seq, 4, &[0, 0]);
            assert!(
                barrier(wire, seq)
                    .iter()
                    .any(|f| f[..3] == [1, 4, 0] && f[16] == 1)
            );
        }
        // Source captured any earlier cross-session frames independently.
        // Drain at the existing barrier and compare, never hide an extra
        // sale response or unsolicited activity packet.
        let pending = barrier(wire, seq);
        actual_packets(
            &pending,
            &step["Pending"],
            &format!("step {index} {peer} pre-command"),
        );
        let before = physical(&mut sql);
        request(wire, seq, code, &decode(&step["Body"]));
        let frames = barrier(wire, seq);
        if code != 36 {
            actual_packets(
                &frames,
                &step["Frames"],
                &format!("step {index} {peer} C{code}"),
            );
        }
        if index < 11 && step["Compare"].as_bool().unwrap() {
            compare(&mut sql, &step["After"], peer);
        }
        if index >= 11 {
            assert_eq!(
                physical(&mut sql),
                before,
                "{peer}: query or rejected sale zero writes"
            );
        }
    }
    // Cross the actual native service-day boundary with a live prior-day
    // window. Source direct stale-window and old-day counters were independently
    // verified above. Daily-fatigue housekeeping is not a sale credit.
    let mut area = vec![0; 20];
    area[..4].copy_from_slice(&54u32.to_le_bytes());
    area[5..7].copy_from_slice(&863u16.to_le_bytes());
    area[7..9].copy_from_slice(&82u16.to_le_bytes());
    area[9] = 5;
    request(&mut first, &mut first_seq, 36, &area);
    barrier(&mut first, &mut first_seq);
    request(&mut first, &mut first_seq, 707, &609u32.to_le_bytes());
    assert!(
        barrier(&mut first, &mut first_seq)
            .iter()
            .any(|f| f[..3] == [1, 195, 2] && f[16] == 1)
    );
    let prior = rows(&mut sql)[0].clone();
    clock.0.store(now + 86_400_000, Ordering::SeqCst);
    request(&mut first, &mut first_seq, 22, &sale_body(121, 1));
    let frames = barrier(&mut first, &mut first_seq);
    assert!(
        frames
            .iter()
            .any(|f| f[..3] == [1, 22, 0] && f[16..] == [0, 20, 0])
    );
    let after = rows(&mut sql)[0].clone();
    assert_eq!(
        (gold(&after), stone(&after), sold(&after)),
        (gold(&prior), stone(&prior), sold(&prior))
    );
    request(&mut first, &mut first_seq, 707, &609u32.to_le_bytes());
    let frames = barrier(&mut first, &mut first_seq);
    assert!(
        frames.iter().any(|f| f[..3] == [1, 195, 2]
            && f[16..] == [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
    );
    request(&mut first, &mut first_seq, 22, &sale_body(121, 1));
    let frames = barrier(&mut first, &mut first_seq);
    assert!(frames.iter().any(|f| f[..3] == [1, 22, 0] && f[16] == 1));
    let after = rows(&mut sql)[0].clone();
    assert_eq!(
        (
            gold(&after) - gold(&prior),
            stone(&prior) - stone(&after),
            sold(&after)
        ),
        (6666, 1, 1)
    );
    assert_ne!(after.state().unwrap()["earring_trade_day"], source["Today"]);
    drop(first);
    drop(second);
    game.stop();
    println!(
        "NATIVE_TERRANIUM_SALE_TCP_PASS cases=43 commits=14 sendFaults=2 tcp=14 raceWins=1 crossDay=1"
    );
}
