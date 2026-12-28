use dof100_native_host::{
    ordinary3_combat::{DrawKind, LootRandom},
    ordinary3_pickup::{Gate19PowerContext, plan_gate19_power},
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot, StoreError},
};
use serde_json::json;
use std::collections::BTreeMap;

struct Draw {
    value: i64,
    calls: usize,
}
impl LootRandom for Draw {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        assert_eq!((kind, min, max), (DrawKind::NextMax, 0, 10_000));
        self.calls += 1;
        Ok(self.value)
    }
}

fn fixture(inventory: Vec<[i64; 3]>) -> (NativeAccountSnapshot, CharacterRecord) {
    let row = CharacterRecord {
        id: 1,
        account_id: "gate19".to_owned(),
        slot: 0,
        name: "gate19".to_owned(),
        level: 81,
        job: 9,
        state_json: json!({
            "level":81,"tutorial_finished":true,"accepted_quests":[],
            "completed_quests":[3697],"inventory":inventory,"gold":1000
        })
        .to_string(),
        favorite_slot: 0,
        other: BTreeMap::new(),
    };
    let snapshot = NativeAccountSnapshot {
        revision: 0,
        globals: json!({
            "AccountFixedMaterials":{
                "gate19":{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}
            }
        }),
        account: AccountRecord {
            id: row.account_id.clone(),
            created: 0,
            password_hash: None,
            other: BTreeMap::new(),
        },
        characters: vec![row.clone()],
    };
    (snapshot, row)
}

fn report(code: u32) -> Vec<u8> {
    let mut body = vec![0; 70];
    body[..4].copy_from_slice(&code.to_le_bytes());
    body[4..6].copy_from_slice(&[255, 255]);
    body[37] = 1;
    body
}

fn runtime() -> RoomRuntime {
    RoomRuntime {
        phase: "Dungeon".to_owned(),
        dungeon_id: 101,
        map_id: 42106,
        dungeon_entered_at_ticks: 1,
        ..Default::default()
    }
}

#[test]
fn gate19_power_consumes_every_valid_attempt_and_preserves_room_budget() {
    let (snapshot, row) = fixture(vec![]);
    let mut runtime = runtime();
    let mut draw = Draw {
        value: 1500,
        calls: 0,
    };
    for attempt in 1..=4 {
        let out = plan_gate19_power(
            &snapshot,
            &row,
            &report(11230),
            &Gate19PowerContext {
                runtime: &runtime,
                current_owner: true,
                store_ok: true,
                now: 1,
            },
            &mut draw,
        )
        .unwrap()
        .unwrap();
        assert_eq!(out.runtime.destroyed_quest_objects[&42106][&11230], attempt);
        assert!(out.candidate.is_none() && out.packets.is_empty());
        runtime = out.runtime;
    }
    assert_eq!(draw.calls, 4);
    runtime.map_id = 42101;
    assert!(
        plan_gate19_power(
            &snapshot,
            &row,
            &report(11230),
            &Gate19PowerContext {
                runtime: &runtime,
                current_owner: true,
                store_ok: true,
                now: 1
            },
            &mut draw,
        )
        .unwrap()
        .is_none()
    );
    runtime.map_id = 42106;
    let out = plan_gate19_power(
        &snapshot,
        &row,
        &report(11230),
        &Gate19PowerContext {
            runtime: &runtime,
            current_owner: true,
            store_ok: true,
            now: 1,
        },
        &mut draw,
    )
    .unwrap()
    .unwrap();
    assert_eq!(out.runtime, runtime);
    assert_eq!(draw.calls, 4);
    let out = plan_gate19_power(
        &snapshot,
        &row,
        &report(11231),
        &Gate19PowerContext {
            runtime: &runtime,
            current_owner: false,
            store_ok: true,
            now: 1,
        },
        &mut draw,
    )
    .unwrap()
    .unwrap();
    assert_eq!(out.runtime, runtime);
    assert_eq!(draw.calls, 4);
}

#[test]
fn gate19_power_hit_receipt_and_failed_material_save_are_independent() {
    let (snapshot, row) = fixture(vec![[121, 3341, 2]]);
    let runtime = runtime();
    let mut hit = Draw {
        value: 1499,
        calls: 0,
    };
    let success = plan_gate19_power(
        &snapshot,
        &row,
        &report(11230),
        &Gate19PowerContext {
            runtime: &runtime,
            current_owner: true,
            store_ok: true,
            now: 1,
        },
        &mut hit,
    )
    .unwrap()
    .unwrap();
    let candidate = success.candidate.unwrap();
    let state = candidate.state().unwrap();
    assert_eq!(state["inventory"], json!([[121, 3341, 3]]));
    assert_eq!(
        state["dungeon_reward_receipts"]["power:1:42106:11230:1"],
        true
    );
    assert_eq!(success.packets.len(), 1);
    assert_eq!(
        (success.packets[0].class, success.packets[0].opcode),
        (0, 14)
    );
    assert_eq!(success.runtime.destroyed_quest_objects[&42106][&11230], 1);
    assert_eq!(hit.calls, 1);
    let failed = plan_gate19_power(
        &snapshot,
        &row,
        &report(11230),
        &Gate19PowerContext {
            runtime: &runtime,
            current_owner: true,
            store_ok: false,
            now: 1,
        },
        &mut hit,
    )
    .unwrap()
    .unwrap();
    assert!(failed.candidate.is_none());
    assert_eq!(failed.runtime.destroyed_quest_objects[&42106][&11230], 1);
    assert_eq!(
        failed.packets.iter().map(|p| p.opcode).collect::<Vec<_>>(),
        vec![488, 488]
    );
    let full: Vec<[i64; 3]> = (121..=152).map(|slot| [slot, 3342, 1]).collect();
    let (snapshot, row) = fixture(full);
    let full = plan_gate19_power(
        &snapshot,
        &row,
        &report(11230),
        &Gate19PowerContext {
            runtime: &runtime,
            current_owner: true,
            store_ok: true,
            now: 1,
        },
        &mut hit,
    )
    .unwrap()
    .unwrap();
    assert!(full.candidate.is_none());
    assert_eq!(full.runtime.destroyed_quest_objects[&42106][&11230], 1);
    assert_eq!(
        full.packets.iter().map(|p| p.opcode).collect::<Vec<_>>(),
        vec![488, 488]
    );
}

