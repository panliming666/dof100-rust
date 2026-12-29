use dof100_native_host::{
    ordinary3_combat::{DrawKind, LootRandom},
    store::StoreError,
    wisdom_pillar::{
        self, RewardPlan,
        rewards::{self, RewardSettings},
    },
};
use serde_json::Value;
use std::collections::VecDeque;

struct Draws(VecDeque<(i64, i64)>);
impl LootRandom for Draws {
    fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
        assert_eq!(kind, DrawKind::NextInt64);
        assert_eq!(min, 0);
        let (bound, value) = self
            .0
            .pop_front()
            .expect("original complete draw transcript");
        assert_eq!(max, bound, "same original request bounds and call order");
        Ok(value)
    }
}
#[test]
fn actual_fd72_wisdom_admission_rewards_and_draw_order() {
    let source = std::env::var("CSHARP_WISDOM_REWARDS_JSON")
        .ok()
        .map(|path| {
            assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
            serde_json::from_slice::<Value>(&std::fs::read(path).unwrap()).unwrap()
        });
    let data = source
        .as_ref()
        .unwrap_or_else(|| wisdom_pillar::metadata().unwrap());
    let cases = data
        .get("Cases")
        .unwrap_or(&data["Plans"])
        .as_array()
        .unwrap();
    for case in cases {
        let mut random = Draws(
            case["Draws"]
                .as_array()
                .unwrap()
                .iter()
                .map(|draw| {
                    (
                        draw["Bound"].as_i64().unwrap(),
                        draw["Value"].as_i64().unwrap(),
                    )
                })
                .collect(),
        );
        let settings = RewardSettings {
            jewel_bonus: case["JewelBonus"].as_bool().unwrap_or(false),
            epic_factor: case["EpicFactor"].as_i64().unwrap_or(1) as i32,
            epic_percent: case["EpicPercent"].as_i64().unwrap_or(100) as i32,
            mythic_percent: case["MythicPercent"].as_i64().unwrap_or(100) as i32,
        };
        let plan = rewards::prepare(
            case["Difficulty"].as_u64().unwrap() as u8,
            settings,
            &mut random,
        )
        .unwrap();
        assert!(random.0.is_empty(), "no omitted source draw");
        let expected: RewardPlan = serde_json::from_value(case.clone()).unwrap();
        assert_eq!(
            plan, expected,
            "original frozen reward plan in original item order"
        );
    }
    let mut count = 0;
    if let Some(rows) = data["Counts"].as_array() {
        for row in rows {
            assert_eq!(
                rewards::epic_count(
                    row["Attempts"].as_i64().unwrap() as i32,
                    f64::from_bits(
                        u64::from_str_radix(row["ProbabilityBits"].as_str().unwrap(), 16).unwrap()
                    ),
                    f64::from_bits(
                        u64::from_str_radix(row["RollBits"].as_str().unwrap(), 16).unwrap()
                    )
                )
                .unwrap(),
                row["Count"].as_i64().unwrap() as i32
            );
            count += 1;
        }
    }
    if source.is_some() {
        assert_eq!(cases.len(), 192);
        assert_eq!(count, 36);
    } else {
        assert_eq!(cases.len(), 12);
    }
    println!(
        "NATIVE_FD72_WISDOM_REWARDS_PASS cases={} counts={count} host=false",
        cases.len()
    );
}

#[test]
fn invalid_entropy_is_rejected_without_substitute_rewards() {
    struct Outside(bool);
    impl LootRandom for Outside {
        fn draw(&mut self, _: DrawKind, _: i64, max: i64) -> Result<i64, StoreError> {
            Ok(if self.0 { -1 } else { max })
        }
    }
    for negative in [true, false] {
        assert!(rewards::prepare(0, RewardSettings::default(), &mut Outside(negative)).is_err());
    }
    for (n, p, r) in [
        (0, 0.5, 0.0),
        (65, 0.5, 0.0),
        (1, 0.0, 0.0),
        (1, 1.1, 0.0),
        (1, 0.5, -0.1),
        (1, 0.5, 1.0),
    ] {
        assert!(rewards::epic_count(n, p, r).is_err());
    }
}
