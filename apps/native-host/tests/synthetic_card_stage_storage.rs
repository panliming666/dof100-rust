//! Real isolated-store sequencing tests with no actual reward or account login.
use dof100_native_host::store::{
    AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError,
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::json;
use std::collections::BTreeMap;
use std::env;
use std::net::{Ipv4Addr, SocketAddr};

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
                .expect("isolated store port")
                .parse()
                .expect("valid isolated store port"),
            database: env::var("SYNTHETIC_STORE_DATABASE").expect("isolated store database"),
            username: env::var("SYNTHETIC_STORE_USERNAME").expect("isolated store username"),
            password: env::var("SYNTHETIC_STORE_PASSWORD").expect("isolated store password"),
        }
    }

    fn config(&self) -> NativeMysqlConfig {
        NativeMysqlConfig::local(
            SocketAddr::from((Ipv4Addr::LOCALHOST, self.port)),
            &self.database,
            &self.username,
            self.password.clone(),
        )
        .expect("valid isolated store config")
    }

    fn seed_connection(&self) -> Conn {
        let options = OptsBuilder::new()
            .ip_or_hostname(Some(Ipv4Addr::LOCALHOST.to_string()))
            .tcp_port(self.port)
            .db_name(Some(self.database.clone()))
            .user(Some(self.username.clone()))
            .pass(Some(self.password.clone()))
            .prefer_socket(false);
        Conn::new(options).unwrap_or_else(|_| panic!("isolated seed connection failed"))
    }
}

fn seed_pair(sql: &mut Conn, owner: &str, id: u16, initial_state: &str) {
    let account = AccountRecord {
        id: owner.into(),
        created: 0,
        password_hash: None,
        other: BTreeMap::new(),
    };
    let row = CharacterRecord {
        id,
        account_id: owner.into(),
        slot: 0,
        name: format!("Synthetic{id}"),
        level: 1,
        job: 0,
        state_json: initial_state.into(),
        favorite_slot: 0,
        other: BTreeMap::new(),
    };
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:payload)",
        params! {
            "id" => owner,
            "ordinal" => id,
            "payload" => serde_json::to_string(&account).unwrap(),
        },
    )
    .unwrap_or_else(|_| panic!("isolated account fixture insert failed"));
    sql.exec_drop(
        "INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:payload)",
        params! {
            "id" => id,
            "owner" => owner,
            "slot" => 0,
            "name" => &row.name,
            "ordinal" => id,
            "payload" => serde_json::to_string(&row).unwrap(),
        },
    )
    .unwrap_or_else(|_| panic!("isolated character fixture insert failed"));
}

