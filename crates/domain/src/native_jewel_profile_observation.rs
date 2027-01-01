//! Fixed fd72 observed Jewel native display comparison only.
//! Activities03/GameServer.JewelNative03.cs 32310ac5e01675fa9cdc431eb7537cb9ff4c2d54,
//! ApplyJewelSpeeds03. No ring item, set trigger, buff, player, eligibility,
//! temporary effect, base equipment, reward, protocol or write is created.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedJewelProfile {
    pub mp_recovery_tenths: u16,
    pub move_speed: u32,
    pub attack_speed: u16,
    pub cast_speed: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedJewelDisplayDeltas {
    /// Independently established source numeric display increment, not a gem.
    pub mp_recovery_increment: u16,
    /// Independently established source numeric display percentages.
    pub move_percent: u8,
    pub attack_percent: u8,
    pub cast_percent: u8,
}

fn rounded_observed_percent(before: u64, percent: u8, maximum: u64) -> u64 {
    ((before * (100 + u64::from(percent)) + 50) / 100).min(maximum)
}

/// Compare two independently observed presentations and their already known
/// numeric deltas. No stat vector, new effect, ring resolution or permission
/// is returned. An unconfigured delta tuple cannot be interpreted.
pub fn matches_observed_jewel_profile(
    before: ObservedJewelProfile,
    after: ObservedJewelProfile,
    deltas: Option<ObservedJewelDisplayDeltas>,
) -> Option<bool> {
    let d = deltas?;
    if !matches!(d.mp_recovery_increment, 0 | 360)
        || !matches!(
            (d.move_percent, d.attack_percent, d.cast_percent),
            (0, 0, 0)
                | (20, 20, 20)
                | (50, 100, 100)
                | (70, 120, 120)
                | (80, 80, 80)
                | (100, 100, 100)
                | (100, 50, 50)
                | (120, 70, 70)
        )
    {
        return None;
    }
    Some(
        after.mp_recovery_tenths
            == before
                .mp_recovery_tenths
                .saturating_add(d.mp_recovery_increment)
            && u64::from(after.move_speed)
                == rounded_observed_percent(
                    u64::from(before.move_speed),
                    d.move_percent,
                    u64::from(u32::MAX),
                )
            && u64::from(after.attack_speed)
                == rounded_observed_percent(
                    u64::from(before.attack_speed),
                    d.attack_percent,
                    u64::from(u16::MAX),
                )
            && u64::from(after.cast_speed)
                == rounded_observed_percent(
                    u64::from(before.cast_speed),
                    d.cast_percent,
                    u64::from(u16::MAX),
                ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observed_base_rounding_is_half_up_and_width_specific() {
        let before = ObservedJewelProfile {
            mp_recovery_tenths: 65_200,
            move_speed: 3,
            attack_speed: 3,
            cast_speed: 3,
        };
        let after = ObservedJewelProfile {
            mp_recovery_tenths: u16::MAX,
            move_speed: 5,
            attack_speed: 6,
            cast_speed: 6,
        };
        let observed = ObservedJewelDisplayDeltas {
            mp_recovery_increment: 360,
            move_percent: 50,
            attack_percent: 100,
            cast_percent: 100,
        };
        assert_eq!(
            matches_observed_jewel_profile(before, after, Some(observed)),
            Some(true)
        );
        let mut wrong = after;
        wrong.move_speed = 4;
        assert_eq!(
            matches_observed_jewel_profile(before, wrong, Some(observed)),
            Some(false)
        );
        let saturated = ObservedJewelProfile {
            mp_recovery_tenths: u16::MAX,
            move_speed: u32::MAX,
            attack_speed: u16::MAX,
            cast_speed: u16::MAX,
        };
        assert_eq!(
            matches_observed_jewel_profile(saturated, saturated, Some(observed)),
            Some(true)
        );
    }

    #[test]
    fn unknown_or_unconfigured_numeric_observations_do_not_compare() {
        let observed = ObservedJewelProfile {
            mp_recovery_tenths: 0,
            move_speed: 0,
            attack_speed: 0,
            cast_speed: 0,
        };
        assert_eq!(
            matches_observed_jewel_profile(observed, observed, None),
            None
        );
        let zero = ObservedJewelDisplayDeltas {
            mp_recovery_increment: 0,
            move_percent: 0,
            attack_percent: 0,
            cast_percent: 0,
        };
        assert_eq!(
            matches_observed_jewel_profile(observed, observed, Some(zero)),
            Some(true)
        );
        for incorrect in [
            ObservedJewelDisplayDeltas {
                mp_recovery_increment: 1,
                ..zero
            },
            ObservedJewelDisplayDeltas {
                cast_percent: 20,
                ..zero
            },
            ObservedJewelDisplayDeltas {
                move_percent: u8::MAX,
                ..zero
            },
        ] {
            assert_eq!(
                matches_observed_jewel_profile(observed, observed, Some(incorrect)),
                None
            );
        }
    }
}
