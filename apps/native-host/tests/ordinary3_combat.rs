use dof100_native_host::{
    ordinary3_combat::{DrawKind, LootContext, LootRandom, combat_metadata, roll_loot},
    store::StoreError,
};
use serde_json::Value;
struct Tape<'a> {
    calls: &'a [Value],
    at: usize,
}
impl LootRandom for Tape<'_> {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        let row = self
            .calls
            .get(self.at)
            .expect("source random tape exhausted");
        self.at += 1;
        assert_eq!(
            row["Method"],
            kind.name(),
            "every original random interface call"
        );
        assert_eq!(row["Min"], min, "original inclusive lower bound");
        assert_eq!(row["Max"], max, "original exclusive upper bound");
        Ok(row["Value"].as_i64().unwrap())
    }
}
#[test]
#[ignore = "original C# StoryLoot/provider draw tapes; GitHub Actions only"]
fn actual_csharp_ordinary_three_loot_draws_weights_cards_and_books() {
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["OrdinaryThreeCombat"];
    assert_eq!(combat_metadata().unwrap(), *data);
    assert_ordinary3_tapes(data);
}

#[test]
fn ordinary_catalog_base_three_pinned_loot_tapes() {
    let data = combat_metadata().unwrap();
    assert_ordinary3_tapes(&data);
}

