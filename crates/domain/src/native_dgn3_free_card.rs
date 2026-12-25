//! Descriptive closed ordinary DGN3 free-card lifecycle (C46 then C42).
//! Source facts only: no draw, grant, mail, durable receipt, auth or packets.
use crate::{NativeRealmKey, native_story::StoryEntry};

/// Original entry UtcTicks is separate from the internal StoryEntry stamp.
/// The original uses the former for both story_clear_entry and card:<ticks>.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3FreeCardScope {
    pub realm: NativeRealmKey,
    pub entry: StoryEntry,
    pub map: u32,
    pub entry_utc_ticks: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3FreeCardValue {
    pub item: u32,
    pub gold: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3FreeCardSourceObservation {
    pub scope: NativeDgn3FreeCardScope,
    pub job: u8,
    pub raw_grow: u8,
    pub pre_draw_level: u8,
    pub reward: NativeDgn3FreeCardValue,
    /// Independent actual original ordinary named gear selection fact.
    /// This does not reconstruct or validate the entire equipment draw pool.
    pub original_ordinary_card_observed: Option<bool>,
    /// This closed role uses the actual base ordinary equipment bag.
    pub base_equipment_bag_observed: Option<bool>,
    pub gold_before_clear: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3CardObservationCompleteness {
    Complete,
    Unknown,
    OutcomeUnknown,
}

/// Descriptive before/after delta at the observed original bag commit.
/// It is not today's bag or a slot allocation request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3ObservedCardBagDelta {
    pub slot: u16,
    pub item: u32,
    pub before_count: u32,
    pub after_count: u32,
}

/// This is the independent observation of the exact original mail, not a
/// queue request, not a proposed delivery and not a real receipt.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3CardMailObservation {
    NoneObserved,
    MatchingMailObserved {
        scope: NativeDgn3FreeCardScope,
        item: u32,
        count: u32,
    },
    Unknown,
}

/// Complete descriptive fields for the SAME receipt key and the actual
/// transition under inspection, not arbitrary later changes in role assets.
/// Absence is distinct from unknown data.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3FreeCardStateObservation {
    pub scope: NativeDgn3FreeCardScope,
    pub completeness: NativeDgn3CardObservationCompleteness,
    pub story_clear_entry: Option<u64>,
    pub pending: Option<NativeDgn3FreeCardValue>,
    pub reward_receipt: Option<bool>,
    pub pending_mail_item: Option<u32>,
    pub gold: u32,
    pub bag_delta: Option<NativeDgn3ObservedCardBagDelta>,
    pub mail_observation: NativeDgn3CardMailObservation,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3FreeCardPhase {
    PendingAtClear,
    ObservedBagCommitted { saved_slot: u16 },
    ObservedFullMailPending,
    ObservedMailDelivered,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3FreeCardObservationError {
    UnsupportedSource,
    SourceNotObserved,
    WrongScope,
    Unknown,
    OutcomeUnknown,
    InconsistentState,
}

/// A checked immutable description of the source card at C46. This type
/// cannot issue authorization, an actual persisted receipt or a new reward.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3FreeCardObservation {
    source: NativeDgn3FreeCardSourceObservation,
}

impl NativeDgn3FreeCardObservation {
    /// Freeze only the existing, independently observed pending source card.
    /// The ordinary gold roll uses the actual pre-draw level (5 in this
    /// documented original job9 route), not the player's later level.
    pub fn observe_pending(
        source: NativeDgn3FreeCardSourceObservation,
        current: NativeDgn3FreeCardStateObservation,
    ) -> Result<Self, NativeDgn3FreeCardObservationError> {
        use NativeDgn3FreeCardObservationError as E;
        if source.scope.map != 76126
            || source.scope.entry_utc_ticks == 0
            || source.scope.entry_utc_ticks > 3_155_378_975_999_999_999
            || source.job != 9
            || source.raw_grow != 0
            || source.pre_draw_level != 5
            || source.reward.item == 0
            || !(850..=1150).contains(&source.reward.gold)
            || source.gold_before_clear > i32::MAX as u32
        {
            return Err(E::UnsupportedSource);
        }
        if source.original_ordinary_card_observed != Some(true)
            || source.base_equipment_bag_observed != Some(true)
        {
            return Err(E::SourceNotObserved);
        }
        let result = Self { source };
        if result.observe_state(current)? != NativeDgn3FreeCardPhase::PendingAtClear {
            return Err(E::InconsistentState);
        }
        Ok(result)
    }

    pub fn source(self) -> NativeDgn3FreeCardSourceObservation {
        self.source
    }

    /// Pure consistency observation; cannot advance, credit or mark a card.
    /// Unknown transaction outcomes do not become success or a retry request.
    pub fn observe_state(
        self,
        actual: NativeDgn3FreeCardStateObservation,
    ) -> Result<NativeDgn3FreeCardPhase, NativeDgn3FreeCardObservationError> {
        use NativeDgn3FreeCardObservationError as E;
        use NativeDgn3FreeCardPhase as P;
        if actual.scope != self.source.scope {
            return Err(E::WrongScope);
        }
        match actual.completeness {
            NativeDgn3CardObservationCompleteness::Complete => {}
            NativeDgn3CardObservationCompleteness::Unknown => return Err(E::Unknown),
            NativeDgn3CardObservationCompleteness::OutcomeUnknown => return Err(E::OutcomeUnknown),
        }
        if actual.story_clear_entry != Some(self.source.scope.entry_utc_ticks) {
            return Err(E::InconsistentState);
        }
        let mail_observed = match actual.mail_observation {
            NativeDgn3CardMailObservation::NoneObserved => false,
            NativeDgn3CardMailObservation::MatchingMailObserved { scope, item, count }
                if scope == self.source.scope
                    && item == self.source.reward.item
                    && count == 1 =>
            {
                true
            }
            NativeDgn3CardMailObservation::Unknown => return Err(E::Unknown),
            _ => return Err(E::InconsistentState),
        };
        if actual.pending == Some(self.source.reward) {
            if actual.reward_receipt.is_none()
                && actual.pending_mail_item.is_none()
                && actual.bag_delta.is_none()
                && !mail_observed
                && actual.gold == self.source.gold_before_clear
            {
                return Ok(P::PendingAtClear);
            }
            return Err(E::InconsistentState);
        }
        if actual.pending.is_some() || actual.reward_receipt != Some(true) {
            return Err(E::InconsistentState);
        }
        let credited_gold = self
            .source
            .gold_before_clear
            .checked_add(self.source.reward.gold)
            .filter(|gold| *gold <= i32::MAX as u32)
            .ok_or(E::InconsistentState)?;
        if actual.gold != credited_gold {
            return Err(E::InconsistentState);
        }
        match (actual.bag_delta, actual.pending_mail_item, mail_observed) {
            (Some(delta), None, false)
                if (9..=40).contains(&delta.slot)
                    && delta.item == self.source.reward.item
                    && delta.before_count == 0
                    && delta.after_count == 1 =>
            {
                Ok(P::ObservedBagCommitted {
                    saved_slot: delta.slot,
                })
            }
            // Source reserves the mail queue and credits gold in a role
            // transaction; the actual mail document may already exist while
            // the subsequent confirmation of the role's queue is pending.
            (None, Some(item), _) if item == self.source.reward.item => {
                Ok(P::ObservedFullMailPending)
            }
            (None, None, true) => Ok(P::ObservedMailDelivered),
            _ => Err(E::InconsistentState),
        }
    }
}
