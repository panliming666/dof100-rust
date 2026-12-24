//! Trusted original C20 material sort/merge using the existing character CAS.
use crate::{ErrorCode, NativeSortContext, TrustedNativeSortEvidence};
use dof100_domain::{
    AccountId, NativeMaterialSortChange, NativeMaterialTripleEvidence, NativeSortCategory,
    NativeSortEvidence, NativeSortRequest, plan_native_material_sort,
};
use dof100_storage::{CharacterRepository, VersionedCharacter};

/// Separate explicit evidence for the full category and selected authoritative version.
/// The host must prove actual original source triples and complete occupancy, not just
/// the presence of existing Rust NativeStack fields. No client-supplied evidence.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedNativeMaterialMergeEvidence {
    pub scope: TrustedNativeSortEvidence,
    pub triples: NativeMaterialTripleEvidence,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeMaterialSortResult {
    character: VersionedCharacter,
    merged: bool,
    changes: Vec<NativeMaterialSortChange>,
}
impl NativeMaterialSortResult {
    pub fn character(&self) -> &VersionedCharacter {
        &self.character
    }
    pub fn merged(&self) -> bool {
        self.merged
    }
    pub fn changes(&self) -> &[NativeMaterialSortChange] {
        &self.changes
    }
    /// Changed can include a fully consumed source row and a quantity-only target change.
    pub fn changed(&self) -> bool {
        !self.changes.is_empty()
    }
}

pub struct NativeMaterialSortService<'a, R> {
    store: &'a R,
}
impl<'a, R: CharacterRepository> NativeMaterialSortService<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }

    /// Explicit separate API; the existing NativeSortService still refuses duplicate materials.
    /// One complete authoritative candidate per actual CAS; no retry of unknown outcomes.
    pub fn sort_merge_trusted(
        &self,
        caller: AccountId,
        context: NativeSortContext,
        request: NativeSortRequest,
        evidence: Option<TrustedNativeMaterialMergeEvidence>,
    ) -> Result<NativeMaterialSortResult, ErrorCode> {
        let expected = context
            .selected
            .filter(|v| v.owner == caller && context.current_player)
            .ok_or(ErrorCode::CharacterUnavailable)?;
        if request.supported_category()? != NativeSortCategory::Materials {
            return Err(ErrorCode::InvalidCommand);
        }
        if !context.town {
            return Err(ErrorCode::EligibilityRequired);
        }
        let evidence = evidence
            .filter(|e| {
                e.scope.character == expected
                    && e.scope.category == NativeSortCategory::Materials
                    && e.scope.metadata == NativeSortEvidence::ConfirmedAbsent
                    && e.scope.references == NativeSortEvidence::ConfirmedAbsent
                    && e.triples == NativeMaterialTripleEvidence::ConfirmedExact
            })
            .ok_or(ErrorCode::EligibilityRequired)?;
        let current = self.store.load(caller, expected.id)?;
        if current.state.owner() != caller || current.state.id() != expected.id {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if current.revision != expected.revision {
            return Err(ErrorCode::Conflict);
        }
        let plan = plan_native_material_sort(
            &current.state,
            request,
            evidence.scope.metadata,
            evidence.scope.references,
            evidence.triples,
        )?;
        if plan.changes.is_empty() {
            return Ok(NativeMaterialSortResult {
                character: current,
                merged: false,
                changes: plan.changes,
            });
        }
        let next = current.checked_replacement(expected.revision, plan.replacement().clone())?;
        let saved = self.store.save(expected.revision, next.state.clone())?;
        if saved != next {
            return Err(ErrorCode::CommitOutcomeUnknown);
        }
        Ok(NativeMaterialSortResult {
            character: saved,
            merged: plan.merged,
            changes: plan.changes,
        })
    }
}
