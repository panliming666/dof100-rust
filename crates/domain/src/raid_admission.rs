//! Native Ozma/Sirocco first-entry policy and *uncommitted* debit proposals.
//! Not a bag mutation, admission receipt, storage transaction or network command.

use crate::{AccountId, CharacterId, FatigueDay, ItemId};
use std::{collections::BTreeSet, error::Error, fmt};

#[path = "raid_timer.rs"]
mod raid_timer;
pub use raid_timer::{RaidPhase, RaidRunStatus, RaidTimer, RaidTimerError, RaidTimerView};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RaidKind {
    Ozma,
    Sirocco,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum RaidMode {
    OzmaNormal,
    OzmaGuide,
    OzmaSquad,
    SiroccoNormal,
    SiroccoHard,
    SiroccoGuide,
    SiroccoSquad,
}

const OZMA_MODES: [RaidMode; 3] = [
    RaidMode::OzmaNormal,
    RaidMode::OzmaGuide,
    RaidMode::OzmaSquad,
];
const SIROCCO_MODES: [RaidMode; 4] = [
    RaidMode::SiroccoNormal,
    RaidMode::SiroccoHard,
    RaidMode::SiroccoGuide,
    RaidMode::SiroccoSquad,
];

impl RaidMode {
    pub fn ticket(self) -> u64 {
        match self {
            Self::OzmaNormal => 490021188,
            Self::OzmaGuide | Self::OzmaSquad => 490021190,
            Self::SiroccoNormal => 10316036,
            Self::SiroccoHard => 490018323,
            Self::SiroccoGuide | Self::SiroccoSquad => 10316916,
        }
    }

    pub fn member_limit(self) -> usize {
        match self {
            Self::OzmaNormal => 12,
            Self::SiroccoNormal | Self::SiroccoHard => 16,
            _ => 1,
        }
    }

    /// Only first-entry maps confirmed by the pinned C# admission and stage tables.
    /// A shared map with ambiguous mode is intentionally not enough to select a plan.
    pub fn first_maps(self) -> &'static [u32] {
        match self {
            Self::OzmaNormal => &[
                100000592, 100000593, 100000594, 100000595, 100000602, 100000604, 100000605,
                100000606,
            ],
            Self::OzmaGuide => &[
                100000593, 100000594, 100000595, 100000604, 100000605, 100000606, 400001551,
                400001553,
            ],
            Self::OzmaSquad => &[
                100000593, 100000594, 100000595, 100000604, 100000605, 100000606, 400001556,
                400001558,
            ],
            Self::SiroccoNormal => &[100000231, 100000232, 100000233, 100000234],
            Self::SiroccoHard => &[100000343, 100000344, 100000345, 100000346],
            Self::SiroccoGuide => &[100000387],
            Self::SiroccoSquad => &[100000447],
        }
    }
}

/// Day boundary is China 06:00 (UTC previous day 22:00); weekly raid bucket
/// begins Saturday at the same boundary. Values come from a trusted clock.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RaidCalendar {
    day: FatigueDay,
    week_start: i64,
}

impl RaidCalendar {
    pub fn from_unix_seconds(seconds: i64) -> Self {
        let day = FatigueDay::from_unix_seconds(seconds);
        // Unix day 0 is Thursday; ordinal 2 is the first Saturday.
        let ordinal = day.ordinal();
        let week_start = ordinal - (ordinal - 2).rem_euclid(7);
        Self { day, week_start }
    }

    pub fn day(self) -> FatigueDay {
        self.day
    }

    pub fn week_start(self) -> i64 {
        self.week_start
    }
}

/// Explicit trusted snapshot. Missing or stale dates require normalization
/// at the future persistence boundary; this planner never resets a quota.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RaidQuota {
    pub day: Option<FatigueDay>,
    pub week_start: Option<i64>,
    pub daily_entries: u8,
    pub weekly_clears: u8,
    pub hard_clear_week: Option<i64>,
}

