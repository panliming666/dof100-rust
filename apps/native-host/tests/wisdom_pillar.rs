use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    room_loading::RoomRuntime,
    wisdom_pillar::{self, Guard, RewardPlan, Run},
};
use serde_json::Value;
use std::collections::BTreeSet;

#[test]
fn actual_fd72_wisdom_maps_clear_counts_ground_and_publication_stages() {
    let frozen = wisdom_pillar::metadata().unwrap().clone();
    let source = if let Ok(path) = std::env::var("CSHARP_WISDOM_METADATA_JSON") {
        assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
        let fresh: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let mut original = fresh.clone();
        let mut expected = frozen.clone();
        original
            .as_object_mut()
            .unwrap()
            .shift_remove("AssemblySha256");
        expected
            .as_object_mut()
            .unwrap()
            .shift_remove("AssemblySha256");
        assert_eq!(
            original, expected,
            "all actual original tables and rendered outputs; platform assembly hashes are separately pinned"
        );
        fresh
    } else {
        frozen
    };
    let rooms = source["Rooms"].as_array().unwrap();
    assert_eq!(rooms.len(), 4);
    for case in source["Clears"].as_array().unwrap() {
        let map = case["Map"].as_u64().unwrap() as u32;
        let killed = serde_json::from_value::<BTreeSet<u32>>(case["Killed"].clone()).unwrap();
        assert_eq!(
            wisdom_pillar::cleared_enemy_count(map, &killed).unwrap(),
            case["Count"].as_u64().unwrap() as usize
        );
    }
    let mut rendered = 0;
    for case in source["Ground"].as_array().unwrap() {
        let map = case["Map"].as_u64().unwrap() as u32;
        let row = rooms.iter().find(|r| r["Map"] == case["Map"]).unwrap();
        let actor = wisdom_pillar::reward_actor(map).unwrap();
        let killed: BTreeSet<u32> = serde_json::from_value(row["Room"]["Enemies"].clone()).unwrap();
        assert!(
            !killed.contains(&actor),
            "the phase8 pillar is excluded from the original enemy set"
        );
        let plan = source["Plans"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["Difficulty"] == case["Difficulty"] && p["Profile"] == case["Profile"])
            .unwrap();
        let plan: RewardPlan = serde_json::from_value(plan.clone()).unwrap();
        let mut runtime = RoomRuntime {
            dungeon_id: wisdom_pillar::DUNGEON,
            map_id: map,
            phase: "Dungeon".into(),
            kills: 7,
            ..RoomRuntime::default()
        };
        runtime.killed_by_map.insert(map, killed);
        let before = Run {
            boss_map: map,
            reward_plan: Some(plan.clone()),
            ..Run::default()
        };
        let initialize = wisdom_pillar::initialization(&runtime, &before)
            .unwrap()
            .unwrap();
        assert_eq!(initialize.packet.opcode, 1774);
        assert_eq!(initialize.packet.body, [plan.native_type, plan.pillar_type]);
        assert!(
            !before.pillar_initialized,
            "failed N1774 leaves the caller's old flag"
        );
        assert_eq!(
            wisdom_pillar::guard(&runtime, &before, true, actor).unwrap(),
            Guard::Ignore
        );
        let run = initialize.after_send;
        assert!(
            wisdom_pillar::initialization(&runtime, &run)
                .unwrap()
                .is_none()
        );
        for (owner, dead, phase) in [
            (false, false, "Dungeon"),
            (true, true, "Dungeon"),
            (true, false, "DungeonSelect"),
        ] {
            let mut input = runtime.clone();
            input.player_dead = dead;
            input.phase = phase.into();
            assert_eq!(
                wisdom_pillar::guard(&input, &run, owner, actor).unwrap(),
                Guard::Ignore
            );
            assert!(
                wisdom_pillar::grant(&input, &run, owner, actor)
                    .unwrap()
                    .is_none()
            );
        }
        assert!(!wisdom_pillar::clear_ready(&runtime, &run).unwrap());
        let grant = wisdom_pillar::grant(&runtime, &run, true, actor)
            .unwrap()
            .unwrap();
        assert!(grant.run_before_send.loot_granted);
        assert!(!run.loot_granted);
        assert_eq!(grant.runtime_before_send.kills, runtime.kills);
        assert_eq!(grant.runtime_before_send.room_kills, runtime.room_kills);
        assert_eq!(
            grant.runtime_before_send.killed_by_map, runtime.killed_by_map,
            "room bookkeeping follows both source N38 and N37"
        );
        assert_eq!(grant.packet.opcode, 38);
        assert_eq!(
            grant.packet.body,
            STANDARD.decode(case["Body"].as_str().unwrap()).unwrap(),
            "entire original carrying ground packet"
        );
        let drops: Vec<dof100_native_host::room_loading::RoomGroundDrop> =
            serde_json::from_value(case["Drops"].clone()).unwrap();
        for drop in drops {
            assert_eq!(
                grant.runtime_before_send.ground_drops.get(&drop.key),
                Some(&drop)
            );
        }
        assert_eq!(
            wisdom_pillar::guard(
                &grant.runtime_before_send,
                &grant.run_before_send,
                true,
                actor
            )
            .unwrap(),
            Guard::Ignore
        );
        assert!(
            wisdom_pillar::grant(
                &grant.runtime_before_send,
                &grant.run_before_send,
                true,
                actor
            )
            .unwrap()
            .is_none()
        );
        let after = wisdom_pillar::after_c39_packets(&grant.runtime_before_send, actor);
        assert!(after.room_kills.contains(&actor));
        assert_eq!(after.kills, 7);
        assert!(wisdom_pillar::clear_ready(&after, &grant.run_before_send).unwrap());
        rendered += 1;
    }
    assert_eq!(rendered, 48);
    println!("NATIVE_FD72_WISDOM_COMPONENT_PASS rooms=4 clears=119 ground=48 host=false");
}
