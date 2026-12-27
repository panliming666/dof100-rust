use dof100_native_host::{
    journey::{JourneyContext, JourneyFact, JourneyView, NativeJourneyCatalog, service_day},
    store::CharacterRecord,
};
use serde_json::Value;

fn shown(value: &Value) -> Option<JourneyView> {
    (!value.is_null()).then(|| serde_json::from_value(value.clone()).unwrap())
}
#[test]
#[ignore = "actual original journey fact writer, activity switches and document failures; GitHub Actions only"]
fn actual_csharp_journey_login_fatigue_pickup_legacy_rollover_and_save_failure() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["Journey"];
    let resource: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/journey-catalog.json"
    ))
    .unwrap();
    assert_eq!(resource, data["Metadata"]);
    let catalog = NativeJourneyCatalog::pinned().unwrap();
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 92);
    let (
        mut changed,
        mut unchanged,
        mut errors,
        mut failed,
        mut gold,
        mut equipment,
        mut login,
        mut fatigue,
    ) = (0, 0, 0, 0, 0, 0, 0, 0);
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let view = shown(&case["ShownBefore"]);
        let context = JourneyContext {
            owner: case["Owner"].as_str().unwrap(),
            selected: case["Selected"].as_bool().unwrap(),
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            visible389: case["Visible389"].as_bool().unwrap(),
            entered: case["Entered"].as_bool().unwrap(),
            forest: case["Forest"].as_bool().unwrap(),
            count: case["Count"].as_i64().unwrap() as i32,
            shown: view.as_ref(),
        };
        let item = case["Item"].as_i64().unwrap();
        let fact = match case["Fact"].as_str().unwrap() {
            "Login" => JourneyFact::Login,
            "Fatigue" => JourneyFact::Fatigue,
            "Pickup" => JourneyFact::Pickup(item),
            _ => panic!("unknown source fact"),
        };
        if item != 0 {
            let (worn, rarity) = catalog.equipment(item);
            assert_eq!(i64::from(worn), case["WornSlot"].as_i64().unwrap());
            if worn >= 0 {
                assert_eq!(i64::from(rarity), case["Rarity"].as_i64().unwrap());
            }
        }
        let begin = case["Now"].as_i64().unwrap();
        let end = case["ClockAfter"].as_i64().unwrap();
        assert!((begin..=begin + 30).contains(&end));
        assert_eq!(case["WorldIndex"], case["AfterWorldIndex"]);
        assert_eq!(
            case["FrameBytes"], 0,
            "facts only invalidate a view; they do not publish N1292/N1785"
        );
        let before = &case["BeforeDocument"];
        let after = &case["AfterDocument"];
        let fault = case["Fault"].as_bool().unwrap();
        let selected=(begin..=end).find_map(|now|{
            let candidate=catalog.plan_fact(Some(before),&row,&context,fact,now);
            if !case["Error"].is_null(){return candidate.is_err().then_some((now,candidate));}
            match &candidate{
                Ok(None) if before==after&&view==shown(&case["ShownAfter"])=>Some((now,candidate)),
                Ok(Some(change)) if fault&&before==after&&view==shown(&case["ShownAfter"])=>{assert_ne!(change.document,*before);Some((now,candidate))},
                Ok(Some(change)) if !fault&&change.document==*after&&change.shown==shown(&case["ShownAfter"])=>Some((now,candidate)),
                _=>None,
            }
        }).unwrap_or_else(||panic!("original journey mismatch {} fact={} variant={} before={} after={} shown-before={} shown-after={}",case["Name"],case["Fact"],case["Variant"],before,after,case["ShownBefore"],case["ShownAfter"]));
        if !case["Error"].is_null() {
            assert!(selected.1.is_err());
            assert_eq!(before, after);
            assert_eq!(
                case["BeforeDocumentRevision"],
                case["AfterDocumentRevision"]
            );
            errors += 1;
            continue;
        }
        let result = selected.1.unwrap();
        match result {
            None => {
                unchanged += 1;
                assert_eq!(
                    case["BeforeDocumentRevision"],
                    case["AfterDocumentRevision"]
                );
            }
            Some(change) => {
                assert_eq!(
                    change.document["Festivals"]["journey_other_owner"],
                    before["Festivals"]["journey_other_owner"]
                );
                let book = &change.document["Festivals"][&row.account_id]["Journey"];
                assert_eq!(book["Version"].as_i64().unwrap(), change.version);
                if fault {
                    failed += 1;
                    assert_eq!(
                        case["BeforeDocumentRevision"],
                        case["AfterDocumentRevision"]
                    );
                } else {
                    changed += 1;
                    assert_eq!(
                        case["AfterDocumentRevision"].as_i64().unwrap(),
                        case["BeforeDocumentRevision"].as_i64().unwrap() + 1
                    );
                    match fact {
                        JourneyFact::Login => login += 1,
                        JourneyFact::Fatigue => fatigue += 1,
                        JourneyFact::Pickup(0) => gold += 1,
                        JourneyFact::Pickup(_) => equipment += 1,
                    };
                }
                if case["Variant"] == 12 {
                    let old = before["Festivals"][&row.account_id]["Journey"]["Progress"][7]
                        .as_i64()
                        .unwrap();
                    assert_eq!(
                        book["Progress"][7].as_i64().unwrap(),
                        old.wrapping_add(1),
                        "Pickup count is a positive gate, not an item quantity multiplier"
                    );
                }
                if case["Variant"] == 41 {
                    assert_eq!(change.document["History"].as_array().unwrap().len(), 2000);
                    assert_eq!(change.document["History"][0]["Id"], 3);
                }
                if case["Variant"] == 35 {
                    assert_eq!(book["LoginDay"], service_day(selected.0).unwrap());
                    assert!(
                        !context.entered && context.forest,
                        "login ignores pickup-only entry/forest guards"
                    );
                }
            }
        }
    }
    assert_eq!(errors, 4);
    assert_eq!(failed, 1);
    assert!(
        changed > 40
            && unchanged > 20
            && gold > 10
            && equipment >= 12
            && login == 1
            && fatigue == 6
    );
    println!(
        "NATIVE_JOURNEY_FACTS_CSHARP_PASS cases=92 changed={changed} unchanged={unchanged} source-load-errors=4 real-save-failure=1 gold={gold} equip={equipment} login=1 fatigue=6 metadata-equipment=82014 signed-overflow=source owner-isolation=exact shown-invalidation=source no-extra-packets=exact history=last2000"
    );
}
