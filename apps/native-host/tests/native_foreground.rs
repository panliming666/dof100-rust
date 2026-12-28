#![cfg(unix)]
//! Only an isolated child of this test, synthetic schema, and explicit local ports.
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use std::{
    env,
    fs::{self, DirBuilder},
    io::{BufRead, BufReader},
    net::{SocketAddr, TcpListener},
    os::unix::fs::DirBuilderExt,
    path::PathBuf,
    process::{Child, Command, Output, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

const READY: &str = "native authentication and game listeners started on loopback";

fn synthetic_name(value: &str, prefix: &str) -> bool {
    value.strip_prefix(prefix).is_some_and(|suffix| {
        suffix.len() == 20
            && suffix
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    })
}

struct RuntimeDir(PathBuf);
impl RuntimeDir {
    fn new() -> Self {
        let mut random = [0u8; 16];
        getrandom::fill(&mut random).unwrap();
        let suffix: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
        let path = env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("native-foreground-{suffix}"));
        DirBuilder::new().mode(0o700).create(&path).unwrap();
        Self(path)
    }
}
impl Drop for RuntimeDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct Fixture {
    db_port: u16,
    database: String,
    user: String,
    password: String,
    runtime: RuntimeDir,
    auth: SocketAddr,
    game: SocketAddr,
}
impl Fixture {
    fn new() -> Self {
        let db_port: u16 = env::var("SYNTHETIC_STORE_PORT")
            .expect("isolated port")
            .parse()
            .expect("valid isolated port");
        let database = env::var("SYNTHETIC_STORE_DATABASE").expect("isolated database");
        let user = env::var("SYNTHETIC_STORE_USERNAME").expect("isolated user");
        let password = env::var("SYNTHETIC_STORE_PASSWORD").expect("isolated password");
        assert!(db_port > 0 && synthetic_name(&database, "d_") && synthetic_name(&user, "u_"));
        assert_eq!(password.len(), 64);
        let auth = TcpListener::bind("127.0.0.1:0").unwrap();
        let game = TcpListener::bind("127.0.0.1:0").unwrap();
        Self {
            db_port,
            database,
            user,
            password,
            runtime: RuntimeDir::new(),
            auth: auth.local_addr().unwrap(),
            game: game.local_addr().unwrap(),
        }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_dof100-native-host"));
        command
            .env_clear()
            .env("DNF100_DB_ADDRESS", format!("127.0.0.1:{}", self.db_port))
            .env("DNF100_DATABASE", &self.database)
            .env("DNF100_DB_USER", &self.user)
            .env("DNF100_DB_PASSWORD", &self.password)
            .env("DNF100_RUNTIME_DIR", &self.runtime.0)
            .env("DNF100_AUTH_BIND", self.auth.to_string())
            .env("DNF100_GAME_BIND", self.game.to_string())
            .env("DNF100_RELAY_PORT", self.auth.port().to_string())
            .args(args);
        command
    }

    fn cli(&self, args: &[&str]) -> Output {
        self.command(args)
            .output()
            .unwrap_or_else(|_| panic!("isolated local command unavailable"))
    }

    fn sql(&self) -> Conn {
        Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(self.db_port)
                .prefer_socket(false)
                .db_name(Some(&self.database))
                .user(Some(&self.user))
                .pass(Some(&self.password)),
        )
        .unwrap_or_else(|_| panic!("isolated database unavailable"))
    }
}

// No PID lookup or external process control: only this test's owned child.
struct OwnChild(Child);
impl Drop for OwnChild {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
        }
        let _ = self.0.wait();
    }
}
impl OwnChild {
    fn start(mut command: Command) -> (Self, mpsc::Receiver<()>) {
        let mut child = command
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap_or_else(|_| panic!("isolated foreground child unavailable"));
        let stdout = child.stdout.take().expect("isolated stdout pipe");
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            // Never print or persist child output; only a fixed ready marker.
            let mut reader = BufReader::new(stdout);
            let mut line = String::new();
            loop {
                line.clear();
                match reader.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) if line.trim() == READY => {
                        let _ = sender.send(());
                    }
                    Ok(_) => {}
                }
            }
        });
        (Self(child), receiver)
    }
}

fn assert_failed_start(command: Command) {
    let (mut child, ready) = OwnChild::start(command);
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        assert!(ready.try_recv().is_err(), "unexpected readiness");
        if let Some(status) = child.0.try_wait().unwrap() {
            assert!(!status.success());
            assert!(ready.try_recv().is_err(), "unexpected readiness");
            return;
        }
        assert!(Instant::now() < deadline, "failed start did not exit");
        thread::sleep(Duration::from_millis(25));
    }
}

fn assert_status(fixture: &Fixture, expected: &str) {
    let output = fixture.cli(&["--status"]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap().trim(),
        format!("Native runtime status: {expected}")
    );
}

fn count(sql: &mut Conn, query: &str) -> u64 {
    sql.query_first(query)
        .unwrap_or_else(|_| panic!("isolated count unavailable"))
        .expect("isolated count")
}

#[test]
#[ignore = "requires fresh synthetic local database"]
fn foreground_uses_existing_startup_and_releases_owned_resources() {
    let fixture = Fixture::new();
    let mut sql = fixture.sql();
    assert_eq!(
        count(
            &mut sql,
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE()"
        ),
        0
    );

    assert_failed_start(fixture.command(&["run"]));
    assert_status(&fixture, "not held");
    assert_eq!(
        count(
            &mut sql,
            "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE()"
        ),
        0
    );

    assert!(fixture.cli(&["--initialize-db"]).status.success());
    let mut invalid = fixture.command(&["run"]);
    invalid.env("DNF100_PUBLIC_ADDRESS", "0.0.0.0");
    assert_failed_start(invalid);
    assert_status(&fixture, "not held");

    let (mut child, ready) = OwnChild::start(fixture.command(&["run"]));
    assert!(
        ready.recv_timeout(Duration::from_secs(20)).is_ok(),
        "foreground readiness not observed"
    );
    assert!(child.0.try_wait().unwrap().is_none());
    assert_status(&fixture, "held (not a readiness check)");
    assert_failed_start(fixture.command(&["run"]));
    assert!(child.0.try_wait().unwrap().is_none());

    // End just the child we created, not a PID from configuration or discovery.
    child.0.kill().unwrap();
    child.0.wait().unwrap();
    assert_status(&fixture, "not held");
    // These are exactly the two selected local endpoints, never a port scan.
    let auth = TcpListener::bind(fixture.auth).unwrap();
    let game = TcpListener::bind(fixture.game).unwrap();
    drop((auth, game));

    let validation = fixture.cli(&["--validate-db"]);
    assert!(validation.status.success());
    assert_eq!(
        String::from_utf8(validation.stdout).unwrap().trim(),
        "Native database validation: ok (accounts=0, characters=0, documents=0)"
    );
    assert_eq!(
        count(
            &mut sql,
            "SELECT COUNT(*) FROM cn100_world WHERE singleton=1 AND revision=0 AND globals_json='{}'"
        ),
        1
    );
}
