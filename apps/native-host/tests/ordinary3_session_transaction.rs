use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    adventure_session::{AdventureProgress, AdventureSession},
    ordinary3_combat::LootItem,
    ordinary3_session::{
        OrdinaryCommandContext, OrdinaryObservedCombat, OrdinaryPublication, OrdinarySessionState,
        OrdinaryStage, execute_observed,
    },
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
    tutorial_combat::CombatEntropy,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::io::Read;
#[path = "support/native_world.rs"]
mod native_world;

fn database() -> String {
    let name = std::env::var("RUST_ORDINARY_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_ordinary_rust_")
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
        Ok(store) => store,
        Err(StoreError::AlreadyInitialized) => NativeMysqlStore::open(config()).unwrap(),
        Err(error) => panic!("isolated ordinary schema: {error}"),
    }
}
fn source() -> Value {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}
fn row(sql: &mut Conn, id: u16) -> CharacterRecord {
    let raw: String = sql
        .exec_first(
            "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id",
            params! {"id"=>id},
        )
        .unwrap()
        .unwrap();
    serde_json::from_str(&raw).unwrap()
}
fn revision(sql: &mut Conn) -> i64 {
    sql.query_first("SELECT revision FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap()
}
fn mailbox(sql: &mut Conn) -> Option<Value> {
    let raw: Option<String> = sql
        .query_first("SELECT payload FROM cn100_documents WHERE document_key='auction-mailbox'")
        .unwrap();
    raw.map(|raw| serde_json::from_str(&raw).unwrap())
}
fn document_revision(sql: &mut Conn) -> i64 {
    sql.query_first("SELECT COALESCE((SELECT revision FROM cn100_documents WHERE document_key='auction-mailbox'),0)").unwrap().unwrap()
}
fn seed(sql: &mut Conn, account: &AccountRecord, case: &Value) {
    clear_faults(sql);
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let physical: CharacterRecord =
        serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
    let mut foreign_account = account.clone();
    foreign_account.id = "ordinary_foreign_owner".to_owned();
    for (ordinal, owner) in [account, &foreign_account].into_iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:record)",params!{"id"=>&owner.id,"ordinal"=>ordinal as i32,"record"=>serde_json::to_string(owner).unwrap()}).unwrap();
    }
    let mut foreign = physical.clone();
    foreign.id = 60001;
    foreign.account_id = foreign_account.id;
    foreign.name = "ordinary-foreign".to_owned();
    foreign.slot = 0;
    assert_ne!(foreign.id, physical.id);
    let mut roles: Vec<CharacterRecord> = case
        .get("SourceOwnerRoster")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|row| serde_json::from_value(row.clone()).unwrap())
                .collect()
        })
        .unwrap_or_else(|| vec![physical.clone()]);
    assert!(roles.iter().any(|row| row == &physical));
    assert!(
        roles
            .iter()
            .all(|row| row.account_id == physical.account_id && row.id != foreign.id)
    );
    roles.push(foreign);
    for (ordinal, character) in roles.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:record)",params!{"id"=>character.id,"owner"=>&character.account_id,"slot"=>character.slot,"name"=>&character.name,"ordinal"=>ordinal as i32,"record"=>serde_json::to_string(character).unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:world WHERE singleton=1",params!{"revision"=>case["BeforeRevision"].as_i64().unwrap(),"world"=>case["BeforeWorld"].to_string()}).unwrap();
    if !case["MailboxBefore"].is_null() || case["DocumentPresent"] == true {
        sql.exec_drop(
            "INSERT INTO cn100_documents VALUES('auction-mailbox',:revision,:payload)",
            params! {"revision"=>case["BeforeDocumentRevision"].as_i64().unwrap_or(1),"payload"=>case["MailboxBefore"].to_string()},
        )
        .unwrap();
    }
    sql.query_drop(
        "INSERT INTO cn100_documents VALUES('ordinary-unrelated',7,'{\"foreign\":true}')",
    )
    .unwrap();
}
fn state(store: &NativeMysqlStore, account: &AccountRecord, case: &Value) -> OrdinarySessionState {
    let mut character: CharacterRecord = serde_json::from_value(
        case.get("SelectedBefore")
            .unwrap_or(&case["PhysicalBeforeRow"])
            .clone(),
    )
    .unwrap();
    let snapshot = store.account_snapshot(&account.id).unwrap();
    if case["RawMatchesCurrent"] == true {
        // Cross-language JSON formatting is adapted only when the original
        // FileDb itself proved that Selected passed its byte-string CAS.
        let physical = snapshot
            .characters
            .iter()
            .find(|r| r.id == character.id)
            .unwrap();
        character =
            dof100_native_host::selection_switch::source_selected_runtime(&snapshot, physical)
                .unwrap();
    }
    let now = case["Now"].as_i64().unwrap();
    let old = &case["AdventureBefore"];
    let mut adventure = AdventureSession::from_snapshot(&snapshot, character.id, now).unwrap();
    adventure.owner = old["AdventureOwner"].as_u64().unwrap().try_into().unwrap();
    adventure.day = old["AdventureDay"].as_i64().unwrap().try_into().unwrap();
    adventure.progress = serde_json::from_value(old["Adventure"].clone()).unwrap();
    adventure.mastery_level = old["ChallengeMasteryLevel"]
        .as_u64()
        .unwrap()
        .try_into()
        .unwrap();
    adventure.last_mastery_experience = old["LastMasteryExperience"].as_u64().unwrap();
    if let Some(body) = old["Challenge1763"].as_str() {
        // This is the original cached row list, not a list inferred from
        // authority after an external save or a same-owner peer creation.
        adventure.challenges = STANDARD.decode(body).unwrap();
    }
    OrdinarySessionState {
        snapshot,
        character,
        runtime: serde_json::from_value(case["RuntimeBefore"].clone()).unwrap(),
        adventure,
        auction: None,
        journey_shown: (!case["ShownBefore"].is_null())
            .then(|| serde_json::from_value(case["ShownBefore"].clone()).unwrap()),
    }
}
fn context<'a>(case: &'a Value, metadata: &Value, body: &'a [u8]) -> OrdinaryCommandContext<'a> {
    OrdinaryCommandContext {
        opcode: case["Opcode"].as_u64().unwrap() as u16,
        body,
        current_owner: case["CurrentOwner"].as_bool().unwrap_or(true),
        scene_power_authority: None,
        fd72_stale_ground_feedback: false,
        battle_pass_open: case["BattlePassOpen"].as_bool().unwrap_or(false),
        journey_visible: case["JourneyVisible"].as_bool().unwrap_or(false),
        pickup_rules: &case["PickupRules"],
        guild: (0, 0),
        equipment_percent: metadata["Scales"]["Equipment"].as_i64().unwrap() as i32,
        world_percent: metadata["Scales"]["World"].as_i64().unwrap() as i32,
        arad_refresh_at: case["AdventureBefore"]["AradRefreshAt"].as_i64().unwrap(),
    }
}
fn same_packets(packets: &[EntryPacket], source: &Value) -> bool {
    let source = source.as_array().unwrap();
    packets.len() == source.len()
        && packets.iter().zip(source).all(|(packet, source)| {
            let frame = STANDARD.decode(source.as_str().unwrap()).unwrap();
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
            if packet.class == 0 && packet.opcode == 342 {
                let (mut a, mut b) = (Vec::new(), Vec::new());
                flate2::read::ZlibDecoder::new(&encoded[16..])
                    .read_to_end(&mut a)
                    .unwrap();
                flate2::read::ZlibDecoder::new(&frame[16..])
                    .read_to_end(&mut b)
                    .unwrap();
                encoded[..3] == frame[..3] && encoded[7..16] == frame[7..16] && a == b
            } else {
                encoded == frame
            }
        })
}
struct Event {
    stage: OrdinaryStage,
    physical: CharacterRecord,
    revision: i64,
    state: OrdinarySessionState,
    packets: Vec<EntryPacket>,
}
fn observe(publication: OrdinaryPublication) -> Event {
    let mut db = sql();
    Event {
        stage: publication.stage,
        physical: row(&mut db, publication.state.character.id),
        revision: revision(&mut db),
        state: publication.state,
        packets: publication.packets,
    }
}
fn flatten(events: Vec<Event>) -> Vec<EntryPacket> {
    events.into_iter().flat_map(|e| e.packets).collect()
}
fn clear_faults(sql: &mut Conn) {
    for name in [
        "ordinary_service_role_fault",
        "ordinary_service_world_fault",
        "ordinary_service_document_fault",
    ] {
        sql.query_drop(format!("DROP TRIGGER IF EXISTS {name}"))
            .unwrap();
    }
    sql.query_drop("DROP TABLE IF EXISTS ordinary_service_fault_audit")
        .unwrap();
}
fn fault_hits(sql: &mut Conn) -> u64 {
    sql.query_first("SELECT COUNT(*) FROM ordinary_service_fault_audit")
        .unwrap()
        .unwrap()
}
fn install_fault(sql: &mut Conn, case: &Value) -> String {
    let target = case["Target"].as_str().unwrap();
    let field = case["Field"].as_str();
    let id = case["PhysicalBeforeRow"]["Id"].as_u64().unwrap();
    // Like the original Source audit, MyISAM retains a trigger hit when the
    // signalled InnoDB update rolls back. An arbitrary SQL error is not a hit.
    sql.query_drop(
        "CREATE TABLE ordinary_service_fault_audit (field_name VARCHAR(32) NOT NULL) ENGINE=MyISAM",
    )
    .unwrap();
    let mut legacy_comparison = "unconditional target".to_owned();
    let condition = if let Some(field) = field {
        let extract = |raw: &str| {
            format!(
                "COALESCE(CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({raw},'$.StateJson')),'$.{field}') AS CHAR),'null')"
            )
        };
        let base: String = sql
            .query_first(format!(
                "SELECT {} FROM cn100_characters WHERE character_id={id}",
                extract("snapshot_json")
            ))
            .unwrap()
            .unwrap();
        let mut hex = String::with_capacity(base.len() * 2);
        const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
        for byte in base.bytes() {
            hex.push(char::from(DIGITS[usize::from(byte >> 4)]));
            hex.push(char::from(DIGITS[usize::from(byte & 15)]));
        }
        let literal = format!("CONVERT(0x{hex} USING utf8mb4)");
        // Keep the former expression visible in Actions diagnostics. CAST AS
        // CHAR inherits the connection collation, whereas CONVERT USING uses
        // utf8mb4's default; a comparison error must not impersonate our fault.
        legacy_comparison = match sql.query_first::<u8, _>(format!(
            "SELECT {} <> {literal} FROM cn100_characters WHERE character_id={id}",
            extract("snapshot_json")
        )) {
            Ok(value) => format!("unchanged-field={value:?}"),
            Err(error) => format!("{error}"),
        };
        let extract = |raw: &str| {
            format!(
                "(COALESCE(CAST(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT({raw},'$.StateJson')),'$.{field}') AS CHAR CHARACTER SET utf8mb4),'null') COLLATE utf8mb4_bin)"
            )
        };
        let literal = format!("({literal} COLLATE utf8mb4_bin)");
        if target == "role" {
            format!(
                "NEW.character_id={id} AND {} <> {literal}",
                extract("NEW.snapshot_json")
            )
        } else {
            format!(
                "EXISTS(SELECT 1 FROM cn100_characters WHERE character_id={id} AND {} <> {literal})",
                extract("snapshot_json")
            )
        }
    } else if target == "document" {
        "NEW.document_key='auction-mailbox'".to_owned()
    } else {
        "TRUE".to_owned()
    };
    let table = match target {
        "role" => "cn100_characters",
        "world" => "cn100_world",
        "document" => "cn100_documents",
        _ => panic!("source fault target"),
    };
    let field = field.unwrap_or("pickup");
    sql.query_drop(format!("CREATE TRIGGER ordinary_service_{target}_fault BEFORE UPDATE ON {table} FOR EACH ROW BEGIN IF {condition} THEN INSERT INTO ordinary_service_fault_audit VALUES ('{field}'); SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='real ordinary staged service failure'; END IF; END")).unwrap();
    legacy_comparison
}

