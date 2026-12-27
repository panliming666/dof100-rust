use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    journey::{JourneyContext, JourneyFact, JourneyView, NativeJourneyCatalog, service_day},
    store::CharacterRecord,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::Value;

fn shown(value: &Value) -> Option<JourneyView> {
    (!value.is_null()).then(|| serde_json::from_value(value.clone()).unwrap())
}
#[test]
#[ignore = "actual original journey fact writer, activity switches and document failures; GitHub Actions only"]
fn actual_csharp_journey_login_fatigue_pickup_legacy_rollover_and_save_failure() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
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

#[test]
#[ignore = "actual original Journey UI publisher, rollover login and independent sync failures; GitHub Actions only"]
fn actual_csharp_journey_windows_rollover_cache_and_two_document_boundaries() {
    use dof100_native_host::{
        journey::{JourneyPublishContext, PublishDecision, publish_decision},
        town_entry::EntryPacket,
    };
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["JourneyProjection"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 70);
    let catalog = NativeJourneyCatalog::pinned().unwrap();
    let (mut windows, mut skipped, mut writes, mut two_writes, mut saved_login_failed_sync) =
        (0, 0, 0, 0, 0);
    for case in cases {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let old_shown = shown(&case["ShownBefore"]);
        let now = case["Now"].as_i64().unwrap();
        let end = case["ClockAfter"].as_i64().unwrap();
        assert!((now..=now + 30).contains(&end));
        assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
        let context = JourneyPublishContext {
            phase: case["Phase"].as_str().unwrap(),
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            visible312_389: case["Visible312389"].as_bool().unwrap(),
            shown: old_shown.as_ref(),
            schedule: case["Schedule"].as_i64().unwrap(),
            dismantled: case["Dismantled"].as_i64().unwrap(),
            rollover: case["Rollover"].as_bool().unwrap(),
        };
        let before = &case["BeforeDocument"];
        let fault = case["Fault"].as_bool().unwrap();
        let after = &case["AfterDocument"];
        let source_frames = case["Frames"].as_array().unwrap();
        let mut selected = None;
        for tick in now..=end {
            let mut document = before.clone();
            let mut count = 0;
            let (view, packets): (_, Vec<EntryPacket>) =
                match publish_decision(Some(&row), &context, tick).unwrap() {
                    PublishDecision::Clear => (None, Vec::new()),
                    PublishDecision::Unchanged => (old_shown.clone(), Vec::new()),
                    PublishDecision::Refresh { login } => {
                        if login {
                            let login_context = JourneyContext {
                                owner: &row.account_id,
                                selected: true,
                                current_owner: true,
                                visible389: context.visible312_389,
                                entered: false,
                                forest: false,
                                count: 1,
                                shown: old_shown.as_ref(),
                            };
                            if let Some(change) = catalog
                                .plan_fact(
                                    Some(&document),
                                    &row,
                                    &login_context,
                                    JourneyFact::Login,
                                    tick,
                                )
                                .unwrap()
                            {
                                document = change.document;
                                count += 1;
                            }
                        }
                        let projection = catalog
                            .projection(
                                Some(&document),
                                &row,
                                tick,
                                context.schedule,
                                context.dismantled,
                            )
                            .unwrap();
                        if let Some(change) = projection.change {
                            if fault {
                                (None, Vec::new())
                            } else {
                                document = change;
                                count += 1;
                                (projection.shown, projection.packets)
                            }
                        } else {
                            (projection.shown, projection.packets)
                        }
                    }
                };
            if document == *after
                && view == shown(&case["ShownAfter"])
                && packets.len() == source_frames.len()
            {
                selected = Some((packets, count));
                break;
            }
        }
        let(packets,count)=selected.unwrap_or_else(||panic!("original publisher state/caches mismatch {} before={} after={} shown-before={} shown-after={}",case["Name"],before,after,case["ShownBefore"],case["ShownAfter"]));
        assert_eq!(
            case["AfterDocumentRevision"].as_i64().unwrap(),
            case["BeforeDocumentRevision"].as_i64().unwrap() + count
        );
        writes += count;
        for (packet, source) in packets.iter().zip(source_frames) {
            let bytes = STANDARD.decode(source.as_str().unwrap()).unwrap();
            let seq = u16::from_le_bytes(bytes[11..13].try_into().unwrap());
            let native = encode_native_server_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                seq,
                &packet.body,
                packet.compressed,
            )
            .unwrap();
            assert_eq!(
                native, bytes,
                "every original Journey window byte {} op{}",
                case["Name"], packet.opcode
            );
        }
        if packets.is_empty() {
            skipped += 1;
        } else {
            windows += 1;
            assert_eq!(
                packets.iter().map(|p| p.opcode).collect::<Vec<_>>(),
                [1292, 1785]
            );
            assert_eq!((packets[0].body.len(), packets[1].body.len()), (37, 78));
        }
        if case["Variant"] == 31 && case["Command"] == 0 {
            assert_eq!(count, 2);
            two_writes += 1;
        }
        if case["Variant"] == 32 && case["Command"] == 0 {
            assert_eq!(count, 1);
            assert!(packets.is_empty());
            assert!(case["ShownAfter"].is_null());
            assert_eq!(
                after["Festivals"][&row.account_id]["Journey"]["DismantledApplied"],
                9
            );
            saved_login_failed_sync += 1;
        }
    }
    assert!(windows > 20 && skipped > 20);
    assert_eq!((writes, two_writes, saved_login_failed_sync), (8, 1, 1));
    println!(
        "NATIVE_JOURNEY_PROJECTION_CSHARP_PASS cases=70 windows={windows} skipped={skipped} original1292=37B original1785=78B writes=8 two-independent-writes=1 first-write-preserved-on-second-failure=1 cache-skip=source unreadable=hidden master-max-edge=source"
    );
}

