include!("bag_protection.rs");
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};
#[path = "support/observed_arad.rs"]
mod observed_arad;
struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn client(stream: &mut TcpStream, op: u16, body: &[u8]) {
    let mut packet = vec![0; 13];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&op.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet.extend(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn frame(stream: &mut TcpStream) -> Vec<u8> {
    let mut head = [0; 16];
    stream.read_exact(&mut head).unwrap();
    let len = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&len));
    let mut out = vec![0; len];
    out[..16].copy_from_slice(&head);
    stream.read_exact(&mut out[16..]).unwrap();
    if out[15] == 1 {
        // Native compressed notifications use the original integrity sentinel.
        assert_eq!(out[0], 0);
        assert_eq!(&out[7..11], &1u32.to_le_bytes());
        assert_eq!(&out[11..15], &[0; 4]);
    } else {
        assert_eq!(dof100_wire::checksum(&out[11..]).to_le_bytes(), out[7..11]);
    }
    out
}
fn barrier(stream: &mut TcpStream, selected: bool, discard: bool) -> Vec<Vec<u8>> {
    client(stream, 637, &[]);
    let mut frames = Vec::new();
    loop {
        let p = frame(stream);
        if p[0] == 1 && u16::from_le_bytes(p[1..3].try_into().unwrap()) == 637 {
            assert_eq!(
                &p[16..],
                if selected {
                    &[0, 1, 0][..]
                } else {
                    &[1, 0][..]
                }
            );
            break;
        }
        assert!(
            discard,
            "unexpected command suffix before real C637 barrier"
        );
        frames.push(p);
    }
    stream
        .set_read_timeout(Some(Duration::from_millis(250)))
        .unwrap();
    let mut b = [0];
    let err = stream.read(&mut b).unwrap_err();
    assert!(matches!(
        err.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    ));
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frames
}
fn compare(actual: &[u8], original: &Value) {
    compare_with_clocks(actual, original, None);
}
fn compare_with_clocks(actual: &[u8], original: &Value, clocks: Option<(u64, u64)>) {
    let expected = decode(original);
    if expected[0] == 0 && expected[1..3] == 1u16.to_le_bytes() {
        assert_eq!(&actual[..7], &expected[..7]);
        assert_eq!(&actual[13..16], &expected[13..16]);
        let decode_body = |raw: &[u8]| {
            raw[16..]
                .iter()
                .map(|v| v.rotate_right(2) ^ 0xb5)
                .collect::<Vec<_>>()
        };
        let mut a = decode_body(actual);
        let b = decode_body(&expected);
        assert_eq!(a.len(), 28);
        assert_eq!(b.len(), 28);
        let seconds = |body: &[u8]| {
            assert!(body[13..17].iter().all(|v| v & 0x80 != 0));
            assert!(body[17] < 0x80);
            body[13..18]
                .iter()
                .enumerate()
                .fold(0u32, |value, (index, v)| {
                    value | u32::from(v & 0x7f) << (7 * index)
                })
        };
        if let Some((native_millis, source_millis)) = clocks {
            assert!(source_millis >= native_millis);
            assert!(
                u64::from(seconds(&a)).abs_diff(native_millis / 1000) <= 1,
                "channel timestamp matches the injected native clock"
            );
            assert!(
                u64::from(seconds(&b)).abs_diff(source_millis / 1000) <= 1,
                "channel timestamp matches the observed original send clock"
            );
        } else {
            // Immutable earlier fixtures retain their original assertion.
            assert!(
                seconds(&a).abs_diff(seconds(&b)) <= 3,
                "original live channel timestamp"
            );
        }
        a[13..18].copy_from_slice(&b[13..18]);
        assert_eq!(a, b, "all channel fields, with bounded live timestamp");
        return;
    }
    if expected[15] == 1 {
        assert_eq!(&actual[..3], &expected[..3]);
        assert_eq!(&actual[7..16], &expected[7..16]);
        let unpack = |raw: &[u8]| {
            let mut decoder = flate2::read::ZlibDecoder::new(&raw[16..]);
            let mut plain = Vec::new();
            decoder
                .by_ref()
                .take(1_048_577)
                .read_to_end(&mut plain)
                .unwrap();
            assert!(plain.len() <= 1_048_576);
            assert_eq!(decoder.total_in() as usize, raw.len() - 16);
            plain
        };
        assert_eq!(
            unpack(actual),
            unpack(&expected),
            "complete original inflated notification body"
        );
        return;
    }
    assert_eq!(&actual[..7], &expected[..7]);
    assert_eq!(&actual[13..], &expected[13..]);
}
#[test]
#[ignore = "actual fd72 HTTP/C4/C19-held equipment, 15 lock edits and reselect; isolated MySQL"]
fn actual_fd72_bag_protection_native_tcp() {
    let source = source();
    let owner = std::env::var("RUST_BAG_PROTECTION_ACCOUNT").unwrap();
    let login_password = std::env::var("RUST_BAG_PROTECTION_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_BAG_PROTECTION_MAC").unwrap();
    assert!(login_password.len() == 32 && mac.len() == 12);
    let name = std::env::var("RUST_BAG_PROTECTION_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_bag_protection_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_BAG_PROTECTION_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::open(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &name,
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
            .db_name(Some(name))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source["EntryInput"]);
    let now = source["EntryMillis"].as_u64().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &serde_json::json!({"account":owner,"password":login_password,"mac":mac})
            )
            .unwrap(),
            now
        )
        .unwrap()
        .status,
        200
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = NativeGameServer::start_with_clock_and_arad_entropy(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
        Arc::new(observed_arad::ObservedArad::new(&owner, &source["EntryEntropy"]).unwrap()),
    )
    .unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frame(&mut stream);
    client(
        &mut stream,
        585,
        &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
    );
    client(&mut stream, 8, &[]);
    barrier(&mut stream, false, true);
    check_physical(&mut sql, &source["AfterRoster"]);
    sql.query_drop("CREATE TABLE cn100_bag_c4_observer (ordinal BIGINT AUTO_INCREMENT PRIMARY KEY,world_revision BIGINT NOT NULL,wallet_present BOOL NOT NULL,login_recorded BOOL NOT NULL,challenge_recorded BOOL NOT NULL,arad_recorded BOOL NOT NULL) ENGINE=MEMORY").unwrap();
    sql.query_drop("CREATE TRIGGER cn100_bag_c4_observe AFTER UPDATE ON cn100_world FOR EACH ROW INSERT INTO cn100_bag_c4_observer(world_revision,wallet_present,login_recorded,challenge_recorded,arad_recorded) VALUES (NEW.revision,JSON_EXTRACT(NEW.globals_json,'$.AccountCera.bag_protection') IS NOT NULL,COALESCE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.bag_protection.LoginDay')>=0,FALSE),COALESCE(LENGTH(JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.bag_protection.ChallengeState')))>0,FALSE),COALESCE(LENGTH(JSON_UNQUOTE(JSON_EXTRACT(NEW.globals_json,'$.AdventureAccounts.bag_protection.AradState')))>0,FALSE))").unwrap();
    client(&mut stream, 4, &[0, 0]);
    let initial_frames = barrier(&mut stream, true, true);
    let originals = source["EntryFrames"].as_array().unwrap();
    assert_eq!(originals.len(), 117);
    assert_eq!(
        initial_frames.len(),
        originals.len(),
        "complete first C4 frame count"
    );
    for (index, (actual, original)) in initial_frames.iter().zip(originals).enumerate() {
        eprintln!(
            "BAG_PROTECTION_INITIAL_C4_FRAME index={index} opcode={}",
            u16::from_le_bytes(actual[1..3].try_into().unwrap())
        );
        compare_with_clocks(
            actual,
            original,
            source["EntryChannelMillis"]
                .as_u64()
                .map(|observed| (now, observed)),
        );
    }
    let writes:Vec<(i64,bool,bool,bool,bool)>=sql.query("SELECT world_revision,wallet_present,login_recorded,challenge_recorded,arad_recorded FROM cn100_bag_c4_observer ORDER BY ordinal").unwrap();
    let original_writes = source["EntrySaveAudit"].as_array().unwrap();
    assert_eq!(writes.len(), 3);
    assert_eq!(original_writes.len(), 3);
    for ((revision, wallet, login, challenge, arad), original) in writes.iter().zip(original_writes)
    {
        assert_eq!(*revision, original["Revision"].as_i64().unwrap());
        assert_eq!(*wallet, original["WalletPresent"].as_bool().unwrap());
        assert_eq!(*login, original["LoginRecorded"].as_bool().unwrap());
        assert_eq!(*challenge, original["ChallengeRecorded"].as_bool().unwrap());
        assert_eq!(*arad, original["AradRecorded"].as_bool().unwrap());
    }
    sql.query_drop("DROP TRIGGER cn100_bag_c4_observe").unwrap();
    check_physical(&mut sql, &source["AfterEntry"]);
    let setup = source["Setup"].as_array().unwrap();
    assert_eq!(setup.len(), 2);
    for (index, step) in setup.iter().enumerate() {
        eprintln!("BAG_PROTECTION_TCP_SETUP index={index}");
        check_physical(&mut sql, &step["Before"]);
        client(&mut stream, 19, &decode(&step["Body"]));
        for expected in step["Frames"].as_array().unwrap() {
            compare(&frame(&mut stream), expected);
        }
        barrier(&mut stream, true, false);
        check_physical(&mut sql, &step["After"]);
    }
    let mut frames = 0;
    for (index, case) in source["Cases"].as_array().unwrap().iter().enumerate() {
        eprintln!("BAG_PROTECTION_TCP_CASE index={index}");
        clock
            .0
            .store(case["Now"].as_u64().unwrap() * 1000, Ordering::SeqCst);
        check_physical(&mut sql, &case["Before"]);
        client(
            &mut stream,
            case["Opcode"].as_u64().unwrap() as u16,
            &decode(&case["Body"]),
        );
        for expected in case["Frames"].as_array().unwrap() {
            compare(&frame(&mut stream), expected);
            frames += 1;
        }
        barrier(&mut stream, true, false);
        check_physical(&mut sql, &case["After"]);
    }
    assert_eq!(frames, 23);
    check_physical(&mut sql, &source["Blocked"]["Before"]);
    client(&mut stream, 19, &decode(&source["Blocked"]["Body"]));
    for expected in source["Blocked"]["Frames"].as_array().unwrap() {
        compare(&frame(&mut stream), expected);
    }
    barrier(&mut stream, true, false);
    assert_eq!(source["Blocked"]["Before"], source["Blocked"]["After"]);
    check_physical(&mut sql, &source["Blocked"]["After"]);
    check_physical(&mut sql, &source["Reentry"]["Before"]);
    client(&mut stream, 7, &[]);
    barrier(&mut stream, false, true);
    client(&mut stream, 4, &[0, 0]);
    let frames = barrier(&mut stream, true, true);
    let switch_end = frames
        .iter()
        .rposition(|f| f[0] == 0 && u16::from_le_bytes(f[1..3].try_into().unwrap()) == 1361)
        .expect("actual reentry complete switch boundary");
    let locks = frames
        .iter()
        .skip(switch_end + 1)
        .filter(|f| {
            (f[0] == 0 && u16::from_le_bytes(f[1..3].try_into().unwrap()) == 251)
                || (f[0] == 1 && u16::from_le_bytes(f[1..3].try_into().unwrap()) == 705)
        })
        .collect::<Vec<_>>();
    let expected = source["Reentry"]["Locks"].as_array().unwrap();
    assert_eq!(expected.len(), 4);
    assert_eq!(locks.len(), expected.len());
    for (actual, original) in locks.iter().zip(expected) {
        compare(actual, original);
    }
    check_physical(&mut sql, &source["Reentry"]["After"]);
    let consumer = source["Consumer"].as_array().unwrap();
    assert_eq!(consumer.len(), 3);
    for (index, step) in consumer.iter().enumerate() {
        eprintln!("BAG_PROTECTION_ORDINARY_CONSUMER index={index}");
        check_physical(&mut sql, &step["Before"]);
        client(
            &mut stream,
            step["Opcode"].as_u64().unwrap() as u16,
            &decode(&step["Body"]),
        );
        let actual = barrier(&mut stream, true, true);
        let expected = step["Frames"].as_array().unwrap();
        assert_eq!(
            actual.len(),
            expected.len(),
            "actual ordinary consumer complete source frame count"
        );
        for (a, b) in actual.iter().zip(expected) {
            compare(a, b);
        }
        check_physical(&mut sql, &step["After"]);
    }
    assert_eq!(
        consumer
            .iter()
            .map(|step| step["Frames"].as_array().unwrap().len())
            .sum::<usize>(),
        7
    );
    drop(stream);
    server.stop();
    check_physical(&mut sql, &consumer.last().unwrap()["After"]);
    println!(
        "\nNATIVE_BAG_PROTECTION_TCP_PASS auth=1 original-unequip=2 commands=15 frames=23 c7-c4-locks=4"
    );
    println!("NATIVE_BAG_PROTECTION_ORDINARY_MOVE_PASS unlocks=2 moves=1 frames=7 replay=2");
}
