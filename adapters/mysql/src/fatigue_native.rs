//! Existing trusted ordinary solo-entry fatigue service on the full MySQL character CAS.
use crate::MysqlCharacterRepository;
use dof100_storage::CharacterFatigueRepository;

// Existing default methods load the actual persistent role, check its version, apply the
// verified fatigue plan and save the complete candidate only via successful MySQL COMMIT.
// A no-op refresh reports no new notification or revision.
impl CharacterFatigueRepository for MysqlCharacterRepository<'_> {}
