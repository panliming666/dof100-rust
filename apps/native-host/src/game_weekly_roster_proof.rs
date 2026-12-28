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
pub(super) struct Clock(pub(super) u64);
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
pub(super) fn request(stream: &mut TcpStream, sequence: &mut u16, op: u16, body: &[u8]) {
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
pub(super) fn barrier(stream: &mut TcpStream, seq: &mut u16) -> Vec<Vec<u8>> {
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
pub(super) fn join(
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
                &json!({"account":"weekly_roster_owner","password":"economy-test-only","mac":mac})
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
    (stream, seq)
}
fn select(stream: &mut TcpStream, seq: &mut u16) {
    request(stream, seq, 4, &[0, 0]);
    let frames = barrier(stream, seq);
    assert!(frames.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1));
}
fn raw_snapshot(sql: &mut Conn) -> Vec<Vec<String>> {
    [
        "SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value",
        "SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value",
        "SELECT CONCAT(revision,':',globals_json) FROM cn100_world",
        "SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key",
    ].into_iter().map(|query| sql.query(query).unwrap()).collect()
}
fn check_cases(
    stream: &mut TcpStream,
    seq: &mut u16,
    source: &Value,
    phase: &str,
    sql: &mut Conn,
) -> (usize, usize, usize, usize) {
    use dof100_domain::native_encoded_name::{
        VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    };
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let cases: Vec<_> = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["Phase"] == phase)
        .collect();
    assert_eq!(cases.len(), 7);
    let before = raw_snapshot(sql);
    let (mut good, mut silent, mut failed) = (0, 0, 0);
    let members = source["Members"].as_array().unwrap();
    let unrelated = source["Other"].as_i64().unwrap();
    assert_eq!(members.len(), 26);
    assert!(
        members
            .iter()
            .all(|m| m["Id"].as_i64().unwrap() != unrelated)
    );
    for case in &cases {
        let body = decode(&case["Body"]);
        request(stream, seq, 781, &body);
        let actual = barrier(stream, seq);
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "{phase} C781 frame count");
        for (got, exp) in actual.iter().zip(expected) {
            let exp = decode(exp);
            assert_eq!(&got[..7], &exp[..7], "{phase} C781 header");
            assert_eq!(&got[13..], &exp[13..], "{phase} C781 body");
        }
        if actual.is_empty() {
            silent += 1;
        } else if actual[0][..3] == [0, 193, 2] {
            good += 1;
            let result = &actual[0][16..];
            assert_eq!(&result[..2], &[body[0], 26]);
            let mut offset = 2;
            for member in members {
                let length =
                    u32::from_le_bytes(result[offset..offset + 4].try_into().unwrap()) as usize;
                offset += 4;
                let name = codec.encode_text(member["Name"].as_str().unwrap()).unwrap();
                assert_eq!(&result[offset..offset + length], &name);
                offset += length;
                assert_eq!(result[offset], u8::from(member["Slot"] == 0));
                assert_eq!(
                    u16::from_le_bytes(result[offset + 1..offset + 3].try_into().unwrap()),
                    member["Level"].as_u64().unwrap() as u16
                );
                assert_eq!(
                    &result[offset + 3..offset + 7],
                    &[
                        member["Job"].as_u64().unwrap() as u8,
                        member["Branch"].as_u64().unwrap() as u8,
                        member["Stage"].as_u64().unwrap() as u8,
                        0,
                    ]
                );
                offset += 7;
            }
            assert_eq!(offset, result.len());
        } else {
            failed += 1;
            assert_eq!(actual[0][..3], [1, 13, 3]);
            assert!(matches!(&actual[0][16..], [0, 1, 0] | [0, 20, 0]));
        }
        assert_eq!(raw_snapshot(sql), before, "{phase} C781 no physical write");
    }
    (cases.len(), good, silent, failed)
}