#[test]
#[ignore = "actual original full ordinary3 dispatch with sequential MySQL commits and publication callbacks; Actions only"]
fn actual_csharp_ordinary_three_session_publish_save_mail_adventure_source_order() {
    let source = source();
    let cases = source["Game"]["OrdinaryThreeNetwork"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 16);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let metadata = &source["Game"]["OrdinaryThreeCombat"];
    let store = store();
    let mut db = sql();
    let mut count = 0;
    let mut early = 0;
    let mut wear_commits = 0;
    for family in cases {
        for case in family["Commands"].as_array().unwrap() {
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let ctx = context(case, metadata, &body);
            let loot: Vec<LootItem> = serde_json::from_value(case["ObservedLoot"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let mut example = None;
            let mut matched = false;
            'clock: for now in case["Now"].as_i64().unwrap()..=case["ClockAfter"].as_i64().unwrap()
            {
                for wear in CombatEntropy::legal_outcomes() {
                    seed(&mut db, &account, case);
                    let initial = state(&store, &account, case);
                    let old = initial.character.clone();
                    let old_revision = initial.snapshot.revision;
                    let mut events = Vec::new();
                    let result = execute_observed(
                        &store,
                        initial,
                        &ctx,
                        &OrdinaryObservedCombat { loot: &loot, wear },
                        || now,
                        |batch| {
                            events.push(observe(batch));
                            Ok(())
                        },
                    );

                    for event in &events {
                        if event.stage == OrdinaryStage::Ground38
                            && event.packets.iter().any(|p| p.class == 0 && p.opcode == 38)
                            && event.state.runtime.kills
                                != serde_json::from_value::<
                                    dof100_native_host::room_loading::RoomRuntime,
                                >(case["RuntimeBefore"].clone())
                                .unwrap()
                                .kills
                        {
                            assert_eq!(
                                event.physical.effective_experience().unwrap(),
                                old.effective_experience().unwrap()
                            );
                            assert_eq!(event.revision, old_revision);
                            assert_eq!(
                                event.state.runtime.room_kills,
                                serde_json::from_value::<
                                    dof100_native_host::room_loading::RoomRuntime,
                                >(case["RuntimeBefore"].clone())
                                .unwrap()
                                .room_kills
                            );
                        }
                    }
                    let packets = flatten(events);
                    let progress: AdventureProgress =
                        serde_json::from_value(case["AdventureAfter"]["Adventure"].clone())
                            .unwrap();
                    let same = !result.close_transport
                        && result.failure.is_none()
                        && result.caught.is_empty()
                        && result.state.character.state().unwrap() == expected.state().unwrap()
                        && row(&mut db, expected.id).state().unwrap() == expected.state().unwrap()
                        && result.state.runtime
                            == serde_json::from_value(case["RuntimeAfter"].clone()).unwrap()
                        && native_world::normalized(result.state.snapshot.globals.clone())
                            == native_world::normalized(case["AfterWorld"].clone())
                        && native_world::normalized(store.world_globals().unwrap())
                            == native_world::normalized(case["AfterWorld"].clone())
                        && result.state.adventure.progress == progress
                        && result.state.adventure.challenges
                            == STANDARD
                                .decode(case["AdventureAfter"]["Challenge1763"].as_str().unwrap())
                                .unwrap()
                        && result.state.adventure.last_mastery_experience
                            == case["AdventureAfter"]["LastMasteryExperience"]
                                .as_u64()
                                .unwrap()
                        && u64::from(result.state.adventure.mastery_level)
                            == case["AdventureAfter"]["ChallengeMasteryLevel"]
                                .as_u64()
                                .unwrap()
                        && same_packets(&packets, &case["Frames"])
                        && mailbox(&mut db).unwrap_or(Value::Null) == case["MailboxAfter"]
                        && revision(&mut db) == case["AfterRevision"].as_i64().unwrap();
                    if example.is_none() {
                        example = Some(
                            json!({"role":result.state.character,"runtime":result.state.runtime,"world":result.state.snapshot.globals,"revision":result.state.snapshot.revision,"failure":result.failure.map(|e|format!("{:?}/{:?}",e.stage,e.error)),"caught":result.caught.iter().map(|e|format!("{:?}/{:?}",e.stage,e.error)).collect::<Vec<_>>(),"packets":packets.iter().map(|p|json!([p.class,p.opcode,p.body])).collect::<Vec<_>>()}),
                        );
                    }
                    if same {
                        if packets.iter().any(|p| p.class == 0 && p.opcode == 38)
                            && old.effective_experience().unwrap()
                                != expected.effective_experience().unwrap()
                        {
                            early += 1;
                        }
                        if packets
                            .iter()
                            .any(|p| p.class == 0 && p.opcode == 14 && p.body.first() == Some(&1))
                        {
                            wear_commits += 1;
                        }
                        matched = true;
                        break 'clock;
                    }
                }
            }
            assert!(
                matched,
                "ordinary service real SQL Source {} expected-role={} world={} revision={} frames={} candidate={example:?}",
                case["Name"],
                case["PhysicalAfterRow"],
                case["AfterWorld"],
                case["AfterRevision"],
                case["Frames"]
            );
            count += 1;
        }
    }
    assert_eq!(count, 96);
    assert!(early >= 10);
    println!(
        "NATIVE_ORDINARY3_SESSION_TRANSACTION_PASS cases={count} N38-before-XP={early} wear-commits={wear_commits} source-revisions=exact full-wire=true mail-expert-HUD=actual"
    );
}

#[test]
#[ignore = "actual original independent ordinary3 SQL failures, malformed doc close and publisher disconnect boundaries; Actions only"]
fn actual_csharp_ordinary_three_session_sql_failures_partial_commits_and_disconnects() {
    let source = source();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let metadata = &source["Game"]["OrdinaryThreeCombat"];
    let store = store();
    let mut db = sql();
    let mut count = 0;
    let mut closed = 0;
    let mut caught = 0;
    let mut inputs = Vec::new();
    for family in source["Game"]["OrdinaryThreeNetworkFailures"]["Cases"]
        .as_array()
        .unwrap()
    {
        inputs.extend(family["Commands"].as_array().unwrap());
    }
    for family in source["Game"]["OrdinaryThreePickupNetworkFailures"]["Cases"]
        .as_array()
        .unwrap()
    {
        inputs.extend(family["Commands"].as_array().unwrap());
    }
    inputs.extend(
        source["Game"]["OrdinaryThreePickupLoadFailures"]["Cases"]
            .as_array()
            .unwrap(),
    );
    assert_eq!(inputs.len(), 26);
    for case in inputs {
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let ctx = context(case, metadata, &body);
        let loot: Vec<LootItem> = case
            .get("ObservedLoot")
            .map_or_else(Vec::new, |v| serde_json::from_value(v.clone()).unwrap());
        let expected: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        let actual_fault = case["Fault"] == true
            || case
                .get("FaultAfter")
                .and_then(Value::as_i64)
                .zip(case.get("FaultBefore").and_then(Value::as_i64))
                .is_some_and(|(a, b)| a > b);
        let load = case["ForcedCacheMiss"] == true;
        let should_close = load || actual_fault && case["Field"] == "exp";
        let expected_caught = actual_fault && !should_close;
        let mut example = None;
        let mut matched = false;
        'clock: for now in case["Now"].as_i64().unwrap()..=case["ClockAfter"].as_i64().unwrap() {
            for wear in CombatEntropy::legal_outcomes() {
                seed(&mut db, &account, case);
                if actual_fault {
                    let legacy = install_fault(&mut db, case);
                    if example.is_none() {
                        println!(
                            "ORDINARY3_FAILURE_FIXTURE_DIAGNOSTIC case={} target={} field={} legacy-comparison={legacy}",
                            case["Name"], case["Target"], case["Field"]
                        );
                    }
                }
                let initial = state(&store, &account, case);
                let mut events = Vec::new();
                let result = execute_observed(
                    &store,
                    initial,
                    &ctx,
                    &OrdinaryObservedCombat { loot: &loot, wear },
                    || now,
                    |batch| {
                        if actual_fault
                            && case["Field"] == "durability"
                            && matches!(
                                batch.stage,
                                OrdinaryStage::Ground38 | OrdinaryStage::Experience37
                            )
                        {
                            assert_eq!(
                                fault_hits(&mut db),
                                0,
                                "durability fault must follow N38 and the committed N37: {}",
                                case["Name"]
                            );
                        }
                        events.push(observe(batch));
                        Ok(())
                    },
                );
                let hits = if actual_fault { fault_hits(&mut db) } else { 0 };
                clear_faults(&mut db);
                let packets = flatten(events);
                let same = result.close_transport == should_close
                    && hits == u64::from(actual_fault)
                    && result.caught.is_empty() != expected_caught
                    && result.state.character.state().unwrap() == expected.state().unwrap()
                    && row(&mut db, expected.id).state().unwrap() == expected.state().unwrap()
                    && result.state.runtime
                        == serde_json::from_value(case["RuntimeAfter"].clone()).unwrap()
                    && native_world::normalized(result.state.snapshot.globals.clone())
                        == native_world::normalized(case["AfterWorld"].clone())
                    && native_world::normalized(store.world_globals().unwrap())
                        == native_world::normalized(case["AfterWorld"].clone())
                    && serde_json::to_value(&result.state.adventure.progress).unwrap()
                        == case["AdventureAfter"]["Adventure"]
                    && result.state.adventure.last_mastery_experience
                        == case["AdventureAfter"]["LastMasteryExperience"]
                            .as_u64()
                            .unwrap()
                    && u64::from(result.state.adventure.mastery_level)
                        == case["AdventureAfter"]["ChallengeMasteryLevel"]
                            .as_u64()
                            .unwrap()
                    && same_packets(&packets, &case["Frames"])
                    && revision(&mut db) == case["AfterRevision"].as_i64().unwrap();
                if example.is_none() {
                    example = Some(
                        json!({"role":result.state.character,"runtime":result.state.runtime,"world":result.state.snapshot.globals,"revision":result.state.snapshot.revision,"faultHits":hits,"close":result.close_transport,"caught":result.caught.iter().map(|e|format!("{:?}/{:?}",e.stage,e.error)).collect::<Vec<_>>(),"failure":result.failure.map(|e|format!("{:?}/{:?}",e.stage,e.error)),"packets":packets.iter().map(|p|json!([p.class,p.opcode,p.body])).collect::<Vec<_>>()}),
                    );
                }
                if same {
                    matched = true;
                    break 'clock;
                }
            }
        }
        assert!(
            matched,
            "ordinary staged service source failure {} expected-role={} expected-world={} expected-runtime={} expected-revision={} expected-frames={} candidate={example:?}",
            case["Name"],
            case["PhysicalAfterRow"],
            case["AfterWorld"],
            case["RuntimeAfter"],
            case["AfterRevision"],
            case["Frames"]
        );
        if should_close {
            closed += 1;
        }
        if expected_caught {
            caught += 1;
        }
        count += 1;
    }
    // A publisher refusal at N38 stops before experience. At N37 it preserves
    // the already committed experience but never registers confirmed kills.
    let case = &source["Game"]["OrdinaryThreeNetwork"]["Cases"][0]["Commands"][0];
    let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
    let ctx = context(case, metadata, &body);
    let loot: Vec<LootItem> = serde_json::from_value(case["ObservedLoot"].clone()).unwrap();
    let mut disconnected = 0;
    for stop in [OrdinaryStage::Ground38, OrdinaryStage::Experience37] {
        seed(&mut db, &account, case);
        let initial = state(&store, &account, case);
        let before = initial.character.clone();
        let old = initial.runtime.clone();
        let result = execute_observed(
            &store,
            initial,
            &ctx,
            &OrdinaryObservedCombat {
                loot: &loot,
                wear: CombatEntropy {
                    weapon_roll: 0,
                    armor_roll: 0,
                    armor_part_roll: 0,
                },
            },
            || case["Now"].as_i64().unwrap(),
            |batch| {
                if batch.stage == stop {
                    Err(StoreError::Unavailable)
                } else {
                    Ok(())
                }
            },
        );
        assert!(result.close_transport);
        assert_eq!(result.failure.unwrap().stage, stop);
        assert_eq!(result.state.runtime.room_kills, old.room_kills);
        assert_eq!(result.state.runtime.killed_by_map, old.killed_by_map);
        let saved = row(&mut db, before.id);
        if stop == OrdinaryStage::Ground38 {
            assert_eq!(saved, before);
            assert_eq!(revision(&mut db), case["BeforeRevision"].as_i64().unwrap());
        } else {
            assert!(saved.effective_experience().unwrap() > before.effective_experience().unwrap());
            assert_eq!(
                revision(&mut db),
                case["BeforeRevision"].as_i64().unwrap() + 1
            );
        }
        disconnected += 1;
    }
    assert_eq!((count, closed, caught, disconnected), (26, 8, 8, 2));
    println!(
        "NATIVE_ORDINARY3_SESSION_FAILURE_TRANSACTION_PASS cases={count} close-after-prefix={closed} source-caught-saves={caught} publisher-disconnects={disconnected} no-atomic-XP-wear=true selective-fault-audit=exact durability-follows-N37=true"
    );
}
#[test]
#[ignore = "actual original stale Selected wallet and positive fixed-material views at original Find/Commit return points; Actions only"]
fn actual_csharp_ordinary_three_session_selected_wallet_and_fixed_pool_authorities() {
    let source = source();
    let cases = source["Game"]["OrdinaryThreeSelectedBoundaries"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 6);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let metadata = &source["Game"]["OrdinaryThreeCombat"];
    let store = store();
    let mut db = sql();
    let mut count = 0;
    let mut early = 0;
    let mut wear_commits = 0;
    let (mut stale, mut positive) = (0, 0);
    for family in cases {
        for case in family["Commands"].as_array().unwrap() {
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let ctx = context(case, metadata, &body);
            let loot: Vec<LootItem> = serde_json::from_value(case["ObservedLoot"].clone()).unwrap();
            let expected_selected: CharacterRecord =
                serde_json::from_value(case["SelectedAfter"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let selected_before: CharacterRecord =
                serde_json::from_value(case["SelectedBefore"].clone()).unwrap();
            let physical_before: CharacterRecord =
                serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
            if case["Kind"] == "first" && case["StaleSelectedSetup"] == true {
                assert_ne!(
                    selected_before.state().unwrap()["gold"],
                    physical_before.state().unwrap()["gold"]
                );
                stale += 1;
            }
            if case["PositiveFixedPoolSetup"] == true {
                let held = |row: &CharacterRecord| -> i64 {
                    row.state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|r| r[1] == 3033)
                        .map(|r| r[2].as_i64().unwrap())
                        .sum()
                };
                assert_eq!(held(&selected_before), 23);
                assert_eq!(held(&expected_selected), 23);
                assert_eq!(held(&physical_before), 0);
                assert_eq!(held(&expected), 0);
                positive += 1;
            }
            let mut example = None;
            let mut matched = false;
            'clock: for now in case["Now"].as_i64().unwrap()..=case["ClockAfter"].as_i64().unwrap()
            {
                for wear in CombatEntropy::legal_outcomes() {
                    seed(&mut db, &account, case);
                    let initial = state(&store, &account, case);
                    let old = initial.character.clone();
                    let old_revision = initial.snapshot.revision;
                    let mut events = Vec::new();
                    let result = execute_observed(
                        &store,
                        initial,
                        &ctx,
                        &OrdinaryObservedCombat { loot: &loot, wear },
                        || now,
                        |batch| {
                            events.push(observe(batch));
                            Ok(())
                        },
                    );

                    for event in &events {
                        if event.stage == OrdinaryStage::Ground38
                            && event.packets.iter().any(|p| p.class == 0 && p.opcode == 38)
                            && event.state.runtime.kills
                                != serde_json::from_value::<
                                    dof100_native_host::room_loading::RoomRuntime,
                                >(case["RuntimeBefore"].clone())
                                .unwrap()
                                .kills
                        {
                            assert_eq!(
                                event.physical.effective_experience().unwrap(),
                                old.effective_experience().unwrap()
                            );
                            assert_eq!(event.revision, old_revision);
                            assert_eq!(
                                event.state.runtime.room_kills,
                                serde_json::from_value::<
                                    dof100_native_host::room_loading::RoomRuntime,
                                >(case["RuntimeBefore"].clone())
                                .unwrap()
                                .room_kills
                            );
                        }
                    }
                    let packets = flatten(events);
                    let progress: AdventureProgress =
                        serde_json::from_value(case["AdventureAfter"]["Adventure"].clone())
                            .unwrap();
                    let same = !result.close_transport
                        && result.failure.is_none()
                        && result.caught.is_empty()
                        && result.state.character.state().unwrap()
                            == expected_selected.state().unwrap()
                        && row(&mut db, expected.id).state().unwrap() == expected.state().unwrap()
                        && result.state.runtime
                            == serde_json::from_value(case["RuntimeAfter"].clone()).unwrap()
                        && native_world::normalized(result.state.snapshot.globals.clone())
                            == native_world::normalized(case["AfterWorld"].clone())
                        && native_world::normalized(store.world_globals().unwrap())
                            == native_world::normalized(case["AfterWorld"].clone())
                        && result.state.adventure.progress == progress
                        && result.state.adventure.challenges
                            == STANDARD
                                .decode(case["AdventureAfter"]["Challenge1763"].as_str().unwrap())
                                .unwrap()
                        && result.state.adventure.last_mastery_experience
                            == case["AdventureAfter"]["LastMasteryExperience"]
                                .as_u64()
                                .unwrap()
                        && u64::from(result.state.adventure.mastery_level)
                            == case["AdventureAfter"]["ChallengeMasteryLevel"]
                                .as_u64()
                                .unwrap()
                        && same_packets(&packets, &case["Frames"])
                        && mailbox(&mut db).unwrap_or(Value::Null) == case["MailboxAfter"]
                        && revision(&mut db) == case["AfterRevision"].as_i64().unwrap();
                    if example.is_none() {
                        example = Some(
                            json!({"role":result.state.character,"runtime":result.state.runtime,"world":result.state.snapshot.globals,"revision":result.state.snapshot.revision,"failure":result.failure.map(|e|format!("{:?}/{:?}",e.stage,e.error)),"caught":result.caught.iter().map(|e|format!("{:?}/{:?}",e.stage,e.error)).collect::<Vec<_>>(),"packets":packets.iter().map(|p|json!([p.class,p.opcode,p.body])).collect::<Vec<_>>()}),
                        );
                    }
                    if same {
                        if packets.iter().any(|p| p.class == 0 && p.opcode == 38)
                            && old.effective_experience().unwrap()
                                != expected.effective_experience().unwrap()
                        {
                            early += 1;
                        }
                        if packets
                            .iter()
                            .any(|p| p.class == 0 && p.opcode == 14 && p.body.first() == Some(&1))
                        {
                            wear_commits += 1;
                        }
                        matched = true;
                        break 'clock;
                    }
                }
            }
            assert!(
                matched,
                "ordinary service real SQL Source {} expected-role={} world={} revision={} frames={} candidate={example:?}",
                case["Name"],
                case["PhysicalAfterRow"],
                case["AfterWorld"],
                case["AfterRevision"],
                case["Frames"]
            );
            count += 1;
        }
    }
    assert_eq!(count, 24);
    assert_eq!((stale, positive), (4, 16));
    assert!(early >= 3);
    println!(
        "NATIVE_ORDINARY3_SELECTED_AUTHORITY_TRANSACTION_PASS cases={count} stale-wallet={stale} positive3033={positive} N38-before-XP={early} wear-commits={wear_commits} source-revisions=exact full-wire=true logical-selected-physical-SQL=separate"
    );
}

#[test]
#[ignore = "actual original C43 stale wallet rejection and positive logical view with no preceding C39 refresh; Actions only"]
fn actual_csharp_ordinary_three_pickup_stale_selected_rejection_keeps_socket_and_assets() {
    let source = source();
    let cases = source["Game"]["OrdinaryThreePickupSelectedBoundaries"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 7);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let metadata = &source["Game"]["OrdinaryThreeCombat"];
    let store = store();
    let mut db = sql();
    let mut count = 0;
    let mut early = 0;
    let mut wear_commits = 0;
    let (mut stale, mut positive, mut raw_only, mut zero_to_positive) = (0, 0, 0, 0);
    for family in cases {
        for case in family["Commands"].as_array().unwrap() {
            assert_eq!(case["PhysicalBeforeRow"], case["PhysicalAfterRow"]);
            assert_eq!(case["RuntimeBefore"], case["RuntimeAfter"]);
            assert_eq!(case["RawMatchesCurrent"], false);
            assert_eq!(case["BeforeRevision"], case["AfterRevision"]);
            assert!(
                case["Frames"].as_array().unwrap().iter().any(|frame| {
                    let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                    frame[0] == 1
                        && u16::from_le_bytes([frame[1], frame[2]]) == 43
                        && frame[dof100_wire::SERVER_HEADER_LENGTH..] == [0, 22, 0]
                }),
                "source stale Selected must actually reject the asset commit"
            );
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let ctx = context(case, metadata, &body);
            let loot: Vec<LootItem> = serde_json::from_value(case["ObservedLoot"].clone()).unwrap();
            let expected_selected: CharacterRecord =
                serde_json::from_value(case["SelectedAfter"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let selected_before: CharacterRecord =
                serde_json::from_value(case["SelectedBefore"].clone()).unwrap();
            let physical_before: CharacterRecord =
                serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
            if case["RawOnly"] == true {
                let current: CharacterRecord =
                    serde_json::from_value(case["CurrentBeforeRow"].clone()).unwrap();
                assert_eq!(current.state().unwrap(), selected_before.state().unwrap());
                assert_ne!(current.state_json, selected_before.state_json);
                raw_only += 1;
            }
            if case["ZeroToPositivePool"] == true {
                let current: CharacterRecord =
                    serde_json::from_value(case["CurrentBeforeRow"].clone()).unwrap();
                assert_eq!(physical_before.state_json, selected_before.state_json);
                assert_ne!(
                    current.state().unwrap()["inventory"],
                    selected_before.state().unwrap()["inventory"]
                );
                assert!(
                    current.state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|r| r[1] == 3033 && r[2] == 23)
                );
                zero_to_positive += 1;
            }
            if case["Kind"] == "gold-first" && case["StaleSelectedSetup"] == true {
                assert_ne!(
                    selected_before.state().unwrap()["gold"],
                    physical_before.state().unwrap()["gold"]
                );
                stale += 1;
            }
            if case["PositiveFixedPoolSetup"] == true {
                let held = |row: &CharacterRecord| -> i64 {
                    row.state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|r| r[1] == 3033)
                        .map(|r| r[2].as_i64().unwrap())
                        .sum()
                };
                assert_eq!(held(&selected_before), 23);
                assert_eq!(held(&expected_selected), 23);
                assert_eq!(held(&physical_before), 0);
                assert_eq!(held(&expected), 0);
                positive += 1;
            }
            let mut example = None;
            let mut matched = false;
            'clock: for now in case["Now"].as_i64().unwrap()..=case["ClockAfter"].as_i64().unwrap()
            {
                for wear in CombatEntropy::legal_outcomes() {
                    seed(&mut db, &account, case);
                    let initial = state(&store, &account, case);
                    let old = initial.character.clone();
                    let old_revision = initial.snapshot.revision;
                    let mut events = Vec::new();
                    let result = execute_observed(
                        &store,
                        initial,
                        &ctx,
                        &OrdinaryObservedCombat { loot: &loot, wear },
                        || now,
                        |batch| {
                            events.push(observe(batch));
                            Ok(())
                        },
                    );

                    for event in &events {
                        if event.stage == OrdinaryStage::Ground38
                            && event.packets.iter().any(|p| p.class == 0 && p.opcode == 38)
                            && event.state.runtime.kills
                                != serde_json::from_value::<
                                    dof100_native_host::room_loading::RoomRuntime,
                                >(case["RuntimeBefore"].clone())
                                .unwrap()
                                .kills
                        {
                            assert_eq!(
                                event.physical.effective_experience().unwrap(),
                                old.effective_experience().unwrap()
                            );
                            assert_eq!(event.revision, old_revision);
                            assert_eq!(
                                event.state.runtime.room_kills,
                                serde_json::from_value::<
                                    dof100_native_host::room_loading::RoomRuntime,
                                >(case["RuntimeBefore"].clone())
                                .unwrap()
                                .room_kills
                            );
                        }
                    }
                    let packets = flatten(events);
                    let progress: AdventureProgress =
                        serde_json::from_value(case["AdventureAfter"]["Adventure"].clone())
                            .unwrap();
                    let same = !result.close_transport
                        && result.failure.is_none()
                        && result.caught.is_empty()
                        && result.state.character.state().unwrap()
                            == expected_selected.state().unwrap()
                        && row(&mut db, expected.id).state().unwrap() == expected.state().unwrap()
                        && result.state.runtime
                            == serde_json::from_value(case["RuntimeAfter"].clone()).unwrap()
                        && native_world::normalized(result.state.snapshot.globals.clone())
                            == native_world::normalized(case["AfterWorld"].clone())
                        && native_world::normalized(store.world_globals().unwrap())
                            == native_world::normalized(case["AfterWorld"].clone())
                        && result.state.adventure.progress == progress
                        && result.state.adventure.challenges
                            == STANDARD
                                .decode(case["AdventureAfter"]["Challenge1763"].as_str().unwrap())
                                .unwrap()
                        && result.state.adventure.last_mastery_experience
                            == case["AdventureAfter"]["LastMasteryExperience"]
                                .as_u64()
                                .unwrap()
                        && u64::from(result.state.adventure.mastery_level)
                            == case["AdventureAfter"]["ChallengeMasteryLevel"]
                                .as_u64()
                                .unwrap()
                        && same_packets(&packets, &case["Frames"])
                        && mailbox(&mut db).unwrap_or(Value::Null) == case["MailboxAfter"]
                        && revision(&mut db) == case["AfterRevision"].as_i64().unwrap();
                    if example.is_none() {
                        example = Some(
                            json!({"role":result.state.character,"runtime":result.state.runtime,"world":result.state.snapshot.globals,"revision":result.state.snapshot.revision,"failure":result.failure.map(|e|format!("{:?}/{:?}",e.stage,e.error)),"caught":result.caught.iter().map(|e|format!("{:?}/{:?}",e.stage,e.error)).collect::<Vec<_>>(),"packets":packets.iter().map(|p|json!([p.class,p.opcode,p.body])).collect::<Vec<_>>()}),
                        );
                    }
                    if same {
                        if packets.iter().any(|p| p.class == 0 && p.opcode == 38)
                            && old.effective_experience().unwrap()
                                != expected.effective_experience().unwrap()
                        {
                            early += 1;
                        }
                        if packets
                            .iter()
                            .any(|p| p.class == 0 && p.opcode == 14 && p.body.first() == Some(&1))
                        {
                            wear_commits += 1;
                        }
                        matched = true;
                        break 'clock;
                    }
                }
            }
            assert!(
                matched,
                "ordinary service real SQL Source {} expected-role={} world={} revision={} frames={} candidate={example:?}",
                case["Name"],
                case["PhysicalAfterRow"],
                case["AfterWorld"],
                case["AfterRevision"],
                case["Frames"]
            );
            count += 1;
        }
    }
    assert_eq!(count, 14);
    assert_eq!((stale, positive), (4, 4));
    assert_eq!((raw_only, zero_to_positive), (4, 2));
    assert_eq!(early, 0);
    println!(
        "NATIVE_ORDINARY3_PICKUP_SELECTED_TRANSACTION_PASS cases={count} stale-wallet={stale} positive3033={positive} raw-only={raw_only} zero-to-positive={zero_to_positive} N38-before-XP={early} wear-commits={wear_commits} source-revisions=exact full-wire=true logical-selected-physical-SQL=separate"
    );
}

#[test]
#[ignore = "actual original C39 stream IOException before XP, after XP and after independent durability save; Actions only"]
fn actual_csharp_ordinary_three_original_transport_failures_keep_each_prior_save() {
    let source = source();
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = source["Game"]["OrdinaryThreePublishFailures"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 6);
    let metadata = &source["Game"]["OrdinaryThreeCombat"];
    let store = store();
    let mut db = sql();
    for case in cases {
        assert_eq!(case["Failure"], "System.IO.IOException");
        assert_eq!(case["DispatchAborted"], true);
        assert_eq!(case["SocketContinuation"], false);
        assert_eq!(case["FailedWriteAttempts"], 1);
        let failed = case["FailedPublishOpcode"].as_u64().unwrap() as u16;
        let writes =
            case["AfterRevision"].as_i64().unwrap() - case["BeforeRevision"].as_i64().unwrap();
        assert_eq!(
            writes,
            match failed {
                38 => 0,
                37 => 1,
                14 => 2,
                _ => panic!("original write boundary"),
            }
        );
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let ctx = context(case, metadata, &body);
        let loot: Vec<LootItem> = serde_json::from_value(case["ObservedLoot"].clone()).unwrap();
        let selected: CharacterRecord =
            serde_json::from_value(case["SelectedAfter"].clone()).unwrap();
        let physical: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        let mut matched = false;
        let mut sample = None;
        'clock: for now in case["Now"].as_i64().unwrap()..=case["ClockAfter"].as_i64().unwrap() {
            for wear in CombatEntropy::legal_outcomes() {
                seed(&mut db, &account, case);
                let initial = state(&store, &account, case);
                let mut frames = Vec::new();
                let mut rejected = 0;
                let result = execute_observed(
                    &store,
                    initial,
                    &ctx,
                    &OrdinaryObservedCombat { loot: &loot, wear },
                    || now,
                    |event| {
                        if event
                            .packets
                            .iter()
                            .any(|p| p.class == 0 && p.opcode == failed)
                        {
                            let mut db = sql();
                            assert_eq!(revision(&mut db), case["AfterRevision"].as_i64().unwrap());
                            rejected += 1;
                            return Err(StoreError::Unavailable);
                        }
                        frames.extend(event.packets);
                        Ok(())
                    },
                );
                let same = result.close_transport
                    && rejected == 1
                    && result.failure.is_some()
                    && result.state.character.state().unwrap() == selected.state().unwrap()
                    && row(&mut db, physical.id).state().unwrap() == physical.state().unwrap()
                    && result.state.runtime
                        == serde_json::from_value(case["RuntimeAfter"].clone()).unwrap()
                    && native_world::normalized(result.state.snapshot.globals.clone())
                        == native_world::normalized(case["AfterWorld"].clone())
                    && native_world::normalized(store.world_globals().unwrap())
                        == native_world::normalized(case["AfterWorld"].clone())
                    && result.state.adventure.progress
                        == serde_json::from_value::<AdventureProgress>(
                            case["AdventureAfter"]["Adventure"].clone(),
                        )
                        .unwrap()
                    && result.state.adventure.challenges
                        == STANDARD
                            .decode(case["AdventureAfter"]["Challenge1763"].as_str().unwrap())
                            .unwrap()
                    && result.state.adventure.last_mastery_experience
                        == case["AdventureAfter"]["LastMasteryExperience"]
                            .as_u64()
                            .unwrap()
                    && revision(&mut db) == case["AfterRevision"].as_i64().unwrap()
                    && mailbox(&mut db).unwrap_or(Value::Null) == case["MailboxAfter"]
                    && same_packets(&frames, &case["Frames"]);
                if sample.is_none() {
                    sample = Some(
                        json!({"selected":result.state.character,"runtime":result.state.runtime,"world":result.state.snapshot.globals,"revision":revision(&mut db),"packets":frames.iter().map(|p|json!([p.class,p.opcode,p.body])).collect::<Vec<_>>(),"failure":result.failure.map(|f|format!("{:?}/{:?}",f.stage,f.error))}),
                    );
                }
                if same {
                    matched = true;
                    break 'clock;
                }
            }
        }
        assert!(
            matched,
            "original C39 stream failure {} expected-selected={} runtime={} world={} packets={} sample={sample:?}",
            case["Name"],
            case["SelectedAfter"],
            case["RuntimeAfter"],
            case["AfterWorld"],
            case["Frames"]
        );
    }
    println!(
        "NATIVE_ORDINARY3_PUBLISH_TRANSACTION_PASS cases={} original-stream=IOException N38-zero-write=true N37-one-write=true N14-two-independent-writes=true no-common-suffix=true",
        cases.len()
    );
}

#[test]
#[ignore = "actual original earned C43 receipt returns current authority and rejects missing current receipt without another grant; Actions only"]
fn actual_csharp_ordinary_three_existing_receipt_resolves_current_row_without_new_grant() {
    let source = source();
    let cases = source["Game"]["OrdinaryThreeReceipt"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 9);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let metadata = &source["Game"]["OrdinaryThreeCombat"];
    let store = store();
    let mut db = sql();
    let mut count = 0;
    let mut early = 0;
    let mut wear_commits = 0;
    let mut journey_writes = 0;
    let mut item_deltas = 0;
    let (mut skipped_hud, mut forced_hud) = (0, 0);
    let (mut stale, mut positive) = (0, 0);
    for family in cases {
        for case in family["Commands"].as_array().unwrap() {
            assert_eq!(case["InitialReceiptEarnedByOriginalC43"], true);
            assert_eq!(
                case["RestoredUnpickedGroundInput"],
                case["AdventureOpcodeGuard"] != true
            );
            assert_eq!(case["PhysicalBeforeRow"], case["PhysicalAfterRow"]);
            assert_eq!(case["BeforeRevision"], case["AfterRevision"]);
            let document_writes = case["AfterDocumentRevision"].as_i64().unwrap()
                - case["BeforeDocumentRevision"].as_i64().unwrap();
            assert!(matches!(document_writes, 0 | 1));
            journey_writes += document_writes;
            if case["CurrentReceiptPresent"] == true
                && !case["VisibleDeltaBefore"].as_array().unwrap().is_empty()
            {
                assert_eq!(case["VisibleDeltaBefore"].as_array().unwrap().len(), 1);
                assert!(case["Frames"].as_array().unwrap().iter().any(|frame| {
                    let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                    frame[0] == 0 && u16::from_le_bytes([frame[1], frame[2]]) == 14
                }));
                item_deltas += 1;
            }
            if case["CurrentReceiptPresent"] == true && case["ReceiptLookupExpected"] == true {
                assert_eq!(case["SelectedAfter"], case["CurrentBeforeRow"]);
            } else {
                assert_eq!(case["SelectedAfter"], case["SelectedBefore"]);
                assert_eq!(case["RuntimeBefore"], case["RuntimeAfter"]);
            }
            if case["AdventureOpcodeGuard"] == true {
                let popups = case["Frames"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|frame| {
                        let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                        frame[0] == 0 && u16::from_le_bytes([frame[1], frame[2]]) == 1765
                    })
                    .count();
                assert_eq!(case["SelectedBefore"], case["SelectedAfter"]);
                if case["Opcode"] == 43 {
                    assert_eq!(popups, 0);
                    assert_eq!(
                        case["AdventureBefore"]["Challenge1763"],
                        case["AdventureAfter"]["Challenge1763"]
                    );
                    skipped_hud += 1;
                } else {
                    assert_eq!(case["Opcode"], 39);
                    assert!(popups > 0);
                    assert_ne!(
                        case["AdventureBefore"]["Challenge1763"],
                        case["AdventureAfter"]["Challenge1763"]
                    );
                    forced_hud += 1;
                }
            }
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let ctx = context(case, metadata, &body);
            let loot: Vec<LootItem> = serde_json::from_value(case["ObservedLoot"].clone()).unwrap();
            let expected_selected: CharacterRecord =
                serde_json::from_value(case["SelectedAfter"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let selected_before: CharacterRecord =
                serde_json::from_value(case["SelectedBefore"].clone()).unwrap();
            let physical_before: CharacterRecord =
                serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
            if case["Kind"] == "first" && case["StaleSelectedSetup"] == true {
                assert_ne!(
                    selected_before.state().unwrap()["gold"],
                    physical_before.state().unwrap()["gold"]
                );
                stale += 1;
            }
            if case["PositiveFixedPoolSetup"] == true {
                let held = |row: &CharacterRecord| -> i64 {
                    row.state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .filter(|r| r[1] == 3033)
                        .map(|r| r[2].as_i64().unwrap())
                        .sum()
                };
                assert_eq!(held(&selected_before), 23);
                assert_eq!(held(&expected_selected), 23);
                assert_eq!(held(&physical_before), 0);
                assert_eq!(held(&expected), 0);
                positive += 1;
            }
            let mut example = None;
            let mut matched = false;
            'clock: for now in case["Now"].as_i64().unwrap()..=case["ClockAfter"].as_i64().unwrap()
            {
                for wear in CombatEntropy::legal_outcomes() {
                    seed(&mut db, &account, case);
                    let initial = state(&store, &account, case);
                    if case["AdventureOpcodeGuard"] == true {
                        let post = dof100_native_host::ordinary3_network::after_core(
                            &initial.snapshot,
                            &initial.character,
                            &dof100_native_host::ordinary3_network::OrdinaryNetworkContext {
                                before: &initial.character,
                                runtime: &initial.runtime,
                                cache: &initial.adventure,
                                mailbox: (!case["MailboxBefore"].is_null())
                                    .then_some(&case["MailboxBefore"]),
                                current_owner: true,
                                opcode: ctx.opcode,
                                now,
                                guild: (0, 0),
                                core_mastery_experience: None,
                                arad_refresh_at: ctx.arad_refresh_at,
                            },
                        )
                        .unwrap();
                        let core_packets = if ctx.opcode == 39 { 1 } else { 3 };
                        let expected_suffix = Value::Array(
                            case["Frames"].as_array().unwrap()[core_packets..].to_vec(),
                        );
                        assert!(same_packets(&post.packets, &expected_suffix));
                        assert_eq!(
                            post.cache.challenges,
                            STANDARD
                                .decode(case["AdventureAfter"]["Challenge1763"].as_str().unwrap())
                                .unwrap()
                        );
                        assert_eq!(
                            native_world::normalized(post.globals),
                            native_world::normalized(case["AfterWorld"].clone())
                        );
                    }
                    let old = initial.character.clone();
                    let old_revision = initial.snapshot.revision;
                    let mut events = Vec::new();
                    let result = execute_observed(
                        &store,
                        initial,
                        &ctx,
                        &OrdinaryObservedCombat { loot: &loot, wear },
                        || now,
                        |batch| {
                            events.push(observe(batch));
                            Ok(())
                        },
                    );

                    for event in &events {
                        if event.stage == OrdinaryStage::Ground38
                            && event.packets.iter().any(|p| p.class == 0 && p.opcode == 38)
                            && event.state.runtime.kills
                                != serde_json::from_value::<
                                    dof100_native_host::room_loading::RoomRuntime,
                                >(case["RuntimeBefore"].clone())
                                .unwrap()
                                .kills
                        {
                            assert_eq!(
                                event.physical.effective_experience().unwrap(),
                                old.effective_experience().unwrap()
                            );
                            assert_eq!(event.revision, old_revision);
                            assert_eq!(
                                event.state.runtime.room_kills,
                                serde_json::from_value::<
                                    dof100_native_host::room_loading::RoomRuntime,
                                >(case["RuntimeBefore"].clone())
                                .unwrap()
                                .room_kills
                            );
                        }
                    }
                    let packets = flatten(events);
                    let progress: AdventureProgress =
                        serde_json::from_value(case["AdventureAfter"]["Adventure"].clone())
                            .unwrap();
                    let same = !result.close_transport
                        && result.failure.is_none()
                        && result.caught.is_empty()
                        && result.state.character.state().unwrap()
                            == expected_selected.state().unwrap()
                        && row(&mut db, expected.id).state().unwrap() == expected.state().unwrap()
                        && result.state.runtime
                            == serde_json::from_value(case["RuntimeAfter"].clone()).unwrap()
                        && native_world::normalized(result.state.snapshot.globals.clone())
                            == native_world::normalized(case["AfterWorld"].clone())
                        && native_world::normalized(store.world_globals().unwrap())
                            == native_world::normalized(case["AfterWorld"].clone())
                        && result.state.adventure.progress == progress
                        && result.state.adventure.challenges
                            == STANDARD
                                .decode(case["AdventureAfter"]["Challenge1763"].as_str().unwrap())
                                .unwrap()
                        && result.state.adventure.last_mastery_experience
                            == case["AdventureAfter"]["LastMasteryExperience"]
                                .as_u64()
                                .unwrap()
                        && u64::from(result.state.adventure.mastery_level)
                            == case["AdventureAfter"]["ChallengeMasteryLevel"]
                                .as_u64()
                                .unwrap()
                        && same_packets(&packets, &case["Frames"])
                        && mailbox(&mut db).unwrap_or(Value::Null) == case["MailboxAfter"]
                        && document_revision(&mut db)
                            == case["AfterDocumentRevision"].as_i64().unwrap()
                        && result.state.journey_shown
                            == (!case["ShownAfter"].is_null()).then(|| {
                                serde_json::from_value::<dof100_native_host::journey::JourneyView>(
                                    case["ShownAfter"].clone(),
                                )
                                .unwrap()
                            })
                        && revision(&mut db) == case["AfterRevision"].as_i64().unwrap();
                    if example.is_none() {
                        example = Some(
                            json!({"role":result.state.character,"runtime":result.state.runtime,"world":result.state.snapshot.globals,"revision":result.state.snapshot.revision,"failure":result.failure.map(|e|format!("{:?}/{:?}",e.stage,e.error)),"caught":result.caught.iter().map(|e|format!("{:?}/{:?}",e.stage,e.error)).collect::<Vec<_>>(),"packets":packets.iter().map(|p|json!([p.class,p.opcode,p.body])).collect::<Vec<_>>()}),
                        );
                    }
                    if same {
                        if packets.iter().any(|p| p.class == 0 && p.opcode == 38)
                            && old.effective_experience().unwrap()
                                != expected.effective_experience().unwrap()
                        {
                            early += 1;
                        }
                        if packets
                            .iter()
                            .any(|p| p.class == 0 && p.opcode == 14 && p.body.first() == Some(&1))
                        {
                            wear_commits += 1;
                        }
                        matched = true;
                        break 'clock;
                    }
                }
            }
            assert!(
                matched,
                "ordinary service real SQL Source {} expected-role={} world={} revision={} frames={} candidate={example:?}",
                case["Name"],
                case["PhysicalAfterRow"],
                case["AfterWorld"],
                case["AfterRevision"],
                case["Frames"]
            );
            count += 1;
        }
    }
    assert_eq!(count, 18);
    assert_eq!(journey_writes, 1);
    assert_eq!(item_deltas, 2);
    assert_eq!((skipped_hud, forced_hud), (1, 1));
    assert_eq!((stale, positive), (0, 0));
    assert_eq!(early, 0);
    println!(
        "NATIVE_ORDINARY3_RECEIPT_TRANSACTION_PASS cases={count} stale-wallet={stale} positive3033={positive} N38-before-XP={early} wear-commits={wear_commits} source-revisions=exact full-wire=true logical-selected-physical-SQL=separate"
    );
}
