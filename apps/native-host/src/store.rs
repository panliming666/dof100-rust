use mysql::{Conn, Opts, OptsBuilder, TxOpts, params, prelude::Queryable};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{collections::BTreeMap, error::Error, fmt, net::SocketAddr, time::Duration};

mod adventure_name;
mod airship_first_fleet;
pub(crate) mod anton86;
pub(crate) use airship_first_fleet::formation_evidence::{
    FormationEvidence, KnownFormation, KnownNavigation, KnownRumor, KnownTrade,
};
mod arad;
pub(crate) mod arad_conquest_no_run_refusal;
mod assault_gift;
#[cfg(target_os = "linux")]
mod backup;
pub(crate) mod battlepass_first_page_evidence;
mod entry;
pub(crate) mod epic_choice_refusal;
pub(crate) mod forest_display_evidence;
mod fruit_welfare_first;
mod growth_gate_denial;
mod growth_roster_designation;
mod growth_welcome_first;
pub(crate) use growth_roster_designation::{
    KnownRosterDesignation, PriorZeroRead, RosterRead, RosterWriteOutcome,
};
pub(crate) use growth_welcome_first::{
    KnownWelcomeFirst, Verified9501Settled, Verified9502Paid, Verified9502Settled,
    Verified9503Paid, Verified9503Settled, Verified9507Paid, Verified9507Settled,
    VerifiedAcceleration9501Entry, VerifiedLevel10Claim,
};
mod honey_first;
mod jar_free_wood;
pub(crate) use fruit_welfare_first::{FruitWelfareRead, KnownFruitMinute};
pub(crate) use jar_free_wood::WoodOwnerView;
mod jar_quote;
pub(crate) use jar_quote::JarQuoteOwnerView;
pub(crate) mod jewel_refusal;
mod journey;
pub(crate) mod knight_history_denial;
mod local_gold_trade;
pub(crate) mod miang_refusal;
mod native_options;
mod ordinary3;
mod panda;
mod rename;
mod role_delete;
pub(crate) use role_delete::DeleteRequest;
mod pixel_daily_claim;
pub(crate) use pixel_daily_claim::{DailyClaimRead, KnownDailyClaim};
mod pixel_boss_refusal;
mod pixel_entry;
mod pixel_held_product;
mod pixel_manual_recall_evidence;
pub(crate) use pixel_manual_recall_evidence::{KnownTrip, TripEvidence};
mod pixel_product_preview;
mod role_order;
mod roles;
mod selection;
mod session;
mod stage_account_init;
mod stage_initial_role_audit;
mod stage_launch_realm;
mod stage_realm_bootstrap;
pub(crate) use stage_account_init::FreshInsertWitness as FreshStageInsertWitness;
#[cfg(test)]
mod stage_account_init_tests;
#[cfg(test)]
mod stage_migration_audit;
mod validation;
mod weekly_mission_login;
mod world_tree_closed_refusal;
mod world_tree_login;
pub use arad::PreparedAradOverview;
#[cfg(target_os = "linux")]
pub use backup::{PrivateBackupError, PrivateRestoreError};
pub use entry::PreparedTownEntry;
pub use journey::{JourneyDocument, PreparedJourney, PreparedJourneyProjection};
pub use local_gold_trade::{
    LocalGoldTrade, LocalGoldTradeReceipt, LocalTradeActor, LocalTradeError,
};
pub use roles::CharacterRecord;
pub(crate) use roles::fatigue_day;
pub use selection::PreparedSelectionStage;
pub use session::{
    PreparedSessionCommand, TownRestOperation, VerifiedStory3147Entry, VerifiedStory3148Entry,
    VerifiedStory3149Entry,
};
pub use validation::{NativeDatabaseValidationError, NativeDatabaseValidationReport};

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum StoreError {
    Unavailable,
    InvalidRecord,
    InvalidConfig,
    AlreadyInitialized,
    RevisionConflict,
    CommitOutcomeUnknown,
}
impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "native store: {self:?}")
    }
}
impl Error for StoreError {}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct AccountRecord {
    pub id: String,
    pub created: i64,
    pub password_hash: Option<String>,
    #[serde(flatten)]
    pub other: BTreeMap<String, Value>,
}

