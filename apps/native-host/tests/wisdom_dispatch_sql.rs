include!("aurora_rules.rs");
#[path = "support/wisdom_runtime.rs"]
mod wisdom_runtime;
use dof100_native_host::{
    adventure_session::AdventureSession,
    ordinary3_session::{OrdinaryCommandContext, OrdinarySessionState},
    tutorial_combat::CombatEntropy,
    wisdom_pillar::dispatch,
};
fn op(value: &Value) -> u16 {
    let raw = decode(value);
    u16::from_le_bytes(raw[1..3].try_into().unwrap())
}
#[test]
#[ignore = "actual fd72 full C39 dispatch, source cached HUD input and isolated SQL"]
fn actual_fd72_wisdom_full_kill_dispatch_sql_and_frames() {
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
            .filter(|case| case["Opcode"] == 39)
        {
            seed(&mut sql, &case["Before"]);
            let selected = row(&case["Row"]);
            let now = case["Now"].as_i64().unwrap();
            let snapshot = store.account_snapshot(&selected.account_id).unwrap();
            let before = &case["AdventureBefore"];
            let mut adventure =
                AdventureSession::from_snapshot(&snapshot, selected.id, now).unwrap();
            adventure.owner = before["AdventureOwner"].as_u64().unwrap() as u16;
            adventure.day = before["AdventureDay"].as_i64().unwrap() as i32;
            adventure.progress = serde_json::from_value(before["Adventure"].clone()).unwrap();
            adventure.challenges = decode(&before["Challenge1763"]);
            adventure.mastery_level = before["ChallengeMasteryLevel"].as_u64().unwrap() as u32;
            adventure.last_mastery_experience = before["LastMasteryExperience"].as_u64().unwrap();
            assert_eq!(
                before["ChallengeAwardPending"], false,
                "this normal 96 seed has no pending golden upgrade"
            );
            let state = OrdinarySessionState {
                snapshot,
                character: selected.clone(),
                runtime: wisdom_runtime::read(&case["RuntimeBefore"]),
                adventure,
                auction: None,
                journey_shown: None,
            };
            let body = decode(&case["Body"]);
            let rules = json!([]);
            let context = OrdinaryCommandContext::source_factory_default(
                39,
                &body,
                true,
                &rules,
                (0, 0),
                before["AradRefreshAt"].as_i64().unwrap(),
            );
            let expected = case["Published"].as_array().unwrap();
            let mut entropy = CombatEntropy {
                weapon_roll: 1,
                armor_roll: 1,
                armor_part_roll: 0,
            };
            if let Some(wear) = expected
                .iter()
                .take_while(|p| matches!(op(&p["Frame"]), 38 | 37 | 19 | 14 | 31))
                .find(|p| op(&p["Frame"]) == 14)
            {
                let prior = selected.state().unwrap();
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
            let mut count = 0;
            let result = dispatch::execute_factory39(
                &store,
                state,
                &context,
                || now,
                || Ok(entropy),
                |publication| {
                    for packet in publication.packets {
                        let source = expected
                            .get(count)
                            .expect("unexpected full dispatch packet");
                        let frame = decode(&source["Frame"]);
                        assert_eq!(
                            (packet.class, packet.opcode),
                            (
                                frame[0],
                                u16::from_le_bytes(frame[1..3].try_into().unwrap())
                            )
                        );
                        assert_eq!(
                            packet.body,
                            frame[16..],
                            "full original C39 body at index={count}"
                        );
                        compare(
                            &mut sql,
                            &source["State"]["Sql"],
                            "full original C39 publication SQL",
                        );
                        assert_eq!(
                            publication.state.character,
                            row(&source["State"]["Selected"])
                        );
                        wisdom_runtime::compare(
                            &publication.state.runtime,
                            &source["State"]["Runtime"],
                        );
                        count += 1;
                    }
                    Ok(())
                },
            );
            assert!(
                !result.close_transport,
                "service failed {:?}",
                result.failure
            );
            assert_eq!(count, expected.len());
            compare(&mut sql, &case["After"], "full original dispatch final SQL");
            assert_eq!(result.state.character, row(&case["SelectedAfter"]));
            wisdom_runtime::compare(&result.state.runtime, &case["RuntimeAfter"]);
            let after = &case["AdventureAfter"];
            assert_eq!(
                result.state.adventure.owner,
                u16::try_from(after["AdventureOwner"].as_u64().unwrap()).unwrap()
            );
            assert_eq!(
                result.state.adventure.day,
                after["AdventureDay"].as_i64().unwrap() as i32
            );
            assert_eq!(
                result.state.adventure.progress,
                serde_json::from_value(after["Adventure"].clone()).unwrap()
            );
            assert_eq!(
                result.state.adventure.challenges,
                decode(&after["Challenge1763"])
            );
            assert_eq!(
                result.state.adventure.last_mastery_experience,
                after["LastMasteryExperience"].as_u64().unwrap()
            );
            assert_eq!(
                u64::from(result.state.adventure.mastery_level),
                after["ChallengeMasteryLevel"].as_u64().unwrap()
            );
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
        "\nNATIVE_FD72_WISDOM_DISPATCH_SQL_PASS families=2 full-frames=true full-sql=true cached-hud=true host=false"
    );
}
