//! Original two-piece avatar craft lifetime observation only.
//! Distinct existing legally owned inputs must already have been established
//! by the caller. This does not consume, produce, draw, or admit any item.

const DAY: i64 = 86_400;
const LIMIT: i64 = u32::MAX as i64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExistingAvatarCraftPeriod {
    pub period: i32,
    pub purchased_at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExistingAvatarPairDuration {
    pub same_current_owner: Option<bool>,
    pub distinct_legal_held_inputs: Option<bool>,
    pub first: ExistingAvatarCraftPeriod,
    pub second: ExistingAvatarCraftPeriod,
    pub now_unix: i64,
}

/// Time calculation only, not a resulting item or proof of craft eligibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AvatarCraftLifetime {
    pub remaining_seconds: i64,
    pub equivalent_period: i32,
    pub equivalent_purchased_at: i64,
}

// CharStore.AvatarCraftRemaining, not Packets.AvatarExpiry (display).
fn remaining(input: ExistingAvatarCraftPeriod, now: i64) -> Option<i64> {
    if input.period == 3 {
        return Some(0);
    }
    if !matches!(input.period, 1 | 2) || !(1..=LIMIT).contains(&input.purchased_at) {
        return None;
    }
    let duration = if input.period == 1 { 7 * DAY } else { 30 * DAY };
    let left = input.purchased_at.checked_add(duration)?.checked_sub(now)?;
    if !(1..=i64::from(i32::MAX)).contains(&left) || now.checked_add(left)? >= LIMIT {
        return None;
    }
    Some(left)
}

/// Original rejection distinctions for callers with an authenticated held pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AvatarCraftLifetimeFailure {
    Unproven,
    Expired,
    Mixed,
    Overflow,
}

pub fn inspect_existing_avatar_pair_lifetime(
    observed: ExistingAvatarPairDuration,
) -> Result<AvatarCraftLifetime, AvatarCraftLifetimeFailure> {
    use AvatarCraftLifetimeFailure::{Expired, Mixed, Overflow, Unproven};
    if observed.same_current_owner != Some(true)
        || observed.distinct_legal_held_inputs != Some(true)
        || !(0..=LIMIT).contains(&observed.now_unix)
    {
        return Err(Unproven);
    }
    let now = observed.now_unix;
    let first = remaining(observed.first, now).ok_or(Expired)?;
    let second = remaining(observed.second, now).ok_or(Expired)?;
    if (first == 0) != (second == 0) {
        return Err(Mixed);
    }
    let total = first.checked_add(second).ok_or(Overflow)?;
    let end = now.checked_add(total).ok_or(Overflow)?;
    if total > i64::from(i32::MAX) || end >= LIMIT {
        return Err(Overflow);
    }
    Ok(AvatarCraftLifetime {
        remaining_seconds: total,
        equivalent_period: if total == 0 { 3 } else { 2 },
        equivalent_purchased_at: if total == 0 {
            now
        } else {
            end.checked_sub(30 * DAY).ok_or(Overflow)?
        },
    })
}

pub fn observe_existing_avatar_pair_lifetime(
    observed: ExistingAvatarPairDuration,
) -> Option<AvatarCraftLifetime> {
    inspect_existing_avatar_pair_lifetime(observed).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    const NOW: i64 = 1_700_000_000;
    const NEAR: i64 = LIMIT - 100;
    const SMALL: i64 = 1_000_000_000;
    const MAX: i64 = i32::MAX as i64;

    fn item(period: i32, purchased_at: i64) -> ExistingAvatarCraftPeriod {
        ExistingAvatarCraftPeriod {
            period,
            purchased_at,
        }
    }
    fn view(
        first: ExistingAvatarCraftPeriod,
        second: ExistingAvatarCraftPeriod,
        now_unix: i64,
    ) -> ExistingAvatarPairDuration {
        ExistingAvatarPairDuration {
            same_current_owner: Some(true),
            distinct_legal_held_inputs: Some(true),
            first,
            second,
            now_unix,
        }
    }
    fn result(now: i64, left: i64) -> AvatarCraftLifetime {
        AvatarCraftLifetime {
            remaining_seconds: left,
            equivalent_period: if left == 0 { 3 } else { 2 },
            equivalent_purchased_at: if left == 0 {
                now
            } else {
                now + left - 30 * DAY
            },
        }
    }

    #[test]
    fn original_avatar_craft_lifetime_formula_and_boundaries() {
        let cases = [
            (
                view(item(3, 0), item(3, NOW - 99), NOW),
                Some(result(NOW, 0)),
            ),
            (
                view(item(1, NOW - 5 * DAY), item(2, NOW - 29 * DAY), NOW),
                Some(result(NOW, 3 * DAY)),
            ),
            (view(item(3, 0), item(1, NOW - 6 * DAY), NOW), None),
            (
                view(item(1, NOW - 7 * DAY), item(1, NOW - 6 * DAY), NOW),
                None,
            ),
            (view(item(0, NOW), item(1, NOW - 6 * DAY), NOW), None),
            (view(item(1, 0), item(2, NOW), NOW), None),
            (view(item(1, LIMIT + 1), item(2, NOW), NOW), None),
            (
                view(item(1, NOW + 1), item(1, NOW), NOW),
                Some(result(NOW, 14 * DAY + 1)),
            ),
            (
                view(
                    item(1, NEAR - 7 * DAY + 50),
                    item(1, NEAR - 7 * DAY + 50),
                    NEAR,
                ),
                None,
            ),
            (
                view(
                    item(1, NEAR - 7 * DAY + 49),
                    item(1, NEAR - 7 * DAY + 50),
                    NEAR,
                ),
                Some(result(NEAR, 99)),
            ),
            (
                view(
                    item(1, NEAR - 7 * DAY + 100),
                    item(1, NEAR - 7 * DAY + 1),
                    NEAR,
                ),
                None,
            ),
            (
                view(
                    item(2, SMALL + MAX - 30 * DAY),
                    item(1, SMALL - 7 * DAY + 1),
                    SMALL,
                ),
                None,
            ),
            (
                view(
                    item(1, SMALL + MAX / 2 - 7 * DAY),
                    item(2, SMALL + MAX - MAX / 2 - 30 * DAY),
                    SMALL,
                ),
                Some(result(SMALL, MAX)),
            ),
            (view(item(3, 0), item(3, 0), LIMIT), None),
        ];
        for (case, want) in cases {
            assert_eq!(observe_existing_avatar_pair_lifetime(case), want);
        }
    }

    #[test]
    fn lifetime_observation_is_not_ownership_or_admission() {
        let existing = view(item(3, 0), item(3, NOW), NOW);
        for unknown in [
            ExistingAvatarPairDuration {
                same_current_owner: None,
                ..existing
            },
            ExistingAvatarPairDuration {
                same_current_owner: Some(false),
                ..existing
            },
            ExistingAvatarPairDuration {
                distinct_legal_held_inputs: None,
                ..existing
            },
            ExistingAvatarPairDuration {
                distinct_legal_held_inputs: Some(false),
                ..existing
            },
            ExistingAvatarPairDuration {
                now_unix: -1,
                ..existing
            },
        ] {
            assert_eq!(observe_existing_avatar_pair_lifetime(unknown), None);
        }
    }
}
