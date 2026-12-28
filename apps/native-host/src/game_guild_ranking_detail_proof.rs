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
    let game_password = std::env::var("GAME_FIXTURE_PASSWORD").unwrap();
    assert!(game_password.len() == 48 && game_password.bytes().all(|b| b.is_ascii_hexdigit()));
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":"guild_rank_actor","password":game_password,"mac":mac})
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
fn select(stream: &mut TcpStream, seq: &mut u16, slot: u16) {
    request(stream, seq, 4, &slot.to_le_bytes());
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
) -> usize {
    let cases: Vec<_> = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["Phase"] == phase)
        .collect();
    assert_eq!(cases.len(), 10);
    let before = raw_snapshot(sql);
    for case in &cases {
        let op = 1498;
        let body = decode(&case["Body"]);
        request(stream, seq, op, &body);
        let actual = barrier(stream, seq);
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(actual.len(), expected.len(), "{phase} C{op}");
        assert_eq!(actual.len(), 1);
        let exp = decode(&expected[0]);
        assert_eq!(&actual[0][..7], &exp[..7]);
        assert_eq!(&actual[0][13..], &exp[13..]);
        assert!(
            raw_snapshot(sql) == before,
            "{phase} C{op} raw physical state"
        );
    }
    cases.len()
}

#[test]
#[ignore = "actual source guild ranking and native TCP against isolated MySQL; Actions only"]
fn actual_csharp_guild_ranking_detail_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("GUILD_RANKING_DETAIL_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Faults"], 6);
    let variants = source["Variants"].as_array().unwrap();
    assert_eq!(variants.len(), 2);
    let db = std::env::var("RUST_GUILD_RANKING_DETAIL_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_guild_ranking_detail_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|id| { id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit()) })
    );
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                &user,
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
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    let now = source["Now"].as_u64().unwrap() * 1000;
    let mut count = 0;
    for variant in variants {
        let initial = &variant["Initial"];
        for tab in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
            sql.query_drop(format!("DELETE FROM {tab}")).unwrap();
        }
        for (ordinal, value) in initial["Accounts"].as_array().unwrap().iter().enumerate() {
            let account: AccountRecord = serde_json::from_value(value.clone()).unwrap();
            sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>&account.id,"ordinal"=>ordinal as i32,"row"=>value.to_string()}).unwrap();
        }
        let rows: Vec<_> = initial["Characters"]
            .as_array()
            .unwrap()
            .iter()
            .map(row)
            .collect();
        let member = rows
            .iter()
            .find(|r| r.account_id == "guild_rank_actor" && r.slot == 0)
            .unwrap();
        for (ordinal, c) in rows.iter().enumerate() {
            sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>c.id,"owner"=>&c.account_id,"slot"=>c.slot,"name"=>&c.name,"ordinal"=>ordinal as i32,"row"=>serde_json::to_string(c).unwrap()}).unwrap();
        }
        sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",params!{"rev"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].to_string()}).unwrap();
        assert_eq!(variant["Cases"].as_array().unwrap().len(), 60);
        let before = raw_snapshot(&mut sql);
        for (phase, body) in [
            ("Member", &[0, 0][..]),
            ("Member", &[255][..]),
            ("NonMember", &[0, 0][..]),
        ] {
            let case = variant["Cases"]
                .as_array()
                .unwrap()
                .iter()
                .find(|c| c["Phase"] == phase && decode(&c["Body"]) == body)
                .unwrap();
            let expected = decode(&case["Frames"][0]);
            let actor_slot = if phase == "Member" { 0 } else { 1 };
            let actor = rows
                .iter()
                .find(|r| r.account_id == "guild_rank_actor" && r.slot == actor_slot)
                .unwrap();
            let mut attempts = 0;
            let failure = crate::guild::publish_ranking(
                crate::guild::RankingRequest {
                    globals: &initial["Globals"],
                    roster: &rows,
                    row: Some(actor),
                    now: (now / 1000) as i64,
                    current_town_owner: true,
                    opcode: 1498,
                    body,
                },
                |actual| {
                    assert_eq!(actual, &expected[16..]);
                    attempts += 1;
                    Err(io::Error::other("rank detail source transport fault"))
                },
            );
            assert!(failure.is_err());
            assert_eq!(attempts, 1);
            assert!(
                raw_snapshot(&mut sql) == before,
                "ranking query modified persisted state"
            );
        }
        // The sibling C1499 route uses this same production publisher.
        for body in [[0, 0, 1, 0], [1, 1, 1, 0], [2, 0, 1, 0]] {
            let mut attempts = 0;
            let failure = crate::guild::publish_ranking(
                crate::guild::RankingRequest {
                    globals: &initial["Globals"],
                    roster: &rows,
                    row: Some(member),
                    now: (now / 1000) as i64,
                    current_town_owner: true,
                    opcode: 1499,
                    body: &body,
                },
                |_| {
                    attempts += 1;
                    Err(io::Error::other("rank search transport fault"))
                },
            );
            assert!(failure.is_err());
            assert_eq!(attempts, 1);
            assert!(
                raw_snapshot(&mut sql) == before,
                "ranking query modified persisted state"
            );
        }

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
        let mut preauth = TcpStream::connect(addr).unwrap();
        preauth
            .set_read_timeout(Some(Duration::from_secs(15)))
            .unwrap();
        frame(&mut preauth);
        let mut preauth_seq = 0;
        count += check_cases(&mut preauth, &mut preauth_seq, variant, "PreAuth", &mut sql);
        drop(preauth);
        let (mut old, mut old_seq) =
            join(addr, store.clone(), pending.clone(), "aabbccddee91", now);
        count += check_cases(&mut old, &mut old_seq, variant, "Roster", &mut sql);
        select(&mut old, &mut old_seq, 0);
        count += check_cases(&mut old, &mut old_seq, variant, "Member", &mut sql);
        let old_peer = {
            let _gate = game.test_services.command_gate.lock().unwrap();
            game.test_services
                .online
                .lock()
                .unwrap()
                .remove(&member.id)
                .unwrap()
        };
        let (mut active, mut active_seq) =
            join(addr, store.clone(), pending.clone(), "aabbccddee92", now);
        select(&mut active, &mut active_seq, 0);
        assert_ne!(
            game.test_services.online.lock().unwrap().get(&member.id),
            Some(&old_peer)
        );
        count += check_cases(&mut old, &mut old_seq, variant, "Retired", &mut sql);
        count += check_cases(&mut active, &mut active_seq, variant, "Member", &mut sql);
        request(&mut old, &mut old_seq, 7, &[]);
        barrier(&mut old, &mut old_seq);
        count += check_cases(&mut old, &mut old_seq, variant, "Roster", &mut sql);
        let (mut no_guild, mut no_guild_seq) =
            join(addr, store.clone(), pending, "aabbccddee93", now);
        select(&mut no_guild, &mut no_guild_seq, 1);
        count += check_cases(
            &mut no_guild,
            &mut no_guild_seq,
            variant,
            "NonMember",
            &mut sql,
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
        assert!(
            entered.iter().any(|f| f[..3] == [1, 16, 0] && f[16] == 1),
            "actual detail dungeon C16"
        );
        request(&mut active, &mut active_seq, 37, &[]);
        let loaded = barrier(&mut active, &mut active_seq);
        let ack = loaded
            .iter()
            .find(|f| f[..3] == [1, 37, 0])
            .expect("actual detail dungeon C37");
        let expected = decode(&variant["DungeonLoadAck"]);
        assert_eq!(&ack[..7], &expected[..7]);
        assert_eq!(&ack[13..], &expected[13..]);
        assert_eq!(&ack[16..], &[1]);
        count += check_cases(&mut active, &mut active_seq, variant, "Dungeon", &mut sql);
        drop(old);
        drop(active);
        drop(no_guild);
        game.stop();
    }
    assert_eq!(count, 160);
    println!("NATIVE_GUILD_RANKING_DETAIL_TCP_PASS variants=2 cases={count}");
}