impl RaidQuota {
    pub fn fresh(calendar: RaidCalendar) -> Self {
        Self {
            day: Some(calendar.day()),
            week_start: Some(calendar.week_start()),
            daily_entries: 0,
            weekly_clears: 0,
            hard_clear_week: None,
        }
    }

    fn validate(self, calendar: RaidCalendar) -> Result<(), RaidAdmissionError> {
        if self.day != Some(calendar.day()) || self.week_start != Some(calendar.week_start()) {
            return Err(RaidAdmissionError::UnverifiedDates);
        }
        if self
            .hard_clear_week
            .is_some_and(|week| week > calendar.week_start() || week.rem_euclid(7) != 2)
        {
            return Err(RaidAdmissionError::UnverifiedDates);
        }
        Ok(())
    }

    fn permits(self, mode: RaidMode, calendar: RaidCalendar) -> bool {
        self.daily_entries < 1
            && self.weekly_clears < 2
            && !(mode == RaidMode::SiroccoHard
                && self.hard_clear_week == Some(calendar.week_start()))
    }
}

/// An internally verified ordinary bag row, including whether the slot is
/// locked. This is not a client request or a claim that the inventory exists
/// in the current Rust native-bag catalog.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RaidBagRow {
    pub slot: u16,
    pub item: ItemId,
    pub quantity: u64,
    pub locked: bool,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct RaidMemberId {
    pub owner: AccountId,
    pub character: CharacterId,
}

/// The application must verify ownership and the live roster independently,
/// and supply the complete authoritative slot and raid counter projection.
#[derive(Clone, Copy, Debug)]
pub struct RaidMemberView<'a> {
    pub member: RaidMemberId,
    pub level: u8,
    pub quota: RaidQuota,
    pub bag: &'a [RaidBagRow],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RaidAdmissionError {
    InvalidRoster,
    InvalidLevel,
    InvalidBag,
    UnverifiedDates,
    NoCommonMode,
    RosterChanged,
    UnsupportedMap,
    AmbiguousMap,
    MissingTicket,
    QuotaExhausted,
}

impl fmt::Display for RaidAdmissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "raid first-entry plan: {self:?}")
    }
}
impl Error for RaidAdmissionError {}

fn validate_roster(
    roster: &[RaidMemberView<'_>],
    calendar: RaidCalendar,
) -> Result<(), RaidAdmissionError> {
    if roster.is_empty() {
        return Err(RaidAdmissionError::InvalidRoster);
    }
    let mut characters = BTreeSet::new();
    let mut owners = BTreeSet::new();
    for player in roster {
        if !characters.insert(player.member.character) || !owners.insert(player.member.owner) {
            return Err(RaidAdmissionError::InvalidRoster);
        }
        if player.level != 100 {
            return Err(RaidAdmissionError::InvalidLevel);
        }
        player.quota.validate(calendar)?;
        let mut slots = BTreeSet::new();
        for row in player.bag {
            if row.slot < 3 || row.quantity == 0 || !slots.insert(row.slot) {
                return Err(RaidAdmissionError::InvalidBag);
            }
        }
    }
    Ok(())
}

fn ticket_for(player: &RaidMemberView<'_>, mode: RaidMode) -> Option<RaidBagRow> {
    player
        .bag
        .iter()
        .filter(|row| row.item.get() == mode.ticket() && !row.locked)
        .min_by_key(|row| row.slot)
        .copied()
}

/// Per-member compare-and-debit proposal. A later repository must compare
/// the full row revision, exact slot and quota together before committing.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RaidDebit {
    pub member: RaidMemberId,
    pub item: ItemId,
    pub slot: u16,
    pub expected_quantity: u64,
    pub next_quantity: u64,
    pub expected_quota: RaidQuota,
    pub next_quota: RaidQuota,
}

