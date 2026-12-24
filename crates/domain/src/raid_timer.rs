//! Read-only timing projection for an independently verified raid phase.
use super::RaidKind;
use std::{error::Error, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RaidPhase {
    First,
    Rest,
    Second,
}

impl RaidPhase {
    pub fn seconds(self, kind: RaidKind) -> u32 {
        match (kind, self) {
            (_, Self::Rest) => 300,
            (RaidKind::Ozma, Self::First) => 1800,
            (RaidKind::Ozma, Self::Second) => 1200,
            (RaidKind::Sirocco, Self::First | Self::Second) => 2400,
        }
    }
}

/// This is a trusted run observation, not a client command.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RaidRunStatus {
    Active,
    Finished,
    Failed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RaidTimerError {
    InvalidUnixTime,
    DeadlineOverflow,
    ClockBeforeStart,
}

impl fmt::Display for RaidTimerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "raid timer: {self:?}")
    }
}
impl Error for RaidTimerError {}

/// Numeric projection matching the observed deadline and remaining seconds.
/// No byte encoder, dispatch, state advancement or automatic phase transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RaidTimerView {
    pub due_unix_seconds: u32,
    pub remaining_seconds: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RaidTimer {
    kind: RaidKind,
    phase: RaidPhase,
    started: u32,
    deadline: u32,
}

impl RaidTimer {
    /// Requires a phase already verified by the future raid state machine.
    /// Constructing a different phase is not an authorization to enter it.
    pub fn from_trusted_phase(
        kind: RaidKind,
        phase: RaidPhase,
        started_unix_seconds: i64,
    ) -> Result<Self, RaidTimerError> {
        let started = u32::try_from(started_unix_seconds)
            .map_err(|_| RaidTimerError::InvalidUnixTime)?;
        let deadline = started
            .checked_add(phase.seconds(kind))
            .ok_or(RaidTimerError::DeadlineOverflow)?;
        Ok(Self {
            kind,
            phase,
            started,
            deadline,
        })
    }

    pub fn kind(self) -> RaidKind {
        self.kind
    }

    pub fn phase(self) -> RaidPhase {
        self.phase
    }

    pub fn project(
        self,
        now_unix_seconds: i64,
        status: RaidRunStatus,
    ) -> Result<RaidTimerView, RaidTimerError> {
        if now_unix_seconds < i64::from(self.started) {
            return Err(RaidTimerError::ClockBeforeStart);
        }
        let remaining_seconds = if status == RaidRunStatus::Active {
            (i64::from(self.deadline) - now_unix_seconds).max(0) as u32
        } else {
            0
        };
        Ok(RaidTimerView {
            due_unix_seconds: self.deadline,
            remaining_seconds,
        })
    }
}
