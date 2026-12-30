include!("protection_authority.rs");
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
    barrier_observed(stream, selected, discard, |_| {})
}
fn barrier_observed(
    stream: &mut TcpStream,
    selected: bool,
    discard: bool,
    mut observe: impl FnMut(&[u8]),
) -> Vec<Vec<u8>> {
    client(stream, 637, &[]);
    let mut frames = Vec::new();
    loop {
        let p = frame(stream);
        observe(&p);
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
        assert!(
            seconds(&a).abs_diff(seconds(&b)) <= 3,
            "original live channel timestamp"
        );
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
#[ignore = "fd72 positive fixed pool and cached session authority through real TCP; isolated MySQL"]
fn actual_fd72_protection_authority_tcp() {
    run_authority_tcp(
        authority_source(),
        "dnf100_protection_authority_rust_",
        (10, 4),
    );
    println!(
        "\nNATIVE_PROTECTION_AUTHORITY_TCP_PASS cases=10 offline-noop=4 source-authority=true"
    );
}

fn run_authority_tcp(data: Value, prefix: &str, expected: (usize, usize)) {
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), expected.0);
    let owner = row(&cases[0]["SelectedBefore"]).account_id;
    let name = std::env::var("RUST_PROTECTION_AUTHORITY_DATABASE").unwrap();
    assert!(
        name.strip_prefix(prefix)
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_BAG_PROTECTION_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let login_password = std::env::var("RUST_PROTECTION_AUTHORITY_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_PROTECTION_AUTHORITY_MAC").unwrap();
    assert!(login_password.len() == 32 && mac.len() == 12);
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
    seed(&mut sql, &data["Initial"]);
    let now = data["InitialMillis"].as_u64().unwrap();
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
        Arc::new(observed_arad::ObservedArad::new(&owner, &data["EntryEntropy"]).unwrap()),
    )
    .unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    eprintln!("PROTECTION_AUTHORITY_TCP_SETUP hello");
    frame(&mut stream);
    client(
        &mut stream,
        585,
        &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
    );
    eprintln!("PROTECTION_AUTHORITY_TCP_SETUP roster");
    client(&mut stream, 8, &[]);
    barrier(&mut stream, false, true);
    check_physical(&mut sql, &data["AfterRoster"]);
    eprintln!("PROTECTION_AUTHORITY_TCP_SETUP selection");
    client(&mut stream, 4, &[0, 0]);
    barrier(&mut stream, true, true);
    check_physical(&mut sql, &data["AfterEntry"]);
    for (index, step) in data["Setup"].as_array().unwrap().iter().enumerate() {
        eprintln!("PROTECTION_AUTHORITY_TCP_SETUP unequip={index}");
        check_physical(&mut sql, &step["Before"]);
        client(&mut stream, 19, &decode(&step["Body"]));
        for original in step["Frames"].as_array().unwrap() {
            compare(&frame(&mut stream), original);
        }
        barrier(&mut stream, true, false);
        check_physical(&mut sql, &step["After"]);
    }
    let mut offline = 0;
    for (index, case) in cases.iter().enumerate() {
        eprintln!("PROTECTION_AUTHORITY_TCP_CASE index={index}");
        check_physical(&mut sql, &case["BeforeExternal"]);
        if case["Reselect"] == true {
            client(&mut stream, 7, &[]);
            barrier(&mut stream, false, true);
            eprintln!("PROTECTION_AUTHORITY_TCP_SETUP selection");
            client(&mut stream, 4, &[0, 0]);
            barrier(&mut stream, true, true);
        }
        for step in case["ExternalSteps"].as_array().unwrap() {
            external_authority(&store, &owner, step);
            check_physical(&mut sql, &step["After"]);
        }
        check_physical(&mut sql, &case["Before"]);
        clock
            .0
            .store(case["NowMillis"].as_u64().unwrap(), Ordering::SeqCst);
        if case["Offline"] == true {
            sql.query_drop("RENAME TABLE cn100_world TO cn100_authority_offline_world")
                .unwrap();
        }
        client(
            &mut stream,
            case["Opcode"].as_u64().unwrap() as u16,
            &decode(&case["Body"]),
        );
        for original in case["Frames"].as_array().unwrap() {
            compare(&frame(&mut stream), original);
        }
        if case["Offline"] == true {
            sql.query_drop("RENAME TABLE cn100_authority_offline_world TO cn100_world")
                .unwrap();
            offline += 1;
        }
        barrier(&mut stream, true, false);
        check_physical(&mut sql, &case["After"]);
    }
    assert_eq!(offline, expected.1);
    drop(stream);
    server.stop();
    check_physical(&mut sql, &data["AfterClose"]);
}
