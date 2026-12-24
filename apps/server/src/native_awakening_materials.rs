//! Read-only original first-awakening material-objective subset.
//! No class advancement, awakening item, skill, hand-in or reward.

use crate::{ErrorCode, NativeCollectionReport};
use dof100_domain::{
    AccountId,
    native_collection_quests::{
        CollectionBag, CollectionProjectionScope, CollectionQuestError, CollectionStack,
        VerifiedCollectionHandIn, collection_remaining, definition, plan_collection_costs,
    },
};
use dof100_storage::{CharacterRepository, CharacterVersion};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AwakeningMaterialGate {
    pub quest: u16,
    pub job: u8,
    pub branch: u8,
}

const fn gate(quest: u16, job: u8, branch: u8) -> AwakeningMaterialGate {
    AwakeningMaterialGate { quest, job, branch }
}

pub const AWAKENING_MATERIAL_GATES: &[AwakeningMaterialGate] = &[
    gate(156, 4, 4),
    gate(903, 1, 4),
    gate(909, 1, 3),
    gate(914, 1, 1),
    gate(919, 1, 2),
    gate(925, 2, 2),
    gate(930, 2, 1),
    gate(936, 2, 3),
    gate(942, 2, 4),
    gate(948, 3, 1),
    gate(957, 3, 2),
    gate(967, 3, 3),
    gate(974, 0, 1),
    gate(981, 0, 2),
    gate(988, 0, 3),
    gate(995, 0, 4),
];

pub const AWAKENING_MATERIAL_REQUIREMENTS: &[(u32, u32)] =
    &[(3034, 1000), (3035, 1000), (3155, 100), (3150, 100)];

/// Original job/grow and accepted/effective completed quest state must
/// originate from a trusted original subsystem, never the client or the
/// synthetic QuestJournal. These facts are bound to the current role version.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedAwakeningMaterialState<'a> {
    pub version: CharacterVersion,
    pub job: u8,
    /// Original GetGrowType: low nibble branch, high nibble awakening stage.
    pub grow_type: u8,
    pub accepted: &'a [u16],
    pub effective_completed: &'a [u16],
}

pub struct AwakeningMaterialService<'a, R> {
    store: &'a R,
}

impl<'a, R: CharacterRepository> AwakeningMaterialService<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }

    /// The real role is read once and its actual stored native bag, locks
    /// and wallet projected. No save; the result is never hand-in authority.
    pub fn inspect_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        trusted: TrustedAwakeningMaterialState<'_>,
        quest: u16,
    ) -> Result<NativeCollectionReport, ErrorCode> {
        validate_awakening(caller, expected, trusted, quest)?;
        let row = self.store.load(expected.owner, expected.id)?;
        project_awakening(&row, expected, quest)
    }
}

fn validate_awakening(
    caller: AccountId,
    expected: CharacterVersion,
    trusted: TrustedAwakeningMaterialState<'_>,
    quest: u16,
) -> Result<(), ErrorCode> {
    if caller != expected.owner
        || expected.owner != trusted.version.owner
        || expected.id != trusted.version.id
    {
        return Err(ErrorCode::CharacterUnavailable);
    }
    if expected.revision != trusted.version.revision {
        return Err(ErrorCode::Conflict);
    }
    let gate = AWAKENING_MATERIAL_GATES
        .iter()
        .find(|g| g.quest == quest)
        .ok_or(ErrorCode::Unavailable)?;
    if definition(quest).map(|d| d.requirements) != Some(AWAKENING_MATERIAL_REQUIREMENTS) {
        return Err(ErrorCode::Unavailable);
    }
    if trusted.job != gate.job
        || trusted.grow_type != gate.branch
        || !trusted.accepted.contains(&quest)
        || trusted.effective_completed.contains(&quest)
        || !trusted.effective_completed.contains(&3427)
    {
        return Err(ErrorCode::EligibilityRequired);
    }
    Ok(())
}

/// The C25 projection already holds a readback of the actual committed row.
/// Reuse it without an additional read (which could observe another version).
pub(crate) fn inspect_awakening_snapshot(
    caller: AccountId,
    expected: CharacterVersion,
    trusted: TrustedAwakeningMaterialState<'_>,
    quest: u16,
    row: &dof100_storage::VersionedCharacter,
) -> Result<NativeCollectionReport, ErrorCode> {
    validate_awakening(caller, expected, trusted, quest)?;
    project_awakening(row, expected, quest)
}

fn project_awakening(
    row: &dof100_storage::VersionedCharacter,
    expected: CharacterVersion,
    quest: u16,
) -> Result<NativeCollectionReport, ErrorCode> {
    if row.state.owner() != expected.owner || row.state.id() != expected.id {
        return Err(ErrorCode::CharacterUnavailable);
    }
    if row.revision != expected.revision {
        return Err(ErrorCode::Conflict);
    }
    if row.state.level() < 50 {
        return Err(ErrorCode::EligibilityRequired);
    }
    let native = row.state.native_bag().ok_or(ErrorCode::Unavailable)?;
    native
        .verify_inventory(row.state.inventory())
        .map_err(|_| ErrorCode::Unavailable)?;
    let gold = u32::try_from(row.state.gold()).map_err(|_| ErrorCode::Overflow)?;
    if gold > i32::MAX as u32 {
        return Err(ErrorCode::Overflow);
    }
    let stacks: Vec<_> = native
        .stacks()
        .iter()
        .map(|stack| CollectionStack {
            slot: stack.slot,
            item: stack.item,
            quantity: stack.quantity,
            locked: native.locked_slots().any(|slot| slot == stack.slot),
        })
        .collect();
    let bag = CollectionBag {
        account: row.state.owner(),
        character: row.state.id(),
        revision: row.revision,
        gold,
        stacks: &stacks,
    };
    let missing_mask = collection_remaining(
        quest,
        bag,
        CollectionProjectionScope {
            collection_owner_verified: true,
            prerequisites_met: true,
        },
    )
    .map_err(map_projection_error)?;
    let cost_preview = if missing_mask == 0 {
        Some(
            plan_collection_costs(
                bag,
                VerifiedCollectionHandIn {
                    account: expected.owner,
                    character: expected.id,
                    revision: expected.revision,
                    quest,
                    accepted: true,
                    completed: false,
                    character_eligible: true,
                    step_eligible: true,
                    prerequisites_met: true,
                    collection_cost_owner_verified: true,
                },
            )
            .map_err(map_projection_error)?,
        )
    } else {
        None
    };
    Ok(NativeCollectionReport {
        version: expected,
        quest,
        missing_mask,
        cost_preview,
    })
}

fn map_projection_error(error: CollectionQuestError) -> ErrorCode {
    match error {
        CollectionQuestError::UnknownQuest => ErrorCode::Unavailable,
        CollectionQuestError::SnapshotMismatch => ErrorCode::Conflict,
        CollectionQuestError::Ineligible => ErrorCode::EligibilityRequired,
        CollectionQuestError::QuantityOverflow => ErrorCode::Overflow,
        CollectionQuestError::InvalidBag
        | CollectionQuestError::InvalidRequirements
        | CollectionQuestError::DeferredOwner
        | CollectionQuestError::Insufficient { .. } => ErrorCode::Unavailable,
    }
}
