//! Explicit local ordinary new-account CLI only. Test credentials and schema
//! are generated for this one disposable loopback database; no real accounts,
//! source fixture credentials or privilege/reset operations.
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::AuthHttpServer,
    store::{NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    process::{Command, Output, Stdio},
    sync::Arc,
    time::Duration,
};

struct Fixture {
    database: String,
    user: String,
    sql_secret: String,
    owner: String,
    password: String,
    alternative_password: String,
    mac: String,
}

fn temporary(value: &str, prefix: &str, digits: usize) -> bool {
    value.strip_prefix(prefix).is_some_and(|v| {
        v.len() == digits
            && v.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}

impl Fixture {
    fn new() -> Self {
        let required =
            |n: &str| std::env::var(n).expect("generated isolated account fixture required");
        let f = Self {
            database: required("LOCAL_ACCOUNT_TEST_DATABASE"),
            user: required("LOCAL_ACCOUNT_TEST_SQL_USER"),
            sql_secret: required("LOCAL_ACCOUNT_TEST_SQL_PASSWORD"),
            owner: required("LOCAL_ACCOUNT_TEST_OWNER"),
            password: required("LOCAL_ACCOUNT_TEST_PASSWORD"),
            alternative_password: required("LOCAL_ACCOUNT_TEST_OTHER_PASSWORD"),
            mac: required("LOCAL_ACCOUNT_TEST_MAC"),
        };
        assert!(
            f.database
                .strip_prefix("dnf100_o011_native_")
                .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        );
        assert!(
            temporary(&f.user, "audit_", 12)
                && temporary(&f.sql_secret, "", 48)
                && temporary(&f.owner, "fixture_", 12)
                && temporary(&f.password, "", 48)
                && temporary(&f.alternative_password, "", 48)
                && f.password != f.alternative_password
                && temporary(&f.mac, "", 12)
        );
        f
    }

    fn config(&self) -> NativeMysqlConfig {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &self.database,
            &self.user,
            self.sql_secret.clone(),
        )
        .expect("valid isolated database target")
    }

    fn sql(&self) -> Conn {
        Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(&self.database))
                .user(Some(&self.user))
                .pass(Some(self.sql_secret.clone())),
        )
        .unwrap()
    }

    fn cli(&self, database: &str, owner: &str, payload: &[u8]) -> Output {
        let mut child = Command::new(env!("CARGO_BIN_EXE_dof100-native-host"))
            .env_clear()
            .env("DNF100_DB_ADDRESS", "127.0.0.1:33360")
            .env("DNF100_DATABASE", database)
            .env("DNF100_DB_USER", &self.user)
            .env("DNF100_DB_PASSWORD", &self.sql_secret)
            .args(["create-account", owner])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("actual isolated native CLI");
        child
            .stdin
            .take()
            .unwrap()
            .write_all(payload)
            .expect("isolated pipe");
        let output = child
            .wait_with_output()
            .expect("isolated native CLI result");
        // Fail without printing process data. Explicit known success/error
        // shapes below are checked as booleans, not raw assertion values.
        for sensitive in [
            &self.owner,
            &self.password,
            &self.alternative_password,
            &self.sql_secret,
            &self.user,
        ] {
            assert!(
                !output
                    .stdout
                    .windows(sensitive.len())
                    .any(|v| v == sensitive.as_bytes())
                    && !output
                        .stderr
                        .windows(sensitive.len())
                        .any(|v| v == sensitive.as_bytes()),
                "private value must not appear in CLI output"
            );
        }
        output
    }

    fn login(&self, address: SocketAddr, password: &str, expected: &[u8]) {
        let body =
            serde_json::to_vec(&json!({"account":self.owner,"password":password,"mac":self.mac}))
                .unwrap();
        let mut stream = TcpStream::connect(address).expect("actual local auth");
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        write!(stream,"POST /auth/login HTTP/1.1\r\nHost: localhost\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",body.len()).unwrap();
        stream.write_all(&body).unwrap();
        let mut response = Vec::new();
        stream.read_to_end(&mut response).unwrap();
        assert!(
            response.starts_with(expected),
            "ordinary login expected status"
        );
    }
}

fn count(sql: &mut Conn, statement: &str) -> u64 {
    sql.query_first(statement).unwrap().unwrap()
}

fn snapshot(sql: &mut Conn) -> Value {
    let world: (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let characters: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    json!({"Revision":world.0,"Globals":world.1,"Accounts":accounts,"Characters":characters,"Documents":documents})
}

fn denied(output: Output, fixed: &str) {
    assert!(
        !output.status.success() && output.stdout.is_empty(),
        "refusal must not report success"
    );
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.trim() == format!("Error: \"{fixed}\""),
        "fixed refusal classification only"
    );
}

