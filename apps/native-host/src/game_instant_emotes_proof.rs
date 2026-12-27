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
    index: u8,
) -> (TcpStream, u16) {
    let auth = AuthService::new(store, pending);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":"instant_emote_owner","password":"economy-test-only","mac":mac})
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

#[test]
#[ignore = "actual C# emote commands and native TCP, isolated MySQL; Actions only"]
fn actual_csharp_instant_emotes_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("INSTANT_EMOTES_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let names = source["Names"].as_array().unwrap();
    assert_eq!(names.len(), 7);
    for (i, name) in names.iter().enumerate() {
        assert_eq!(name["Item"], 490020245 + i as i64);
        assert_eq!(
            name["Face"],
            crate::instant_emotes::face(490020245 + i as i64).unwrap()
        );
        assert_eq!(name["Range"], 65);
    }
    let db = std::env::var("RUST_INSTANT_EMOTES_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_instant_emotes_rust_")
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
    seed(&mut sql, &source["Initial"]);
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
    let (mut socket, mut seq) = join(addr, store.clone(), pending.clone(), "aabbccddee61", now, 0);
    let steps = source["Steps"].as_array().unwrap();
    assert_eq!(steps.len(), 27);
    let mut commits = 0;
    for step in steps {
        let name = step["Name"].as_str().unwrap();
        if name == "relogin-display" {
            request(&mut socket, &mut seq, 7, &[]);
            barrier(&mut socket, &mut seq);
            request(&mut socket, &mut seq, 4, &[0, 0]);
            let entry = barrier(&mut socket, &mut seq);
            assert!(entry.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
            assert!(entry.iter().any(|f| f[..3] == [0, 10, 6] && f[16] == 3));
            assert!(entry.iter().any(|f| f[..3] == [0, 9, 6]
                && f[16] == 3
                && f[17..].windows(4).any(|v| v == 410000054i32.to_le_bytes())));
            let actual = entry
                .iter()
                .filter(|f| {
                    f[0] == 0
                        && matches!(u16::from_le_bytes([f[1], f[2]]), 1545 | 1546)
                        && f[16] == 3
                })
                .collect::<Vec<_>>();
            let expected = source["RelogSkin"].as_array().unwrap();
            assert_eq!(
                actual.len(),
                expected.len(),
                "complete source relog type3 frames"
            );
            for (got, exp) in actual.into_iter().zip(expected) {
                let exp = decode(exp);
                assert_eq!(&got[..7], &exp[..7]);
                assert_eq!(&got[13..], &exp[13..]);
            }
        }
        compare(&mut sql, &step["Before"], &format!("{name} before"));
        let fault = step["SqlFault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER emote_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated emote failure'").unwrap();
        }
        request(
            &mut socket,
            &mut seq,
            step["Opcode"].as_u64().unwrap() as u16,
            &decode(&step["Body"]),
        );
        let actual = barrier(&mut socket, &mut seq);
        if fault {
            sql.query_drop("DROP TRIGGER emote_fault").unwrap();
        }
        let expected = step["Frames"].as_array().unwrap();
        assert_eq!(
            actual.len(),
            expected.len(),
            "{name}: source frame count {} vs {:?}",
            actual.len(),
            actual
                .iter()
                .map(|f| u16::from_le_bytes([f[1], f[2]]))
                .collect::<Vec<_>>()
        );
        for (got, exp) in actual.iter().zip(expected) {
            let exp = decode(exp);
            assert_eq!(&got[..7], &exp[..7], "{name}: header");
            assert_eq!(&got[13..], &exp[13..], "{name}: raw packet body");
        }
        compare(&mut sql, &step["After"], name);
        commits += usize::from(step["Saved"].as_bool().unwrap());
    }
    assert_eq!(commits, 8);
    let (mut peer, mut peer_seq) =
        join(addr, store.clone(), pending.clone(), "aabbccddee62", now, 1);
    let peers = source["Peers"].as_array().unwrap();
    assert_eq!(peers.len(), 6);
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
    fn check_scene(actual: Vec<Vec<u8>>, expected: &Value, name: &str) {
        let packets = actual
            .iter()
            .filter(|f| f[0] == 0 && u16::from_le_bytes([f[1], f[2]]) == 1523)
            .collect::<Vec<_>>();
        let expected = expected.as_array().unwrap();
        assert_eq!(
            packets.len(),
            expected.len(),
            "{name}: actual N1523 delivery"
        );
        for (got, exp) in packets.into_iter().zip(expected) {
            let exp = decode(exp);
            assert_eq!(&got[..7], &exp[..7], "{name}: same packet header");
            assert_eq!(&got[13..], &exp[13..], "{name}: same packet body");
        }
    }
    for step in peers {
        let name = step["Name"].as_str().unwrap();
        match step["Move"].as_str().unwrap() {
            "sender" => {
                request(&mut socket, &mut seq, 36, &decode(&step["Area"]));
                barrier(&mut socket, &mut seq);
            }
            "viewer" => {
                request(&mut peer, &mut peer_seq, 36, &decode(&step["Area"]));
                barrier(&mut peer, &mut peer_seq);
            }
            "none" => {}
            _ => panic!("unknown movement"),
        }
        barrier(&mut socket, &mut seq);
        barrier(&mut peer, &mut peer_seq);
        let before = physical(&mut sql);
        request(&mut socket, &mut seq, 1551, &410000054i32.to_le_bytes());
        check_scene(barrier(&mut socket, &mut seq), &step["Own"], name);
        check_scene(barrier(&mut peer, &mut peer_seq), &step["Peer"], name);
        assert_eq!(physical(&mut sql), before, "{name}: playback read-only");
    }
    for (opcode, body) in [
        (1715, &[][..]),
        (36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5]),
        (35, &[194, 1, 74, 1, 2, 0, 0]),
        (36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5]),
        (16, &[3, 0, 0, 0, 0]),
        (37, &[]),
    ] {
        request(&mut socket, &mut seq, opcode, body);
        let frames = barrier(&mut socket, &mut seq);
        if opcode == 16 {
            assert!(
                frames.iter().any(|f| f[..3] == [1, 16, 0] && f[16] == 1),
                "actual native dungeon C16"
            );
        }
    }
    barrier(&mut peer, &mut peer_seq);
    fn check_all(actual: Vec<Vec<u8>>, expected: &Value, name: &str) {
        let expected = expected.as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "{name}: all packet frames");
        for (got, exp) in actual.iter().zip(expected) {
            let exp = decode(exp);
            assert_eq!(&got[..7], &exp[..7], "{name}: header");
            assert_eq!(&got[13..], &exp[13..], "{name}: body");
        }
    }
    let dungeon = source["Dungeon"].as_array().unwrap();
    assert_eq!(dungeon.len(), 3);
    for step in dungeon {
        let name = step["Name"].as_str().unwrap();
        let before = physical(&mut sql);
        request(
            &mut socket,
            &mut seq,
            step["Opcode"].as_u64().unwrap() as u16,
            &decode(&step["Body"]),
        );
        check_all(barrier(&mut socket, &mut seq), &step["Frames"], name);
        assert!(
            barrier(&mut peer, &mut peer_seq).is_empty(),
            "{name}: no peer leakage"
        );
        assert_eq!(physical(&mut sql), before, "{name}: no mutation");
    }
    let role = row(&source["Initial"]["Characters"][0]);
    {
        let _gate = game.test_services.command_gate.lock().unwrap();
        assert_eq!(
            game.test_services.online.lock().unwrap().remove(&role.id),
            Some(1)
        );
    }
    let (fresh, _fresh_seq) = join(addr, store.clone(), pending.clone(), "aabbccddee63", now, 0);
    assert_eq!(
        game.test_services.online.lock().unwrap().get(&role.id),
        Some(&3)
    );
    let retired = source["Retired"].as_array().unwrap();
    assert_eq!(retired.len(), 3);
    for step in retired {
        let before = physical(&mut sql);
        request(
            &mut socket,
            &mut seq,
            step["Opcode"].as_u64().unwrap() as u16,
            &decode(&step["Body"]),
        );
        check_all(
            barrier(&mut socket, &mut seq),
            &step["Frames"],
            "actual retired",
        );
        assert_eq!(physical(&mut sql), before, "retired no mutation");
    }
    drop(fresh);
    drop(peer);
    drop(socket);
    game.stop();
    println!(
        "NATIVE_INSTANT_EMOTES_TCP_PASS steps=27 commits=8 names=7 peers=6 dungeon=3 retired=3"
    );
}
