//! Original ordinary terminal C42 decision only. No exit, C46 execution,
//! publication, free-card action, reward, network or durable receipt.
use crate::{
    NativeRealmKey,
    native_dgn3_free_card::{
        NativeDgn3FreeCardObservation, NativeDgn3FreeCardObservationError, NativeDgn3FreeCardPhase,
        NativeDgn3FreeCardStateObservation,
    },
    native_early_story3145::QUEST,
    native_early_story3145_run::EarlyStoryRunObservation,
    native_early_story3145_terminal::{
        QuestLedger, SettlementCandidate, TerminalError, TerminalObservation, plan_c46,
    },
};
use std::num::NonZeroU64;

/// Independent actual fallback observation. An unconfirmed/uncertain result
/// cannot be treated as either a successful publish or a failed save.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3ExitClearObservation {
    NotAttempted,
    ObservedNotPublished,
    ObservedPublished,
    Unknown,
    OutcomeUnknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3ExitFreeCardAttempt {
    NotAttempted,
    ObservedDeferred,
    ObservedClaimed,
    Unknown,
    OutcomeUnknown,
}

/// Source card facts in the same observed published terminal entry. This
/// describes existing state, not a request to select a card or grant loot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3ExitCardObservation<'a> {
    NoPublishedCard,
    Published {
        card: &'a NativeDgn3FreeCardObservation,
        state: &'a NativeDgn3FreeCardStateObservation,
        free_card_claimed: bool,
        free_card_index: Option<u8>,
        attempt: NativeDgn3ExitFreeCardAttempt,
    },
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3ExitUnpublishedReason {
    ObservedFallbackNotPublished,
    SameEntryAlreadyCommittedUnpublished,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3TerminalExitDisposition {
    ObserveC46BeforeExit {
        entered: NonZeroU64,
    },
    PreserveRunNotPublished {
        reason: NativeDgn3ExitUnpublishedReason,
    },
    ObserveFreeCardExitOpportunity,
    ObserveContinuationWithDeferredCard,
    ObserveContinuationWithoutNewCard,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3TerminalExitError {
    Terminal(TerminalError),
    Card(NativeDgn3FreeCardObservationError),
    UnsupportedLedger,
    WrongCardScope,
    Unknown,
    OutcomeUnknown,
    InconsistentObservation,
}

/// Scoped to the actual original ordinary 3145 terminal, accepted and ready
/// but not handed in. An early retreat or another route has different rules.
/// The existing C46 predicate validates actual selected-role/run/end facts;
/// AlreadyPublished is its closed post-C46 branch, not a new clear.
pub fn observe_native_dgn3_terminal_exit(
    realm: NativeRealmKey,
    run: &EarlyStoryRunObservation,
    ledger: QuestLedger<'_>,
    terminal: TerminalObservation,
    clear: NativeDgn3ExitClearObservation,
    card: NativeDgn3ExitCardObservation<'_>,
) -> Result<NativeDgn3TerminalExitDisposition, NativeDgn3TerminalExitError> {
    use NativeDgn3TerminalExitDisposition as D;
    use NativeDgn3TerminalExitError as E;
    if ledger.accepted != [u32::from(QUEST)]
        || !ledger.completed.is_empty()
        || !ledger.ready
        || ledger.remaining != 0
    {
        return Err(E::UnsupportedLedger);
    }
    match clear {
        NativeDgn3ExitClearObservation::Unknown => return Err(E::Unknown),
        NativeDgn3ExitClearObservation::OutcomeUnknown => return Err(E::OutcomeUnknown),
        _ => {}
    }
    if card == NativeDgn3ExitCardObservation::Unknown {
        return Err(E::Unknown);
    }
    let eligibility = plan_c46(run, ledger, terminal);
    match eligibility {
        Ok(SettlementCandidate::MayPlanC46 { entry }) => {
            if card != NativeDgn3ExitCardObservation::NoPublishedCard {
                return Err(E::InconsistentObservation);
            }
            return match clear {
                NativeDgn3ExitClearObservation::NotAttempted => {
                    Ok(D::ObserveC46BeforeExit { entered: entry })
                }
                NativeDgn3ExitClearObservation::ObservedNotPublished => {
                    Ok(D::PreserveRunNotPublished {
                        reason: NativeDgn3ExitUnpublishedReason::ObservedFallbackNotPublished,
                    })
                }
                _ => Err(E::InconsistentObservation),
            };
        }
        Err(TerminalError::AlreadyCommitted) => {
            if card != NativeDgn3ExitCardObservation::NoPublishedCard
                || clear == NativeDgn3ExitClearObservation::ObservedPublished
            {
                return Err(E::InconsistentObservation);
            }
            // CommitStoryClear rejects the repeated entry. Never interpret
            // its existing durable entry receipt as a newly published result.
            return Ok(D::PreserveRunNotPublished {
                reason: NativeDgn3ExitUnpublishedReason::SameEntryAlreadyCommittedUnpublished,
            });
        }
        Err(TerminalError::AlreadyPublished) => {}
        Err(other) => return Err(E::Terminal(other)),
        Ok(_) => return Err(E::InconsistentObservation),
    }
    if terminal.last_story_clear_entry != Some(terminal.entered)
        || clear == NativeDgn3ExitClearObservation::ObservedNotPublished
    {
        return Err(E::InconsistentObservation);
    }
    let NativeDgn3ExitCardObservation::Published {
        card,
        state,
        free_card_claimed,
        free_card_index,
        attempt,
    } = card
    else {
        return Err(E::InconsistentObservation);
    };
    let scope = card.source().scope;
    if scope.realm != realm
        || scope.entry != terminal.visit.entry
        || scope.map != terminal.visit.map
        || scope.entry_utc_ticks != terminal.entered.get()
    {
        return Err(E::WrongCardScope);
    }
    match attempt {
        NativeDgn3ExitFreeCardAttempt::Unknown => return Err(E::Unknown),
        NativeDgn3ExitFreeCardAttempt::OutcomeUnknown => return Err(E::OutcomeUnknown),
        _ => {}
    }
    let phase = card.observe_state(*state).map_err(E::Card)?;
    match (phase, free_card_claimed, free_card_index, attempt) {
        (
            NativeDgn3FreeCardPhase::PendingAtClear,
            false,
            None,
            NativeDgn3ExitFreeCardAttempt::NotAttempted,
        ) => Ok(D::ObserveFreeCardExitOpportunity),
        (
            NativeDgn3FreeCardPhase::PendingAtClear,
            false,
            None,
            NativeDgn3ExitFreeCardAttempt::ObservedDeferred,
        ) => {
            // C42 calls the free-card helper but does not require it to
            // succeed before the original return path continues (unlike C72).
            Ok(D::ObserveContinuationWithDeferredCard)
        }
        (
            NativeDgn3FreeCardPhase::ObservedBagCommitted { .. }
            | NativeDgn3FreeCardPhase::ObservedFullMailPending
            | NativeDgn3FreeCardPhase::ObservedMailDelivered,
            true,
            Some(index),
            NativeDgn3ExitFreeCardAttempt::NotAttempted
            | NativeDgn3ExitFreeCardAttempt::ObservedClaimed,
        ) if index < 4 => Ok(D::ObserveContinuationWithoutNewCard),
        _ => Err(E::InconsistentObservation),
    }
}
