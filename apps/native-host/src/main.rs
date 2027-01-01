#[cfg(target_os = "linux")]
mod managed_process;
mod runtime_lock;

use dof100_native_host::{
    activity_control::{ActivityControl, ActivityEntry},
    auth::{AuthService, PendingLogins},
    auth_http::{AuthHttpServer, HostClock, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    journey_schedule::JourneySchedule,
    stage_launch_config::{LaunchConfig, load_local_launch_config},
    store::{NativeMysqlConfig, NativeMysqlStore, StoreError},
};
use std::{
    env,
    error::Error,
    io::{IsTerminal, Read},
    net::{Ipv4Addr, SocketAddr, TcpListener},
    sync::Arc,
};

fn setting(key: &str) -> Result<String, Box<dyn Error>> {
    env::var(key).map_err(|_| format!("required environment variable: {key}").into())
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct ActivityChange {
    master_enabled: bool,
    changes: Vec<ActivityEntry>,
}

fn local_activity_control() -> Result<ActivityControl, Box<dyn Error>> {
    let path = env::var_os("DNF100_ACTIVITIES_FILE")
        .filter(|path| !path.is_empty())
        .ok_or("DNF100_ACTIVITIES_FILE must be explicitly set for local administration")?;
    Ok(ActivityControl::new(std::path::PathBuf::from(path)))
}

fn local_activity_update(revision: &str) -> Result<(), Box<dyn Error>> {
    const MAX_CHANGE_BYTES: u64 = 1_048_576;
    let mut raw = Vec::new();
    std::io::stdin()
        .lock()
        .take(MAX_CHANGE_BYTES + 1)
        .read_to_end(&mut raw)?;
    if raw.len() as u64 > MAX_CHANGE_BYTES {
        return Err("activity changes input exceeds 1 MiB".into());
    }
    let change: ActivityChange = serde_json::from_slice(&raw)?;
    let next = local_activity_control()?.update_validated(
        revision.parse()?,
        change.master_enabled,
        &change.changes,
        |snapshot| {
            let candidate = serde_json::to_string(snapshot).map_err(std::io::Error::other)?;
            // Refuse a known unsupported combination before publishing a
            // configuration which could prevent the native host starting.
            JourneySchedule::from_shared_json(&candidate).map(|_| ())
        },
    )?;
    println!("{}", serde_json::to_string_pretty(&next)?);
    Ok(())
}

fn local_storage_target() -> Result<(SocketAddr, String), Box<dyn Error>> {
    let address = match env::var("DNF100_DB_ADDRESS") {
        Ok(value) => value,
        Err(env::VarError::NotPresent) => "127.0.0.1:3306".to_owned(),
        Err(env::VarError::NotUnicode(_)) => {
            return Err("native local storage configuration".into());
        }
    };
    let address: SocketAddr = address
        .parse()
        .map_err(|_| "native local storage configuration")?;
    let database = setting("DNF100_DATABASE")?;
    NativeMysqlConfig::validate_local_target(address, &database)?;
    Ok((address, database))
}

fn local_database_config() -> Result<NativeMysqlConfig, Box<dyn Error>> {
    let (db_address, database) = local_storage_target()?;
    Ok(NativeMysqlConfig::local(
        db_address,
        &database,
        &setting("DNF100_DB_USER")?,
        setting("DNF100_DB_PASSWORD")?,
    )?)
}

fn local_initialize_database() -> Result<(), Box<dyn Error>> {
    // Do not initialize a legacy schema when this configuration cannot start.
    local_stage_config_for_live_startup()?;
    let config = local_database_config()
        .map_err(|_| "native database initialization: invalid local configuration")?;
    NativeMysqlStore::initialize_empty(config).map_err(|error| match error {
        StoreError::AlreadyInitialized => {
            "native database initialization: selected schema is not empty"
        }
        StoreError::CommitOutcomeUnknown => {
            "native database initialization: commit outcome unknown; inspect before retry"
        }
        _ => "native database initialization: failed; schema may be partial, no automatic cleanup",
    })?;
    println!(
        "Native database initialization: ok (explicit local empty schema; no service started)"
    );
    Ok(())
}

/// Explicit ordinary local creation only. The legacy source operator's
/// credential replacement is deliberately not ported. The existing ordinary
/// registration service owns validation, password hashing, duplicate refusal
/// and the atomic creation; no listener, authentication grant or reset.
fn local_create_account(account: &str) -> Result<(), Box<dyn Error>> {
    const INVALID: &str = "native account creation: invalid ordinary account or password input";
    const UNAVAILABLE: &str = "native account creation: selected local database unavailable";
    const DUPLICATE: &str = "native account creation: account already exists; unchanged";
    // The supported ordinary registration password is at most 64 UTF-16 code
    // units. 256 bytes bounds UTF-8, including one final LF/CRLF. Never accept
    // credentials from process arguments or an echoing terminal.
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Err(INVALID.into());
    }
    let mut input = Vec::with_capacity(257);
    stdin
        .lock()
        .take(257)
        .read_to_end(&mut input)
        .map_err(|_| INVALID)?;
    if input.len() > 256 {
        return Err(INVALID.into());
    }
    if input.last() == Some(&b'\n') {
        input.pop();
        if input.last() == Some(&b'\r') {
            input.pop();
        }
    }
    let password = std::str::from_utf8(&input).map_err(|_| INVALID)?;
    if password.contains(['\r', '\n']) {
        return Err(INVALID.into());
    }
    let request =
        serde_json::to_vec(&serde_json::json!({"account": account, "password": password}))
            .map_err(|_| INVALID)?;
    // Invalid input fails before accessing the configured database. Use the
    // exact existing ordinary registration validator, not a weaker CLI rule.
    dof100_native_host::auth::parse_credentials(&request).map_err(|_| INVALID)?;
    let config = local_database_config().map_err(|_| UNAVAILABLE)?;
    // Existing optional private lock guard; no discovery or other process
    // intervention. Store::open never initializes a missing schema.
    let _runtime_lock = runtime_lock::acquire_configured()
        .map_err(|_| "native account creation: configured local runtime unavailable")?;
    let store = Arc::new(NativeMysqlStore::open(config).map_err(|_| UNAVAILABLE)?);
    let auth = AuthService::new(store, Arc::new(PendingLogins::default()));
    let now = SystemHostClock.unix_millis().map_err(|_| UNAVAILABLE)?;
    let now = i64::try_from(now / 1000).map_err(|_| UNAVAILABLE)?;
    match auth.register(&request, now) {
        Ok(reply) if reply.status == 200 => {
            println!("Native account creation: ok (new ordinary account)");
            Ok(())
        }
        Ok(reply) if reply.status == 409 => Err(DUPLICATE.into()),
        Ok(reply) if reply.status == 400 => Err(INVALID.into()),
        // A lost database commit acknowledgement is not safely retryable.
        Err(StoreError::CommitOutcomeUnknown) => {
            Err("native account creation: commit outcome unknown; inspect before retry".into())
        }
        _ => Err(UNAVAILABLE.into()),
    }
}

#[cfg(target_os = "linux")]
fn local_backup_mysql(destination: &str) -> Result<(), Box<dyn Error>> {
    let runtime = env::var_os("DNF100_RUNTIME_DIR")
        .ok_or("native private backup: explicit private runtime directory required")?;
    NativeMysqlStore::validate_private_backup_runtime(std::path::Path::new(&runtime))?;
    let lock = runtime_lock::acquire_configured()
        .map_err(|_| "native private backup: runtime lock unavailable")?
        .ok_or("native private backup: runtime lock required")?;
    let config = local_database_config()
        .map_err(|_| "native private backup: selected local database unavailable")?;
    NativeMysqlStore::create_private_backup(
        config,
        std::path::Path::new(&runtime),
        &lock,
        std::path::Path::new(destination),
    )?;
    println!("Native private backup: ok (new source-compatible ZIP)");
    Ok(())
}

#[cfg(target_os = "linux")]
fn local_restore_generated_mysql(
    input: &str,
    target: &str,
    owner: &str,
) -> Result<(), Box<dyn Error>> {
    const INVALID: &str = "native isolated empty restore: invalid generated local scope";
    let suffix = target
        .strip_prefix("dnf100_o010_native_target_")
        .filter(|s| !s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_digit()))
        .ok_or(INVALID)?;
    if !owner.strip_prefix("fixture_").is_some_and(|s| {
        s.len() == 12
            && s.bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    }) {
        return Err(INVALID.into());
    }
    let (address, selected) = local_storage_target().map_err(|_| INVALID)?;
    if address
        != "127.0.0.1:33360"
            .parse::<SocketAddr>()
            .map_err(|_| INVALID)?
        || selected != target
    {
        return Err(INVALID.into());
    }
    let user = setting("DNF100_DB_USER").map_err(|_| INVALID)?;
    if !user.strip_prefix("audit_").is_some_and(|s| {
        s.len() == 12
            && s.bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    }) {
        return Err(INVALID.into());
    }
    let runtime = env::var_os("DNF100_RUNTIME_DIR").ok_or(INVALID)?;
    let runtime = std::path::Path::new(&runtime);
    let input = std::path::Path::new(input);
    let parent = runtime.parent().ok_or(INVALID)?;
    let archive_dir = parent.join("source-archive");
    if !runtime.is_absolute()
        || runtime.file_name().and_then(|n| n.to_str()) != Some("target-runtime")
        || !parent
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("o010-native-"))
        || input.as_os_str() != archive_dir.join("source-backup.zip").as_os_str()
    {
        return Err(INVALID.into());
    }
    NativeMysqlStore::validate_private_backup_runtime(parent).map_err(|_| INVALID)?;
    NativeMysqlStore::validate_private_backup_runtime(runtime).map_err(|_| INVALID)?;
    NativeMysqlStore::validate_private_backup_runtime(&archive_dir).map_err(|_| INVALID)?;
    let lock = runtime_lock::acquire_configured()
        .map_err(|_| INVALID)?
        .ok_or(INVALID)?;
    let config = local_database_config().map_err(|_| INVALID)?;
    let source = format!("dnf100_o010_native_source_{suffix}");
    NativeMysqlStore::restore_generated_empty_backup(
        config,
        runtime,
        &lock,
        &archive_dir,
        &source,
        target,
        owner,
    )?;
    println!("Native isolated empty restore: ok (one generated local target)");
    Ok(())
}

