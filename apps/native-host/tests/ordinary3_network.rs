use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    adventure_session::{AdventureProgress, AdventureSession},
    journey::{JourneyContext, JourneyFact, JourneyView, NativeJourneyCatalog},
    ordinary3_combat::{LootItem, OrdinaryCombatContext, plan39_with_outcome},
    ordinary3_network::{
        CombatSaveBoundary, OrdinaryNetworkContext, abort_pickup_document_load, after_core,
        combat_save_boundary,
    },
    ordinary3_pickup::{OrdinaryPickupContext, plan43_grant},
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    town_entry::EntryPacket,
    tutorial_combat::CombatEntropy,
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::Value;
use std::io::Read;
#[path = "support/native_world.rs"]
mod native_world;

fn frames_match(packets: &[EntryPacket], frames: &[Value]) -> bool {
    packets.len() == frames.len()
        && packets.iter().zip(frames).all(|(packet, frame)| {
            let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
            let encoded = encode_native_server_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                &packet.body,
                packet.compressed,
            )
            .unwrap();
            if packet.class == 0 && packet.opcode == 342 {
                let mut actual = Vec::new();
                let mut expected = Vec::new();
                flate2::read::ZlibDecoder::new(&encoded[16..])
                    .read_to_end(&mut actual)
                    .unwrap();
                flate2::read::ZlibDecoder::new(&frame[16..])
                    .read_to_end(&mut expected)
                    .unwrap();
                encoded[..3] == frame[..3] && encoded[7..16] == frame[7..16] && actual == expected
            } else {
                encoded == frame
            }
        })
}

#[test]
#[ignore = "actual original C43 assets precede malformed Journey mailbox load/type failure and socket close; Actions only"]
fn actual_csharp_ordinary_three_pickup_document_load_failure_retains_assets_before_close() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["OrdinaryThreePickupLoadFailures"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 6);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let mut gold = 0;
    let mut equipment = 0;
    for case in cases {
        assert!(case["Failure"].as_str().is_some());
        assert_eq!(case["ForcedCacheMiss"], true);
        assert_eq!(case["DocumentPresent"], true);
        assert_eq!(case["JourneyVisible"], true);
        assert!(case["Frames"].as_array().unwrap().is_empty());
        assert!(case["PublishTrace"].as_array().unwrap().is_empty());
        let row: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let expected: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let expected_runtime: RoomRuntime =
            serde_json::from_value(case["RuntimeAfter"].clone()).unwrap();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            globals: case["BeforeWorld"].clone(),
            account: account.clone(),
            characters: serde_json::from_value(case["SourceOwnerRoster"].clone()).unwrap(),
        };
        let start = case["Now"].as_i64().unwrap();
        let end = case["ClockAfter"].as_i64().unwrap();
        assert!((start..=start + 60).contains(&end));
        let mut sample = None;
        let matched=(start..=end).any(|now|{
            let grant=plan43_grant(&snapshot,&row,&body,&OrdinaryPickupContext{runtime:&runtime,current_owner:true,now,journey_visible:true,pickup_rules:&case["PickupRules"],store_ok:true}).unwrap();let item=grant.journey_item_trigger.expect("original UpdateJourney call occurs after real grant and Picked assignment");
            // Explicit JSON null is a present but invalid document, not a
            // missing row eligible for a brand-new default auction state.
            assert!(NativeJourneyCatalog::pinned().unwrap().plan_fact(Some(&case["MailboxBefore"]),&grant.character,&JourneyContext{owner:&row.account_id,selected:true,current_owner:true,visible389:true,entered:grant.runtime.dungeon_entered_at_ticks!=0,forest:false,count:1,shown:None},JourneyFact::Pickup(item),now).is_err());
            let aborted=abort_pickup_document_load(grant).unwrap();assert!(aborted.close_transport);assert!(aborted.packets.is_empty());
            let same=aborted.character.state().unwrap()==expected.state().unwrap()&&aborted.runtime==expected_runtime&&native_world::normalized(aborted.globals.clone())==native_world::normalized(case["AfterWorld"].clone());if sample.is_none(){sample=Some(serde_json::json!({"row":aborted.character,"world":aborted.globals,"runtime":aborted.runtime}));}same
        });
        assert!(
            matched,
            "original C43 document load abort {} retained-row={} retained-world={} retained-runtime={} candidate={sample:?}",
            case["Name"], case["PhysicalAfterRow"], case["AfterWorld"], case["RuntimeAfter"]
        );
        assert_eq!(
            case["MailboxBefore"], case["MailboxAfter"],
            "bad source document is preserved, not silently replaced"
        );
        assert_eq!(
            case["AdventureBefore"], case["AdventureAfter"],
            "unhandled load failure skips full-dispatch post-hooks"
        );
        assert_eq!(case["ShownBefore"], case["ShownAfter"]);
        assert!(case["AfterRevision"].as_i64().unwrap() > case["BeforeRevision"].as_i64().unwrap());
        let key = u32::from_le_bytes(body[..4].try_into().unwrap());
        assert!(!runtime.ground_drops[&key].picked);
        assert!(expected_runtime.ground_drops[&key].picked);
        if runtime.ground_drops[&key].item == 0 {
            assert!(
                expected.state().unwrap()["gold"].as_i64().unwrap()
                    > row.state().unwrap()["gold"].as_i64().unwrap()
            );
            gold += 1;
        } else {
            assert_ne!(
                expected.state().unwrap()["inventory"],
                row.state().unwrap()["inventory"]
            );
            equipment += 1;
        }
    }
    assert_eq!((gold, equipment), (3, 3));
    println!(
        "NATIVE_ORDINARY3_PICKUP_LOAD_FAILURE_CSHARP_PASS cases=6 gold={gold} equipment={equipment} retained-role=true no-ACK=true post-hooks-skipped=true close-transport=true"
    );
}

