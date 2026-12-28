//! Only the deliberately configured synthetic loopback database.
use dof100_native_host::store::{NativeMysqlConfig, NativeMysqlStore};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use std::{
    env,
    net::{Ipv4Addr, SocketAddr},
    process::{Command, Output},
};

struct Fixture {
    port: u16,
    database: String,
    user: String,
    password: String,
}

fn synthetic_name(value: &str, prefix: &str) -> bool {
    value.strip_prefix(prefix).is_some_and(|suffix| {
        suffix.len() == 20
            && suffix
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

impl Fixture {
    fn load() -> Self {
        let port: u16 = env::var("SYNTHETIC_STORE_PORT")
            .expect("isolated port")
            .parse()
            .expect("valid isolated port");
        let database = env::var("SYNTHETIC_STORE_DATABASE").expect("isolated database");
        let user = env::var("SYNTHETIC_STORE_USERNAME").expect("isolated user");
        let password = env::var("SYNTHETIC_STORE_PASSWORD").expect("isolated password");
        assert!(port > 0 && synthetic_name(&database, "d_") && synthetic_name(&user, "u_"));
        assert_eq!(password.len(), 64);
        Self {
            port,
            database,
            user,
            password,
        }
    }

    fn address(&self) -> SocketAddr {
        SocketAddr::from((Ipv4Addr::LOCALHOST, self.port))
    }

    fn initialize(&self) {
        let config = NativeMysqlConfig::local(
            self.address(),
            &self.database,
            &self.user,
            self.password.clone(),
        )
        .unwrap_or_else(|_| panic!("isolated configuration rejected"));
        NativeMysqlStore::initialize_empty(config)
            .unwrap_or_else(|_| panic!("isolated empty database initialization failed"));
    }

    fn sql(&self) -> Conn {
        Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(self.port)
                .prefer_socket(false)
                .db_name(Some(&self.database))
                .user(Some(&self.user))
                .pass(Some(&self.password)),
        )
        .unwrap_or_else(|_| panic!("isolated database unavailable"))
    }

    fn read(&self) -> Output {
        Command::new(env!("CARGO_BIN_EXE_dof100-native-host"))
            .env_clear()
            .env("DNF100_DB_ADDRESS", self.address().to_string())
            .env("DNF100_DATABASE", &self.database)
            .env("DNF100_DB_USER", &self.user)
            .env("DNF100_DB_PASSWORD", &self.password)
            .arg("--read-operating-profile")
            .output()
            .unwrap_or_else(|_| panic!("isolated read command unavailable"))
    }
}

fn count(sql: &mut Conn, query: &str) -> u64 {
    sql.query_first(query)
        .unwrap_or_else(|_| panic!("isolated count unavailable"))
        .expect("isolated count")
}

fn snapshot(sql: &mut Conn) -> Option<(i64, String)> {
    sql.query_first(
        "SELECT revision,payload FROM cn100_documents WHERE document_key='operating-settings-v1'",
    )
    .unwrap_or_else(|_| panic!("isolated document check failed"))
}

fn set_fixture(sql: &mut Conn, payload: &str) {
    // Only synthetic fixture data; the production command never writes.
    sql.exec_drop(
        "INSERT INTO cn100_documents VALUES ('operating-settings-v1',3,:payload) ON DUPLICATE KEY UPDATE payload=:payload",
        params! { "payload" => payload },
    )
    .unwrap_or_else(|_| panic!("isolated fixture setup failed"));
}

fn assert_ok(output: Output, expected: &str) {
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(String::from_utf8(output.stdout).unwrap().trim(), expected);
}

fn assert_rejected(output: Output) {
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap().trim(),
        "Error: \"native operating profile: unsupported or invalid factory profile\""
    );
}

#[test]
#[ignore = "requires a fresh synthetic loopback database"]
fn operating_profile_read_is_whitelisted_and_read_only() {
    let fixture = Fixture::load();
    fixture.initialize();
    let mut sql = fixture.sql();
    assert!(snapshot(&mut sql).is_none());
    assert_ok(
        fixture.read(),
        "Native operating profile: default revision=0 pickup_rules=0 offers=0",
    );
    assert!(snapshot(&mut sql).is_none());

    set_fixture(&mut sql, r#"{"Revision":7,"Pickup":[],"Offers":[]}"#);
    let before = snapshot(&mut sql).expect("synthetic document");
    assert_ok(
        fixture.read(),
        "Native operating profile: persisted revision=7 pickup_rules=0 offers=0",
    );
    assert_eq!(snapshot(&mut sql).as_ref(), Some(&before));

    for payload in [
        r#"{"revision":-1,"pickup":[],"offers":[]}"#,
        r#"{"revision":7,"pickup":[{"synthetic":"marker"}],"offers":[]}"#,
        r#"{"revision":7,"pickup":[],"offers":[{"synthetic":"marker"}]}"#,
        r#"{"revision":7,"pickup":[],"offers":[],"synthetic":"marker"}"#,
        r#"{"revision":7,"Revision":8,"pickup":[],"offers":[]}"#,
        r#"{"revision":7,"offers":[]}"#,
        r#"[]"#,
    ] {
        set_fixture(&mut sql, payload);
        let before = snapshot(&mut sql).expect("synthetic document");
        assert_rejected(fixture.read());
        assert_eq!(snapshot(&mut sql).as_ref(), Some(&before));
    }
    assert_eq!(count(&mut sql, "SELECT COUNT(*) FROM cn100_documents"), 1);
    assert_eq!(count(&mut sql, "SELECT COUNT(*) FROM cn100_accounts"), 0);
    assert_eq!(count(&mut sql, "SELECT COUNT(*) FROM cn100_characters"), 0);
    assert_eq!(
        count(
            &mut sql,
            "SELECT COUNT(*) FROM cn100_world WHERE singleton=1 AND revision=0 AND globals_json='{}'"
        ),
        1
    );
}
