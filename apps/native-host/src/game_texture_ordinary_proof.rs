use crate::{
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
    texture_ordinary::{self, Context},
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
#[ignore = "actual pinned C# ordinary old texture conversion, native SQL only on dedicated Actions MySQL"]
fn actual_csharp_texture_ordinary_sql() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("TEXTURE_ORDINARY_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let db = std::env::var("RUST_TEXTURE_ORDINARY_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_texture_ordinary_rust_")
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
    let owner = std::env::var("TEXTURE_ORDINARY_TEST_OWNER").unwrap();

    assert_eq!(source["Metadata"], json!(texture_ordinary::metadata()));
    let mut commits = 0;
    for step in source["Steps"].as_array().unwrap() {
        let name = step["Name"].as_str().unwrap();
        eprintln!("texture conversion stage: {name}");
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
            sql.query_drop("CREATE TRIGGER texture_ordinary_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated ordinary texture failure'").unwrap();
        }
        let outcome = texture_ordinary::execute(
            &store,
            Some(&runtime),
            texture_ordinary::Request {
                slot: step["Slot"].as_i64().unwrap() as i32,
                texture: step["Texture"].as_u64().unwrap() as u8,
            },
            Context {
                current: true,
                ordinary_town: true,
                now,
                fixed_revision,
            },
        )
        .unwrap();
        if fault {
            sql.query_drop("DROP TRIGGER texture_ordinary_fault")
                .unwrap();
        }
        let saved = step["Saved"].as_bool().unwrap();
        assert_eq!(saved, outcome.prepared.is_some(), "{name}: saved");
        let packets = outcome.packets;
        assert_eq!((packets[0].class, packets[0].opcode), (1, 1538));
        let mut at = 1;
        let msg = if saved {
            commits += 1;
            assert_eq!(packets[0].body, [1]);
            for raw in step["Delta"].as_array().unwrap() {
                assert_eq!(
                    (packets[at].class, packets[at].opcode),
                    (0, 14),
                    "{name}: delta type"
                );
                assert_eq!(
                    packets[at].body,
                    STANDARD.decode(raw.as_str().unwrap()).unwrap(),
                    "{name}: actual source delta"
                );
                at += 1;
            }
            assert_eq!((packets[at].class, packets[at].opcode), (0, 14));
            assert_eq!(
                packets[at].body,
                STANDARD.decode(step["Gold"].as_str().unwrap()).unwrap(),
                "{name}: source gold"
            );
            at += 1;
            if let Some(raw) = step["Switch"].as_str() {
                assert_eq!((packets[at].class, packets[at].opcode), (0, 1361));
                assert_eq!(
                    packets[at].body,
                    STANDARD.decode(raw).unwrap(),
                    "{name}: source registration"
                );
                at += 1;
            }
            let texture = step["Texture"].as_u64().unwrap() as usize;
            format!(
                "已转换为{}，装备仍在原格。消耗50万金币、传说灵魂 ×1、{} ×80。",
                ["布甲", "皮甲", "轻甲", "重甲", "板甲"][texture],
                ["高级布片", "上等皮革", "上等碎骨", "特级砥石", "钢铁片"][texture]
            )
        } else {
            assert_eq!(packets[0].body, [0, 19, 0], "{name}: reject");
            format!("{} 未扣除费用。", step["Reason"].as_str().unwrap())
        };
        assert_eq!(packets.len(), at + 2, "{name}: response count");
        for (i, short) in [false, true].into_iter().enumerate() {
            assert_eq!((packets[at + i].class, packets[at + i].opcode), (0, 488));
            assert_eq!(
                packets[at + i].body,
                crate::town_entry::activity_body(&msg, short).unwrap(),
                "{name}: outcome"
            );
        }
        compare(&mut sql, &step["After"], name);
    }
    compare(&mut sql, &source["Final"], "reload");
    assert_eq!(commits, 5);
    assert_eq!(source["Commits"], commits);
    println!(
        "NATIVE_TEXTURE_ORDINARY_SQL_PASS steps={} commits={} rows=700",
        source["Steps"].as_array().unwrap().len(),
        commits
    );
}
