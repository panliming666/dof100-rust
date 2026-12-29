use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
        StoreError,
    },
    town_movement::{
        self, ResumeAuthority, TownMovementContext, TownMovementRuntime, resume, room_exit,
    },
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;

fn source() -> Value {
    let path = std::env::var("CSHARP_ROOM_EXIT_JSON").unwrap();
    let bytes = std::fs::read(path).unwrap();
    assert!(bytes.len() <= 16_777_216);
    let value: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        value["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(value["Cases"].as_array().unwrap().len(), 23);
    value
}

fn database() -> String {
    let database = std::env::var("RUST_ROOM_EXIT_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_room_exit_rust_")
            .is_some_and(|suffix| {
                !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
            })
    );
    database
}

fn seed(sql: &mut Conn, case: &Value) -> NativeAccountSnapshot {
    sql.query_drop("DROP TRIGGER IF EXISTS room_exit_world_fault")
        .unwrap();
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let before = &case["Before"];
    let accounts: Vec<AccountRecord> = serde_json::from_value(before["Accounts"].clone()).unwrap();
    let characters: Vec<CharacterRecord> =
        serde_json::from_value(before["Characters"].clone()).unwrap();
    for (ordinal, account) in accounts.iter().enumerate() {
        sql.exec_drop(
            "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",
            params! {"id"=>&account.id,"ordinal"=>ordinal,"row"=>serde_json::to_string(account).unwrap()},
        ).unwrap();
    }
    for (ordinal, row) in characters.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",
            params! {"id"=>row.id,"owner"=>&row.account_id,"slot"=>row.slot,"name"=>&row.name,"ordinal"=>ordinal,"row"=>serde_json::to_string(row).unwrap()}).unwrap();
    }
    let revision = before["Revision"].as_i64().unwrap();
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>revision,"globals"=>before["Globals"].to_string()},
    )
    .unwrap();
    NativeAccountSnapshot {
        revision,
        globals: before["Globals"].clone(),
        account: accounts
            .into_iter()
            .find(|account| account.id == case["Owner"].as_str().unwrap())
            .unwrap(),
        characters,
    }
}

fn same_row(actual: &CharacterRecord, expected: &CharacterRecord) {
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    let mut expected = expected.clone();
    expected.state_json = actual.state_json.clone();
    assert_eq!(actual, &expected);
}

