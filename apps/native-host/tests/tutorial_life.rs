use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    room_loading::RoomRuntime,
    store::CharacterRecord,
    tutorial_life::{plan40, plan41},
};
use serde_json::Value;

#[test]
#[ignore = "real DispatchAsync C40/C41 after actual C4/C120/C37 and preserved death reload; GitHub Actions only"]
fn actual_csharp_tutorial_life_complete_dispatch_and_dead_reload_chain() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let chains = source["Game"]["TutorialLifeNetwork"]["Chains"]
        .as_array()
        .unwrap();
    assert_eq!(chains.len(), 18);
    let mut commands = 0;
    let mut dead_reloads = 0;
    for chain in chains {
        let steps = chain["Steps"].as_array().unwrap();
        assert_eq!(
            steps
                .iter()
                .map(|step| step["Opcode"].as_u64().unwrap())
                .collect::<Vec<_>>(),
            vec![4, 120, 37, 40, 37, 41, 41, 40, 41, 40, 41]
        );
        for step in steps {
            let opcode = step["Opcode"].as_u64().unwrap();
            let row: CharacterRecord =
                serde_json::from_value(step["PhysicalBeforeRow"].clone()).unwrap();
            let after: CharacterRecord =
                serde_json::from_value(step["PhysicalAfterRow"].clone()).unwrap();
            let runtime: RoomRuntime =
                serde_json::from_value(step["RuntimeBefore"].clone()).unwrap();
            let expected_runtime: RoomRuntime =
                serde_json::from_value(step["RuntimeAfter"].clone()).unwrap();
            let body = STANDARD.decode(step["Body"].as_str().unwrap()).unwrap();
            let frames = step["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|frame| {
                    let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                    (
                        frame[0],
                        u16::from_le_bytes([frame[1], frame[2]]),
                        frame[16..].to_vec(),
                    )
                })
                .collect::<Vec<_>>();
            if opcode == 37 && runtime.player_dead {
                dead_reloads += 1;
                assert!(expected_runtime.player_dead);
                let mut body = row.id.to_le_bytes().to_vec();
                body.extend([0, 0]);
                assert_eq!(frames.last().unwrap(), &(0, 32, body));
            }
            if !matches!(opcode, 40 | 41) {
                continue;
            }
            commands += 1;
            let start = step["Now"].as_i64().unwrap();
            let end = step["ClockAfter"].as_i64().unwrap();
            assert!((start..=start + 30).contains(&end));
            let matched = (start..=end).any(|now| {
                let plan = if opcode == 40 {
                    plan40(&row, &runtime, true, &body)
                } else {
                    plan41(&row, &runtime, true, &body, now)
                }
                .unwrap();
                let packets = plan
                    .packets
                    .iter()
                    .map(|p| (p.class, p.opcode, p.body.clone()))
                    .collect::<Vec<_>>();
                plan.character.state().unwrap() == after.state().unwrap()
                    && plan.runtime == expected_runtime
                    && packets == frames
            });
            assert!(
                matched,
                "full native life dispatcher route={} opcode={opcode} input={} expected={} frames={frames:?}",
                chain["Route"], step["PhysicalBeforeRow"], step["PhysicalAfterRow"]
            );
            assert_eq!(
                step["BeforeWorldHash"], step["AfterWorldHash"],
                "source full self-revival account state route={} op={opcode}",
                chain["Route"]
            );
        }
        assert!(chain["FinalRuntime"]["PlayerDead"].as_bool().unwrap());
        let final_row: CharacterRecord = serde_json::from_value(chain["FinalRow"].clone()).unwrap();
        let now = steps.last().unwrap()["ClockAfter"].as_i64().unwrap();
        assert!(
            dof100_native_host::period_inventory::effective_inventory(
                &final_row.state().unwrap(),
                now
            )
            .iter()
            .all(|item| item.1 != 1)
        );
    }
    assert_eq!((commands, dead_reloads), (126, 18));
    println!(
        "NATIVE_TUTORIAL_LIFE_NETWORK_CSHARP_PASS routes=18 source-dispatch-steps=198 life-full-packet-commands=126 dead-reloads=18 coins=2-to-0 repeat=reject final=dead"
    );
}

