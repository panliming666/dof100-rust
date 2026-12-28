use crate::{
    roger_ordinary::{self, Context},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_wire::Production25Request;
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn seed(sql: &mut Conn, snap: &Value) {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, raw) in snap["Accounts"].as_array().unwrap().iter().enumerate() {
        let a: AccountRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>a.id,"ordinal"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
    }
    for (ordinal, raw) in snap["Characters"].as_array().unwrap().iter().enumerate() {
        let c = row(raw);
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>c.id,"owner"=>&c.account_id,"slot"=>c.slot,"name"=>&c.name,"ordinal"=>ordinal as i32,"row"=>raw.to_string()}).unwrap();
    }
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",
        params! {"rev"=>snap["Revision"].as_i64().unwrap(),"globals"=>snap["Globals"].to_string()},
    )
    .unwrap();
}
fn compare(sql: &mut Conn, expected: &Value, tag: &str) {
    let roles: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value")
        .unwrap();
    let roles: Vec<Value> = roles
        .iter()
        .map(|r| serde_json::from_str(r).unwrap())
        .collect();
    let accounts: Vec<Value> = accounts
        .iter()
        .map(|r| serde_json::from_str(r).unwrap())
        .collect();
    for (got, exp) in roles.iter().zip(expected["Characters"].as_array().unwrap()) {
        let got = row(got);
        let exp = row(exp);
        assert_eq!(
            got.state().unwrap(),
            exp.state().unwrap(),
            "{tag}: character state values {} ",
            got.id
        );
        assert_eq!(got, exp, "{tag}: entire raw character StateJson {}", got.id);
    }
    assert_eq!(
        roles.len(),
        expected["Characters"].as_array().unwrap().len()
    );
    assert!(
        json!(accounts) == expected["Accounts"],
        "{tag}: accounts differ"
    );
    let (rev, raw): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    assert_eq!(
        rev,
        expected["Revision"].as_i64().unwrap(),
        "{tag}: world revision"
    );
    assert_eq!(
        serde_json::from_str::<Value>(&raw).unwrap(),
        expected["Globals"],
        "{tag}: globals"
    );
    assert_eq!(
        raw,
        expected["Globals"].to_string(),
        "{tag}: globals raw insertion order"
    );
}

#[test]
#[ignore = "actual pinned C# fixed ordinary material production, native SQL only on dedicated Actions MySQL"]
fn actual_csharp_roger_ordinary_sql() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("ROGER_ORDINARY_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let db = std::env::var("RUST_ROGER_ORDINARY_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_roger_ordinary_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let db_user = std::env::var("CN100_DB_USER").unwrap();
    assert!(
        db_user
            .strip_prefix("audit_")
            .is_some_and(|v| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    assert!(password.len() == 48 && password.bytes().all(|b| b.is_ascii_hexdigit()));
    let store = NativeMysqlStore::initialize_empty(
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &db,
            &db_user,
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
            .db_name(Some(db))
            .user(Some(db_user))
            .pass(Some(password)),
    )
    .unwrap();
    seed(&mut sql, &source["Initial"]);

    let now = source["Now"].as_i64().unwrap();
    let owner = std::env::var("ROGER_ORDINARY_TEST_OWNER").unwrap();

    assert_eq!(source["Metadata"], json!(roger_ordinary::metadata()));
    let mut commits = 0;
    for step in source["Steps"].as_array().unwrap() {
        let name = step["Name"].as_str().unwrap();
        eprintln!("roger production stage: {name}");
        compare(&mut sql, &step["Before"], name);
        let snapshot = store.account_snapshot(&owner).unwrap();
        let selected = snapshot
            .characters
            .iter()
            .find(|v| i64::from(v.slot) == step["Role"].as_i64().unwrap())
            .unwrap();
        let runtime =
            crate::selection_switch::source_selected_runtime(&snapshot, selected).unwrap();
        let fixed_revision =
            crate::selection_session::fixed_view_revision(&snapshot, &owner).unwrap();
        let fault = step["SqlFault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER roger_ordinary_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated ordinary material conversion failure'").unwrap();
        }
        let outcome = roger_ordinary::execute(
            &store,
            Some(&runtime),
            Production25Request {
                recipe: step["Recipe"].as_u64().unwrap() as u32,
                quantity: step["Quantity"].as_u64().unwrap() as u16,
            },
            Context {
                current: true,
                ordinary_town: true,
                town: step["Town"].as_u64().unwrap() as u32,
                area: step["Area"].as_u64().unwrap() as u32,
                now,
                fixed_revision,
                publish_quests: false,
            },
        )
        .unwrap();
        if fault {
            sql.query_drop("DROP TRIGGER roger_ordinary_fault").unwrap();
        }
        let saved = step["Saved"].as_bool().unwrap();
        assert_eq!(saved, outcome.prepared.is_some(), "{name}: saved");
        let packets = outcome.packets;
        assert_eq!(packets.len(), 3, "{name}: response count");
        assert_eq!((packets[0].class, packets[0].opcode), (1, 25));
        let msg = if saved {
            commits += 1;
            assert_eq!(
                packets[0].body,
                STANDARD.decode(step["Ack"].as_str().unwrap()).unwrap(),
                "{name}: source response"
            );
            format!(
                "材料生产完成，成品 ×{} 已放入材料栏。",
                step["Quantity"].as_u64().unwrap()
            )
        } else {
            assert_eq!(packets[0].body, [0, 1, 0], "{name}: failure response");
            format!("{}未扣材料或金币。", step["Reason"].as_str().unwrap())
        };
        for (i, short) in [false, true].into_iter().enumerate() {
            assert_eq!((packets[i + 1].class, packets[i + 1].opcode), (0, 488));
            assert_eq!(
                packets[i + 1].body,
                crate::town_entry::activity_body(&msg, short).unwrap(),
                "{name}: outcome"
            );
        }
        compare(&mut sql, &step["After"], name);
    }
    compare(&mut sql, &source["Final"], "reload");
    assert_eq!(commits, 35);
    assert_eq!(source["Commits"], commits);
    println!(
        "NATIVE_ROGER_ORDINARY_SQL_PASS steps={} commits={} recipes=31",
        source["Steps"].as_array().unwrap().len(),
        commits
    );
}
