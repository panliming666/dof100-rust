use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    room_loading::RoomRuntime,
    store::CharacterRecord,
    wisdom_pillar::{
        Run,
        combat::{self, Removal},
    },
};
use serde_json::Value;
fn runtime(value: &Value) -> RoomRuntime {
    let mut input = serde_json::to_value(RoomRuntime::default()).unwrap();
    input
        .as_object_mut()
        .unwrap()
        .extend(value.as_object().unwrap().clone());
    let mut runtime: RoomRuntime = serde_json::from_value(input).unwrap();
    runtime.wisdom = Some(Run {
        boss_map: value["WisdomBossMap"].as_u64().unwrap() as u32,
        pillar_initialized: value["WisdomPillarInitialized"].as_bool().unwrap(),
        loot_granted: value["WisdomLootGranted"].as_bool().unwrap(),
        reward_plan: serde_json::from_value(value["WisdomRewardPlan"].clone()).unwrap(),
        loot_plan: serde_json::from_value(value["WisdomLootPlan"].clone()).unwrap(),
    });
    runtime
}
fn opcode(frame: &Value) -> u16 {
    let raw = STANDARD.decode(frame.as_str().unwrap()).unwrap();
    u16::from_le_bytes(raw[1..3].try_into().unwrap())
}
#[test]
#[ignore = "actual fd72 legitimate paid level-96 run, original N38/N37 observer snapshots"]
fn actual_fd72_wisdom_monster_and_pillar_core_stages() {
    let path = std::env::var("CSHARP_WISDOM_FLOW_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(combat::metadata().unwrap(), &source["CombatFacts"]);
    let mut cases = 0;
    let mut enemies = 0;
    let mut pillars = 0;
    let mut ignored = 0;
    let families = source["WisdomFlow"]["Families"].as_array().unwrap();
    assert_eq!(families.len(), 2);
    for family in families {
        for case in family["Commands"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|case| case["Opcode"] == 39)
        {
            let mut before = runtime(&case["RuntimeBefore"]);
            let selected: CharacterRecord = serde_json::from_value(case["Row"].clone()).unwrap();
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            let actor = u32::from_le_bytes(body[..4].try_into().unwrap());
            let published = case["Published"].as_array().unwrap();
            match combat::removal(&before, true, &body).unwrap() {
                Removal::Ignore => {
                    assert!(published.is_empty());
                    ignored += 1;
                }
                Removal::Replay(_) => {
                    panic!("source families intentionally report each ordinary actor once")
                }
                Removal::Pillar(plan) => {
                    assert_eq!(opcode(&published[0]["Frame"]), 38);
                    let raw = STANDARD
                        .decode(published[0]["Frame"].as_str().unwrap())
                        .unwrap();
                    assert_eq!(plan.packet.body, raw[16..], "single entire carrying N38");
                    let at38 = runtime(&published[0]["State"]["Runtime"]);
                    assert_eq!(plan.runtime_before_send.ground_drops, at38.ground_drops);
                    assert_eq!(
                        plan.run_before_send.loot_granted,
                        at38.wisdom.unwrap().loot_granted
                    );
                    assert_eq!(plan.runtime_before_send.kills, before.kills);
                    before = plan.runtime_before_send;
                    before.wisdom = Some(plan.run_before_send);
                    pillars += 1;
                }
                Removal::Enemy(monster) => {
                    assert_eq!(opcode(&published[0]["Frame"]), 38);
                    let raw = STANDARD
                        .decode(published[0]["Frame"].as_str().unwrap())
                        .unwrap();
                    assert_eq!(
                        combat::empty_death(monster.actor).body,
                        raw[16..],
                        "factory non-activity ground frame"
                    );
                    assert_eq!(
                        published[0]["State"]["Runtime"]["Kills"],
                        before.kills.wrapping_add(1)
                    );
                    let stored: CharacterRecord = serde_json::from_value(
                        case["Before"]["Characters"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .find(|r| r["Id"].as_u64() == Some(u64::from(selected.id)))
                            .unwrap()
                            .clone(),
                    )
                    .unwrap();
                    assert_eq!(
                        selected.level, 96,
                        "normal state floor, not a zero-exp/header-only legacy seed"
                    );
                    let amount = combat::monster_experience(
                        monster,
                        &selected,
                        before.dungeon_difficulty,
                        false,
                    )
                    .unwrap();
                    let next = combat::add_experience(&stored, u64::from(amount)).unwrap();
                    let at37 = published
                        .iter()
                        .find(|p| opcode(&p["Frame"]) == 37)
                        .unwrap();
                    let original: CharacterRecord =
                        serde_json::from_value(at37["State"]["Selected"].clone()).unwrap();
                    assert_eq!(
                        next, original,
                        "original AddExp physical/returned StateJson"
                    );
                    assert_eq!(
                        at37["State"]["Sql"]["Revision"].as_i64().unwrap()
                            - case["Before"]["Revision"].as_i64().unwrap(),
                        i64::from(next != stored)
                    );
                    before.kills = before.kills.wrapping_add(1);
                    enemies += 1;
                }
            }
            if !published.is_empty() {
                before = combat::after_packets(&before, actor).unwrap();
                let clear = combat::clear_after_hooks(&mut before).unwrap();
                let expected = runtime(&case["RuntimeAfter"]);
                assert_eq!(before.room_kills, expected.room_kills);
                assert_eq!(before.killed_by_map, expected.killed_by_map);
                assert_eq!(before.kills, expected.kills);
                assert_eq!(before.settlement_started, expected.settlement_started);
                assert_eq!(clear, published.iter().any(|p| opcode(&p["Frame"]) == 31));
            }
            cases += 1;
        }
    }
    assert_eq!(ignored, 6);
    assert_eq!(pillars, 2);
    assert!(matches!(enemies, 50..=52));
    assert_eq!(cases, enemies + pillars + ignored);
    println!(
        "NATIVE_FD72_WISDOM_COMBAT_CORE_PASS families=2 guards=true ground=true exp-source=true confirmation=true host=false"
    );
}
