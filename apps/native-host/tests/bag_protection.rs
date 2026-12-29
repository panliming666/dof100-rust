use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    bag_protection::{self, Publication, Scope},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

fn source() -> Value {
    let bytes = std::fs::read(std::env::var("CSHARP_BAG_PROTECTION_JSON").unwrap()).unwrap();
    assert!(bytes.len() <= 67_108_864);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["Cases"].as_array().unwrap().len(), 15);
    source
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn snapshot(value: &Value) -> Value {
    serde_json::from_str(value.as_str().unwrap()).unwrap()
}
fn database(variable: &str, prefix: &str) -> (Arc<NativeMysqlStore>, Conn) {
    let name = std::env::var(variable).unwrap();
    assert!(
        name.strip_prefix(prefix)
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let user = std::env::var("RUST_BAG_PROTECTION_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_audit_")
            .is_some_and(|v| v.len() == 12 && v.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let store = NativeMysqlStore::initialize_empty(
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &name,
            &user,
            password.clone(),
        )
        .unwrap(),
    )
    .unwrap();
    let sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(name))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    (Arc::new(store), sql)
}
fn seed(sql: &mut Conn, input: &Value) {
    let input = snapshot(input);
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, raw) in input["Accounts"].as_array().unwrap().iter().enumerate() {
        let record: AccountRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:row)",params!{"id"=>&record.id,"ordinal"=>ordinal,"row"=>raw.as_str().unwrap()}).unwrap();
    }
    for (ordinal, raw) in input["Characters"].as_array().unwrap().iter().enumerate() {
        let record: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>record.id,"owner"=>&record.account_id,"slot"=>record.slot,"name"=>&record.name,"ordinal"=>ordinal,"row"=>raw.as_str().unwrap()}).unwrap();
    }
    for raw in input["Documents"].as_array().unwrap() {
        let parts: Vec<_> = raw.as_str().unwrap().splitn(3, ':').collect();
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>parts[0],"revision"=>parts[1].parse::<i64>().unwrap(),"payload"=>parts[2]}).unwrap();
    }
    let (revision, globals) = input["World"][0].as_str().unwrap().split_once(':').unwrap();
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>revision.parse::<i64>().unwrap(),"globals"=>globals},
    )
    .unwrap();
}
fn same_row(actual: &CharacterRecord, expected: &CharacterRecord) {
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    assert_eq!(
        actual.state_json, expected.state_json,
        "exact physical and selected source raw strings"
    );
    let mut actual = actual.clone();
    let mut expected = expected.clone();
    actual.state_json.clear();
    expected.state_json.clear();
    assert_eq!(actual, expected);
}
fn physical(sql: &mut Conn) -> Value {
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let world: Vec<String> = sql
        .query("SELECT CONCAT(revision,':',globals_json) FROM cn100_world")
        .unwrap();
    let docs: Vec<String> = sql.query("SELECT CONCAT(document_key,':',revision,':',payload) FROM cn100_documents ORDER BY document_key").unwrap();
    serde_json::json!({"Accounts":accounts,"Characters":rows,"World":world,"Documents":docs})
}
fn check_physical(sql: &mut Conn, expected: &Value) {
    let expected = snapshot(expected);
    let actual = physical(sql);
    assert_eq!(actual["Accounts"], expected["Accounts"]);
    assert_eq!(actual["Documents"], expected["Documents"]);
    let rows = actual["Characters"].as_array().unwrap();
    let originals = expected["Characters"].as_array().unwrap();
    assert_eq!(rows.len(), originals.len());
    for (actual, expected) in rows.iter().zip(originals) {
        same_row(
            &serde_json::from_str(actual.as_str().unwrap()).unwrap(),
            &serde_json::from_str(expected.as_str().unwrap()).unwrap(),
        );
    }
    let (rev, raw) = actual["World"][0]
        .as_str()
        .unwrap()
        .split_once(':')
        .unwrap();
    let (original_rev, original) = expected["World"][0]
        .as_str()
        .unwrap()
        .split_once(':')
        .unwrap();
    assert_eq!(rev, original_rev);
    let observed: Value = serde_json::from_str(raw).unwrap();
    let original: Value = serde_json::from_str(original).unwrap();
    if observed != original {
        for key in observed
            .as_object()
            .unwrap()
            .keys()
            .chain(original.as_object().unwrap().keys())
            .collect::<std::collections::BTreeSet<_>>()
        {
            if observed.get(key) != original.get(key) {
                eprintln!("BAG_PROTECTION_WORLD_DIFF field={key}");
                if let (Some(a), Some(b)) = (
                    observed.get(key).and_then(Value::as_object),
                    original.get(key).and_then(Value::as_object),
                ) {
                    for (actor, record) in a {
                        if let (Some(a), Some(b)) =
                            (record.as_object(), b.get(actor).and_then(Value::as_object))
                        {
                            for field in a
                                .keys()
                                .chain(b.keys())
                                .collect::<std::collections::BTreeSet<_>>()
                            {
                                if a.get(field) != b.get(field) {
                                    let equivalent =
                                        a.get(field)
                                            .and_then(Value::as_str)
                                            .and_then(|v| serde_json::from_str::<Value>(v).ok())
                                            .zip(b.get(field).and_then(Value::as_str).and_then(
                                                |v| serde_json::from_str::<Value>(v).ok(),
                                            ))
                                            .is_some_and(|(a, b)| a == b);
                                    eprintln!(
                                        "BAG_PROTECTION_WORLD_DETAIL field={key}.{field} json-value-equivalent={equivalent}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(observed, original);
}

#[test]
#[ignore = "actual fd72 C4/C19-held armor and protection transactions; isolated MySQL"]
fn actual_fd72_bag_protection_sql() {
    let source = source();
    let (store, mut sql) = database(
        "RUST_BAG_PROTECTION_DATABASE",
        "dnf100_bag_protection_rust_",
    );
    let mut writes = 0;
    let mut rejected = 0;
    for (index, case) in source["Cases"].as_array().unwrap().iter().enumerate() {
        println!("FIXTURE_CHECKPOINT bag_protection_sql index={index}");
        seed(&mut sql, &case["Before"]);
        let selected = row(&case["SelectedBefore"]);
        let owner = selected.account_id.clone();
        let before = store.account_snapshot(&owner).unwrap();
        let raw = physical(&mut sql);
        let body = decode(&case["Body"]);
        let result = bag_protection::execute(
            &store,
            Scope {
                selected: Some(&selected),
                account: Some(&owner),
                current_player: true,
                phase: "Town",
                opcode: case["Opcode"].as_u64().unwrap() as u16,
                body: &body,
                now: case["Now"].as_i64().unwrap(),
                cached: Some(&before),
            },
        )
        .unwrap();
        assert_eq!(result.unsupported_item, None);
        assert_eq!(result.saved.is_some(), case["Write"] == true);
        writes += usize::from(result.saved.is_some());
        rejected += usize::from(case["Success"] == false);
        let mut selected = Some(selected);
        let mut cached = Some(before.clone());
        let mut roster = before.characters.clone();
        let mut authority = BTreeMap::new();
        let mut accepted = Vec::new();
        let mut packets = Vec::new();
        result
            .publish(
                Publication {
                    selected: &mut selected,
                    cached: &mut cached,
                    roster: &mut roster,
                    authority: &mut authority,
                    accepted: &mut accepted,
                },
                |packet| {
                    check_physical(&mut sql, &case["After"]);
                    packets.push(packet);
                    Ok(())
                },
            )
            .unwrap();
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(packets.len(), expected.len());
        for (actual, expected) in packets.iter().zip(expected) {
            let expected = decode(expected);
            assert_eq!(actual.class, expected[0]);
            assert_eq!(
                actual.opcode,
                u16::from_le_bytes(expected[1..3].try_into().unwrap())
            );
            assert_eq!(actual.body, &expected[16..]);
        }
        same_row(selected.as_ref().unwrap(), &row(&case["Selected"]));
        check_physical(&mut sql, &case["After"]);
        if case["Write"] == false {
            assert_eq!(physical(&mut sql), raw);
        }
    }
    assert_eq!((writes, rejected), (10, 3));
    println!(
        "\nNATIVE_BAG_PROTECTION_SQL_PASS cases=15 writes=10 rejected=3 original-held=true conserved=true"
    );
}

#[test]
#[ignore = "actual fd72 replay order and four source transport prefixes; no MySQL"]
fn actual_fd72_bag_protection_replay() {
    let source = source();
    let row = row(&source["Replay"]["Row"]);
    let expected = source["Replay"]["Frames"].as_array().unwrap();
    let mut packets = Vec::new();
    bag_protection::replay(&row.state_json, |packet| {
        packets.push(packet);
        Ok(())
    })
    .unwrap();
    assert_eq!(packets.len(), 4);
    for (actual, expected) in packets.iter().zip(expected) {
        let expected = decode(expected);
        assert_eq!(actual.class, expected[0]);
        assert_eq!(
            actual.opcode,
            u16::from_le_bytes(expected[1..3].try_into().unwrap())
        );
        assert_eq!(actual.body, &expected[16..]);
    }
    for fault in source["Replay"]["Faults"].as_array().unwrap() {
        let fail = fault["FailAt"].as_u64().unwrap() as usize;
        let mut count = 0;
        let result = bag_protection::replay(&row.state_json, |packet| {
            if count == fail {
                return Err(dof100_native_host::store::StoreError::Unavailable);
            }
            let frame = decode(&fault["Frames"][count]);
            assert_eq!(packet.body, &frame[16..]);
            count += 1;
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(count, fail);
    }
    println!(
        "\nNATIVE_BAG_PROTECTION_REPLAY_PASS frames=4 send-failures=4 order=source values=ignored"
    );
}