#[test]
#[ignore = "requires a new isolated MySQL schema; targeted workflow only"]
fn synthetic_card_independent_role_and_document_stages() {
    let config = IsolatedConfig::from_env();
    let primary = NativeMysqlStore::initialize_empty(config.config()).unwrap();
    let mut seed = config.seed_connection();
    seed_pair(&mut seed, "synthetic-a", 1, r#"{ "synthetic_marker": 1 }"#);
    seed_pair(&mut seed, "synthetic-b", 2, r#"{ "synthetic_marker": 9 }"#);
    drop(seed);
    let secondary = NativeMysqlStore::open(config.config()).unwrap();
    let before = primary.account_snapshot("synthetic-a").unwrap();
    let other_before = secondary.account_snapshot("synthetic-b").unwrap();
    assert_eq!(before.revision, 0);
    assert_eq!(other_before.revision, 0);

    let mail_before = secondary.load_journey_document().unwrap();
    let mail_payload = json!({
        "Mails": [],
        "StoryCardDeliveries": [],
        "NextId": 1,
        "SyntheticMetadata": "first"
    });
    let mail_first = primary
        .save_ordinary3_mail_document(&mail_before, mail_payload.clone())
        .unwrap();
    assert_eq!(mail_first.revision, 1);
    assert_eq!(primary.world_revision().unwrap(), 0);

    let mut next = before.characters[0].clone();
    next.state_json = r#"{ "synthetic_marker": 2 }"#.into();
    assert!(matches!(
        primary.save_native_world_stage(&before, &next, &before.globals, false),
        Err(StoreError::InvalidRecord)
    ));
    let mut invalid_owner = next.clone();
    invalid_owner.account_id = "synthetic-b".into();
    assert!(matches!(
        secondary.save_native_world_stage(&before, &invalid_owner, &before.globals, true),
        Err(StoreError::InvalidRecord)
    ));
    let unchanged = primary.account_snapshot("synthetic-a").unwrap();
    assert_eq!(unchanged.revision, 0);
    assert_eq!(unchanged.characters, before.characters);

    let mut fault_sql = config.seed_connection();
    fault_sql
        .query_drop(
            "ALTER TABLE cn100_world ADD CONSTRAINT synthetic_world_revision_fault CHECK (revision = 0)",
        )
        .unwrap_or_else(|_| panic!("isolated world fault setup failed"));
    assert!(matches!(
        primary.save_native_world_stage(&before, &next, &before.globals, true),
        Err(StoreError::Unavailable)
    ));
    let rolled_back = secondary.account_snapshot("synthetic-a").unwrap();
    assert_eq!(rolled_back.revision, 0);
    assert_eq!(rolled_back.characters, before.characters);
    let surviving_mail = secondary.load_journey_document().unwrap();
    assert_eq!(surviving_mail.revision, 1);
    assert_eq!(surviving_mail.document.as_ref(), Some(&mail_payload));
    fault_sql
        .query_drop("ALTER TABLE cn100_world DROP CHECK synthetic_world_revision_fault")
        .unwrap_or_else(|_| panic!("isolated world fault cleanup failed"));

    let saved = primary
        .save_native_world_stage(&before, &next, &before.globals, true)
        .unwrap();
    assert_eq!(saved.snapshot.revision, 1);
    assert_eq!(saved.character.state_json, next.state_json);
    assert!(saved.packets.is_empty());
    assert!(matches!(
        secondary.save_native_world_stage(&before, &next, &before.globals, true),
        Err(StoreError::RevisionConflict)
    ));
    assert!(matches!(
        secondary.save_ordinary3_mail_document(&mail_before, mail_payload.clone()),
        Err(StoreError::RevisionConflict)
    ));

    let current = secondary.account_snapshot("synthetic-a").unwrap();
    assert_eq!(current.revision, 1);
    assert_eq!(current.characters[0].state_json, next.state_json);
    let no_write = secondary
        .save_native_world_stage(&current, &current.characters[0], &current.globals, false)
        .unwrap();
    assert_eq!(no_write.snapshot.revision, 1);
    let after_rejections = secondary.load_journey_document().unwrap();
    assert_eq!(after_rejections.revision, 1);
    assert_eq!(after_rejections.document.as_ref(), Some(&mail_payload));

    let mut last_payload = mail_payload;
    last_payload["SyntheticMetadata"] = json!("second");
    fault_sql
        .query_drop(
            "ALTER TABLE cn100_documents ADD CONSTRAINT synthetic_document_revision_fault CHECK (revision < 2)",
        )
        .unwrap_or_else(|_| panic!("isolated document fault setup failed"));
    assert!(matches!(
        secondary.save_ordinary3_mail_document(&after_rejections, last_payload.clone()),
        Err(StoreError::Unavailable)
    ));
    let retained = primary.account_snapshot("synthetic-a").unwrap();
    assert_eq!(retained.revision, 1);
    assert_eq!(retained.characters, current.characters);
    let retained_mail = primary.load_journey_document().unwrap();
    assert_eq!(retained_mail.revision, 1);
    assert_eq!(
        retained_mail.document.as_ref(),
        after_rejections.document.as_ref()
    );
    fault_sql
        .query_drop("ALTER TABLE cn100_documents DROP CHECK synthetic_document_revision_fault")
        .unwrap_or_else(|_| panic!("isolated document fault cleanup failed"));
    drop(fault_sql);

    let last_mail = secondary
        .save_ordinary3_mail_document(&after_rejections, last_payload.clone())
        .unwrap();
    assert_eq!(last_mail.revision, 2);

    let reopened = NativeMysqlStore::open(config.config()).unwrap();
    let durable = reopened.account_snapshot("synthetic-a").unwrap();
    let other = reopened.account_snapshot("synthetic-b").unwrap();
    let durable_mail = reopened.load_journey_document().unwrap();
    assert_eq!(durable.revision, 1);
    assert_eq!(durable.globals, before.globals);
    assert_eq!(durable.characters[0].state_json, next.state_json);
    assert_eq!(other.characters, other_before.characters);
    assert_eq!(durable_mail.revision, 2);
    assert_eq!(durable_mail.document.as_ref(), Some(&last_payload));
}
