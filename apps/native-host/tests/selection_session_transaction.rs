use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    guild::GuildRuntime,
    room_loading::RoomRuntime,
    selection_session::{SelectionContext, SelectionServiceStage, SelectionSessionState, execute},
    store::{
        AccountRecord, CharacterRecord, JourneyDocument, NativeAccountSnapshot, NativeMysqlConfig,
        NativeMysqlStore, StoreError,
    },
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::{cell::Cell, io::Read};
#[path = "selection_packets.rs"]
mod packet_support;

fn source() -> Value {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let value: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        value["Game"]["SelectionPackets"]["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    value
}
fn database() -> (NativeMysqlStore, Conn) {
    let name = std::env::var("RUST_REST_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_rest_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &name,
            "cn100_audit",
            password.clone(),
        )
        .unwrap()
    };
    let store = match NativeMysqlStore::initialize_empty(config()) {
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("selection service schema {error}"),
    };
    let sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(&name))
            .user(Some("cn100_audit"))
            .pass(Some(&password)),
    )
    .unwrap();
    (store, sql)
}
fn seed(sql: &mut Conn, case: &Value) -> (NativeAccountSnapshot, Vec<CharacterRecord>) {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let accounts: Vec<AccountRecord> = serde_json::from_value(case["AllAccounts"].clone()).unwrap();
    for (ordinal, account) in accounts.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>&account.id,"ordinal"=>ordinal as u32,"row"=>serde_json::to_string(account).unwrap()}).unwrap();
    }
    let all: Vec<CharacterRecord> = serde_json::from_value(case["AllCharacters"].clone()).unwrap();
    for (ordinal, row) in all.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal as u32,"row"=>serde_json::to_string(row).unwrap()}).unwrap();
    }
    let snapshot = NativeAccountSnapshot {
        revision: case["InputRevision"].as_i64().unwrap(),
        account: serde_json::from_value(case["Account"].clone()).unwrap(),
        characters: serde_json::from_value(case["InputRoster"].clone()).unwrap(),
        globals: case["InputGlobals"].clone(),
    };
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>snapshot.revision,"globals"=>snapshot.globals.to_string()},
    )
    .unwrap();
    for doc in case["DocumentsBefore"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>doc["Key"].as_str().unwrap(),"revision"=>doc["Revision"].as_i64().unwrap(),"payload"=>doc["Payload"].to_string()}).unwrap();
    }
    (snapshot, all)
}
fn state(snapshot: NativeAccountSnapshot, case: &Value) -> SelectionSessionState {
    let auction = if case["InputAuctionCache"].is_null() {
        None
    } else {
        Some(JourneyDocument {
            revision: case["DocumentsBefore"]
                .as_array()
                .unwrap()
                .iter()
                .find(|d| d["Key"] == "auction-mailbox")
                .unwrap()["Revision"]
                .as_i64()
                .unwrap(),
            document: Some(case["InputAuctionCache"].clone()),
        })
    };
    SelectionSessionState {
        snapshot,
        selected: None,
        runtime: RoomRuntime {
            phase: "Roster".to_owned(),
            ..RoomRuntime::default()
        },
        adventure: None,
        auction,
        guild_circles: Value::Null,
        scene_guild: u32::MAX,
        scene_circle: u32::MAX,
        arad_refresh_at: 0,
        entry_quest_sync_pending: false,
    }
}
fn equal(actual: &CharacterRecord, expected: &CharacterRecord, label: &str) {
    assert_eq!(
        actual.state().unwrap(),
        expected.state().unwrap(),
        "role values {label}"
    );
    let mut metadata = expected.clone();
    metadata.state_json = actual.state_json.clone();
    assert_eq!(actual, &metadata, "complete role metadata {label}");
}
fn clock_after_area(case: &Value) -> i64 {
    let captured = &case["Captures"]["Adventure"];
    let owner = case["Account"]["Id"].as_str().unwrap();
    let before = case["InputGlobals"]["AdventureAccounts"][owner]["ChallengeState"]
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .unwrap_or(Value::Null);
    let after = captured["Globals"]["AdventureAccounts"][owner]["ChallengeState"]
        .as_str()
        .and_then(|s| serde_json::from_str::<Value>(s).ok())
        .unwrap_or(Value::Null);
    after["Finished"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| before["Finished"].get(*key).is_none())
        .filter_map(|(_, date)| date.as_i64())
        .min()
        .unwrap_or_else(|| captured["Now"].as_i64().unwrap())
}
fn compare_documents(sql: &mut Conn, case: &Value) {
    let rows: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let expected = case["DocumentsAfter"].as_array().unwrap();
    assert_eq!(rows.len(), expected.len());
    for (key, revision, raw) in rows {
        let source = expected
            .iter()
            .find(|d| d["Key"].as_str() == Some(&key))
            .unwrap();
        assert_eq!(
            revision,
            source["Revision"].as_i64().unwrap(),
            "independent document CAS {key}"
        );
        let mut value: Value = serde_json::from_str(&raw).unwrap();
        if key == "auction-mailbox" {
            for mail in value["Mails"].as_array_mut().unwrap() {
                let expected = source["Payload"]["Mails"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|m| m["Id"] == mail["Id"])
                    .unwrap();
                for field in ["CreatedAt", "ExpiresAt"] {
                    let actual = mail[field].as_i64().unwrap();
                    let wanted = expected[field].as_i64().unwrap();
                    assert!(actual.abs_diff(wanted) <= 3, "source mail clock {field}");
                    mail[field] = expected[field].clone();
                }
            }
        }
        assert_eq!(
            value, source["Payload"],
            "entire document preserves unrelated owners {key}"
        );
    }
}
fn compare_bytes(bytes: Vec<u8>, case: &Value) {
    let mut cursor = std::io::Cursor::new(bytes);
    for (index, expected) in case["Frames"].as_array().unwrap().iter().enumerate() {
        let mut header = [0; 16];
        cursor.read_exact(&mut header).unwrap();
        let size = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&header);
        cursor.read_exact(&mut frame[16..]).unwrap();
        packet_support::compare(
            frame,
            &STANDARD.decode(expected.as_str().unwrap()).unwrap(),
            &format!("service {} frame{index}", case["Name"]),
        );
    }
    assert_eq!(
        cursor.position() as usize,
        cursor.get_ref().len(),
        "no extra source packet"
    );
}
fn final_state(
    store: &NativeMysqlStore,
    sql: &mut Conn,
    case: &Value,
    result: &SelectionSessionState,
) {
    assert_eq!(
        store.world_revision().unwrap(),
        case["AfterRevision"].as_i64().unwrap(),
        "per-source world save count"
    );
    assert_eq!(
        store.world_globals().unwrap(),
        case["AfterGlobals"],
        "all source world stages"
    );
    let roles: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY character_id")
        .unwrap();
    let expected = case["AfterCharacters"].as_array().unwrap();
    assert_eq!(roles.len(), expected.len());
    for role in roles {
        let row: CharacterRecord = serde_json::from_str(&role).unwrap();
        equal(
            &row,
            &serde_json::from_value(
                expected
                    .iter()
                    .find(|v| v["Id"].as_u64() == Some(u64::from(row.id)))
                    .unwrap()
                    .clone(),
            )
            .unwrap(),
            "all physical roles",
        );
    }
    let selected = result.selected.as_ref().unwrap();
    let physical: CharacterRecord = serde_json::from_value(case["Final"].clone()).unwrap();
    let expected =
        dof100_native_host::selection_switch::source_selected_runtime(&result.snapshot, &physical)
            .unwrap();
    equal(selected, &expected, "final runtime distinct from physical");
    if case["Error"].is_null() {
        assert_eq!(
            result.scene_guild,
            case["Scene"]["Guild"].as_u64().unwrap() as u32
        );
        assert_eq!(
            result.scene_circle,
            case["Scene"]["Circle"].as_u64().unwrap() as u32
        );
    } else {
        assert_eq!(
            result.scene_guild,
            u32::MAX,
            "pre-guild abort preserves the previous scene"
        );
        assert_eq!(
            result.scene_circle,
            u32::MAX,
            "pre-guild abort preserves the previous circle"
        );
    }
    compare_documents(sql, case);
}
#[test]
#[ignore = "actual C# complete C4 migration service, all source frame boundaries, positive foreign pools and shared auction cache; GitHub Actions only"]
fn actual_csharp_selection_session_sql_all_stages_packets_runtime_and_cached_document() {
    let source = source();
    let family = &source["Game"]["SelectionPackets"];
    let cases = family["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .chain(family["FixedCases"].as_array().unwrap())
        .chain(family["CachedCases"].as_array().unwrap());
    let (store, mut sql) = database();
    let mut count = 0;
    let mut frames = 0;
    let mut saved = 0;
    for case in cases {
        let (snapshot, all) = seed(&mut sql, case);
        let current = state(snapshot, case);
        let clock = Cell::new(case["BeforeMillis"].as_i64().unwrap() / 1000);
        let guild = GuildRuntime::default();
        let context = SelectionContext {
            target: serde_json::from_value::<CharacterRecord>(case["Input"].clone())
                .unwrap()
                .id,
            legacy_room: true,
            black_diamond: false,
            account_options_due: true,
            channel_reconnect: false,
            room_type: 128,
            all_characters: &all,
            guild_runtime: &guild,
        };
        let mut writer = dof100_wire::NativeServerWriter::new(Vec::new());
        let mut seen = 0;
        let result = execute(
            &store,
            current,
            &context,
            || clock.get(),
            |publication, _working| {
                saved += usize::from(publication.wrote);
                for packet in &publication.packets {
                    if let Some((key, capture)) = case["Captures"]
                        .as_object()
                        .unwrap()
                        .iter()
                        .find(|(_, c)| c["Index"].as_u64() == Some(seen))
                    {
                        assert_eq!(
                            publication.state.snapshot.revision,
                            capture["Revision"].as_i64().unwrap(),
                            "source world at {key}"
                        );
                        assert_eq!(
                            publication.state.snapshot.globals, capture["Globals"],
                            "source globals at {key}"
                        );
                        let expected: CharacterRecord =
                            serde_json::from_value(capture["Selected"].clone()).unwrap();
                        equal(publication.state.selected.as_ref().unwrap(), &expected, key);
                        assert_eq!(
                            publication.state.runtime.accepted_quests,
                            serde_json::from_value::<Vec<u32>>(capture["Accepted"].clone())
                                .unwrap(),
                            "source accepted at {key}"
                        );
                    }
                    writer
                        .write_packet(
                            dof100_wire::MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )
                        .unwrap();
                    seen += 1;
                }
                if publication.stage == SelectionServiceStage::Area {
                    clock.set(clock_after_area(case));
                }
                if publication.stage == SelectionServiceStage::Details {
                    clock.set(case["Captures"]["AfterMail"]["Now"].as_i64().unwrap());
                }
                Ok(())
            },
        );
        assert!(
            result.completed && !result.close_transport && result.failure.is_none(),
            "C4 service {} failed {:?}",
            case["Name"],
            result.failure
        );
        assert!(result.caught.is_empty());
        assert!(result.state.entry_quest_sync_pending);
        assert!(result.state.runtime.backpack_init_sent);
        assert_eq!(result.state.runtime.phase, "Town");
        final_state(&store, &mut sql, case, &result.state);
        compare_bytes(writer.into_inner(), case);
        frames += seen;
        count += 1;
    }
    assert_eq!(count, 21);
    assert!(saved > 25);
    println!(
        "NATIVE_SELECTION_SESSION_SQL_CSHARP_PASS cases={count} frames={frames} saves={saved} ack+select+ozma+area+adventure+mail=source boundaries=actual runtime+physical=separate auction=shared-cache"
    );
}

#[test]
#[ignore = "actual C# ten role failures and independent highest document failure; GitHub Actions only"]
fn actual_csharp_selection_session_sql_rejected_saves_and_transport_survivors() {
    let source = source();
    let cases = source["Game"]["SelectionFailures"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 11);
    let (store, mut sql) = database();
    let mut count = 0;
    let mut continued = 0;
    let mut aborted = 0;
    for target in cases {
        let case = &target["Case"];
        let (snapshot, all) = seed(&mut sql, case);
        let current = state(snapshot, case);
        let id: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
        let clock = Cell::new(case["BeforeMillis"].as_i64().unwrap() / 1000);
        let guild = GuildRuntime::default();
        let context = SelectionContext {
            target: id.id,
            legacy_room: true,
            black_diamond: false,
            account_options_due: true,
            channel_reconnect: false,
            room_type: 128,
            all_characters: &all,
            guild_runtime: &guild,
        };
        if target["Stage"] == "MailDocument" {
            sql.query_drop("CREATE TRIGGER selection_service_failure BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF OLD.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual selection mail document rejected'; END IF; END").unwrap();
        } else {
            sql.query_drop(format!("CREATE TRIGGER selection_service_failure BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF OLD.character_id={} AND ({}) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='actual selection stage save rejected'; END IF; END",id.id,target["SqlTriggerPredicate"].as_str().unwrap())).unwrap();
        }
        let mut writer = dof100_wire::NativeServerWriter::new(Vec::new());
        let result = execute(
            &store,
            current,
            &context,
            || clock.get(),
            |publication, _working| {
                for packet in publication.packets {
                    writer
                        .write_packet(
                            dof100_wire::MessageKey {
                                class: packet.class,
                                opcode: packet.opcode,
                            },
                            &packet.body,
                            packet.compressed,
                        )
                        .unwrap();
                }
                if publication.stage == SelectionServiceStage::Area {
                    clock.set(clock_after_area(case));
                }
                if publication.stage == SelectionServiceStage::Details {
                    clock.set(case["Captures"]["AfterMail"]["Now"].as_i64().unwrap());
                }
                Ok(())
            },
        );
        sql.query_drop("DROP TRIGGER selection_service_failure")
            .unwrap();
        let source_failed = !case["Error"].is_null();
        assert_eq!(
            result.close_transport, source_failed,
            "source abort/continue {} actual {:?}",
            target["Stage"], result.failure
        );
        assert_eq!(result.failure.is_some(), source_failed);
        assert_eq!(result.completed, !source_failed);
        assert!(
            !result.caught.is_empty(),
            "must observe the real rejected save {}",
            target["Stage"]
        );
        final_state(&store, &mut sql, case, &result.state);
        compare_bytes(writer.into_inner(), case);
        count += 1;
        if source_failed {
            aborted += 1;
        } else {
            continued += 1;
        }
    }
    assert_eq!((count, continued, aborted), (11, 9, 2));
    // A send failure at the source ACK boundary keeps the already committed
    // guide repair but executes neither avatar/daily nor any town/mail save.
    let case = source["Game"]["SelectionPackets"]["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["Variant"] == 4)
        .unwrap();
    let (snapshot, all) = seed(&mut sql, case);
    let current = state(snapshot, case);
    let guild = GuildRuntime::default();
    let id: CharacterRecord = serde_json::from_value(case["Input"].clone()).unwrap();
    let context = SelectionContext {
        target: id.id,
        legacy_room: true,
        black_diamond: false,
        account_options_due: true,
        channel_reconnect: false,
        room_type: 128,
        all_characters: &all,
        guild_runtime: &guild,
    };
    let mut reached = false;
    let result = execute(
        &store,
        current,
        &context,
        || case["BeforeMillis"].as_i64().unwrap() / 1000,
        |publication, _working| {
            if publication.stage == SelectionServiceStage::Ack {
                reached = true;
                Err(StoreError::Unavailable)
            } else {
                assert!(publication.packets.is_empty());
                Ok(())
            }
        },
    );
    assert!(reached && result.close_transport && !result.completed);
    assert_eq!(result.failure.unwrap().stage, SelectionServiceStage::Ack);
    let ack = &case["Captures"]["Ack"];
    assert_eq!(
        store.world_revision().unwrap(),
        ack["Revision"].as_i64().unwrap()
    );
    assert_eq!(store.world_globals().unwrap(), ack["Globals"]);
    let physical = store
        .characters(&id.account_id)
        .unwrap()
        .into_iter()
        .find(|r| r.id == id.id)
        .unwrap();
    equal(
        &physical,
        &serde_json::from_value(ack["Row"].clone()).unwrap(),
        "ack failure preserves earlier guide save",
    );
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    assert_eq!(
        documents.len(),
        case["DocumentsBefore"].as_array().unwrap().len()
    );
    for (key, revision, payload) in documents {
        let before = case["DocumentsBefore"]
            .as_array()
            .unwrap()
            .iter()
            .find(|d| d["Key"].as_str() == Some(&key))
            .unwrap();
        assert_eq!(revision, before["Revision"].as_i64().unwrap());
        assert_eq!(
            serde_json::from_str::<Value>(&payload).unwrap(),
            before["Payload"]
        );
    }
    println!(
        "NATIVE_SELECTION_SESSION_FAILURE_SQL_CSHARP_PASS cases={count} continued={continued} aborted={aborted} role+doc=actual-SQL-rejected transport=ack earlier-commits=durable later-saves=none"
    );
}
