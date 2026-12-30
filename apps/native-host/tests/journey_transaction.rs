use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    journey::{
        JourneyContext, JourneyFact, JourneyPublishContext, JourneyView, NativeJourneyCatalog,
        PublishDecision, publish_decision,
    },
    store::{
        AccountRecord, CharacterRecord, JourneyDocument, NativeMysqlConfig, NativeMysqlStore,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};

fn database() -> String {
    let name =
        std::env::var("RUST_JOURNEY_TEST_DATABASE").expect("isolated journey schema in Actions");
    assert!(
        name.strip_prefix("dnf100_journey_rust_")
            .is_some_and(|tail| !tail.is_empty() && tail.bytes().all(|b| b.is_ascii_digit()))
    );
    name
}
fn config() -> NativeMysqlConfig {
    NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database(),
        &std::env::var("RUST_PROTECTION_AUTHORITY_SQL_USER")
            .unwrap_or_else(|_| "cn100_audit".into()),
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
            .user(Some(
                std::env::var("RUST_PROTECTION_AUTHORITY_SQL_USER")
                    .unwrap_or_else(|_| "cn100_audit".into()),
            ))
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
fn image(sql: &mut Conn) -> Image {
    Image{world:sql.query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1").unwrap().unwrap(),accounts:sql.query("SELECT account_id,ordinal_value,snapshot_json FROM cn100_accounts ORDER BY account_id").unwrap(),characters:sql.query("SELECT character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json FROM cn100_characters ORDER BY character_id").unwrap(),documents:sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap()}
}
fn import(
    sql: &mut Conn,
    account: &AccountRecord,
    row: &CharacterRecord,
    globals: &Value,
    revision: i64,
) -> CharacterRecord {
    sql.query_drop("DELETE FROM cn100_documents").unwrap();
    sql.query_drop("DELETE FROM cn100_characters").unwrap();
    sql.query_drop("DELETE FROM cn100_accounts").unwrap();
    let mut foreign_account = account.clone();
    foreign_account.id = "journey_foreign_account".to_owned();
    for (ordinal, account) in [account, &foreign_account].into_iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:record)",params!{"id"=>&account.id,"ordinal"=>ordinal as i32,"record"=>serde_json::to_string(account).unwrap()}).unwrap();
    }
    let mut foreign = row.clone();
    foreign.id = 60001;
    foreign.account_id = foreign_account.id.clone();
    foreign.slot = 0;
    foreign.name = "journey-foreign".to_owned();
    assert_ne!(row.id, foreign.id);
    // The source Guild seed leaves exactly this one owner row. A peer on the
    // same owner would change account progress; only a foreign owner is added.
    for (ordinal, character) in [row, &foreign].into_iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:account,:slot,:name,:ordinal,:record)",params!{"id"=>character.id,"account"=>&character.account_id,"slot"=>character.slot,"name"=>&character.name,"ordinal"=>ordinal as i32,"record"=>serde_json::to_string(character).unwrap()}).unwrap();
    }
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>revision,"globals"=>globals.to_string()},
    )
    .unwrap();
    {
        let (key, payload) = ("journey-unrelated-document", json!({"foreign":[3,2,1]}));
        sql.exec_drop(
            "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,7,:payload)",
            params! {"key"=>key,"payload"=>payload.to_string()},
        )
        .unwrap();
    }
    foreign
}
fn store() -> NativeMysqlStore {
    match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("isolated Journey initialization failed: {error}"),
    }
}
fn shown(value: &Value) -> Option<JourneyView> {
    (!value.is_null()).then(|| serde_json::from_value(value.clone()).unwrap())
}
fn document(sql: &mut Conn, value: &Value, revision: i64) {
    sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES('auction-mailbox',:revision,:payload)",params!{"revision"=>revision,"payload"=>value.to_string()}).unwrap();
}
fn untouched(sql: &mut Conn, enabled: bool) {
    if enabled {
        for (name, table) in [
            ("journey_untouched_world", "cn100_world"),
            ("journey_untouched_role", "cn100_characters"),
            ("journey_untouched_account", "cn100_accounts"),
        ] {
            sql.query_drop(format!("CREATE TRIGGER {name} BEFORE UPDATE ON {table} FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='Journey must not update role or world' ")).unwrap();
        }
    } else {
        for name in [
            "journey_untouched_world",
            "journey_untouched_role",
            "journey_untouched_account",
        ] {
            sql.query_drop(format!("DROP TRIGGER {name}")).unwrap();
        }
    }
}
fn fault(sql: &mut Conn, enabled: bool, sync_only: bool) {
    if enabled {
        let condition = if sync_only {
            " AND JSON_EXTRACT(NEW.payload,'$.Festivals.tcp_account.Journey.DismantledApplied')=14"
        } else {
            ""
        };
        sql.query_drop(format!("CREATE TRIGGER journey_actual_doc_failure BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox'{condition} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual Journey document failure'; END IF; END")).unwrap();
    } else {
        sql.query_drop("DROP TRIGGER journey_actual_doc_failure")
            .unwrap();
    }
}
fn same_authority(before: &Image, after: &Image) {
    assert_eq!(before.world, after.world);
    assert_eq!(before.accounts, after.accounts);
    assert_eq!(before.characters, after.characters);
    let others = |image: &Image| {
        image
            .documents
            .iter()
            .filter(|(key, _, _)| key != "auction-mailbox")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(others(before), others(after));
}
fn context<'a>(case: &'a Value, shown: Option<&'a JourneyView>) -> JourneyContext<'a> {
    JourneyContext {
        owner: case["Owner"].as_str().unwrap(),
        selected: case["Selected"].as_bool().unwrap(),
        current_owner: case["CurrentOwner"].as_bool().unwrap(),
        visible389: case["Visible389"].as_bool().unwrap(),
        entered: case["Entered"].as_bool().unwrap(),
        forest: case["Forest"].as_bool().unwrap(),
        count: case["Count"].as_i64().unwrap() as i32,
        shown,
    }
}
fn source_fact(case: &Value) -> JourneyFact {
    match case["Fact"].as_str().unwrap() {
        "Login" => JourneyFact::Login,
        "Fatigue" => JourneyFact::Fatigue,
        "Pickup" => JourneyFact::Pickup(case["Item"].as_i64().unwrap()),
        _ => panic!("source fact"),
    }
}

#[test]
#[ignore = "actual Journey source facts with document-only CAS, SQL failures and immutable world/roles; GitHub Actions only"]
fn actual_csharp_journey_document_cas_fault_stale_owner_and_no_world_dependency() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let data = &source["Game"]["Journey"];
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 92);
    let catalog = NativeJourneyCatalog::pinned().unwrap();
    let store = store();
    let mut sql = sql();
    let (mut commits, mut noops, mut errors, mut failures) = (0, 0, 0, 0);
    let mut hidden = false;
    let mut stale = false;
    for case in cases {
        let runtime: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let physical: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let physical_after: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        assert_eq!(physical, physical_after);
        let world = &data["Worlds"][case["WorldIndex"].as_u64().unwrap() as usize];
        let globals = &world["Globals"];
        let foreign = import(
            &mut sql,
            &account,
            &physical,
            globals,
            world["Revision"].as_i64().unwrap(),
        );
        let before_doc = &case["BeforeDocument"];
        document(
            &mut sql,
            before_doc,
            case["BeforeDocumentRevision"].as_i64().unwrap(),
        );
        let initial = image(&mut sql);
        untouched(&mut sql, true);
        let expected = store.load_journey_document().unwrap();
        assert_eq!(expected.document.as_ref(), Some(before_doc));
        let old_shown = shown(&case["ShownBefore"]);
        let ctx = context(case, old_shown.as_ref());
        let fact = source_fact(case);
        let begin = case["Now"].as_i64().unwrap();
        let end = case["ClockAfter"].as_i64().unwrap();
        let now = (begin..=end)
            .find(|&now| {
                match catalog.plan_fact(expected.document.as_ref(), &runtime, &ctx, fact, now) {
                    Err(_) => !case["Error"].is_null(),
                    Ok(None) => {
                        case["Error"].is_null() && case["BeforeDocument"] == case["AfterDocument"]
                    }
                    Ok(Some(change)) => {
                        case["Fault"] == true || change.document == case["AfterDocument"]
                    }
                }
            })
            .unwrap();
        let planned = catalog.plan_fact(expected.document.as_ref(), &runtime, &ctx, fact, now);
        let result = if planned.as_ref().is_ok_and(|change| change.is_some())
            && !hidden
            && case["Fault"] != true
        {
            sql.query_drop("RENAME TABLE cn100_world TO journey_hidden_world, cn100_characters TO journey_hidden_characters, cn100_accounts TO journey_hidden_accounts")
                .unwrap();
            let read = store.load_journey_document();
            let result = store.prepare_journey_fact(&expected, &runtime, &ctx, fact, now);
            sql.query_drop("RENAME TABLE journey_hidden_world TO cn100_world, journey_hidden_characters TO cn100_characters, journey_hidden_accounts TO cn100_accounts")
                .unwrap();
            assert_eq!(read.unwrap(), expected);
            hidden = true;
            result
        } else {
            let should_fail = case["Fault"] == true;
            if should_fail {
                fault(&mut sql, true, false);
            }
            if planned.as_ref().is_ok_and(Option::is_none) {
                sql.query_drop("CREATE TRIGGER journey_noop_doc BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='no-op Journey must not update document'").unwrap();
            }
            let result = store.prepare_journey_fact(&expected, &runtime, &ctx, fact, now);
            if planned.as_ref().is_ok_and(Option::is_none) {
                sql.query_drop("DROP TRIGGER journey_noop_doc").unwrap();
            }
            if should_fail {
                fault(&mut sql, false, false);
            }
            result
        };
        match result {
            Err(StoreError::InvalidRecord) if !case["Error"].is_null() => {
                errors += 1;
                assert_eq!(image(&mut sql), initial);
            }
            Err(StoreError::Unavailable) if case["Fault"] == true => {
                failures += 1;
                assert_eq!(image(&mut sql), initial);
                assert_eq!(old_shown, shown(&case["ShownAfter"]));
            }
            Ok(None) => {
                noops += 1;
                assert_eq!(image(&mut sql), initial);
            }
            Ok(Some(prepared)) => {
                commits += 1;
                assert_eq!(
                    prepared.document.document.as_ref(),
                    Some(&case["AfterDocument"])
                );
                assert_eq!(
                    prepared.document.revision,
                    case["AfterDocumentRevision"].as_i64().unwrap()
                );
                assert_eq!(prepared.shown, shown(&case["ShownAfter"]));
                same_authority(&initial, &image(&mut sql));
                if !stale {
                    let committed = image(&mut sql);
                    assert!(matches!(
                        store.prepare_journey_fact(&expected, &runtime, &ctx, fact, now),
                        Err(StoreError::RevisionConflict)
                    ));
                    assert_eq!(image(&mut sql), committed);
                    let fresh = store.load_journey_document().unwrap();
                    let next = store
                        .prepare_journey_fact(&fresh, &runtime, &ctx, fact, now)
                        .unwrap()
                        .unwrap();
                    assert_eq!(next.document.revision, fresh.revision + 1);
                    same_authority(&initial, &image(&mut sql));
                    stale = true;
                }
            }
            other => panic!(
                "unexpected document-only result {} success={} error={:?}",
                case["Name"],
                other.is_ok(),
                other.err()
            ),
        }
        untouched(&mut sql, false);
        assert_eq!(store.characters(&foreign.account_id).unwrap(), [foreign]);
    }
    // The original absent-document version is zero. Inserting it and racing
    // the same zero-version view use INSERT/CAS, not a world transaction.
    let case = &cases[0];
    let physical: CharacterRecord =
        serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
    let world = &data["Worlds"][case["WorldIndex"].as_u64().unwrap() as usize];
    import(
        &mut sql,
        &account,
        &physical,
        &world["Globals"],
        world["Revision"].as_i64().unwrap(),
    );
    let missing = store.load_journey_document().unwrap();
    assert_eq!(
        missing,
        JourneyDocument {
            revision: 0,
            document: None
        }
    );
    let initial = image(&mut sql);
    let ctx = context(case, None);
    let now = case["Now"].as_i64().unwrap();
    untouched(&mut sql, true);
    let first = store
        .prepare_journey_fact(&missing, &physical, &ctx, JourneyFact::Pickup(0), now)
        .unwrap()
        .unwrap();
    assert_eq!(first.document.revision, 1);
    assert_eq!(
        first.document.document.as_ref().unwrap()["Festivals"][&account.id]["Journey"]["Progress"]
            [7],
        1
    );
    let committed = image(&mut sql);
    assert!(matches!(
        store.prepare_journey_fact(&missing, &physical, &ctx, JourneyFact::Pickup(0), now),
        Err(StoreError::RevisionConflict)
    ));
    assert_eq!(image(&mut sql), committed);
    same_authority(&initial, &committed);
    untouched(&mut sql, false);
    assert_eq!((commits, noops, errors, failures), (45, 42, 4, 1));
    assert!(hidden && stale);
    println!(
        "NATIVE_JOURNEY_TRANSACTION_PASS cases=92 commits=45 noops=42 source-load-errors=4 real-doc-failure=1 stale-CAS=blocked explicit-fresh-event=accepted world-role-account-tables-absent=works world-revision=unchanged roles=unchanged other-owner=source foreign-doc=preserved"
    );
}