#[derive(Clone)]
pub struct NativeAccountSnapshot {
    pub revision: i64,
    pub globals: Value,
    pub account: AccountRecord,
    pub characters: Vec<CharacterRecord>,
}

pub trait AccountRepository: Send + Sync {
    fn account(&self, account: &str) -> Result<Option<AccountRecord>, StoreError>;
    fn create_account(
        &self,
        account: &str,
        hash: &str,
        now_seconds: i64,
    ) -> Result<bool, StoreError>;
}

/// Password is supplied separately, never serialized or included in diagnostics.
pub struct NativeMysqlConfig {
    options: Opts,
}
impl NativeMysqlConfig {
    /// Validate only the explicit local storage target, without credentials,
    /// constructing connection options, or making a database connection.
    pub fn validate_local_target(address: SocketAddr, database: &str) -> Result<(), StoreError> {
        if !address.ip().is_loopback()
            || address.port() == 0
            || database.is_empty()
            || !database
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(StoreError::InvalidConfig);
        }
        Ok(())
    }

    pub fn local(
        address: SocketAddr,
        database: &str,
        user: &str,
        password: String,
    ) -> Result<Self, StoreError> {
        Self::validate_local_target(address, database)?;
        if user.is_empty() {
            return Err(StoreError::InvalidConfig);
        }
        let options: Opts = OptsBuilder::new()
            .ip_or_hostname(Some(address.ip().to_string()))
            .tcp_port(address.port())
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password))
            .prefer_socket(false)
            .tcp_connect_timeout(Some(Duration::from_secs(5)))
            .read_timeout(Some(Duration::from_secs(10)))
            .write_timeout(Some(Duration::from_secs(10)))
            .into();
        Ok(Self { options })
    }
}

/// Actual cn100_* storage. It does not use synthetic adapter fixtures or fall back to memory.
pub struct NativeMysqlStore {
    config: NativeMysqlConfig,
    launch_config: crate::stage_launch_config::LaunchConfig,
}
impl NativeMysqlStore {
    fn connection(config: &NativeMysqlConfig) -> Result<Conn, StoreError> {
        Conn::new(config.options.clone()).map_err(|_| StoreError::Unavailable)
    }
    /// Existing historical callers retain the exact original configuration.
    pub fn open(config: NativeMysqlConfig) -> Result<Self, StoreError> {
        Self::open_with_launch_config(
            config,
            crate::stage_launch_config::LaunchConfig::historical(),
        )
    }

    /// Keep the already parsed immutable local launch policy, without enabling
    /// any route or account initialization. No database write is added here.
    pub fn open_with_launch_config(
        config: NativeMysqlConfig,
        launch_config: crate::stage_launch_config::LaunchConfig,
    ) -> Result<Self, StoreError> {
        let mut connection = Self::connection(&config)?;
        Self::require_schema(&mut connection)?;
        Ok(Self {
            config,
            launch_config,
        })
    }

    pub fn launch_config(&self) -> &crate::stage_launch_config::LaunchConfig {
        &self.launch_config
    }
    fn require_schema(connection: &mut Conn) -> Result<(), StoreError> {
        let version: Option<i32> = connection
            .query_first("SELECT version FROM cn100_schema WHERE singleton=1")
            .map_err(|_| StoreError::Unavailable)?;
        if version != Some(1) {
            return Err(StoreError::InvalidRecord);
        }
        let world: Option<(i64, String)> = connection
            .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
            .map_err(|_| StoreError::Unavailable)?;
        let (revision, globals) = world.ok_or(StoreError::InvalidRecord)?;
        if revision < 0 {
            return Err(StoreError::InvalidRecord);
        }
        let value: Value = serde_json::from_str(&globals).map_err(|_| StoreError::InvalidRecord)?;
        if !value.is_object()
            || value.get("Accounts").is_some()
            || value.get("Characters").is_some()
        {
            return Err(StoreError::InvalidRecord);
        }
        Ok(())
    }
    /// Explicit initialization is separate from open and accepts an empty selected schema only.
    pub fn initialize_empty(config: NativeMysqlConfig) -> Result<Self, StoreError> {
        Self::initialize_empty_inner(config, None)
    }

