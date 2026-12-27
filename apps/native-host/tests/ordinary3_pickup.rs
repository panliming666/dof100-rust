use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    ordinary3_pickup::{OrdinaryPickupContext, plan43, plan43_grant},
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::Value;

#[test]
#[ignore = "actual C# ordinary3 C43 receipts, bag placement and SQL rejection; GitHub Actions only"]
fn actual_csharp_ordinary_three_pickup_receipts_bag_title_and_rollback() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["OrdinaryThreePickup"];
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 28);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let mut count = 0;
    let mut candidates = 0;
    let mut failed = 0;
    let mut title = 0;
    let mut gold = 0;
    let mut replayed = 0;
    let mut rejected = 0;
    for family in cases {
        for case in family["Commands"].as_array().unwrap() {
            let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["SelectedAfter"].clone()).unwrap();
            let before: RoomRuntime =
                serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
            let after: RoomRuntime = serde_json::from_value(case["AfterRuntime"].clone()).unwrap();
            let snapshot = NativeAccountSnapshot {
                revision: 0,
                account: account.clone(),
                characters: vec![row.clone()],
                globals: case["BeforeWorld"].clone(),
            };
            // Export actual configured dependencies rather than pretending all
            // pickups have no document or account-side effects.
            assert_eq!(
                case["JourneyVisible"], false,
                "this fixture's explicit inactive Journey scope"
            );
            assert_eq!(case["PickupRules"], serde_json::json!([]));
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let store_ok = case["StoreOk"].as_bool().unwrap();
            let frames = case["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| STANDARD.decode(v.as_str().unwrap()).unwrap())
                .collect::<Vec<_>>();
            let mut example = None;
            let matched=(case["Now"].as_i64().unwrap()..=case["ClockAfter"].as_i64().unwrap()).any(|now|{
                let context=OrdinaryPickupContext{runtime:&before,current_owner:case["CurrentOwner"].as_bool().unwrap(),now,journey_visible:case["JourneyVisible"].as_bool().unwrap(),pickup_rules:&case["PickupRules"],store_ok};
                let actual=plan43(&snapshot,&row,&body,&context).unwrap_or_else(|error|panic!("source C43 {} at {now} returned {error:?}",case["Name"]));
                let grant=plan43_grant(&snapshot,&row,&body,&context).unwrap();assert_eq!(grant.character,actual.character);assert_eq!(grant.globals,actual.globals);assert_eq!(grant.runtime,actual.runtime);assert_eq!(grant.packets.iter().map(|p|(p.class,p.opcode,&p.body,p.compressed)).collect::<Vec<_>>(),actual.packets.iter().map(|p|(p.class,p.opcode,&p.body,p.compressed)).collect::<Vec<_>>());assert_eq!(grant.journey_item_trigger,actual.journey_item_trigger);
                let expected_trigger = body.get(..4).and_then(|key| {
                    let key = u32::from_le_bytes(key.try_into().unwrap());
                    let old = before.ground_drops.get(&key)?;
                    let new = after.ground_drops.get(&key)?;
                    if old.picked || !new.picked {
                        return None;
                    }
                    if old.item != 0 {
                        return Some(old.item);
                    }
                    let gold = |row: &CharacterRecord| row.state().unwrap()["gold"].as_i64().unwrap_or(0).max(0);
                    (old.count > 0 && gold(&expected) > gold(&row)).then_some(0)
                });
                assert_eq!(actual.journey_item_trigger, expected_trigger, "original exact post-grant hook point {}", case["Name"]);
                let packets=actual.packets.iter().zip(&frames).map(|(packet,frame)|encode_native_server_packet(MessageKey{class:packet.class,opcode:packet.opcode},u16::from_le_bytes(frame[11..13].try_into().unwrap()),&packet.body,packet.compressed).unwrap()).collect::<Vec<_>>();
                let matched=actual.character.state().unwrap()==expected.state().unwrap()&&actual.runtime==after&&actual.globals==case["AfterWorld"]&&actual.packets.len()==frames.len()&&packets==frames;
                if example.is_none(){example=Some((serde_json::json!({"role":actual.character,"world":actual.globals,"runtime":actual.runtime,"packets":packets}),actual.candidate.is_some()));}matched
            });
            assert!(
                matched,
                "full original C43 {} expected-role={} expected-world={} expected-runtime={} expected-frames={:?} sample={:?}",
                case["Name"],
                case["SelectedAfter"],
                case["AfterWorld"],
                case["AfterRuntime"],
                frames,
                example
            );
            let is_candidate = example.as_ref().unwrap().1;
            if is_candidate {
                candidates += 1;
            }
            if !store_ok {
                failed += 1;
                assert!(is_candidate);
                assert_eq!(
                    case["PhysicalBeforeRow"], case["PhysicalAfterRow"],
                    "original trigger/stale failure preserves all physical data"
                );
                assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
                assert_eq!(before, after);
            }
            assert_eq!(
                case["MailboxBefore"], case["MailboxAfter"],
                "inactive Journey and empty operating rules preserve the entire document"
            );
            if row.state().unwrap()["title_actions"] != expected.state().unwrap()["title_actions"] {
                title += 1;
            }
            if case["BeforeWorld"] != case["AfterWorld"] {
                gold += 1;
            }
            if !is_candidate
                && frames
                    .iter()
                    .any(|f| f[0] == 1 && u16::from_le_bytes([f[1], f[2]]) == 43 && f[16..] == [1])
            {
                replayed += 1;
            }
            if frames.iter().any(|f| {
                f[0] == 1 && u16::from_le_bytes([f[1], f[2]]) == 43 && f[16..] == [0, 22, 0]
            }) {
                rejected += 1;
            }
            count += 1;
        }
    }
    assert_eq!(
        count,
        56 + 2 * (data["Items"].as_array().unwrap().len() - 1)
    );
    assert_eq!(failed, 2);
    assert!(title > 0 && gold > 0 && replayed > 10 && rejected >= 8);
    println!(
        "RUST_ORDINARY3_PICKUP_SOURCE_PASS families={} commands={count} candidates={candidates} rollback-stale={failed} title={title} gold-world={gold} replay={replayed} rejected={rejected} original-all-item-rules={} document=unchanged",
        cases.len(),
        data["Items"].as_array().unwrap().len()
    );
}
