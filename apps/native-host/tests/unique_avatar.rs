use dof100_native_host::unique_avatar::{Catalog, Mode};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

#[test]
#[ignore = "actual fd72 original UpgradeAvatar + isolated MySQL evidence"]
fn actual_fd72_unique_avatar_detached_plan_matches_store() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use dof100_native_host::{
        ordinary3_combat::{DrawKind, LootRandom},
        store::{CharacterRecord, StoreError},
        unique_avatar::plan,
    };
    use std::collections::VecDeque;
    struct Random(VecDeque<(i64, i64)>);
    impl LootRandom for Random {
        fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!(kind, DrawKind::NextMax);
            assert_eq!(min, 0);
            let (bound, value) = self.0.pop_front().expect("unexpected reward draw");
            assert_eq!(bound, max);
            Ok(value)
        }
    }
    let bytes = std::fs::read(std::env::var("CSHARP_UNIQUE_AVATAR_SOURCE_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 536_870_912);
    let source: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = source["Store"]["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 121);
    let catalog = Catalog::pinned().unwrap();
    let mut commits = 0;
    let mut failures = 0;
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let mode = case["Mode"].as_i64().unwrap();
        let result = &case["Result"];
        let mut choices = VecDeque::new();
        if !result.is_null() && result["Upgraded"] == false {
            // Independent native reward support, not a state/response replay.
            let native_mode = if mode == 0 {
                Mode::Crystal
            } else {
                Mode::AdvancedAvatars
            };
            let item = result["Product"].as_u64().unwrap() as u32;
            let count = result["Value"].as_i64().unwrap();
            let mut found = None;
            'outer: for roll in 0..10000 {
                for index in 0..if mode == 0 { 1 } else { 40 } {
                    if catalog.failure_reward(native_mode, roll, index) == Some((item, count)) {
                        found = Some((roll, index));
                        break 'outer;
                    }
                }
            }
            let (roll, index) = found.expect("original reward outside native complete support");
            choices.push_back((10000, i64::from(roll)));
            if mode == 1 {
                choices.push_back((40, index as i64));
            }
            failures += 1;
        }
        if case["Name"] == "emblem-capacity" {
            choices.extend([(10000, 0), (40, 0)]);
        }
        let mut random = Random(choices);
        let actual = plan(
            &case["WorldBefore"],
            &row,
            &body,
            case["Roll"].as_i64().unwrap() as i32,
            case["Now"].as_i64().unwrap(),
            &mut random,
        )
        .unwrap();
        assert!(
            random.0.is_empty(),
            "unused source reward choice {}",
            case["Name"]
        );
        let saved = case["Saved"].as_bool().unwrap();
        assert_eq!(
            case["RevisionAfter"].as_i64().unwrap() - case["RevisionBefore"].as_i64().unwrap(),
            i64::from(saved)
        );
        if case["SqlFault"] == true || case["Stale"] == true {
            assert!(actual.is_some());
            assert!(!saved);
        } else if let Some(actual) = actual {
            assert!(saved, "unexpected native candidate {}", case["Name"]);
            commits += 1;
            let expected: CharacterRecord = serde_json::from_value(result["Row"].clone()).unwrap();
            assert_eq!(
                actual.character.state().unwrap(),
                expected.state().unwrap(),
                "all source role fields {}",
                case["Name"]
            );
            assert_eq!(
                actual.account, case["WorldAfter"]["AdventureAccounts"][&row.account_id],
                "all account fields {}",
                case["Name"]
            );
            assert_eq!(actual.upgraded, result["Upgraded"].as_bool().unwrap());
            assert_eq!(
                u64::from(actual.product),
                result["Product"].as_u64().unwrap()
            );
            assert_eq!(i64::from(actual.value), result["Value"].as_i64().unwrap());
            assert_eq!(i64::from(actual.gauge), result["Gauge"].as_i64().unwrap());
            let mut world = case["WorldBefore"].clone();
            world["AdventureAccounts"][&row.account_id] = actual.account;
            assert_eq!(
                world, case["WorldAfter"],
                "all world authority {}",
                case["Name"]
            );
        } else {
            assert!(!saved, "missing native candidate {}", case["Name"]);
        }
        if !saved {
            assert_eq!(case["Before"], case["After"]);
            assert_eq!(case["WorldBefore"], case["WorldAfter"]);
        }
    }
    assert_eq!(commits, 98);
    assert_eq!(failures, 32);
    println!("\nNATIVE_FD72_UNIQUE_AVATAR_PLAN_PASS cases=121 commits=98 failures=32");
}

