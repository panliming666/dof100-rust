//! Original ordinary DGN3 manual C71 free-card selection observations.
//! Actual C42 oracle uses the same source ClaimFreeCard helper; manual
//! C71 behavior below is source-derived, not a manual-client capture.
//! No grant, persistent receipt, wire response, authorization or mutation.
use crate::native_dgn3_free_card::{
    NativeDgn3FreeCardObservation, NativeDgn3FreeCardObservationError, NativeDgn3FreeCardPhase,
    NativeDgn3FreeCardScope, NativeDgn3FreeCardStateObservation, NativeDgn3FreeCardValue,
};
/// Actual current source identity and versions observed elsewhere. The
/// version numbers only distinguish Rust observations, not actual grants.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeManualCardScope {
    pub card: NativeDgn3FreeCardScope,
    pub clear_role_revision: u64,
    pub current_role_revision: u64,
}
/// The independently validated request parser owns exact body shape.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeManualCardChoice {
    Free(u8),
    Paid(u8),
    Invalid,
}
/// Descriptive current original round. None is unknown, not an empty
/// owner set. This is not an actual session lease or authentication.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeManualCardRound {
    pub scope: NativeManualCardScope,
    pub same_current_ordinary_solo_round: Option<bool>,
    pub dungeon_phase: Option<bool>,
    pub settlement_published: Option<bool>,
    pub card_layout_ready: Option<bool>,
    pub actual_current_role_observed: Option<bool>,
    pub free_claimed: Option<bool>,
    pub free_index: Option<u8>,
    /// Complete solo free-owner observation, at most one member-0 tile.
    pub free_owner_index: Option<u8>,
    pub complete_owner_observation: Option<bool>,
    pub no_paid_owner_observed: Option<bool>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeManualCardError {
    WrongScope,
    Unknown,
    InconsistentRound,
    UnsupportedPaid,
    Card(NativeDgn3FreeCardObservationError),
}
/// First new free choice only: source item and gold were frozen at C46.
/// No authorization, claim, durable mutation or new reward is produced.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PendingManualFreeSelection {
    before: NativeManualCardScope,
    card: NativeDgn3FreeCardObservation,
    tile: u8,
}
impl PendingManualFreeSelection {
    pub fn scope(self) -> NativeManualCardScope {
        self.before
    }
    pub fn tile(self) -> u8 {
        self.tile
    }
    pub fn frozen_value(self) -> NativeDgn3FreeCardValue {
        self.card.source().reward
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeManualCardDisposition {
    /// Original inactive or malformed shape branch (error20); no packet.
    RejectedInactiveOrShape20,
    /// Original unavailable branch (error22); no packet.
    RejectedUnavailable22,
    ObserveFirstFreeSelection(PendingManualFreeSelection),
    /// Same already observed tile is a source success/reveal replay,
    /// never a second grant or a newly published owner.
    SameTileReplayNoNewReward,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeManualFreeOutcome {
    /// Complete observed current state still pending, no selected tile.
    ObservedDeferred,
    /// Independent existing saved observation, not a receipt or allocation.
    ObservedBagCommitted {
        saved_slot: u16,
    },
    ObservedMailPending,
    ObservedMailDelivered,
}
type E = NativeManualCardError;
type D = NativeManualCardDisposition;
fn check_scope(
    expected: NativeManualCardScope,
    card: NativeDgn3FreeCardObservation,
    state: NativeDgn3FreeCardStateObservation,
    round: NativeManualCardRound,
) -> Result<(), E> {
    if expected != round.scope
        || expected.card != card.source().scope
        || expected.card != state.scope
    {
        return Err(E::WrongScope);
    }
    Ok(())
}
fn active(round: NativeManualCardRound) -> Result<bool, E> {
    let flags = [
        round.same_current_ordinary_solo_round,
        round.dungeon_phase,
        round.settlement_published,
        round.card_layout_ready,
        round.actual_current_role_observed,
    ];
    if flags.contains(&None) {
        return Err(E::Unknown);
    }
    Ok(flags.iter().all(|value| *value == Some(true)))
}
fn observed_phase(
    card: NativeDgn3FreeCardObservation,
    state: NativeDgn3FreeCardStateObservation,
    round: NativeManualCardRound,
) -> Result<NativeDgn3FreeCardPhase, E> {
    if round.complete_owner_observation != Some(true)
        || round.no_paid_owner_observed.is_none()
        || round.free_claimed.is_none()
    {
        return Err(E::Unknown);
    }
    if round.no_paid_owner_observed != Some(true) {
        return Err(E::UnsupportedPaid);
    }
    let phase = card.observe_state(state).map_err(E::Card)?;
    match phase {
        NativeDgn3FreeCardPhase::PendingAtClear
            if round.free_claimed == Some(false)
                && round.free_index.is_none()
                && round.free_owner_index.is_none()
                && round.scope.current_role_revision == round.scope.clear_role_revision =>
        {
            Ok(phase)
        }
        NativeDgn3FreeCardPhase::ObservedBagCommitted { .. }
        | NativeDgn3FreeCardPhase::ObservedFullMailPending
        | NativeDgn3FreeCardPhase::ObservedMailDelivered
            if round.free_claimed == Some(true)
                && round.free_index.is_some_and(|tile| tile < 4)
                && round.free_index == round.free_owner_index
                && round.scope.current_role_revision > round.scope.clear_role_revision =>
        {
            Ok(phase)
        }
        _ => Err(E::InconsistentRound),
    }
}
/// Only a descriptive choice candidate. The source helper's existing
/// successful same-tile replay does not issue a second pending candidate.
pub fn observe_native_manual_card_selection(
    expected: NativeManualCardScope,
    card: NativeDgn3FreeCardObservation,
    state: NativeDgn3FreeCardStateObservation,
    round: NativeManualCardRound,
    choice: NativeManualCardChoice,
) -> Result<D, E> {
    check_scope(expected, card, state, round)?;
    if !active(round)? {
        return Ok(D::RejectedInactiveOrShape20);
    }
    let (paid, tile) = match choice {
        NativeManualCardChoice::Free(tile) if tile < 4 => (false, tile),
        NativeManualCardChoice::Paid(tile) if tile < 4 => (true, tile),
        _ => return Ok(D::RejectedInactiveOrShape20),
    };
    let phase = observed_phase(card, state, round)?;
    if paid {
        // Original paid cost4000: only the proven insufficient-funds
        // branch of this closed ordinary role. Never plan a paid claim.
        if state.gold < 4000 {
            return Ok(D::RejectedUnavailable22);
        }
        return Err(E::UnsupportedPaid);
    }
    if phase == NativeDgn3FreeCardPhase::PendingAtClear {
        Ok(D::ObserveFirstFreeSelection(PendingManualFreeSelection {
            before: expected,
            card,
            tile,
        }))
    } else if round.free_index == Some(tile) {
        Ok(D::SameTileReplayNoNewReward)
    } else {
        Ok(D::RejectedUnavailable22)
    }
}
/// Observe the independent actual result; no mutation, grant, or receipt.
/// A deferred original result must remain exactly pending, while a saved
/// bag/mail result must name the original requested member-0 tile. A
/// later role/version does not by itself prove a card save.
pub fn observe_native_manual_free_outcome(
    candidate: PendingManualFreeSelection,
    expected_current: NativeManualCardScope,
    state: NativeDgn3FreeCardStateObservation,
    round: NativeManualCardRound,
) -> Result<NativeManualFreeOutcome, E> {
    use NativeManualFreeOutcome as O;
    check_scope(expected_current, candidate.card, state, round)?;
    if expected_current.card != candidate.before.card
        || expected_current.clear_role_revision != candidate.before.clear_role_revision
    {
        return Err(E::WrongScope);
    }
    if !active(round)? {
        return Err(E::InconsistentRound);
    }
    let phase = observed_phase(candidate.card, state, round)?;
    if phase == NativeDgn3FreeCardPhase::PendingAtClear {
        if expected_current != candidate.before {
            return Err(E::WrongScope);
        }
        return Ok(O::ObservedDeferred);
    }
    if round.free_index != Some(candidate.tile) {
        return Err(E::InconsistentRound);
    }
    Ok(match phase {
        NativeDgn3FreeCardPhase::ObservedBagCommitted { saved_slot } => {
            O::ObservedBagCommitted { saved_slot }
        }
        NativeDgn3FreeCardPhase::ObservedFullMailPending => O::ObservedMailPending,
        NativeDgn3FreeCardPhase::ObservedMailDelivered => O::ObservedMailDelivered,
        NativeDgn3FreeCardPhase::PendingAtClear => return Err(E::InconsistentRound),
    })
}
