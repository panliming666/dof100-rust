include!("sort_replay.rs");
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
fn client(stream: &mut TcpStream, opcode: u16, body: &[u8]) {
    let mut packet = vec![0; 13];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&opcode.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet.extend(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn frame(stream: &mut TcpStream) -> Vec<u8> {
    let mut header = [0; 16];
    stream.read_exact(&mut header).unwrap();
    let length = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&length));
    let mut packet = vec![0; length];
    packet[..16].copy_from_slice(&header);
    stream.read_exact(&mut packet[16..]).unwrap();
    if packet[15] == 1 {
        assert_eq!(&packet[7..11], &1u32.to_le_bytes());
        assert_eq!(&packet[11..15], &[0; 4]);
    } else {
        assert_eq!(
            dof100_wire::checksum(&packet[11..]).to_le_bytes(),
            packet[7..11]
        );
    }
    packet
}
fn barrier(stream: &mut TcpStream, selected: bool, discard: bool) {
    client(stream, 637, &[]);
    loop {
        let packet = frame(stream);
        if packet[0] == 1 && packet[1..3] == 637u16.to_le_bytes() {
            assert_eq!(
                &packet[16..],
                if selected {
                    &[0, 1, 0][..]
                } else {
                    &[1, 0][..]
                }
            );
            break;
        }
        assert!(discard, "Unexpected C20 suffix before real C637 barrier");
    }
    stream
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    let mut one = [0];
    let error = stream.read(&mut one).unwrap_err();
    assert!(matches!(
        error.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    ));
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
}

#[test]
#[ignore = "actual fd72 authenticated C20 native socket; isolated MySQL"]
fn actual_fd72_sort_lock_replay_tcp() {
    run_native_sort_tcp(sort_source(), (6, 22), "dnf100_sort_replay_rust_");
    println!("\nNATIVE_SORT_REPLAY_TCP_PASS cases=6 source-frames=true frames=22");
}

fn run_native_sort_tcp(source: Value, expected: (usize, usize), prefix: &str) {
    let owner = source["Owner"].as_str().unwrap();
    let database = std::env::var("RUST_SORT_REPLAY_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix(prefix)
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_BAG_PROTECTION_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let login = std::env::var("RUST_SORT_REPLAY_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_SORT_REPLAY_MAC").unwrap();
    assert_eq!((login.len(), mac.len()), (32, 12));
    let store = Arc::new(
        NativeMysqlStore::open(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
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
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    let mut cases = 0;
    let mut frames = 0;
    for (index, case) in source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .filter(|(_, case)| case["Stop"] == -1)
    {
        eprintln!("SORT_REPLAY_TCP_CASE index={index}");
        seed(&mut sql, &case["Initial"]);
        let now = case["InitialMillis"].as_u64().unwrap();
        let clock = Arc::new(Clock(AtomicU64::new(now)));
        let pending = Arc::new(PendingLogins::default());
        let auth = AuthService::new(store.clone(), pending.clone());
        assert_eq!(
            auth.login(
                &serde_json::to_vec(
                    &serde_json::json!({"account":owner,"password":login,"mac":mac})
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
            Arc::new(observed_arad::ObservedArad::new(owner, &case["EntryEntropy"]).unwrap()),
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
        client(&mut stream, 4, &[0, 0]);
        barrier(&mut stream, true, true);
        check_physical(&mut sql, &case["AfterEntry"]);
        clock
            .0
            .store(case["NowMillis"].as_u64().unwrap(), Ordering::SeqCst);
        client(&mut stream, 20, &decode(&case["Body"]));
        for expected in case["Frames"].as_array().unwrap() {
            let expected = decode(expected);
            let actual = frame(&mut stream);
            assert_eq!(&actual[..7], &expected[..7], "header case {index}");
            assert_eq!(&actual[13..], &expected[13..], "body case {index}");
            frames += 1;
        }
        barrier(&mut stream, true, false);
        check_physical(&mut sql, &case["After"]);
        drop(stream);
        server.stop();
        check_physical(&mut sql, &case["AfterClose"]);
        cases += 1;
    }
    assert_eq!((cases, frames), expected);
}