    /// Explicit operator-only initialization candidate for a genuinely empty
    /// selected schema. No command, registration, or startup caller.
    pub fn initialize_empty_with_staged_realm(
        config: NativeMysqlConfig,
        launch: crate::stage_launch_config::LaunchConfig,
    ) -> Result<Self, StoreError> {
        // Reject historical mode before connecting or creating any objects.
        crate::stage_launch_config::continuity::expected_new_realm(&launch)
            .map_err(|_| StoreError::InvalidConfig)?;
        Self::initialize_empty_inner(config, Some(launch))
    }

    fn initialize_empty_inner(
        config: NativeMysqlConfig,
        launch: Option<crate::stage_launch_config::LaunchConfig>,
    ) -> Result<Self, StoreError> {
        let mut connection = Self::connection(&config)?;
        // Tables includes views; also refuse any visible routine or event in
        // this exact selected schema. Do not inspect other schemas or contents.
        let objects: Option<u64> = connection
            .query_first(
                "SELECT (SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE()) + (SELECT COUNT(*) FROM information_schema.routines WHERE routine_schema=DATABASE()) + (SELECT COUNT(*) FROM information_schema.events WHERE event_schema=DATABASE())",
            )
            .map_err(|_| StoreError::Unavailable)?;
        if objects != Some(0) {
            return Err(StoreError::AlreadyInitialized);
        }
        // MySQL DDL commits individually. A failure never drops or rewrites
        // existing objects; a partial schema is refused on the next attempt.
        for sql in SCHEMA {
            connection
                .query_drop(sql)
                .map_err(|_| StoreError::Unavailable)?;
        }
        let mut tx = connection
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        tx.query_drop("INSERT INTO cn100_schema VALUES (1,1)")
            .map_err(|_| StoreError::Unavailable)?;
        tx.query_drop("INSERT INTO cn100_world VALUES (1,0,'{}')")
            .map_err(|_| StoreError::Unavailable)?;
        if let Some(launch) = launch.as_ref() {
            stage_realm_bootstrap::insert_new_realm_pair(&mut tx, launch)?;
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        match launch {
            Some(launch) => Self::open_with_launch_config(config, launch),
            None => Self::open(config),
        }
    }
    pub fn world_revision(&self) -> Result<i64, StoreError> {
        let mut connection = Self::connection(&self.config)?;
        connection
            .query_first("SELECT revision FROM cn100_world WHERE singleton=1")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)
    }
    pub fn world_globals(&self) -> Result<Value, StoreError> {
        let mut connection = Self::connection(&self.config)?;
        Self::require_schema(&mut connection)?;
        let raw: String = connection
            .query_first("SELECT globals_json FROM cn100_world WHERE singleton=1")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)
    }
    pub fn native_document(&self, key: &str) -> Result<Option<Value>, StoreError> {
        let mut connection = Self::connection(&self.config)?;
        Self::require_schema(&mut connection)?;
        let raw: Option<String> = connection
            .exec_first(
                "SELECT payload FROM cn100_documents WHERE document_key=:key",
                params! {"key"=>key},
            )
            .map_err(|_| StoreError::Unavailable)?;
        raw.map(|raw| serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord))
            .transpose()
    }
    /// One repeatable-read view of the native world and exact owner roster.
    /// Packet producers cannot join an old list with a newer account ledger.
    pub fn account_snapshot(&self, account: &str) -> Result<NativeAccountSnapshot, StoreError> {
        self.account_snapshot_with_all_characters(account)
            .map(|(snapshot, _)| snapshot)
    }
    /// Guild selection needs foreign rows from the same world read as the
    /// owner roster. Keep both views in one transaction.
    pub fn account_snapshot_with_all_characters(
        &self,
        account: &str,
    ) -> Result<(NativeAccountSnapshot, Vec<CharacterRecord>), StoreError> {
        let mut sql = Self::connection(&self.config)?;
        Self::require_schema(&mut sql)?;
        let mut tx = sql
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        let (revision, globals): (i64, String) = tx
            .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let raw: String = tx
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:id",
                params! {"id"=>account},
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::InvalidRecord)?;
        let record: AccountRecord =
            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if record.id != account || revision < 0 {
            return Err(StoreError::InvalidRecord);
        }
        let all_characters = roles::read_roles(&mut tx)?;
        let mut characters: Vec<_> = all_characters
            .iter()
            .filter(|r| r.account_id == account)
            .cloned()
            .collect();
        characters.sort_by_key(|r| r.slot);
        let globals: Value =
            serde_json::from_str(&globals).map_err(|_| StoreError::InvalidRecord)?;
        if !globals.is_object() {
            return Err(StoreError::InvalidRecord);
        }
        Ok((
            NativeAccountSnapshot {
                revision,
                globals,
                account: record,
                characters,
            },
            all_characters,
        ))
    }
}
impl AccountRepository for NativeMysqlStore {
    fn account(&self, account: &str) -> Result<Option<AccountRecord>, StoreError> {
        let mut connection = Self::connection(&self.config)?;
        Self::require_schema(&mut connection)?;
        let raw: Option<String> = connection
            .exec_first(
                "SELECT snapshot_json FROM cn100_accounts WHERE account_id=:id",
                params! {"id"=>account},
            )
            .map_err(|_| StoreError::Unavailable)?;
        let Some(raw) = raw else {
            return Ok(None);
        };
        let record: AccountRecord =
            serde_json::from_str(&raw).map_err(|_| StoreError::InvalidRecord)?;
        if record.id != account {
            return Err(StoreError::InvalidRecord);
        }
        Ok(Some(record))
    }
    fn create_account(
        &self,
        account: &str,
        hash: &str,
        now_seconds: i64,
    ) -> Result<bool, StoreError> {
        // Existing live path remains historical, exactly as before.
        self.create_account_inner(account, hash, now_seconds, None)
    }
}

