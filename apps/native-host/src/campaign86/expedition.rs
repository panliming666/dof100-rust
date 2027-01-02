//! I and J profiles: etc/worlddrop.etc and stackable/aradforge_economy/490986850.stk.
use crate::{
    ordinary3_combat::{DrawKind, LootItem, LootRandom},
    store::StoreError,
};

pub(crate) const ITEM: i64 = 490986850;
pub(crate) const CAP: i64 = 1_000_000;
pub(crate) const NPC_PRICE: i32 = 6_750_000 / 5;

// 5/9 for four, 4/9 for five. The expected sale value is exactly
// (5 * 4 + 4 * 5) / 9 * 1,350,000 = 6,000,000 before other drops.
pub(crate) fn seal_count(random: &mut impl LootRandom) -> Result<i64, StoreError> {
    match random.draw(DrawKind::NextMax, 0, 9)? {
        0..=4 => Ok(4),
        5..=8 => Ok(5),
        _ => Err(StoreError::InvalidRecord),
    }
}

pub(crate) fn active(item: i64) -> bool {
    item == ITEM && super::single_awakening()
}

// Sum of all positive item weights in each successive Q worlddrop.etc
// row (monster levels 1..101), including templates this host cannot grant.
// Keep that residual weight: excluding it would boost supported materials
// when the GM multiplier reaches the probability cap.
const TOTAL: [i64; 101] = [
    6310, 6310, 11310, 11310, 11310, 13310, 13310, 13310, 13460, 13460, 13460, 13460, 13460, 13460,
    13460, 13460, 13460, 13460, 13460, 14960, 14960, 14960, 14960, 14960, 15072, 15066, 15072,
    15066, 15072, 15066, 15072, 15066, 15072, 15066, 15072, 14266, 14272, 14266, 14272, 14266,
    14272, 14266, 14272, 14266, 14272, 14266, 14272, 14266, 19272, 19266, 19272, 19266, 19272,
    19266, 19272, 19266, 19272, 19266, 19272, 19266, 19290, 19284, 19290, 19284, 19290, 19284,
    19290, 19434, 19440, 19434, 19445, 19439, 14945, 14939, 14945, 14939, 14945, 14939, 14945,
    14939, 14947, 14941, 14947, 14941, 14947, 14941, 14947, 14941, 14947, 14941, 14947, 14941,
    14947, 14941, 14947, 14941, 14947, 14941, 14947, 14947, 14947,
];

// 10,000,000 / 1,350,000 = 200/27 units per ordinary full clear.
// One phase for the whole visit spreads the 7 or 8 units evenly. Using
// placement ordinals keeps the outcome independent of room/kill order.
pub(crate) fn ordinary_share(population: usize, ordinal: usize, phase: u64) -> i64 {
    if ordinal >= population {
        return 0;
    }
    let denominator = 27 * population as u128;
    let start = 200 * ordinal as u128 + u128::from(phase) % denominator;
    ((start + 200) / denominator - start / denominator) as i64
}

