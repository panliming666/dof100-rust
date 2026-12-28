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
    credentials: (&str, &str),
) -> (TcpStream, u16) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":credentials.0,"password":credentials.1,"mac":mac})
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
#[test]
#[ignore = "actual original C18 handler plus native TCP and isolated MySQL; Actions only"]
fn actual_csharp_bag_delete_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("BAG_DELETE_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Commits"], 27);
    assert_eq!(source["Faults"], 2);
    assert_eq!(source["PaidReceipts"], 2);
    let db = std::env::var("RUST_BAG_DELETE_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_bag_delete_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let sql_user = std::env::var("RUST_BAG_DELETE_SQL_USER").unwrap();
    let test_account = std::env::var("RUST_BAG_DELETE_TEST_ACCOUNT").unwrap();
    let login_password = std::env::var("RUST_BAG_DELETE_LOGIN_PASSWORD").unwrap();
    fn random_suffix(value: &str, prefix: &str, n: usize) -> bool {
        value.strip_prefix(prefix).is_some_and(|v| {
            v.len() == n
                && v.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
    }
    assert!(random_suffix(&sql_user, "cn100_audit_", 12));
    assert!(random_suffix(&test_account, "delete_", 8));
    assert!(random_suffix(&password, "", 48) && random_suffix(&login_password, "", 48));
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                &sql_user,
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
            .user(Some(sql_user.clone()))
            .pass(Some(password)),
    )
    .unwrap();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 66);
    let mut commits = 0;
    let mut paid_receipts = 0;
    for case in cases {
        let tag = case["Name"].as_str().unwrap();
        println!("BAG_DELETE_CASE {tag}");
        assert!(case["Before"]["Accounts"][0]["Id"].as_str() == Some(test_account.as_str()));
        seed(&mut sql, &case["Before"]);
        let selected = case["Selected"].as_object().map(|_| row(&case["Selected"]));
        let context = crate::bag_delete::Context {
            current_owner: case["Authed"].as_bool().unwrap(),
            active_skill_payment_context: case["ActiveSkillContext"].as_bool().unwrap(),
            now: case["Now"].as_i64().unwrap(),
        };
        let save_fault = case["SaveFault"].as_bool().unwrap();
        if save_fault {
            sql.query_drop("CREATE TRIGGER bag_delete_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='bag delete isolated world save fault'").unwrap();
        }
        let result =
            crate::bag_delete::execute(&store, selected.as_ref(), &decode(&case["Body"]), &context);
        if save_fault {
            sql.query_drop("DROP TRIGGER bag_delete_fault").unwrap();
        }
        let result = result.unwrap_or_else(|e| panic!("{tag}: native execute {e:?}"));
        let paid = case["PaidSkillReceipt"].as_u64().unwrap() as u8;
        assert_eq!(
            result.paid_skill_cubes,
            (paid != 0).then_some(paid),
            "{tag}: source C18 paid receipt after actual save"
        );
        paid_receipts += usize::from(paid != 0);
        let committed = case["Committed"].as_bool().unwrap();
        assert_eq!(result.saved.is_some(), committed, "{tag}: save boundary");
        commits += usize::from(committed);
        let fail_after = case["FailAfter"].as_i64().unwrap();
        let mut sent = Vec::new();
        let mut attempts = 0;
        let published = crate::bag_delete::publish(&result.packets, |p| {
            let at = attempts;
            attempts += 1;
            if fail_after == at {
                return Err(io::Error::other("injected actual C18 publisher failure"));
            }
            sent.push(crate::town_entry::EntryPacket {
                class: p.class,
                opcode: p.opcode,
                body: p.body.clone(),
                compressed: p.compressed,
            });
            Ok(())
        });
        assert_eq!(published.is_err(), fail_after >= 0, "{tag}: send failure");
        if fail_after >= 0 {
            assert_eq!(attempts, fail_after + 1);
        }
        compare_packets(&sent, &case["Frames"], tag);
        compare(&mut sql, &case["After"], tag);
    }
    assert_eq!(commits, 27);
    assert_eq!(paid_receipts, 2);
    // Existing legal ordinary source item, but an opaque position-linked
    // legacy record must never be discarded by the modified path.
    let ordinary = cases
        .iter()
        .find(|c| c["Name"] == "ordinary-armor-single-copy")
        .unwrap();
    let mut opaque = ordinary["Before"].clone();
    let mut actor = row(&opaque["Characters"][0]);
    let mut state = actor.state().unwrap();
    state["unknown_slot_metadata"] = json!({"9":{"opaque":true}});
    actor.state_json = state.to_string();
    opaque["Characters"][0] = serde_json::to_value(&actor).unwrap();
    seed(&mut sql, &opaque);
    let guarded = crate::bag_delete::execute(
        &store,
        Some(&actor),
        &decode(&ordinary["Body"]),
        &crate::bag_delete::Context {
            current_owner: true,
            active_skill_payment_context: false,
            now: ordinary["Now"].as_i64().unwrap(),
        },
    )
    .unwrap();
    assert!(
        guarded.saved.is_none() && guarded.paid_skill_cubes.is_none() && guarded.packets.len() == 1
    );
    compare(&mut sql, &opaque, "ordinary opaque original-state retained");
    println!("NATIVE_BAG_DELETE_OPAQUE_UNCHANGED");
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
    let (mut old, mut old_seq) = join(
        addr,
        store.clone(),
        pending.clone(),
        "aabbccddee61",
        now,
        (&test_account, &login_password),
    );
    let steps = source["Tcp"].as_array().unwrap();
    assert_eq!(steps.len(), 8);
    let mut active = None;
    for step in steps {
        let peer = step["Peer"].as_str().unwrap();
        println!("BAG_DELETE_TCP_STEP {peer}");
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
            let pair = join(
                addr,
                store.clone(),
                pending.clone(),
                "aabbccddee62",
                now,
                (&test_account, &login_password),
            );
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
        let (wire, seq) = if peer == "Active" {
            let (wire, seq) = active.as_mut().unwrap();
            (wire, seq)
        } else {
            (&mut old, &mut old_seq)
        };
        request(wire, seq, 18, &decode(&step["Body"]));
        let actual = barrier(wire, seq);
        let expected = step["Frames"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "{peer} TCP C18");
        for (got, exp) in actual.iter().zip(expected) {
            let exp = decode(exp);
            assert_eq!(&got[..7], &exp[..7], "{peer} TCP C18 header");
            assert_eq!(&got[13..], &exp[13..], "{peer} TCP C18 body");
        }
        compare(&mut sql, &step["After"], peer);
    }
    drop(old);
    drop(active);
    game.stop();
    println!(
        "NATIVE_BAG_DELETE_TCP_PASS cases=66 commits={commits} paidSkill={paid_receipts} tcp=8"
    );
}