fn local_operating_profile_read() -> Result<(), Box<dyn Error>> {
    const INVALID: &str = "native operating profile: unsupported or invalid factory profile";
    let config = local_database_config()
        .map_err(|_| "native operating profile: invalid local database configuration")?;
    let store = NativeMysqlStore::open(config)
        .map_err(|_| "native operating profile: local database unavailable")?;
    let document = store
        .native_document("operating-settings-v1")
        .map_err(|_| "native operating profile: unavailable")?;
    let pickup = dof100_native_host::ordinary3_session::factory_pickup_rules(document.as_ref())
        .map_err(|_| INVALID)?;
    if !pickup.as_array().is_some_and(Vec::is_empty) {
        return Err(INVALID.into());
    }

    let mut revision = 0;
    if let Some(value) = document.as_ref() {
        let object = value.as_object().ok_or(INVALID)?;
        let mut fields = std::collections::BTreeSet::new();
        for (key, value) in object {
            let key = key.to_ascii_lowercase();
            if !matches!(key.as_str(), "revision" | "pickup" | "offers")
                || !fields.insert(key.clone())
            {
                return Err(INVALID.into());
            }
            if key == "revision" {
                revision = value
                    .as_i64()
                    .filter(|&number| number >= 0)
                    .ok_or(INVALID)?;
            }
        }
    }
    // No raw rule, offer, unknown field, document row or player information
    // is returned. Only the supported empty local factory profile is readable.
    let source = if document.is_some() {
        "persisted"
    } else {
        "default"
    };
    println!("Native operating profile: {source} revision={revision} pickup_rules=0 offers=0");
    Ok(())
}

