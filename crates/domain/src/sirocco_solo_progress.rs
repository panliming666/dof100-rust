//! Narrow original Sirocco guide/squad map-gate and timer state machine.
//! Synthetic trusted observations only: no real admission payment, combat,
//! reward, counter, persistence or client integration.
use crate::raid_admission::{RaidKind, RaidMemberId, RaidMode, RaidPhase, RaidRunStatus};
use std::{collections::BTreeSet, num::NonZeroU64};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SiroccoSoloScope {
    pub run: NonZeroU64,
    pub member: RaidMemberId,
    pub mode: RaidMode,
}

/// Synthetic host-only observation of an independently confirmed admission.
/// A pure RaidEntryPlan is not payment evidence. There is currently no actual
/// paid raid repository, nor a production caller that constructs this value.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedSiroccoSoloAdmission {
    pub scope: SiroccoSoloScope,
    pub paid_ticket: u64,
    pub paid_verified: bool,
    pub started_unix_seconds: i64,
}

/// The map actually selected for this run. The token is local to the in-memory
/// state machine, not a game protocol field or an authentication credential.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SiroccoSoloSelection {
    pub map: u32,
    pub token: u64,
}

/// Must be supplied by an independently trusted synthetic settlement source.
/// Receiving any client packet or selecting a map is NOT proof of a clear.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedSiroccoSoloClear {
    pub scope: SiroccoSoloScope,
    pub selected: SiroccoSoloSelection,
    pub settlement_verified: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SiroccoSoloError {
    UnsupportedMode,
    MissingPaidEvidence,
    ScopeMismatch,
    RevisionConflict,
    RevisionOverflow,
    InvalidUnixTime,
    ClockReversed,
    DeadlineOverflow,
    Terminal,
    SelectionInFlight,
    MapNotOpen,
    MissingSettlementEvidence,
    SelectionMismatch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SiroccoSoloView {
    pub revision: u64,
    pub phase: RaidPhase,
    pub status: RaidRunStatus,
    pub due_unix_seconds: u32,
    pub remaining_seconds: u32,
    pub selected: Option<SiroccoSoloSelection>,
    pub first_exit: Option<u32>,
    pub last_exit: Option<u32>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SiroccoSoloProgress {
    scope: SiroccoSoloScope,
    phase: RaidPhase,
    status: RaidRunStatus,
    deadline: u32,
    last_observed: u32,
    revision: u64,
    selected: Option<SiroccoSoloSelection>,
    first_exit: Option<u32>,
    last_exit: Option<u32>,
    cleared: BTreeSet<u32>,
}

impl SiroccoSoloProgress {
    pub fn from_synthetic_trusted_admission(
        evidence: TrustedSiroccoSoloAdmission,
    ) -> Result<Self, SiroccoSoloError> {
        use SiroccoSoloError as E;
        if !matches!(
            evidence.scope.mode,
            RaidMode::SiroccoGuide | RaidMode::SiroccoSquad
        ) {
            return Err(E::UnsupportedMode);
        }
        if !evidence.paid_verified || evidence.paid_ticket != evidence.scope.mode.ticket() {
            return Err(E::MissingPaidEvidence);
        }
        let now = u32::try_from(evidence.started_unix_seconds).map_err(|_| E::InvalidUnixTime)?;
        let deadline = Self::deadline(now, RaidPhase::First)?;
        Ok(Self {
            scope: evidence.scope,
            phase: RaidPhase::First,
            status: RaidRunStatus::Active,
            deadline,
            last_observed: now,
            revision: 0,
            selected: None,
            first_exit: None,
            last_exit: None,
            cleared: BTreeSet::new(),
        })
    }

    fn deadline(now: u32, phase: RaidPhase) -> Result<u32, SiroccoSoloError> {
        now.checked_add(phase.seconds(RaidKind::Sirocco))
            .ok_or(SiroccoSoloError::DeadlineOverflow)
    }

    fn first_base(&self) -> u32 {
        match self.scope.mode {
            RaidMode::SiroccoGuide => 100000387,
            RaidMode::SiroccoSquad => 100000447,
            _ => unreachable!("validated solo mode"),
        }
    }

    fn second_base(&self) -> u32 {
        self.first_base() + 16
    }

    pub fn scope(&self) -> SiroccoSoloScope {
        self.scope
    }

    pub fn view(&self) -> SiroccoSoloView {
        SiroccoSoloView {
            revision: self.revision,
            phase: self.phase,
            status: self.status,
            due_unix_seconds: self.deadline,
            remaining_seconds: if self.status == RaidRunStatus::Active {
                self.deadline.saturating_sub(self.last_observed)
            } else {
                0
            },
            selected: self.selected,
            first_exit: self.first_exit,
            last_exit: self.last_exit,
        }
    }

    pub fn cleared(&self) -> impl Iterator<Item = u32> + '_ {
        self.cleared.iter().copied()
    }

    pub fn completed_at(&self, map: u32) -> bool {
        self.status == RaidRunStatus::Finished
            && self.phase == RaidPhase::Second
            && map == self.second_base() + 8
            && self.last_exit == Some(map)
            && self.first_exit.is_some_and(|first| {
                matches!(first - self.first_base(), 14 | 15) && self.cleared.contains(&first)
            })
            && self.cleared.contains(&map)
    }

    fn first_open(&self, map: u32) -> bool {
        let base = self.first_base();
        let Some(offset) = map.checked_sub(base) else {
            return false;
        };
        let left = self.cleared.contains(&(base + 8)) || self.cleared.contains(&(base + 10));
        let right = self.cleared.contains(&(base + 9)) || self.cleared.contains(&(base + 11));
        self.first_exit.is_none()
            && match offset {
                0 => true,
                4..=7 => self.cleared.contains(&base),
                8 | 10 => !right && self.cleared.contains(&(base + 7)),
                9 | 11 => !left && self.cleared.contains(&(base + 7)),
                12 | 14 => self.cleared.contains(&(base + 10)),
                13 | 15 => self.cleared.contains(&(base + 11)),
                _ => false,
            }
    }

    fn second_open(&self, map: u32) -> bool {
        let base = self.second_base();
        let Some(offset) = map.checked_sub(base) else {
            return false;
        };
        self.first_exit.is_some()
            && match offset {
                0 => true,
                4 | 6 => self.cleared.contains(&base),
                11 | 12 => self.cleared.contains(&(base + 6)),
                13 => self.cleared.contains(&(base + 11)),
                8 => self.cleared.contains(&(base + 13)),
                _ => false,
            }
    }

    fn map_open(&self, map: u32) -> bool {
        self.status == RaidRunStatus::Active
            && !self.cleared.contains(&map)
            && match self.phase {
                RaidPhase::First => self.first_open(map),
                RaidPhase::Rest | RaidPhase::Second => self.second_open(map),
            }
    }

    /// Maps allowed by the last observed clock and actual clear set.
    /// In rest, the initial second-phase map is available for early start.
    /// Conservatively one active selection at a time; no retry/abandon support.
    pub fn available_maps(&self) -> Vec<u32> {
        if self.selected.is_some() {
            return Vec::new();
        }
        let base = match self.phase {
            RaidPhase::First => self.first_base(),
            RaidPhase::Rest | RaidPhase::Second => self.second_base(),
        };
        (base..=base + 15)
            .filter(|&map| self.map_open(map))
            .collect()
    }

    fn check(
        &self,
        scope: SiroccoSoloScope,
        expected_revision: u64,
    ) -> Result<(), SiroccoSoloError> {
        if scope != self.scope {
            return Err(SiroccoSoloError::ScopeMismatch);
        }
        if expected_revision != self.revision {
            return Err(SiroccoSoloError::RevisionConflict);
        }
        Ok(())
    }

    fn publish(&mut self, mut next: Self) -> Result<(), SiroccoSoloError> {
        if next != *self {
            next.revision = self
                .revision
                .checked_add(1)
                .ok_or(SiroccoSoloError::RevisionOverflow)?;
            *self = next;
        }
        Ok(())
    }

    fn set_phase(&mut self, phase: RaidPhase, now: u32) -> Result<(), SiroccoSoloError> {
        self.deadline = Self::deadline(now, phase)?;
        self.phase = phase;
        Ok(())
    }

    fn observe_time(&mut self, now_unix_seconds: i64) -> Result<(), SiroccoSoloError> {
        use SiroccoSoloError as E;
        let now = u32::try_from(now_unix_seconds).map_err(|_| E::InvalidUnixTime)?;
        if now < self.last_observed {
            return Err(E::ClockReversed);
        }
        let mut next = self.clone();
        next.last_observed = now;
        if next.status == RaidRunStatus::Active && now >= next.deadline {
            if next.phase == RaidPhase::Rest {
                // Original Tick starts the new deadline at actual observed time,
                // not at a historical planned break deadline.
                next.set_phase(RaidPhase::Second, now)?;
            } else {
                next.status = RaidRunStatus::Failed;
                next.selected = None;
            }
        }
        self.publish(next)
    }

    /// Explicit trusted clock observation. Scope and in-memory revision are
    /// checked before observing time. It never creates any clear.
    pub fn tick_trusted(
        &mut self,
        scope: SiroccoSoloScope,
        expected_revision: u64,
        now_unix_seconds: i64,
    ) -> Result<SiroccoSoloView, SiroccoSoloError> {
        self.check(scope, expected_revision)?;
        self.observe_time(now_unix_seconds)?;
        Ok(self.view())
    }

    /// Trusted host selects a map in this already-confirmed synthetic run.
    /// Time advances before the map gate, as in original CanEnter; a timed-out
    /// selection cannot be used to rewind time. An invalid map does not clear it.
    pub fn select_trusted(
        &mut self,
        scope: SiroccoSoloScope,
        expected_revision: u64,
        map: u32,
        now_unix_seconds: i64,
    ) -> Result<SiroccoSoloSelection, SiroccoSoloError> {
        use SiroccoSoloError as E;
        self.check(scope, expected_revision)?;
        self.observe_time(now_unix_seconds)?;
        if self.status != RaidRunStatus::Active {
            return Err(E::Terminal);
        }
        if self.selected.is_some() {
            return Err(E::SelectionInFlight);
        }
        if !self.map_open(map) {
            return Err(E::MapNotOpen);
        }
        let mut next = self.clone();
        if next.phase == RaidPhase::Rest {
            next.set_phase(RaidPhase::Second, next.last_observed)?;
        }
        let selected = SiroccoSoloSelection {
            map,
            token: next.revision.checked_add(1).ok_or(E::RevisionOverflow)?,
        };
        next.selected = Some(selected);
        self.publish(next)?;
        Ok(selected)
    }

    /// Only an independently confirmed settlement for the currently selected
    /// map/run/member/mode may progress. A stale token never clears a later map.
    pub fn settle_trusted(
        &mut self,
        expected_revision: u64,
        clear: TrustedSiroccoSoloClear,
        now_unix_seconds: i64,
    ) -> Result<SiroccoSoloView, SiroccoSoloError> {
        use SiroccoSoloError as E;
        self.check(clear.scope, expected_revision)?;
        if !clear.settlement_verified {
            return Err(E::MissingSettlementEvidence);
        }
        if self.selected != Some(clear.selected) {
            return Err(E::SelectionMismatch);
        }
        self.observe_time(now_unix_seconds)?;
        if self.status != RaidRunStatus::Active {
            return Err(E::Terminal);
        }
        let map = clear.selected.map;
        if self.selected != Some(clear.selected) || !self.map_open(map) {
            return Err(E::SelectionMismatch);
        }
        let mut next = self.clone();
        if !next.cleared.insert(map) {
            return Err(E::SelectionMismatch);
        }
        next.selected = None;
        if next.phase == RaidPhase::First {
            let base = next.first_base();
            let prerequisite = match map - base {
                14 => Some(base + 10),
                15 => Some(base + 11),
                _ => None,
            };
            if prerequisite.is_some_and(|branch| {
                [base, base + 7, branch]
                    .into_iter()
                    .all(|id| next.cleared.contains(&id))
            }) {
                next.first_exit = Some(map);
                next.set_phase(RaidPhase::Rest, next.last_observed)?;
            }
        } else if next.phase == RaidPhase::Second && map == next.second_base() + 8 {
            next.last_exit = Some(map);
            next.status = RaidRunStatus::Finished;
        }
        self.publish(next)?;
        Ok(self.view())
    }
}