#[test]
#[ignore = "actual original full C43 role/world/Journey failures and independent account HUD suffix; Actions only"]
fn actual_csharp_ordinary_three_full_pickup_asset_and_journey_save_failures() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let families = source["Game"]["OrdinaryThreePickupNetworkFailures"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(families.len(), 6);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let mut count = 0;
    let mut asset_failures = 0;
    let mut journey_failures = 0;
    let mut grants = 0;
    let mut replayed = 0;
    let mut challenge_updates = 0;
    for family in families {
        let cases = family["Commands"].as_array().unwrap();
        assert_eq!(cases.len(), 2);
        for case in cases {
            let row: CharacterRecord =
                serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let runtime: RoomRuntime =
                serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
            let expected_runtime: RoomRuntime =
                serde_json::from_value(case["RuntimeAfter"].clone()).unwrap();
            let snapshot = NativeAccountSnapshot {
                revision: 0,
                globals: case["BeforeWorld"].clone(),
                account: account.clone(),
                characters: serde_json::from_value(case["SourceOwnerRoster"].clone()).unwrap(),
            };
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let target = case["Target"].as_str().unwrap();
            let fault = case["Fault"].as_bool().unwrap();
            let store_ok = !fault || target == "document";
            let start = case["Now"].as_i64().unwrap();
            let end = case["ClockAfter"].as_i64().unwrap();
            assert!((start..=start + 60).contains(&end));
            let old = &case["AdventureBefore"];
            let mut cache = AdventureSession::from_snapshot(&snapshot, row.id, start).unwrap();
            cache.owner = old["AdventureOwner"].as_u64().unwrap().try_into().unwrap();
            cache.day = old["AdventureDay"].as_i64().unwrap().try_into().unwrap();
            cache.progress = serde_json::from_value(old["Adventure"].clone()).unwrap();
            cache.mastery_level = old["ChallengeMasteryLevel"]
                .as_u64()
                .unwrap()
                .try_into()
                .unwrap();
            cache.last_mastery_experience = old["LastMasteryExperience"].as_u64().unwrap();
            let shown: Option<JourneyView> =
                serde_json::from_value(case["ShownBefore"].clone()).unwrap();
            let mut sample = None;
            let matched=(start..=end).any(|now|{
                let core=plan43_grant(&snapshot,&row,&body,&OrdinaryPickupContext{runtime:&runtime,current_owner:case["CurrentOwner"].as_bool().unwrap(),now,journey_visible:case["JourneyVisible"].as_bool().unwrap(),pickup_rules:&case["PickupRules"],store_ok}).unwrap();let mut document=case["MailboxBefore"].clone();let mut next_shown=shown.clone();
                if let Some(item)=core.journey_item_trigger
                    && let Some(change)=NativeJourneyCatalog::pinned().unwrap().plan_fact((!document.is_null()).then_some(&document),&core.character,&JourneyContext{owner:&row.account_id,selected:true,current_owner:case["CurrentOwner"].as_bool().unwrap(),visible389:case["JourneyVisible"].as_bool().unwrap(),entered:core.runtime.dungeon_entered_at_ticks!=0,forest:false,count:1,shown:shown.as_ref()},JourneyFact::Pickup(item),now).unwrap()
                    && !(fault&&target=="document") {document=change.document;next_shown=change.shown;}
                let next=NativeAccountSnapshot{revision:0,globals:core.globals,account:account.clone(),characters:snapshot.characters.iter().map(|r|if r.id==core.character.id{core.character.clone()}else{r.clone()}).collect()};let post=after_core(&next,&core.character,&OrdinaryNetworkContext{before:&row,runtime:&core.runtime,cache:&cache,mailbox:(!document.is_null()).then_some(&document),current_owner:case["CurrentOwner"].as_bool().unwrap(),opcode:43,now,guild:(0,0),core_mastery_experience:None,arad_refresh_at:old["AradRefreshAt"].as_i64().unwrap()}).unwrap();let mut packets=core.packets;packets.extend(post.packets);if let Some(value)=post.mailbox {document=value;}
                let same=post.character.state().unwrap()==expected.state().unwrap()&&core.runtime==expected_runtime&&native_world::normalized(post.globals.clone())==native_world::normalized(case["AfterWorld"].clone())&&frames_match(&packets,case["Frames"].as_array().unwrap())&&document==case["MailboxAfter"]&&serde_json::to_value(next_shown).unwrap()==case["ShownAfter"]&&serde_json::to_value(&post.cache.progress).unwrap()==case["AdventureAfter"]["Adventure"]&&u64::from(post.cache.mastery_level)==case["AdventureAfter"]["ChallengeMasteryLevel"].as_u64().unwrap()&&post.cache.last_mastery_experience==case["AdventureAfter"]["LastMasteryExperience"].as_u64().unwrap();if sample.is_none(){sample=Some(serde_json::json!({"row":post.character,"world":post.globals,"runtime":core.runtime,"document":document,"packets":packets.iter().map(|p|serde_json::json!([p.class,p.opcode,p.body])).collect::<Vec<_>>(),"cache":post.cache.progress}));}same
            });
            assert!(
                matched,
                "full C43 save failure {} expected-row={} expected-world={} expected-runtime={} expected-mailbox={} frames={} candidate={sample:?}",
                case["Name"],
                case["PhysicalAfterRow"],
                case["AfterWorld"],
                case["RuntimeAfter"],
                case["MailboxAfter"],
                case["Frames"]
            );
            let key = u32::from_le_bytes(body[..4].try_into().unwrap());
            let before = &runtime.ground_drops[&key];
            let after = &expected_runtime.ground_drops[&key];
            let frames = case["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                .collect::<Vec<_>>();
            if fault {
                assert_eq!(
                    case["FaultAfter"].as_u64().unwrap(),
                    case["FaultBefore"].as_u64().unwrap() + 1
                );
                if target == "document" {
                    assert!(case["JourneyVisible"].as_bool().unwrap());
                    assert!(after.picked);
                    assert_eq!(case["MailboxBefore"], case["MailboxAfter"]);
                    assert_eq!(case["ShownBefore"], case["ShownAfter"]);
                    assert_eq!(&frames[0][..3], &[1, 43, 0]);
                    assert_eq!(&frames[0][16..], &[1]);
                    journey_failures += 1;
                } else {
                    assert!(!after.picked);
                    assert_eq!(row.state().unwrap(), expected.state().unwrap());
                    assert_eq!(case["BeforeWorld"], case["AfterWorld"]);
                    assert_eq!(&frames[0][16..], &[0, 22, 0]);
                    asset_failures += 1;
                }
            }
            if !before.picked && after.picked {
                grants += 1;
            }
            if before.picked {
                assert_eq!(
                    case["MailboxBefore"], case["MailboxAfter"],
                    "picked repeat never retries lost Journey fact"
                );
                replayed += 1;
            }
            if frames
                .iter()
                .any(|f| f[0] == 0 && u16::from_le_bytes(f[1..3].try_into().unwrap()) == 1765)
            {
                challenge_updates += 1;
            }
            count += 1;
        }
    }
    assert_eq!(
        (count, asset_failures, journey_failures, grants, replayed),
        (12, 4, 2, 6, 2)
    );
    assert!(
        challenge_updates > 0,
        "actual full dispatcher publishes changed gold challenge suffix after the independent core boundary"
    );
    println!(
        "NATIVE_ORDINARY3_PICKUP_NETWORK_FAILURE_CSHARP_PASS cases={count} asset-failures={asset_failures} journey-failures-after-grant={journey_failures} grants={grants} picked-replays={replayed} challenge-HUD={challenge_updates}"
    );
}

#[test]
#[ignore = "actual original selective AddExp/CombatWear role and world SQL failures; Actions only"]
fn actual_csharp_ordinary_three_experience_wear_independent_failures_and_replays() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let families = source["Game"]["OrdinaryThreeNetworkFailures"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(families.len(), 4);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let metadata = &source["Game"]["OrdinaryThreeCombat"];
    let mut count = 0;
    let mut experience_faults = 0;
    let mut wear_faults = 0;
    let mut repeats = 0;
    for family in families {
        let cases = family["Commands"].as_array().unwrap();
        assert_eq!(cases.len(), 2);
        for (index, case) in cases.iter().enumerate() {
            let row: CharacterRecord =
                serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let runtime: RoomRuntime =
                serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
            let expected_runtime: RoomRuntime =
                serde_json::from_value(case["RuntimeAfter"].clone()).unwrap();
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let loot: Vec<LootItem> = serde_json::from_value(case["ObservedLoot"].clone()).unwrap();
            let snapshot = NativeAccountSnapshot {
                revision: 0,
                account: account.clone(),
                globals: case["BeforeWorld"].clone(),
                characters: serde_json::from_value(case["SourceOwnerRoster"].clone()).unwrap(),
            };
            let start = case["Now"].as_i64().unwrap();
            let end = case["ClockAfter"].as_i64().unwrap();
            assert!((start..=start + 60).contains(&end));
            let old = &case["AdventureBefore"];
            let mut cache = AdventureSession::from_snapshot(&snapshot, row.id, start).unwrap();
            cache.owner = old["AdventureOwner"].as_u64().unwrap().try_into().unwrap();
            cache.day = old["AdventureDay"].as_i64().unwrap().try_into().unwrap();
            cache.progress = serde_json::from_value(old["Adventure"].clone()).unwrap();
            cache.last_mastery_experience = old["LastMasteryExperience"].as_u64().unwrap();
            cache.mastery_level = old["ChallengeMasteryLevel"]
                .as_u64()
                .unwrap()
                .try_into()
                .unwrap();
            let fault = index == 0;
            let field = case["Field"].as_str().unwrap();
            assert_eq!(
                case["DiagnosticContinuationAfterCaughtException"],
                !fault && field == "exp",
                "the production socket closes on an uncaught AddExp failure; only the fixture explicitly catches it to inspect later source behavior"
            );
            let outcome = if !fault {
                CombatSaveBoundary::Committed
            } else if field == "exp" {
                CombatSaveBoundary::ExperienceRejected
            } else {
                CombatSaveBoundary::WearRejected
            };
            let mut sample = None;
            let matched=(start..=end).any(|now|CombatEntropy::legal_outcomes().any(|wear|{
                let core=combat_save_boundary(&snapshot,&row,&body,&OrdinaryCombatContext{runtime:&runtime,current_owner:case["CurrentOwner"].as_bool().unwrap(),battle_pass_open:case["BattlePassOpen"].as_bool().unwrap(),now,wear,equipment_percent:metadata["Scales"]["Equipment"].as_i64().unwrap() as i32,world_percent:metadata["Scales"]["World"].as_i64().unwrap() as i32},&loot,outcome).unwrap();
                if fault&&field=="durability"&&core.wear_candidate.is_none(){return false;}
                let mut actual_row=core.character.clone();let mut globals=core.globals.clone();let mut actual_cache=cache.clone();let mut packets=core.packets;
                if core.core_completed {
                    let next=NativeAccountSnapshot{revision:0,account:account.clone(),globals,characters:snapshot.characters.iter().map(|r|if r.id==actual_row.id{actual_row.clone()}else{r.clone()}).collect()};
                    let post=after_core(&next,&actual_row,&OrdinaryNetworkContext{before:&row,runtime:&core.runtime,cache:&cache,mailbox:None,current_owner:case["CurrentOwner"].as_bool().unwrap(),opcode:39,now,guild:(0,0),core_mastery_experience:core.last_mastery_experience,arad_refresh_at:old["AradRefreshAt"].as_i64().unwrap()}).unwrap();
                    actual_row=post.character;globals=post.globals;actual_cache=post.cache;packets.extend(post.packets);
                }
                let same=actual_row.state().unwrap()==expected.state().unwrap()&&core.runtime==expected_runtime&&native_world::normalized(globals.clone())==native_world::normalized(case["AfterWorld"].clone())&&frames_match(&packets,case["Frames"].as_array().unwrap())&&serde_json::to_value(&actual_cache.progress).unwrap()==case["AdventureAfter"]["Adventure"]&&u64::from(actual_cache.mastery_level)==case["AdventureAfter"]["ChallengeMasteryLevel"].as_u64().unwrap()&&actual_cache.last_mastery_experience==case["AdventureAfter"]["LastMasteryExperience"].as_u64().unwrap();
                if sample.is_none(){sample=Some(serde_json::json!({"row":actual_row,"runtime":core.runtime,"world":globals,"cache":actual_cache.progress,"packets":packets.iter().map(|p|serde_json::json!([p.class,p.opcode,p.body])).collect::<Vec<_>>()}));}same
            }));
            assert!(
                matched,
                "actual ordinary3 {} SQL boundary {} expected-row={} expected-world={} expected-runtime={} frames={} candidate={sample:?}",
                case["Target"],
                case["Name"],
                case["PhysicalAfterRow"],
                case["AfterWorld"],
                case["RuntimeAfter"],
                case["Frames"]
            );
            let frames = case["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
                .collect::<Vec<_>>();
            let has = |opcode: u16| {
                frames
                    .iter()
                    .any(|f| f[0] == 0 && u16::from_le_bytes(f[1..3].try_into().unwrap()) == opcode)
            };
            if fault {
                assert_eq!(
                    case["FaultAfter"].as_u64().unwrap(),
                    case["FaultBefore"].as_u64().unwrap() + 1,
                    "real selective trigger ran once before rollback"
                );
                assert!(has(38));
                if field == "exp" {
                    assert!(case["Failure"].as_str().is_some());
                    assert!(!has(37));
                    assert_eq!(
                        expected.effective_experience().unwrap(),
                        row.effective_experience().unwrap()
                    );
                    assert_eq!(expected_runtime.room_kills, runtime.room_kills);
                    assert_eq!(expected_runtime.killed_by_map, runtime.killed_by_map);
                    assert_eq!(expected_runtime.kills, runtime.kills + 1);
                    experience_faults += 1;
                } else {
                    assert!(
                        case["Failure"].is_null(),
                        "CommitCharacterState catches durability SQL rejection and dispatch continues"
                    );
                    assert!(has(37));
                    assert!(!has(14));
                    assert!(
                        expected.effective_experience().unwrap()
                            > row.effective_experience().unwrap()
                    );
                    assert!(
                        case["AfterRevision"].as_i64().unwrap()
                            > case["BeforeRevision"].as_i64().unwrap()
                    );
                    wear_faults += 1;
                }
            } else {
                assert!(case["Failure"].is_null());
                assert_eq!(case["FaultBefore"], case["FaultAfter"]);
                if field == "durability" {
                    assert_eq!(frames.len(), 1);
                    assert!(has(38));
                    assert_eq!(
                        expected.effective_experience().unwrap(),
                        row.effective_experience().unwrap()
                    );
                } else {
                    assert!(has(37));
                    assert!(
                        expected.effective_experience().unwrap()
                            > row.effective_experience().unwrap()
                    );
                }
                repeats += 1;
            }
            count += 1;
        }
    }
    assert_eq!(
        (count, experience_faults, wear_faults, repeats),
        (8, 2, 2, 4)
    );
    println!(
        "NATIVE_ORDINARY3_NETWORK_FAILURE_CSHARP_PASS cases={count} AddExp-aborts={experience_faults} wear-caught={wear_faults} repeats={repeats}"
    );
}

#[test]
#[ignore = "actual original ordinary3 complete C39/C43 dispatch and SQL publication observations; Actions only"]
fn actual_csharp_ordinary_three_full_dispatch_mail_expert_adventure_and_pickup() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let families = source["Game"]["OrdinaryThreeNetwork"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(families.len(), 16);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let metadata = &source["Game"]["OrdinaryThreeCombat"];
    let mut count = 0;
    let mut upgrades = 0;
    let mut mail = 0;
    let mut expert = 0;
    let mut pickups = 0;
    let mut repeats = 0;
    let mut published = 0;
    for family in families {
        assert_eq!(family["Commands"].as_array().unwrap().len(), 6);
        for case in family["Commands"].as_array().unwrap() {
            let row: CharacterRecord =
                serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let runtime: RoomRuntime =
                serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
            let expected_runtime: RoomRuntime =
                serde_json::from_value(case["RuntimeAfter"].clone()).unwrap();
            let snapshot = NativeAccountSnapshot {
                revision: 0,
                globals: case["BeforeWorld"].clone(),
                account: account.clone(),
                characters: serde_json::from_value(case["SourceOwnerRoster"].clone()).unwrap(),
            };
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let frames = case["Frames"].as_array().unwrap();
            let start = case["Now"].as_i64().unwrap();
            let end = case["ClockAfter"].as_i64().unwrap();
            assert!((start..=start + 60).contains(&end));
            let opcode = case["Opcode"].as_u64().unwrap() as u16;
            let original_cache = &case["AdventureBefore"];
            let mut cache = AdventureSession::from_snapshot(&snapshot, row.id, start).unwrap();
            cache.owner = original_cache["AdventureOwner"]
                .as_u64()
                .unwrap()
                .try_into()
                .unwrap();
            cache.day = original_cache["AdventureDay"]
                .as_i64()
                .unwrap()
                .try_into()
                .unwrap();
            cache.progress = serde_json::from_value(original_cache["Adventure"].clone()).unwrap();
            cache.mastery_level = original_cache["ChallengeMasteryLevel"]
                .as_u64()
                .unwrap()
                .try_into()
                .unwrap();
            cache.last_mastery_experience =
                original_cache["LastMasteryExperience"].as_u64().unwrap();
            let expected_progress: AdventureProgress =
                serde_json::from_value(case["AdventureAfter"]["Adventure"].clone()).unwrap();
            let loot: Vec<LootItem> = serde_json::from_value(case["ObservedLoot"].clone()).unwrap();
            let mut sample = None;
            let matched = (start..=end).any(|now| CombatEntropy::legal_outcomes().any(|wear| {
                let (after, globals, run, mut packets, mastery, trigger) = if opcode == 39 {
                    let core = plan39_with_outcome(&snapshot, &row, &body, &OrdinaryCombatContext {runtime: &runtime,current_owner: case["CurrentOwner"].as_bool().unwrap(),battle_pass_open: case["BattlePassOpen"].as_bool().unwrap(),now,wear,equipment_percent: metadata["Scales"]["Equipment"].as_i64().unwrap() as i32,world_percent: metadata["Scales"]["World"].as_i64().unwrap() as i32}, &loot).unwrap();
                    (core.character,core.globals,core.runtime,core.packets,core.last_mastery_experience,None)
                } else {
                    let core = plan43_grant(&snapshot,&row,&body,&OrdinaryPickupContext{runtime:&runtime,current_owner:case["CurrentOwner"].as_bool().unwrap(),now,journey_visible:case["JourneyVisible"].as_bool().unwrap(),pickup_rules:&case["PickupRules"],store_ok:true}).unwrap();
                    (core.character,core.globals,core.runtime,core.packets,None,core.journey_item_trigger)
                };
                let mut document = case["MailboxBefore"].clone();
                if let Some(item) = trigger
                    && let Some(change) = NativeJourneyCatalog::pinned().unwrap().plan_fact((!document.is_null()).then_some(&document),&after,&JourneyContext{owner:&after.account_id,selected:true,current_owner:true,visible389:case["JourneyVisible"].as_bool().unwrap(),entered:run.dungeon_entered_at_ticks!=0,forest:false,count:1,shown:None},JourneyFact::Pickup(item),now).unwrap() { document = change.document; }
                let next = NativeAccountSnapshot { revision:0, globals, account:account.clone(), characters:snapshot.characters.iter().map(|r|if r.id==after.id{after.clone()}else{r.clone()}).collect() };
                let post = after_core(&next,&after,&OrdinaryNetworkContext{before:&row,runtime:&run,cache:&cache,mailbox:(!document.is_null()).then_some(&document),current_owner:case["CurrentOwner"].as_bool().unwrap(),opcode,now,guild:(0,0),core_mastery_experience:mastery,arad_refresh_at:original_cache["AradRefreshAt"].as_i64().unwrap()}).unwrap();
                packets.extend(post.packets);
                if let Some(next) = post.mailbox { document = next; }
                let same = post.character.state().unwrap()==expected.state().unwrap() && run==expected_runtime && native_world::normalized(post.globals.clone())==native_world::normalized(case["AfterWorld"].clone()) && document==case["MailboxAfter"] && frames_match(&packets,frames) && post.cache.progress==expected_progress && post.cache.last_mastery_experience==case["AdventureAfter"]["LastMasteryExperience"].as_u64().unwrap() && u64::from(post.cache.mastery_level)==case["AdventureAfter"]["ChallengeMasteryLevel"].as_u64().unwrap();
                if sample.is_none() { sample=Some(serde_json::json!({"row":post.character,"runtime":run,"world":post.globals,"document":document,"packets":packets.iter().map(|p|serde_json::json!([p.class,p.opcode,p.body])).collect::<Vec<_>>(),"cache":post.cache.progress})); }
                same
            }));
            assert!(
                matched,
                "actual ordinary3 full dispatch {} expected-row={} expected-runtime={} expected-world={} expected-mailbox={} expected-frames={} candidate={sample:?}",
                case["Name"],
                case["PhysicalAfterRow"],
                case["RuntimeAfter"],
                case["AfterWorld"],
                case["MailboxAfter"],
                case["Frames"]
            );
            let trace = case["PublishTrace"].as_array().unwrap();
            assert_eq!(trace.len(), frames.len());
            let mut previous = case["BeforeRevision"].as_i64().unwrap();
            for (event, frame) in trace.iter().zip(frames) {
                assert_eq!(
                    &event["Frame"], frame,
                    "same actual published frame, never replayed production data"
                );
                let revision = event["State"]["WorldRevision"].as_i64().unwrap();
                assert!(revision >= previous);
                previous = revision;
                if opcode == 39
                    && event["Opcode"] == 38
                    && !case["Kind"].as_str().unwrap().contains("repeat")
                {
                    let physical: CharacterRecord =
                        serde_json::from_value(event["State"]["PhysicalRow"].clone()).unwrap();
                    assert_eq!(
                        physical.effective_experience().unwrap(),
                        row.effective_experience().unwrap(),
                        "N38 precedes AddExp persistence"
                    );
                    published += 1;
                }
            }
            if expected.level > row.level {
                upgrades += 1;
            }
            if row.level < 100 && expected.level >= 100 {
                mail += 1;
                assert_eq!(
                    expected.state().unwrap()["level100_highest_mail_sent"],
                    true
                );
            }
            if frames.iter().any(|f| {
                let f = STANDARD.decode(f.as_str().unwrap()).unwrap();
                f[0] == 0 && u16::from_le_bytes(f[1..3].try_into().unwrap()) == 205
            }) {
                expert += 1;
            }
            if opcode == 43 {
                pickups += 1;
            }
            if case["Kind"].as_str().unwrap().contains("repeat") {
                repeats += 1;
            }
            count += 1;
        }
    }
    assert_eq!(
        (count, mail, expert, pickups, repeats, published),
        (96, 1, 2, 64, 48, 16)
    );
    assert!(upgrades >= 5);
    println!(
        "NATIVE_ORDINARY3_NETWORK_CSHARP_PASS cases={count} mail={mail} expert={expert} pickups={pickups} repeats={repeats} N38-before-XP={published}"
    );
}
