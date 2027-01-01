//! Read-only Exile result classification from fixed fd72 source ExileRun.cs
//! e323b7c0b64e7217f978a638ae89185fdb024588, IsTerminal and ProgressPacket.
//! Does not advance phases, determine entry, create a run or compute time.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExileObservedPhase {
    Recruiting,
    Countdown,
    Active,
    Completed,
    NativeState4,
    Failed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExileResultDescription {
    NoFinalResult,
    SuccessDisplay,
    FailureDisplay,
}

impl ExileObservedPhase {
    /// Classify an existing, independently observed phase only.
    pub fn from_observed_value(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Recruiting),
            1 => Some(Self::Countdown),
            2 => Some(Self::Active),
            3 => Some(Self::Completed),
            4 => Some(Self::NativeState4),
            5 => Some(Self::Failed),
            _ => None,
        }
    }

    /// Source ProgressPacket represents original phases 3 and 4 as the
    /// same success display, while preserving their different phase identities.
    pub fn result_description(self) -> ExileResultDescription {
        match self {
            Self::Recruiting | Self::Countdown | Self::Active => {
                ExileResultDescription::NoFinalResult
            }
            Self::Completed | Self::NativeState4 => ExileResultDescription::SuccessDisplay,
            Self::Failed => ExileResultDescription::FailureDisplay,
        }
    }

    pub fn observed_is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::NativeState4 | Self::Failed)
    }
}

#[cfg(test)]
mod tests {
    use super::{ExileObservedPhase as Phase, ExileResultDescription as Result};

    #[test]
    fn source_existing_phase_result_description_is_exact() {
        for (phase, expected, result, terminal) in [
            (0, Phase::Recruiting, Result::NoFinalResult, false),
            (1, Phase::Countdown, Result::NoFinalResult, false),
            (2, Phase::Active, Result::NoFinalResult, false),
            (3, Phase::Completed, Result::SuccessDisplay, true),
            (4, Phase::NativeState4, Result::SuccessDisplay, true),
            (5, Phase::Failed, Result::FailureDisplay, true),
        ] {
            let observed = Phase::from_observed_value(phase).unwrap();
            assert_eq!(observed, expected);
            assert_eq!(observed.result_description(), result);
            assert_eq!(observed.observed_is_terminal(), terminal);
        }
        assert_ne!(Phase::Completed, Phase::NativeState4);
    }

    #[test]
    fn unknown_observed_phases_have_no_description() {
        for unknown in 6..=u8::MAX {
            assert_eq!(Phase::from_observed_value(unknown), None);
        }
    }
}
