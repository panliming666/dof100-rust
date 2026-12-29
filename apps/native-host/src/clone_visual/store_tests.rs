use crate::{
    avatar_moves,
    selection_session::fixed_view_revision,
    selection_switch::source_selected_runtime,
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;

fn same_row(actual: &CharacterRecord, source: &Value, label: &str) {
    let source: CharacterRecord = serde_json::from_value(source.clone()).unwrap();
    assert_eq!(
        actual.state().unwrap(),
        source.state().unwrap(),
        "{label} state"
    );
    let mut actual = actual.clone();
    actual.state_json = source.state_json.clone();
    assert_eq!(actual, source, "{label} all metadata");
}
fn install(sql: &mut Conn, source: &Value) {
    for table in ["cn100_characters", "cn100_accounts", "cn100_documents"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (index, account) in source["Accounts"].as_array().unwrap().iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,password_salt,password_hash,snapshot_json) VALUES(:id,:ordinal,:salt,:hash,:snapshot)",params!{
            "id"=>account["Id"].as_str().unwrap(),"ordinal"=>index as i32,"salt"=>account["PasswordSalt"].as_str().unwrap(),"hash"=>account["PasswordHash"].as_str().unwrap(),"snapshot"=>account.to_string(),
        }).unwrap();
    }
    for (index, row) in source["Rows"].as_array().unwrap().iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,ordinal_value,account_id,slot_value,character_name,snapshot_json) VALUES(:id,:ordinal,:owner,:slot,:name,:snapshot)",params!{
            "id"=>row["Id"].as_u64().unwrap(),"ordinal"=>index as i32,"owner"=>row["AccountId"].as_str().unwrap(),"slot"=>row["Slot"].as_u64().unwrap(),"name"=>row["Name"].as_str().unwrap(),"snapshot"=>row.to_string(),
        }).unwrap();
    }
    for document in source["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{
            "key"=>document["Key"].as_str().unwrap(),"revision"=>document["Revision"].as_i64().unwrap(),"payload"=>document["Payload"].to_string(),
        }).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{
        "revision"=>source["Revision"].as_i64().unwrap(),"globals"=>source["Globals"].to_string(),
    }).unwrap();
}
fn checkpoint(sql: &mut Conn, store: &NativeMysqlStore, owner: &str, source: &Value) {
    let snapshot = store.account_snapshot(owner).unwrap();
    assert_eq!(snapshot.revision, source["Revision"].as_i64().unwrap());
    assert_eq!(
        snapshot.globals, source["Globals"],
        "complete durable world"
    );
    assert_eq!(
        snapshot.characters.len(),
        source["Rows"].as_array().unwrap().len()
    );
    for (actual, expected) in snapshot
        .characters
        .iter()
        .zip(source["Rows"].as_array().unwrap())
    {
        same_row(actual, expected, "durable role");
    }
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value")
        .unwrap();
    let accounts: Vec<Value> = accounts
        .iter()
        .map(|raw| serde_json::from_str(raw).unwrap())
        .collect();
    assert_eq!(accounts, source["Accounts"].as_array().unwrap().to_vec());
    let docs: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let docs: Vec<Value> = docs.into_iter().map(|(key, revision, raw)| serde_json::json!({"Key":key,"Revision":revision,"Payload":serde_json::from_str::<Value>(&raw).unwrap()})).collect();
    assert_eq!(docs, source["Documents"].as_array().unwrap().to_vec());
}

#[test]
#[ignore = "actual fd72 C19 original source, isolated MySQL and complete core packets"]
fn actual_fd72_clone_visual_wear_sql_and_core_packets_match_source() {
    let bytes = std::fs::read(std::env::var("CSHARP_CLONE_VISUAL_STORE_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 67_108_864);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(source["SourceCommit"], super::SOURCE);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 31);
    let database = std::env::var("RUST_CLONE_VISUAL_TEST_DATABASE").unwrap();
    assert!(database.strip_prefix("dnf100_clonefd72_rust_").is_some_and(
        |suffix| !suffix.is_empty() && suffix.bytes().all(|byte| byte.is_ascii_digit())
    ));
    let user = std::env::var("RUST_CLONE_VISUAL_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    assert!(user.strip_prefix("cn100_audit_").is_some_and(
        |suffix| suffix.len() == 12 && suffix.bytes().all(|byte| byte.is_ascii_hexdigit())
    ));
    assert!(password.len() == 48 && password.bytes().all(|byte| byte.is_ascii_hexdigit()));
    let owner = source["Owner"].as_str().unwrap();
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = NativeMysqlStore::initialize_empty(config).unwrap();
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
    let mut saved = 0;
    let mut frames = 0;
    for case in cases {
        println!("CLONE_VISUAL_CASE {}", case["Name"].as_str().unwrap());
        install(&mut sql, &case["Before"]);
        checkpoint(&mut sql, &store, owner, &case["Before"]);
        let snapshot = store.account_snapshot(owner).unwrap();
        let expected: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
        let physical = snapshot
            .characters
            .iter()
            .find(|row| row.id == expected.id)
            .unwrap();
        let selected = source_selected_runtime(&snapshot, physical).unwrap();
        same_row(
            &selected,
            &case["Selected"],
            "source-proven current positive selected view",
        );
        let token = fixed_view_revision(&snapshot, owner).unwrap();
        assert_eq!(token, case["FixedRevision"].as_i64());
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        if case["Fault"] == true {
            sql.query_drop("CREATE TRIGGER clone_visual_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated clone visual failure'").unwrap();
        }
        let result = avatar_moves::execute(
            &store,
            Some(&selected),
            avatar_moves::parse(&body).unwrap(),
            avatar_moves::Context {
                current: true,
                phase: "Town",
                now: case["Now"].as_i64().unwrap(),
                fixed_revision: token,
                guild: (0, 0),
            },
        )
        .unwrap();
        if case["Fault"] == true {
            sql.query_drop("DROP TRIGGER clone_visual_fault").unwrap();
        }
        assert_eq!(
            result.prepared.is_some(),
            case["Saved"].as_bool().unwrap(),
            "save {}",
            case["Name"]
        );
        saved += usize::from(result.prepared.is_some());
        let expected_frames = case["Frames"].as_array().unwrap();
        assert_eq!(
            result.packets.len(),
            expected_frames.len(),
            "all core packets {}",
            case["Name"]
        );
        for (actual, expected) in result.packets.iter().zip(expected_frames) {
            let expected = STANDARD.decode(expected.as_str().unwrap()).unwrap();
            assert_eq!(
                expected.len(),
                u32::from_le_bytes(expected[3..7].try_into().unwrap()) as usize
            );
            assert_eq!(actual.class, expected[0]);
            assert_eq!(
                actual.opcode,
                u16::from_le_bytes(expected[1..3].try_into().unwrap())
            );
            assert!(!actual.compressed);
            assert_eq!(
                actual.body,
                expected[16..],
                "complete packet {} op{}",
                case["Name"],
                actual.opcode
            );
            frames += 1;
        }
        checkpoint(&mut sql, &store, owner, &case["After"]);
    }
    assert_eq!(saved, 26);
    assert_eq!(frames, 135);
    println!("NATIVE_CLONE_VISUAL_FD72_SQL_PASS commands=31 saved=26 frames=135");
}
