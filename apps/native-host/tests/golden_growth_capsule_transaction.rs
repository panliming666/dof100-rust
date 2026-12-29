use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    adventure_session::{AdventureProgress, AdventureSession},
    golden_growth_capsule::{self as capsule, Context},
    ordinary3_session::OrdinarySessionState,
    room_loading::RoomRuntime,
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore, StoreError,
    },
    town_entry::EntryPacket,
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::{io::Read, sync::Barrier};

fn bytes(v: &Value) -> Vec<u8> {
    STANDARD.decode(v.as_str().unwrap()).unwrap()
}
fn source() -> Value {
    let raw = std::fs::read(std::env::var("CSHARP_GOLDEN_CAPSULE_SOURCE_JSON").unwrap()).unwrap();
    assert!(raw.len() <= 536_870_912);
    let data: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        data["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(data["Cases"].as_array().unwrap().len(), 20);
    assert_eq!(data["Awards"].as_array().unwrap().len(), 5);
    assert_eq!(data["Storage"].as_array().unwrap().len(), 3);
    data
}
fn install(sql: &mut Conn, before: &Value) {
    for table in ["cn100_characters", "cn100_accounts", "cn100_documents"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, raw) in before["Accounts"].as_array().unwrap().iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)",params!{"id"=>raw["Id"].as_str().unwrap(),"ordinal"=>ordinal,"json"=>raw.to_string()}).unwrap();
    }
    for (ordinal, raw) in before["Rows"].as_array().unwrap().iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",params!{"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal,"json"=>raw.to_string()}).unwrap();
    }
    for raw in before["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:rev,:value)",params!{"key"=>raw["Key"].as_str().unwrap(),"rev"=>raw["Revision"].as_i64().unwrap(),"value"=>raw["Payload"].to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:value WHERE singleton=1",params!{"rev"=>before["Revision"].as_i64().unwrap(),"value"=>before["Globals"].to_string()}).unwrap();
}
fn checkpoint(sql: &mut Conn, expected: &Value) {
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    assert_eq!(
        revision,
        expected["Revision"].as_i64().unwrap(),
        "independent original SaveFile count"
    );
    assert_eq!(
        serde_json::from_str::<Value>(&globals).unwrap(),
        expected["Globals"],
        "entire world"
    );
    for (table, key) in [("cn100_accounts", "Accounts"), ("cn100_characters", "Rows")] {
        let actual: Vec<String> = sql
            .query(format!(
                "SELECT snapshot_json FROM {table} ORDER BY ordinal_value"
            ))
            .unwrap();
        let actual: Vec<Value> = actual
            .iter()
            .map(|s| serde_json::from_str(s).unwrap())
            .collect();
        assert_eq!(
            &actual,
            expected[key].as_array().unwrap(),
            "all physical rows and raw StateJson, including siblings"
        );
    }
    let actual: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let expected = expected["Documents"].as_array().unwrap();
    assert_eq!(actual.len(), expected.len());
    for ((key, rev, value), expected) in actual.iter().zip(expected) {
        assert_eq!(key, expected["Key"].as_str().unwrap());
        assert_eq!(*rev, expected["Revision"].as_i64().unwrap());
        assert_eq!(
            serde_json::from_str::<Value>(value).unwrap(),
            expected["Payload"]
        );
    }
}
fn cache(state: &OrdinarySessionState, expected: &Value) {
    let row: CharacterRecord = serde_json::from_value(expected["Selected"].clone()).unwrap();
    assert_eq!(state.character, row, "current selected logical raw/header");
    assert_eq!(
        state.adventure.owner,
        expected["AdventureOwner"].as_u64().unwrap() as u16
    );
    assert_eq!(
        state.adventure.day,
        expected["AdventureDay"].as_i64().unwrap() as i32
    );
    assert_eq!(
        serde_json::to_value(&state.adventure.progress).unwrap(),
        expected["Adventure"]
    );
    assert_eq!(
        state.adventure.last_mastery_experience,
        expected["LastMasteryExperience"].as_u64().unwrap()
    );
    assert_eq!(
        state.adventure.mastery_level,
        expected["ChallengeMasteryLevel"].as_u64().unwrap() as u32
    );
    assert_eq!(
        state.adventure.last_challenge_state,
        expected["LastChallengeState"].as_str().unwrap_or("")
    );
    assert_eq!(
        state.adventure.challenge_award_pending,
        expected["ChallengeAwardPending"].as_bool().unwrap()
    );
    assert_eq!(
        state.adventure.challenges,
        bytes(&expected["Challenge1763"])
    );
}
fn frame(packet: &EntryPacket, expected: &Value) {
    let expected = bytes(expected);
    assert_eq!(packet.class, expected[0]);
    assert_eq!(
        packet.opcode,
        u16::from_le_bytes(expected[1..3].try_into().unwrap())
    );
    if packet.compressed {
        assert_eq!(packet.opcode, 342);
        let mut a = vec![];
        let mut b = vec![];
        flate2::read::ZlibDecoder::new(packet.body.as_slice())
            .read_to_end(&mut a)
            .unwrap();
        flate2::read::ZlibDecoder::new(&expected[16..])
            .read_to_end(&mut b)
            .unwrap();
        assert_eq!(a, b, "complete task bitmap");
    } else {
        assert_eq!(packet.body, expected[16..], "complete body");
    }
}
fn initial(snapshot: NativeAccountSnapshot, case: &Value) -> OrdinarySessionState {
    let view = &case["SessionBefore"];
    OrdinarySessionState {
        snapshot,
        character: serde_json::from_value(view["Selected"].clone()).unwrap(),
        runtime: RoomRuntime {
            phase: "Town".into(),
            town: 38,
            area: 1,
            ..RoomRuntime::default()
        },
        adventure: AdventureSession {
            owner: view["AdventureOwner"].as_u64().unwrap() as u16,
            day: view["AdventureDay"].as_i64().unwrap() as i32,
            progress: serde_json::from_value::<AdventureProgress>(view["Adventure"].clone())
                .unwrap(),
            challenges: bytes(&view["Challenge1763"]),
            mastery_level: view["ChallengeMasteryLevel"].as_u64().unwrap() as u32,
            last_mastery_experience: view["LastMasteryExperience"].as_u64().unwrap(),
            challenge_award_pending: view["ChallengeAwardPending"].as_bool().unwrap(),
            last_challenge_state: view["LastChallengeState"].as_str().unwrap_or("").to_owned(),
        },
        auction: None,
        journey_shown: None,
    }
}
#[test]
#[ignore = "fd72 actual core20 versus isolated physical SQL and lazy packet/cache checkpoints"]
fn actual_fd72_golden_capsule_sql_and_every_publication_boundary() {
    let source = source();
    let database = std::env::var("RUST_GOLDEN_CAPSULE_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_golden_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_GOLDEN_CAPSULE_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(user.starts_with("cn100_audit_") && password.len() == 48);
    let store = NativeMysqlStore::initialize_empty(
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &user,
            password.clone(),
        )
        .unwrap(),
    )
    .unwrap();
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    let mut count = 0;
    for case in source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .chain(source["Awards"].as_array().unwrap())
        .chain(source["Storage"].as_array().unwrap())
    {
        println!("GOLDEN_CAPSULE_SQL_CASE {}", case["Name"].as_str().unwrap());
        install(&mut sql, &case["Before"]);
        let snapshot = store
            .account_snapshot(case["Owner"].as_str().unwrap())
            .unwrap();
        let mut state = initial(snapshot, case);
        cache(&state, &case["SessionBefore"]);
        let now = case["Now"].as_i64().unwrap();
        let context = Context {
            current_owner: true,
            phase: "Town",
            town: 38,
            area: 1,
            fixed_revision: case["SessionBefore"]["SelectedFixedRevision"].as_i64(),
        };
        if let Some(table) = case["FaultTable"].as_str() {
            assert!(matches!(table, "cn100_world" | "cn100_characters"));
            let revision = case["FaultRevision"].as_i64();
            let condition = revision
                .map(|rev| format!("IF OLD.revision={rev} THEN "))
                .unwrap_or_default();
            let end = if revision.is_some() { " END IF;" } else { "" };
            sql.query_drop(format!("CREATE TRIGGER golden_capsule_guard BEFORE UPDATE ON {table} FOR EACH ROW BEGIN {condition}SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='fixture';{end} END")).unwrap();
        }
        let result = capsule::execute(
            &store,
            &state.character,
            &bytes(&case["Body"]),
            &context,
            || Ok(now),
        )
        .unwrap()
        .unwrap();
        if let Some(saved) = result.prepared.as_ref() {
            state.snapshot = saved.snapshot.clone();
            state.character = dof100_native_host::selection_switch::source_selected_runtime(
                &state.snapshot,
                &saved.character,
            )
            .unwrap();
        } else {
            assert!(matches!(
                case["Name"].as_str().unwrap(),
                "save-role" | "save-world"
            ));
        }
        let fault = case["FaultOpcode"].as_u64();
        let mut emitted = 0;
        let mut transport_failed = false;
        let mut fault_attempts = 0;
        let trace = case["Trace"].as_array().unwrap();
        let mut emit =
            |state: &OrdinarySessionState, packet: Option<EntryPacket>| -> Result<(), StoreError> {
                let Some(packet) = packet else {
                    return Ok(());
                };
                if fault == Some(u64::from(packet.opcode)) {
                    fault_attempts += 1;
                    if fault_attempts == case["FaultOccurrence"].as_u64().unwrap() {
                        transport_failed = true;
                        return Err(StoreError::Unavailable);
                    }
                }
                let expected = &trace[emitted];
                frame(&packet, &expected["Frame"]);
                checkpoint(&mut sql, &expected["State"]["Checkpoint"]);
                cache(state, &expected["State"]["Session"]);
                emitted += 1;
                Ok(())
            };
        let prefix = capsule::publish_before_adventure::<StoreError>(
            &result,
            || Ok(now),
            |packet| emit(&state, Some(packet)),
        );
        let completed = match prefix {
            Ok(true) => capsule::adventure::publish(
                &store,
                &mut state,
                (0, 0),
                case["SessionBefore"]["BackpackInitSent"].as_bool().unwrap(),
                || Ok(now),
                &mut emit,
            ),
            Ok(false) => Ok(false),
            Err(error) => Err(error),
        };
        if !case["FaultTable"].is_null() {
            sql.query_drop("DROP TRIGGER golden_capsule_guard").unwrap();
        }
        assert_eq!(
            completed.is_err(),
            !case["Error"].is_null(),
            "original throwing versus swallowed final actor write"
        );
        assert_eq!(transport_failed, case["TransportFailed"].as_bool().unwrap());
        assert_eq!(emitted, trace.len(), "entire retained prefix");
        checkpoint(&mut sql, &case["After"]);
        cache(&state, &case["SessionAfter"]);
        count += emitted;
    }
    let case = source["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|case| case["Name"] == "positive-fixed-pool")
        .unwrap();
    install(&mut sql, &case["Before"]);
    let row: CharacterRecord =
        serde_json::from_value(case["SessionBefore"]["Selected"].clone()).unwrap();
    let gate = Barrier::new(2);
    let winners = std::thread::scope(|scope| {
        let mut threads = vec![];
        for _ in 0..2 {
            let row = &row;
            let gate = &gate;
            let store = &store;
            threads.push(scope.spawn(move || {
                let context = Context {
                    current_owner: true,
                    phase: "Town",
                    town: 38,
                    area: 1,
                    fixed_revision: case["SessionBefore"]["SelectedFixedRevision"].as_i64(),
                };
                let body = bytes(&case["Body"]);
                let now = case["Now"].as_i64().unwrap();
                gate.wait();
                capsule::execute(store, row, &body, &context, || Ok(now))
                    .unwrap()
                    .unwrap()
                    .prepared
                    .is_some()
            }));
        }
        threads
            .into_iter()
            .filter_map(|thread| thread.join().unwrap().then_some(()))
            .count()
    });
    assert_eq!(
        winners, 1,
        "one original-role credential can commit the consumption once"
    );
    checkpoint(&mut sql, &case["Trace"][0]["State"]["Checkpoint"]);
    println!(
        "NATIVE_GOLDEN_CAPSULE_SQL_PASS cases=28 original=20 awards=5 storage=3 frames={count} roleRace=1"
    );
}
