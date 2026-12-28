//! Only the deliberately prepared, synthetic local schema for this isolated test.
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use std::{
    env,
    process::{Command, Output},
    sync::Barrier,
    thread,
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
            .expect("isolated port configured")
            .parse()
            .expect("valid isolated port");
        let database = env::var("SYNTHETIC_STORE_DATABASE").expect("isolated schema configured");
        let user = env::var("SYNTHETIC_STORE_USERNAME").expect("isolated user configured");
        let password = env::var("SYNTHETIC_STORE_PASSWORD").expect("isolated password configured");
        assert!(port > 0 && synthetic_name(&database, "d_") && synthetic_name(&user, "u_"));
        assert!(password.len() == 64);
        Self {
            port,
            database,
            user,
            password,
        }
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

    fn cli(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_dof100-native-host"))
            .env_clear()
            .env("DNF100_DB_ADDRESS", format!("127.0.0.1:{}", self.port))
            .env("DNF100_DATABASE", &self.database)
            .env("DNF100_DB_USER", &self.user)
            .env("DNF100_DB_PASSWORD", &self.password)
            .args(args)
            .output()
            .unwrap_or_else(|_| panic!("local initialization command unavailable"))
    }
}

fn count(sql: &mut Conn, query: &str) -> u64 {
    sql.query_first(query)
        .unwrap_or_else(|_| panic!("isolated metadata query failed"))
        .expect("isolated count")
}

fn exec(sql: &mut Conn, query: &str) {
    sql.query_drop(query)
        .unwrap_or_else(|_| panic!("isolated fixture operation failed"));
}

fn objects(sql: &mut Conn) -> (u64, u64, u64) {
    (
        count(
            sql,
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE()",
        ),
        count(
            sql,
            "SELECT COUNT(*) FROM information_schema.routines WHERE routine_schema=DATABASE()",
        ),
        count(
            sql,
            "SELECT COUNT(*) FROM information_schema.events WHERE event_schema=DATABASE()",
        ),
    )
}

fn assert_nonempty(output: Output) {
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap().trim(),
        "Error: \"native database initialization: selected schema is not empty\""
    );
}

#[test]
#[ignore = "requires fresh isolated loopback schema for configured synthetic case"]
fn explicit_initialization_preserves_existing_schema() {
    let case = env::var("SYNTHETIC_INIT_CASE").expect("isolated case configured");
    assert!(matches!(
        case.as_str(),
        "empty" | "table" | "view" | "routine" | "event"
    ));
    let fixture = Fixture::load();
    let mut sql = fixture.sql();
    assert_eq!(objects(&mut sql), (0, 0, 0));

    // No normal startup or validation command implicitly creates any object.
    assert!(!fixture.cli(&[]).status.success());
    assert!(!fixture.cli(&["--validate-db"]).status.success());
    assert_eq!(objects(&mut sql), (0, 0, 0));
    if case != "empty" {
        let expected = match case.as_str() {
            "table" => {
                exec(
                    &mut sql,
                    "CREATE TABLE synthetic_marker (id INT PRIMARY KEY)",
                );
                exec(&mut sql, "INSERT INTO synthetic_marker VALUES (1)");
                (1, 0, 0)
            }
            "view" => {
                exec(
                    &mut sql,
                    "CREATE VIEW synthetic_marker AS SELECT 1 AS marker",
                );
                (1, 0, 0)
            }
            "routine" => {
                exec(&mut sql, "CREATE PROCEDURE synthetic_marker() SELECT 1");
                (0, 1, 0)
            }
            "event" => {
                // Disabled, no actual execution or background activity.
                exec(
                    &mut sql,
                    "CREATE EVENT synthetic_marker ON SCHEDULE AT CURRENT_TIMESTAMP + INTERVAL 1 DAY DISABLE DO SET @synthetic_marker = 1",
                );
                (0, 0, 1)
            }
            _ => unreachable!(),
        };
        assert_eq!(objects(&mut sql), expected);
        assert_nonempty(fixture.cli(&["--initialize-db"]));
        assert_eq!(objects(&mut sql), expected);
        if case == "table" || case == "view" {
            assert_eq!(count(&mut sql, "SELECT COUNT(*) FROM synthetic_marker"), 1);
        }
        return;
    }

    // Two explicit processes compete on the same fresh synthetic schema.
    // CREATE TABLE has no overwrite or IF NOT EXISTS mode.
    let barrier = Barrier::new(2);
    let (first, second) = thread::scope(|scope| {
        let first = scope.spawn(|| {
            barrier.wait();
            fixture.cli(&["initialize-db"])
        });
        let second = scope.spawn(|| {
            barrier.wait();
            fixture.cli(&["--initialize-db"])
        });
        (first.join().unwrap(), second.join().unwrap())
    });
    assert_ne!(first.status.success(), second.status.success());
    let (ok, rejected) = if first.status.success() {
        (first, second)
    } else {
        (second, first)
    };
    assert!(ok.stderr.is_empty());
    assert_eq!(
        String::from_utf8(ok.stdout).unwrap().trim(),
        "Native database initialization: ok (explicit local empty schema; no service started)"
    );
    assert!(rejected.stdout.is_empty());
    let diagnostic = String::from_utf8(rejected.stderr).unwrap();
    assert!(
        diagnostic.contains("selected schema is not empty")
            || diagnostic.contains("failed; schema may be partial")
    );
    assert_eq!(objects(&mut sql), (5, 0, 0));
    assert!(fixture.cli(&["--validate-db"]).status.success());
    assert_eq!(count(&mut sql, "SELECT COUNT(*) FROM cn100_accounts"), 0);
    assert_eq!(count(&mut sql, "SELECT COUNT(*) FROM cn100_characters"), 0);
    exec(
        &mut sql,
        "UPDATE cn100_world SET revision=7 WHERE singleton=1",
    );
    exec(
        &mut sql,
        "INSERT INTO cn100_documents VALUES ('synthetic-marker',3,'{}')",
    );
    assert_nonempty(fixture.cli(&["--initialize-db"]));
    assert_eq!(objects(&mut sql), (5, 0, 0));
    assert_eq!(
        count(
            &mut sql,
            "SELECT COUNT(*) FROM cn100_world WHERE singleton=1 AND revision=7 AND globals_json='{}'"
        ),
        1
    );
    assert_eq!(
        count(
            &mut sql,
            "SELECT COUNT(*) FROM cn100_documents WHERE document_key='synthetic-marker' AND revision=3 AND payload='{}'"
        ),
        1
    );
    assert_eq!(count(&mut sql, "SELECT COUNT(*) FROM cn100_accounts"), 0);
    assert_eq!(count(&mut sql, "SELECT COUNT(*) FROM cn100_characters"), 0);
}
