//! Explicit startup preflight in a new isolated local schema, no game service.
use dof100_native_host::store::{NativeMysqlConfig, NativeMysqlStore};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::json;
use std::{
    env, fs,
    net::{Ipv4Addr, SocketAddr, TcpListener},
    path::Path,
    process::{Command, Output},
    time::{SystemTime, UNIX_EPOCH},
};

struct IsolatedConfig {
    port: u16,
    database: String,
    username: String,
    password: String,
}
impl IsolatedConfig {
    fn from_env() -> Self {
        Self {
            port: env::var("SYNTHETIC_STORE_PORT")
                .expect("isolated port")
                .parse()
                .expect("valid isolated port"),
            database: env::var("SYNTHETIC_STORE_DATABASE").expect("isolated database"),
            username: env::var("SYNTHETIC_STORE_USERNAME").expect("isolated username"),
            password: env::var("SYNTHETIC_STORE_PASSWORD").expect("isolated password"),
        }
    }
    fn address(&self) -> SocketAddr {
        SocketAddr::from((Ipv4Addr::LOCALHOST, self.port))
    }
    fn config(&self) -> NativeMysqlConfig {
        NativeMysqlConfig::local(
            self.address(),
            &self.database,
            &self.username,
            self.password.clone(),
        )
        .expect("valid isolated config")
    }
    fn sql(&self) -> Conn {
        Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some(Ipv4Addr::LOCALHOST.to_string()))
                .tcp_port(self.port)
                .db_name(Some(self.database.clone()))
                .user(Some(self.username.clone()))
                .pass(Some(self.password.clone()))
                .prefer_socket(false),
        )
        .unwrap_or_else(|_| panic!("isolated SQL connection failed"))
    }
    fn cli(
        &self,
        flag: &str,
        auth: SocketAddr,
        game: SocketAddr,
        relay: u16,
        roster: u16,
        activity: Option<&Path>,
        database: Option<&str>,
    ) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_dof100-native-host"));
        command
            .arg(flag)
            .env("DNF100_DB_ADDRESS", self.address().to_string())
            .env("DNF100_DATABASE", database.unwrap_or(&self.database))
            .env("DNF100_DB_USER", &self.username)
            .env("DNF100_DB_PASSWORD", &self.password)
            .env("DNF100_AUTH_BIND", auth.to_string())
            .env("DNF100_GAME_BIND", game.to_string())
            .env("DNF100_PUBLIC_ADDRESS", Ipv4Addr::LOCALHOST.to_string())
            .env("DNF100_RELAY_PORT", relay.to_string())
            .env("DNF100_ROSTER_SLOTS", roster.to_string())
            .env_remove("DNF100_ACTIVITIES_FILE");
        if let Some(activity) = activity {
            command.env("DNF100_ACTIVITIES_FILE", activity);
        }
        command
            .output()
            .unwrap_or_else(|_| panic!("isolated preflight command failed to start"))
    }
}

fn local_bind(address: SocketAddr) -> TcpListener {
    TcpListener::bind(address).unwrap_or_else(|_| panic!("isolated loopback fixture bind failed"))
}

fn pair() -> (SocketAddr, SocketAddr) {
    let a = local_bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)));
    let b = local_bind(SocketAddr::from((Ipv4Addr::LOCALHOST, 0)));
    let addresses = (a.local_addr().unwrap(), b.local_addr().unwrap());
    drop(b);
    drop(a);
    addresses
}

fn assert_error(output: Output, category: &str, secret: &str) {
    assert!(!output.status.success(), "preflight must return nonzero");
    assert!(
        output.stdout.is_empty(),
        "failed preflight must not produce success"
    );
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains(category),
        "preflight failure category missing"
    );
    assert!(
        !error.contains(secret),
        "preflight leaked a fixture password"
    );
}