#[test]
#[ignore = "actual original C71 cache/SQL divergence handed to Journey under the same document CAS; Actions only"]
fn actual_csharp_journey_card_runtime_cache_handoff_revision_only_cas() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["JourneyCardHandoff"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 2);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let store = store();
    let mut sql = sql();
    let catalog = NativeJourneyCatalog::pinned().unwrap();
    let mut confirmations = 0;
    let mut gaps = 0;
    for case in cases {
        let runtime: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let physical: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        assert_eq!(case["PhysicalBeforeRow"], case["PhysicalAfterRow"]);
        assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
        assert_eq!(case["BeforeWorldRevision"], case["AfterWorldRevision"]);
        assert!(case["Frames"].as_array().unwrap().is_empty());
        assert_ne!(
            case["PersistedBefore"], case["CacheBefore"],
            "source C71 actually creates same-revision differing mailbox views"
        );
        assert_eq!(case["PersistedAfter"], case["CacheAfter"]);
        let setup = case["Setup"].as_array().unwrap();
        let kind = case["Kind"].as_str().unwrap();
        if kind == "confirmation-cleanup-runtime-only" {
            assert_eq!(setup.len(), 2);
            assert_eq!(
                setup[1]["BeforeDocumentRevision"],
                setup[1]["AfterDocumentRevision"]
            );
            assert_ne!(setup[1]["CacheBefore"], setup[1]["CacheAfter"]);
            assert_eq!(setup[1]["PersistedBefore"], setup[1]["PersistedAfter"]);
            assert_eq!(
                case["PersistedBefore"]["StoryCardDeliveries"]
                    .as_array()
                    .unwrap()
                    .len(),
                case["CacheBefore"]["StoryCardDeliveries"]
                    .as_array()
                    .unwrap()
                    .len()
                    + 1
            );
            confirmations += 1;
        } else {
            assert_eq!(kind, "document-failure-keeps-NextId-gap");
            assert_eq!(setup.len(), 1);
            assert_eq!(
                setup[0]["BeforeDocumentRevision"],
                setup[0]["AfterDocumentRevision"]
            );
            assert!(
                case["CacheBefore"]["NextId"].as_u64().unwrap()
                    > case["PersistedBefore"]["NextId"].as_u64().unwrap()
            );
            gaps += 1;
        }
        let foreign = import(
            &mut sql,
            &account,
            &physical,
            &case["BeforeWorld"],
            case["BeforeWorldRevision"].as_i64().unwrap(),
        );
        let revision = case["BeforeDocumentRevision"].as_i64().unwrap();
        document(&mut sql, &case["PersistedBefore"], revision);
        let initial = image(&mut sql);
        untouched(&mut sql, true);
        let persisted = store.load_journey_document().unwrap();
        assert_eq!(persisted.document.as_ref(), Some(&case["PersistedBefore"]));
        assert_eq!(persisted.revision, revision);
        // This is the same version acquired by the original cache. Deliberate
        // payload mismatch is valid; only the document revision is a CAS key.
        let cached = JourneyDocument {
            revision,
            document: Some(case["CacheBefore"].clone()),
        };
        assert_ne!(cached, persisted);
        let previous = shown(&case["ShownBefore"]);
        let ctx = context(case, previous.as_ref());
        let start = case["Now"].as_i64().unwrap();
        let end = case["ClockAfter"].as_i64().unwrap();
        assert!((start..=start + 60).contains(&end));
        let now = (start..=end)
            .find(|&now| {
                catalog
                    .plan_fact(
                        cached.document.as_ref(),
                        &runtime,
                        &ctx,
                        JourneyFact::Fatigue,
                        now,
                    )
                    .unwrap()
                    .is_some_and(|change| change.document == case["PersistedAfter"])
            })
            .unwrap();
        let wrong = catalog
            .plan_fact(
                persisted.document.as_ref(),
                &runtime,
                &ctx,
                JourneyFact::Fatigue,
                now,
            )
            .unwrap()
            .unwrap();
        assert_ne!(
            wrong.document, case["PersistedAfter"],
            "reloading SQL loses original C71 runtime marker cleanup/NextId gap"
        );
        let result = store
            .prepare_journey_fact(&cached, &runtime, &ctx, JourneyFact::Fatigue, now)
            .unwrap()
            .unwrap();
        assert_eq!(
            result.document.revision,
            case["AfterDocumentRevision"].as_i64().unwrap()
        );
        assert_eq!(result.document.revision, revision + 1);
        assert_eq!(
            result.document.document.as_ref(),
            Some(&case["PersistedAfter"])
        );
        assert_eq!(result.shown, shown(&case["ShownAfter"]));
        let saved = store.load_journey_document().unwrap();
        assert_eq!(saved, result.document);
        let committed = image(&mut sql);
        same_authority(&initial, &committed);
        assert!(
            matches!(
                store.prepare_journey_fact(&cached, &runtime, &ctx, JourneyFact::Fatigue, now),
                Err(StoreError::RevisionConflict)
            ),
            "source stale cache revision remains rejected after handoff"
        );
        assert_eq!(image(&mut sql), committed);
        untouched(&mut sql, false);
        assert_eq!(store.characters(&foreign.account_id).unwrap(), [foreign]);
    }
    assert_eq!((confirmations, gaps), (1, 1));
    println!(
        "NATIVE_JOURNEY_CARD_HANDOFF_TRANSACTION_PASS cases=2 source-C71-confirm-cache-cleanup={confirmations} failed-doc-NextId-gap={gaps} revision-only-CAS=true stale=blocked world-roles-accounts=unchanged"
    );
}

