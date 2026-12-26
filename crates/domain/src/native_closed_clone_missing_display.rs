//! Closed eight-slot clone-piece count display for the two original
//! regression families. It is not a title condition or a general catalog.

use crate::native_avatar_period_display::{
    AvatarPeriodDisplayError, EXPIRED_DISPLAY_VALUE, ObservedAvatarPeriod,
    observe_avatar_period_display,
};
use crate::native_title_clone_metadata::title_clone_source_template;

// Exact slot order in the C# NativeCloneTitleExpiryRegression fixture.
const RARE: [u32; 8] = [42601, 42603, 42605, 42609, 42611, 42615, 42607, 42613];
const UNIQUE: [u32; 8] = [
    401550201, 401560132, 401570103, 401500167, 401510140, 401540137, 401520116, 401530110,
];
const ORDINARY_SLOT_ZERO: u32 = 39032;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClosedCloneSlotObservation {
    Empty,
    Unknown,
    Piece {
        template: u32,
        raw_period: Option<i32>,
        purchased_at_unix: Option<i64>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClosedCloneDisplayError {
    UnknownObservation,
    UnsupportedTemplateOrSlot,
    UnknownTime,
    InvalidTime,
    UnsupportedOrdinaryPeriod,
    Period(AvatarPeriodDisplayError),
}

/// Count missing pieces in an explicit, complete synthetic eight-slot
/// observation. Only the two fixture families and their one known
/// ordinary replacement are supported. No role or title eligibility
/// is inferred from the returned display number.
pub fn observe_closed_clone_missing_display(
    now_unix: Option<i64>,
    slots: &[ClosedCloneSlotObservation; 8],
) -> Result<u8, ClosedCloneDisplayError> {
    use ClosedCloneDisplayError as E;
    use ClosedCloneSlotObservation as S;

    let now = now_unix.ok_or(E::UnknownTime)?;
    if now < 0 {
        return Err(E::InvalidTime);
    }
    let mut missing = 0;
    for (slot, observed) in slots.iter().copied().enumerate() {
        match observed {
            S::Empty => missing += 1,
            S::Unknown => return Err(E::UnknownObservation),
            S::Piece {
                template,
                raw_period,
                purchased_at_unix,
            } => {
                let ordinary = slot == 0 && template == ORDINARY_SLOT_ZERO;
                let clone = (template == RARE[slot] || template == UNIQUE[slot])
                    && title_clone_source_template(template).is_some();
                if !ordinary && !clone {
                    return Err(E::UnsupportedTemplateOrSlot);
                }
                let period = observe_avatar_period_display(ObservedAvatarPeriod {
                    raw_period,
                    purchased_at_unix,
                    now_unix: Some(now),
                })
                .map_err(E::Period)?;
                if ordinary && raw_period != Some(3) {
                    return Err(E::UnsupportedOrdinaryPeriod);
                }
                if ordinary || period.remaining_value == EXPIRED_DISPLAY_VALUE {
                    missing += 1;
                }
            }
        }
    }
    Ok(missing)
}
