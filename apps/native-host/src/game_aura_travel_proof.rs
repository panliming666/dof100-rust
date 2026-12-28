//! Real authenticated source and Rust ordinary town reentry. Compare original
//! stage order and actual scene / inventory receipts without a second C4.
use super::game_weekly_roster_proof::{barrier, join, request};
use super::*;
use crate::store::{AccountRecord, NativeMysqlConfig};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::sync::atomic::{AtomicI64, AtomicU64};
struct Clock {
    wall: AtomicU64,
    tick: AtomicI64,
}
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.wall.load(Ordering::SeqCst))
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.tick.load(Ordering::SeqCst))
    }
}
fn seed(sql: &mut Conn, snapshot: &Value) {
    for (ordinal, raw) in snapshot["Accounts"].as_array().unwrap().iter().enumerate() {
        let row: AccountRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>row.id,"ordinal"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
    }
    for (ordinal, raw) in snapshot["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let row: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",params!{"rev"=>snapshot["Revision"].as_i64().unwrap(),"globals"=>snapshot["Globals"].to_string()}).unwrap();
    for document in snapshot["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>document["Key"].as_str().unwrap(),"revision"=>document["Revision"].as_i64().unwrap(),"payload"=>document["Payload"].to_string()}).unwrap();
    }
}
fn completed_quests(frame: &[u8]) -> Vec<u8> {
    use std::io::Read;
    assert_eq!(frame[15], 1);
    let mut decoded = Vec::new();
    flate2::read::ZlibDecoder::new(&frame[16..])
        .read_to_end(&mut decoded)
        .unwrap();
    assert_eq!(decoded.len(), 30004);
    decoded
}
fn tag(frame: &[u8]) -> (u8, u16, usize) {
    let opcode = u16::from_le_bytes([frame[1], frame[2]]);
    // Source .NET zlib and Rust flate2 encode N342 differently in some
    // fixtures. Require equal decompressed payload and compression flag,
    // not a particular compressed byte count unrelated to this refactor.
    (
        frame[0],
        opcode,
        if frame[0] == 0 && opcode == 342 {
            completed_quests(frame).len()
        } else {
            frame.len()
        },
    )
}
fn stable(frame: &[u8]) -> bool {
    let (class, op, _) = tag(frame);
    class == 1 && op == 462 || class == 0 && matches!(op, 13 | 19 | 23 | 24 | 488)
}
#[test]
#[ignore = "actual normally authenticated source and native host local fixtures only"]
fn native_aura_travel_tcp() {
    let db = std::env::var("RUST_AURA_TRAVEL_TCP_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_aura_travel_tcp_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_AURA_TRAVEL_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 13);
    let now = cases[0]["Now"].as_u64().unwrap() * 1000;
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &db,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = Arc::new(NativeMysqlStore::initialize_empty(config()).unwrap());
    let pending = Arc::new(PendingLogins::default());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(db.clone()))
            .user(Some("cn100_audit"))
            .pass(Some(password.clone())),
    )
    .unwrap();
    seed(&mut sql, &source["Initial"]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let clock = Arc::new(Clock {
        wall: AtomicU64::new(now),
        tick: AtomicI64::new(10000),
    });
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20197,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let (mut stream, mut seq) = join(addr, store.clone(), pending, "aabbccddef02", now);
    let mut travels = 0;
    let mut c4 = 0;
    for case in cases {
        clock
            .wall
            .store(case["Now"].as_u64().unwrap() * 1000, Ordering::SeqCst);
        clock.tick.fetch_add(100, Ordering::SeqCst);
        let label = case["Label"].as_str().unwrap();
        let op = case["Op"].as_u64().unwrap() as u16;
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let expected: Vec<_> = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| STANDARD.decode(s.as_str().unwrap()).unwrap())
            .collect();
        request(&mut stream, &mut seq, op, &body);
        let actual = barrier(&mut stream, &mut seq);
        assert_eq!(
            actual.iter().map(|p| tag(p)).collect::<Vec<_>>(),
            expected.iter().map(|p| tag(p)).collect::<Vec<_>>(),
            "{label}: complete source packet shape/order"
        );
        for (got, want) in actual.iter().zip(&expected) {
            if tag(want).0 == 0 && tag(want).1 == 342 {
                assert_eq!(
                    completed_quests(got),
                    completed_quests(want),
                    "{label}: exact decompressed completed-quests frame"
                );
            }
            if stable(want) {
                assert_eq!(
                    &got[13..],
                    &want[13..],
                    "{label}: exact scene, feedback and ack"
                )
            }
        }
        if op == 4 {
            c4 += 1;
            assert!(actual.iter().any(|p| p[..3] == [1, 4, 0] && p[16] == 1))
        }
        if op == 462 && case["Success"].as_bool().unwrap() {
            travels += 1;
            assert!(
                !actual
                    .iter()
                    .any(|p| p[..3] == [1, 4, 0] || p[..3] == [0, 1, 0])
            );
            let data = store.account_snapshot("weekly_roster_owner").unwrap();
            let role = data.characters.iter().find(|r| r.name == "AuraA").unwrap();
            let expected: CharacterRecord = case["After"]["Characters"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| serde_json::from_value::<CharacterRecord>(v.clone()).unwrap())
                .find(|r| r.name == "AuraA")
                .unwrap();
            for key in [
                "inventory",
                "equipment",
                "worn_avatars",
                "last_public_town",
                "cera",
                "gold",
            ] {
                assert_eq!(
                    role.state().unwrap().get(key),
                    expected.state().unwrap().get(key),
                    "{label}: source state {key}"
                );
            }
        }
    }
    assert_eq!(travels, 4);
    assert_eq!(c4, 2);
    // Actual ordinary party creation, not a test override or request-supplied
    // party flag. Unverified party travel leaves inventory and scene unchanged.
    request(&mut stream, &mut seq, 7, &[]);
    let _ = barrier(&mut stream, &mut seq);
    request(&mut stream, &mut seq, 4, &[0, 0]);
    assert!(
        barrier(&mut stream, &mut seq)
            .iter()
            .any(|p| p[..3] == [1, 4, 0] && p[16] == 1)
    );
    request(&mut stream, &mut seq, 1715, &[0; 16]);
    let _ = barrier(&mut stream, &mut seq);
    let mut area = [0; 20];
    area[..4].copy_from_slice(&38u32.to_le_bytes());
    area[5..7].copy_from_slice(&622u16.to_le_bytes());
    area[7..9].copy_from_slice(&196u16.to_le_bytes());
    area[9] = 5;
    request(&mut stream, &mut seq, 36, &area);
    let _ = barrier(&mut stream, &mut seq);
    let mut create = [0; 15];
    create[1] = 1;
    create[2] = 4;
    request(&mut stream, &mut seq, 12, &create);
    assert!(
        barrier(&mut stream, &mut seq)
            .iter()
            .any(|p| p[..3] == [1, 12, 0] && p[16] == 1)
    );
    let before = store.account_snapshot("weekly_roster_owner").unwrap();
    let travel = STANDARD
        .decode(
            cases
                .iter()
                .find(|c| c["Label"] == "public-area-two")
                .unwrap()["Body"]
                .as_str()
                .unwrap(),
        )
        .unwrap();
    request(&mut stream, &mut seq, 462, &travel);
    let rejected = barrier(&mut stream, &mut seq);
    assert!(
        rejected
            .iter()
            .any(|p| p[..3] == [1, 206, 1] && p[16..] == crate::aura_travel::denial())
    );
    assert!(
        !rejected
            .iter()
            .any(|p| matches!(p[..3], [0, 23, 0] | [0, 24, 0] | [1, 4, 0]))
    );
    assert_eq!(
        store
            .account_snapshot("weekly_roster_owner")
            .unwrap()
            .characters,
        before.characters
    );

    drop(stream);
    game.stop();
    println!(
        "NATIVE_AURA_TRAVEL_TCP_PASS cases=13 c4=2 destinations=4 authenticated=true shared-town-burst=true no-reselect=true party-guard=true"
    );
}
