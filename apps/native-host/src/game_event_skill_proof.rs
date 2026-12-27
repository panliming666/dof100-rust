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
    mac: &str,
    now: u64,
) -> (TcpStream, u16) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":"event_skill_owner","password":"economy-test-only","mac":mac})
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
    request(&mut stream, &mut seq, 4, &[0, 0]);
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
        assert_eq!(frame, exp, "{tag}: C18/N13 exact source frame");
    }
}
fn receipt_matches(actual: Option<crate::event_skill::Receipt>, expected: &Value, tag: &str) {
    if expected.is_null() {
        assert!(actual.is_none(), "{tag}: consumed receipt");
    } else {
        let actual = actual.expect("source current receipt");
        assert_eq!(
            actual.character,
            u16::try_from(expected["Character"].as_u64().unwrap()).unwrap(),
            "{tag}: receipt role"
        );
        assert_eq!(
            u64::from(actual.dungeon),
            expected["Dungeon"].as_u64().unwrap(),
            "{tag}: receipt dungeon"
        );
        assert_eq!(
            u64::from(actual.map),
            expected["Room"].as_u64().unwrap(),
            "{tag}: receipt map"
        );
        assert_eq!(
            u64::from(actual.count),
            expected["Count"].as_u64().unwrap(),
            "{tag}: receipt amount"
        );
        assert_eq!(
            actual.tick,
            expected["At"].as_i64().unwrap(),
            "{tag}: observed source receipt time fixture"
        );
    }
}
fn previous_matches(actual: Option<crate::event_skill::Previous>, expected: &Value, tag: &str) {
    if expected.is_null() {
        assert!(actual.is_none(), "{tag}: no previous event");
    } else {
        let actual = actual.expect("recorded event dedupe");
        assert_eq!(
            u64::from(actual.character),
            expected["Character"].as_u64().unwrap()
        );
        assert_eq!(
            u64::from(actual.dungeon),
            expected["Dungeon"].as_u64().unwrap()
        );
        assert_eq!(actual.body.as_slice(), decode(&expected["Body"]));
        // C# samples monotonic time inside its handler after classification;
        // Rust uses its supplied classification tick. Both source times are
        // observed, not seeded into production. Dedupe results are compared.
    }
}
#[test]
#[ignore = "actual source C18/C38 paid receipt/title and fresh native TCP; isolated MySQL Actions only"]
fn actual_csharp_event_skill_receipt_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("EVENT_SKILL_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Steps"], 62);
    assert_eq!(source["TitleWrites"], 10);
    assert_eq!(source["PaidWrites"], 26);
    assert_eq!(source["SendFaults"], 1);
    let costs = source["Costs"].as_array().unwrap();
    assert_eq!(costs.len(), 777);
    for case in costs {
        let job = case["Job"].as_u64().unwrap() as u8;
        let skill = case["Skill"].as_u64().unwrap() as u16;
        assert!(crate::event_skill::consumes_cube(job, skill).unwrap());
        for paid in 0..=16 {
            assert_eq!(
                crate::event_skill::paid_cost(job, skill, paid).unwrap(),
                case["Allowed"].as_array().unwrap().contains(&json!(paid))
            );
        }
    }
    let db = std::env::var("RUST_EVENT_SKILL_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_event_skill_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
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
    assert_eq!(cases.len(), 27);
    let mut native_steps = 0;
    let mut title_writes = 0;
    let mut paid_writes = 0;
    let mut faults = 0;
    for case in cases {
        let name = case["Name"].as_str().unwrap();
        seed(&mut sql, &case["Initial"]);
        let actor = case["Actor"].as_u64().unwrap() as u16;
        let mut selected = case["Initial"]["Characters"]
            .as_array()
            .unwrap()
            .iter()
            .map(row)
            .find(|r| r.id == actor)
            .unwrap();
        let mut cached = store.account_snapshot(&selected.account_id).unwrap();
        let mut receipt = None;
        let mut previous = None;
        let mut last = case["Initial"].clone();
        for (index, step) in case["Steps"].as_array().unwrap().iter().enumerate() {
            let tag = format!("{name}/{index}");
            if step["Before"] != last {
                assert_eq!(name, "stale-hidden-positive-pool");
                assert_eq!(
                    step["Before"]["Revision"].as_i64().unwrap(),
                    last["Revision"].as_i64().unwrap() + 2
                );
                assert_eq!(
                    step["Before"]["Characters"], last["Characters"],
                    "same-count stale physical rows"
                );
                seed(&mut sql, &step["Before"]);
            }
            compare(&mut sql, &step["Before"], &tag);
            receipt_matches(receipt, &step["ReceiptBefore"], &tag);
            previous_matches(previous, &step["PreviousBefore"], &tag);
            let op = step["Opcode"].as_u64().unwrap() as u16;
            let body = decode(&step["Body"]);
            let c = &step["Context"];
            let phase = c["Phase"].as_str().unwrap();
            let dungeon = c["DungeonId"].as_u64().unwrap() as u32;
            let map = c["MapId"].as_u64().unwrap() as u32;
            let dead = c["PlayerDead"].as_bool().unwrap();
            let settled = c["SettlementStarted"].as_bool().unwrap();
            let now = c["Now"].as_i64().unwrap();
            let tick = c["Tick"].as_i64().unwrap();
            let accepted: Vec<u32> = serde_json::from_value(c["Accepted"].clone()).unwrap();
            let save_fault = step["SaveFault"].as_bool().unwrap();
            if save_fault {
                sql.query_drop("CREATE TRIGGER event_skill_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated event skill save fault'").unwrap();
            }
            let (saved, packets) = if op == 18 {
                receipt = None;
                let outcome = crate::bag_delete::execute(
                    &store,
                    Some(&selected),
                    &body,
                    &crate::bag_delete::Context {
                        current_owner: true,
                        active_skill_payment_context: phase == "Dungeon"
                            && dungeon != 0
                            && map != 0
                            && !dead
                            && !settled,
                        now,
                    },
                )
                .unwrap();
                if let Some(count) = outcome.paid_skill_cubes {
                    receipt = Some(crate::event_skill::Receipt {
                        character: selected.id,
                        dungeon,
                        map,
                        count,
                        tick: step["ReceiptAfter"]["At"].as_i64().unwrap(),
                    });
                }
                (outcome.saved, outcome.packets)
            } else {
                assert_eq!(op, 38);
                let outcome = crate::event_skill::execute(
                    &store,
                    Some(&selected),
                    Some(&cached),
                    &body,
                    &mut receipt,
                    &mut previous,
                    &crate::event_skill::Context {
                        current_owner: true,
                        phase,
                        dungeon,
                        map,
                        player_dead: dead,
                        settlement_started: settled,
                        tick,
                        now,
                        battle_pass_open: false,
                        accepted: &accepted,
                    },
                )
                .unwrap();
                (outcome.saved, outcome.packets)
            };
            if save_fault {
                sql.query_drop("DROP TRIGGER event_skill_fault").unwrap();
            }
            assert_eq!(
                saved.is_some(),
                step["Saved"].as_bool().unwrap(),
                "{tag}: source save boundary"
            );
            if let Some(saved) = saved {
                selected = saved.character;
                cached = saved.snapshot;
                if op == 18 {
                    paid_writes += 1;
                } else {
                    title_writes += 1;
                }
            }
            receipt_matches(receipt, &step["ReceiptAfter"], &tag);
            previous_matches(previous, &step["PreviousAfter"], &tag);
            let send_fault = step["SendFault"].as_i64().unwrap();
            let mut sent = Vec::new();
            let mut attempts = 0;
            let mut publish = |p: &crate::town_entry::EntryPacket| {
                let at = attempts;
                attempts += 1;
                if at == send_fault {
                    return Err(io::Error::other("event skill source failure"));
                }
                sent.push(crate::town_entry::EntryPacket {
                    class: p.class,
                    opcode: p.opcode,
                    body: p.body.clone(),
                    compressed: p.compressed,
                });
                Ok(())
            };
            let outcome = if op == 18 {
                crate::bag_delete::publish(&packets, &mut publish)
            } else {
                crate::event_skill::publish(&packets, &mut publish)
            };
            assert_eq!(
                outcome.is_err(),
                send_fault >= 0,
                "{tag}: source send failure"
            );
            if send_fault >= 0 {
                assert_eq!(attempts, send_fault + 1);
                faults += 1;
            }
            compare_packets(&sent, &step["Frames"], &tag);
            compare(&mut sql, &step["After"], &tag);
            last = step["After"].clone();
            native_steps += 1;
        }
    }
    assert_eq!(
        (native_steps, paid_writes, title_writes, faults),
        (62, 26, 10, 1)
    );
    seed(&mut sql, &source["TcpInitial"]);
    let role = row(&source["TcpInitial"]["Characters"][0]);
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
        Arc::new(Clock(now)),
    )
    .unwrap();
    let (mut old, mut old_seq) = join(addr, store.clone(), pending.clone(), "aabbccddee61", now);
    for (op, body) in [
        (1715, &[][..]),
        (36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5][..]),
        (35, &[194, 1, 74, 1, 2, 0, 0][..]),
        (36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5][..]),
    ] {
        request(&mut old, &mut old_seq, op, body);
        barrier(&mut old, &mut old_seq);
    }
    request(&mut old, &mut old_seq, 16, &[3, 0, 0, 0, 0]);
    assert!(
        barrier(&mut old, &mut old_seq)
            .iter()
            .any(|f| f[..3] == [1, 16, 0] && f[16] == 1)
    );
    request(&mut old, &mut old_seq, 37, &[]);
    assert!(
        barrier(&mut old, &mut old_seq)
            .iter()
            .any(|f| f[..3] == [1, 37, 0] && f[16] == 1)
    );
    let steps = source["Tcp"].as_array().unwrap();
    assert_eq!(steps.len(), 9);
    let mut active = None;
    for step in steps {
        let peer = step["Peer"].as_str().unwrap();
        if peer == "Retired" {
            let old_peer = {
                let _gate = game.test_services.command_gate.lock().unwrap();
                game.test_services
                    .online
                    .lock()
                    .unwrap()
                    .remove(&role.id)
                    .unwrap()
            };
            let pair = join(addr, store.clone(), pending.clone(), "aabbccddee62", now);
            assert_ne!(
                game.test_services.online.lock().unwrap().get(&role.id),
                Some(&old_peer)
            );
            active = Some(pair);
        }
        if peer == "AfterC7" {
            request(&mut old, &mut old_seq, 7, &[]);
            barrier(&mut old, &mut old_seq);
        }
        let (wire, seq) = if peer == "New" {
            let (wire, seq) = active.as_mut().unwrap();
            (wire, seq)
        } else {
            (&mut old, &mut old_seq)
        };
        let op = step["Opcode"].as_u64().unwrap() as u16;
        compare(&mut sql, &step["Before"], peer);
        request(wire, seq, op, &decode(&step["Body"]));
        let actual = barrier(wire, seq);
        let expected = step["Frames"].as_array().unwrap();
        assert_eq!(
            actual.len(),
            expected.len(),
            "{peer} C{op} real frame count"
        );
        for (got, exp) in actual.iter().zip(expected) {
            let exp = decode(exp);
            assert_eq!(&got[..7], &exp[..7], "{peer} C{op} header");
            assert_eq!(&got[13..], &exp[13..], "{peer} C{op} body");
        }
        compare(&mut sql, &step["After"], peer);
    }
    drop(old);
    drop(active);
    game.stop();
    println!(
        "NATIVE_EVENT_SKILL_TCP_PASS costs=777 cases=27 steps={native_steps} paidWrites={paid_writes} titleWrites={title_writes} sendFaults={faults} tcp=9"
    );
}
