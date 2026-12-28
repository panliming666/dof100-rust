//! Real isolated-store CAS checks using only a synthetic empty mailbox document.
use dof100_native_host::store::{NativeMysqlConfig, NativeMysqlStore, StoreError};
use serde_json::json;
use std::env;
use std::net::{Ipv4Addr, SocketAddr};

fn isolated_config() -> NativeMysqlConfig {
    let port = env::var("SYNTHETIC_STORE_PORT")
        .expect("isolated store port")
        .parse::<u16>()
        .expect("valid isolated store port");
    let database = env::var("SYNTHETIC_STORE_DATABASE").expect("isolated store database");
    let username = env::var("SYNTHETIC_STORE_USERNAME").expect("isolated store username");
    let password = env::var("SYNTHETIC_STORE_PASSWORD").expect("isolated store password");
    NativeMysqlConfig::local(
        SocketAddr::from((Ipv4Addr::LOCALHOST, port)),
        &database,
        &username,
        password,
    )
    .expect("valid isolated store config")
}

#[test]
#[ignore = "requires a new isolated MySQL schema; targeted workflow only"]
fn synthetic_card_mail_document_storage_boundaries() {
    let primary = NativeMysqlStore::initialize_empty(isolated_config()).unwrap();
    let secondary = NativeMysqlStore::open(isolated_config()).unwrap();
    let initial = primary.load_journey_document().unwrap();
    let previously_empty = secondary.load_journey_document().unwrap();
    assert_eq!(initial.revision, 0);
    assert!(initial.document.is_none());
    assert_eq!(previously_empty.revision, 0);

    let first_payload = json!({
        "Mails": [],
        "StoryCardDeliveries": [],
        "NextId": 1,
        "SyntheticMetadata": {"first": true}
    });
    let first = primary
        .save_ordinary3_mail_document(&initial, first_payload.clone())
        .unwrap();
    assert_eq!(first.revision, 1);
    assert_eq!(first.document.as_ref(), Some(&first_payload));
    assert!(matches!(
        secondary.save_ordinary3_mail_document(&previously_empty, first_payload.clone()),
        Err(StoreError::RevisionConflict)
    ));
    let observed = secondary.load_journey_document().unwrap();
    assert_eq!(observed.revision, 1);
    assert_eq!(observed.document.as_ref(), Some(&first_payload));

    assert!(matches!(
        secondary.save_ordinary3_mail_document(&observed, json!([])),
        Err(StoreError::InvalidRecord)
    ));
    let after_invalid = primary.load_journey_document().unwrap();
    assert_eq!(after_invalid.revision, 1);
    assert_eq!(after_invalid.document.as_ref(), Some(&first_payload));

    let mut second_payload = first_payload.clone();
    second_payload["SyntheticMetadata"]["second"] = json!(true);
    let second = secondary
        .save_ordinary3_mail_document(&observed, second_payload.clone())
        .unwrap();
    assert_eq!(second.revision, 2);
    assert_eq!(second.document.as_ref(), Some(&second_payload));
    assert!(matches!(
        primary.save_ordinary3_mail_document(&first, first_payload),
        Err(StoreError::RevisionConflict)
    ));

    let reopened = NativeMysqlStore::open(isolated_config()).unwrap();
    let persisted = reopened.load_journey_document().unwrap();
    assert_eq!(persisted.revision, 2);
    assert_eq!(persisted.document.as_ref(), Some(&second_payload));
    assert_eq!(reopened.world_revision().unwrap(), 0);
    assert_eq!(reopened.world_globals().unwrap(), json!({}));
}