fn local_client_view_read() -> Result<(), Box<dyn Error>> {
    let config = local_database_config()
        .map_err(|_| "native client view read: invalid local database configuration")?;
    let store = NativeMysqlStore::open(config)
        .map_err(|_| "native client view read: selected local database unavailable")?;
    let view = store
        .read_client_view_settings()
        .map_err(|error| match error {
            StoreError::InvalidRecord => "native client view read: malformed settings",
            _ => "native client view read: selected local database unavailable",
        })?;
    let response =
        serde_json::to_string(&view).map_err(|_| "native client view read: malformed settings")?;
    println!("{response}");
    Ok(())
}

fn local_storage_check() -> Result<(), Box<dyn Error>> {
    local_storage_target().map_err(|_| "native storage check: invalid local target")?;
    println!("Native storage configuration: ok (local 100 edition MySQL target; no connection)");
    Ok(())
}

fn local_network_setting(key: &str, default: &str) -> Result<String, Box<dyn Error>> {
    match env::var(key) {
        Ok(value) => Ok(value),
        Err(env::VarError::NotPresent) => Ok(default.to_owned()),
        Err(env::VarError::NotUnicode(_)) => Err("native local network configuration".into()),
    }
}

fn local_game_config() -> Result<(SocketAddr, SocketAddr, NativeGameConfig), Box<dyn Error>> {
    let auth_address: SocketAddr = local_network_setting("DNF100_AUTH_BIND", "127.0.0.1:5052")?
        .parse()
        .map_err(|_| "native local network configuration")?;
    let game_address: SocketAddr = local_network_setting("DNF100_GAME_BIND", "127.0.0.1:10019")?
        .parse()
        .map_err(|_| "native local network configuration")?;
    if !auth_address.ip().is_loopback() || !game_address.ip().is_loopback() {
        return Err("native host listeners require loopback addresses".into());
    }
    // The local 100 edition accepts only the source loopback advertised address.
    // A different address requires a separately designed deployment mode.
    if local_network_setting("DNF100_PUBLIC_ADDRESS", "127.0.0.1")? != "127.0.0.1" {
        return Err("native local advertised address requires 127.0.0.1".into());
    }
    let game_config = NativeGameConfig {
        public_address: Ipv4Addr::LOCALHOST,
        relay_port: setting("DNF100_RELAY_PORT")?
            .parse()
            .map_err(|_| "native local network configuration")?,
        roster_slots: local_network_setting("DNF100_ROSTER_SLOTS", "50")?
            .parse()
            .map_err(|_| "native local network configuration")?,
    };
    Ok((auth_address, game_address, game_config))
}

