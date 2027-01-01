//! Oculus prayer gauge display for existing observed runs only.
//! Fixed fd72 source OculusRun.cs 0fe9b1e162a4b23af61b19c11e6ece73ca7d8553
//! Prayer, and oculus-rules.json 349578bfafa4df40f69e0da519c9c237eb5667b8.
//! No run, elapsed clock, suppression event, expiration or eligibility is produced.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedOculusMode {
    Mode0,
    Mode2,
    Mode3,
    Mode6,
}

impl ObservedOculusMode {
    /// Source rules only; unknown modes are not projected.
    pub fn from_observed_mode(mode: u16) -> Option<Self> {
        match mode {
            0 => Some(Self::Mode0),
            2 => Some(Self::Mode2),
            3 => Some(Self::Mode3),
            6 => Some(Self::Mode6),
            _ => None,
        }
    }

    fn time_seconds(self) -> f64 {
        match self {
            Self::Mode3 => 900.0,
            Self::Mode0 | Self::Mode2 | Self::Mode6 => 1200.0,
        }
    }
}

/// Project the original numeric prayer gauge, not expiration or combat state.
/// The caller supplies an independently observed source elapsed seconds value
/// and suppression total; no source actor or suppression fact is inferred.
pub fn observed_prayer_percent(
    mode: ObservedOculusMode,
    elapsed_seconds: f64,
    suppressed: i32,
) -> Option<u8> {
    if !elapsed_seconds.is_finite() || suppressed < 0 {
        return None;
    }
    let raw = (elapsed_seconds.max(0.0) * 100.0 / mode.time_seconds()).floor();
    if raw > f64::from(i32::MAX) {
        return None;
    }
    Some(((raw as i32) - suppressed).clamp(0, 100) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_mode_prayer_floor_and_suppression() {
        for mode in [0, 2, 6] {
            let mode = ObservedOculusMode::from_observed_mode(mode).unwrap();
            assert_eq!(observed_prayer_percent(mode, 11.999, 0), Some(0));
            assert_eq!(observed_prayer_percent(mode, 12.0, 0), Some(1));
            assert_eq!(observed_prayer_percent(mode, 600.0, 20), Some(30));
            assert_eq!(observed_prayer_percent(mode, 1200.0, 0), Some(100));
            assert_eq!(observed_prayer_percent(mode, 1200.0, 25), Some(75));
            assert_eq!(observed_prayer_percent(mode, 1800.0, 10), Some(100));
            assert_eq!(observed_prayer_percent(mode, -1.0, 0), Some(0));
            assert_eq!(observed_prayer_percent(mode, 12.0, 2), Some(0));
        }
        let abyss = ObservedOculusMode::from_observed_mode(3).unwrap();
        assert_eq!(observed_prayer_percent(abyss, 8.999, 0), Some(0));
        assert_eq!(observed_prayer_percent(abyss, 9.0, 0), Some(1));
        assert_eq!(observed_prayer_percent(abyss, 450.0, 10), Some(40));
        assert_eq!(observed_prayer_percent(abyss, 900.0, 10), Some(90));
    }

    #[test]
    fn unknown_modes_or_nonrepresentable_observations_are_not_projected() {
        assert_eq!(ObservedOculusMode::from_observed_mode(1), None);
        let mode = ObservedOculusMode::Mode0;
        assert_eq!(observed_prayer_percent(mode, f64::NAN, 0), None);
        assert_eq!(observed_prayer_percent(mode, f64::INFINITY, 0), None);
        assert_eq!(observed_prayer_percent(mode, f64::MAX, 0), None);
        assert_eq!(observed_prayer_percent(mode, 1.0, -1), None);
    }
}
