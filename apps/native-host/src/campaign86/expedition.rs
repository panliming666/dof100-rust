//! I profile: etc/worlddrop.etc and stackable/aradforge_economy/490986850.stk.
use crate::{
    ordinary3_combat::{DrawKind, LootItem, LootRandom},
    store::StoreError,
};

pub(crate) const ITEM: i64 = 490986850;
pub(crate) const CAP: i64 = 1_000_000;
pub(crate) const NPC_PRICE: i32 = 6_750_000 / 5;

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
    struct Fixed(i64);
    impl LootRandom for Fixed {
        fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            assert_eq!((kind, min, max), (DrawKind::NextMax, 0, 10000));
            Ok(self.0)
        }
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
                    append(level, rate, &mut Fixed(roll), &mut loot).unwrap();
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
