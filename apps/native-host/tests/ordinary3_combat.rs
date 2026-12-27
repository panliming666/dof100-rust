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
    assert!(std::fs::metadata(&path).unwrap().len() < 268_435_456);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let data = &source["Game"]["OrdinaryThreeCombat"];
    assert_eq!(combat_metadata().unwrap(), *data);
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
