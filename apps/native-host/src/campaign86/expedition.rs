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

pub(crate) fn append(
    level: i32,
    percent: i32,
    random: &mut impl LootRandom,
    loot: &mut Vec<LootItem>,
) -> Result<(), StoreError> {
    if !active(ITEM) || !(1..=101).contains(&level) || loot.iter().any(|r| r.item == ITEM) {
        return Ok(());
    }
    // FreshRoot StoryRollScale = 10,000. One merged world entry per level.
    let roll = random.draw(DrawKind::NextMax, 0, 10_000)?;
    if !(0..10_000).contains(&roll) || percent < 0 {
        return Err(StoreError::InvalidRecord);
    }
    if roll < (6000 * i64::from(percent) / 100).min(10_000) {
        loot.push(LootItem {
            item: ITEM,
            count: 1,
        });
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
    fn expedition_exact_slot_and_weight() {
        for level in 0..=102 {
            for (rate, roll, won) in [
                (0, 0, false),
                (50, 2999, true),
                (50, 3000, false),
                (100, 5999, true),
                (100, 6000, false),
                (200, 9999, true),
            ] {
                let mut loot = vec![];
                for _ in 0..2 {
                    append(level, rate, &mut Fixed::<10000>(roll), &mut loot).unwrap();
                }
                let expected =
                    super::super::single_awakening() && (1..=101).contains(&level) && won;
                assert_eq!(loot.len(), usize::from(expected));
                if expected {
                    assert_eq!(
                        loot[0],
                        LootItem {
                            item: ITEM,
                            count: 1
                        }
                    );
                }
            }
        }
    }
}