#[test]
#[ignore = "requires dedicated disposable isolated loopback MySQL; exact targeted CI only"]
fn actual_local_new_ordinary_account_cli() {
    const INVALID: &str = "native account creation: invalid ordinary account or password input";
    const UNAVAILABLE: &str = "native account creation: selected local database unavailable";
    const DUPLICATE: &str = "native account creation: account already exists; unchanged";
    let fixture = Fixture::new();
    let mut sql = fixture.sql();
    println!("NATIVE_LOCAL_ACCOUNT_STAGE:empty-schema-refusal");
    assert!(
        count(
            &mut sql,
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE()"
        ) == 0
    );
    denied(
        fixture.cli(
            &fixture.database,
            &fixture.owner,
            fixture.password.as_bytes(),
        ),
        UNAVAILABLE,
    );
    assert!(
        count(
            &mut sql,
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE()"
        ) == 0
    );
    // Initialization belongs only to this separate explicit test setup.
    let store = Arc::new(NativeMysqlStore::initialize_empty(fixture.config()).unwrap());
    let empty = snapshot(&mut sql);
    assert!(
        empty["Accounts"].as_array().unwrap().is_empty()
            && empty["Characters"].as_array().unwrap().is_empty()
    );
    println!("NATIVE_LOCAL_ACCOUNT_STAGE:invalid-input");
    denied(
        fixture.cli(
            &fixture.database,
            &format!("{} invalid", fixture.owner),
            fixture.password.as_bytes(),
        ),
        INVALID,
    );
    denied(fixture.cli(&fixture.database, &fixture.owner, b""), INVALID);
    denied(
        fixture.cli(&fixture.database, &fixture.owner, &[b'x'; 65]),
        INVALID,
    );
    denied(
        fixture.cli(&fixture.database, &fixture.owner, &[b'x'; 257]),
        INVALID,
    );
    denied(
        fixture.cli(&fixture.database, &fixture.owner, b"one\ntwo"),
        INVALID,
    );
    assert!(
        snapshot(&mut sql) == empty,
        "invalid input has no world write"
    );
    println!("NATIVE_LOCAL_ACCOUNT_STAGE:valid-new");
    let mut line = fixture.password.as_bytes().to_vec();
    line.extend_from_slice(b"\r\n");
    let result = fixture.cli(&fixture.database, &fixture.owner, &line);
    assert!(
        result.status.success()
            && result.stderr.is_empty()
            && result.stdout == b"Native account creation: ok (new ordinary account)\n"
    );
    let created = snapshot(&mut sql);
    assert!(
        created["Revision"].as_i64().unwrap() == empty["Revision"].as_i64().unwrap() + 1
            && created["Accounts"].as_array().unwrap().len() == 1
            && created["Characters"].as_array().unwrap().is_empty()
            && created["Documents"].as_array().unwrap().is_empty()
    );
    println!("NATIVE_LOCAL_ACCOUNT_STAGE:duplicate-refusal");
    denied(
        fixture.cli(
            &fixture.database,
            &fixture.owner,
            fixture.password.as_bytes(),
        ),
        DUPLICATE,
    );
    denied(
        fixture.cli(
            &fixture.database,
            &fixture.owner,
            fixture.alternative_password.as_bytes(),
        ),
        DUPLICATE,
    );
    assert!(
        snapshot(&mut sql) == created,
        "duplicate cannot replace credential or change durable state"
    );
    println!("NATIVE_LOCAL_ACCOUNT_STAGE:unavailable-schema");
    denied(
        fixture.cli(
            &format!("{}_missing", fixture.database),
            &fixture.owner,
            fixture.password.as_bytes(),
        ),
        UNAVAILABLE,
    );
    assert!(
        snapshot(&mut sql) == created,
        "unavailable schema cannot mutate the selected own fixture"
    );
    println!("NATIVE_LOCAL_ACCOUNT_STAGE:normal-login");
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
    let address = listener.local_addr().unwrap();
    let auth = AuthHttpServer::start(
        listener,
        Arc::new(AuthService::new(store, Arc::new(PendingLogins::default()))),
    )
    .unwrap();
    fixture.login(address, &fixture.alternative_password, b"HTTP/1.1 401");
    fixture.login(address, &fixture.password, b"HTTP/1.1 200");
    auth.stop();
    assert!(
        snapshot(&mut sql) == created,
        "normal login cannot change durable account or role state"
    );
    println!(
        "NATIVE_LOCAL_ACCOUNT_PASS new=1 invalid=5 duplicate=2 unavailable=2 no_credential_reset=true normal_login=true no_auto_schema=true"
    );
}
