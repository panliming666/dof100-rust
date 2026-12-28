#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins, check_csharp_password, normalize_mac, parse_credentials},
    auth_http::{AuthHttpServer, HostClock},
    store::{AccountRecord, AccountRepository, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

#[test]
fn source_credentials_use_utf16_password_length_and_printable_accounts() {
    for input in [
        b"".as_slice(),
        b"[]",
        b"null",
        b"{",
        b"{\"account\":1,\"password\":\"x\"}",
    ] {
        assert!(parse_credentials(input).is_err());
    }
    let valid = json!({"account":"  a'b\\<+>  ","password":"😀".repeat(32)}).to_string();
    let parsed = parse_credentials(valid.as_bytes()).unwrap();
    assert_eq!(parsed.account, "a'b\\<+>");
    let invalid = json!({"account":"account","password":"😀".repeat(33)}).to_string();
    assert_eq!(
        parse_credentials(invalid.as_bytes()).err(),
        Some("password required")
    );
    assert_eq!(
        parse_credentials(br#"{"account":"a b","password":"x"}"#).err(),
        Some("bad account")
    );
    assert_eq!(normalize_mac(" AA-bb.CC:dd-EE.01 "), "aabbccddee01");
    assert!(normalize_mac("aa:bb:cc:dd:ee:xx").is_empty());
}

struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}

fn config() -> NativeMysqlConfig {
    let db = std::env::var("RUST_AUTH_TEST_DATABASE").expect("dedicated Rust source-parity schema");
    assert!(
        db.strip_prefix("dnf100_auth_rust_")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
    );
    NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &db,
        "cn100_audit",
        std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap(),
    )
    .unwrap()
}
fn sql_connection() -> Conn {
    let opts = OptsBuilder::new()
        .ip_or_hostname(Some("127.0.0.1"))
        .tcp_port(33360)
        .prefer_socket(false)
        .db_name(Some(std::env::var("RUST_AUTH_TEST_DATABASE").unwrap()))
        .user(Some("cn100_audit"))
        .pass(Some(std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap()));
    Conn::new(opts).unwrap()
}
fn send(address: SocketAddr, method: &str, path: &str, body: &[u8]) -> Vec<u8> {
    let mut socket = TcpStream::connect(address).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    write!(socket,"{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).unwrap();
    // Actual stream fragmentation, rather than calling the handler directly.
    for chunk in body.chunks(3) {
        socket.write_all(chunk).unwrap();
    }
    let mut response = Vec::new();
    socket.read_to_end(&mut response).unwrap();
    response
}

#[test]
#[ignore = "requires actual C# HTTP/source records and fresh disposable MySQL; GitHub Actions only"]
fn actual_csharp_http_mysql_and_one_use_login_contract() {
    let fixture_secret = synthetic_fixture::login_secret();
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual source result");
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let initial: AccountRecord = serde_json::from_value(source["InitialAccount"].clone()).unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config()).unwrap());
    assert!(
        store
            .create_account(
                &initial.id,
                initial.password_hash.as_deref().unwrap(),
                initial.created
            )
            .unwrap()
    );
    assert!(
        check_csharp_password(
            fixture_secret.as_str(),
            store
                .account("existing")
                .unwrap()
                .unwrap()
                .password_hash
                .as_deref()
        )
        .unwrap()
    );
    assert!(!check_csharp_password("wrong", initial.password_hash.as_deref()).unwrap());
    let pending = Arc::new(PendingLogins::default());
    let service = Arc::new(AuthService::new(Arc::clone(&store), Arc::clone(&pending)));
    let clock = Arc::new(Clock(AtomicU64::new(
        source["InitialClock"].as_u64().unwrap(),
    )));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server =
        AuthHttpServer::start_with_clock(listener, Arc::clone(&service), clock.clone()).unwrap();
    let mut compared = 0;
    for operation in source["Operations"].as_array().unwrap() {
        clock
            .0
            .store(operation["Clock"].as_u64().unwrap(), Ordering::SeqCst);
        match operation["Kind"].as_str().unwrap() {
            "http" => {
                let response = send(
                    address,
                    operation["Method"].as_str().unwrap(),
                    operation["Path"].as_str().unwrap(),
                    &STANDARD
                        .decode(operation["Body"].as_str().unwrap())
                        .unwrap(),
                );
                let expected = STANDARD
                    .decode(operation["Response"].as_str().unwrap())
                    .unwrap();
                assert_eq!(
                    String::from_utf8_lossy(&response),
                    String::from_utf8_lossy(&expected),
                    "actual HTTP response {compared}"
                );
                compared += 1;
            }
            "take" => {
                let got = pending
                    .take(
                        operation["Report"].as_str().unwrap(),
                        operation["Requested"].as_str(),
                        operation["Clock"].as_u64().unwrap(),
                    )
                    .unwrap();
                assert_eq!(got.as_deref(), operation["Account"].as_str());
            }
            "clock" => {}
            other => panic!("unknown source operation: {other}"),
        }
    }
    assert_eq!(compared, 16, "all actual C# HTTP cases must execute");
    server.stop();
    let mut sql = sql_connection();
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    assert_eq!(revision, source["WorldRevision"].as_i64().unwrap());
    let actual: Value = serde_json::from_str(&globals).unwrap();
    assert_eq!(
        actual, source["Globals"],
        "same source shared-state initialization, no invented second wallet"
    );
    for account in source["Accounts"].as_array().unwrap() {
        let name = account["Id"].as_str().unwrap();
        let row = store.account(name).unwrap().unwrap();
        assert_eq!(row.id, name);
        assert!(row.created > 0);
        let password = match name {
            "existing" => fixture_secret.as_str(),
            "new_account" => &fixture_secret[..12],
            "p32" => "",
            _ => panic!("unexpected synthetic account"),
        };
        let supplementary = char::from_u32(
            0x1f300 + u32::from(u8::from_str_radix(&fixture_secret[..2], 16).unwrap()),
        )
        .unwrap()
        .to_string()
        .repeat(32);
        assert!(
            check_csharp_password(
                if name == "p32" {
                    &supplementary
                } else {
                    password
                },
                row.password_hash.as_deref()
            )
            .unwrap()
        );
    }
    // A real failed second SQL statement must roll back the account row and world revision.
    sql.query_drop("CREATE TRIGGER reject_auth_world BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN IF EXISTS(SELECT 1 FROM cn100_accounts WHERE account_id='rollback') THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated account rollback'; END IF; END").unwrap();
    assert!(
        store
            .create_account(
                "rollback",
                initial.password_hash.as_deref().unwrap(),
                1798300000
            )
            .is_err()
    );
    assert!(store.account("rollback").unwrap().is_none());
    assert_eq!(store.world_revision().unwrap(), revision);
    sql.query_drop("DROP TRIGGER reject_auth_world").unwrap();
    let handles: Vec<_> = (0..2)
        .map(|_| {
            let hash = initial.password_hash.clone().unwrap();
            std::thread::spawn(move || {
                NativeMysqlStore::open(config())
                    .unwrap()
                    .create_account("race", &hash, 1798300000)
                    .unwrap()
            })
        })
        .collect();
    assert_eq!(
        handles
            .into_iter()
            .map(|h| u8::from(h.join().unwrap()))
            .sum::<u8>(),
        1
    );
    assert_eq!(store.world_revision().unwrap(), revision + 1);
    // Store failure is a failed login request; it never creates a pending grant.
    sql.exec_drop(
        "UPDATE cn100_schema SET version=:version WHERE singleton=1",
        params! {"version"=>2},
    )
    .unwrap();
    let body =
        json!({"account":"existing","password":fixture_secret,"mac":"aabbccddee09"}).to_string();
    assert!(service.login(body.as_bytes(), 1798300000000).is_err());
    assert!(
        pending
            .take("aabbccddee09", None, 1798300000000)
            .unwrap()
            .is_none()
    );
    println!(
        "NATIVE_AUTH_CSHARP_HTTP_MYSQL_PASS http={compared} rollback=actual duplicate=concurrent pending=one-use"
    );
}
