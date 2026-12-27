use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::AuthHttpServer,
    game::{NativeGameConfig, NativeGameServer},
    store::{NativeMysqlConfig, NativeMysqlStore},
};
use std::{
    env,
    error::Error,
    net::{Ipv4Addr, SocketAddr, TcpListener},
    sync::Arc,
};

fn setting(key: &str) -> Result<String, Box<dyn Error>> {
    env::var(key).map_err(|_| format!("required environment variable: {key}").into())
}
fn main() -> Result<(), Box<dyn Error>> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if args == ["--help"] {
        println!(
            "dof100-native-host\nExisting native cn100_* MySQL schema; loopback listeners.\nRequired environment: DNF100_DATABASE, DNF100_DB_USER, DNF100_DB_PASSWORD, DNF100_RELAY_PORT.\nOptional: DNF100_DB_ADDRESS=127.0.0.1:3306 DNF100_AUTH_BIND=127.0.0.1:5052 DNF100_GAME_BIND=127.0.0.1:10019 DNF100_PUBLIC_ADDRESS=127.0.0.1 DNF100_ROSTER_SLOTS=50.\nCurrent town admission supports basic level 1-100 characters, ordinary inventory and saved quests; advanced saved systems remain pending."
        );
        return Ok(());
    }
    if !args.is_empty() {
        return Err("use --help for native host configuration".into());
    }
    let db_address: SocketAddr = env::var("DNF100_DB_ADDRESS")
        .unwrap_or_else(|_| "127.0.0.1:3306".into())
        .parse()?;
    let config = NativeMysqlConfig::local(
        db_address,
        &setting("DNF100_DATABASE")?,
        &setting("DNF100_DB_USER")?,
        setting("DNF100_DB_PASSWORD")?,
    )?;
    let store = Arc::new(NativeMysqlStore::open(config)?);
    let auth_address: SocketAddr = env::var("DNF100_AUTH_BIND")
        .unwrap_or_else(|_| "127.0.0.1:5052".into())
        .parse()?;
    let game_address: SocketAddr = env::var("DNF100_GAME_BIND")
        .unwrap_or_else(|_| "127.0.0.1:10019".into())
        .parse()?;
    if !auth_address.ip().is_loopback() || !game_address.ip().is_loopback() {
        return Err("native host listeners require loopback addresses".into());
    }
    let public_address: Ipv4Addr = env::var("DNF100_PUBLIC_ADDRESS")
        .unwrap_or_else(|_| "127.0.0.1".into())
        .parse()?;
    let game_config = NativeGameConfig {
        public_address,
        relay_port: setting("DNF100_RELAY_PORT")?.parse()?,
        roster_slots: env::var("DNF100_ROSTER_SLOTS")
            .unwrap_or_else(|_| "50".into())
            .parse()?,
    };
    let pending = Arc::new(PendingLogins::default());
    let auth_listener = TcpListener::bind(auth_address)?;
    let game_listener = TcpListener::bind(game_address)?;
    let _auth = AuthHttpServer::start(
        auth_listener,
        Arc::new(AuthService::new(Arc::clone(&store), Arc::clone(&pending))),
    )?;
    let _game = if let Some(path) = env::var_os("DNF100_JOURNEY_ACTIVITIES_FILE") {
        let schedule = dof100_native_host::journey_schedule::JourneySchedule::from_json(
            &std::fs::read_to_string(path)?,
        )?;
        NativeGameServer::start_with_journey_schedule(
            game_listener,
            store,
            pending,
            game_config,
            Arc::new(dof100_native_host::auth_http::SystemHostClock),
            schedule,
        )?
    } else {
        NativeGameServer::start(game_listener, store, pending, game_config)?
    };
    println!("native authentication and game listeners started on loopback");
    loop {
        std::thread::park();
    }
}