impl NativeMysqlStore {
    // No live staged caller. Only the future separately reviewed local
    // startup wiring or private isolated test may supply validated config.
    fn create_account_inner(
        &self,
        account: &str,
        hash: &str,
        now_seconds: i64,
        stage: Option<&crate::stage_launch_config::LaunchConfig>,
    ) -> Result<bool, StoreError> {
        if account.is_empty()
            || account.len() > 30
            || !account.bytes().all(|b| (b'!'..=b'~').contains(&b))
            || now_seconds < 0
        {
            return Err(StoreError::InvalidRecord);
        }
        let mut connection = Self::connection(&self.config)?;
        Self::require_schema(&mut connection)?;
        let mut tx = connection
            .start_transaction(TxOpts::default())
            .map_err(|_| StoreError::Unavailable)?;
        let world: Option<(i64, String)> = tx
            .query_first(
                "SELECT revision,globals_json FROM cn100_world WHERE singleton=1 FOR UPDATE",
            )
            .map_err(|_| StoreError::Unavailable)?;
        let (revision, globals) = world.ok_or(StoreError::InvalidRecord)?;
        let existing: Option<u8> = tx
            .exec_first(
                "SELECT 1 FROM cn100_accounts WHERE account_id=:id",
                params! {"id"=>account},
            )
            .map_err(|_| StoreError::Unavailable)?;
        if existing.is_some() {
            return Ok(false);
        }
        // An explicit reviewed mode is validated against persisted realm
        // and exact own absent stage key before any original writes.
        let staged = stage
            .map(|config| stage_account_init::prepare(&mut tx, config, account, revision))
            .transpose()?;
        let next = revision.checked_add(1).ok_or(StoreError::InvalidRecord)?;
        let mut globals: Value =
            serde_json::from_str(&globals).map_err(|_| StoreError::InvalidRecord)?;
        let prior_globals = globals.clone();
        let map = globals.as_object_mut().ok_or(StoreError::InvalidRecord)?;
        // Match FileDb defaults serialized by the first original account commit.
        // All existing values, including unrelated gameplay state, are retained.
        map.entry("NextCharId").or_insert(json!(1));
        map.entry("LatestAuctionChange")
            .or_insert(json!("00000000-0000-0000-0000-000000000000"));
        for name in [
            "BattlePass",
            "BladeSong",
            "DevilServices",
            "PcRoomClaims",
            "RubyChests",
            "PremiumExpirations",
            "AccountCargoItems",
            "AccountCera",
            "OperatingLimits",
            "AccountCargoCapacity",
            "AdventureGroups",
            "AdventureAccounts",
            "SocialAccounts",
            "AccountTutorialFlags",
        ] {
            map.entry(name).or_insert_with(|| json!({}));
        }
        let pools = map
            .entry("AccountFixedMaterials")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?;
        pools
            .entry(account)
            .or_insert(json!({"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}));
        crate::legacy_fixed::preserve_globals(&prior_globals, &globals)?;
        let ordinal: Option<i32> = tx
            .query_first("SELECT COALESCE(MAX(ordinal_value),-1)+1 FROM cn100_accounts")
            .map_err(|_| StoreError::Unavailable)?;
        let ordinal = ordinal.ok_or(StoreError::InvalidRecord)?;
        let record = AccountRecord {
            id: account.to_owned(),
            created: now_seconds,
            password_hash: Some(hash.to_owned()),
            other: BTreeMap::new(),
        };
        let snapshot = serde_json::to_string(&record).map_err(|_| StoreError::InvalidRecord)?;
        tx.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:snapshot)", params! {"id"=>account,"ordinal"=>ordinal,"snapshot"=>snapshot}).map_err(|_| StoreError::Unavailable)?;
        let inserted_rows = tx.affected_rows();
        tx.exec_drop("UPDATE cn100_world SET revision=:next,globals_json=:globals WHERE singleton=1 AND revision=:old", params! {"next"=>next,"old"=>revision,"globals"=>globals.to_string()}).map_err(|_| StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::RevisionConflict);
        }
        if let (Some(config), Some(prepared)) = (stage, staged) {
            if let Err(error) = stage_account_init::complete(
                &mut tx,
                config,
                prepared,
                inserted_rows,
                ordinal,
                now_seconds,
                next,
            ) {
                // Stage doc and the original owner/world writes are one
                // transaction. No retry on an uncertain outcome.
                return match tx.rollback() {
                    Ok(()) => Err(error),
                    Err(_) => Err(StoreError::CommitOutcomeUnknown),
                };
            }
        }
        tx.commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
        Ok(true)
    }
}

const SCHEMA: &[&str] = &[
    "CREATE TABLE cn100_schema(singleton TINYINT NOT NULL PRIMARY KEY,version INT NOT NULL,CHECK(singleton=1)) ENGINE=InnoDB",
    "CREATE TABLE cn100_world(singleton TINYINT NOT NULL PRIMARY KEY,revision BIGINT NOT NULL,globals_json LONGTEXT CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,CHECK(singleton=1),CHECK(JSON_VALID(globals_json))) ENGINE=InnoDB",
    "CREATE TABLE cn100_accounts(account_id VARCHAR(128) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL PRIMARY KEY,ordinal_value INT NOT NULL,snapshot_json LONGTEXT CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,CHECK(JSON_VALID(snapshot_json))) ENGINE=InnoDB",
    "CREATE TABLE cn100_characters(character_id INT NOT NULL PRIMARY KEY,account_id VARCHAR(128) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,slot_value INT NOT NULL,character_name VARCHAR(128) CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,ordinal_value INT NOT NULL,snapshot_json LONGTEXT CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,UNIQUE KEY account_slot(account_id,slot_value),CONSTRAINT cn100_character_owner FOREIGN KEY(account_id) REFERENCES cn100_accounts(account_id),CHECK(character_id BETWEEN 1 AND 65535),CHECK(JSON_VALID(snapshot_json))) ENGINE=InnoDB",
    "CREATE TABLE cn100_documents(document_key VARCHAR(128) CHARACTER SET ascii COLLATE ascii_bin NOT NULL PRIMARY KEY,revision BIGINT NOT NULL,payload LONGTEXT CHARACTER SET utf8mb4 COLLATE utf8mb4_bin NOT NULL,CHECK(JSON_VALID(payload))) ENGINE=InnoDB",
];

pub(crate) use growth_welcome_first::Verified9503Reward;