pub(crate) fn append_material(
    level: i32,
    percent: i32,
    materials: impl Iterator<Item = (i64, i32)>,
    random: &mut impl LootRandom,
    loot: &mut Vec<LootItem>,
) -> Result<(), StoreError> {
    if !active(ITEM) || !(1..=101).contains(&level) {
        return Ok(());
    }
    // Gitee LocalAwakeningMaterialDropCatalog.Sample: one world roll,
    // followed by one choice among all weights. A miss is never rerolled.
    // The ordinary payout replaces the 6000-point PVF trophy row.
    let total = TOTAL[(level - 1) as usize] - 6000;
    const SCALE: i64 = 100_000;
    let roll = random.draw(DrawKind::NextMax, 0, SCALE)?;
    if !(0..SCALE).contains(&roll) || percent < 0 {
        return Err(StoreError::InvalidRecord);
    }
    if roll >= (total * i64::from(percent) / 100).min(SCALE) {
        return Ok(());
    }
    let mut choice = random.draw(DrawKind::NextMax, 0, total)?;
    if !(0..total).contains(&choice) {
        return Err(StoreError::InvalidRecord);
    }
    for (item, weight) in materials.filter(|&(item, _)| item != ITEM) {
        choice -= i64::from(weight);
        if choice < 0 {
            loot.push(LootItem { item, count: 1 });
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixed<const MAX: i64>(i64);
    impl<const MAX: i64> LootRandom for Fixed<MAX> {
        fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!((kind, min, max), (DrawKind::NextMax, 0, MAX));
            Ok(self.0)
        }
    }
    #[test]
    fn seal_payout_distribution() {
        struct Roll(u32);
        impl LootRandom for Roll {
            fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
                assert_eq!((kind, min, max), (DrawKind::NextMax, 0, 9));
                self.0 = self.0.wrapping_mul(1664525).wrapping_add(1013904223);
                Ok(((u64::from(self.0) * 9) >> 32) as i64)
            }
        }
        for bad in [-1, 9] {
            assert!(seal_count(&mut Fixed::<9>(bad)).is_err());
        }
        let exact = (0..9)
            .map(|n| seal_count(&mut Fixed::<9>(n)).unwrap())
            .collect::<Vec<_>>();
        assert_eq!(exact, [4, 4, 4, 4, 4, 5, 5, 5, 5]);
        assert_eq!(
            exact.iter().sum::<i64>() * i64::from(NPC_PRICE),
            9 * 6_000_000
        );
        let mut rng = Roll(86001);
        let mut fives = 0;
        for _ in 0..10_000 {
            let n = seal_count(&mut rng).unwrap();
            assert!((4..=5).contains(&n));
            fives += n - 4;
        }
        let mean = (40_000 + fives) * i64::from(NPC_PRICE) / 10_000;
        eprintln!(
            "10000 seals, four={}, five={fives}, average={mean}",
            10000 - fives
        );
        assert!((mean - 6_000_000).abs() < 30_000);
    }
    #[test]
    fn starter86_expedition_ordinary_full_clear_value() {
        for n in [1, 2, 3, 7, 8, 50, 55, 78, 130] {
            let mut totals = vec![0; n];
            let mut sum = 0_i64;
            for phase in 0..27 * n {
                let mut count = 0;
                for (i, total) in totals.iter_mut().enumerate() {
                    let units = ordinary_share(n, i, phase as u64);
                    *total += units;
                    count += units;
                }
                assert!((7..=8).contains(&count));
                sum += count;
            }
            assert!(totals.iter().all(|&total| total == 200));
            assert_eq!(sum * i64::from(NPC_PRICE), 10_000_000 * 27 * n as i64);
        }
        assert_eq!(ordinary_share(0, 0, 0), 0);
    }
    #[test]
    fn starter86_expedition_exact_slot_and_weight() {
        struct Rolls(i64, i64);
        impl LootRandom for Rolls {
            fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
                assert_eq!((kind, min), (DrawKind::NextMax, 0));
                Ok(if max == 100_000 { self.0 } else { self.1 })
            }
        }
        for level in 0..=102 {
            let total = TOTAL[level.clamp(1i32, 101) as usize - 1] - 6000;
            for (rate, roll, choice, won) in [
                (0, 0, 0, false),
                (50, total / 2 - 1, 0, true),
                (50, total / 2, 0, false),
                (100, total - 1, 99, true),
                (100, 0, 100, false),
                (100, total, 0, false),
                (50000, 99999, 99, true),
            ] {
                let mut loot = vec![];
                append_material(
                    level,
                    rate,
                    [(ITEM, 6000), (3030, 100)].into_iter(),
                    &mut Rolls(roll, choice),
                    &mut loot,
                )
                .unwrap();
                let expected =
                    super::super::single_awakening() && (1..=101).contains(&level) && won;
                assert_eq!(loot.len(), usize::from(expected));
                if expected {
                    assert_eq!(
                        loot[0],
                        LootItem {
                            item: 3030,
                            count: 1
                        }
                    );
                }
            }
        }
    }
}
