//! Trusted original C20 narrow sort service. No client parser, ACK, inventory packet or reward.
use crate::ErrorCode;
use dof100_domain::{
    AccountId, NativeBagError, NativeSortCategory, NativeSortError, NativeSortEvidence,
    NativeSortMove, NativeSortRequest, plan_native_sort,
};
use dof100_storage::{CharacterRepository, CharacterVersion, VersionedCharacter};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeSortContext {
    pub selected: Option<CharacterVersion>,
    pub current_player: bool,
    pub town: bool,
}

/// Independent host evidence for the complete participating category (source and empty targets),
/// bound to the exact authoritative character/version; never infer from missing V4 records.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedNativeSortEvidence {
    pub character: CharacterVersion,
    pub category: NativeSortCategory,
    pub metadata: NativeSortEvidence,
    pub references: NativeSortEvidence,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeSortResult {
    character: VersionedCharacter,
    category: NativeSortCategory,
    moves: Vec<NativeSortMove>,
}
impl NativeSortResult {
    pub fn character(&self) -> &VersionedCharacter {
        &self.character
    }
    pub fn category(&self) -> NativeSortCategory {
        self.category
    }
    pub fn moves(&self) -> &[NativeSortMove] {
        &self.moves
    }
    /// A no-op is the exact validated read version, not a new committed revision.
    pub fn changed(&self) -> bool {
        !self.moves.is_empty()
    }
}

impl From<NativeSortError> for ErrorCode {
    fn from(error: NativeSortError) -> Self {
        match error {
            NativeSortError::MissingRecordEvidence => Self::EligibilityRequired,
            NativeSortError::Bag(NativeBagError::MissingState) => Self::Unavailable,
            _ => Self::InvalidCommand,
        }
    }
}

pub struct NativeSortService<'a, R> {
    store: &'a R,
}
impl<'a, R: CharacterRepository> NativeSortService<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }
    pub fn sort_trusted(
        &self,
        caller: AccountId,
        context: NativeSortContext,
        request: NativeSortRequest,
        evidence: Option<TrustedNativeSortEvidence>,
    ) -> Result<NativeSortResult, ErrorCode> {
        let expected = context
            .selected
            .filter(|v| v.owner == caller && context.current_player)
            .ok_or(ErrorCode::CharacterUnavailable)?;
        let category = request.supported_category()?;
        if !context.town {
            return Err(ErrorCode::EligibilityRequired);
        }
        let evidence = evidence
            .filter(|e| {
                e.character == expected
                    && e.category == category
                    && e.metadata == NativeSortEvidence::ConfirmedAbsent
                    && e.references == NativeSortEvidence::ConfirmedAbsent
            })
            .ok_or(ErrorCode::EligibilityRequired)?;
        let current = self.store.load(caller, expected.id)?;
        if current.state.owner() != caller || current.state.id() != expected.id {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if current.revision != expected.revision {
            return Err(ErrorCode::Conflict);
        }
        let plan = plan_native_sort(
            &current.state,
            request,
            evidence.metadata,
            evidence.references,
        )?;
        if plan.moves.is_empty() {
            // Original C20 sorted/no-op returns expected without another write or revision.
            return Ok(NativeSortResult {
                character: current,
                category,
                moves: plan.moves,
            });
        }
        let next = current.checked_replacement(expected.revision, plan.replacement().clone())?;
        let saved = self.store.save(expected.revision, next.state.clone())?;
        if saved != next {
            return Err(ErrorCode::CommitOutcomeUnknown);
        }
        Ok(NativeSortResult {
            character: saved,
            category,
            moves: plan.moves,
        })
    }
}
