//! Original avatar period display arithmetic only.
//! C# Packets.cs 95d9ca89 AvatarExpiry and CharStore.cs 471481ee
//! define the source calculation and supported raw periods 1..3.
//! No expiration handling, equipment changes or message output.

pub const EXPIRED_DISPLAY_VALUE: u32 = u32::MAX;
pub const MAX_REMAINING_DISPLAY: u32 = i32::MAX as u32;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedAvatarPeriod {
    pub raw_period: Option<i32>,
    pub purchased_at_unix: Option<i64>,
    pub now_unix: Option<i64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AvatarPeriodDisplay {
    pub remaining_value: u32,
    pub expires_at: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AvatarPeriodDisplayError {
    UnknownPeriod,
    UnsupportedPeriod,
    UnknownPurchasedAt,
    UnknownNow,
    InvalidTime,
    ExpiryOutOfRange,
}

/// Convert explicit observed timestamps and period into the original
/// pair of display numbers. Missing/invalid inputs and overflowing
/// absolute expiry are rejected rather than guessed or truncated.
/// This does not decide item usability or change an observed timestamp.
pub fn observe_avatar_period_display(
    observed: ObservedAvatarPeriod,
) -> Result<AvatarPeriodDisplay, AvatarPeriodDisplayError> {
    use AvatarPeriodDisplayError as E;
    let period = observed.raw_period.ok_or(E::UnknownPeriod)?;
    if !(1..=3).contains(&period) {
        return Err(E::UnsupportedPeriod);
    }
    let purchased_at = observed.purchased_at_unix.ok_or(E::UnknownPurchasedAt)?;
    let now = observed.now_unix.ok_or(E::UnknownNow)?;
    if purchased_at < 0 || now < 0 {
        return Err(E::InvalidTime);
    }
    if period == 3 {
        return Ok(AvatarPeriodDisplay {
            remaining_value: 0,
            expires_at: 0,
        });
    }
    let days = if period == 1 { 7_i64 } else { 30 };
    let expiry = purchased_at
        .checked_add(days * 86_400)
        .ok_or(E::ExpiryOutOfRange)?;
    let expires_at = u32::try_from(expiry).map_err(|_| E::ExpiryOutOfRange)?;
    let remaining_value = if expiry <= now {
        EXPIRED_DISPLAY_VALUE
    } else {
        (expiry - now).min(i64::from(MAX_REMAINING_DISPLAY)) as u32
    };
    Ok(AvatarPeriodDisplay {
        remaining_value,
        expires_at,
    })
}
