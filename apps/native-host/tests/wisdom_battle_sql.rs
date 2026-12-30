include!("aurora_rules.rs");
#[path = "support/wisdom_runtime.rs"]
mod wisdom_runtime;
use dof100_native_host::{
    tutorial_combat::CombatEntropy,
    wisdom_pillar::{battle, session::State},
};

fn op(frame: &Value) -> u16 {
    let raw = decode(frame);
    u16::from_le_bytes(raw[1..3].try_into().unwrap())
}
#[test]
#[ignore = "fd72 actual paid Wisdom C39 full publication/SQL snapshots in an isolated database"]
fn actual_fd72_wisdom_kill_sql_and_source_publication_stages() {
    let path = std::env::var("CSHARP_WISDOM_FLOW_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let database = std::env::var("RUST_WISDOM_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_wisdom_rust_")
            .is_some_and(|s| s.len() == 23 && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_WISDOM_SQL_USER").unwrap();
    assert!(
        user.strip_prefix("cn100_wisdom_")
            .is_some_and(|s| s.len() == 12 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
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
            .db_name(Some(&database))
            .user(Some(&user))
            .pass(Some(password)),
    )
    .unwrap();
    let mut cases = 0;
    for family in source["WisdomFlow"]["Families"].as_array().unwrap() {
        for case in family["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["Opcode"] == 39)
        {
            seed(&mut sql, &case["Before"]);
            let selected = row(&case["Row"]);
            let snapshot = store.account_snapshot(&selected.account_id).unwrap();
            let mut state = State {
                snapshot,
                selected,
                runtime: wisdom_runtime::read(&case["RuntimeBefore"]),
            };
            let expected = case["Published"]
                .as_array()
                .unwrap()
                .iter()
                .take_while(|p| matches!(op(&p["Frame"]), 38 | 37 | 19 | 14 | 31))
                .collect::<Vec<_>>();
            // These are structured trusted observations of a legal server
            // wear branch. Production draws its own entropy; no frame replay
            // or output state is passed into the production wear calculator.
            let mut entropy = CombatEntropy {
                weapon_roll: 1,
                armor_roll: 1,
                armor_part_roll: 0,
            };
            if let Some(wear) = expected.iter().find(|p| op(&p["Frame"]) == 14) {
                let prior = state.selected.state().unwrap();
                let after = row(&wear["State"]["Selected"]).state().unwrap();
                for (key, value) in after["durability"].as_object().unwrap() {
                    if prior["durability"].get(key) == Some(value) {
                        continue;
                    }
                    let part = key.parse::<i32>().unwrap() - 65536;
                    if matches!(part, 11 | 25) {
                        entropy.weapon_roll = 0;
                    } else {
                        assert!((12..=16).contains(&part));
                        entropy.armor_roll = 0;
                        entropy.armor_part_roll = (part - 12) as u8;
                    }
                }
            }
            let mut delivered = 0;
            let progress = battle::execute_factory_core(
                &store,
                &mut state,
                true,
                &decode(&case["Body"]),
                case["Now"].as_i64().unwrap(),
                || Ok(entropy),
                |publication| {
                    if let Some(packet) = publication.packet {
                        let original = expected
                            .get(delivered)
                            .expect("unexpected core publication");
                        let frame = decode(&original["Frame"]);
                        assert_eq!(
                            (packet.class, packet.opcode),
                            (
                                frame[0],
                                u16::from_le_bytes(frame[1..3].try_into().unwrap())
                            )
                        );
                        assert_eq!(packet.body, frame[16..], "complete original core body");
                        compare(
                            &mut sql,
                            &original["State"]["Sql"],
                            "actual core publication persistence",
                        );
                        assert_eq!(
                            publication.state.selected,
                            row(&original["State"]["Selected"])
                        );
                        wisdom_runtime::compare(
                            &publication.state.runtime,
                            &original["State"]["Runtime"],
                        );
                        delivered += 1;
                    }
                    Ok(())
                },
            )
            .unwrap();
            assert_eq!(delivered, expected.len());
            assert!(!progress.caught_wear);
            if let Some(last) = expected.last() {
                compare(&mut sql, &last["State"]["Sql"], "complete core persistence");
            } else {
                compare(&mut sql, &case["Before"], "silent guard zero write");
            }
            wisdom_runtime::compare(&state.runtime, &case["RuntimeAfter"]);
            cases += 1;
        }
    }
    let expected: usize = source["WisdomFlow"]["Families"]
        .as_array()
        .unwrap()
        .iter()
        .map(|family| {
            let entry = family["Commands"]
                .as_array()
                .unwrap()
                .iter()
                .find(|case| case["Name"] == "entry")
                .unwrap();
            dof100_native_host::wisdom_pillar::enemy_count(
                entry["RuntimeAfter"]["WisdomBossMap"].as_u64().unwrap() as u32,
            )
            .unwrap()
                + 4
        })
        .sum();
    assert_eq!(cases, expected);
    println!(
        "\nNATIVE_FD72_WISDOM_BATTLE_SQL_PASS families=2 source-publication=true source-sql=true independent-xp-wear=true host=false"
    );
}
