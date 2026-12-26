//! Exact restricted hundredths arithmetic for an observed Gitee display amount.
//! This is not the CN100 DGN3 calculation or a reward, role or eligibility model.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedGiteeExperienceEstimate {
    pub before_event: u32,
    pub after_event: u32,
}

/// Estimate only from an already supplied effective multiplier, level penalty
/// and effective type. The two multipliers are exact hundredths, not rounded
/// conversions of arbitrary C# Decimal inputs. Unsupported precision or
/// unknown source values must not be passed to this restricted display model.
pub fn estimate_observed_gitee_experience(
    basis: u32,
    multiplier_hundredths: u32,
    penalty_hundredths: u8,
    effective_type: u8,
    event_factor: u8,
) -> Option<ObservedGiteeExperienceEstimate> {
    if basis == 0
        || !(1..=112).contains(&penalty_hundredths)
        || effective_type > 3
        || !(1..=100).contains(&event_factor)
    {
        return None;
    }
    if multiplier_hundredths == 0 {
        return Some(ObservedGiteeExperienceEstimate {
            before_event: 0,
            after_event: 0,
        });
    }

    // All factors fit comfortably in u128; truncate only after both
    // exact hundredths factors, then clamp/saturate in the source order.
    let scaled_basis = u128::from(basis) * u128::from(multiplier_hundredths);
    let raw = scaled_basis * u128::from(penalty_hundredths) / 10_000;
    let normal = u32::try_from(raw.max(1)).unwrap_or(u32::MAX);
    let before_event = normal.saturating_mul(u32::from(effective_type) + 1);
    let after_event = before_event.saturating_mul(u32::from(event_factor));
    Some(ObservedGiteeExperienceEstimate {
        before_event,
        after_event,
    })
}
