//! Pure observation of a previously established recovery service and one
//! current ordinary solo entry. This module has no persistence, transport,
//! purchase, item, health, entitlement or reward operation. A future caller
//! must supply independently verified server-owned observations; none of
//! these fields establishes that authority on its own.

use crate::{AccountId, CharacterId};
use std::num::NonZeroU64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecoveryRole {
    pub account: AccountId,
    pub character: CharacterId,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedRecoveryContract {
    pub owner: AccountId,
    pub expiry: i64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecoveryPhase {
    SelectingEntry,
    InsideEntry,
    OutsideEntry,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedRecoveryEntry {
    pub role: RecoveryRole,
    /// Opaque, monotonically increasing entry identity within this session.
    pub generation: NonZeroU64,
    pub phase: RecoveryPhase,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RecoveryObservation {
    pub contract: Option<ObservedRecoveryContract>,
    pub selected: Option<RecoveryRole>,
    pub current_role: Option<bool>,
    pub entry: Option<ObservedRecoveryEntry>,
    pub verified_ordinary_solo: Option<bool>,
    pub alive: Option<bool>,
    pub rest_remaining: Option<u32>,
    pub settlement_started: Option<bool>,
    pub settlement_published: Option<bool>,
    pub observed_at: Option<i64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfirmationError {
    ContractMissing,
    ContractExpired,
    UnknownClock,
    UnknownRole,
    InactiveRole,
    WrongOwner,
    UnknownEntry,
    WrongEntryRole,
    UnsupportedEntry,
    NotAlive,
    RestNotClear,
    SettlementNotOpen,
    StaleEntry,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Confirmation {
    /// Only a new connection-local observation marker, not a health or
    /// inventory action and not an award.
    Marked,
    AlreadyMarked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Marker {
    role: RecoveryRole,
    generation: NonZeroU64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RecoveryObservationTracker {
    last: Option<Marker>,
}

impl RecoveryObservationTracker {
    /// Re-check every supplied observation even on a repeated request. Unknown
    /// inputs never default to an authorized state. A rejected observation
    /// leaves the tracker byte-for-byte unchanged.
    pub fn confirm(
        &mut self,
        observed: RecoveryObservation,
    ) -> Result<Confirmation, ConfirmationError> {
        use ConfirmationError as E;
        let contract = observed.contract.ok_or(E::ContractMissing)?;
        let at = observed
            .observed_at
            .filter(|v| *v >= 0)
            .ok_or(E::UnknownClock)?;
        if contract.expiry <= at {
            return Err(E::ContractExpired);
        }
        let role = observed.selected.ok_or(E::UnknownRole)?;
        if observed.current_role != Some(true) {
            return Err(E::InactiveRole);
        }
        if contract.owner != role.account {
            return Err(E::WrongOwner);
        }
        let entry = observed.entry.ok_or(E::UnknownEntry)?;
        if entry.role != role {
            return Err(E::WrongEntryRole);
        }
        if observed.verified_ordinary_solo != Some(true)
            || !matches!(
                entry.phase,
                RecoveryPhase::SelectingEntry | RecoveryPhase::InsideEntry
            )
        {
            return Err(E::UnsupportedEntry);
        }
        if observed.alive != Some(true) {
            return Err(E::NotAlive);
        }
        if observed.rest_remaining != Some(0) {
            return Err(E::RestNotClear);
        }
        if observed.settlement_started != Some(false)
            || observed.settlement_published != Some(false)
        {
            return Err(E::SettlementNotOpen);
        }
        let marker = Marker {
            role,
            generation: entry.generation,
        };
        if let Some(previous) = self.last {
            if previous.role.account != role.account {
                return Err(E::WrongOwner);
            }
            if previous.generation > marker.generation
                || (previous.generation == marker.generation && previous.role != marker.role)
            {
                return Err(E::StaleEntry);
            }
            if previous == marker {
                return Ok(Confirmation::AlreadyMarked);
            }
        }
        self.last = Some(marker);
        Ok(Confirmation::Marked)
    }

    /// Internal history observation only. It is deliberately not a validity
    /// or entitlement query and does not replace the complete confirmation
    /// validation above.
    pub fn was_marked(&self, entry: ObservedRecoveryEntry) -> bool {
        self.last
            == Some(Marker {
                role: entry.role,
                generation: entry.generation,
            })
    }
}