#[test]
#[ignore = "requires a new isolated MySQL schema; targeted workflow only"]
fn native_preflight_checks_existing_startup_without_starting_services() {
    let config = IsolatedConfig::from_env();
    let store = NativeMysqlStore::initialize_empty(config.config()).unwrap();
    let before_world = store.world_revision().unwrap();
    let (auth, game) = pair();
    let relay = auth.port();
    let output = config.cli("--preflight", auth, game, relay, 50, None, None);
    assert!(
        output.status.success(),
        "configured isolated preflight failed"
    );
    assert!(
        output.stderr.is_empty(),
        "successful preflight reported an error"
    );
    assert!(
        output.stdout.as_slice()
            == b"Native startup preflight: ok (local database, configuration, resources and configured ports; no service started)\n",
        "unexpected or non-redacted preflight output"
    );
    let alias = config.cli("preflight", auth, game, relay, 50, None, None);
    assert!(alias.status.success(), "preflight alias failed");
    assert!(alias.stdout == output.stdout, "alias output differs");

    // Success released both explicitly checked ports without launching listeners.
    let auth_probe = local_bind(auth);
    let game_probe = local_bind(game);
    drop(game_probe);
    drop(auth_probe);

    let busy = local_bind(auth);
    assert_error(
        config.cli("--preflight", auth, game, relay, 50, None, None),
        "configured authentication endpoint unavailable",
        &config.password,
    );
    assert_eq!(busy.local_addr().unwrap(), auth);
    drop(busy);
    let busy = local_bind(game);
    assert_error(
        config.cli("--preflight", auth, game, relay, 50, None, None),
        "configured game endpoint unavailable",
        &config.password,
    );
    assert_eq!(busy.local_addr().unwrap(), game);
    // Failure on the second endpoint also released the first.
    drop(local_bind(auth));
    drop(busy);

    assert_error(
        config.cli("--preflight", auth, game, 0, 50, None, None),
        "invalid game configuration",
        &config.password,
    );
    assert_error(
        config.cli("--preflight", auth, game, relay, 51, None, None),
        "invalid game configuration",
        &config.password,
    );
    let invalid = SocketAddr::from((Ipv4Addr::UNSPECIFIED, auth.port()));
    assert_error(
        config.cli("--preflight", invalid, game, relay, 50, None, None),
        "invalid local listener configuration",
        &config.password,
    );

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let activity = env::temp_dir().join(format!(
        "synthetic-native-preflight-{}-{now}.json",
        std::process::id()
    ));
    fs::write(&activity, b"{").unwrap();
    let invalid_activity = config.cli("--preflight", auth, game, relay, 50, Some(&activity), None);
    assert!(fs::read(&activity).unwrap() == b"{");
    fs::remove_file(&activity).unwrap();
    assert_error(
        invalid_activity,
        "invalid activity configuration",
        &config.password,
    );

    let mut sql = config.sql();
    let unsupported = json!({"revision": 0, "pickup": [{}], "offers": []});
    sql.exec_drop(
        "INSERT INTO cn100_documents(document_key,revision,payload) VALUES('operating-settings-v1',1,:payload)",
        params!{"payload"=>unsupported.to_string()},
    )
    .unwrap_or_else(|_| panic!("isolated operating config fixture insert failed"));
    assert_error(
        config.cli("--preflight", auth, game, relay, 50, None, None),
        "unsupported or unavailable operating configuration",
        &config.password,
    );
    assert_eq!(
        store.native_document("operating-settings-v1").unwrap(),
        Some(unsupported)
    );
    assert_eq!(store.world_revision().unwrap(), before_world);
    sql.query_drop("DELETE FROM cn100_documents WHERE document_key='operating-settings-v1'")
        .unwrap_or_else(|_| panic!("isolated operating config fixture cleanup failed"));

    assert_error(
        config.cli(
            "--preflight",
            auth,
            game,
            relay,
            50,
            None,
            Some("synthetic_database_not_present"),
        ),
        "local database unavailable",
        &config.password,
    );
    assert_eq!(store.world_revision().unwrap(), before_world);
    assert!(
        store
            .native_document("operating-settings-v1")
            .unwrap()
            .is_none()
    );
    assert!(
        config
            .cli("--preflight", auth, game, relay, 50, None, None)
            .status
            .success()
    );
}
