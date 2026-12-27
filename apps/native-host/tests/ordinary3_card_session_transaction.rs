use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    adventure_session::AdventureSession,
    ordinary3_card_session::{
        CardClock, CardCommandAction, CardCommandContext, CardPublication, CardStage,
        execute_observed,
    },
    ordinary3_combat::{DrawKind, LootRandom},
    ordinary3_session::OrdinarySessionState,
    store::{
        AccountRecord, CharacterRecord, JourneyDocument, NativeMysqlConfig, NativeMysqlStore,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::cell::Cell;
#[path = "support/native_world.rs"]
mod native_world;
fn database() -> String {
    let name = std::env::var("RUST_CARD_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_card_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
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
fn store() -> NativeMysqlStore {
    match NativeMysqlStore::initialize_empty(config()) {
        Ok(s) => s,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(e) => panic!("card fixture schema {e:?}"),
    }
}
fn source() -> Value {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}
fn clear_faults(sql: &mut Conn) {
    for name in [
        "card_world_fault",
        "card_doc_fault",
        "card_confirm_fault",
        "card_row_fault",
    ] {
        sql.query_drop(format!("DROP TRIGGER IF EXISTS {name}"))
            .unwrap();
    }
}
fn read_row(sql: &mut Conn, id: u16) -> CharacterRecord {
    let raw: String = sql
        .exec_first(
            "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id",
            params! {"id"=>id},
        )
        .unwrap()
        .unwrap();
    serde_json::from_str(&raw).unwrap()
}
fn document(sql: &mut Conn) -> JourneyDocument {
    let row: Option<(i64, String)> = sql
        .query_first(
            "SELECT revision,payload FROM cn100_documents WHERE document_key='auction-mailbox'",
        )
        .unwrap();
    match row {
        None => JourneyDocument {
            revision: 0,
            document: None,
        },
        Some((revision, raw)) => JourneyDocument {
            revision,
            document: Some(serde_json::from_str(&raw).unwrap()),
        },
    }
}
fn same_row(actual: &CharacterRecord, expected: &Value) {
    let expected: CharacterRecord = serde_json::from_value(expected.clone()).unwrap();
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    let mut metadata = expected;
    metadata.state_json = actual.state_json.clone();
    assert_eq!(*actual, metadata);
}
fn seed(sql: &mut Conn, account: &AccountRecord, case: &Value) {
    clear_faults(sql);
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let physical: CharacterRecord =
        serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
    let mut foreign_account = account.clone();
    foreign_account.id = "card_foreign_owner".to_owned();
    for (ordinal, owner) in [account, &foreign_account].into_iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>&owner.id,"ordinal"=>ordinal as i32,"row"=>serde_json::to_string(owner).unwrap()}).unwrap();
    }
    let mut foreign = physical.clone();
    foreign.id = 60001;
    foreign.account_id = foreign_account.id;
    foreign.name = "card-foreign".to_owned();
    foreign.slot = 0;
    let mut roster: Vec<CharacterRecord> = case["SourceOwnerRoster"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|r| serde_json::from_value(r.clone()).unwrap())
                .collect()
        })
        .unwrap_or_else(|| vec![physical.clone()]);
    assert!(
        roster
            .iter()
            .any(|r| r.id == physical.id && r.state_json == physical.state_json)
    );
    roster.push(foreign);
    for (ordinal, row) in roster.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal as i32,"row"=>serde_json::to_string(row).unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:world WHERE singleton=1",params!{"revision"=>case["BeforeRevision"].as_i64().unwrap(),"world"=>case["BeforeWorld"].to_string()}).unwrap();
    let revision = case["BeforeDocumentRevision"].as_i64().unwrap();
    if revision != 0 {
        sql.exec_drop(
            "INSERT INTO cn100_documents VALUES('auction-mailbox',:revision,:payload)",
            params! {"revision"=>revision,"payload"=>case["MailboxBefore"].to_string()},
        )
        .unwrap();
    }
    sql.query_drop("INSERT INTO cn100_documents VALUES('card-unrelated',7,'{\"foreign\":true}')")
        .unwrap();
}
fn state(store: &NativeMysqlStore, account: &AccountRecord, case: &Value) -> OrdinarySessionState {
    let snapshot = store.account_snapshot(&account.id).unwrap();
    let mut character: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
    if case["SourceSelectedRawMatchesCurrent"] == true {
        let source_current: CharacterRecord =
            serde_json::from_value(case["CurrentBeforeRow"].clone()).unwrap();
        assert_eq!(source_current.state_json, character.state_json);
        let physical = snapshot
            .characters
            .iter()
            .find(|r| r.id == character.id)
            .unwrap();
        let native_current =
            dof100_native_host::selection_switch::source_selected_runtime(&snapshot, physical)
                .unwrap();
        assert_eq!(
            native_current.state().unwrap(),
            source_current.state().unwrap()
        );
        // Adapt only a Source-proven fresh reference to the native serializer.
        // A Source-stale reference keeps its exact original bytes below.
        character.state_json = native_current.state_json;
    }
    let adventure =
        AdventureSession::from_snapshot(&snapshot, character.id, case["Now"].as_i64().unwrap())
            .unwrap();
    OrdinarySessionState {
        snapshot,
        character,
        runtime: serde_json::from_value(case["BeforeRuntime"].clone()).unwrap(),
        adventure,
        auction: (!case["CacheBefore"].is_null()).then(|| JourneyDocument {
            revision: case["BeforeDocumentRevision"].as_i64().unwrap(),
            document: Some(case["CacheBefore"].clone()),
        }),
        journey_shown: None,
    }
}
fn clock(case: &Value) -> CardClock {
    let mut ticks = case["NowTicks"].as_i64().unwrap();
    if case["CardsAfter"]["AutoCardDueTicks"] != case["CardsBefore"]["AutoCardDueTicks"]
        && case["CardsAfter"]["AutoCardDueTicks"].as_i64().unwrap() != 0
    {
        ticks = case["CardsAfter"]["AutoCardDueTicks"].as_i64().unwrap() - 50_000_000;
        assert!(
            (case["NowTicks"].as_i64().unwrap()..=case["ClockAfterTicks"].as_i64().unwrap())
                .contains(&ticks)
        );
    }
    let mut now = case["Now"].as_i64().unwrap();
    if let Some(mails) = case["CacheAfter"]["Mails"].as_array() {
        let previous = case["CacheBefore"]["Mails"].as_array();
        if let Some(mail) = mails
            .iter()
            .find(|m| previous.is_none_or(|old| !old.iter().any(|p| p["Id"] == m["Id"])))
        {
            now = mail["CreatedAt"].as_i64().unwrap();
            assert!(
                (case["Now"].as_i64().unwrap()..=case["ClockAfter"].as_i64().unwrap())
                    .contains(&now)
            );
        }
    }
    CardClock {
        unix_seconds: now,
        ticks,
    }
}
fn new_mail_times(case: &Value) -> Vec<i64> {
    let previous = case["CacheBefore"]["Mails"].as_array();
    let times = case["CacheAfter"]["Mails"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|mail| previous.is_none_or(|old| !old.iter().any(|p| p["Id"] == mail["Id"])))
        .map(|mail| {
            let created = mail["CreatedAt"].as_i64().unwrap();
            assert!(
                (case["Now"].as_i64().unwrap()..=case["ClockAfter"].as_i64().unwrap())
                    .contains(&created)
            );
            let expiry_sample = mail["ExpiresAt"].as_i64().unwrap() - 30 * 86400;
            assert!(
                (case["Now"].as_i64().unwrap()..=case["ClockAfter"].as_i64().unwrap())
                    .contains(&expiry_sample)
            );
            assert!(expiry_sample >= created);
            created
        })
        .collect::<Vec<_>>();
    assert!(times.windows(2).all(|pair| pair[0] <= pair[1]));
    times
}
struct NoDraw;
impl LootRandom for NoDraw {
    fn draw(&mut self, _: DrawKind, _: i64, _: i64) -> Result<i64, StoreError> {
        panic!("manual source C71 needs no new random draw")
    }
}
fn packets(actual: &[EntryPacket], expected: &Value) {
    let frames = expected.as_array().unwrap();
    assert_eq!(actual.len(), frames.len());
    for (packet, frame) in actual.iter().zip(frames) {
        let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
        let encoded = encode_native_server_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            u16::from_le_bytes(frame[11..13].try_into().unwrap()),
            &packet.body,
            packet.compressed,
        )
        .unwrap();
        assert_eq!(encoded, frame, "every complete original card frame");
    }
}
fn trigger(sql: &mut Conn, variant: i64, name: &str, id: u16, mail_limit: usize) {
    if name != "first" {
        return;
    }
    match variant{
    18|19=>sql.query_drop("CREATE TRIGGER card_world_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='card world boundary proof'").unwrap(),
    20=>sql.query_drop("CREATE TRIGGER card_doc_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='card document boundary proof'; END IF; END").unwrap(),
    21|34=>sql.query_drop(format!("CREATE TRIGGER card_confirm_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND JSON_CONTAINS_PATH(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'one','$.pending_story_card_mail')=0 AND JSON_CONTAINS_PATH(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'one','$.dungeon_reward_receipts')=1 THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='card confirm boundary proof'; END IF; END")).unwrap(),
    33=>sql.query_drop(format!("CREATE TRIGGER card_doc_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' AND JSON_LENGTH(JSON_EXTRACT(NEW.payload,'$.Mails'))>{mail_limit} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='second card document boundary proof'; END IF; END")).unwrap(),_=>{}
}
}
#[test]
#[ignore = "real MySQL independent C71 asset/reserve/document/confirm Source stages; GitHub Actions only"]
fn actual_csharp_ordinary_three_card_service_independent_sql_stages() {
    let source = source();
    let families = source["Game"]["OrdinaryThreeCardClaim"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(families.len(), 32);
    let service_cases = source["Game"]["OrdinaryThreeCardClaim"]["ServiceCases"]
        .as_array()
        .unwrap();
    assert_eq!(service_cases.len(), 7);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let store = store();
    let mut sql = sql();
    let (
        mut count,
        mut doc_fail,
        mut confirm_fail,
        mut asset_fail,
        mut cache_split,
        mut input_split,
        mut second_mail_failure,
        mut shared_projection,
        mut raw_conflicts,
    ) = (0, 0, 0, 0, 0, 0, 0, 0, 0);
    for family in families.iter().chain(service_cases) {
        for case in family["Commands"].as_array().unwrap() {
            seed(&mut sql, &account, case);
            let initial = state(&store, &account, case);
            let raw_witness = (36..=38).contains(&family["Variant"].as_i64().unwrap());
            if raw_witness {
                assert_eq!(case["SourceSelectedRawMatchesCurrent"], false);
                assert!(
                    !dof100_native_host::ordinary3_card_session::selected_matches_current(
                        &initial.snapshot,
                        &initial.character
                    )
                    .unwrap()
                );
            }
            let foreign = read_row(&mut sql, 60001);
            let id = initial.character.id;
            trigger(
                &mut sql,
                family["Variant"].as_i64().unwrap(),
                case["Name"].as_str().unwrap(),
                id,
                case["CacheBefore"]["Mails"].as_array().map_or(0, Vec::len) + 1,
            );
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let ctx = CardCommandContext {
                action: if case["Kind"] == "Deliver" {
                    CardCommandAction::ResumeMail
                } else {
                    CardCommandAction::Claim
                },
                body: &body,
                current_owner: case["CurrentOwner"].as_bool().unwrap(),
            };
            let at = clock(case);
            let mail_times = new_mail_times(case);
            let mail_index = Cell::new(0);
            let mut published = Vec::<CardPublication>::new();
            let result = execute_observed(
                &store,
                initial,
                &ctx,
                &mut NoDraw,
                || CardClock {
                    unix_seconds: mail_times
                        .get(mail_index.get())
                        .copied()
                        .unwrap_or(at.unix_seconds),
                    ..at
                },
                |event| {
                    // Each real source mail samples its own creation time.
                    // Advance only after the independent document stage, so
                    // a second mail may cross a second without rewriting it.
                    if event.stage == CardStage::MailDocument
                        && mail_index.get() + 1 < mail_times.len()
                    {
                        mail_index.set(mail_index.get() + 1);
                    }
                    published.push(event);
                    Ok(())
                },
            );
            clear_faults(&mut sql);
            assert!(
                !result.close_transport && result.failure.is_none(),
                "source caught card saves {}/{} {:?}",
                family["Name"],
                case["Name"],
                result.failure
            );
            same_row(&result.state.character, &case["SelectedAfter"]);
            same_row(&read_row(&mut sql, id), &case["PhysicalAfterRow"]);
            if raw_witness {
                let selected: CharacterRecord =
                    serde_json::from_value(case["Row"].clone()).unwrap();
                let physical: CharacterRecord =
                    serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
                assert_eq!(result.state.character.state_json, selected.state_json);
                assert_eq!(read_row(&mut sql, id).state_json, physical.state_json);
                assert_eq!(
                    result.state.snapshot.revision,
                    case["BeforeRevision"].as_i64().unwrap()
                );
                if family["Variant"] == 38 {
                    assert_eq!(
                        physical.state_json, selected.state_json,
                        "old physical equality must not authorize current projected CAS"
                    );
                } else {
                    assert_eq!(physical.state().unwrap(), selected.state().unwrap());
                    assert_ne!(physical.state_json, selected.state_json);
                }
                raw_conflicts += 1;
            }
            if family["Variant"] == 35 {
                shared_projection += 1;
                assert!(
                    result.state.character.state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|r| r[0] == 363 && r[1] == 3033 && r[2] == 23),
                    "source Selected retains the shared-material view"
                );
                assert!(
                    !read_row(&mut sql, id).state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|r| r[0] == 363),
                    "physical SQL never stores transient shared-material rows"
                );
            }
            assert_eq!(
                native_world::normalized(result.state.snapshot.globals.clone()),
                native_world::normalized(case["AfterWorld"].clone())
            );
            assert_eq!(
                result.state.snapshot.revision,
                case["AfterRevision"].as_i64().unwrap(),
                "actual source world save count {}/{}",
                family["Name"],
                case["Name"]
            );
            let saved = store.account_snapshot(&account.id).unwrap();
            assert_eq!(saved.revision, result.state.snapshot.revision);
            assert_eq!(saved.globals, result.state.snapshot.globals);
            let expected_runtime: dof100_native_host::room_loading::RoomRuntime =
                serde_json::from_value(case["AfterRuntime"].clone()).unwrap();
            assert_eq!(result.state.runtime, expected_runtime);
            let actual_doc = document(&mut sql);
            assert_eq!(
                actual_doc.revision,
                case["AfterDocumentRevision"].as_i64().unwrap()
            );
            assert_eq!(
                actual_doc.document.clone().unwrap_or(Value::Null),
                case["MailboxAfter"]
            );
            let cached = result
                .state
                .auction
                .as_ref()
                .and_then(|a| a.document.as_ref())
                .cloned()
                .unwrap_or(Value::Null);
            assert_eq!(cached, case["CacheAfter"]);
            if let Some(cache) = result.state.auction.as_ref() {
                assert_eq!(cache.revision, actual_doc.revision);
                if cache.document != actual_doc.document {
                    cache_split += 1;
                }
            }
            let all = published
                .iter()
                .flat_map(|p| p.packets.iter())
                .map(|packet| EntryPacket {
                    class: packet.class,
                    opcode: packet.opcode,
                    body: packet.body.clone(),
                    compressed: packet.compressed,
                })
                .collect::<Vec<_>>();
            if case["CacheBefore"] != case["MailboxBefore"] {
                input_split += 1;
            }
            if family["Variant"] == 33 && case["Name"] == "first" {
                second_mail_failure += 1;
                assert_eq!(
                    case["AfterDocumentRevision"].as_i64().unwrap()
                        - case["BeforeDocumentRevision"].as_i64().unwrap(),
                    1,
                    "first mail remains committed after the second mail's failure"
                );
                assert_eq!(
                    result.state.character.state().unwrap()["pending_story_card_mail"]
                        .as_object()
                        .unwrap()
                        .len(),
                    1,
                    "only the committed first key was confirmed"
                );
                assert!(
                    cached["NextId"].as_u64().unwrap()
                        > actual_doc.document.as_ref().unwrap()["NextId"]
                            .as_u64()
                            .unwrap(),
                    "failed second append leaves an unsaved cache gap"
                );
            }
            packets(&all, &case["Frames"]);
            for event in &published {
                if event.stage == CardStage::CorePacket
                    && event.packets[0].class == 1
                    && event.packets[0].opcode == 71
                    && event.packets[0].body.first() == Some(&1)
                {
                    let after = published
                        .iter()
                        .find(|p| p.stage == CardStage::OwnersPublished)
                        .unwrap();
                    assert_eq!(after.state.runtime.cards, result.state.runtime.cards);
                }
            }
            assert_eq!(read_row(&mut sql, 60001), foreign);
            let unrelated:Option<(i64,String)>=sql.query_first("SELECT revision,payload FROM cn100_documents WHERE document_key='card-unrelated'").unwrap();
            assert_eq!(unrelated, Some((7, "{\"foreign\":true}".to_owned())));
            if result
                .caught
                .iter()
                .any(|f| f.stage == CardStage::MailDocument)
            {
                doc_fail += 1;
                if family["Variant"] == 20 {
                    assert_eq!(case["MailboxBefore"], case["MailboxAfter"]);
                }
            }
            if result
                .caught
                .iter()
                .any(|f| f.stage == CardStage::MailConfirm)
            {
                confirm_fail += 1;
                assert!(
                    result
                        .state
                        .character
                        .state()
                        .unwrap()
                        .get("pending_story_card_mail")
                        .is_some()
                );
            }
            if result
                .caught
                .iter()
                .any(|f| matches!(f.stage, CardStage::AssetSave | CardStage::ReserveSave))
            {
                asset_fail += 1;
            }
            count += 1;
        }
    }
    assert_eq!((count, doc_fail, confirm_fail, asset_fail), (125, 2, 2, 10));
    assert!(cache_split > 4);
    assert!(input_split > 0);
    assert_eq!(second_mail_failure, 1);
    assert_eq!(shared_projection, 3);
    assert_eq!(raw_conflicts, 9);
    publication_failures(&store, &mut sql, &account, &source);
    println!(
        "RUST_ORDINARY3_CARD_SERVICE_SQL_SOURCE_PASS commands=125 independent-assets-doc-confirm=true actual-source-revisions=true cache-same-revision-split={cache_split} split-inputs={input_split} second-mail-partial=1 shared-material-view=3 raw-cas-witnesses=9 publisher-faults=4 choice-ack-failure=1"
    );
}

