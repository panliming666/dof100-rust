//! Explicit trusted ordinary-material drag service; no network or generic C19 reinterpretation.
use crate::ErrorCode;
use dof100_domain::{
    AccountId, NativeBagError, NativeMaterialDragError, NativeMaterialDragProof,
    NativeMaterialDragRequest, NativeMoveOutcome, plan_native_material_drag,
};
use dof100_storage::{CharacterRepository, CharacterVersion, VersionedCharacter};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeMaterialDragContext {
    pub selected: Option<CharacterVersion>,
    pub current_player: bool,
    pub town: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedNativeMaterialDragEvidence {
    pub character: CharacterVersion,
    pub proof: NativeMaterialDragProof,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeMaterialDragResult {
    character: VersionedCharacter,
    outcome: NativeMoveOutcome,
    merged: bool,
}
impl NativeMaterialDragResult {
    pub fn character(&self) -> &VersionedCharacter {
        &self.character
    }
    pub fn outcome(&self) -> NativeMoveOutcome {
        self.outcome
    }
    pub fn merged(&self) -> bool {
        self.merged
    }
}

impl From<NativeMaterialDragError> for ErrorCode {
    fn from(error: NativeMaterialDragError) -> Self {
        match error {
            NativeMaterialDragError::EvidenceRequired => Self::EligibilityRequired,
            NativeMaterialDragError::Bag(NativeBagError::MissingState) => Self::Unavailable,
            NativeMaterialDragError::Bag(NativeBagError::LockedSlot) => Self::ItemLocked,
            NativeMaterialDragError::Bag(NativeBagError::IdentityMismatch) => Self::Conflict,
            _ => Self::InvalidCommand,
        }
    }
}

pub struct NativeMaterialDragService<'a, R> {
    store: &'a R,
}

impl<'a, R: CharacterRepository> NativeMaterialDragService<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }

    /// This host-only API does not derive absence from C19 bytes or a partial Rust snapshot.
    /// The old NativeMoveService remains unchanged. Every valid original drag (including full
    /// target swap fallback) commits exactly once; unknown outcome never retries.
    pub fn drag_trusted(
        &self,
        caller: AccountId,
        context: NativeMaterialDragContext,
        request: NativeMaterialDragRequest,
        evidence: Option<TrustedNativeMaterialDragEvidence>,
    ) -> Result<NativeMaterialDragResult, ErrorCode> {
        let expected = context
            .selected
            .filter(|v| v.owner == caller && context.current_player)
            .ok_or(ErrorCode::CharacterUnavailable)?;
        request.validate_shape()?;
        if !context.town {
            return Err(ErrorCode::EligibilityRequired);
        }
        let evidence = evidence
            .filter(|e| e.character == expected && e.proof.validates(request))
            .ok_or(ErrorCode::EligibilityRequired)?;
        let current = self.store.load(caller, expected.id)?;
        if current.state.owner() != caller || current.state.id() != expected.id {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if current.revision != expected.revision {
            return Err(ErrorCode::Conflict);
        }
        let plan = plan_native_material_drag(&current.state, request, evidence.proof)?;
        let next = current.checked_replacement(expected.revision, plan.replacement().clone())?;
        let saved = self.store.save(expected.revision, next.state.clone())?;
        if saved != next {
            return Err(ErrorCode::CommitOutcomeUnknown);
        }
        Ok(NativeMaterialDragResult {
            character: saved,
            outcome: plan.outcome,
            merged: plan.merged,
        })
    }
}