#[test]
#[ignore = "actual C# C1418 dispatch and isolated MySQL; GitHub Actions only"]
fn actual_csharp_room_exit_save_and_publication_boundaries() {
    let source = source();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database(),
        "cn100_audit",
        password.clone(),
    )
    .unwrap();
    let store = NativeMysqlStore::initialize_empty(config).unwrap();
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database()))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    let mut writes = 0;
    sql.query_drop("CREATE TABLE room_exit_trigger_hits(singleton TINYINT PRIMARY KEY,hits INT NOT NULL) ENGINE=MEMORY").unwrap();
    sql.query_drop("INSERT INTO room_exit_trigger_hits VALUES(1,0)")
        .unwrap();
    let mut sends = 0;
    let mut storage_failures = 0;
    let mut source_writes = 0;
    let mut legacy_writes = 0;
    let mut public_writes = 0;
    let mut public_cases = 0;
    for (case_index, case) in source["Cases"].as_array().unwrap().iter().enumerate() {
        let snapshot = seed(&mut sql, case);
        let selected: Option<CharacterRecord> =
            serde_json::from_value(case["SelectedBefore"].clone()).unwrap();
        let runtime: TownMovementRuntime =
            serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
        let authority = ResumeAuthority {
            catalog: resume::TownResumeCatalog::pinned().unwrap(),
            policy: resume::Policy {
                channel_type: case["ChannelType"].as_u64().unwrap().try_into().unwrap(),
                special_run_kind: case["SpecialRunKind"].as_i64().unwrap().try_into().unwrap(),
                blade_restricted: case["BladeRestricted"].as_bool().unwrap(),
            },
        };
        let current_owner = case["CurrentOwner"].as_bool().unwrap();
        let now = case["Now"].as_i64().unwrap();
        let context = TownMovementContext {
            current_owner,
            now,
            tick: case["Tick"].as_i64().unwrap(),
            runtime: &runtime,
        };
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let plan = room_exit::plan(selected.as_ref(), &body, &context, authority).unwrap();
        let state = resume::State {
            snapshot,
            selected,
            runtime: resume::Runtime {
                phase: runtime.location.phase.clone(),
                position: resume::Position {
                    town: runtime.location.town,
                    area: runtime.location.area,
                    x: runtime.location.x,
                    y: runtime.location.y,
                    dir: runtime.location.dir,
                },
                in_login_room: runtime.in_login_room,
                seria_entry_town: runtime.seria_entry_town,
            },
        };
        let mut published = Vec::new();
        let failure = case["FailAfter"].as_i64().unwrap();
        sql.query_drop("UPDATE room_exit_trigger_hits SET hits=0 WHERE singleton=1")
            .unwrap();
        if case["SaveFault"] == true {
            sql.query_drop("CREATE TRIGGER room_exit_world_fault BEFORE UPDATE ON cn100_world FOR EACH ROW BEGIN UPDATE room_exit_trigger_hits SET hits=hits+1 WHERE singleton=1; SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='CI room exit save failure'; END").unwrap();
        }
        let execution = town_movement::execute_with_resume(
            &store,
            authority,
            state,
            plan,
            current_owner,
            now,
            |packet, _, state| {
                if published.len() as i64 == failure {
                    return Err("injected source send failure");
                }
                if packet.opcode == 1418 && packet.body.first() == Some(&1) && published.len() == 2
                {
                    assert_eq!(
                        state.snapshot.revision,
                        case["After"]["Revision"].as_i64().unwrap(),
                        "ACK follows save: {}",
                        case["Name"]
                    );
                }
                published.push((packet.class, packet.opcode, packet.body.clone()));
                Ok(())
            },
        )
        .unwrap();
        sql.query_drop("DROP TRIGGER IF EXISTS room_exit_world_fault")
            .unwrap();
        let frames = case["Frames"].as_array().unwrap();
        let public_archive = case["PublicArchive"] == true;
        assert_eq!(public_archive, case_index >= 17);
        public_cases += usize::from(public_archive);
        let source_delta = case["After"]["Revision"].as_i64().unwrap()
            - case["Before"]["Revision"].as_i64().unwrap();
        assert!((0..=1).contains(&source_delta));
        source_writes += usize::from(source_delta == 1);
        let source_trigger_hits = case["TriggerHits"].as_i64().unwrap();
        assert!((0..=1).contains(&source_trigger_hits));
        let trigger_hits: i64 = sql
            .query_first("SELECT hits FROM room_exit_trigger_hits WHERE singleton=1")
            .unwrap()
            .unwrap();
        assert_eq!(
            trigger_hits, source_trigger_hits,
            "actual save attempt: {}",
            case["Name"]
        );
        let storage_error = match execution.storage_error {
            None => "none",
            Some(StoreError::Unavailable) => "unavailable",
            Some(StoreError::RevisionConflict) => "conflict",
            Some(StoreError::CommitOutcomeUnknown) => "unknown-commit",
            Some(_) => "other",
        };
        println!(
            "ROOM_EXIT_CHECK case={case_index} frames={} source_sql_delta={} source_error={} injected_fault={} storage_error={storage_error}",
            frames.len(),
            case["After"]["Revision"].as_i64().unwrap()
                - case["Before"]["Revision"].as_i64().unwrap(),
            !case["Error"].is_null(),
            case["SaveFault"] == true,
        );
        assert_eq!(published.len(), frames.len(), "{}", case["Name"]);
        for ((class, opcode, body), frame) in published.iter().zip(frames) {
            let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
            assert_eq!(
                (*class, *opcode, body.as_slice()),
                (
                    frame[0],
                    u16::from_le_bytes([frame[1], frame[2]]),
                    &frame[16..]
                ),
                "{}",
                case["Name"]
            );
        }
        assert_eq!(execution.packets_written, frames.len());
        assert_eq!(
            serde_json::to_value(&execution.runtime).unwrap(),
            case["AfterRuntime"],
            "{}",
            case["Name"]
        );
        assert_eq!(
            execution.publish_error.is_some(),
            failure >= 0,
            "{}",
            case["Name"]
        );
        assert_eq!(
            execution.storage_error.is_some(),
            !case["Error"].is_null() && failure < 0,
            "{}",
            case["Name"]
        );
        if source_trigger_hits == 1 {
            assert!(public_archive && case["SaveFault"] == true);
            assert_eq!(source_delta, 0);
            assert!(case["Error"].is_null());
            assert_eq!(
                execution.remember_outcome,
                Some(resume::RememberOutcome::WriteConflict)
            );
            storage_failures += 1;
        }
        let expected_selected: Option<CharacterRecord> =
            serde_json::from_value(case["SelectedAfter"].clone()).unwrap();
        match (&execution.state.selected, &expected_selected) {
            (Some(actual), Some(expected)) => same_row(actual, expected),
            (None, None) => {}
            _ => panic!("selected shape: {}", case["Name"]),
        }
        let (revision, raw): (i64, String) = sql
            .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
            .unwrap()
            .unwrap();
        assert_eq!(
            revision,
            case["After"]["Revision"].as_i64().unwrap(),
            "{}",
            case["Name"]
        );
        assert_eq!(
            serde_json::from_str::<Value>(&raw).unwrap(),
            case["After"]["Globals"],
            "{}",
            case["Name"]
        );
        let physical: Vec<String> = sql
            .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
            .unwrap();
        let expected: Vec<CharacterRecord> =
            serde_json::from_value(case["After"]["Characters"].clone()).unwrap();
        assert_eq!(physical.len(), expected.len());
        for (actual, expected) in physical.iter().zip(&expected) {
            same_row(
                &serde_json::from_str::<CharacterRecord>(actual).unwrap(),
                expected,
            );
        }
        writes += usize::from(revision > case["Before"]["Revision"].as_i64().unwrap());
        if public_archive {
            public_writes += usize::from(source_delta == 1);
        } else {
            legacy_writes += usize::from(source_delta == 1);
        }
        sends += usize::from(failure >= 0);
    }
    assert_eq!(writes, source_writes);
    assert_eq!(legacy_writes, 0);
    assert_eq!(public_cases, 6);
    assert_eq!(public_writes, 2);
    assert_eq!(sends, 6);
    assert_eq!(storage_failures, 1);
    println!(
        "NATIVE_ROOM_EXIT_SOURCE_SQL_PASS cases=23 legacy=17 public=6 commits=2 send-failures=6 storage-failures=1 replay=true stale-cas=true"
    );
}
