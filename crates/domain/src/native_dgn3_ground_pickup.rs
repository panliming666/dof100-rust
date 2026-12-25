//! Closed descriptive C43 intent for an existing source-generated DGN3 row.
//! No authentication, durable pickup receipt, grant, mutation or packet.
//! The host must supply its sole current run and independent observation of the
//! ground lifecycle. Neither the inputs nor the returned value prove authority.
use crate::{
    NativeRealmKey,
    native_dgn3_ground_ledger::{
        NativeDgn3GroundLedger, NativeDgn3GroundLedgerError, NativeDgn3GroundLedgerStamp,
        NativeDgn3GroundRecord,
    },
    native_dgn3_ground_roll::NativeDgn3GroundKind,
    native_early_story3145_run::{EarlyStoryRunObservation, RoomVisit},
    native_story::StoryEntry,
};

/// A key-only pickup request bound to the supplied current descriptive room.
/// Wire parsing is separate; no item, amount, bag slot or receipt is read
/// from an original C43 request.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3PickupObservationRequest {
    pub stamp: NativeDgn3GroundLedgerStamp,
    pub visit: RoomVisit,
    pub key: u32,
}

/// Internal source identity, not the original durable receipt string.
/// In C# that string uses the actual dungeon entry's UtcTicks, not our run ID.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3PickupSourceIdentity {
    pub realm: NativeRealmKey,
    pub entry: StoryEntry,
    pub map: u32,
    pub key: u32,
}

/// Description of the prior original result. An ordinary bag slot is the
/// independently observed saved slot, not a proposed allocation or proof of
/// the currently held item. No durable receipt can be minted by this type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3PreviouslyObservedKind {
    Gold,
    OrdinaryBag { saved_slot: u16 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3PreviouslyObservedPickup {
    pub identity: NativeDgn3PickupSourceIdentity,
    pub record: NativeDgn3GroundRecord,
    pub kind: NativeDgn3PreviouslyObservedKind,
}

/// Only a descriptive, independently established ground lifecycle input.
/// The planner has no pickup writer and cannot determine this from a request,
/// restore an old session, or turn an uncertain transaction into a replay.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3GroundLifecycleObservation {
    Unpicked,
    PreviouslyObservedPicked(NativeDgn3PreviouslyObservedPickup),
    Unknown,
    OutcomeUnknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3PickupDecision {
    FirstGoldIntent,
    FirstOrdinaryBagIntent,
    ObservedGoldReplay,
    ObservedOrdinaryBagReplay { saved_slot: u16 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDgn3PickupObservationError {
    WrongVisit,
    Ground(NativeDgn3GroundLedgerError),
    UnknownGroundKey,
    LifecycleUnknown,
    OutcomeUnknown,
    PriorObservationMismatch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDgn3PickupObservation {
    request: NativeDgn3PickupObservationRequest,
    source: NativeDgn3PickupSourceIdentity,
    record: NativeDgn3GroundRecord,
    decision: NativeDgn3PickupDecision,
}

impl NativeDgn3PickupObservation {
    pub fn request(self) -> NativeDgn3PickupObservationRequest {
        self.request
    }

    pub fn source(self) -> NativeDgn3PickupSourceIdentity {
        self.source
    }

    pub fn record(self) -> NativeDgn3GroundRecord {
        self.record
    }

    pub fn decision(self) -> NativeDgn3PickupDecision {
        self.decision
    }
}

/// Inspect the source row and distinguish a first intent from a description
/// of an already picked result. Both are observations only; neither may be
/// used to credit, mark picked, authenticate, or publish a success response.
/// The ledger counts unique deaths and does not own movement or pickup state:
/// the sole host must provide its actual current run and picked-state facts.
pub fn observe_native_dgn3_pickup(
    ledger: &NativeDgn3GroundLedger,
    run: &EarlyStoryRunObservation,
    request: NativeDgn3PickupObservationRequest,
    lifecycle: NativeDgn3GroundLifecycleObservation,
) -> Result<NativeDgn3PickupObservation, NativeDgn3PickupObservationError> {
    use NativeDgn3PickupObservationError as E;
    if request.visit != run.visit() {
        return Err(E::WrongVisit);
    }
    let record = ledger
        .observe_current_room(request.stamp, run)
        .map_err(E::Ground)?
        .into_iter()
        .find(|row| row.key() == request.key)
        .ok_or(E::UnknownGroundKey)?;
    let source = NativeDgn3PickupSourceIdentity {
        realm: request.stamp.realm,
        entry: request.visit.entry,
        map: request.visit.map,
        key: request.key,
    };
    let gold = record.item().kind() == NativeDgn3GroundKind::Gold;
    let decision = match lifecycle {
        NativeDgn3GroundLifecycleObservation::Unknown => return Err(E::LifecycleUnknown),
        NativeDgn3GroundLifecycleObservation::OutcomeUnknown => return Err(E::OutcomeUnknown),
        NativeDgn3GroundLifecycleObservation::Unpicked => {
            if gold {
                NativeDgn3PickupDecision::FirstGoldIntent
            } else {
                NativeDgn3PickupDecision::FirstOrdinaryBagIntent
            }
        }
        NativeDgn3GroundLifecycleObservation::PreviouslyObservedPicked(prior) => {
            if prior.identity != source || prior.record != record {
                return Err(E::PriorObservationMismatch);
            }
            match (gold, prior.kind) {
                (true, NativeDgn3PreviouslyObservedKind::Gold) => {
                    NativeDgn3PickupDecision::ObservedGoldReplay
                }
                (false, NativeDgn3PreviouslyObservedKind::OrdinaryBag { saved_slot })
                    if saved_slot != u16::MAX =>
                {
                    NativeDgn3PickupDecision::ObservedOrdinaryBagReplay { saved_slot }
                }
                _ => return Err(E::PriorObservationMismatch),
            }
        }
    };
    Ok(NativeDgn3PickupObservation {
        request,
        source,
        record,
        decision,
    })
}
