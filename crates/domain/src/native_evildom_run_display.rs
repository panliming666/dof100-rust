//! Fixed original Evildom ordinary operation-map display arithmetic.
//! Values describe already observed source facts only. This module does
//! not create an operation, room, actor, completion or permission, change
//! a clock, apply a combat buff, change statistics or encode any response.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedEvildomDisplay {
    pub completed: Option<bool>,
    /// Observed difference between expiry and observation, in 100ns ticks.
    pub remaining_ticks: Option<i64>,
    /// Independently observed clear labels for the unique two bonus roles.
    pub sword_cleared: Option<bool>,
    pub shield_cleared: Option<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EvildomDisplay {
    pub remaining_seconds: Option<u32>,
    /// Source describes this potential attack bonus; never modify STR/INT.
    pub displayed_bonus_percent: Option<u8>,
}

pub fn describe_evildom_display(observed: ObservedEvildomDisplay) -> EvildomDisplay {
    let remaining_seconds = match (observed.completed, observed.remaining_ticks) {
        (Some(true), _) => Some(0),
        (Some(false), Some(ticks)) => {
            // Fixed source: ceil remaining seconds, clamp to 0..3000.
            let bounded = ticks.clamp(0, 30_000_000_000);
            Some(((bounded + 9_999_999) / 10_000_000) as u32)
        }
        _ => None,
    };
    let displayed_bonus_percent = match (observed.sword_cleared, observed.shield_cleared) {
        (Some(sword), Some(shield)) => Some(15 * (u8::from(sword) + u8::from(shield))),
        _ => None,
    };
    EvildomDisplay {
        remaining_seconds,
        displayed_bonus_percent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn observed_time_uses_source_ceiling_limit_and_completed_override() {
        let mut observed = ObservedEvildomDisplay {
            completed: Some(false),
            remaining_ticks: None,
            sword_cleared: None,
            shield_cleared: None,
        };
        for (ticks, expected) in [
            (i64::MIN, 0),
            (0, 0),
            (1, 1),
            (10_000_000, 1),
            (10_000_001, 2),
            (30_000_000_000, 3000),
            (i64::MAX, 3000),
        ] {
            observed.remaining_ticks = Some(ticks);
            assert_eq!(
                describe_evildom_display(observed).remaining_seconds,
                Some(expected)
            );
        }
        observed.completed = Some(true);
        observed.remaining_ticks = None;
        assert_eq!(
            describe_evildom_display(observed).remaining_seconds,
            Some(0)
        );
        observed.completed = None;
        assert_eq!(describe_evildom_display(observed).remaining_seconds, None);
    }

    #[test]
    fn bonus_describes_only_both_known_role_observations() {
        let mut observed = ObservedEvildomDisplay {
            completed: None,
            remaining_ticks: None,
            sword_cleared: None,
            shield_cleared: None,
        };
        for (sword, shield, expected) in [
            (Some(false), Some(false), Some(0)),
            (Some(true), Some(false), Some(15)),
            (Some(false), Some(true), Some(15)),
            (Some(true), Some(true), Some(30)),
            (Some(true), None, None),
            (None, Some(false), None),
        ] {
            observed.sword_cleared = sword;
            observed.shield_cleared = shield;
            assert_eq!(
                describe_evildom_display(observed).displayed_bonus_percent,
                expected
            );
        }
    }
}
