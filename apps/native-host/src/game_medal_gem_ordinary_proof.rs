use crate::{
    medal_gem_ordinary::{self, Context, Request},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use base64::{Engine, engine::general_purpose::STANDARD};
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
#[ignore = "actual pinned source guardian pearl and native SQL in isolated MySQL; Actions only"]
fn actual_csharp_medal_gem_ordinary_sql() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("MEDAL_GEM_ORDINARY_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let metadata = medal_gem_ordinary::metadata().unwrap();
    assert_eq!(source["Medals"], metadata["Medals"]);
    assert_eq!(source["Gems"], metadata["Gems"]);
    let db = std::env::var("RUST_MEDAL_GEM_ORDINARY_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_medal_gem_ordinary_rust_")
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
    let mut commits = 0;
    let owner = std::env::var("MEDAL_GEM_ORDINARY_TEST_OWNER").unwrap();
    for step in source["Steps"].as_array().unwrap() {
        let name = step["Name"].as_str().unwrap();
        eprintln!("ordinary medal gem stage: {name}");
        compare(&mut sql, &step["Before"], name);
        let snapshot = store.account_snapshot(&owner).unwrap();
        let selected = snapshot
            .characters
            .iter()
            .find(|v| i64::from(v.slot) == step["Role"].as_i64().unwrap())
            .unwrap();
        let runtime =
            crate::selection_switch::source_selected_runtime(&snapshot, selected).unwrap();
        let revised = crate::selection_session::fixed_view_revision(&snapshot, &owner).unwrap();
        let request = Request {
            medal: step["Medal"].as_u64().unwrap() as u32,
            material: step["Material"].as_u64().unwrap() as u16,
            gem: step["Gem"].as_u64().unwrap() as u32,
            socket: step["Socket"].as_u64().unwrap() as u8,
        };
        let fault = step["SqlFault"].as_bool().unwrap();
        if fault {
            sql.query_drop("CREATE TRIGGER medal_gem_ordinary_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated ordinary guardian pearl transaction failure'").unwrap();
        }
        let result = medal_gem_ordinary::execute(
            &store,
            Some(&runtime),
            request,
            Context {
                current: true,
                phase: "Town",
                now,
                fixed_revision: revised,
                guild: (0, 0),
            },
        )
        .unwrap();
        if fault {
            sql.query_drop("DROP TRIGGER medal_gem_ordinary_fault")
                .unwrap();
        }
        let saved = step["Saved"].as_bool().unwrap();
        assert_eq!(
            result.prepared.is_some(),
            saved,
            "{name}: transactional status"
        );
        let actual = result
            .packets
            .iter()
            .map(|p| (p.class, p.opcode))
            .collect::<Vec<_>>();
        if saved {
            assert_eq!(
                actual,
                [(0, 13), (0, 14), (0, 2), (1, 823), (0, 488), (0, 488)],
                "{name}: source publication order"
            );
            for (index, key) in [(0, "BagPacket"), (1, "WornPacket")] {
                let want = STANDARD.decode(step[key].as_str().unwrap()).unwrap();
                assert_eq!(
                    result.packets[index].body, want,
                    "{name}: actual update projection {key}"
                );
            }
            assert_eq!(result.packets[3].body, [1]);
            commits += 1;
        } else {
            assert_eq!(actual, [(1, 823), (0, 488), (0, 488)]);
            assert_eq!(result.packets[0].body, [0, 1, 0]);
        }
        compare(&mut sql, &step["After"], name);
    }
    compare(&mut sql, &source["Final"], "final");
    assert_eq!(commits, 4);
    assert_eq!(source["Steps"].as_array().unwrap().len(), 13);
    eprintln!("NATIVE_MEDAL_GEM_ORDINARY_SQL_PASS steps=13 commits=4 medals=47 gems=52");
}
