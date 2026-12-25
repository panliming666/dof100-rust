//! Closed ordinary entry data for the source-proven native fresh realm only.
//! Pure typed descriptions and plans, not actual role/account authority, perks, C4 ACK or Town.
use crate::{
    DEFAULT_FATIGUE_LIMIT, FatigueDay, FatigueState, native_fresh_role::NativeFreshRoleProfile,
};
use std::num::NonZeroU64;

// Same representable synthetic creation clock range as NativeFreshRoleProfile; no arbitrary epoch.
const MAX_UTC_SECONDS: i64 = 253402271999;

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum NativeEntryStateError {
    UnsupportedClosedRole,
    UnsupportedClosedAccount,
    InvalidDay,
    InvalidRevision,
}

fn supported_day(day: FatigueDay) -> bool {
    (FatigueDay::from_unix_seconds(0)..=FatigueDay::from_unix_seconds(MAX_UTC_SECONDS))
        .contains(&day)
}

/// Description of one role's sole current base-fatigue ledger in this limited ordinary scope.
/// No prior spending, notices, bonus allowance or daily quest/receipt mutations are supported.
/// Actual storage must initialize from its real committed birth, not from an arbitrary client.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NativeEntryRoleState {
    birth_day: FatigueDay,
    fatigue: FatigueState,
    refresh_count: u64,
}

impl NativeEntryRoleState {
    pub fn from_birth(birth: &NativeFreshRoleProfile) -> Self {
        let birth_day = birth.fatigue_day();
        Self {
            birth_day,
            fatigue: FatigueState::fresh(birth_day),
            refresh_count: 0,
        }
    }

    pub fn fatigue(&self) -> &FatigueState {
        &self.fatigue
    }

    pub fn refresh_count(&self) -> u64 {
        self.refresh_count
    }

    /// Known empty only for a closed fresh role with no notice-confirmation mutation surface.
    pub fn second_notices(&self) -> &[u8] {
        &[]
    }

    /// Validate descriptive persisted values for the same actual birth. This is not a
    /// restore/import permission, and cannot infer unknown balance or omit existing flags.
    pub fn validate_closed(
        birth: &NativeFreshRoleProfile,
        day: FatigueDay,
        limit: u16,
        remaining: u16,
        refresh_count: u64,
        notices: &[u8],
    ) -> Result<Self, NativeEntryStateError> {
        use NativeEntryStateError as E;
        if limit != DEFAULT_FATIGUE_LIMIT || remaining != limit || !notices.is_empty() {
            return Err(E::UnsupportedClosedRole);
        }
        let birth_day = birth.fatigue_day();
        if !supported_day(day) || day < birth_day {
            return Err(E::InvalidDay);
        }
        let elapsed = i128::from(day.ordinal()) - i128::from(birth_day.ordinal());
        // Each successful changed refresh advances the known day at least once.
        // Skipped calendar days are allowed, but no counter can be inferred from elapsed alone.
        if (elapsed == 0) != (refresh_count == 0) || i128::from(refresh_count) > elapsed {
            return Err(E::InvalidRevision);
        }
        Ok(Self {
            birth_day,
            fatigue: FatigueState::restore(limit, remaining, Some(day), [])
                .map_err(|_| E::UnsupportedClosedRole)?,
            refresh_count,
        })
    }

    /// Exact one-point first ordinary story admission for a known fresh same-day role.
    /// The run ID is an independent trusted host fact; this only plans data,
    /// never authorizes entry or makes a durable payment.
    pub fn plan_first_story_entry(
        &self,
        day: FatigueDay,
        run: NonZeroU64,
    ) -> Result<Self, NativeEntryStateError> {
        use NativeEntryStateError as E;
        if day != self.birth_day
            || self.fatigue.day() != Some(day)
            || self.refresh_count != 0
            || self.fatigue.limit() != DEFAULT_FATIGUE_LIMIT
            || self.fatigue.remaining() != DEFAULT_FATIGUE_LIMIT
            || self.fatigue.consumed_entries().next().is_some()
        {
            return Err(E::UnsupportedClosedRole);
        }
        let mut next = self.clone();
        next.fatigue
            .admit(day, run)
            .map_err(|_| E::UnsupportedClosedRole)?;
        Ok(next)
    }

