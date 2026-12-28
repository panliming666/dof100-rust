#[path = "synthetic_fixture.rs"]
mod synthetic_fixture;
use super::{database, equal, final_state, packets, seed, selected_equal};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    daily_fatigue::normalize_fatigue,
    daily_session::{DailyContext, DailyStage, execute},
    game::{NativeGameConfig, NativeGameServer},
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeMysqlStore, StoreError},
};
use dof100_wire::{MessageKey, NativeServerWriter};
use mysql::prelude::Queryable;
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn op(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
fn source() -> Value {
    let p = std::env::var("CSHARP_DAILY_QUEST_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(p).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(
        source["RustCommit"].as_str().unwrap(),
        std::env::var("RUST_COMMIT").unwrap()
    );
    source
}
struct FaultWriter {
    fail_at: usize,
    attempted: Vec<Vec<u8>>,
    prefix: Vec<Vec<u8>>,
}
impl Write for FaultWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.attempted.push(bytes.to_vec());
        if self.attempted.len() == self.fail_at {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "fixture daily quest send",
            ));
        }
        self.prefix.push(bytes.to_vec());
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
#[ignore = "actual original daily-quest SQL and writer, native normal TCP and relogin; Actions only"]
fn actual_csharp_daily_quest_reset() {
    let source = source();
    let metadata: Value = serde_json::from_str(include_str!(
        "../../resources/native-entry/daily-quests.json"
    ))
    .unwrap();
    assert_eq!(source["DailyIds"], metadata["Ids"]);
    assert_eq!(source["DailyIds"].as_array().unwrap().len(), 103);
    let normal = source["Normalization"].as_array().unwrap();
    assert_eq!(normal.len(), 20);
    for case in normal {
        let now = case["Now"].as_i64().unwrap();
        let after = normalize_fatigue(&case["Before"], now).unwrap();
        assert_eq!(after, case["After"]);
        assert_eq!(normalize_fatigue(&after, now).unwrap(), case["Repeat"]);
    }
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 16);
    let (store, mut sql) = database();
    let store = Arc::new(store);
    let mut faults = 0;
    let mut writes = 0;
    let mut rejoined = 0;
    for case in cases {
        let initial = seed(&mut sql, case);
        let accepted = initial.runtime.accepted_quests.clone();
        let fail_at = case["FaultAt"].as_u64().unwrap() as usize;
        assert_eq!(case["InputSequence"], 0);
        let mut writer = NativeServerWriter::new(FaultWriter {
            fail_at,
            attempted: Vec::new(),
            prefix: Vec::new(),
        });
        if case["SqlFault"] == true {
            sql.query_drop("CREATE TRIGGER native_daily_session_fail BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='fixture daily quest SQL rejection'").unwrap();
        }
        let context = DailyContext {
            account: case["Owner"].as_str().unwrap(),
            now: case["Now"].as_i64().unwrap(),
            room_type: 128,
            has_reward_grade: true,
            epic: true,
        };
        let mut index = 0;
        let result = execute(&store, initial, &context, |publication| {
            assert_eq!(publication.state.runtime.accepted_quests, accepted);
            for packet in &publication.packets {
                let capture = &case["Captures"][index];
                assert_eq!(
                    publication.state.snapshot.revision,
                    capture["Revision"].as_i64().unwrap()
                );
                assert_eq!(
                    store.world_revision().unwrap(),
                    capture["Revision"].as_i64().unwrap()
                );
                assert_eq!(store.world_globals().unwrap(), capture["Globals"]);
                selected_equal(
                    publication.state.selected.as_ref(),
                    &capture["Selected"],
                    "daily quest selected before write",
                );
                assert_eq!(
                    publication.state.runtime,
                    serde_json::from_value::<RoomRuntime>(capture["Runtime"].clone()).unwrap()
                );
                index += 1;
                writer
                    .write_packet(
                        MessageKey {
                            class: packet.class,
                            opcode: packet.opcode,
                        },
                        &packet.body,
                        packet.compressed,
                    )
                    .map_err(|_| StoreError::Unavailable)?;
            }
            Ok(())
        });
        sql.query_drop("DROP TRIGGER IF EXISTS native_daily_session_fail")
            .unwrap();
        assert_eq!(result.wrote, case["Wrote"].as_bool().unwrap());
        assert_eq!(result.close_transport, fail_at != 0);
        assert_eq!(writer.failed(), fail_at != 0);
        let expected_stage = match fail_at {
            0 => None,
            1 => Some(DailyStage::Fatigue),
            2 => Some(DailyStage::Grade),
            3 => Some(DailyStage::Rental),
            4 => Some(DailyStage::Completed),
            5 => Some(DailyStage::Available),
            _ => unreachable!(),
        };
        assert_eq!(
            result.failure,
            expected_stage.map(|stage| (stage, StoreError::Unavailable))
        );
        assert_eq!(result.caught.is_some(), case["SqlFault"] == true);
        let writer = writer.into_inner();
        let attempts = case["Attempted"].as_array().unwrap();
        assert_eq!(index, attempts.len());
        assert_eq!(writer.attempted.len(), attempts.len());
        for (actual, expected) in writer.attempted.into_iter().zip(attempts) {
            packets::compare(actual, &decode(expected), "original daily quest attempt");
        }
        let prefix = case["Frames"].as_array().unwrap();
        assert_eq!(writer.prefix.len(), prefix.len());
        for (actual, expected) in writer.prefix.into_iter().zip(prefix) {
            packets::compare(actual, &decode(expected), "original daily quest prefix");
        }
        final_state(&store, &mut sql, case, &result.state);
        writes += usize::from(result.wrote);
        faults += usize::from(fail_at != 0);
        assert_eq!(result.state.runtime.accepted_quests, accepted);
        if !result.close_transport && case["SqlFault"] != true {
            let repeat = execute(&store, result.state, &context, |publication| {
                assert!(publication.packets.is_empty());
                assert!(!publication.wrote);
                Ok(())
            });
            assert!(!repeat.wrote && !repeat.attempted);
            assert!(case["Repeat"].as_array().unwrap().is_empty());
            final_state(&store, &mut sql, case, &repeat.state);
        }
        if case["Variant"].as_u64().unwrap() >= 13 {
            rejoin(store.clone(), case);
            rejoined += 1;
        }
    }
    assert_eq!((writes, faults, rejoined), (12, 5, 3));
    let case = &cases[15];
    let _ = seed(&mut sql, case);
    live_rollover(store, case);
    println!(
        "NATIVE_DAILY_QUEST_RESET_PASS daily=103 normalization=20 cases=16 writes={writes} faults={faults} real-writer=true SQL=true relogin={rejoined} live-rollover=true"
    );
}

struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::Acquire))
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(1000)
    }
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut header = [0; 16];
    stream.read_exact(&mut header)?;
    let size = i32::from_le_bytes(header[3..7].try_into().unwrap());
    assert!((16..=1_048_576).contains(&size));
    let mut result = vec![0; size as usize];
    result[..16].copy_from_slice(&header);
    stream.read_exact(&mut result[16..])?;
    Ok(result)
}
fn request(stream: &mut TcpStream, sequence: &mut u16, opcode: u16, body: &[u8]) {
    let mut packet = vec![0; 13 + body.len()];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&opcode.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as i32).to_le_bytes());
    packet[11..13].copy_from_slice(&sequence.to_le_bytes());
    *sequence = sequence.wrapping_add(1);
    packet[13..].copy_from_slice(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn fence(stream: &mut TcpStream, seq: &mut u16) -> Vec<Vec<u8>> {
    request(stream, seq, 637, &[255]);
    let mut frames = Vec::new();
    loop {
        let f = frame(stream).expect("real ordinary serialized fence");
        if f[0] == 1 && op(&f) == 637 {
            assert_eq!(&f[16..], &[0, 1, 0]);
            return frames;
        }
        frames.push(f);
        assert!(frames.len() < 1000);
    }
}
fn join(
    addr: SocketAddr,
    store: Arc<NativeMysqlStore>,
    pending: Arc<PendingLogins>,
    account: &AccountRecord,
    now: u64,
) -> (TcpStream, u16, Vec<Vec<u8>>) {
    let auth = AuthService::new(store, pending);
    let mac = "aabbccddee62";
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":mac})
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
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let _welcome = frame(&mut stream).unwrap();
    let mut seq = 0;
    request(
        &mut stream,
        &mut seq,
        585,
        &[&[0u8; 8][..], mac.as_bytes()].concat(),
    );
    request(&mut stream, &mut seq, 8, &[]);
    stream
        .set_read_timeout(Some(Duration::from_millis(1000)))
        .unwrap();
    let mut roster = Vec::new();
    loop {
        match frame(&mut stream) {
            Ok(f) => roster.push(f),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) =>
            {
                break;
            }
            Err(e) => panic!("ordinary daily quest roster: {e}"),
        }
        assert!(roster.len() < 1000);
    }
    assert!(roster.iter().any(|f| f[0] == 0 && op(f) == 2));
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    request(&mut stream, &mut seq, 4, &[0, 0]);
    let mut selection = Vec::new();
    loop {
        selection.push(frame(&mut stream).expect("actual ordinary C4 terminal"));
        if selection.len() >= 3
            && selection[selection.len() - 3..]
                .iter()
                .map(|f| (f[0], op(f)))
                .eq([(0, 1605), (0, 1606), (0, 1)])
        {
            break;
        }
        assert!(selection.len() < 1000);
    }
    assert!(
        selection
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    let _ = fence(&mut stream, &mut seq);
    (stream, seq, selection)
}
fn host(
    store: Arc<NativeMysqlStore>,
    clock: Arc<Clock>,
) -> (NativeGameServer, SocketAddr, Arc<PendingLogins>) {
    let pending = Arc::new(PendingLogins::default());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store,
        pending.clone(),
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock,
    )
    .unwrap();
    (game, addr, pending)
}
fn quest_views(actual: &[Vec<u8>], source: &Value) {
    let expected = source
        .as_array()
        .unwrap()
        .iter()
        .map(decode)
        .filter(|f| f[0] == 0 && matches!(op(f), 342 | 21))
        .collect::<Vec<_>>();
    assert!(!expected.is_empty());
    for opcode in [342, 21] {
        let expected = expected.iter().rfind(|f| op(f) == opcode).unwrap();
        let mut actual = actual
            .iter()
            .rfind(|f| f[0] == 0 && op(f) == opcode)
            .unwrap()
            .clone();
        if actual[15] == 0 {
            actual[11..13].copy_from_slice(&expected[11..13]);
            let checksum = dof100_wire::checksum(&actual[11..]);
            actual[7..11].copy_from_slice(&checksum.to_le_bytes());
        }
        packets::compare(actual, expected, "actual normal TCP quest display");
    }
}
fn persisted(store: &NativeMysqlStore, account: &AccountRecord) -> CharacterRecord {
    let snapshot = store.account_snapshot(&account.id).unwrap();
    assert_eq!(snapshot.characters.len(), 1);
    snapshot.characters[0].clone()
}
fn rejoin(store: Arc<NativeMysqlStore>, case: &Value) {
    let account: AccountRecord = serde_json::from_value(case["Account"].clone()).unwrap();
    let now = case["Now"].as_u64().unwrap() * 1000;
    let (game, addr, pending) = host(store.clone(), Arc::new(Clock(AtomicU64::new(now))));
    let (stream, _, selection) = join(addr, store.clone(), pending, &account, now);
    quest_views(&selection, &case["RejoinFrames"]);
    let actual = persisted(&store, &account).state().unwrap();
    let expected: CharacterRecord = serde_json::from_value(case["RejoinRole"].clone()).unwrap();
    let expected = expected.state().unwrap();
    for key in ["quest_daily_day", "completed_quests", "accepted_quests"] {
        assert_eq!(actual[key], expected[key], "actual C4 daily quest {key}");
    }
    drop(stream);
    game.stop();
}
fn live_rollover(store: Arc<NativeMysqlStore>, case: &Value) {
    let account: AccountRecord = serde_json::from_value(case["Account"].clone()).unwrap();
    let now = case["Now"].as_u64().unwrap() * 1000;
    let before = now - 86_400_000;
    let clock = Arc::new(Clock(AtomicU64::new(before)));
    let (game, addr, pending) = host(store.clone(), clock.clone());
    let (mut stream, mut seq, _) = join(addr, store.clone(), pending, &account, before);
    let before_row = persisted(&store, &account);
    let old = before_row.state().unwrap();
    assert_eq!(old["quest_daily_day"], case["Old"]);
    assert!(
        old["completed_quests"]
            .as_array()
            .unwrap()
            .contains(&json!(6051))
    );
    let same_old_day = fence(&mut stream, &mut seq);
    assert!(
        !same_old_day
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 36 | 342 | 21))
    );
    let initial_revision = store.world_revision().unwrap();
    let initial_globals = store.world_globals().unwrap();
    clock.0.store(now, Ordering::Release);
    let frames = fence(&mut stream, &mut seq);
    assert_eq!(
        frames
            .iter()
            .filter(|f| f[0] == 0 && matches!(op(f), 342 | 21))
            .map(|f| op(f))
            .collect::<Vec<_>>(),
        [342, 21]
    );
    quest_views(&frames, &case["Frames"]);
    let after_row = persisted(&store, &account);
    let actual = after_row.state().unwrap();
    let expected: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
    let expected = expected.state().unwrap();
    assert_eq!(actual["quest_daily_day"], case["Today"]);
    assert_eq!(actual["completed_quests"], expected["completed_quests"]);
    assert_eq!(actual["accepted_quests"], old["accepted_quests"]);
    // C637 ACK precedes the existing AdventureDay post-dispatch. The next
    // serialized command observes that original cross-day suffix and cannot
    // emit a second daily task publication. The two other saves are confined
    // to the current role's pre-existing account adventure document.
    let settle = fence(&mut stream, &mut seq);
    assert!(
        !settle
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 36 | 342 | 21))
    );
    assert!(settle.iter().any(|f| f[0] == 0 && op(f) == 733));
    assert!(settle.iter().any(|f| f[0] == 0 && op(f) == 1331));
    equal(
        &persisted(&store, &account),
        &after_row,
        "post-day suffix leaves quest row intact",
    );
    let revision = store.world_revision().unwrap();
    assert_eq!(revision, initial_revision + 3);
    let settled_globals = store.world_globals().unwrap();
    assert_ne!(
        settled_globals["AdventureAccounts"],
        initial_globals["AdventureAccounts"]
    );
    let mut expected_globals = initial_globals;
    expected_globals["AdventureAccounts"] = settled_globals["AdventureAccounts"].clone();
    assert_eq!(
        settled_globals, expected_globals,
        "separate ordinary adventure day writes only"
    );
    // Same ordinary command on the same civil day must not repeat the quest reset.
    let repeat = fence(&mut stream, &mut seq);
    assert!(
        !repeat
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 36 | 342 | 21))
    );
    assert_eq!(store.world_revision().unwrap(), revision);
    equal(&persisted(&store, &account), &after_row, "same-day TCP row");
    println!(
        "NATIVE_DAILY_QUEST_ROLLOVER_POST_PASS daily=1 adventure=2 repeat=zero role=unchanged"
    );
    drop(stream);
    game.stop();
    rejoin(store, case);
}