fn gold(row: &CharacterRecord) -> i64 {
    row.state()
        .unwrap()
        .get("gold")
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .max(0) as i64
}
fn held(row: &CharacterRecord, item: i64) -> i64 {
    row.state().unwrap()["inventory"]
        .as_array()
        .map_or(0, |items| {
            items
                .iter()
                .filter(|row| row[1].as_i64() == Some(item))
                .map(|row| row[2].as_i64().unwrap())
                .sum()
        })
}
#[test]
#[ignore = "actual C43 after ordinary/tutorial entry and independent Journey document failure; GitHub Actions only"]
fn actual_csharp_journey_pickup_grant_first_failure_repeat_and_fixed_tutorial_paths() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let families = source["Game"]["JourneyPickup"]["Cases"].as_array().unwrap();
    assert_eq!(families.len(), 10);
    let catalog = NativeJourneyCatalog::pinned().unwrap();
    let (mut commands, mut committed, mut failed, mut tutorial, mut repeats, mut receipts) =
        (0, 0, 0, 0, 0, 0);
    for family in families {
        let variant = family["Variant"].as_u64().unwrap();
        let is_tutorial = family["Tutorial"].as_bool().unwrap();
        let calls = family["Commands"].as_array().unwrap();
        assert_eq!(calls.len(), if matches!(variant, 3 | 4) { 3 } else { 2 });
        let first_book = &calls[0]["BeforeDocument"]["Festivals"]
            [calls[0]["Row"]["AccountId"].as_str().unwrap()]["Journey"];
        if variant != 5 {
            assert!(
                first_book["Progress"][0].as_i64().unwrap() > 0,
                "real active C4 performed the original Login fact"
            );
        }
        for (index, case) in calls.iter().enumerate() {
            commands += 1;
            let before: CharacterRecord =
                serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
            let after: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let key = case["Key"].as_u64().unwrap().to_string();
            let drop = &case["BeforeRuntime"]["GroundDrops"][&key];
            let item = if is_tutorial {
                0
            } else {
                drop["Item"].as_i64().unwrap()
            };
            let was_picked = if is_tutorial {
                case["BeforeRuntime"]["PickedDrops"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|key| key == case["Key"])
            } else {
                drop["Picked"].as_bool().unwrap()
            };
            let new_delta = if item == 0 {
                gold(&after) > gold(&before)
            } else {
                held(&after, item) > held(&before, item)
            };
            let invoked = !is_tutorial && !was_picked && new_delta;
            let old_view = shown(&case["ShownBefore"]);
            let context = JourneyContext {
                owner: &after.account_id,
                selected: true,
                current_owner: true,
                visible389: case["Visible389"].as_bool().unwrap(),
                entered: case["BeforeRuntime"]["DungeonEnteredAtTicks"]
                    .as_i64()
                    .unwrap()
                    != 0,
                forest: false,
                count: 1,
                shown: old_view.as_ref(),
            };
            let doc = &case["BeforeDocument"];
            let plan = if invoked {
                catalog
                    .plan_fact(
                        Some(doc),
                        &after,
                        &context,
                        JourneyFact::Pickup(item),
                        case["Now"].as_i64().unwrap(),
                    )
                    .unwrap()
            } else {
                None
            };
            match plan {
                Some(change) if case["Fault"] == true => {
                    assert_ne!(change.document, *doc);
                    failed += 1;
                    assert_eq!(case["AfterDocument"], *doc);
                    assert_eq!(
                        case["BeforeDocumentRevision"],
                        case["AfterDocumentRevision"]
                    );
                    assert!(new_delta);
                    assert_eq!(old_view, shown(&case["ShownAfter"]));
                    assert_eq!(case["AfterRuntime"]["GroundDrops"][&key]["Picked"], true);
                }
                Some(change) => {
                    committed += 1;
                    assert_eq!(change.document, case["AfterDocument"]);
                    assert_eq!(change.shown, shown(&case["ShownAfter"]));
                    assert_eq!(
                        case["AfterDocumentRevision"].as_i64().unwrap(),
                        case["BeforeDocumentRevision"].as_i64().unwrap() + 1
                    );
                }
                None => {
                    assert_eq!(case["AfterDocument"], *doc);
                    assert_eq!(
                        case["BeforeDocumentRevision"],
                        case["AfterDocumentRevision"]
                    );
                    assert_eq!(old_view, shown(&case["ShownAfter"]));
                }
            }
            if is_tutorial {
                tutorial += 1;
                assert_eq!(case["BeforeRuntime"]["DungeonId"], 7115);
                assert!(case["Visible389"].as_bool().unwrap());
                if index == 0 {
                    assert!(new_delta);
                    assert!(
                        catalog
                            .plan_fact(
                                Some(doc),
                                &after,
                                &context,
                                JourneyFact::Pickup(0),
                                case["Now"].as_i64().unwrap()
                            )
                            .unwrap()
                            .is_some(),
                        "Journey has no blanket tutorial exclusion; the original fixed-gold caller omits the hook"
                    );
                }
            }
            if index == 1 {
                repeats += 1;
                assert!(!new_delta);
            }
            if matches!(variant, 8 | 9) {
                receipts += 1;
                assert!(!invoked && !new_delta);
            }
            let frames = case["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|frame| STANDARD.decode(frame.as_str().unwrap()).unwrap())
                .collect::<Vec<_>>();
            assert!(
                !frames.iter().any(|frame| frame[0] == 0
                    && matches!(u16::from_le_bytes([frame[1], frame[2]]), 1292 | 1785)),
                "C43 only marks JourneyShown.Refresh; it does not publish the panel"
            );
            if variant == 9 {
                assert_eq!(&frames[0][16..], &[0, 22, 0]);
            } else {
                assert_eq!(&frames[0][16..], &[1]);
            }
        }
    }
    assert_eq!(
        (commands, committed, failed, tutorial, repeats, receipts),
        (22, 4, 2, 4, 10, 4)
    );
    println!(
        "NATIVE_JOURNEY_PICKUP_BOUNDARY_CSHARP_PASS families=10 commands=22 source-active389=true default-closed=actual new-docs=4 role-first-doc-failures=2 repeat=10 no-compensating-retry=source receipt-no-delta=4 fixed7115=4 no-blanket-tutorial-exclusion=verified no-extra-panel-packets=exact"
    );
}