    /// Validate the same closed first debit, not an arbitrary balance restore.
    pub fn validate_first_story_entry(
        birth: &NativeFreshRoleProfile,
        day: FatigueDay,
        limit: u16,
        remaining: u16,
        run: NonZeroU64,
    ) -> Result<Self, NativeEntryStateError> {
        let state = Self::from_birth(birth).plan_first_story_entry(day, run)?;
        if state.fatigue.limit() != limit || state.fatigue.remaining() != remaining {
            return Err(NativeEntryStateError::UnsupportedClosedRole);
        }
        Ok(state)
    }

    /// Same original day normalization as the established generic fatigue ledger.
    /// No entry cost/bonus/new items or actual write. Existing current role must authorize
    /// the new state in its repository, and the original C4 pre-ACK state must be retained.
    pub fn plan_daily_refresh(
        &self,
        trusted_day: FatigueDay,
    ) -> Result<Self, NativeEntryStateError> {
        use NativeEntryStateError as E;
        if !supported_day(trusted_day) {
            return Err(E::InvalidDay);
        }
        if self.fatigue.consumed_entries().next().is_some()
            && self.fatigue.day() != Some(trusted_day)
        {
            return Err(E::UnsupportedClosedRole);
        }
        let mut next = self.clone();
        if next.fatigue.refresh(trusted_day) {
            next.refresh_count = self
                .refresh_count
                .checked_add(1)
                .ok_or(E::InvalidRevision)?;
        }
        Ok(next)
    }
}

/// Separate account-level tutorial-seen ledger for genuine fresh account provisioning.
/// Not the character's tutorial_finished flag; no mutation/import supported yet.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct NativeEntryAccountState(());

impl NativeEntryAccountState {
    pub const fn fresh() -> Self {
        Self(())
    }

    pub const fn tutorial_flags(&self) -> &[u8] {
        &[]
    }

    pub const fn revision(&self) -> u64 {
        0
    }

    pub fn validate_closed(flags: &[u8], revision: u64) -> Result<Self, NativeEntryStateError> {
        if flags.is_empty() && revision == 0 {
            Ok(Self::fresh())
        } else {
            Err(NativeEntryStateError::UnsupportedClosedAccount)
        }
    }
}

/// Description of the one verified original closed fixture: real absent launcher configuration
/// with no account RoomControl overlay, no diamond ledger, no timed contracts. It is not proof
/// that an external launcher file is absent, and cannot authorize a grant. Existing/unknown
/// configuration requires independent evidence and a later supported state variant.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct NativeLegacyEntryPerks(());

impl NativeLegacyEntryPerks {
    pub const fn closed_absent_launcher() -> Self {
        Self(())
    }

    pub const fn pc_room(self) -> u8 {
        2
    }

    pub const fn black_diamond(self) -> bool {
        false
    }

    pub const fn room_extra_fatigue(self) -> u16 {
        0
    }

    pub const fn premium_type(self) -> u8 {
        128
    }

    pub const fn premium_remaining(self) -> u64 {
        u32::MAX as u64
    }
}

/// Original selection ACK observes pre-refresh fatigue; SelectBurst refreshes daily afterwards.
/// Plans distinctly preserve both states. No acknowledgement or notification may be sent from
/// this descriptive plan alone, even when values happen to coincide on a full-fatigue day.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct NativeEntryPhasePlan {
    pre_ack: NativeEntryRoleState,
    post_refresh: NativeEntryRoleState,
    account: NativeEntryAccountState,
    perks: NativeLegacyEntryPerks,
}

impl NativeEntryPhasePlan {
    pub fn prepare(
        current: &NativeEntryRoleState,
        account: NativeEntryAccountState,
        perks: NativeLegacyEntryPerks,
        trusted_refresh_day: FatigueDay,
    ) -> Result<Self, NativeEntryStateError> {
        Ok(Self {
            pre_ack: current.clone(),
            post_refresh: current.plan_daily_refresh(trusted_refresh_day)?,
            account,
            perks,
        })
    }

    pub fn pre_ack(&self) -> &NativeEntryRoleState {
        &self.pre_ack
    }

    /// Uncommitted planned state; actual refresh transaction has not taken place.
    pub fn post_refresh(&self) -> &NativeEntryRoleState {
        &self.post_refresh
    }

    pub fn refresh_changes_state(&self) -> bool {
        self.pre_ack != self.post_refresh
    }

    pub fn account(&self) -> NativeEntryAccountState {
        self.account
    }

    pub fn perks(&self) -> NativeLegacyEntryPerks {
        self.perks
    }
}
