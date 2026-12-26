//! Source-derived read-only daily used-count display.
//! C# fc0bf97, CharStore.DevilService.cs 847b950b L29-31.
//! Compare complete observations of already normalized service days.
//! No entitlement, expiry, recovery, state mutation, or message logic.

use crate::FatigueDay;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedStaminaDay {
    pub stored_day: Option<FatigueDay>,
    pub current_service_day: Option<FatigueDay>,
    pub raw_stamina_used: Option<i32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct StaminaDayDisplay {
    pub stored_day: FatigueDay,
    pub current_service_day: FatigueDay,
    pub raw_stamina_used: i32,
    pub displayed_stamina_used: i32,
    /// The observed stored day is older; no persisted date changes here.
    pub older_day: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StaminaDayDisplayError {
    UnknownStoredDay,
    UnknownCurrentServiceDay,
    UnknownUsedCount,
    NegativeUsedCount,
}

/// Only the confirmed ordinary source date/count projection. The source
/// compares canonical service dates; already normalized days have the
/// same ordering. Unknown observations or negative counts are outside
/// this verified subset, not interpreted as an empty record.
pub fn observe_stamina_day_display(
    observed: ObservedStaminaDay,
) -> Result<StaminaDayDisplay, StaminaDayDisplayError> {
    use StaminaDayDisplayError as E;
    let stored_day = observed.stored_day.ok_or(E::UnknownStoredDay)?;
    let current_service_day = observed
        .current_service_day
        .ok_or(E::UnknownCurrentServiceDay)?;
    let raw_stamina_used = observed.raw_stamina_used.ok_or(E::UnknownUsedCount)?;
    if raw_stamina_used < 0 {
        return Err(E::NegativeUsedCount);
    }
    let older_day = stored_day < current_service_day;
    Ok(StaminaDayDisplay {
        stored_day,
        current_service_day,
        raw_stamina_used,
        displayed_stamina_used: if older_day { 0 } else { raw_stamina_used },
        older_day,
    })
}
