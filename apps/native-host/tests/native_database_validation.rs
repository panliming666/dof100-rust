//! Validate the explicitly configured synthetic local schema; never a player database.
use dof100_native_host::store::{
    AccountRecord, CharacterRecord, NativeDatabaseValidationError, NativeMysqlConfig,
    NativeMysqlStore,
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::json;
use std::{
    collections::BTreeMap,
    env,
    net::{Ipv4Addr, SocketAddr},
    process::{Command, Output},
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
    fn cli(&self, flag: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_dof100-native-host"))
            .arg(flag)
            .env("DNF100_DB_ADDRESS", self.address().to_string())
            .env("DNF100_DATABASE", &self.database)
            .env("DNF100_DB_USER", &self.username)
            .env("DNF100_DB_PASSWORD", &self.password)
            .env_remove("DNF100_RELAY_PORT")
            .output()
            .unwrap_or_else(|_| panic!("isolated validation command failed to start"))
    }
}

fn seed(sql: &mut Conn) -> CharacterRecord {
    let account = AccountRecord {
        id: "synthetic-validation-owner".into(),
        created: 0,
        password_hash: None,
        other: BTreeMap::new(),
    };
    let row = CharacterRecord {
        id: 1,
        account_id: account.id.clone(),
        slot: 0,
        name: "Synthetic".into(),
        level: 1,
        job: 0,
        state_json: json!({"synthetic_marker": true}).to_string(),
        favorite_slot: 0,
        other: BTreeMap::new(),
    };
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,1,:payload)",
        params! {
            "id" => &account.id,
            "payload" => serde_json::to_string(&account).unwrap(),
        },
    )
    .unwrap_or_else(|_| panic!("isolated account fixture insert failed"));
    sql.exec_drop(
        "INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,0,:name,1,:payload)",
        params! {
            "id" => row.id,
            "owner" => &row.account_id,
            "name" => &row.name,
            "payload" => serde_json::to_string(&row).unwrap(),
        },
    )
    .unwrap_or_else(|_| panic!("isolated character fixture insert failed"));
    sql.exec_drop(
        "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,1,:payload)",
        params! {"key"=>"synthetic-document","payload"=>json!({"synthetic": true}).to_string()},
    )
    .unwrap_or_else(|_| panic!("isolated document fixture insert failed"));
    row
}

fn replace_snapshot(sql: &mut Conn, snapshot: &serde_json::Value) {
    sql.exec_drop(
        "UPDATE cn100_characters SET snapshot_json=:payload WHERE character_id=1",
        params! {"payload"=>snapshot.to_string()},
    )
    .unwrap_or_else(|_| panic!("isolated data fault setup failed"));
}

fn assert_cli_error(output: Output, category: &str) {
    assert!(!output.status.success(), "validation must return nonzero");
    assert!(
        output.stdout.is_empty(),
        "failed validation must not publish a success report"
    );
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains(category),
        "validation error category missing"
    );
    assert!(
        !error.contains("synthetic-validation-owner"),
        "validation leaked an owner"
    );
}

#[test]
#[ignore = "requires a new isolated MySQL schema; targeted workflow only"]
fn native_database_validation_is_read_only_and_categorizes_failures() {
    let config = IsolatedConfig::from_env();
    let store = NativeMysqlStore::initialize_empty(config.config()).unwrap();
    let empty = NativeMysqlStore::validate_database(config.config()).unwrap();
    assert_eq!(
        (empty.accounts, empty.characters, empty.documents),
        (0, 0, 0)
    );

    let mut sql = config.sql();
    let row = seed(&mut sql);
    let before = store.account_snapshot(&row.account_id).unwrap();
    let document_before = store.native_document("synthetic-document").unwrap();
    let report = NativeMysqlStore::validate_database(config.config()).unwrap();
    assert_eq!(
        (report.accounts, report.characters, report.documents),
        (1, 1, 1)
    );
    let output = config.cli("--validate-db");
    assert!(
        output.status.success(),
        "configured isolated validation failed"
    );
    assert!(
        output.stderr.is_empty(),
        "successful validation reported an error"
    );
    assert!(
        output.stdout.as_slice()
            == b"Native database validation: ok (accounts=1, characters=1, documents=1)\n",
        "unexpected or non-redacted validation output"
    );
    let alias = config.cli("validate-db");
    assert!(alias.status.success(), "validation alias failed");
    assert!(alias.stdout == output.stdout, "alias output differs");

    let after = store.account_snapshot(&row.account_id).unwrap();
    assert_eq!(before.revision, after.revision);
    assert_eq!(before.globals, after.globals);
    assert_eq!(before.characters, after.characters);
    assert_eq!(
        store.native_document("synthetic-document").unwrap(),
        document_before
    );

    let intact = serde_json::to_value(&row).unwrap();
    let mut broken = intact.clone();
    broken["StateJson"] = json!("not a JSON object");
    replace_snapshot(&mut sql, &broken);
    assert!(matches!(
        NativeMysqlStore::validate_database(config.config()),
        Err(NativeDatabaseValidationError::InvalidData)
    ));
    assert_cli_error(config.cli("--validate-db"), "InvalidData");

    broken = intact.clone();
    broken["Level"] = json!(999);
    replace_snapshot(&mut sql, &broken);
    assert!(matches!(
        NativeMysqlStore::validate_database(config.config()),
        Err(NativeDatabaseValidationError::InvalidData)
    ));
    replace_snapshot(&mut sql, &intact);
    assert_eq!(
        NativeMysqlStore::validate_database(config.config()).unwrap(),
        report
    );

    sql.query_drop("ALTER TABLE cn100_characters DROP FOREIGN KEY cn100_character_owner")
        .unwrap_or_else(|_| panic!("isolated schema fault setup failed"));
    assert!(matches!(
        NativeMysqlStore::validate_database(config.config()),
        Err(NativeDatabaseValidationError::InvalidSchema)
    ));
    assert_cli_error(config.cli("--validate-db"), "InvalidSchema");
    sql.query_drop("ALTER TABLE cn100_characters ADD CONSTRAINT cn100_character_owner FOREIGN KEY(account_id) REFERENCES cn100_accounts(account_id)")
        .unwrap_or_else(|_| panic!("isolated schema fault cleanup failed"));
    assert_eq!(
        NativeMysqlStore::validate_database(config.config()).unwrap(),
        report
    );

    sql.query_drop("DROP TABLE cn100_documents")
        .unwrap_or_else(|_| panic!("isolated missing table fixture failed"));
    assert!(matches!(
        NativeMysqlStore::validate_database(config.config()),
        Err(NativeDatabaseValidationError::InvalidSchema)
    ));
    assert_cli_error(config.cli("--validate-db"), "InvalidSchema");

    // Explicitly missing synthetic database on the same isolated loopback server.
    let missing = NativeMysqlConfig::local(
        config.address(),
        "synthetic_database_not_present",
        &config.username,
        config.password.clone(),
    )
    .unwrap();
    assert!(matches!(
        NativeMysqlStore::validate_database(missing),
        Err(NativeDatabaseValidationError::Unavailable)
    ));
    assert!(
        NativeMysqlConfig::local(
            SocketAddr::from((Ipv4Addr::UNSPECIFIED, config.port)),
            &config.database,
            &config.username,
            config.password.clone(),
        )
        .is_err()
    );
}
