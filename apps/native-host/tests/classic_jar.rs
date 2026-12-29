use dof100_native_host::{classic_jar, store::CharacterRecord};
use serde_json::Value;

#[test]
#[ignore = "actual original full-dispatch C1956 inventory, mail summary and committed native result"]
fn actual_fd72_classic_jar_ordered_inventory_mail_and_committed_result_bodies() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use dof100_native_host::{
        classic_jar::{Draw, Reward, publication},
        store::StoreError,
    };
    let path = std::env::var("CSHARP_CLASSIC_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let mut batches = 0;
    for case in source["Classic"]["Cases"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["Saved"] == true)
    {
        let before = serde_json::from_value(case["Row"].clone()).unwrap();
        let after = serde_json::from_value(case["SelectedAfter"].clone()).unwrap();
        let frames = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| STANDARD.decode(v.as_str().unwrap()).unwrap())
            .collect::<Vec<_>>();
        let mut inventory = Vec::new();
        publication::inventory(&before, &after, case["Now"].as_i64().unwrap(), |packet| {
            inventory.push(packet.body);
            Ok::<_, StoreError>(())
        })
        .unwrap();
        let expected = frames
            .iter()
            .filter(|f| f[0] == 0 && u16::from_le_bytes([f[1], f[2]]) == 14)
            .map(|f| f[16..].to_vec())
            .collect::<Vec<_>>();
        assert_eq!(
            inventory, expected,
            "entire ordered original inventory {}",
            case["Name"]
        );
        let added = &case["Trace"][0]["Payload"]["Pending"]["Added"];
        let letters = added["Mails"]
            .as_array()
            .unwrap()
            .iter()
            .map(|mail| Reward {
                item: mail["Items"][0]["ItemId"].as_i64().unwrap(),
                count: mail["Items"][0]["Count"].as_i64().unwrap() as i32,
            })
            .collect::<Vec<_>>();
        let receipt = publication::mail_receipt(&after, &letters)
            .unwrap()
            .into_iter()
            .map(|p| p.body)
            .collect::<Vec<_>>();
        let expected = frames
            .iter()
            .filter(|f| f[0] == 0 && u16::from_le_bytes([f[1], f[2]]) == 488)
            .map(|f| f[16..].to_vec())
            .collect::<Vec<_>>();
        assert_eq!(
            receipt, expected,
            "entire original grouped mail receipt {}",
            case["Name"]
        );
        let draws: Vec<Draw> = serde_json::from_value(
            added["Festivals"]["classic_owner"]["LastClassic"]["Draws"].clone(),
        )
        .unwrap();
        let request =
            classic_jar::read(&STANDARD.decode(case["Body"].as_str().unwrap()).unwrap()).unwrap();
        let original = frames
            .iter()
            .find(|f| f[0] == 1 && u16::from_le_bytes([f[1], f[2]]) == 1956)
            .unwrap();
        assert_eq!(
            classic_jar::reply(request.mode, &draws).unwrap(),
            original[16..]
        );
        batches += 1;
    }
    assert_eq!(batches, 5);
    let actor =
        serde_json::from_value(source["Classic"]["Cases"][16]["SelectedAfter"].clone()).unwrap();
    let document = &source["Classic"]["Recovery"]["CacheAfter"];
    let now = source["Classic"]["Cases"][16]["Now"].as_i64().unwrap();
    let (revision, reminder) = publication::reminder(document, &actor, 0, now)
        .unwrap()
        .unwrap();
    let expected = STANDARD
        .decode(source["Classic"]["Reminder"]["Frames"][0].as_str().unwrap())
        .unwrap();
    assert_eq!(reminder.body, expected[16..]);
    assert!(
        publication::reminder(document, &actor, revision, now)
            .unwrap()
            .is_none()
    );
    assert!(
        source["Classic"]["Reminder"]["RepeatedFrames"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    println!("\nNATIVE_FD72_CLASSIC_JAR_PUBLICATION_PASS batches=5 full-bodies=true");
}

#[test]
#[ignore = "actual original pending payloads, complete batch metadata and real recovery input"]
fn actual_fd72_classic_jar_pending_batch_and_recovery_source_boundaries() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let path = std::env::var("CSHARP_CLASSIC_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let mut planned = 0;
    for case in source["Classic"]["Cases"].as_array().unwrap() {
        let trace = case["Trace"].as_array().unwrap();
        let Some(first) = trace.first() else { continue };
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let request = classic_jar::read(&body).unwrap();
        let change = &first["Payload"]["Pending"];
        let draws: Vec<classic_jar::Draw> = serde_json::from_value(
            change["Added"]["Festivals"]["classic_owner"]["LastClassic"]["Draws"].clone(),
        )
        .unwrap();
        let before = serde_json::from_value(case["Row"].clone()).unwrap();
        let actual = classic_jar::journal::prepare(
            &case["CacheBefore"],
            &before,
            request,
            &draws,
            change["Key"].as_str().unwrap(),
            case["Now"].as_i64().unwrap(),
            true,
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            actual.pending, first["Payload"],
            "entire original Pending {}",
            case["Name"]
        );
        if case["Saved"] == true {
            assert_eq!(
                actual.flattened, case["CacheAfter"],
                "entire already-published cache {}",
                case["Name"]
            );
            assert_eq!(
                actual.character,
                serde_json::from_value::<CharacterRecord>(case["SelectedAfter"].clone()).unwrap(),
                "complete source candidate {}",
                case["Name"]
            );
        }
        assert_eq!(
            actual.batch,
            change["Added"]["Festivals"]["classic_owner"]["LastClassic"]
        );
        planned += 1;
    }
    assert_eq!(planned, 8);
    let recovery = &source["Classic"]["Recovery"];
    let physical = recovery["Before"]["Documents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["Key"] == "auction-mailbox")
        .unwrap();
    let latest = recovery["Before"]["Globals"]["LatestAuctionChange"]
        .as_str()
        .unwrap();
    let (recovered, changed) = classic_jar::journal::recover(&physical["Payload"], latest).unwrap();
    assert!(changed);
    assert_eq!(recovered, recovery["CacheAfter"]);
    let (repeated, changed) = classic_jar::journal::recover(&recovered, latest).unwrap();
    assert!(!changed);
    assert_eq!(repeated, recovered);
    let unpaid = &source["Classic"]["UnpaidRecovery"];
    let physical = unpaid["Before"]["Documents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["Key"] == "auction-mailbox")
        .unwrap();
    let latest = unpaid["Before"]["Globals"]["LatestAuctionChange"]
        .as_str()
        .unwrap();
    let (recovered, changed) = classic_jar::journal::recover(&physical["Payload"], latest).unwrap();
    assert!(changed);
    assert_eq!(recovered, unpaid["CacheAfter"]);
    println!(
        "\nNATIVE_FD72_CLASSIC_JAR_JOURNAL_PASS batches=8 paid-recovery=1 unpaid-recovery=1 repeat=1"
    );
}

#[test]
#[ignore = "actual original fd72 FestivalExchange costs from isolated full-dispatch source"]
fn actual_fd72_classic_jar_source_selected_stack_and_ten_spread_costs() {
    let path = std::env::var("CSHARP_CLASSIC_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = source["Classic"]["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    let mut qualified = 0;
    for case in cases {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let Some(request) = classic_jar::read(&body) else {
            assert!(case["Cost"].is_null());
            continue;
        };
        let before = serde_json::from_value(case["Row"].clone()).unwrap();
        let actual = classic_jar::debit(&before, request, case["Now"].as_i64().unwrap()).unwrap();
        let expected =
            serde_json::from_value::<Option<CharacterRecord>>(case["Cost"].clone()).unwrap();
        assert_eq!(
            actual, expected,
            "entire original direct FestivalExchange {}",
            case["Name"]
        );
        qualified += usize::from(actual.is_some());
    }
    assert_eq!(qualified, 10);
    println!("\nNATIVE_FD72_CLASSIC_JAR_COST_PASS cases=18 qualified={qualified}");
}

#[test]
#[ignore = "actual .NET10 original TryPlaceJarReward input/output; no DB"]
fn actual_fd72_classic_jar_all_reward_partial_and_full_bag_placement() {
    let path = std::env::var("CSHARP_CLASSIC_PLACEMENT_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 2544);
    let mut accepted = 0;
    for case in cases {
        let before: CharacterRecord = serde_json::from_value(case["Before"].clone()).unwrap();
        let actual = classic_jar::place_reward(
            &before,
            case["Item"].as_i64().unwrap(),
            case["Count"].as_i64().unwrap() as i32,
            1_800_000_000,
        );
        if !case["Error"].is_null() {
            assert!(actual.is_err());
            continue;
        }
        let actual = actual.unwrap();
        let expected: Option<CharacterRecord> =
            serde_json::from_value(case["After"].clone()).unwrap();
        assert_eq!(
            actual, expected,
            "entire original receipt Item={} Stage={} Variant={}",
            case["Item"], case["Stage"], case["Variant"]
        );
        accepted += usize::from(actual.is_some());
    }
    println!("\nNATIVE_FD72_CLASSIC_JAR_PLACEMENT_PASS cases=2544 accepted={accepted}");
    let samples = source["Samples"].as_array().unwrap();
    assert_eq!(samples.len(), 32);
    for sample in samples {
        let draws: Vec<classic_jar::Draw> =
            serde_json::from_value(sample["Draws"].clone()).unwrap();
        assert_eq!(draws.len(), sample["Count"].as_u64().unwrap() as usize);
        classic_jar::validate_draws(&draws).unwrap();
    }
    let distributions = source["Distributions"].as_array().unwrap();
    assert_eq!(distributions.len(), 192);
    for case in distributions {
        let draws: Vec<classic_jar::Draw> = serde_json::from_value(case["Draws"].clone()).unwrap();
        let before = serde_json::from_value(case["Before"].clone()).unwrap();
        let actual = classic_jar::distribute(&before, &draws, 1_800_000_000);
        if !case["Error"].is_null() {
            assert!(actual.is_err());
            continue;
        }
        let actual = actual.unwrap();
        assert_eq!(
            actual.character,
            serde_json::from_value::<CharacterRecord>(case["After"].clone()).unwrap(),
            "entire original distributed raw state sample={} variant={}",
            case["Sample"],
            case["Variant"]
        );
        assert_eq!(
            serde_json::to_value(actual.letters).unwrap(),
            case["Letters"]
        );
        assert_eq!(
            actual.bag_rewards as u64,
            case["BagRewards"].as_u64().unwrap()
        );
    }
    println!("\nNATIVE_FD72_CLASSIC_JAR_DISTRIBUTION_PASS cases=192 samples=32");
}

#[test]
fn original_weighted_boundaries_preserve_duplicate_goods_and_three_draw_order() {
    use dof100_native_host::{
        ordinary3_combat::{DrawKind, LootRandom},
        store::StoreError,
    };
    struct Script {
        values: Vec<i64>,
        used: usize,
    }
    impl LootRandom for Script {
        fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!(kind.name(), "NextMax");
            assert_eq!((min, max), (0, 100_000));
            let value = self.values[self.used];
            self.used += 1;
            Ok(value)
        }
    }
    let source: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/jar-request-catalog.json"
    ))
    .unwrap();
    let mut grade_start = 0;
    for grade in source["Classic"]["Grades"].as_array().unwrap() {
        let mut goods_start = 0;
        for goods in source["Classic"]["Goods"].as_array().unwrap() {
            let mut item_start = 0;
            for item in grade["Items"].as_array().unwrap() {
                for end in [false, true] {
                    let edge = |entry: &Value| {
                        if end {
                            entry["Weight"].as_i64().unwrap() - 1
                        } else {
                            0
                        }
                    };
                    let mut random = Script {
                        values: vec![
                            grade_start + edge(grade),
                            goods_start + edge(goods),
                            item_start + edge(item),
                        ],
                        used: 0,
                    };
                    let draws = classic_jar::roll_with_random(1, &mut random).unwrap();
                    assert_eq!(random.used, 3);
                    assert_eq!(draws[0].grade, grade["Name"].as_str().unwrap());
                    assert_eq!(serde_json::to_value(&draws[0].goods).unwrap(), *goods);
                    assert_eq!(serde_json::to_value(&draws[0].item).unwrap(), *item);
                    let body = classic_jar::reply(0, &draws).unwrap();
                    assert_eq!(body.len(), 176);
                    assert_eq!(body[0..2], [1, 0]);
                    assert!(body[23..].iter().all(|b| *b == 0));
                }
                item_start += item["Weight"].as_i64().unwrap();
            }
            assert_eq!(item_start, 100_000);
            goods_start += goods["Weight"].as_i64().unwrap();
        }
        assert_eq!(goods_start, 100_000);
        grade_start += grade["Weight"].as_i64().unwrap();
    }
    assert_eq!(grade_start, 100_000);
    let mut invalid = Script {
        values: vec![100_000],
        used: 0,
    };
    assert!(classic_jar::roll_with_random(1, &mut invalid).is_err());
    let mut untouched = Script {
        values: Vec::new(),
        used: 0,
    };
    assert!(
        classic_jar::roll_with_random(2, &mut untouched)
            .unwrap()
            .is_empty()
    );
    assert_eq!(untouched.used, 0);
}
#[test]
#[ignore = "actual original private ClassicBatch typed reader including incomplete and stale records"]
fn actual_fd72_classic_jar_batch_readability_is_independent_of_reminder_eligibility() {
    let path = std::env::var("CSHARP_CLASSIC_BATCH_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 24);
    for case in cases {
        let value: Value = serde_json::from_str(case["Raw"].as_str().unwrap()).unwrap();
        assert_eq!(
            dof100_native_host::classic_jar::readable_batch(&value).is_ok(),
            case["Accepted"].as_bool().unwrap(),
            "original typed read {}",
            case["Raw"]
        );
    }
    println!("\nNATIVE_FD72_CLASSIC_BATCH_READ_PASS cases=24");
}
