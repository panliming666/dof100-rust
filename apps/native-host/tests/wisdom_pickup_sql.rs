include!("aurora_rules.rs");
#[path = "support/wisdom_runtime.rs"]
mod wisdom_runtime;
use dof100_native_host::{
    adventure_session::AdventureSession,
    ordinary3_session::{OrdinaryCommandContext, OrdinarySessionState},
    wisdom_pillar::dispatch,
};
fn selected_equal(
    actual: &CharacterRecord,
    snapshot: &dof100_native_host::store::NativeAccountSnapshot,
    expected: &Value,
    boundary: bool,
) {
    let expected = row(expected);
    if !boundary {
        assert_eq!(actual, &expected);
        return;
    }
    assert_eq!(
        actual.state().unwrap(),
        expected.state().unwrap(),
        "original positive logical view values"
    );
    let mut identity = actual.clone();
    identity.state_json = expected.state_json.clone();
    assert_eq!(identity, expected, "complete original logical header");
    assert!(
        dof100_native_host::ordinary3_card_session::selected_matches_current(snapshot, actual)
            .unwrap(),
        "returned native logical encoding remains an exact current byte fence"
    );
}

#[test]
#[ignore = "actual paid pillar drops, original full C43 and independent receipt/Journey storage"]
fn actual_fd72_wisdom_pickup_full_source_sql() {
    let path = std::env::var("CSHARP_WISDOM_FLOW_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["PickupFlow"], true);
    let families = source["WisdomFlow"]["Families"].as_array().unwrap();
    let fault_mode = source["PickupFaults"] == true;
    let io_mode = source["PickupPublication"] == true;
    let boundary = source["InventoryBoundary"] == true;
    assert_eq!(
        families.len(),
        if fault_mode {
            3
        } else if io_mode {
            4
        } else {
            2
        }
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
            .db_name(Some(&database))
            .user(Some(&user))
            .pass(Some(password)),
    )
    .unwrap();
    let mut count = 0;
    let mut saved = 0;
    let mut stale = 0;
    for family in families {
        for case in family["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["Opcode"] == 43)
        {
            seed(&mut sql, &case["Before"]);
            let mut selected = row(&case["Row"]);
            let snapshot = store.account_snapshot(&selected.account_id).unwrap();
            if boundary {
                assert_eq!(
                    case["RawMatchesCurrent"], true,
                    "only Source-proven fresh logical views may adapt JSON encoding"
                );
                let physical = snapshot
                    .characters
                    .iter()
                    .find(|r| r.id == selected.id)
                    .unwrap();
                let native = dof100_native_host::selection_switch::source_selected_runtime(
                    &snapshot, physical,
                )
                .unwrap();
                assert_eq!(native.state_json,selected.state_json,"original fixture keeps the exact positive logical source encoding");
                assert_eq!(native.state().unwrap(), selected.state().unwrap());
                let mut identity = native.clone();
                identity.state_json = selected.state_json.clone();
                assert_eq!(identity, selected);
                selected = native;
                assert!(
                    selected.state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|r| r[0] == 363 && r[1] == 3033 && r[2] == 23)
                );
                assert!(
                    !physical.state().unwrap()["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|r| r[1] == 3033)
                );
            }
            let runtime = wisdom_runtime::read(&case["RuntimeBefore"]);
            let body = decode(&case["Body"]);
            let expected = case["Published"].as_array().unwrap();
            let fault = family["PickupFault"]
                .as_u64()
                .filter(|_| case["Name"] == "pickup-fault");
            if let Some(index @ 0..=1) = fault {
                let id = selected.id;
                let key = u32::from_le_bytes(body[..4].try_into().unwrap());
                let receipt = format!("pickup:{}:{key}", runtime.dungeon_entered_at_ticks);
                let trigger = if index == 0 {
                    format!(
                        "BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={id} AND JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.dungeon_reward_receipts.\"{receipt}\"')=true THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated wisdom pickup role'; END IF; END"
                    )
                } else {
                    "AFTER UPDATE ON cn100_world FOR EACH ROW BEGIN IF NEW.revision<>OLD.revision THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated wisdom pickup world'; END IF; END".to_owned()
                };
                sql.query_drop(format!("CREATE TRIGGER wisdom_pickup_fault {trigger}"))
                    .unwrap();
            }
            if fault == Some(2) {
                assert!(
                    !dof100_native_host::ordinary3_card_session::selected_matches_current(
                        &snapshot, &selected
                    )
                    .unwrap(),
                    "raw CAS remains false despite JSON value equivalence"
                );
            }
            if runtime.phase == "Town" {
                let rejection = dof100_native_host::stale_ground_pickup::rejected(
                    &runtime,
                    Some(&selected),
                    Some(&selected.account_id),
                    &body,
                )
                .expect("actual return keeps a known old instance");
                assert_eq!(expected.len(), 1);
                let frame = decode(&expected[0]["Frame"]);
                assert_eq!(
                    (rejection.class, rejection.opcode),
                    (
                        frame[0],
                        u16::from_le_bytes(frame[1..3].try_into().unwrap())
                    )
                );
                assert_eq!(rejection.body, frame[16..]);
                assert_eq!(selected, row(&case["SelectedAfter"]));
                wisdom_runtime::compare(&runtime, &case["RuntimeAfter"]);
                compare(
                    &mut sql,
                    &case["After"],
                    "actual returned-instance rejection zero SQL",
                );
                assert_eq!(case["Before"]["Revision"], case["After"]["Revision"]);
                stale += 1;
                count += 1;
                continue;
            }
            let now = case["Now"].as_i64().unwrap();
            let before = &case["AdventureBefore"];
            let mut adventure =
                AdventureSession::from_snapshot(&snapshot, selected.id, now).unwrap();
            adventure.owner = before["AdventureOwner"].as_u64().unwrap() as u16;
            adventure.day = before["AdventureDay"].as_i64().unwrap() as i32;
            adventure.progress = serde_json::from_value(before["Adventure"].clone()).unwrap();
            adventure.challenges = decode(&before["Challenge1763"]);
            adventure.mastery_level = before["ChallengeMasteryLevel"].as_u64().unwrap() as u32;
            adventure.last_mastery_experience = before["LastMasteryExperience"].as_u64().unwrap();
            adventure.challenge_award_pending = before["ChallengeAwardPending"].as_bool().unwrap();
            adventure.last_challenge_state = before["LastChallengeState"]
                .as_str()
                .unwrap_or("")
                .to_owned();
            let state = OrdinarySessionState {
                snapshot,
                character: selected.clone(),
                runtime,
                adventure,
                auction: None,
                journey_shown: None,
            };
            let rules = &source["PickupFacts"]["PickupRules"];
            let mut context = OrdinaryCommandContext::source_factory_default(
                43,
                &body,
                true,
                rules,
                (0, 0),
                before["AradRefreshAt"].as_i64().unwrap(),
            );
            context.journey_visible = source["PickupFacts"]["JourneyVisible"].as_bool().unwrap();
            let mut delivered = 0;
            let result = dispatch::execute_factory43_observed(
                &store,
                state,
                &context,
                || now,
                |publication| {
                    for packet in publication.packets {
                        if family["PickupStop"].as_u64() == Some(delivered as u64) {
                            return Err(dof100_native_host::store::StoreError::Unavailable);
                        }
                        let expected = expected
                            .get(delivered)
                            .expect("unexpected original full C43 publication");
                        let frame = decode(&expected["Frame"]);
                        assert_eq!(
                            (packet.class, packet.opcode),
                            (
                                frame[0],
                                u16::from_le_bytes(frame[1..3].try_into().unwrap())
                            )
                        );
                        assert!(
                            !packet.compressed,
                            "actual C43 profile does not compress this publication"
                        );
                        assert_eq!(
                            packet.body,
                            frame[16..],
                            "full original C43 body case={} frame={delivered}",
                            case["Name"]
                        );
                        compare(
                            &mut sql,
                            &expected["State"]["Sql"],
                            "original per-publication pickup SQL",
                        );
                        selected_equal(
                            &publication.state.character,
                            &publication.state.snapshot,
                            &expected["State"]["Selected"],
                            boundary,
                        );
                        wisdom_runtime::compare(
                            &publication.state.runtime,
                            &expected["State"]["Runtime"],
                        );
                        delivered += 1;
                    }
                    Ok(())
                },
                &mut |item| {
                    let key = u32::from_le_bytes(body[..4].try_into().unwrap()).to_string();
                    let drop = &case["RuntimeAfter"]["GroundDrops"][&key];
                    assert_eq!(drop["Item"], item);
                    let slot = drop["Slot"].as_i64().unwrap().to_string();
                    let original = row(&case["SelectedAfter"]).state().unwrap();
                    let myth = original["equipment_craft"][slot]["Myth"]
                        .as_str()
                        .expect("actual new-copy entropy");
                    assert!(
                        dof100_native_host::wisdom_pillar::pickup::valid_options(item, myth)
                            .unwrap()
                    );
                    Ok(myth.to_owned())
                },
            );
            if fault.is_some_and(|f| f < 2) {
                sql.query_drop("DROP TRIGGER wisdom_pickup_fault").unwrap();
            }
            assert_eq!(
                result.close_transport,
                !case["Error"].is_null(),
                "original normal/fault C43 transport boundary case={} failure={:?}",
                case["Name"],result.failure
            );
            assert_eq!(
                delivered,
                expected.len(),
                "all original full C43 publications"
            );
            selected_equal(
                &result.state.character,
                &result.state.snapshot,
                &case["SelectedAfter"],
                boundary,
            );
            wisdom_runtime::compare(&result.state.runtime, &case["RuntimeAfter"]);
            compare(
                &mut sql,
                &case["After"],
                "complete original pickup final physical SQL",
            );
            assert_eq!(
                serde_json::to_value(&result.state.adventure.progress).unwrap(),
                case["AdventureAfter"]["Adventure"]
            );
            assert_eq!(
                result.state.adventure.challenges,
                decode(&case["AdventureAfter"]["Challenge1763"])
            );
            if case["Before"]["Revision"] != case["After"]["Revision"] {
                saved += 1;
            }
            count += 1;
        }
    }
    let original_count = families
        .iter()
        .map(|f| {
            f["Commands"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|c| c["Opcode"] == 43)
                .count()
        })
        .sum::<usize>();
    assert_eq!(count, original_count);
    if boundary {
        assert_eq!((count, saved, stale), (4, 1, 0));
        println!(
            "NATIVE_FD72_WISDOM_INVENTORY_BOUNDARY_PASS cases=4 positive-pool=true full-materials=true exact-native-cas=true"
        );
    } else if fault_mode {
        assert_eq!((count, saved, stale), (6, 2, 0));
        println!(
            "NATIVE_FD72_WISDOM_PICKUP_FAULT_PASS cases=6 full-state=true full-frames=true raw-cas=true retry=true"
        );
    } else if io_mode {
        assert_eq!((count, saved, stale), (4, 4, 0));
        println!(
            "NATIVE_FD72_WISDOM_PICKUP_IO_PASS cases=4 committed-prefix=true full-state=true full-frames=true"
        );
    } else {
        assert!(saved >= 2 && count >= 12);
        assert_eq!(stale, 2);
        println!(
            "NATIVE_FD72_WISDOM_PICKUP_SQL_PASS families=2 all-source-c43=true full-state=true full-frames=true returned-instance=true"
        );
    }
}
