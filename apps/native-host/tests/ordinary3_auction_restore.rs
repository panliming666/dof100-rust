use dof100_native_host::{
    ordinary3_session::initialize_shared_auction_cache,
    store::{
        AccountRecord, CharacterRecord, JourneyDocument, NativeMysqlConfig, NativeMysqlStore,
        StoreError,
    },
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};

fn database() -> String {
    let name = std::env::var("RUST_ORDINARY_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_ordinary_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    name
}
fn config() -> NativeMysqlConfig {
    NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database(),
        "cn100_audit",
        std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap(),
    )
    .unwrap()
}
fn sql() -> Conn {
    Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database()))
            .user(Some("cn100_audit"))
            .pass(Some(std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap())),
    )
    .unwrap()
}
#[derive(Debug, PartialEq)]
struct Image {
    world: (i64, String),
    accounts: Vec<(String, i32, String)>,
    characters: Vec<(u16, String, u16, String, i32, String)>,
    documents: Vec<(String, i64, String)>,
}
fn image(db: &mut Conn) -> Image {
    Image{world:db.query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1").unwrap().unwrap(),accounts:db.query("SELECT account_id,ordinal_value,snapshot_json FROM cn100_accounts ORDER BY account_id").unwrap(),characters:db.query("SELECT character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json FROM cn100_characters ORDER BY character_id").unwrap(),documents:db.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap()}
}
fn writers(db: &mut Conn, enabled: bool) {
    for (name, table) in [
        ("ordinary_restore_world", "cn100_world"),
        ("ordinary_restore_character", "cn100_characters"),
        ("ordinary_restore_account", "cn100_accounts"),
        ("ordinary_restore_document", "cn100_documents"),
    ] {
        db.query_drop(if enabled {format!("CREATE TRIGGER {name} BEFORE UPDATE ON {table} FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='auction restore is read only'")}else{format!("DROP TRIGGER IF EXISTS {name}")}).unwrap();
    }
}

#[test]
#[ignore = "actual original EnsureAuctionState restores durable JourneyKills only in shared runtime cache; Actions only"]
fn actual_csharp_ordinary_shared_auction_restores_journey_sidecars_without_sql_write() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["JourneyRestore"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 26);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let store = match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("isolated ordinary restore schema: {error}"),
    };
    let mut db = sql();
    let mut restored = 0;
    let mut preserved = 0;
    let mut foreign = 0;
    for case in cases {
        writers(&mut db, false);
        for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
            db.query_drop(format!("DELETE FROM {table}")).unwrap();
        }
        let row: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        assert_eq!(case["PhysicalBeforeRow"], case["PhysicalAfterRow"]);
        assert_eq!(case["WorldBefore"], case["WorldAfter"]);
        assert_eq!(case["PersistedBefore"], case["PersistedAfter"]);
        assert_eq!(case["CacheAfter"], case["RepeatedCache"]);
        db.exec_drop(
            "INSERT INTO cn100_accounts VALUES(:id,0,:record)",
            params! {"id"=>&account.id,"record"=>serde_json::to_string(&account).unwrap()},
        )
        .unwrap();
        db.exec_drop("INSERT INTO cn100_characters VALUES(:id,:owner,:slot,:name,0,:record)",params!{"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"record"=>serde_json::to_string(&row).unwrap()}).unwrap();
        db.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>case["WorldBefore"]["Revision"].as_i64().unwrap(),"globals"=>case["WorldBefore"]["Globals"].to_string()}).unwrap();
        db.exec_drop("INSERT INTO cn100_documents VALUES('auction-mailbox',:revision,:payload)",params!{"revision"=>case["PersistedBefore"]["Revision"].as_i64().unwrap(),"payload"=>case["PersistedBefore"]["Value"].to_string()}).unwrap();
        db.query_drop("INSERT INTO cn100_documents VALUES('ordinary-restore-foreign',7,'{\"untouched\":true}')").unwrap();
        let mut snapshot = store.account_snapshot(&account.id).unwrap();
        let before = image(&mut db);
        writers(&mut db, true);
        let mut cache = None;
        initialize_shared_auction_cache(&store, &snapshot, &mut cache).unwrap();
        let expected = JourneyDocument {
            revision: case["PersistedBefore"]["Revision"].as_i64().unwrap(),
            document: Some(case["CacheAfter"].clone()),
        };
        assert_eq!(
            cache.as_ref(),
            Some(&expected),
            "actual source load restore {}",
            case["Name"]
        );
        assert_eq!(
            image(&mut db),
            before,
            "loading never saves sidecar merge or increments any revision"
        );
        if case["CacheAfter"] != case["PersistedBefore"]["Value"] {
            restored += 1;
        } else {
            preserved += 1;
        }
        if case["Variant"] == 16 {
            assert_eq!(
                case["CacheAfter"]["Festivals"]["restore_foreign_owner"]["Journey"]["Version"],
                13
            );
            assert_eq!(
                case["CacheAfter"]["Festivals"][&account.id]["Journey"]["Version"],
                10
            );
            foreign += 1;
        }
        // Once loaded, Source returns the same cache before consulting SQL or
        // later sidecar changes. Do not replay/overwrite C71 cache divergence.
        snapshot.globals["JourneyKills"] = json!({(account.id.clone()):{"Day":700000,"Week":99999,"FromVersion":10,"Version":99,"Today":91,"Total":189}});
        db.query_drop("RENAME TABLE cn100_documents TO ordinary_restore_hidden_documents")
            .unwrap();
        let repeated = initialize_shared_auction_cache(&store, &snapshot, &mut cache);
        db.query_drop("RENAME TABLE ordinary_restore_hidden_documents TO cn100_documents")
            .unwrap();
        repeated.unwrap();
        assert_eq!(cache, Some(expected));
        assert_eq!(image(&mut db), before);
        writers(&mut db, false);
    }
    assert_eq!((restored, preserved, foreign), (6, 20, 1));
    println!(
        "NATIVE_ORDINARY3_AUCTION_RESTORE_TRANSACTION_PASS cases=26 restored={restored} source-skipped={preserved} foreign-owner={foreign} repeated-cache-no-document-table=true all-SQL-authority=unchanged"
    );
}
