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
                &json!({"account":"terranium_buy_owner","password":"economy-test-only","mac":mac})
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
        assert_eq!(frame, exp, "{tag}: Terranium C21/N14 exact source frame");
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
fn stone(row: &CharacterRecord) -> i64 {
    row.state().unwrap()["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v[1] == 10158700)
        .map(|v| v[2].as_i64().unwrap())
        .sum()
}
fn ore(row: &CharacterRecord) -> i64 {
    row.state().unwrap()["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v[1] == 10312876)
        .map(|v| v[2].as_i64().unwrap())
        .sum()
}
fn refined(row: &CharacterRecord) -> i64 {
    row.state().unwrap()["inventory"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v[1] == 10158964)
        .map(|v| v[2].as_i64().unwrap())
        .sum()
}
fn gold(row: &CharacterRecord) -> i64 {
    row.state().unwrap()["gold"].as_i64().unwrap()
}

fn bought(row: &CharacterRecord) -> i64 {
    row.state().unwrap()["earring_trade_count"]
        .as_i64()
        .unwrap_or(0)
}
fn buy_body(count: u32) -> Vec<u8> {
    let mut b = 10158700u32.to_le_bytes().to_vec();
    b.extend(count.to_le_bytes());
    b.extend(u32::MAX.to_le_bytes());
    b.extend(609u32.to_le_bytes());
    b.push(1);
    b
}
#[test]
#[ignore = "original F237 Gold purchase, source window quota, real two-role TCP and isolated MySQL; Actions only"]
fn actual_csharp_terranium_gold_buy_tcp() {
    use crate::terranium_sale::{self, Context};
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("TERRANIUM_GOLD_BUY_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Commits"], 37);
    assert_eq!(source["SendFaults"], 6);
    assert_eq!(source["Capacity"], i32::MAX);
    assert_eq!(source["OreCapacity"], i32::MAX);
    assert_eq!(source["RefinedCapacity"], i32::MAX);
    let db = std::env::var("RUST_TERRANIUM_GOLD_BUY_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_terranium_gold_buy_rust_")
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
    assert_eq!(cases.len(), 85);
    let mut refined_cases = 0;
    let mut refined_commits = 0;
    let mut ore_cases = 0;
    let mut ore_commits = 0;
    let mut commits = 0;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        seed(&mut sql, &case["Before"]);
        let selected = case["Selected"].as_object().map(|_| row(&case["Selected"]));
        let owner = case["Authed"].as_bool().unwrap();
        let runtime = crate::room_loading::RoomRuntime {
            phase: "Town".into(),
            town: 54,
            area: 0,
            x: 863,
            y: 82,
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
        if case["Open"].as_bool().unwrap()
            && let Some(p) = terranium_sale::query(
                &store,
                &context,
                &mut window,
                case["QueryOp"].as_u64().unwrap() as u16,
                &(case["Npc"].as_u64().unwrap() as u32).to_le_bytes(),
            )
            .unwrap()
        {
            packets.push(p);
        }
        compare_packets(&packets, &case["QueryFrames"], name);
        compare(
            &mut sql,
            &case["Before"],
            &format!("{name} query read-only"),
        );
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
            sql.query_drop("CREATE TRIGGER terranium_buy_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated terranium purchase fault'").unwrap();
        }
        let outcome = crate::terranium_purchase::execute(
            &store,
            &context,
            &decode(&case["Body"]),
            case["SelectedFixedRevision"].as_i64(),
        );
        if fault {
            sql.query_drop("DROP TRIGGER terranium_buy_fault").unwrap();
        }
        let outcome = outcome.unwrap_or_else(|e| panic!("{name}: execute {e:?}"));
        let committed = case["Committed"].as_bool().unwrap();
        assert_eq!(outcome.saved.is_some(), committed, "{name}: save");
        commits += usize::from(committed);
        if name.starts_with("ore-") {
            ore_cases += 1;
            ore_commits += usize::from(committed);
        }
        let mut packets = Vec::new();
        let mut attempts = 0;
        let fail = case["FailAfter"].as_i64().unwrap();
        let published = crate::terranium_purchase::publish(outcome, sale_now, |p| {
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
        if name.starts_with("refine-") {
            refined_cases += 1;
            refined_commits += usize::from(committed);
            if committed {
                let previous = row(&case["Before"]["Characters"][0]);
                let actual = rows(&mut sql)[0].clone();
                let body = decode(&case["Body"]);
                let qty = i64::from(u32::from_le_bytes(body[4..8].try_into().unwrap()));
                assert_eq!(
                    (
                        stone(&previous) - stone(&actual),
                        refined(&actual) - refined(&previous),
                        gold(&actual) - gold(&previous)
                    ),
                    (qty * 10, qty, 0),
                    "{name}"
                );
                let before_state = previous.state().unwrap();
                let after_state = actual.state().unwrap();
                for key in [
                    "earring_trade_day",
                    "earring_trade_count",
                    "terranium_sale_count",
                ] {
                    assert_eq!(
                        before_state.get(key),
                        after_state.get(key),
                        "{name} no raw quota reservation"
                    );
                }
            }
        }
    }
    assert_eq!(commits, 37);
    assert_eq!((refined_cases, refined_commits), (25, 12));
    assert_eq!((ore_cases, ore_commits), (22, 9));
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
    assert_eq!(steps.len(), 21);
    for (index, step) in steps.iter().enumerate() {
        if index == 15 {
            actual_packets(
                &barrier(&mut first, &mut first_seq),
                &source["RacePending"][0],
                "first pre-race scene",
            );
            actual_packets(
                &barrier(&mut second, &mut second_seq),
                &source["RacePending"][1],
                "second pre-race scene",
            );
            compare(
                &mut sql,
                &source["BeforeConcurrent"],
                "source concurrent buy baseline",
            );
            let before = rows(&mut sql);
            let (_, _, world_before) = physical(&mut sql);
            let request_body = buy_body(200);
            std::thread::scope(|threads| {
                threads.spawn(|| request(&mut first, &mut first_seq, 21, &request_body));
                threads.spawn(|| request(&mut second, &mut second_seq, 21, &request_body));
            });
            let native = [
                barrier(&mut first, &mut first_seq),
                barrier(&mut second, &mut second_seq),
            ];
            let winners = native
                .iter()
                .enumerate()
                .filter(|(_, f)| f.len() == 2 && f[0][16] == 1)
                .map(|(i, _)| i)
                .collect::<Vec<_>>();
            assert_eq!(winners.len(), 1, "actual concurrent account limit");
            let winner = winners[0];
            let lost = 1 - winner;
            let source_race = source["Race"].as_array().unwrap();
            let source_winner = source_race
                .iter()
                .position(|f| f.as_array().unwrap().len() == 2)
                .unwrap();
            actual_packets(
                &native[lost],
                &source_race[1 - source_winner],
                "race denied",
            );
            let after = rows(&mut sql);
            assert_eq!(bought(&after[0]) + bought(&after[1]), 2800);
            assert_eq!(stone(&after[winner]) - stone(&before[winner]), 200);
            assert_eq!(gold(&before[winner]) - gold(&after[winner]), 200 * 8332);
            assert_eq!(bought(&after[winner]) - bought(&before[winner]), 200);
            assert_eq!(after[lost], before[lost], "losing role raw unchanged");
            let (_, _, world_after) = physical(&mut sql);
            assert_eq!(world_after.0, world_before.0 + 1);
            assert_eq!(world_after.1, world_before.1);
            if winner == source_winner {
                actual_packets(
                    &native[winner],
                    &source_race[source_winner],
                    "source race same winner",
                );
                compare(
                    &mut sql,
                    &source["AfterConcurrent"],
                    "source race same winner raw",
                );
            } else {
                // The only nondeterministic fact is which role won. Preserve
                // every actual source byte except its independently calculated
                // winning Gold and exact resulting stack count.
                let mut expected: Vec<Vec<u8>> = source_race[source_winner]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(decode)
                    .collect();
                let row = after[winner].state().unwrap();
                let qty = row["inventory"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|r| r[0] == 121 && r[1] == 10158700)
                    .unwrap()[2]
                    .as_i64()
                    .unwrap() as u32;
                expected[0][17..21].copy_from_slice(&(gold(&after[winner]) as u32).to_le_bytes());
                expected[0][39..43].copy_from_slice(&qty.to_le_bytes());
                expected[1][25..29].copy_from_slice(&qty.to_le_bytes());
                for (got, want) in native[winner].iter().zip(&expected) {
                    assert_eq!(&got[..7], &want[..7]);
                    assert_eq!(&got[13..], &want[13..]);
                }
            }
        }
        let peer = step["Peer"].as_str().unwrap();
        let code = step["Opcode"].as_u64().unwrap() as u16;
        let (wire, seq) = if matches!(peer, "Second" | "RelogSecond") {
            (&mut second, &mut second_seq)
        } else {
            (&mut first, &mut first_seq)
        };
        if matches!(peer, "Relog" | "RelogSecond") {
            request(wire, seq, 7, &[]);
            barrier(wire, seq);
            request(wire, seq, 4, &[u8::from(peer == "RelogSecond"), 0]);
            assert!(
                barrier(wire, seq)
                    .iter()
                    .any(|f| f[..3] == [1, 4, 0] && f[16] == 1)
            );
        }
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
        if index < 15 && step["Compare"].as_bool().unwrap() {
            compare(&mut sql, &step["After"], peer);
        }
        if index == 6 {
            let after = rows(&mut sql);
            let source_before = row(&step["Before"]["Characters"][1]);
            assert_eq!(
                (
                    bought(&after[0]) + bought(&after[1]),
                    ore(&source_before) - ore(&after[1]),
                    stone(&after[1]) - stone(&source_before),
                    gold(&after[1]) - gold(&source_before)
                ),
                (2600, 600, 600, 0)
            );
        }
        if index == 11 {
            let after = rows(&mut sql);
            let previous = row(&step["Before"]["Characters"][0]);
            assert_eq!(
                (
                    bought(&after[0]) + bought(&after[1]),
                    stone(&previous) - stone(&after[0]),
                    refined(&after[0]) - refined(&previous),
                    gold(&after[0]) - gold(&previous)
                ),
                (2600, 20, 2, 0)
            );
        }
        if index >= 15 && code != 36 {
            assert_eq!(
                physical(&mut sql),
                before,
                "{peer}: exhausted cap read/rejection"
            );
        }
    }
    // Current window was opened on the exhausted prior day. Advance the
    // actual native service clock, reject stale window, then reopen and buy.
    let prior = rows(&mut sql)[0].clone();
    clock.0.store(now + 86_400_000, Ordering::SeqCst);
    request(&mut first, &mut first_seq, 21, &buy_body(1));
    let frames = barrier(&mut first, &mut first_seq);
    assert!(
        frames
            .iter()
            .any(|f| f[..3] == [1, 21, 0] && f[16..] == [0, 4, 0])
    );
    let after = rows(&mut sql)[0].clone();
    assert_eq!(
        (gold(&after), stone(&after), bought(&after)),
        (gold(&prior), stone(&prior), bought(&prior))
    );
    request(&mut first, &mut first_seq, 707, &609u32.to_le_bytes());
    let frames = barrier(&mut first, &mut first_seq);
    assert!(
        frames.iter().any(|f| f[..3] == [1, 195, 2]
            && f[16..] == [1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])
    );
    request(&mut first, &mut first_seq, 21, &buy_body(1));
    let frames = barrier(&mut first, &mut first_seq);
    assert!(frames.iter().any(|f| f[..3] == [1, 21, 0] && f[16] == 1));
    let after = rows(&mut sql)[0].clone();
    assert_eq!(
        (
            gold(&prior) - gold(&after),
            stone(&after) - stone(&prior),
            bought(&after)
        ),
        (8332, 1, 1)
    );
    assert_ne!(after.state().unwrap()["earring_trade_day"], source["Today"]);
    drop(first);
    drop(second);
    game.stop();

    // Independent F009 connection: preserve ordinary unknown-shop rejection
    // as an explicitly recorded gap rather than misclassify it as Terranium.
    seed(&mut sql, &source["WindowInitial"]);
    let window_now = source["WindowNow"].as_u64().unwrap() * 1000;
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
        Arc::new(Clock(std::sync::atomic::AtomicU64::new(window_now))),
    )
    .unwrap();
    let (mut wire, mut seq) = join(addr, store.clone(), pending, "aabbccddee63", window_now, 0);
    let window_steps = source["WindowSteps"].as_array().unwrap();
    assert_eq!(window_steps.len(), 42);
    assert_eq!(source["WindowCommits"], 4);
    assert_eq!(source["OrdinaryRejects"], 7);
    let mut window_commits = 0;
    let mut ordinary_gap = 0;
    let mut ordinary_rejects = 0;
    for (index, step) in window_steps.iter().enumerate() {
        let code = step["Opcode"].as_u64().unwrap() as u16;
        let body = decode(&step["Body"]);
        let kind = step["Kind"].as_str().unwrap();
        let label = format!("F009 step {index} C{code} {kind}");
        actual_packets(&barrier(&mut wire, &mut seq), &step["Pending"], &label);
        let before = physical(&mut sql);
        let before_documents = documents(&mut sql);
        request(&mut wire, &mut seq, code, &body);
        let frames = barrier(&mut wire, &mut seq);
        match kind {
            "move" => {
                // C36 surrounding town appearances are covered by the town
                // movement oracle. The next business command proves the old
                // window was invalidated, including returning to its NPC.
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
            "ordinary-reject" => {
                assert!(!terranium_sale::purchase_request(&body), "{label}");
                assert!(body.len() != 17 || body[16] != 0, "{label}");
                actual_packets(&frames, &step["Frames"], &label);
                assert_eq!(frames.len(), 1, "{label}");
                assert_eq!(&frames[0][16..], &[0, 4, 0], "{label}");
                assert_eq!(physical(&mut sql), before, "{label}");
                compare(&mut sql, &step["After"], &label);
                ordinary_rejects += 1;
            }
            "ordinary-gap" => {
                assert!(!terranium_sale::purchase_request(&body), "{label}");
                assert_eq!((body.len(), body[16]), (17, 0), "{label}");
                let expected = step["Frames"].as_array().unwrap();
                assert_eq!(expected.len(), 1);
                let src = decode(&expected[0]);
                assert_eq!(&src[..3], &[1, 21, 0]);
                assert_eq!(&src[16..], &[0, 4, 0]);
                assert!(
                    frames.is_empty(),
                    "known unrelated shop fallback gap {label}"
                );
                ordinary_gap += 1;
                assert_eq!(physical(&mut sql), before, "{label}");
                compare(&mut sql, &step["After"], &label);
            }
            _ => {
                actual_packets(&frames, &step["Frames"], &label);
                let after = physical(&mut sql);
                if kind == "commit" {
                    window_commits += 1;
                    assert_eq!(after.2.0, before.2.0 + 1, "{label}");
                } else {
                    assert_eq!(after, before, "{label} no raw write");
                }
                compare(&mut sql, &step["After"], &label);
            }
        }
        assert_eq!(
            documents(&mut sql),
            before_documents,
            "{label}: no document write"
        );
    }
    assert_eq!((window_commits, ordinary_rejects, ordinary_gap), (4, 7, 1));
    let final_roles = rows(&mut sql);
    assert_eq!(
        (
            bought(&final_roles[0]),
            gold(&final_roles[0]),
            stone(&final_roles[0])
        ),
        (2, 50_000_000 - 2 * 8332, 87)
    );
    assert_eq!(
        (
            bought(&final_roles[1]),
            gold(&final_roles[1]),
            ore(&final_roles[1]),
            stone(&final_roles[1])
        ),
        (1, 50_000_000 + 6666, 9, 85)
    );
    drop(wire);
    game.stop();
    println!(
        "NATIVE_TERRANIUM_GOLD_BUY_TCP_PASS cases=85 commits=37 sendFaults=6 tcp=21 raceWins=1 ore=22 mixed=1 refined=25 crossDay=1 window=42 windowCommits=4 ordinaryRejects=7 ordinaryGap=1"
    );
}