fn local_network_check() -> Result<(), Box<dyn Error>> {
    let (_, _, game) =
        local_game_config().map_err(|_| "native network check: invalid local configuration")?;
    // Keep the same limits required by native startup; this command neither
    // opens a database nor binds, probes, or starts a listener.
    if game.relay_port == 0 || game.roster_slots > 50 {
        return Err("native network check: invalid local configuration".into());
    }
    use dof100_native_host::channel_inventory_preflight::{
        ChannelInventoryAudit, ReviewedSourcePin, load_local_channel_inventory,
    };
    let source = env::var_os("DNF100_CHANNEL_SOURCE_INVENTORY").map(std::path::PathBuf::from);
    let selection = env::var_os("DNF100_CHANNEL_SELECTION").map(std::path::PathBuf::from);
    let revision = env::var_os("DNF100_CHANNEL_SOURCE_COMMIT");
    let fingerprint = env::var_os("DNF100_CHANNEL_SOURCE_SHA256");
    let invalid = "native network check: invalid or unavailable local channel inventory";
    let pin = match (revision.as_deref(), fingerprint.as_deref()) {
        (None, None) => None,
        (Some(revision), Some(fingerprint)) => Some(ReviewedSourcePin {
            source_commit: revision.to_str().ok_or(invalid)?,
            artifact_sha256: fingerprint.to_str().ok_or(invalid)?,
        }),
        _ => return Err(invalid.into()),
    };
    let audit = load_local_channel_inventory(source.as_deref(), selection.as_deref(), pin)
        .map_err(|_| invalid)?;
    if let ChannelInventoryAudit::ExplicitDormant { selected_count } = audit {
        println!(
            "Native channel inventory: validated ({selected_count} selected; dormant; no service started)"
        );
    }
    println!("Native network configuration: ok (local loopback only; no service started)");
    Ok(())
}

