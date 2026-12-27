use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    entry_actor::ActorContext,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
    town_entry::EntryPacket,
    town_exit::{
        TownExitContext, TownExitRuntime, appearance_after_readiness, metadata, plan,
        reward_counts_body,
    },
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use serde_json::Value;
use std::io::Read;
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn packets(actual: &[EntryPacket], expected: &Value, name: &Value) {
    let expected = expected.as_array().unwrap();
    assert_eq!(
        actual.len(),
        expected.len(),
        "complete source exit output {name}"
    );
    for (packet, frame) in actual.iter().zip(expected) {
        let frame = bytes(frame);
        let sequence = u16::from_le_bytes(frame[11..13].try_into().unwrap());
        let encoded = encode_native_server_packet(
            MessageKey {
                class: packet.class,
                opcode: packet.opcode,
            },
            sequence,
            &packet.body,
            packet.compressed,
        )
        .unwrap();
        if packet.class == 0 && packet.opcode == 342 {
            assert_eq!(&encoded[..3], &frame[..3]);
            assert_eq!(&encoded[7..16], &frame[7..16]);
            assert!(packet.compressed);
            let mut native = Vec::new();
            let mut source = Vec::new();
            flate2::read::ZlibDecoder::new(packet.body.as_slice())
                .read_to_end(&mut native)
                .unwrap();
            flate2::read::ZlibDecoder::new(&frame[16..])
                .read_to_end(&mut source)
                .unwrap();
            assert_eq!(native, source, "all completed quest bytes {name}");
        } else {
            assert_eq!(
                encoded, frame,
                "all exit response bytes {name} op{}",
                packet.opcode
            );
        }
    }
}
fn actor(case: &Value) -> ActorContext<'_> {
    let data = &case["Actor"];
    ActorContext {
        region: 99,
        channel: 14,
        adventure_name: data["AdventureName"].as_str().unwrap(),
        adventure_level: data["AdventureLevel"].as_u64().unwrap() as u8,
        has_room: true,
        black_diamond: false,
        skill_contract: data["SkillContract"].as_bool().unwrap(),
        speech_standing: data["Standing"].as_i64().unwrap() as i32,
        guild_id: data["SceneGuild"].as_u64().unwrap() as u32,
        guild_group: data["SceneCircle"].as_u64().unwrap() as u32,
    }
}
fn same_row(actual: &CharacterRecord, expected: &CharacterRecord) {
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    let mut expected = expected.clone();
    expected.state_json = actual.state_json.clone();
    assert_eq!(actual, &expected);
}
fn verify(case: &Value, account: &AccountRecord) -> bool {
    assert_eq!(case["Opcode"], 42);
    let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
    let expected: CharacterRecord =
        serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
    let runtime: TownExitRuntime = serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
    let context_actor = actor(case);
    let snapshot = NativeAccountSnapshot {
        revision: case["BeforeRevision"].as_i64().unwrap(),
        globals: case["BeforeWorld"].clone(),
        account: account.clone(),
        characters: vec![row.clone()],
    };
    let context = TownExitContext {
        selected: case["Selected"].as_bool().unwrap(),
        current_owner: case["CurrentOwner"].as_bool().unwrap(),
        now: case["Now"].as_i64().unwrap(),
        runtime: &runtime,
        actor: &context_actor,
    };
    let actual = plan(&snapshot, &row, &bytes(&case["Body"]), &context).unwrap();
    same_row(&actual.character, &expected);
    assert_eq!(
        serde_json::to_value(&actual.runtime).unwrap(),
        case["AfterRuntime"],
        "all source exit runtime fields {}",
        case["Name"]
    );
    packets(&actual.packets, &case["Frames"], &case["Name"]);
    assert_eq!(
        case["BeforeWorld"], case["AfterWorld"],
        "exit flag never replaces other owner/global state"
    );
    assert_eq!(
        case["RunBefore"], case["RunAfter"],
        "C42 preserves original run/maps/kills/loaded rooms {}",
        case["Name"]
    );
    if actual.runtime.phase == "Town"
        && context.selected
        && context.current_owner
        && matches!(runtime.phase.as_str(), "Town" | "DungeonSelect" | "Dungeon")
    {
        assert!(
            actual.runtime.need_town_avatar_resend && actual.runtime.town_avatar_refresh_pending
        );
        assert!(!actual.runtime.player_dead);
        assert!(actual.runtime.potion_ready_at.is_empty());
        assert!(actual.runtime.pending_story_object.is_none());
        assert_eq!(actual.runtime.dungeon_id, runtime.dungeon_id);
        if runtime.dungeon_id != 0 {
            assert_eq!(actual.character.state().unwrap()["tutorial_finished"], true);
        }
    }
    let changed = row.state().unwrap() != actual.character.state().unwrap();
    assert_eq!(
        changed,
        case["StorageChanged"].as_bool().unwrap(),
        "source actual write/no-op {}",
        case["Name"]
    );
    changed
}
#[test]
#[ignore = "actual C# tutorial exit, readiness hook and reward count readers; GitHub Actions only"]
fn actual_csharp_tutorial_exit_return_readiness_and_counters() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["TownExit"];
    assert_eq!(metadata().unwrap(), data["Metadata"]);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let cases = data["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 18);
    let mut changed = 0;
    let mut repeated = 0;
    for case in cases {
        for command in case["Commands"].as_array().unwrap() {
            if command["Opcode"] == 42 {
                if verify(command, &account) {
                    changed += 1
                } else {
                    repeated += 1
                }
            }
        }
        let final_row: CharacterRecord =
            serde_json::from_value(case["PhysicalFinalRow"].clone()).unwrap();
        let state = final_row.state().unwrap();
        assert_eq!(state["tutorial_finished"], true);
        assert!(
            state["watched_cutscenes"]
                .as_array()
                .unwrap()
                .iter()
                .any(|flag| flag.as_u64() == Some(38)),
            "legitimate potion receipt survives return"
        );
        assert!(
            state["inventory"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item[1].as_u64() == Some(8474)
                    && item[2].as_i64().is_some_and(|n| n > 0)),
            "actual tutorial potion survives return"
        );
    }
    assert_eq!(changed, 18);
    assert_eq!(repeated, 18);
    let legacy = data["LegacyCases"].as_array().unwrap();
    assert_eq!(legacy.len(), 2);
    for case in legacy {
        verify(case, &account);
        assert!(
            case["Row"]["StateJson"]
                .as_str()
                .unwrap()
                .contains("tutorial_finished")
        );
        assert!(
            case["BeforeRuntime"]["AcceptedQuests"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        let active = case["Frames"]
            .as_array()
            .unwrap()
            .iter()
            .map(bytes)
            .find(|frame| {
                frame[0] == 0 && u16::from_le_bytes(frame[1..3].try_into().unwrap()) == 561
            })
            .unwrap();
        assert_eq!(
            &active[16..],
            &0u32.to_le_bytes(),
            "legacy session list stays empty after row fallback changes"
        );
    }
    for key in ["TownCases", "PreloadCases"] {
        let cases = data[key].as_array().unwrap();
        assert_eq!(cases.len(), 1);
        verify(&cases[0], &account);
    }
    let guards = data["GuardCases"].as_array().unwrap();
    assert_eq!(guards.len(), 4);
    for case in guards {
        assert!(!verify(case, &account));
        assert_eq!(case["BeforeRuntime"], case["AfterRuntime"]);
    }
    let appearances = data["AppearanceCases"].as_array().unwrap();
    assert_eq!(appearances.len(), 8);
    let mut refreshed = 0;
    for case in appearances {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let runtime: TownExitRuntime =
            serde_json::from_value(case["BeforeRuntime"].clone()).unwrap();
        let context_actor = actor(case);
        let context = TownExitContext {
            selected: case["Selected"].as_bool().unwrap(),
            current_owner: case["CurrentOwner"].as_bool().unwrap(),
            now: case["Now"].as_i64().unwrap(),
            runtime: &runtime,
            actor: &context_actor,
        };
        let actual = appearance_after_readiness(
            &row,
            case["Opcode"].as_u64().unwrap() as u16,
            &bytes(&case["Body"]),
            &context,
        )
        .unwrap();
        assert_eq!(actual.character, row);
        assert_eq!(
            serde_json::to_value(&actual.runtime).unwrap(),
            case["AfterRuntime"]
        );
        packets(&actual.packets, &case["Frames"], &case["Name"]);
        if !actual.packets.is_empty() {
            refreshed += 1;
            assert_eq!(actual.packets.len(), 7);
            assert!(
                !actual.runtime.need_town_avatar_resend
                    && !actual.runtime.town_avatar_refresh_pending
            );
        }
    }
    assert_eq!(refreshed, 4);
    let counters = data["CounterCases"].as_array().unwrap();
    assert_eq!(counters.len(), 12);
    for case in counters {
        let row: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            globals: case["Globals"].clone(),
            account: account.clone(),
            characters: vec![row.clone()],
        };
        assert_eq!(
            reward_counts_body(&snapshot, &row, case["Now"].as_i64().unwrap()).unwrap(),
            bytes(&case["Body"]),
            "dynamic source reward counts {}",
            case["Name"]
        );
    }
    println!(
        "RUST_TOWN_EXIT_SOURCE_PASS routes={} changed={changed} repeated={repeated} guards={} appearance={} legacy={} counters={} preload=actual-source",
        cases.len(),
        guards.len(),
        refreshed,
        legacy.len(),
        counters.len()
    );
}
