use dof100_native_host::period_inventory::{
    calendar, classify, visible, voucher_days, write_remaining_inventory,
};
use serde_json::Value;

#[test]
#[ignore = "requires actual pinned C# inventory readers; GitHub Actions only"]
fn actual_csharp_inventory_period_and_expiration_readers() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual C# source result");
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["CargoPeriods"];
    assert_eq!(data["Schema"], 1);
    assert_eq!(
        data["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let rules = data["ItemRules"].as_array().unwrap();
    assert!(
        rules.len() > 300,
        "complete predicates and exterior boundaries"
    );
    let mut covered = 0;
    for rule in rules {
        let item = rule["Item"].as_i64().unwrap();
        let mask = rule["Mask"].as_u64().unwrap() as u16;
        assert_eq!(
            classify(item),
            mask,
            "original deletion families for {item}"
        );
        assert_eq!(
            voucher_days(item),
            rule["VoucherDays"].as_i64().unwrap() as i32,
            "original usable period for {item}"
        );
        covered |= mask;
    }
    assert_eq!(
        covered, 255,
        "all eight original deletion/expiration families"
    );
    let calendars = data["CalendarCases"].as_array().unwrap();
    assert_eq!(calendars.len(), 33);
    for case in calendars {
        let now = case["Now"].as_i64().unwrap();
        assert_eq!(
            serde_json::to_value(calendar(now)).unwrap(),
            case["Calendar"],
            "original CN06 day/Thursday/Saturday/Monday/month at {now}"
        );
    }
    let visibility = data["VisibilityCases"].as_array().unwrap();
    assert!(visibility.len() > 400);
    let expiry = data["ExpiryCases"].as_array().unwrap();
    assert_eq!(expiry.len(), 576);
    for cases in [visibility, expiry] {
        for case in cases {
            assert_eq!(
                visible(
                    &case["State"],
                    case["Slot"].as_i64().unwrap() as i32,
                    case["Item"].as_i64().unwrap(),
                    case["Cargo"].as_bool().unwrap(),
                    case["Now"].as_i64().unwrap(),
                ),
                case["Visible"].as_bool().unwrap(),
                "actual original inventory reader {}",
                case["Name"]
            );
        }
    }
    let authority = data["AuthorityCases"].as_array().unwrap();
    assert_eq!(authority.len(), 88);
    for case in authority {
        assert_eq!(
            dof100_native_host::inventory::validate_fixed_slot_metadata(&case["State"]).is_ok(),
            case["Readable"].as_bool().unwrap(),
            "original shared-material authority audit {}",
            case["State"]
        );
    }
    let writes = data["RemainingWrites"].as_array().unwrap();
    assert_eq!(writes.len(), 606);
    let mut writer_rollbacks = 0;
    let mut rejected = 0;
    for case in writes {
        let items = case["Items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| {
                let row = row.as_array().unwrap();
                (
                    row[0].as_i64().unwrap() as i32,
                    row[1].as_i64().unwrap(),
                    row[2].as_i64().unwrap(),
                )
            })
            .collect::<Vec<_>>();
        let actual =
            write_remaining_inventory(&case["State"], &items, case["Now"].as_i64().unwrap());
        if !case["RemovalAllowed"].as_bool().unwrap() {
            assert_eq!(
                actual,
                Err(dof100_native_host::store::StoreError::InvalidRecord),
                "new receipt/quantity is outside the removal writer {}",
                case["Name"]
            );
            rejected += 1;
            continue;
        }
        assert_eq!(
            actual.unwrap(),
            case["Output"],
            "actual private WithInventory removal {}",
            case["Name"]
        );
        if case["ReturnedOriginal"].as_bool().unwrap() {
            writer_rollbacks += 1;
        }
    }
    assert_eq!(rejected, 13);
    assert!(
        writer_rollbacks >= 20,
        "actual malformed-array whole-writer rollbacks covered"
    );
    println!(
        "NATIVE_CARGO_PERIOD_CSHARP_PASS rules={} calendars={} visibility={} expiry={} authority={} remaining-writes={} removal-reject={} writer-rollback={} families=complete json=element,node boundary=CN06",
        rules.len(),
        calendars.len(),
        visibility.len(),
        expiry.len(),
        authority.len(),
        writes.len(),
        rejected,
        writer_rollbacks
    );
}

#[test]
#[ignore = "requires actual pinned C# revival aggregation and private WithInventory; GitHub Actions only"]
fn actual_csharp_revival_coin_inventory_writer() {
    use dof100_native_host::period_inventory::{effective_inventory, write_revival_inventory};
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").expect("actual C# source result");
    assert!(std::fs::metadata(&path).unwrap().len() < 134_217_728);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["CargoPeriods"];
    assert_eq!(
        data["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    let cases = data["RevivalWrites"].as_array().unwrap();
    assert_eq!(cases.len(), 52);
    let mut overflow = 0;
    let mut rollback = 0;
    let mut allowed = 0;
    for case in cases {
        let now = case["Now"].as_i64().unwrap();
        let before = effective_inventory(&case["State"], now);
        let rows = before
            .iter()
            .map(|i| [i64::from(i.0), i.1, i.2])
            .collect::<Vec<_>>();
        assert_eq!(
            serde_json::to_value(rows).unwrap(),
            case["Before"],
            "source tolerant getter {}",
            case["Name"]
        );
        let actual = write_revival_inventory(&case["State"], now);
        if case["Allowed"].as_bool().unwrap() {
            allowed += 1;
            assert_eq!(
                actual.unwrap(),
                case["Output"],
                "source coin canonicalization/WithInventory {}",
                case["Name"]
            );
            rollback += usize::from(case["ReturnedOriginal"].as_bool().unwrap());
        } else {
            assert_eq!(
                actual,
                Err(dof100_native_host::store::StoreError::InvalidRecord),
                "source absent coin/checked overflow {}",
                case["Name"]
            );
        }
        overflow += usize::from(case["Overflow"].as_bool().unwrap());
    }
    assert_eq!(overflow, 1);
    assert_eq!(rollback, 2);
    assert!(allowed > 30);
    println!(
        "NATIVE_REVIVAL_INVENTORY_CSHARP_PASS cases={} overflow={} rollback={} allowed={}",
        cases.len(),
        overflow,
        rollback,
        allowed
    );
}
