//! Actual read of the original two-field non-private display policy through
//! an existing, explicitly selected isolated local store. No player records.
use dof100_native_host::store::{NativeMysqlConfig, NativeMysqlStore};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::process::{Command, Output};

struct Fixture {
    database: String,
    user: String,
    password: String,
}
fn generated(v: &str, prefix: &str, len: usize) -> bool {
    v.strip_prefix(prefix).is_some_and(|tail| {
        tail.len() == len
            && tail
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}
impl Fixture {
    fn new() -> Self {
        let required = |key: &str| std::env::var(key).expect("isolated display read environment");
        let f = Self {
            database: required("CLIENT_VIEW_TEST_DATABASE"),
            user: required("CLIENT_VIEW_TEST_SQL_USER"),
            password: required("CLIENT_VIEW_TEST_SQL_PASSWORD"),
        };
        assert!(
            f.database
                .strip_prefix("dnf100_g003_native_")
                .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        );
        assert!(generated(&f.user, "audit_", 12) && generated(&f.password, "", 48));
        f
    }
    fn config(&self) -> NativeMysqlConfig {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &self.database,
            &self.user,
            self.password.clone(),
        )
        .unwrap()
    }
    fn sql(&self) -> Conn {
        Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(&self.database))
                .user(Some(&self.user))
                .pass(Some(self.password.clone())),
        )
        .unwrap()
    }
    fn cli(&self, flag: &str) -> Output {
        let output = Command::new(env!("CARGO_BIN_EXE_dof100-native-host"))
            .arg(flag)
            .env_clear()
            .env("DNF100_DB_ADDRESS", "127.0.0.1:33360")
            .env("DNF100_DATABASE", &self.database)
            .env("DNF100_DB_USER", &self.user)
            .env("DNF100_DB_PASSWORD", &self.password)
            .output()
            .unwrap();
        for secret in [&self.user, &self.password, &self.database] {
            assert!(
                !output
                    .stdout
                    .windows(secret.len())
                    .any(|v| v == secret.as_bytes())
                    && !output
                        .stderr
                        .windows(secret.len())
                        .any(|v| v == secret.as_bytes()),
                "only fixed non-private display output"
            );
        }
        output
    }
}
fn physical(sql: &mut Conn) -> Value {
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    let accounts: u64 = sql
        .query_first("SELECT COUNT(*) FROM cn100_accounts")
        .unwrap()
        .unwrap();
    let roles: u64 = sql
        .query_first("SELECT COUNT(*) FROM cn100_characters")
        .unwrap()
        .unwrap();
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    assert!(
        accounts == 0 && roles == 0,
        "no account or role records in fixture"
    );
    json!({"Revision": revision, "Globals": globals, "Documents": documents})
}
fn read(f: &Fixture, sql: &mut Conn, flag: &str, revision: i64, hide: bool) {
    let before = physical(sql);
    let out = f.cli(flag);
    assert!(out.status.success() && out.stderr.is_empty());
    assert!(
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
            == json!({"Revision": revision, "HideStory": hide}),
        "exact original two-field response"
    );
    assert!(physical(sql) == before, "display query must not write");
}
fn rejected(f: &Fixture, sql: &mut Conn) {
    let before = physical(sql);
    let out = f.cli("--client-view-read");
    assert!(
        !out.status.success()
            && out.stdout.is_empty()
            && String::from_utf8(out.stderr).unwrap().trim()
                == "Error: \"native client view read: malformed settings\""
    );
    assert!(
        physical(sql) == before,
        "invalid display document unchanged"
    );
}
fn replace(sql: &mut Conn, payload: &str) {
    // Synthetic fixture setup. SQL row revision is deliberately distinct
    // from the original record's own payload Revision.
    sql.exec_drop(
        "INSERT INTO cn100_documents(document_key,revision,payload) VALUES('client-view-settings',17,:p) ON DUPLICATE KEY UPDATE payload=VALUES(payload)",
        params! {"p" => payload},
    )
    .unwrap();
}

#[test]
#[ignore = "dedicated isolated loopback MySQL; exact targeted local read test"]
fn actual_local_client_view_read() {
    let f = Fixture::new();
    let mut sql = f.sql();
    println!("NATIVE_CLIENT_VIEW_READ_STAGE:empty-schema");
    let out = f.cli("--client-view-read");
    assert!(!out.status.success() && out.stdout.is_empty());
    let tables: u64 = sql
        .query_first("SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE()")
        .unwrap()
        .unwrap();
    assert!(tables == 0, "query cannot create schema");
    NativeMysqlStore::initialize_empty(f.config()).unwrap();

    println!("NATIVE_CLIENT_VIEW_READ_STAGE:source-default");
    read(&f, &mut sql, "--client-view-read", 0, true);
    println!("NATIVE_CLIENT_VIEW_READ_STAGE:source-persisted");
    for (payload, revision, hide) in [
        ("{}", 0, true),
        (
            r#"{"Revision":4,"HideStory":false,"Future":{"synthetic":1}}"#,
            4,
            false,
        ),
        (r#"{"Revision":9}"#, 9, true),
        (r#"{"hideStory":false,"revision":99}"#, 0, true),
        (r#"{"Revision":-1,"HideStory":true}"#, -1, true),
    ] {
        replace(&mut sql, payload);
        read(&f, &mut sql, "client-view-read", revision, hide);
    }
    println!("NATIVE_CLIENT_VIEW_READ_STAGE:malformed-refusal");
    for payload in [
        "null",
        "[]",
        "false",
        r#"{"HideStory":null}"#,
        r#"{"HideStory":0}"#,
        r#"{"HideStory":"false"}"#,
        r#"{"Revision":null}"#,
        r#"{"Revision":"0"}"#,
        r#"{"Revision":9223372036854775808}"#,
    ] {
        replace(&mut sql, payload);
        rejected(&f, &mut sql);
    }
    // The existing native schema itself rejects syntactically invalid JSON.
    // Prove that independent boundary without weakening its check or trying
    // to fabricate an impossible persisted document for the CLI.
    let before_invalid_syntax = physical(&mut sql);
    let rejected_syntax = sql.exec_drop(
        "UPDATE cn100_documents SET payload=:p WHERE document_key='client-view-settings'",
        params! {"p" => "not-json"},
    );
    assert!(rejected_syntax.is_err());
    assert!(physical(&mut sql) == before_invalid_syntax);
    replace(&mut sql, r#"{"Revision":23,"HideStory":false}"#);
    read(&f, &mut sql, "--client-view-read", 23, false);
    println!(
        "NATIVE_CLIENT_VIEW_READ_PASS source_default=1 persisted=6 malformed_refusals=9 invalid_json_storage_refusal=1 no_writes=true no_auto_schema=true exact_two_fields=true"
    );
}
