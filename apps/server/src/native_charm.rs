//! Trusted typed same-bag native charm exchange. No protocol or authentication endpoint.
use crate::ErrorCode;
use dof100_domain::native_charm::{
    CharmMoveError, CharmMoveOutcome, CharmPlanError, CharmRecordEvidence, TrustedCharmMoveEvidence,
};
use dof100_domain::{AccountId, NativeMoveRequest};
use dof100_storage::{CharacterRepository, CharacterVersion, VersionedCharacter};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommittedCharmMove {
    character: VersionedCharacter,
    outcome: CharmMoveOutcome,
}

impl CommittedCharmMove {
    pub fn character(&self) -> &VersionedCharacter {
        &self.character
    }

    pub fn outcome(&self) -> CharmMoveOutcome {
        self.outcome
    }
}

pub struct NativeCharmService<'a, R> {
    store: &'a R,
}

impl From<CharmMoveError> for ErrorCode {
    fn from(error: CharmMoveError) -> Self {
        match error {
            CharmMoveError::MissingState => Self::Unavailable,
            CharmMoveError::ScopeMismatch
            | CharmMoveError::Plan(CharmPlanError::IdentityMismatch) => Self::Conflict,
            CharmMoveError::Plan(CharmPlanError::RecordScopeRequired) => Self::EligibilityRequired,
            CharmMoveError::Plan(CharmPlanError::LockedSlot) => Self::ItemLocked,
            _ => Self::InvalidCommand,
        }
    }
}

impl<'a, R: CharacterRepository> NativeCharmService<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }

    /// Caller and current selected role must be supplied by a trusted host.
    /// Evidence must be from the actual external record source, not V4 absence.
    /// A failed or unknown commit is never retried or turned into a receipt.
    pub fn exchange_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        request: NativeMoveRequest,
        evidence: Option<TrustedCharmMoveEvidence>,
    ) -> Result<CommittedCharmMove, ErrorCode> {
        if caller != expected.owner {
            return Err(ErrorCode::CharacterUnavailable);
        }
        let evidence = evidence.ok_or(ErrorCode::EligibilityRequired)?;
        if evidence.owner != caller || evidence.character != expected.id {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if evidence.revision != expected.revision
            || evidence.source != request.source
            || evidence.destination != request.destination
        {
            return Err(ErrorCode::Conflict);
        }
        if evidence.equipment_records != CharmRecordEvidence::ConfirmedAbsent
            || evidence.skill_switch_records != CharmRecordEvidence::ConfirmedAbsent
        {
            return Err(ErrorCode::EligibilityRequired);
        }
        let current = self.store.load(caller, expected.id)?;
        if current.state.owner() != caller || current.state.id() != expected.id {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if current.revision != expected.revision {
            return Err(ErrorCode::Conflict);
        }
        let mut candidate = current.state.clone();
        let outcome =
            candidate.exchange_native_charm(expected.revision, request, Some(evidence))?;
        let next = current.checked_replacement(expected.revision, candidate)?;
        let saved = self.store.save(expected.revision, next.state.clone())?;
        if saved != next {
            return Err(ErrorCode::CommitOutcomeUnknown);
        }
        Ok(CommittedCharmMove {
            character: saved,
            outcome,
        })
    }
}