#[test]
#[ignore = "actual native self-revival coin payment and period write hooks; GitHub Actions only"]
fn actual_csharp_tutorial_self_revival_coins_legacy_rows_periods_and_retries() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["TutorialRevival"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 108);
    let mut succeeded = 0;
    let mut writer_caught = 0;
    let mut old_slots = 0;
    for case in cases {
        let before: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let after: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let expected_runtime: RoomRuntime =
            serde_json::from_value(case["RuntimeAfter"].clone()).unwrap();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let owns = case["CurrentOwner"].as_bool().unwrap();
        let start = case["Now"].as_i64().unwrap();
        let end = case["ClockAfter"].as_i64().unwrap();
        assert!((start..=start + 30).contains(&end));
        let frames = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|frame| {
                let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                (
                    frame[0],
                    u16::from_le_bytes([frame[1], frame[2]]),
                    frame[16..].to_vec(),
                )
            })
            .collect::<Vec<_>>();
        let mut failure = None;
        let matched=(start..=end).any(|now|{
            let plan=plan41(&before,&runtime,owns,&body,now).unwrap();
            let packets=plan.packets.iter().map(|p|(p.class,p.opcode,p.body.clone())).collect::<Vec<_>>();
            let same=plan.character.state().unwrap()==after.state().unwrap()&&plan.runtime==expected_runtime&&packets==frames;
            if !same&&failure.is_none(){failure=Some(serde_json::json!({"row":plan.character,"runtime":plan.runtime,"packets":packets}));}same
        });
        assert!(
            matched,
            "actual C41 {} expected-row={} expected-runtime={} expected-frames={:?} candidate={:?}",
            case["Name"], case["PhysicalAfterRow"], case["RuntimeAfter"], frames, failure
        );
        assert_eq!(
            case["BeforeWorldHash"], case["AfterWorldHash"],
            "{} self-revival leaves account ledgers unchanged",
            case["Name"]
        );
        let accepted = frames[0].2.first() == Some(&1);
        if accepted {
            succeeded += 1;
            assert!(runtime.player_dead && !expected_runtime.player_dead);
            assert_eq!(
                expected_runtime.paid_revival_entry_ticks,
                runtime.dungeon_entered_at_ticks
            );
            assert_eq!(runtime.potion_ready_at, expected_runtime.potion_ready_at);
            assert_eq!(frames[1].1, 32);
            assert_eq!(frames[2].1, 14);
            if case["Variant"] == 17 {
                writer_caught += 1;
                assert_eq!(
                    before.state().unwrap(),
                    after.state().unwrap(),
                    "original WithInventory catch preserves input but self-revival succeeds"
                );
                assert_eq!(case["InventoryBefore"], case["InventoryAfter"]);
            }
            if case["Variant"] == 3 || case["Variant"] == 4 {
                old_slots += 1;
                assert!(
                    frames.len() >= 5,
                    "old source coin rows require explicit empty-slot deltas"
                );
            }
        } else {
            assert_eq!(before.state().unwrap(), after.state().unwrap());
            assert_eq!(runtime, expected_runtime);
        }
    }
    assert_eq!((succeeded, writer_caught, old_slots), (34, 2, 4));
    println!(
        "NATIVE_TUTORIAL_REVIVAL_CSHARP_PASS cases=108 routes=18 self-only=actual succeeded=34 writer-catch=2 old-slot-clear=4 quantity=u32-clamp repeat=reject new-death=pay-again account-ledgers=zero-write"
    );
}

#[test]
#[ignore = "actual ordinary tutorial C40 life publication; GitHub Actions only"]
fn actual_csharp_tutorial_death_payload_cooldowns_duplicates_and_guards() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let cases = source["Game"]["TutorialDeath"]["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 72);
    let mut notified = 0;
    let mut failed = 0;
    let mut silent = 0;
    for case in cases {
        let before: CharacterRecord =
            serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
        let after: CharacterRecord =
            serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
        let runtime: RoomRuntime = serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
        let expected_runtime: RoomRuntime =
            serde_json::from_value(case["RuntimeAfter"].clone()).unwrap();
        let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
        let owns = case["CurrentOwner"].as_bool().unwrap();
        let plan = plan40(&before, &runtime, owns, &body).unwrap();
        assert_eq!(
            plan.character.state_json, before.state_json,
            "{}",
            case["Name"]
        );
        assert_eq!(
            before.state_json, after.state_json,
            "{} source persistent role",
            case["Name"]
        );
        assert_eq!(
            case["BeforeWorldHash"], case["AfterWorldHash"],
            "{} source ledger",
            case["Name"]
        );
        assert_eq!(plan.runtime, expected_runtime, "{}", case["Name"]);
        let frames = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(|frame| {
                let frame = STANDARD.decode(frame.as_str().unwrap()).unwrap();
                (
                    frame[0],
                    u16::from_le_bytes([frame[1], frame[2]]),
                    frame[16..].to_vec(),
                )
            })
            .collect::<Vec<_>>();
        let packets = plan
            .packets
            .iter()
            .map(|p| (p.class, p.opcode, p.body.clone()))
            .collect::<Vec<_>>();
        assert_eq!(packets, frames, "{}", case["Name"]);
        if !owns {
            failed += 1;
            assert_eq!(packets, vec![(1, 40, vec![0, 20, 0])]);
        } else if runtime.phase == "Dungeon" && !runtime.settlement_started && body.len() == 6 {
            notified += 1;
            assert!(plan.runtime.player_dead && plan.runtime.potion_ready_at.is_empty());
            let mut expected = before.id.to_le_bytes().to_vec();
            expected.extend([0, 0]);
            assert_eq!(packets, vec![(0, 32, expected)]);
        } else {
            silent += 1;
            assert!(packets.is_empty());
            assert_eq!(runtime, plan.runtime);
        }
    }
    assert_eq!((notified, failed, silent), (40, 12, 20));
    println!(
        "NATIVE_TUTORIAL_DEATH_CSHARP_PASS cases=72 routes=18 life32=40 guards=12 silent=20 cooldown=all-cleared duplicate=actual no-sql-write=actual"
    );
}