/// This has no paid flag, no receipt, and no transition to an active raid.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RaidEntryPlan {
    pub kind: RaidKind,
    pub mode: RaidMode,
    pub dungeon: u32,
    pub debits: Vec<RaidDebit>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RaidAdmission {
    kind: RaidKind,
    calendar: RaidCalendar,
    members: Vec<RaidMemberId>,
    candidates: BTreeSet<RaidMode>,
}

impl RaidAdmission {
    pub fn prepare(
        kind: RaidKind,
        roster: &[RaidMemberView<'_>],
        calendar: RaidCalendar,
    ) -> Result<Self, RaidAdmissionError> {
        validate_roster(roster, calendar)?;
        let modes: &[RaidMode] = match kind {
            RaidKind::Ozma => &OZMA_MODES,
            RaidKind::Sirocco => &SIROCCO_MODES,
        };
        let candidates: BTreeSet<_> = modes
            .iter()
            .copied()
            .filter(|mode| {
                roster.len() <= mode.member_limit()
                    && roster.iter().all(|player| {
                        player.quota.permits(*mode, calendar) && ticket_for(player, *mode).is_some()
                    })
            })
            .collect();
        if candidates.is_empty() {
            return Err(RaidAdmissionError::NoCommonMode);
        }
        Ok(Self {
            kind,
            calendar,
            members: roster.iter().map(|player| player.member).collect(),
            candidates,
        })
    }

    pub fn members(&self) -> &[RaidMemberId] {
        &self.members
    }

    pub fn candidate_modes(&self) -> impl Iterator<Item = RaidMode> + '_ {
        self.candidates.iter().copied()
    }

    fn mode_for(&self, map: u32) -> Result<RaidMode, RaidAdmissionError> {
        let mut candidates = self
            .candidate_modes()
            .filter(|mode| mode.first_maps().contains(&map));
        let mode = candidates
            .next()
            .ok_or(RaidAdmissionError::UnsupportedMap)?;
        // C# can resolve a single price without resolving same-price modes.
        // This narrower pure planner refuses both types of ambiguity.
        if candidates.next().is_some() {
            return Err(RaidAdmissionError::AmbiguousMap);
        }
        Ok(mode)
    }

    pub fn initial_maps(&self) -> BTreeSet<u32> {
        self.candidate_modes()
            .flat_map(|mode| mode.first_maps().iter().copied())
            .filter(|map| self.mode_for(*map).is_ok())
            .collect()
    }

    /// Pure revalidation at the payment boundary; no state is modified.
    /// Repeated planning cannot imply payment, even if the result is equal.
    pub fn plan_first_entry(
        &self,
        roster: &[RaidMemberView<'_>],
        map: u32,
        calendar: RaidCalendar,
    ) -> Result<RaidEntryPlan, RaidAdmissionError> {
        if calendar != self.calendar {
            return Err(RaidAdmissionError::UnverifiedDates);
        }
        validate_roster(roster, calendar)?;
        if !roster
            .iter()
            .map(|player| player.member)
            .eq(self.members.iter().copied())
        {
            return Err(RaidAdmissionError::RosterChanged);
        }
        let mode = self.mode_for(map)?;
        let mut debits = Vec::with_capacity(roster.len());
        for player in roster {
            if !player.quota.permits(mode, calendar) {
                return Err(RaidAdmissionError::QuotaExhausted);
            }
            let row = ticket_for(player, mode).ok_or(RaidAdmissionError::MissingTicket)?;
            let next_quota = RaidQuota {
                daily_entries: player.quota.daily_entries + 1,
                ..player.quota
            };
            debits.push(RaidDebit {
                member: player.member,
                item: row.item,
                slot: row.slot,
                expected_quantity: row.quantity,
                next_quantity: row.quantity - 1,
                expected_quota: player.quota,
                next_quota,
            });
        }
        Ok(RaidEntryPlan {
            kind: self.kind,
            mode,
            dungeon: map,
            debits,
        })
    }
}