fn assert_ordinary3_tapes(data: &Value) {
    let components = data["Components"].as_array().unwrap();
    assert_eq!(components.len(), 172);
    let mut draws = 0;
    let mut gold = 0;
    let mut stack_left = 0;
    let mut stack_right = 0;
    let mut gear = 0;
    let mut material = 0;
    let mut card = 0;
    let mut book = 0;
    for case in components {
        let context = LootContext {
            dungeon: 3,
            map: case["Map"].as_u64().unwrap() as u32,
            actor: case["Actor"].as_u64().unwrap() as u32,
            level: case["Level"].as_i64().unwrap() as i32,
            kind: case["Kind"].as_i64().unwrap() as i32,
            difficulty: case["Difficulty"].as_i64().unwrap() as i32,
            members: case["Members"].as_i64().unwrap() as i32,
            monster: case["Monster"].as_u64().unwrap() as u32,
            allow_items: case["AllowItems"].as_bool().unwrap(),
            equipment_percent: data["Scales"]["Equipment"].as_i64().unwrap() as i32,
            world_percent: data["Scales"]["World"].as_i64().unwrap() as i32,
        };
        let mut tape = Tape {
            calls: case["Calls"].as_array().unwrap(),
            at: 0,
        };
        let actual = roll_loot(&context, &mut tape).unwrap();
        assert_eq!(
            serde_json::to_value(&actual).unwrap(),
            case["Loot"],
            "actual original weighted loot {}",
            case["Name"]
        );
        assert_eq!(
            tape.at,
            tape.calls.len(),
            "no skipped or invented original random draws {}",
            case["Name"]
        );
        draws += tape.at;
        for row in actual {
            if row.item == 0 {
                gold += 1;
                assert!((38..=49).contains(&row.count));
                continue;
            }
            assert_eq!(row.count, 1);
            if row.item == 6002 {
                stack_left += 1;
            }
            if row.item == 6004 {
                stack_right += 1;
            }
            if data["Items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|i| i["Item"] == row.item && i["Equipment"] == true)
            {
                gear += 1;
            }
            if [3030, 3028, 3027, 3142, 3151, 3156].contains(&row.item) {
                material += 1;
            }
            if [3619, 3610].contains(&row.item) {
                card += 1;
            }
            if (10149045..=10149052).contains(&row.item) {
                book += 1;
            }
        }
    }
    assert!(draws > 1000);
    assert!(
        gold > 10
            && gear > 5
            && material > 10
            && card > 1
            && book > 1
            && stack_left > 1
            && stack_right > 1
    );
    assert_eq!(data["StoryDropWithoutAccepted"], true);
    println!(
        "RUST_ORDINARY3_LOOT_SOURCE_PASS cases={} draws={draws} gold={gold} gear={gear} world={material} cards={card} books={book} weighted-stack={stack_left}/{stack_right} original-rng-boundaries=all",
        components.len()
    );
}

#[test]
#[ignore = "actual C# six-room C39 XP, wear, ground records and boss clear; GitHub Actions only"]
fn actual_csharp_ordinary_three_combat_ground_experience_wear_and_clear() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    use dof100_native_host::{
        ordinary3_combat::{LootItem, OrdinaryCombatContext, plan39_with_outcome},
        room_loading::RoomRuntime,
        store::{AccountRecord, CharacterRecord, NativeAccountSnapshot},
        tutorial_combat::CombatEntropy,
    };
    let path = std::env::var("CSHARP_AUTH_SOURCE_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let meta = &source["Game"]["OrdinaryThreeCombat"];
    let cases = source["Game"]["OrdinaryThreeCombatFlow"]["Cases"]
        .as_array()
        .unwrap();
    assert_eq!(cases.len(), 16);
    let account: AccountRecord =
        serde_json::from_value(source["Game"]["InitialAccount"].clone()).unwrap();
    let mut count = 0;
    let mut ground = 0;
    let mut xp = 0;
    let mut capped = 0;
    let mut worn = 0;
    let mut clear = 0;
    for family in cases {
        for case in family["Commands"].as_array().unwrap() {
            let row: CharacterRecord =
                serde_json::from_value(case["PhysicalBeforeRow"].clone()).unwrap();
            let expected: CharacterRecord =
                serde_json::from_value(case["PhysicalAfterRow"].clone()).unwrap();
            let runtime: RoomRuntime =
                serde_json::from_value(case["RuntimeBefore"].clone()).unwrap();
            let expected_runtime: RoomRuntime =
                serde_json::from_value(case["RuntimeAfter"].clone()).unwrap();
            let roster: Vec<CharacterRecord> =
                serde_json::from_value(case["SourceOwnerRoster"].clone()).unwrap();
            let snapshot = NativeAccountSnapshot {
                revision: 0,
                globals: case["BeforeWorld"].clone(),
                account: account.clone(),
                characters: roster,
            };
            let body = STANDARD.decode(case["Body"].as_str().unwrap()).unwrap();
            assert_eq!(
                case["BattlePassOpen"], false,
                "explicit inactive battle-pass scope; all account progress is otherwise compared in BeforeWorld/AfterWorld"
            );
            let loot: Vec<LootItem> = serde_json::from_value(case["ObservedLoot"].clone()).unwrap();
            // Component tapes above verify the random algorithm. These are actual
            // structured outcomes of unseeded Random.Shared, never response bytes.
            for item in &loot {
                assert!(item.count > 0);
                if item.item == 0 {
                    assert!((38..=49).contains(&item.count));
                } else {
                    assert_eq!(item.count, 1);
                    assert!(
                        meta["Items"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .any(|i| i["Item"] == item.item)
                    );
                }
            }
            let frames = case["Frames"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| {
                    let f = STANDARD.decode(f.as_str().unwrap()).unwrap();
                    (
                        f[0],
                        u16::from_le_bytes(f[1..3].try_into().unwrap()),
                        f[16..].to_vec(),
                    )
                })
                .collect::<Vec<_>>();
            let mut sample = None;
            let matched=(case["Now"].as_i64().unwrap()..=case["ClockAfter"].as_i64().unwrap()).any(|at|CombatEntropy::legal_outcomes().any(|wear|{
            let plan=plan39_with_outcome(&snapshot,&row,&body,&OrdinaryCombatContext{runtime:&runtime,current_owner:case["CurrentOwner"].as_bool().unwrap(),battle_pass_open:case["BattlePassOpen"].as_bool().unwrap(),now:at,wear,equipment_percent:100,world_percent:100},&loot).unwrap();let packets=plan.packets.iter().map(|p|(p.class,p.opcode,p.body.clone())).collect::<Vec<_>>();let expected_mastery=if frames.iter().any(|p|p.0==0&&p.1==37&&p.2.len()==91&&p.2[0]==100){Some(case["MasteryAfter"].as_u64().unwrap())}else{None};let same=plan.character.state().unwrap()==expected.state().unwrap()&&plan.globals==case["AfterWorld"]&&plan.runtime==expected_runtime&&packets==frames&&plan.last_mastery_experience==expected_mastery;
            if sample.is_none(){sample=Some(serde_json::json!({"character":plan.character,"world":plan.globals,"runtime":plan.runtime,"packets":packets}));}same
        }));
            assert!(
                matched,
                "original entire ordinary3 C39 {}/{} expected-row={} expected-world={} expected-runtime={} packets={:?} sample={:?}",
                family["Name"],
                case["Name"],
                case["PhysicalAfterRow"],
                case["AfterWorld"],
                case["RuntimeAfter"],
                frames,
                sample
            );
            assert_eq!(
                case["Recommended"], false,
                "base six-room route does not acquire the recommended-event drop branches"
            );
            count += 1;
            ground += loot.len();
            if row.state().unwrap()["exp"] != expected.state().unwrap()["exp"] {
                xp += 1;
            }
            if case["BeforeWorld"] != case["AfterWorld"] {
                capped += 1;
            }
            if row.state().unwrap()["durability"] != expected.state().unwrap()["durability"] {
                worn += 1;
            }
            if !runtime.settlement_started && expected_runtime.settlement_started {
                clear += 1;
            }
        }
    }
    assert_eq!(count, 65);
    assert!(ground > 0 && xp > 0 && capped > 0);
    assert_eq!(clear, 2);
    println!(
        "RUST_ORDINARY3_COMBAT_CORE_SOURCE_PASS families={} commands={count} ground={ground} xp={xp} capped={capped} wear={worn} clear={clear} structured-random=source core=all-bytes",
        cases.len()
    );
}

// Catalog ownership is a game-domain invariant. An unknown dungeon or an
// inconsistent level must fail before any random draw or item allocation.
#[test]
fn ordinary_catalog_required_for_requested_dungeon() {
    struct NoDraw;
    impl LootRandom for NoDraw {
        fn draw(&mut self, _: DrawKind, _: i64, _: i64) -> Result<i64, StoreError> {
            panic!("invalid catalog consumed randomness")
        }
    }
    let mut context = LootContext {
        dungeon: 3,
        map: 58548,
        actor: 402,
        level: 6,
        kind: 0,
        difficulty: 0,
        members: 1,
        monster: 1,
        allow_items: true,
        equipment_percent: 100,
        world_percent: 100,
    };
    assert_eq!(
        roll_loot(&context, &mut NoDraw),
        Err(StoreError::InvalidRecord)
    );
    context.dungeon = 5;
    context.level = 5;
    assert_eq!(
        roll_loot(&context, &mut NoDraw),
        Err(StoreError::InvalidRecord)
    );
    context.dungeon = u32::MAX;
    assert_eq!(
        roll_loot(&context, &mut NoDraw),
        Err(StoreError::InvalidRecord)
    );
}

fn verify_registered_provider_resources(dungeons: &[u32], expected: usize) {
    use dof100_native_host::ordinary_catalog;

    // Exclude the ordinary random categories and exercise the independent
    // source provider at its first legal draw. The source catalog contains
    // precisely these independent provider checks for every placement.
    #[derive(Default)]
    struct ProviderDraw {
        additional: Vec<(i64, i64)>,
    }
    impl LootRandom for ProviderDraw {
        fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!(kind, DrawKind::NextMax);
            if max == 10_000 {
                Ok(max - 1)
            } else {
                self.additional.push((min, max));
                Ok(min)
            }
        }
    }
    let mut placements = 0;
    for &dungeon in dungeons {
        let (_, route) = ordinary_catalog::additional(dungeon).unwrap();
        let source: Value = serde_json::from_slice(route.metadata).unwrap();
        for row in source["AdditionalProviderChecks"].as_array().unwrap() {
            let actor = source["Maps"]
                .as_array()
                .unwrap()
                .iter()
                .find(|m| m["Map"] == row["Map"])
                .unwrap()["Actors"]
                .as_array()
                .unwrap()
                .iter()
                .find(|actor| actor["Id"] == row["Actor"])
                .unwrap();
            let mut provider = ProviderDraw::default();
            let context = LootContext {
                dungeon,
                map: row["Map"].as_u64().unwrap() as u32,
                actor: row["Actor"].as_u64().unwrap() as u32,
                level: actor["Level"].as_i64().unwrap() as i32,
                kind: actor["Kind"].as_i64().unwrap() as i32,
                difficulty: 0,
                members: 1,
                monster: row["Monster"].as_u64().unwrap() as u32,
                allow_items: true,
                equipment_percent: 100,
                world_percent: 100,
            };
            assert_eq!(context.level, i32::from(route.monster_level));
            let result = roll_loot(&context, &mut provider).unwrap();
            assert_eq!(serde_json::to_value(result).unwrap(), row["Items"]);
            let source_draws = row["RandomCalls"]
                .as_array()
                .unwrap()
                .iter()
                .map(|call| (call["Min"].as_i64().unwrap(), call["Max"].as_i64().unwrap()))
                .collect::<Vec<_>>();
            assert_eq!(provider.additional, source_draws);
            placements += 1;
        }
    }
    assert_eq!(placements, expected);
    println!("RUST_ORDINARY_CATALOG_PROVIDER_PASS placements={placements}");
}

#[test]
fn ordinary_catalog_first_registered_provider_resources() {
    verify_registered_provider_resources(&[5, 6, 7, 8, 9, 1000, 101, 102], 512);
}

#[test]
fn gate19_extended_registered_provider_resources() {
    verify_registered_provider_resources(&[103, 104], 148);
}

fn verify_district_actual_source_loot_tapes(expected: &[(u32, usize)], total: usize, region: &str) {
    use dof100_native_host::ordinary_catalog::additional;
    let root = std::path::PathBuf::from(std::env::var("GATE19_SOURCE_DIR").unwrap());
    let mut cases_checked = 0;
    let mut draws_checked = 0;
    for &(dungeon, expected_count) in expected {
        let data: Value = serde_json::from_slice(
            &std::fs::read(root.join(format!("ordinary{dungeon}-loot-tapes.json"))).unwrap(),
        )
        .unwrap();
        let source_catalog: Value = serde_json::from_slice(
            &std::fs::read(root.join(format!("ordinary{dungeon}-source-catalog.json"))).unwrap(),
        )
        .unwrap();
        let (_, route) = additional(dungeon).unwrap();
        let pinned: Value = serde_json::from_slice(route.metadata).unwrap();
        assert_eq!(source_catalog, pinned);
        let cases = data["Cases"].as_array().unwrap();
        assert_eq!(cases.len(), expected_count);
        for case in cases {
            let context = LootContext {
                dungeon,
                map: case["Map"].as_u64().unwrap() as u32,
                actor: case["Actor"].as_u64().unwrap() as u32,
                level: case["Level"].as_i64().unwrap() as i32,
                kind: case["Kind"].as_i64().unwrap() as i32,
                difficulty: case["Difficulty"].as_i64().unwrap() as i32,
                members: 1,
                monster: case["Monster"].as_u64().unwrap() as u32,
                allow_items: true,
                equipment_percent: data["Equipment"].as_i64().unwrap() as i32,
                world_percent: data["World"].as_i64().unwrap() as i32,
            };
            let mut tape = Tape {
                calls: case["Calls"].as_array().unwrap(),
                at: 0,
            };
            let result = roll_loot(&context, &mut tape).unwrap();
            assert_eq!(serde_json::to_value(result).unwrap(), case["Loot"]);
            assert_eq!(tape.at, tape.calls.len());
            cases_checked += 1;
            draws_checked += tape.at;
        }
    }
    assert_eq!(cases_checked, total);
    println!("RUST_{region}_LOOT_TAPES_PASS cases={cases_checked} draws={draws_checked}");
}

#[test]
#[ignore = "actual original Gate19 provider tapes, generated in focused Actions only"]
fn gate19_actual_source_loot_tapes() {
    verify_district_actual_source_loot_tapes(&[(101, 1320), (102, 1200)], 2520, "GATE19");
}

#[test]
#[ignore = "actual original Gate19 extended provider tapes, generated in focused Actions only"]
fn gate19_extended_actual_source_loot_tapes() {
    verify_district_actual_source_loot_tapes(&[(103, 930), (104, 1290)], 2220, "GATE19");
}

#[test]
fn gate32_registered_provider_resources() {
    verify_registered_provider_resources(&[190, 191, 192, 193, 194], 539);
}

#[test]
#[ignore = "actual original Gate32 provider tapes, generated in focused Actions only"]
fn gate32_actual_source_loot_tapes() {
    verify_district_actual_source_loot_tapes(
        &[
            (190, 1590),
            (191, 1650),
            (192, 1320),
            (193, 1575),
            (194, 1950),
        ],
        8085,
        "GATE32",
    );
}
