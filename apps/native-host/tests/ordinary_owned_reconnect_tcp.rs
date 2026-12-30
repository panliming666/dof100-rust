// Test only: genuine generated owner, disposable loopback data, ordinary
// current-role lifecycle. No source data import or permission change.
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket},
    sync::Arc,
    time::{Duration, Instant},
};

struct Client {
    stream: TcpStream,
    outbound: u16,
    inbound: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        self.try_frame().expect("actual native frame")
    }
    fn try_frame(&mut self) -> std::io::Result<Vec<u8>> {
        let mut head = [0; 16];
        self.stream.read_exact(&mut head)?;
        let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut frame[16..])?;
        if frame[15] == 1 {
            assert_eq!(&frame[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
        } else {
            assert_eq!(
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                self.inbound
            );
            self.inbound = self.inbound.wrapping_add(1);
            assert_eq!(
                u32::from_le_bytes(frame[7..11].try_into().unwrap()),
                dof100_wire::checksum(&frame[11..])
            );
        }
        Ok(frame)
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let mut packet = vec![1];
        packet.extend(opcode.to_le_bytes());
        packet.extend((13u32 + body.len() as u32).to_le_bytes());
        packet.extend([0; 4]);
        packet.extend(self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        packet.extend_from_slice(body);
        let checksum = dof100_wire::checksum(&packet[11..]);
        packet[7..11].copy_from_slice(&checksum.to_le_bytes());
        self.stream.write_all(&packet).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        // Real native dispatcher barrier. The previous request and its
        // common post-dispatch have run before C637 can be accepted.
        self.send(637, &[]);
        self.until_barrier()
    }
    fn until_barrier(&mut self) -> Vec<Vec<u8>> {
        let mut frames = Vec::new();
        for _ in 0..512 {
            let frame = self.frame();
            if frame[0] == 1 && op(&frame) == 637 {
                return frames;
            }
            frames.push(frame);
        }
        panic!("native C637 barrier missing");
    }
}
fn op(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
fn snapshot(sql: &mut Conn) -> Value {
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let characters: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    json!({
        "Revision":revision,"Globals":globals,"Accounts":accounts,"Characters":characters,
        "Documents":documents.into_iter().map(|(key,revision,raw)|json!({"Key":key,"Revision":revision,"Raw":raw})).collect::<Vec<_>>()
    })
}
fn temporary(value: &str, prefix: &str, n: usize) -> bool {
    value.strip_prefix(prefix).is_some_and(|v| {
        v.len() == n
            && v.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}
fn connect(address: SocketAddr) -> Client {
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(25)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut peer = Client {
        stream,
        outbound: 0,
        inbound: 0,
    };
    assert!(peer.frame()[..3] == [1, 1, 0], "native greeting");
    peer
}

fn authenticated(
    auth_address: SocketAddr,
    address: SocketAddr,
    owner: &str,
    password: &str,
    mac: &str,
) -> Client {
    let payload =
        serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac})).unwrap();
    let mut http = TcpStream::connect(auth_address).unwrap();
    http.set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    write!(http, "POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", payload.len()).unwrap();
    http.write_all(&payload).unwrap();
    let mut response = Vec::new();
    http.read_to_end(&mut response).unwrap();
    assert!(
        response.starts_with(b"HTTP/1.1 200"),
        "actual generated owner authenticated"
    );
    let mut peer = connect(address);
    let mut report = vec![0; 8];
    report.extend_from_slice(mac.as_bytes());
    peer.send(585, &report);
    let mut mid = (owner.len() as u32).to_le_bytes().to_vec();
    mid.extend_from_slice(owner.as_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.extend_from_slice(&512u32.to_le_bytes());
    mid.extend_from_slice(&[0; 512 + 12 + 2]);
    assert!(
        peer.exchange(1, &mid)
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1 && f[16] == 1)
    );
    assert!(
        peer.exchange(8, &[])
            .iter()
            .any(|f| f[0] == 0 && op(f) == 2)
    );
    peer
}

fn has(frames: &[Vec<u8>], command: u16, body: &[u8]) -> bool {
    frames
        .iter()
        .any(|f| f[0] == 1 && op(f) == command && f.get(16..) == Some(body))
}

fn select(peer: &mut Client, game: &NativeGameServer, id: u16) {
    let frames = peer.exchange(4, &[0, 0]);
    assert!(
        frames
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f.get(16) == Some(&1)),
        "current owner selected"
    );
    assert!(
        frames.iter().any(|f| f[0] == 0 && op(f) == 1),
        "native selected channel ready"
    );
    let _ = peer.exchange(1715, &[0; 16]);
    assert!(game.is_online(id).unwrap(), "current owner online");
}