struct ChosenFree {
    card: i32,
    calls: usize,
}
fn flow_fixture(case: &Value) -> Value {
    let input = &case["Before"];
    let after = &case["After"];
    json!({"PhysicalBeforeRow":input["PhysicalRow"],"Row":input["Row"],"BeforeWorld":input["World"],"BeforeRuntime":input["Runtime"],"CacheBefore":input["Cache"],"MailboxBefore":input["Mailbox"],"BeforeRevision":input["Revision"],"BeforeDocumentRevision":input["DocumentRevision"],"Now":case["Now"],"ClockAfter":case["ClockAfter"],"NowTicks":case["NowTicks"],"ClockAfterTicks":case["ClockAfterTicks"],"CardsBefore":input["Cards"],"CardsAfter":after["Cards"],"CacheAfter":after["Cache"]})
}
#[test]
#[ignore = "actual C72 automatic and exit-free independent SQL boundaries; GitHub Actions only"]
fn actual_csharp_ordinary_three_card_service_choice_timeout_exit_sql() {
    let source = source();
    let cases = source["Game"]["OrdinaryThreeCardFlow"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 24);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let store = store();
    let mut sql = sql();
    let mut exits = 0;
    for case in cases {
        let fixture = flow_fixture(case);
        seed(&mut sql, &account, &fixture);
        let initial = state(&store, &account, &fixture);
        let id = initial.character.id;
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let at = clock(&fixture);
        let action = match case["Kind"].as_str().unwrap() {
            "Choice" => CardCommandAction::Choice,
            "Automatic" => CardCommandAction::Automatic {
                poll_ticks: case["PollTicks"].as_i64().unwrap(),
            },
            "Exit" => CardCommandAction::ExitFree,
            _ => unreachable!(),
        };
        let context = CardCommandContext {
            action,
            body: &body,
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
        };
        let after = &case["After"];
        let chosen = after["Cards"]["FreeCardIndex"].as_i64().unwrap();
        let mut random = ChosenFree {
            card: if chosen < 0 { 0 } else { chosen as i32 },
            calls: 0,
        };
        let mut sent = Vec::new();
        let result = execute_observed(
            &store,
            initial,
            &context,
            &mut random,
            || at,
            |event| {
                sent.extend(event.packets);
                Ok(())
            },
        );
        assert!(
            !result.close_transport && result.failure.is_none(),
            "original SQL flow {} {:?}",
            case["Name"],
            result.failure
        );
        same_row(&result.state.character, &after["Row"]);
        same_row(&read_row(&mut sql, id), &after["PhysicalRow"]);
        assert_eq!(
            result.state.snapshot.revision,
            after["Revision"].as_i64().unwrap()
        );
        assert_eq!(
            native_world::normalized(result.state.snapshot.globals),
            native_world::normalized(after["World"].clone())
        );
        let expected: dof100_native_host::room_loading::RoomRuntime =
            serde_json::from_value(after["Runtime"].clone()).unwrap();
        assert_eq!(result.state.runtime, expected);
        let saved = document(&mut sql);
        assert_eq!(saved.revision, after["DocumentRevision"].as_i64().unwrap());
        assert_eq!(saved.document.unwrap_or(Value::Null), after["Mailbox"]);
        let cached = result
            .state
            .auction
            .as_ref()
            .and_then(|a| a.document.as_ref())
            .cloned()
            .unwrap_or(Value::Null);
        assert_eq!(cached, after["Cache"]);
        assert_eq!(
            result.town_exit_requested,
            case["TownExitRequested"].as_bool().unwrap()
        );
        packets(&sent, &case["Frames"]);
        if result.town_exit_requested {
            exits += 1;
            assert!(
                !case["TailFrames"].as_array().unwrap().is_empty(),
                "retained actual C42 continuation is outside this core"
            );
        }
    }
    assert_eq!(exits, 3);
    println!(
        "RUST_ORDINARY3_CARD_FLOW_SQL_SOURCE_PASS cases=24 choice=12 automatic=8 exit-free=4 original-sql-revisions=true return-boundaries=3"
    );
}
impl LootRandom for ChosenFree {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        assert_eq!((kind, min, max), (DrawKind::NextMax, 0, 4));
        self.calls += 1;
        assert_eq!(
            self.calls, 1,
            "service replans reuse the same source choice"
        );
        Ok(i64::from(self.card))
    }
}
fn publication_failures(
    store: &NativeMysqlStore,
    sql: &mut Conn,
    account: &AccountRecord,
    source: &Value,
) {
    let families = source["Game"]["OrdinaryThreeCardClaim"]["Cases"]
        .as_array()
        .unwrap();
    let full = &families.iter().find(|f| f["Variant"] == 2).unwrap()["Commands"][0];
    for failure in 0..4 {
        seed(sql, account, full);
        let initial = state(store, account, full);
        let before_revision = initial.snapshot.revision;
        let before_doc = document(sql);
        let before_cards = initial.runtime.cards.clone();
        let id = initial.character.id;
        let at = clock(full);
        let body = STANDARD.decode(full["Body"].as_str().unwrap()).unwrap();
        let context = CardCommandContext {
            action: CardCommandAction::Claim,
            body: &body,
            current_owner: true,
        };
        let mut sent = Vec::new();
        let mut stopped = false;
        let result = execute_observed(
            store,
            initial,
            &context,
            &mut NoDraw,
            || at,
            |event| {
                assert!(
                    !stopped,
                    "no publication or subsequent SQL stage after transport failure"
                );
                let fail = match failure {
                    0 => event.stage == CardStage::FlagsAdopted,
                    1 => event.stage == CardStage::MailAlarm,
                    2 => event.stage == CardStage::CorePacket && event.packets[0].opcode == 14,
                    3 => event.stage == CardStage::CorePacket && event.packets[0].opcode == 71,
                    _ => unreachable!(),
                };
                if fail {
                    stopped = true;
                    return Err(StoreError::Unavailable);
                }
                sent.extend(event.packets);
                Ok(())
            },
        );
        assert!(stopped && result.close_transport && result.failure.is_some());
        assert!(!result.town_exit_requested);
        assert!(result.state.runtime.cards.free_card_claimed);
        let before_round = before_cards.round.as_ref().unwrap();
        let after_round = result.state.runtime.cards.round.as_ref().unwrap();
        let mut expected_free = before_round.published_free.clone();
        let mut expected_paid = before_round.published_paid.clone();
        if failure == 3 {
            // Source inserts both viewer buckets immediately before C71.
            // The failed write must not advance either set with new owners.
            expected_free.entry(id).or_default();
            expected_paid.entry(id).or_default();
        }
        assert_eq!(
            after_round.published_free, expected_free,
            "failed ACK never adopts new free ownership"
        );
        assert_eq!(
            after_round.published_paid, expected_paid,
            "failed ACK never adopts new paid ownership"
        );
        let physical = read_row(sql, id);
        let saved = store.account_snapshot(&account.id).unwrap();
        if failure == 0 {
            assert_eq!(
                saved.revision,
                before_revision + 1,
                "asset survives but no mail/confirm transaction ran"
            );
            assert_eq!(document(sql), before_doc);
            assert!(
                physical
                    .state()
                    .unwrap()
                    .get("pending_story_card_mail")
                    .is_some()
            );
            assert!(sent.is_empty());
        } else {
            same_row(&physical, &full["PhysicalAfterRow"]);
            assert_eq!(saved.revision, full["AfterRevision"].as_i64().unwrap());
            assert_eq!(document(sql).document.unwrap(), full["MailboxAfter"]);
            assert_eq!(
                result
                    .state
                    .auction
                    .as_ref()
                    .unwrap()
                    .document
                    .as_ref()
                    .unwrap(),
                &full["CacheAfter"]
            );
            let expected = full["Frames"].as_array().unwrap();
            let prefix = match failure {
                1 => 0,
                2 => 1,
                3 => expected.len() - 1,
                _ => unreachable!(),
            };
            packets(&sent, &json!(expected[..prefix]));
        }
    }
    // A successful C72 exit ACK is itself the continuation boundary. Failure
    // at that write retains the committed reward and stays in the dungeon.
    let choice = source["Game"]["OrdinaryThreeCardFlow"]["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["Variant"] == 3)
        .unwrap();
    let input = &choice["Before"];
    let after = &choice["After"];
    let fixture = json!({"PhysicalBeforeRow":input["PhysicalRow"],"Row":input["Row"],"BeforeWorld":input["World"],"BeforeRuntime":input["Runtime"],"CacheBefore":input["Cache"],"MailboxBefore":input["Mailbox"],"BeforeRevision":17,"BeforeDocumentRevision":if input["Mailbox"].is_null(){0}else{1},"Now":choice["Now"],"ClockAfter":choice["ClockAfter"],"NowTicks":choice["NowTicks"],"ClockAfterTicks":choice["ClockAfterTicks"],"CardsBefore":input["Cards"],"CardsAfter":after["Cards"],"CacheAfter":after["Cache"]});
    seed(sql, account, &fixture);
    let initial = state(store, account, &fixture);
    let id = initial.character.id;
    let body = STANDARD.decode(choice["Body"].as_str().unwrap()).unwrap();
    let context = CardCommandContext {
        action: CardCommandAction::Choice,
        body: &body,
        current_owner: true,
    };
    let at = clock(&fixture);
    let mut random = ChosenFree {
        card: after["Cards"]["FreeCardIndex"].as_i64().unwrap() as i32,
        calls: 0,
    };
    let mut sent = Vec::new();
    let result = execute_observed(
        store,
        initial,
        &context,
        &mut random,
        || at,
        |event| {
            if event.stage == CardStage::CorePacket && event.packets[0].opcode == 72 {
                return Err(StoreError::Unavailable);
            }
            sent.extend(event.packets);
            Ok(())
        },
    );
    assert!(result.close_transport && !result.town_exit_requested);
    assert_eq!(result.failure.unwrap().stage, CardStage::CorePacket);
    assert_eq!(random.calls, 1);
    assert_eq!(result.state.runtime.phase, "Dungeon");
    same_row(&read_row(sql, id), &after["PhysicalRow"]);
    same_row(&result.state.character, &after["Row"]);
    let expected_runtime: dof100_native_host::room_loading::RoomRuntime =
        serde_json::from_value(after["Runtime"].clone()).unwrap();
    assert_eq!(result.state.runtime, expected_runtime);
    assert_eq!(
        native_world::normalized(result.state.snapshot.globals),
        native_world::normalized(after["World"].clone())
    );
    let frames = choice["Frames"].as_array().unwrap();
    packets(&sent, &json!(frames[..frames.len() - 1]));
}