fn verify_district_source_object_budgets_and_receipts(
    maps: &[(u32, u8, usize)],
    item: i64,
    weight: i64,
    quest: u32,
) {
    for &(dungeon, level, power_total) in maps {
        let (mut snapshot, mut row) = fixture(vec![[121, item, 2]]);
        row.level = level;
        let mut state = row.state().unwrap();
        state["level"] = json!(level);
        state["accepted_quests"] = json!([quest]);
        row.state_json = state.to_string();
        snapshot.characters = vec![row.clone()];
        let (_, route) = dof100_native_host::ordinary_catalog::additional(dungeon).unwrap();
        let source: serde_json::Value = serde_json::from_slice(route.metadata).unwrap();
        let mut current = RoomRuntime {
            phase: "Dungeon".to_owned(),
            dungeon_id: dungeon,
            dungeon_entered_at_ticks: 1,
            accepted_quests: vec![quest],
            ..Default::default()
        };
        let mut miss = Draw {
            value: weight,
            calls: 0,
        };
        let mut seen = 0;
        for rule in source["PowerObjects"].as_array().unwrap() {
            let map = rule["Map"].as_u64().unwrap() as u32;
            let code = rule["Code"].as_u64().unwrap() as u32;
            let count = rule["Count"].as_i64().unwrap() as i32;
            current.map_id = map;
            let before = current.clone();
            let mut hit = Draw {
                value: weight - 1,
                calls: 0,
            };
            let success = plan_gate19_power(
                &snapshot,
                &row,
                &report(code),
                &Gate19PowerContext {
                    runtime: &before,
                    current_owner: true,
                    store_ok: true,
                    now: 1,
                },
                &mut hit,
            )
            .unwrap()
            .unwrap();
            let saved = success.candidate.unwrap().state().unwrap();
            assert_eq!(saved["inventory"], json!([[121, item, 3]]));
            assert_eq!(
                saved["dungeon_reward_receipts"][format!("power:1:{map}:{code}:1")],
                true
            );
            assert_eq!(success.packets[0].opcode, 14);
            let denied = plan_gate19_power(
                &snapshot,
                &row,
                &report(code),
                &Gate19PowerContext {
                    runtime: &before,
                    current_owner: true,
                    store_ok: false,
                    now: 1,
                },
                &mut hit,
            )
            .unwrap()
            .unwrap();
            assert_eq!(denied.runtime.destroyed_quest_objects[&map][&code], 1);
            assert!(denied.candidate.is_none());
            assert_eq!(
                denied.packets.iter().map(|p| p.opcode).collect::<Vec<_>>(),
                vec![488, 488]
            );
            for attempt in 1..=count {
                let plan = plan_gate19_power(
                    &snapshot,
                    &row,
                    &report(code),
                    &Gate19PowerContext {
                        runtime: &current,
                        current_owner: true,
                        store_ok: true,
                        now: 1,
                    },
                    &mut miss,
                )
                .unwrap()
                .unwrap();
                assert_eq!(plan.runtime.destroyed_quest_objects[&map][&code], attempt);
                assert!(plan.candidate.is_none() && plan.packets.is_empty());
                current = plan.runtime;
                seen += 1;
            }
            let exhausted = plan_gate19_power(
                &snapshot,
                &row,
                &report(code),
                &Gate19PowerContext {
                    runtime: &current,
                    current_owner: true,
                    store_ok: true,
                    now: 1,
                },
                &mut miss,
            )
            .unwrap()
            .unwrap();
            assert_eq!(exhausted.runtime, current);
        }
        assert_eq!((seen, miss.calls), (power_total, power_total));
    }
}

#[test]
fn gate19_extended_source_object_budgets_and_receipts() {
    verify_district_source_object_budgets_and_receipts(
        &[(103, 83, 23), (104, 84, 44)],
        3341,
        1500,
        13050,
    );
}

#[test]
fn gate32_source_object_budgets_and_receipts() {
    verify_district_source_object_budgets_and_receipts(
        &[
            (190, 88, 15),
            (191, 88, 14),
            (192, 88, 12),
            (193, 89, 11),
            (194, 89, 11),
        ],
        10099829,
        2600,
        13053,
    );
}