fn retire(mut peer: Client, game: &NativeGameServer, id: u16, reason: u8) {
    peer.send(3, &[reason]);
    assert!(
        has(&[peer.frame()], 3, &[1, 0, 0, 0, 0]),
        "native existing retirement acknowledgement"
    );
    let end = peer
        .try_frame()
        .expect_err("native retiring socket must close");
    assert!(matches!(
        end.kind(),
        std::io::ErrorKind::UnexpectedEof | std::io::ErrorKind::ConnectionReset
    ));
    let from = Instant::now();
    while game.is_online(id).unwrap() {
        assert!(
            from.elapsed() < Duration::from_secs(10),
            "retired owner registration released"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn local_report(address: SocketAddr, report: &[u8], sql: &mut Conn) -> Client {
    let before = snapshot(sql);
    let mut peer = connect(address);
    assert!(
        has(&peer.exchange(2, report), 2, &[1]),
        "ordinary report acknowledged"
    );
    assert!(
        snapshot(sql) == before,
        "report cannot mutate durable world"
    );
    peer
}

fn denied(peer: &mut Client, game: &NativeGameServer, id: u16, sql: &mut Conn, current: bool) {
    let before = snapshot(sql);
    let frames = peer.exchange(4, &[0, 0]);
    assert!(has(&frames, 4, &[0, 1, 0]), "unapproved selection denied");
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f.get(16) == Some(&1))
    );
    assert!(
        game.is_online(id).unwrap() == current,
        "denial preserves rightful online owner"
    );
    assert!(
        snapshot(sql) == before,
        "denial cannot mutate durable world"
    );
}

#[test]
#[ignore = "actual generated current-owner ordinary isolated loopback lifecycle; targeted CI only"]
fn actual_generated_owner_ordinary_reconnect() {
    let required = |name: &str| std::env::var(name).expect("isolated test environment required");
    let source: Value = serde_json::from_slice(
        &std::fs::read(required("CN100_CHANNEL_RECONNECT_SOURCE_JSON")).unwrap(),
    )
    .unwrap();
    assert!(source["SourceCommit"] == "fd72e69992bcdf9cf46257469944832420df8a28");
    assert!(source["RustCommit"] == required("RUST_COMMIT"));
    let database = required("RUST_CHANNEL_RECONNECT_DATABASE");
    let user = required("RUST_AUTH_TEST_USER");
    let sql_password = required("RUST_AUTH_TEST_PASSWORD");
    let owner = required("CN100_TEST_GAME_OWNER");
    let password = required("CN100_TEST_GAME_PASSWORD");
    let mac = required("CN100_TEST_GAME_MAC");
    assert!(
        database
            .strip_prefix("dnf100_channel_reconnect_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    assert!(
        temporary(&user, "audit_", 12)
            && temporary(&sql_password, "", 48)
            && temporary(&owner, "fixture_", 12)
            && temporary(&password, "", 48)
            && temporary(&mac, "", 12)
    );
    assert!(source["Owner"] == owner);
    let cases = source["Cases"].as_array().unwrap();
    assert!(source["Entries"].as_array().unwrap().len() == 3 && cases.len() == 15);
    for (case, label) in cases.iter().zip([
        "initial-select",
        "authorized-retire",
        "authorized-report",
        "authorized-reselect",
        "used-report",
        "used-denied",
        "normal-exit",
        "normal-report",
        "normal-denied",
        "expiry-select",
        "expiry-retire",
        "expired-report",
        "expired-denied",
        "fresh-select",
        "fresh-normal-exit",
    ]) {
        assert!(
            case["Label"] == label,
            "fixed successful original sequence required"
        );
    }
    for idx in [5usize, 8, 12] {
        assert!(cases[idx]["Before"] == cases[idx]["After"] && cases[idx]["Success"] == false);
    }
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
                sql_password.clone(),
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
            .pass(Some(sql_password)),
    )
    .unwrap();
    let initial = snapshot(&mut sql);
    assert!(
        initial["Accounts"].as_array().unwrap().is_empty()
            && initial["Characters"].as_array().unwrap().is_empty()
    );
    let clock = Arc::new(SystemHostClock);
    let pending = Arc::new(PendingLogins::default());
    let auth = Arc::new(AuthService::new(store.clone(), pending.clone()));
    let request =
        serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac})).unwrap();
    assert!(
        auth.register(&request, (clock.unix_millis().unwrap() / 1000) as i64)
            .unwrap()
            .status
            == 200
    );
    let name = NativeEncodedRoleName::from_decoded(
        VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
        "普通频道见证",
    )
    .unwrap();
    let row = store
        .create_character(
            &owner,
            &name,
            2,
            1,
            50,
            (clock.unix_millis().unwrap() / 1000) as i64,
        )
        .unwrap()
        .expect("original normal native creation");
    assert!(
        row.level == 1 && row.job == 2 && row.slot == 0 && row.account_id == owner,
        "native normal newly created owner"
    );
    let id = row.id;
    assert!(snapshot(&mut sql)["Characters"].as_array().unwrap().len() == 1);
    let server_listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = server_listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        server_listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let auth_listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let auth_address = auth_listener.local_addr().unwrap();
    let auth_host = AuthHttpServer::start_with_clock(auth_listener, auth, clock).unwrap();
    // Only the original successful own report structure from this same-run
    // private fixture is used; the actual local native UDP endpoint replaces
    // the source instance's ephemeral port. No fabricated authorization.
    let udp = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let mut report = STANDARD.decode(cases[2]["Body"].as_str().unwrap()).unwrap();
    assert!(report.len() == 31);
    report[9..11].copy_from_slice(&udp.local_addr().unwrap().port().to_le_bytes());

    println!("NATIVE_ORDINARY_RECONNECT_STAGE:initial-auth");
    let mut first = authenticated(auth_address, address, &owner, &password, &mac);
    select(&mut first, &game, id);
    retire(first, &game, id, 1);
    println!("NATIVE_ORDINARY_RECONNECT_STAGE:source-authorized-reselect");
    let mut next = local_report(address, &report, &mut sql);
    select(&mut next, &game, id);
    println!("NATIVE_ORDINARY_RECONNECT_STAGE:consumed-denied");
    {
        let mut used = local_report(address, &report, &mut sql);
        denied(&mut used, &game, id, &mut sql, true);
    }
    retire(next, &game, id, 0);
    println!("NATIVE_ORDINARY_RECONNECT_STAGE:no-grant-denied");
    {
        let mut missing = local_report(address, &report, &mut sql);
        denied(&mut missing, &game, id, &mut sql, false);
    }
    println!("NATIVE_ORDINARY_RECONNECT_STAGE:actual-expiry");
    let mut stale = authenticated(auth_address, address, &owner, &password, &mac);
    select(&mut stale, &game, id);
    retire(stale, &game, id, 1);
    std::thread::sleep(Duration::from_secs(31));
    {
        let mut expired = local_report(address, &report, &mut sql);
        denied(&mut expired, &game, id, &mut sql, false);
    }
    println!("NATIVE_ORDINARY_RECONNECT_STAGE:fresh-auth");
    let mut fresh = authenticated(auth_address, address, &owner, &password, &mac);
    select(&mut fresh, &game, id);
    retire(fresh, &game, id, 0);
    assert!(!game.is_online(id).unwrap());
    game.stop();
    auth_host.stop();
    println!(
        "NATIVE_ORDINARY_RECONNECT_PASS real_auth=3 authorized_switch=2 reconnect=1 denied=3 no_write=3 actual_stale_wait=true fresh_auth=true"
    );
}
