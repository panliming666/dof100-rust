use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[path = "../src/native_payment.rs"]
mod native_payment;

struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
    }
}

struct Client {
    stream: TcpStream,
    outbound: u16,
    inbound: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0; 16];
        self.stream.read_exact(&mut head).unwrap();
        let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut frame[16..]).unwrap();
        if frame[15] == 0 {
            assert_eq!(
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                self.inbound
            );
            self.inbound = self.inbound.wrapping_add(1);
            assert_eq!(
                &frame[7..11],
                &dof100_wire::checksum(&frame[11..]).to_le_bytes()
            );
        } else {
            assert_eq!(&frame[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
        }
        frame
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let mut packet = vec![0; 13 + body.len()];
        packet[0] = 1;
        let size = packet.len() as u32;
        packet[1..3].copy_from_slice(&opcode.to_le_bytes());
        packet[3..7].copy_from_slice(&size.to_le_bytes());
        packet[11..13].copy_from_slice(&self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        packet[13..].copy_from_slice(body);
        let checksum = dof100_wire::checksum(&packet[11..]);
        packet[7..11].copy_from_slice(&checksum.to_le_bytes());
        self.stream.write_all(&packet).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        self.send(637, &[]);
        let mut frames = Vec::new();
        for _ in 0..512 {
            let frame = self.frame();
            if frame[..3] == [1, 125, 2] {
                return frames;
            }
            frames.push(frame);
        }
        panic!("native payment barrier missing");
    }
}

fn physical(sql: &mut Conn) -> Vec<Vec<String>> {
    [
        "SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id",
        "SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id",
        "SELECT CONCAT(revision,':',globals_json) FROM cn100_world",
        "SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key",
    ].into_iter().map(|query| sql.query(query).unwrap()).collect()
}

fn cases(client: &mut Client, sql: &mut Conn, source: &Value, phase: &str) {
    let cases: Vec<_> = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|case| case["Phase"] == phase)
        .collect();
    assert_eq!(cases.len(), 3);
    for case in cases {
        assert_eq!(
            case["Before"], case["After"],
            "Source storage: {}",
            case["Name"]
        );
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let route = native_payment::unavailable(&body);
        assert_eq!(route.is_some(), body.is_empty());
        let before = physical(sql);
        let frames = client.exchange(65, &body);
        assert_eq!(
            physical(sql),
            before,
            "native payment storage: {phase}/{}",
            case["Name"]
        );
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), expected.len(), "{phase}/{}", case["Name"]);
        for (actual, expected) in frames.iter().zip(expected) {
            let mut expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert_eq!(actual[15], 0);
            expected[11..13].copy_from_slice(&actual[11..13]);
            let checksum = dof100_wire::checksum(&expected[11..]);
            expected[7..11].copy_from_slice(&checksum.to_le_bytes());
            assert_eq!(actual, &expected, "{phase}/{}", case["Name"]);
            let route = route.unwrap();
            assert_eq!(actual[0], route.class);
            assert_eq!(u16::from_le_bytes([actual[1], actual[2]]), route.opcode);
            assert_eq!(&actual[16..], &route.body);
        }
    }
}

#[test]
#[ignore = "actual C# and Rust payment TCP with isolated MySQL; GitHub Actions only"]
fn actual_csharp_and_native_payment_tcp_preserves_assets() {
    let bytes = std::fs::read(std::env::var("CSHARP_PAYMENT_JSON").unwrap()).unwrap();
    assert!(bytes.len() <= 16_777_216);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(source["Cases"].as_array().unwrap().len(), 12);
    let database = std::env::var("RUST_PAYMENT_DATABASE").unwrap();
    assert!(database.strip_prefix("dnf100_payment_rust_").is_some_and(
        |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    ));
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        "cn100_audit",
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let owner = "payment_owner";
    assert_eq!(
        auth.register(
            &serde_json::to_vec(&json!({"account":owner,"password":"payment-fixture-only"}))
                .unwrap(),
            (now / 1000) as i64
        )
        .unwrap()
        .status,
        200
    );
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let name = dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(
        profile,
        "支付选项",
    )
    .unwrap();
    assert!(
        store
            .create_character(owner, &name, 0, 0, 50, (now / 1000) as i64)
            .unwrap()
            .is_some()
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(Clock(now)),
    )
    .unwrap();
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    let mut client = Client {
        stream,
        outbound: 0,
        inbound: 0,
    };
    assert_eq!(&client.frame()[..3], &[1, 1, 0]);
    cases(&mut client, &mut sql, &source, "unauthenticated");
    let mac = "aabbccddee65";
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":owner,"password":"payment-fixture-only","mac":mac})
            )
            .unwrap(),
            now
        )
        .unwrap()
        .status,
        200
    );
    client.exchange(585, &[&[0u8; 8][..], mac.as_bytes()].concat());
    let roster = client.exchange(8, &[]);
    assert!(roster.iter().any(|frame| frame[..3] == [0, 2, 0]));
    cases(&mut client, &mut sql, &source, "roster");
    let selected = client.exchange(4, &[0, 0]);
    assert!(
        selected
            .iter()
            .any(|frame| frame[..3] == [1, 4, 0] && frame[16] == 1)
    );
    cases(&mut client, &mut sql, &source, "selected");
    let returned = client.exchange(7, &[]);
    assert!(
        returned
            .iter()
            .any(|frame| frame[..3] == [1, 7, 0] && frame[16] == 1)
    );
    cases(&mut client, &mut sql, &source, "returned-roster");
    drop(client);
    game.stop();
    println!(
        "NATIVE_PAYMENT_TCP_PASS cases=12 unchanged=true unauthenticated=true roster=true selected=true repeat=true nonempty=true"
    );
}
