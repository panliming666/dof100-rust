//! Original Oculus base-damage bonus display, not a damage multiplier.
//! Fixed fd72 OculusRun.cs 0fe9b1e162a4b23af61b19c11e6ece73ca7d8553
//! NativeBaseDamageBonusPercent, oculus-rules.json
//! 349578bfafa4df40f69e0da519c9c237eb5667b8.
//! The observed named count is independently established; no actor, fight,
//! defeated fact, damage, qualification or game state is created.

/// All four original observed modes (0/2/3/6) have two named opponents and
/// the same base-display prefix values [35, 50]. The source adds the prefix
/// by count, rather than combining or reordering individual opponent bonuses.
/// The original explicitly describes this as not an extra server multiplier.
pub fn observed_oculus_base_bonus_percent(observed_named_count: u8) -> Option<u8> {
    match observed_named_count {
        0 => Some(0),
        1 => Some(35),
        2 => Some(85),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_named_count_prefix_is_additive_not_multiplicative() {
        assert_eq!(observed_oculus_base_bonus_percent(0), Some(0));
        assert_eq!(observed_oculus_base_bonus_percent(1), Some(35));
        assert_eq!(observed_oculus_base_bonus_percent(2), Some(85));
    }

    #[test]
    fn no_bonus_description_for_unobserved_source_count() {
        for count in 3..=u8::MAX {
            assert_eq!(observed_oculus_base_bonus_percent(count), None);
        }
    }
}
