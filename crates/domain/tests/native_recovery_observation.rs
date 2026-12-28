//! Completely synthetic in-memory validation; arbitrary IDs, clocks and
//! observations, with no external state or real service access.
use dof100_domain::{
    AccountId, CharacterId,
    native_recovery_observation::{
        Confirmation, ConfirmationError, ObservedRecoveryContract, ObservedRecoveryEntry,
        RecoveryObservation, RecoveryObservationTracker, RecoveryPhase, RecoveryRole,
    },
};
use std::num::NonZeroU64;

fn role(account: u64, character: u64) -> RecoveryRole {
    RecoveryRole {
        account: AccountId::new(account).unwrap(),
        character: CharacterId::new(character).unwrap(),
    }
}

fn observed(role: RecoveryRole, generation: u64) -> RecoveryObservation {
    RecoveryObservation {
        contract: Some(ObservedRecoveryContract {
            owner: role.account,
            expiry: 90,
        }),
        selected: Some(role),
        current_role: Some(true),
        entry: Some(ObservedRecoveryEntry {
            role,
            generation: NonZeroU64::new(generation).unwrap(),
            phase: RecoveryPhase::InsideEntry,
        }),
        verified_ordinary_solo: Some(true),
        alive: Some(true),
        rest_remaining: Some(0),
        settlement_started: Some(false),
        settlement_published: Some(false),
        observed_at: Some(40),
    }
}

#[test]
fn one_marker_per_verified_entry_without_reward_operation() {
    let mut tracker = RecoveryObservationTracker::default();
    let first = observed(role(1, 2), 1);
    assert_eq!(tracker.confirm(first), Ok(Confirmation::Marked));
    assert!(tracker.was_marked(first.entry.unwrap()));
    let prior = tracker.clone();
    assert_eq!(tracker.confirm(first), Ok(Confirmation::AlreadyMarked));
    assert_eq!(tracker, prior);
    // A legitimate newer entry may belong to a different character on the
    // same account. The old entry history is not silently reused.
    let second = observed(role(1, 3), 2);
    assert_eq!(tracker.confirm(second), Ok(Confirmation::Marked));
    assert!(tracker.was_marked(second.entry.unwrap()));
    assert!(!tracker.was_marked(first.entry.unwrap()));
    let current = tracker.clone();
    assert_eq!(tracker.confirm(first), Err(ConfirmationError::StaleEntry));
    assert_eq!(tracker, current);
}

#[test]
fn unknown_or_wrong_authority_is_not_a_contract() {
    let success = observed(role(1, 2), 1);
    let mut tracker = RecoveryObservationTracker::default();
    use ConfirmationError as E;
    let mut probes = Vec::new();
    let mut x = success;
    x.contract = None;
    probes.push((x, E::ContractMissing));
    x = success;
    x.observed_at = None;
    probes.push((x, E::UnknownClock));
    x.observed_at = Some(-1);
    probes.push((x, E::UnknownClock));
    x = success;
    x.observed_at = Some(90);
    probes.push((x, E::ContractExpired));
    x.observed_at = Some(91);
    probes.push((x, E::ContractExpired));
    x = success;
    x.selected = None;
    probes.push((x, E::UnknownRole));
    x = success;
    x.current_role = None;
    probes.push((x, E::InactiveRole));
    x.current_role = Some(false);
    probes.push((x, E::InactiveRole));
    x = success;
    x.contract.as_mut().unwrap().owner = role(4, 5).account;
    probes.push((x, E::WrongOwner));
    x = success;
    x.entry = None;
    probes.push((x, E::UnknownEntry));
    x = success;
    x.entry.as_mut().unwrap().role = role(1, 3);
    probes.push((x, E::WrongEntryRole));
    x.entry.as_mut().unwrap().role = role(4, 2);
    probes.push((x, E::WrongEntryRole));
    for (probe, error) in probes {
        let before = tracker.clone();
        assert_eq!(tracker.confirm(probe), Err(error));
        assert_eq!(tracker, before);
    }
    assert_eq!(tracker, RecoveryObservationTracker::default());
}

#[test]
fn ineligible_or_unknown_entry_state_never_mutates_a_marker() {
    use ConfirmationError as E;
    let valid = observed(role(1, 2), 1);
    let mut tracker = RecoveryObservationTracker::default();
    assert_eq!(tracker.confirm(valid), Ok(Confirmation::Marked));
    let mut probes = Vec::new();
    let mut x = valid;
    x.verified_ordinary_solo = None;
    probes.push((x, E::UnsupportedEntry));
    x.verified_ordinary_solo = Some(false);
    probes.push((x, E::UnsupportedEntry));
    x = valid;
    x.entry.as_mut().unwrap().phase = RecoveryPhase::OutsideEntry;
    probes.push((x, E::UnsupportedEntry));
    x = valid;
    x.alive = None;
    probes.push((x, E::NotAlive));
    x.alive = Some(false);
    probes.push((x, E::NotAlive));
    x = valid;
    x.rest_remaining = None;
    probes.push((x, E::RestNotClear));
    x.rest_remaining = Some(1);
    probes.push((x, E::RestNotClear));
    x = valid;
    x.settlement_started = None;
    probes.push((x, E::SettlementNotOpen));
    x.settlement_started = Some(true);
    probes.push((x, E::SettlementNotOpen));
    x = valid;
    x.settlement_published = None;
    probes.push((x, E::SettlementNotOpen));
    x.settlement_published = Some(true);
    probes.push((x, E::SettlementNotOpen));
    x = valid;
    x.observed_at = Some(90);
    probes.push((x, E::ContractExpired));
    for (probe, error) in probes {
        let before = tracker.clone();
        assert_eq!(tracker.confirm(probe), Err(error));
        assert_eq!(tracker, before);
    }
}

#[test]
fn entry_selection_and_loaded_phase_share_identity_but_foreign_or_reused_identity_does_not() {
    let mut tracker = RecoveryObservationTracker::default();
    let mut first = observed(role(1, 2), 9);
    first.entry.as_mut().unwrap().phase = RecoveryPhase::SelectingEntry;
    assert_eq!(tracker.confirm(first), Ok(Confirmation::Marked));
    let loaded = observed(role(1, 2), 9);
    assert_eq!(tracker.confirm(loaded), Ok(Confirmation::AlreadyMarked));
    let before = tracker.clone();
    assert_eq!(
        tracker.confirm(observed(role(1, 3), 9)),
        Err(ConfirmationError::StaleEntry)
    );
    assert_eq!(
        tracker.confirm(observed(role(4, 5), 10)),
        Err(ConfirmationError::WrongOwner)
    );
    assert_eq!(tracker, before);
    assert_eq!(
        tracker.confirm(observed(role(1, 3), 10)),
        Ok(Confirmation::Marked)
    );
}
