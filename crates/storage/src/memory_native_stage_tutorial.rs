//! Trusted optional stage gate over the existing Memory-only tutorial start.
//! The host must own the policy and manifest; request fields cannot set a stage.
use crate::memory_native_birth::{
    MemoryNativeBirthRepository, MemoryTutorialError, MemoryTutorialStart,
    NativeMemoryTutorialSession,
};
use dof100_domain::{
    AccountId,
    content_stage::{ContentAdmission, ProgressionPolicy},
    native_stage_manifest::{StageContentKey, StageManifest},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MemoryTutorialStageError {
    Original(MemoryTutorialError),
    StageDenied(ContentAdmission),
}

/// A server-owned immutable policy view over the actual existing synthetic
/// native-role repository. No stage is persisted or supplied by a client.
/// The legacy start method remains the original default-100 path; a future
/// earlier-stage host must use this gateway, not that legacy entry.
pub struct MemoryTutorialStageGateway<'a> {
    repository: &'a MemoryNativeBirthRepository,
    policy: ProgressionPolicy,
    manifest: &'a StageManifest,
}

impl<'a> MemoryTutorialStageGateway<'a> {
    pub fn new(
        repository: &'a MemoryNativeBirthRepository,
        policy: ProgressionPolicy,
        manifest: &'a StageManifest,
    ) -> Self {
        Self {
            repository,
            policy,
            manifest,
        }
    }

    /// Original owner, realm, version, unfinished role and job/dungeon
    /// validation run first. Creating the existing start session performs no
    /// stored mutation. A denied stage discards that local session; only an
    /// allowed stage returns the original repository-issued session.
    pub fn start(
        &self,
        caller: AccountId,
        request: MemoryTutorialStart,
    ) -> Result<NativeMemoryTutorialSession<'a>, MemoryTutorialStageError> {
        let repository: &'a MemoryNativeBirthRepository = self.repository;
        let session = repository
            .start_tutorial(caller, request)
            .map_err(MemoryTutorialStageError::Original)?;
        let route = session.route();
        let decision = self.manifest.admit(
            self.policy,
            StageContentKey::Tutorial {
                job: route.job,
                dungeon: route.dungeon,
            },
            true,
        );
        if decision.admission != ContentAdmission::Allowed {
            return Err(MemoryTutorialStageError::StageDenied(decision.admission));
        }
        Ok(session)
    }
}
