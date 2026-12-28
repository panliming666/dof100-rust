use crate::{
    pet_bead::{self, Context as BeadContext, Request as BeadRequest},
    pet_food_moves::{self, Context as FoodContext, Request as FoodRequest},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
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
#[ignore = "actual pinned C# fixed ordinary bead and existing pet food movement, native SQL only on dedicated Actions MySQL"]
fn actual_csharp_ordinary_pet_items_sql() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("ORDINARY_PET_ITEMS_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    let db = std::env::var("RUST_ORDINARY_PET_ITEMS_DATABASE").unwrap();
    assert!(
        db.strip_prefix("dnf100_ordinary_pet_items_rust_")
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
    let owner = std::env::var("ORDINARY_PET_ITEMS_TEST_OWNER").unwrap();
    let mut bead_commits = 0;
    let mut food_commits = 0;
    for step in source["Steps"].as_array().unwrap() {
        let name = step["Name"].as_str().unwrap();
        eprintln!("ordinary pet items stage: {name}");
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
        let fault = step["SqlFault"].as_bool().unwrap();
        let kind = step["Kind"].as_str().unwrap();
        let trigger = if kind == "Bead" {
            "pet_bead_ordinary_fault"
        } else {
            "pet_food_ordinary_fault"
        };
        if fault {
            sql.query_drop(format!("CREATE TRIGGER {trigger} BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated ordinary pet items failure'")).unwrap();
        }
        let (saved, packets): (bool, Vec<EntryPacket>) = if kind == "Bead" {
            let context = BeadContext {
                current_owner: true,
                phase: "Town",
                now_ms: now * 1000,
                guild: (0, 0),
            };
            let request = BeadRequest {
                source: step["Material"].as_i64().unwrap() as i32,
                list: step["List"].as_u64().unwrap() as u8,
                target: step["Target"].as_u64().unwrap() as u16,
                context: step["Context"].as_u64().unwrap() as u32,
            };
            let outcome =
                pet_bead::execute_request(&store, Some(selected), request, &context).unwrap();
            let accepted = outcome.prepared.is_some();
            let mut packets = Vec::new();
            pet_bead::publish(outcome, &context, |packet| {
                packets.push(packet);
                Ok::<_, StoreError>(())
            })
            .unwrap();
            (accepted, packets)
        } else {
            let request = FoodRequest {
                source: step["Source"].as_u64().unwrap() as u16,
                first: step["First"].as_u64().unwrap() as u32,
                target: step["Target"].as_u64().unwrap() as u16,
                second: step["Second"].as_u64().unwrap() as u32,
                count: step["Count"].as_u64().unwrap() as u32,
            };
            let result = pet_food_moves::execute(
                &store,
                Some(&runtime),
                request,
                FoodContext {
                    current: true,
                    phase: "Town",
                    now,
                    fixed_revision: revised,
                    guild: (0, 0),
                },
            )
            .unwrap();
            (result.prepared.is_some(), result.packets)
        };
        if fault {
            sql.query_drop(format!("DROP TRIGGER {trigger}")).unwrap();
        }
        assert_eq!(
            saved,
            step["Saved"].as_bool().unwrap(),
            "{name}: transaction"
        );
        let actual = packets
            .iter()
            .map(|p| (p.class, p.opcode))
            .collect::<Vec<_>>();
        if saved {
            let fields: &[(usize, &str)] = if kind == "Bead" {
                assert_eq!(
                    actual,
                    [
                        (0, 14),
                        (0, 105),
                        (0, 13),
                        (0, 13),
                        (0, 14),
                        (1, 272),
                        (0, 2)
                    ],
                    "{name}: publication order"
                );
                bead_commits += 1;
                &[
                    (0, "Delta"),
                    (1, "Details"),
                    (2, "Bag"),
                    (3, "Worn"),
                    (4, "Weapon"),
                    (5, "Ack"),
                ]
            } else {
                assert_eq!(
                    actual,
                    [
                        (1, 19),
                        (0, 105),
                        (0, 13),
                        (0, 13),
                        (0, 14),
                        (0, 13),
                        (0, 2),
                        (0, 2)
                    ],
                    "{name}: publication order"
                );
                assert_eq!(packets[5].body, [47, 0, 0]);
                food_commits += 1;
                &[
                    (0, "Ack"),
                    (1, "Details"),
                    (2, "Bag"),
                    (3, "Worn"),
                    (4, "Weapon"),
                ]
            };
            for &(index, key) in fields {
                let expect = STANDARD.decode(step[key].as_str().unwrap()).unwrap();
                assert_eq!(
                    packets[index].body, expect,
                    "{name}: actual source projection {key}"
                );
            }
        } else if kind == "Bead" {
            assert_eq!(actual, [(1, 272)]);
            assert_eq!(packets[0].body, [0, 20, 0]);
        } else {
            assert_eq!(actual, [(1, 19)]);
            assert_eq!(&packets[0].body[..3], [0, 2, 0]);
        }
        compare(&mut sql, &step["After"], name);
    }
    compare(&mut sql, &source["Final"], "final");
    assert_eq!(bead_commits, 2);
    assert_eq!(food_commits, 9);
    assert_eq!(source["Steps"].as_array().unwrap().len(), 23);
    eprintln!("NATIVE_ORDINARY_PET_ITEMS_SQL_PASS steps=23 commits=11 bead=2 food=9");
}