fn packets(actual: &[EntryPacket], expected: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for (actual, source) in actual.iter().zip(expected) {
        let bytes = STANDARD.decode(source.as_str().unwrap()).unwrap();
        let seq = u16::from_le_bytes(bytes[11..13].try_into().unwrap());
        let native = encode_native_server_packet(
            MessageKey {
                class: actual.class,
                opcode: actual.opcode,
            },
            seq,
            &actual.body,
            actual.compressed,
        )
        .unwrap();
        assert_eq!(native, bytes, "every native Journey UI byte");
    }
}

#[test]
#[ignore = "actual Journey publisher source with independent login/sync document SQL boundaries; GitHub Actions only"]
fn actual_csharp_journey_projection_sql_login_then_sync_failure_and_retry() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    assert_eq!(account.id, "tcp_account");
    let cases = source["Game"]["JourneyProjection"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 70);
    let catalog = NativeJourneyCatalog::pinned().unwrap();
    let store = store();
    let mut sql = sql();
    let (mut writes, mut windows, mut failed, mut two_writes, mut first_preserved) =
        (0, 0, 0, 0, 0);
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let physical: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let final_physical: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        assert_eq!(physical, final_physical);
        let world = &case["BeforeWorld"];
        let foreign = import(
            &mut sql,
            &account,
            &physical,
            &world["Globals"],
            world["Revision"].as_i64().unwrap(),
        );
        document(
            &mut sql,
            &case["BeforeDocument"],
            case["BeforeDocumentRevision"].as_i64().unwrap(),
        );
        let initial = image(&mut sql);
        untouched(&mut sql, true);
        let mut expected = store.load_journey_document().unwrap();
        let old_view = shown(&case["ShownBefore"]);
        let ctx = JourneyPublishContext {
            phase: case["Phase"].as_str().unwrap(),
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            visible312_389: case["Visible312389"].as_bool().unwrap(),
            shown: old_view.as_ref(),
            schedule: case["Schedule"].as_i64().unwrap(),
            dismantled: case["Dismantled"].as_i64().unwrap(),
            rollover: case["Rollover"].as_bool().unwrap(),
        };
        let now = case["Now"].as_i64().unwrap();
        let is_fault = case["Fault"].as_bool().unwrap();
        if is_fault {
            fault(&mut sql, true, case["FaultOnlySync"].as_bool().unwrap());
        }
        let mut commits = 0;
        let (actual_view, actual_packets) = match publish_decision(Some(&row), &ctx, now).unwrap() {
            PublishDecision::Clear => (None, Vec::new()),
            PublishDecision::Unchanged => (old_view.clone(), Vec::new()),
            PublishDecision::Refresh { login } => {
                if login {
                    let login_ctx = JourneyContext {
                        owner: &row.account_id,
                        selected: true,
                        current_owner: ctx.current_owner,
                        visible389: ctx.visible312_389,
                        entered: false,
                        forest: false,
                        count: 1,
                        shown: old_view.as_ref(),
                    };
                    if let Some(prepared) = store
                        .prepare_journey_fact(&expected, &row, &login_ctx, JourneyFact::Login, now)
                        .unwrap()
                    {
                        expected = prepared.document;
                        commits += 1;
                    }
                }
                let projection = catalog
                    .projection(
                        expected.document.as_ref(),
                        &row,
                        now,
                        ctx.schedule,
                        ctx.dismantled,
                    )
                    .unwrap();
                let noop = projection.change.is_none();
                if noop {
                    sql.query_drop("CREATE TRIGGER journey_noop_projection BEFORE UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='read-only publisher must not update document'").unwrap();
                }
                let result = store.commit_journey_projection(&expected, projection);
                if noop {
                    sql.query_drop("DROP TRIGGER journey_noop_projection")
                        .unwrap();
                }
                match result {
                    Ok(prepared) => {
                        commits += i64::from(prepared.wrote);
                        expected = prepared.document;
                        (prepared.shown, prepared.packets)
                    }
                    Err(StoreError::Unavailable) if is_fault => {
                        failed += 1;
                        (None, Vec::new())
                    }
                    other => panic!(
                        "publisher SQL result {} success={} error={:?}",
                        case["Name"],
                        other.is_ok(),
                        other.err()
                    ),
                }
            }
        };
        if is_fault {
            fault(&mut sql, false, false);
        }
        packets(&actual_packets, &case["Frames"]);
        assert_eq!(actual_view, shown(&case["ShownAfter"]));
        assert_eq!(expected.document.as_ref(), Some(&case["AfterDocument"]));
        assert_eq!(
            expected.revision,
            case["AfterDocumentRevision"].as_i64().unwrap()
        );
        assert_eq!(
            expected.revision,
            case["BeforeDocumentRevision"].as_i64().unwrap() + commits
        );
        same_authority(&initial, &image(&mut sql));
        assert_eq!(store.load_journey_document().unwrap(), expected);
        untouched(&mut sql, false);
        assert_eq!(store.characters(&foreign.account_id).unwrap(), [foreign]);
        writes += commits;
        if !actual_packets.is_empty() {
            windows += 1;
        }
        if case["Variant"] == 31 && case["Command"] == 0 {
            assert_eq!(commits, 2);
            two_writes += 1;
        }
        if case["Variant"] == 32 && case["Command"] == 0 {
            assert_eq!(commits, 1);
            assert!(actual_view.is_none() && actual_packets.is_empty());
            assert_eq!(
                expected.document.as_ref().unwrap()["Festivals"][&account.id]["Journey"]["DismantledApplied"],
                9
            );
            first_preserved += 1;
        }
    }
    assert_eq!((writes, failed, two_writes, first_preserved), (8, 2, 1, 1));
    assert!(windows > 20);
    println!(
        "NATIVE_JOURNEY_PROJECTION_TRANSACTION_PASS cases=70 document-writes=8 windows={windows} real-sync-failures=2 login-then-sync=two-writes first-success-survives-second-failure=1 source-retry=exact original1292-1785=all-bytes world-role-account=unchanged"
    );
}