#[test]
#[ignore = "actual source and native own-account C781 read-only weekly roster query, isolated MySQL, Actions only"]
fn actual_csharp_weekly_roster_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("WEEKLY_ROSTER_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Cases"].as_array().unwrap().len(), 70);
    assert_eq!(source["Positive"], 24);
    assert_eq!(source["Silent"], 14);
    assert_eq!(source["Failed"], 32);
    assert_eq!(source["Members"].as_array().unwrap().len(), 26);
    assert_eq!(source["Faults"], 3);
    let db = std::env::var("RUST_WEEKLY_ROSTER_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_weekly_roster_rust_")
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
    let initial = &source["Initial"];
    for (ordinal, a) in initial["Accounts"].as_array().unwrap().iter().enumerate() {
        let account: AccountRecord = serde_json::from_value(a.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>&account.id,"ordinal"=>ordinal as i32,"row"=>a.to_string()}).unwrap();
    }
    let rows: Vec<_> = initial["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(row)
        .collect();
    assert_eq!(rows.len(), 27);
    for (ordinal, c) in rows.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>c.id,"owner"=>&c.account_id,"slot"=>c.slot,"name"=>&c.name,"ordinal"=>ordinal as i32,"row"=>serde_json::to_string(c).unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].to_string()}).unwrap();
    let owner = source["Owner"].as_str().unwrap();
    assert_eq!(owner, "weekly_roster_owner");
    let own = store.adventure_candidate_roles(owner).unwrap();
    assert_eq!(own.len(), 26);
    assert!(own.iter().all(|r| r.account_id == owner));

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
    let (mut count, mut good, mut silent, mut failed) = (0, 0, 0, 0);
    let mut run = |w: &mut TcpStream, seq: &mut u16, phase: &str, sql: &mut Conn| {
        let (n, y, s, f) = check_cases(w, seq, &source, phase, sql);
        count += n;
        good += y;
        silent += s;
        failed += f;
    };
    let (mut old, mut old_seq) = join(addr, store.clone(), pending.clone(), "aabbccddee51", now);
    run(&mut old, &mut old_seq, "Roster", &mut sql);
    select(&mut old, &mut old_seq);
    run(&mut old, &mut old_seq, "TownAll", &mut sql);
    sql.query_drop("CREATE TRIGGER weekly_roster_no_world_write BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='read-only C781'").unwrap();
    sql.query_drop("CREATE TRIGGER weekly_roster_no_role_write BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='read-only C781 roles'").unwrap();
    run(&mut old, &mut old_seq, "TownWriteBlocked", &mut sql);
    sql.query_drop("DROP TRIGGER weekly_roster_no_world_write")
        .unwrap();
    sql.query_drop("DROP TRIGGER weekly_roster_no_role_write")
        .unwrap();
    request(&mut old, &mut old_seq, 7, &[]);
    barrier(&mut old, &mut old_seq);
    run(&mut old, &mut old_seq, "AfterC7", &mut sql);
    select(&mut old, &mut old_seq);
    run(&mut old, &mut old_seq, "TownRelog", &mut sql);
    request(&mut old, &mut old_seq, 7, &[]);
    barrier(&mut old, &mut old_seq);
    drop(old);
    let (mut active, mut active_seq) = join(addr, store.clone(), pending, "aabbccddee52", now);
    select(&mut active, &mut active_seq);
    run(&mut active, &mut active_seq, "Replacement", &mut sql);
    let preview_body = [7142u32.to_le_bytes().as_slice(), &[0]].concat();
    request(&mut active, &mut active_seq, 16, &preview_body);
    let entered = barrier(&mut active, &mut active_seq);
    assert!(entered.iter().any(|f| f[..3] == [1, 16, 0] && f[16] == 1));
    run(&mut active, &mut active_seq, "PreviewSelect", &mut sql);
    request(&mut active, &mut active_seq, 37, &[]);
    assert!(
        barrier(&mut active, &mut active_seq)
            .iter()
            .any(|f| f[..3] == [1, 37, 0] && f[16] == 1)
    );
    run(&mut active, &mut active_seq, "PreviewDungeon", &mut sql);
    request(&mut active, &mut active_seq, 42, &[]);
    assert!(
        barrier(&mut active, &mut active_seq)
            .iter()
            .any(|f| f[..3] == [1, 42, 0] && f[16] == 1)
    );
    for (op, body) in [
        (1715, &[][..]),
        (36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5][..]),
        (35, &[194, 1, 74, 1, 2, 0, 0][..]),
        (36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5][..]),
    ] {
        request(&mut active, &mut active_seq, op, body);
        barrier(&mut active, &mut active_seq);
    }
    request(&mut active, &mut active_seq, 16, &[3, 0, 0, 0, 0]);
    let entered = barrier(&mut active, &mut active_seq);
    assert!(entered.iter().any(|f| f[..3] == [1, 16, 0] && f[16] == 1));
    run(&mut active, &mut active_seq, "DungeonSelect", &mut sql);
    request(&mut active, &mut active_seq, 37, &[]);
    let loaded = barrier(&mut active, &mut active_seq);
    let load_ack = loaded.iter().find(|f| f[..3] == [1, 37, 0]).unwrap();
    let expected = decode(&source["DungeonLoadAck"]);
    assert_eq!(&load_ack[..7], &expected[..7]);
    assert_eq!(&load_ack[13..], &expected[13..]);
    run(&mut active, &mut active_seq, "Dungeon", &mut sql);
    assert_eq!((count, good, silent, failed), (70, 24, 14, 32));
    let before = raw_snapshot(&mut sql);
    let owned = store.adventure_candidate_roles(owner).unwrap();
    let selected = owned.iter().find(|r| r.slot == 0).unwrap();
    for body in [&[0][..], &[27][..], &[][..]] {
        let response = if let [region] = body {
            crate::adventure::weekly_roster_body(&owned, selected, *region).unwrap()
        } else {
            vec![0, 1, 0]
        };
        let mut attempts = 0;
        let err = crate::adventure::publish_weekly_roster(Some(&response), |_| {
            attempts += 1;
            Err(io::Error::other("isolated C781 send fault"))
        });
        assert!(err.is_err());
        assert_eq!(attempts, 1);
        assert_eq!(raw_snapshot(&mut sql), before);
    }
    drop(active);
    game.stop();
    println!(
        "NATIVE_WEEKLY_ROSTER_PASS cases=70 positive=24 silent=14 failed=32 members=26 sendFaults=3 dungeon=2 reselect=2 writeBlocked=1 previewRejects=14"
    );
}
