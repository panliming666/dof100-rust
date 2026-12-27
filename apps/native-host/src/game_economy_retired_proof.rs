use super::*;
use crate::{
    auth::AuthService,
    store::{AccountRecord, NativeMysqlConfig},
    unseal::{self, Seal},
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
                &json!({"account":"economy_retired","password":"economy-test-only","mac":mac})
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
fn apply_seal(row: &mut [u8], seal: &Seal) {
    row[71] = seal.count;
    row[72..81].fill(0);
    for (i, field) in [&seal.ids, &seal.w1, &seal.w2].into_iter().enumerate() {
        row[72 + i * 3..72 + i * 3 + field.len()].copy_from_slice(field);
    }
}
#[test]
#[ignore = "actual outer C# dispatch and retired native TCP socket against isolated MySQL; Actions only"]
fn actual_csharp_economy_retired_outer_dispatch_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("ECONOMY_RETIRED_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let db = std::env::var("RUST_ECONOMY_RETIRED_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_economy_retired_rust_")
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
    let initial = &source["Initial"];
    let account: AccountRecord = serde_json::from_value(initial["Account"].clone()).unwrap();
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,0,:row)",
        params! {"id"=>&account.id,"row"=>initial["Account"].to_string()},
    )
    .unwrap();
    let role = row(&initial["Role"]);
    let peer = row(&initial["Sibling"]);
    for (ordinal, c) in [&role, &peer].into_iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>c.id,"owner"=>&c.account_id,"slot"=>c.slot,"name"=>&c.name,"ordinal"=>ordinal as i32,"row"=>serde_json::to_string(c).unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].to_string()}).unwrap();
    let now = source["Now"].as_u64().unwrap() * 1000;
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
    let (mut old, mut old_seq) = join(addr, store.clone(), pending.clone(), "aabbccddee71", now);
    // Same test-only source registry replacement as the existing career
    // owner proof. Never clear Selected or close the old live socket.
    {
        let _gate = game.test_services.command_gate.lock().unwrap();
        assert_eq!(
            game.test_services.online.lock().unwrap().remove(&role.id),
            Some(1)
        );
    }
    let (mut active, mut active_seq) = join(addr, store.clone(), pending, "aabbccddee72", now);
    assert_eq!(
        game.test_services.online.lock().unwrap().get(&role.id),
        Some(&2)
    );
    let prior = store.account_snapshot(&account.id).unwrap();
    let mut observed = 0;
    for group in ["Retired", "Unselected"] {
        if group == "Unselected" {
            request(&mut old, &mut old_seq, 7, &[]);
            barrier(&mut old, &mut old_seq);
            assert_eq!(
                game.test_services.online.lock().unwrap().get(&role.id),
                Some(&2)
            );
        }
        let before = store.account_snapshot(&account.id).unwrap();
        let commands = source[group].as_array().unwrap();
        assert_eq!(commands.len(), 7);
        for case in commands {
            let op = case["Opcode"].as_u64().unwrap() as u16;
            request(&mut old, &mut old_seq, op, &decode(&case["Body"]));
            let actual = barrier(&mut old, &mut old_seq);
            let expected = case["Frames"].as_array().unwrap();
            assert_eq!(
                actual.len(),
                expected.len(),
                "{group} C{op}: exact outer dispatch frame count"
            );
            for (got, exp) in actual.iter().zip(expected) {
                let exp = decode(exp);
                assert_eq!(&got[..7], &exp[..7]);
                assert_eq!(&got[13..], &exp[13..]);
                observed += 1;
            }
            let after = store.account_snapshot(&account.id).unwrap();
            assert_eq!(after.characters, before.characters);
            assert_eq!(after.globals, before.globals);
            assert_eq!(after.revision, before.revision);
        }
    }
    assert_eq!(
        store.account_snapshot(&account.id).unwrap().characters,
        prior.characters
    );
    let commands = source["Current"].as_array().unwrap();
    assert_eq!(commands.len(), 3);
    for case in commands {
        let before = store.account_snapshot(&account.id).unwrap();
        let op = case["Opcode"].as_u64().unwrap() as u16;
        request(&mut active, &mut active_seq, op, &decode(&case["Body"]));
        let actual = barrier(&mut active, &mut active_seq);
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "active C{op}");
        let after = store.account_snapshot(&account.id).unwrap();
        assert_eq!(after.revision, before.revision + 1);
        assert_eq!(after.globals, before.globals);
        let current = after.characters.iter().find(|r| r.id == role.id).unwrap();
        let actual_state = current.state().unwrap();
        let seal: Seal = serde_json::from_value(actual_state["unsealed"]["9"].clone()).unwrap();
        let mut source_state = row(&case["After"]["Role"]).state().unwrap();
        let original_seal: Seal =
            serde_json::from_value(source_state["unsealed"]["9"].clone()).unwrap();
        assert!(
            unseal::valid_roll(20195, &seal).unwrap()
                && unseal::valid_roll(20195, &original_seal).unwrap()
        );
        source_state["unsealed"]["9"] = serde_json::to_value(&seal).unwrap();
        assert_eq!(
            actual_state, source_state,
            "active C{op} state except independently observed source roll"
        );
        for (got, exp) in actual.iter().zip(expected) {
            let mut exp = decode(exp);
            if exp[..3] == [0, 14, 0] && exp.get(19..21).is_some_and(|r| r == 9u16.to_le_bytes()) {
                apply_seal(&mut exp[19..], &seal);
            }
            if exp[..3] == [0, 13, 0] && exp.get(16) == Some(&0) && exp.len() >= 21 {
                for r in exp[21..].chunks_exact_mut(153) {
                    if r[..2] == 9u16.to_le_bytes() {
                        apply_seal(r, &seal);
                    }
                }
            }
            assert_eq!(&got[..7], &exp[..7]);
            assert_eq!(&got[13..], &exp[13..]);
            observed += 1;
        }
        assert_eq!(
            after.characters.iter().find(|r| r.id == peer.id).unwrap(),
            &peer
        );
    }
    drop(old);
    drop(active);
    game.stop();
    println!(
        "NATIVE_ECONOMY_RETIRED_OUTER_TCP_PASS retired=7 unselected=7 active=3 frames={observed}"
    );
}