mod upgrade {
    use super::*;
    use dof100_native_host::{
        ordinary3_combat::{DrawKind, LootRandom},
        store::{CharacterRecord, StoreError},
        unique_avatar::{UpgradePlan, plan},
    };
    use serde_json::json;
    use std::collections::VecDeque;

    struct Random(VecDeque<(i64, i64)>);
    impl LootRandom for Random {
        fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!(kind, DrawKind::NextMax);
            assert_eq!(min, 0);
            let (expected, value) = self.0.pop_front().expect("unexpected reward random draw");
            assert_eq!(max, expected);
            Ok(value)
        }
    }
    fn fixture(mode: i32) -> (CharacterRecord, Vec<u8>) {
        let catalog = Catalog::pinned().unwrap();
        let rare = catalog.metadata()["RareInputs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|v| v["Jobs"].as_u64().unwrap() & 1 != 0)
            .unwrap();
        let item = rare["Item"].as_i64().unwrap();
        let part = rare["Part"].as_u64().unwrap() as u8;
        let clone = rare["CloneItem"].as_i64().unwrap() == 0;
        let product = catalog.product(1, 0, part, clone).unwrap();
        let advanced: Vec<_> = catalog.metadata()["AdvancedRanges"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|v| v[2].as_i64().unwrap() & 1 != 0)
            .take(2)
            .map(|v| v[0].as_i64().unwrap())
            .collect();
        let mut avatars = vec![json!([0, item, 3, 123, 1, -987])];
        if mode == 2 {
            avatars.push(json!([1, item, 3, 124, 1, 99999]));
        }
        if mode == 1 {
            avatars.extend([
                json!([1, advanced[0], 3, 124, 1, -123]),
                json!([2, advanced[1], 3, 125, 1, 99999]),
            ]);
        }
        let state = json!({"avatar_inventory":avatars,"inventory":[[121,490706388_i64,12]],
            "avatar_dyes":{"0":{"Item":item,"Period":3,"Started":123,"Color":500,"OldField":true}},
            "untouched":{"old":true}});
        let role = CharacterRecord {
            id: 1,
            account_id: "unique_test".into(),
            slot: 0,
            name: "Unique".into(),
            level: 1,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        };
        let values = [
            mode,
            if mode == 1 { -1 } else { 121 },
            if mode == 1 { 1 } else { 0 },
            if mode == 1 { 2 } else { 1 },
            0,
            product.item as i32,
            *product.selectable.first().unwrap(),
            1,
        ];
        let mut body = vec![0x66; 13];
        for value in values {
            body.extend(value.to_le_bytes());
        }
        (role, body)
    }
    fn run(
        role: &CharacterRecord,
        body: &[u8],
        gauge: i32,
        roll: i32,
        draws: &[(i64, i64)],
    ) -> Option<UpgradePlan> {
        let mut random = Random(draws.iter().copied().collect());
        let result = plan(
            &json!({"AdventureAccounts":{"unique_test":{"UniqueGauge":gauge}}}),
            role,
            body,
            roll,
            1_798_500_000,
            &mut random,
        )
        .unwrap();
        assert!(random.0.is_empty(), "missing original reward draw");
        result
    }
    #[test]
    fn all_modes_preserve_real_consumption_tints_and_failure_rewards() {
        for mode in 0..=2 {
            let (role, body) = fixture(mode);
            for gauge in 0..=4 {
                for roll in [0, 499, 500, 999, 1000, 9999] {
                    let success = mode == 2 || roll < if gauge == 4 { 1000 } else { 500 };
                    let draws = if success {
                        vec![]
                    } else if mode == 0 {
                        vec![(10000, 9500)]
                    } else {
                        vec![(10000, 9000), (40, 39)]
                    };
                    let result = run(&role, &body, gauge, roll, &draws).unwrap();
                    assert_eq!(result.upgraded, success);
                    assert_eq!(
                        result.character.state().unwrap()["untouched"],
                        json!({"old":true})
                    );
                    let state = result.character.state().unwrap();
                    let crystal = state["inventory"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .find(|v| v[1] == 490706388_i64);
                    assert_eq!(
                        crystal.map(|v| v[2].as_i64().unwrap()),
                        if mode == 2 {
                            None
                        } else {
                            Some(if mode == 0 { 11 } else { 12 })
                        }
                    );
                    let avatars = state["avatar_inventory"].as_array().unwrap();
                    assert_eq!(avatars.len(), 1);
                    if success {
                        assert_eq!(avatars[0][1], result.product);
                        assert_eq!(avatars[0][3], 1_798_500_000_i64);
                        if mode == 2 {
                            assert!(state.get("avatar_dyes").is_none());
                        } else {
                            assert_eq!(state["avatar_dyes"]["0"]["Color"], 500);
                            assert!(state["avatar_dyes"]["0"].get("OldField").is_none());
                        }
                    } else {
                        assert_eq!(avatars[0][3], 123);
                        assert_eq!(avatars[0][5], -987);
                        let reward = state["inventory"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|v| v[1] == result.product)
                            .unwrap();
                        assert_eq!(reward[2], result.value);
                        assert_eq!(reward[0], if mode == 0 { 122 } else { 289 });
                    }
                }
            }
        }
    }
    #[test]
    fn invalid_instances_locks_slots_and_energy_reject_before_reward_rng() {
        let (role, body) = fixture(0);
        for (key, value) in [
            ("avatar_emblems", json!({})),
            ("avatar_sockets", json!([])),
            ("avatar_locks", json!({"0":false})),
            ("inventory_locks", json!({"121":false})),
            ("avatar_dyes", json!({"0":null})),
            ("avatar_dyes", json!({"0":{"Item":1}})),
            (
                "inventory",
                json!([[121, 490706388_i64, 1], [121, 8474, 1]]),
            ),
        ] {
            let mut changed = role.clone();
            let mut state = changed.state().unwrap();
            state[key] = value;
            changed.state_json = state.to_string();
            assert!(run(&changed, &body, 0, 9999, &[]).is_none(), "{key}");
        }
        for gauge in [-1, 5, i32::MAX] {
            assert!(run(&role, &body, gauge, 9999, &[]).is_none());
        }
        for slot in [0i32, 9, 64, 97, 120, 153] {
            let mut invalid = body.clone();
            invalid[17..21].copy_from_slice(&slot.to_le_bytes());
            assert!(run(&role, &invalid, 0, 9999, &[]).is_none());
        }
        let mut aliases = role.clone();
        let mut state = aliases.state().unwrap();
        state["avatar_locks"] = json!({"00":true});
        aliases.state_json = state.to_string();
        assert!(run(&aliases, &body, 0, 0, &[]).is_some());
    }
    #[test]
    fn full_reward_bag_still_draws_then_rejects_without_consuming_inputs() {
        let (mut role, body) = fixture(1);
        let before = role.state().unwrap();
        let mut state = before.clone();
        state["inventory_locks"] = json!(
            (289..=344)
                .map(|slot| (slot.to_string(), Value::Bool(true)))
                .collect::<serde_json::Map<_, _>>()
        );
        role.state_json = state.to_string();
        let original = role.clone();
        assert!(run(&role, &body, 3, 9999, &[(10000, 0), (40, 0)]).is_none());
        assert_eq!(role, original);
    }
}

#[test]
fn original_catalog_keys_choices_seasons_and_advanced_materials() {
    let catalog = Catalog::pinned().unwrap();
    let data = catalog.metadata();
    let mut keys = BTreeSet::new();
    for value in data["Products"].as_array().unwrap() {
        let season = value["Season"].as_i64().unwrap() as i32;
        let job = value["Job"].as_u64().unwrap() as u8;
        let part = value["Part"].as_u64().unwrap() as u8;
        let clone = value["Clone"].as_bool().unwrap();
        let product = catalog.product(season, job, part, clone).unwrap();
        assert_eq!(product.item, value["Item"].as_i64().unwrap());
        assert_eq!(
            product.selectable.iter().copied().collect::<Vec<_>>(),
            serde_json::from_value::<Vec<i32>>(value["Selectable"].clone()).unwrap()
        );
        assert!(keys.insert((season, job, part, clone)));
    }
    assert_eq!(keys.len(), 512);
    assert!(catalog.product(0, 0, 0, false).is_none());
    assert!(catalog.product(1, 16, 0, false).is_none());
    for value in data["RareInputs"].as_array().unwrap() {
        let item = value["Item"].as_i64().unwrap();
        let jobs = value["Jobs"].as_u64().unwrap();
        for job in 0..16 {
            for season in 1..=2 {
                assert_eq!(
                    catalog.rare_input(season, job, item).is_some(),
                    jobs & (1 << job) != 0
                        && (season == 1 || value["SeasonTwo"].as_bool().unwrap())
                );
            }
        }
    }
    for value in data["AdvancedRanges"].as_array().unwrap() {
        let a = value.as_array().unwrap();
        let jobs = a[2].as_u64().unwrap();
        let part = a[3].as_u64().unwrap() as u8;
        for item in a[0].as_i64().unwrap()..=a[1].as_i64().unwrap() {
            for job in 0..16 {
                assert_eq!(
                    catalog.advanced_part(job, item),
                    if jobs & (1 << job) != 0 {
                        Some(part)
                    } else {
                        None
                    }
                );
            }
        }
    }
    for value in data["Material"]["Positions"].as_array().unwrap() {
        let stage = value["Stage"].as_i64().unwrap() as i32;
        let slots: BTreeSet<i32> = serde_json::from_value(value["Slots"].clone()).unwrap();
        for slot in -1..=480 {
            assert_eq!(catalog.crystal_position(stage, slot), slots.contains(&slot));
        }
    }
    assert!(catalog.season_allows(1, -1)); // Season alone does not replace input qualification.
}

#[test]
fn source_reward_boundaries_preserve_weights_and_all_forty_emblems() {
    let catalog = Catalog::pinned().unwrap();
    let mut counts = BTreeMap::new();
    for roll in 0..10000 {
        let (item, count) = catalog
            .failure_reward(Mode::Crystal, roll, usize::MAX)
            .unwrap();
        assert_eq!(item, 490706389);
        *counts.entry(count).or_insert(0) += 1;
    }
    assert_eq!(
        counts,
        BTreeMap::from([
            (5, 5000),
            (6, 2500),
            (7, 1500),
            (8, 200),
            (9, 300),
            (10, 500)
        ])
    );
    for (index, value) in catalog.metadata()["Emblems"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        let mut counts = BTreeMap::new();
        for roll in 0..10000 {
            let (item, count) = catalog
                .failure_reward(Mode::AdvancedAvatars, roll, index)
                .unwrap();
            assert_eq!(u64::from(item), value.as_u64().unwrap());
            *counts.entry(count).or_insert(0) += 1;
        }
        assert_eq!(
            counts,
            BTreeMap::from([(3, 4000), (4, 3000), (5, 2000), (6, 1000)])
        );
    }
    assert!(
        catalog
            .failure_reward(Mode::AdvancedAvatars, 0, 40)
            .is_none()
    );
    assert!(catalog.failure_reward(Mode::Crystal, 10000, 0).is_none());
    assert!(catalog.failure_reward(Mode::Guaranteed, 0, 0).is_none());
}

#[test]
#[ignore = "actual original c1 catalog export; fd72 inheritance is documented separately"]
fn actual_csharp_unique_avatar_catalog_and_reward_envelope() {
    let bytes =
        std::fs::read(std::env::var("CSHARP_UNIQUE_AVATAR_METADATA_JSON").unwrap()).unwrap();
    assert!(bytes.len() < 536_870_912);
    let catalog = Catalog::pinned().unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(&bytes)),
        catalog.metadata()["Provenance"]["OriginalSha256"]
            .as_str()
            .unwrap()
    );
    let mut actual: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        actual["SourceCommit"],
        "c1a8d2be81b08db83ca07f8595bc9188253f1f09"
    );
    assert_eq!(
        actual["RustCommit"],
        catalog.metadata()["Provenance"]["ProducerCommit"]
    );
    let observations = actual
        .as_object_mut()
        .unwrap()
        .remove("ObservedRewards")
        .unwrap();
    actual.as_object_mut().unwrap().remove("RustCommit");
    let mut expected = catalog.metadata().clone();
    expected.as_object_mut().unwrap().remove("Provenance");
    assert_eq!(actual, expected, "all original metadata fields");
    let mut legal = BTreeSet::new();
    for roll in 0..10000 {
        legal.insert((0, catalog.failure_reward(Mode::Crystal, roll, 0).unwrap()));
        for index in 0..40 {
            legal.insert((
                1,
                catalog
                    .failure_reward(Mode::AdvancedAvatars, roll, index)
                    .unwrap(),
            ));
        }
    }
    let observations = observations.as_array().unwrap();
    assert_eq!(observations.len(), 2048);
    for sample in observations {
        assert!(legal.contains(&(
            sample["Mode"].as_i64().unwrap(),
            (
                sample["Item"].as_u64().unwrap() as u32,
                sample["Count"].as_i64().unwrap()
            )
        )));
    }
    println!(
        "\nNATIVE_UNIQUE_AVATAR_METADATA_PASS products=512 rare=3270 belts=42 emblems=40 draws=2048"
    );
}