fn local_stage_config_for_live_startup() -> Result<LaunchConfig, Box<dyn Error>> {
    // Only the trusted local startup path chooses the policy. A failed
    // explicit config is never historical. Validate before DB or listeners;
    // valid staged mode is still intentionally not live-ready.
    dof100_native_host::campaign86::configured()
        .map_err(|_| "invalid DNF100_STORY86_DIR story index")?;
    let stage_path = env::var_os("DNF100_STAGE_LAUNCH_CONFIG").map(std::path::PathBuf::from);
    let stage_config = load_local_launch_config(stage_path.as_deref())
        .map_err(|_| "native stage launch configuration invalid or unavailable")?;
    stage_config
        .require_live_startup_ready()
        .map_err(|_| "native staged launch runtime not yet ready")?;
    Ok(stage_config)
}

fn local_preflight() -> Result<(), Box<dyn Error>> {
    let stage_config = local_stage_config_for_live_startup()?;
    let database = local_database_config()
        .map_err(|_| "native preflight: invalid local database configuration")?;
    let store =
        NativeMysqlStore::open_with_launch_config(database, stage_config).map_err(|error| {
            match error {
                StoreError::InvalidRecord => "native preflight: incompatible local database",
                _ => "native preflight: local database unavailable",
            }
        })?;
    let (auth_address, game_address, game_config) = local_game_config()
        .map_err(|_| "native preflight: invalid local listener configuration")?;
    NativeGameServer::preflight_local_startup(
        &store,
        game_address,
        &game_config,
        env::var_os("DNF100_ACTIVITIES_FILE").map(std::path::PathBuf::from),
    )
    .map_err(|error| error.to_string())?;

    // Check only the two explicit loopback endpoints, together as on startup.
    // No connection is accepted and no host service is started.
    let auth = TcpListener::bind(auth_address)
        .map_err(|_| "native preflight: configured authentication endpoint unavailable")?;
    let game = TcpListener::bind(game_address)
        .map_err(|_| "native preflight: configured game endpoint unavailable")?;
    auth.set_nonblocking(true)
        .map_err(|_| "native preflight: configured authentication endpoint unavailable")?;
    game.set_nonblocking(true)
        .map_err(|_| "native preflight: configured game endpoint unavailable")?;
    drop(game);
    drop(auth);

    println!(
        "Native startup preflight: ok (local database, configuration, resources and configured ports; no service started)"
    );
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    // Validate explicit local arguments before dispatch. The Unicode-only
    // iterator can panic on an invalid OS argument and disclose its bytes.
    let args = env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string()
                .map_err(|_| "use --help for native host configuration")
        })
        .collect::<Result<Vec<_>, _>>()?;
    if let [command, dir] = args.as_slice()
        && command == "--check-stage-resources"
    {
        use dof100_domain::content_stage::ContentStage;
        let resources =
            dof100_native_host::stage_resources::StageResources::load(std::path::Path::new(dir))?;
        let (a, b) = resources.coverage(ContentStage::Level86);
        let (c, d) = resources.coverage(ContentStage::Level90);
        println!(
            "stage86={a}/{b} stage90={c}/{d} epic85={} epic90={} hell_routes={} starter_nodes={}",
            resources.hell.epic_count(85),
            resources.hell.epic_count(90),
            resources.hell.rooms().len(),
            resources.starter.item_count()
        );
        return Ok(());
    }
    if args == ["--help"] {
        println!("Local read-only stage data check: --check-stage-resources <directory>");
        println!(
            "dof100-native-host\nExisting native cn100_* MySQL schema; loopback listeners.\nRequired environment: DNF100_DATABASE, DNF100_DB_USER, DNF100_DB_PASSWORD, DNF100_RELAY_PORT.\nOptional: DNF100_DB_ADDRESS=127.0.0.1:3306 DNF100_AUTH_BIND=127.0.0.1:5052 DNF100_GAME_BIND=127.0.0.1:10019 DNF100_PUBLIC_ADDRESS=127.0.0.1 DNF100_ROSTER_SLOTS=50 DNF100_ACTIVITIES_FILE=<activities.json> DNF100_RUNTIME_DIR=<absolute private local directory (Unix, optional)>.\nCurrent town admission supports basic level 1-100 characters, ordinary inventory and saved quests; advanced saved systems remain pending.\nExplicit local database initialization (existing empty selected schema only, no service started):\n  --initialize-db (alias: initialize-db; never overwrites or automatically cleans up)\nForeground local host (existing default or explicit run):\n  run\nLocal database validation (configured loopback database only; read-only, no listeners):\n  --validate-db (alias: validate-db)\n  --preflight (alias: preflight; checks configured local startup, no service started)\nLocal read-only factory operating profile (configured local database; no rule contents):\n  --read-operating-profile\nLocal storage target validation (no credentials or database connection):\n  --check-storage-config (alias: check-storage-config)\nLocal network policy validation (no database or listener):\n  --check-network-config (alias: check-network-config)\nLocal runtime ownership (no database or listener):\n  --status (alias: status; reports optional local lock, not readiness; configured Linux adds managed startup observation, not health)\nLocal operator commands (require DNF100_ACTIVITIES_FILE; no database or listener):\n  --activities-read\n  --activities-update <expected revision>  (JSON stdin: MasterEnabled, Changes).\nThe activities commands do not start or stop the server. Supported Journey/weekly switches are re-read at the next command boundary; other handlers may need a controlled restart."
        );
        println!(
            "Local managed start | stop (Linux, existing private DNF100_RUNTIME_DIR; no forced termination)."
        );
        println!(
            "Local create-account <account> (new ordinary account only; password via redirected stdin, not arguments)."
        );
        println!(
            "Local backup-mysql --output <absolute private new .zip> (Linux; existing local schema and private runtime lock)."
        );
        println!(
            "Local restore-mysql --input <generated private source-backup.zip> --empty-target <explicit generated target> --source-owner <generated owner> (Linux; isolated local test scope only, never over existing data)."
        );
        println!(
            "Local --quest-ticket-list (supported static completion-ticket catalogue; no database or item issuance)."
        );
        println!(
            "Local --item-options <known-item-id> (15 verified original static metadata rows only; canEdit is source catalogue metadata, not native edit capability; no database, actor, grant or equipment action)."
        );
        return Ok(());
    }
    match args.as_slice() {
        [
            command,
            input_flag,
            input,
            target_flag,
            target,
            owner_flag,
            owner,
        ] if command == "restore-mysql"
            && input_flag == "--input"
            && target_flag == "--empty-target"
            && owner_flag == "--source-owner" =>
        {
            #[cfg(target_os = "linux")]
            {
                return local_restore_generated_mysql(input, target, owner);
            }
            #[cfg(not(target_os = "linux"))]
            {
                let _ = (input, target, owner);
                return Err("native isolated empty restore: unsupported platform".into());
            }
        }
        [command, flag, destination] if command == "backup-mysql" && flag == "--output" => {
            #[cfg(target_os = "linux")]
            {
                return local_backup_mysql(destination);
            }
            #[cfg(not(target_os = "linux"))]
            {
                let _ = destination;
                return Err("native private backup: unsupported platform".into());
            }
        }
        [command, account] if command == "create-account" => {
            return local_create_account(account);
        }
        [command] if command == "start" => {
            #[cfg(target_os = "linux")]
            {
                return managed_process::start().map_err(Into::into);
            }
            #[cfg(not(target_os = "linux"))]
            {
                return Err("native managed runtime: unsupported platform".into());
            }
        }
        [command] if command == "stop" => {
            #[cfg(target_os = "linux")]
            {
                return managed_process::stop().map_err(Into::into);
            }
            #[cfg(not(target_os = "linux"))]
            {
                return Err("native managed runtime: unsupported platform".into());
            }
        }
        [command] if command == "--quest-ticket-list" => {
            let catalog = dof100_native_host::completion_ticket_catalog::catalog()?;
            println!("{}", serde_json::to_string(&catalog)?);
            return Ok(());
        }
        [command, item] if command == "--item-options" => {
            let id = item
                .parse::<u32>()
                .map_err(|_| "unsupported static source item ID")?;
            if id == 0 || id.to_string() != *item {
                return Err("unsupported static source item ID".into());
            }
            let options = dof100_native_host::item_options_source_read::read(id)
                .map_err(|_| "unsupported static source item ID")?;
            println!("{}", serde_json::to_string(&options)?);
            return Ok(());
        }
        [command] if command == "--read-operating-profile" => {
            return local_operating_profile_read();
        }
        [command] if command == "client-view-read" || command == "--client-view-read" => {
            return local_client_view_read();
        }
        [command] if command == "--initialize-db" || command == "initialize-db" => {
            return local_initialize_database();
        }
        [command] if command == "--check-storage-config" || command == "check-storage-config" => {
            return local_storage_check();
        }
        [command] if command == "--check-network-config" || command == "check-network-config" => {
            return local_network_check();
        }
        [command] if command == "--status" || command == "status" => {
            println!(
                "Native runtime status: {}",
                runtime_lock::configured_status()?
            );
            #[cfg(target_os = "linux")]
            if env::var_os("DNF100_RUNTIME_DIR").is_some() {
                println!(
                    "Native managed startup: {}",
                    managed_process::configured_startup_observation()
                );
            }
            return Ok(());
        }
        [command] if command == "--preflight" || command == "preflight" => {
            return local_preflight();
        }
        [command] if command == "--validate-db" || command == "validate-db" => {
            let report = NativeMysqlStore::validate_database(local_database_config()?)?;
            println!(
                "Native database validation: ok (accounts={}, characters={}, documents={})",
                report.accounts, report.characters, report.documents
            );
            return Ok(());
        }
        [command] if command == "--activities-read" => {
            let snapshot = local_activity_control()?.read()?;
            println!("{}", serde_json::to_string_pretty(&snapshot)?);
            return Ok(());
        }
        [command, revision] if command == "--activities-update" => {
            return local_activity_update(revision);
        }
        _ => {}
    }
    // Only the fixed local start controller invokes this ordinary run mode.
    // It must supply an exact private launch record through the child's pipe.
    let managed_child = args == ["run", "--managed-local"];
    if !args.is_empty() && args != ["run"] && !managed_child {
        return Err("use --help for native host configuration".into());
    }
    let stage_config = local_stage_config_for_live_startup()?;
    #[cfg(not(target_os = "linux"))]
    if managed_child {
        return Err("native managed runtime: unsupported platform".into());
    }
    #[cfg(target_os = "linux")]
    let managed = if managed_child {
        Some(managed_process::enter_configured()?)
    } else {
        None
    };
    let _runtime_lock = if managed_child {
        None
    } else {
        runtime_lock::acquire_configured()?
    };
    let config = local_database_config()?;
    let store = Arc::new(NativeMysqlStore::open_with_launch_config(
        config,
        stage_config,
    )?);
    store
        .check_launch_realm_consistency()
        .map_err(|_| "native stage launch realm inconsistent or unavailable")?;
    let (auth_address, game_address, game_config) = local_game_config()?;
    let pending = Arc::new(PendingLogins::default());
    let auth_listener = TcpListener::bind(auth_address)?;
    let game_listener = TcpListener::bind(game_address)?;
    let _auth = AuthHttpServer::start(
        auth_listener,
        Arc::new(AuthService::new(Arc::clone(&store), Arc::clone(&pending))),
    )?;
    let _game = NativeGameServer::start_with_clock_and_activity_file(
        game_listener,
        store,
        pending,
        game_config,
        Arc::new(SystemHostClock),
        env::var_os("DNF100_ACTIVITIES_FILE").map(std::path::PathBuf::from),
    )?;

    println!("native authentication and game listeners started on loopback");
    #[cfg(target_os = "linux")]
    if let Some(manager) = managed {
        let readiness = manager.mark_ready();
        if matches!(readiness, Ok(true)) {
            while !manager.stop_requested() {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
        // A readiness/record error must still stop the services before their
        // manager releases the ownership lock.
        let cleared = manager.clear_ready();
        // Both existing listener shutdown methods signal and join their own
        // workers. The managed ownership record and lock remain held until
        // these cooperative joins have completed; there is no forced kill.
        let shutdown = std::thread::scope(|scope| {
            let auth = scope.spawn(move || _auth.stop());
            _game.stop();
            auth.join()
                .map_err(|_| "native managed runtime: shutdown failed")
        });
        readiness?;
        cleared?;
        shutdown?;
        return Ok(());
    }
    loop {
        std::thread::park();
    }
}
