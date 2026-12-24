//! Read-only original collection projection for the completely supported
//! native-bag subset. This typed internal service is not a client route.
use crate::ErrorCode;
use dof100_domain::{
    AccountId,
    native_collection_quests::{
        CollectionBag, CollectionCostPlan, CollectionProjectionScope, CollectionQuestError,
        CollectionStack, VerifiedCollectionHandIn, collection_remaining, definition,
        plan_collection_costs,
    },
};
use dof100_storage::{CharacterRepository, CharacterVersion, VersionedCharacter};

/// Only these non-class-restricted original quests use the native cube
/// templates already supported by the persisted NativeBagState.
pub const SUPPORTED_NATIVE_COLLECTION_QUESTS: [u16; 7] = [649, 650, 676, 677, 2711, 3209, 3270];

fn original_gate(quest: u16) -> Option<(u8, u16)> {
    match quest {
        649 => Some((60, 674)),
        650 => Some((65, 675)),
        676 => Some((60, 649)),
        677 => Some((65, 650)),
        2711 => Some((90, 2636)),
        3209 => Some((29, 3208)),
        3270 => Some((38, 3269)),
        _ => None,
    }
}

/// Provided only by a trusted original-quest subsystem for this exact
/// character version. The current synthetic QuestJournal is NOT an original
/// quest-state source. This struct does not establish its own authority;
/// constructing it from a client request is not supported.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeCollectionQuestState<'a> {
    pub version: CharacterVersion,
    pub accepted: &'a [u16],
    pub effective_completed: &'a [u16],
}

/// Actual read-only calculation for one version of the saved role.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeCollectionReport {
    pub version: CharacterVersion,
    pub quest: u16,
    pub missing_mask: u32,
    /// A material/gold cost preview, never proof of a successful hand-in,
    /// quest completion, equipment-slot unlock, or issued game reward.
    pub cost_preview: Option<CollectionCostPlan>,
}

fn map_collection_error(error: CollectionQuestError) -> ErrorCode {
    match error {
        CollectionQuestError::UnknownQuest => ErrorCode::InvalidCommand,
        CollectionQuestError::SnapshotMismatch => ErrorCode::Conflict,
        CollectionQuestError::Ineligible => ErrorCode::EligibilityRequired,
        CollectionQuestError::QuantityOverflow => ErrorCode::Overflow,
        CollectionQuestError::InvalidBag
        | CollectionQuestError::InvalidRequirements
        | CollectionQuestError::DeferredOwner
        | CollectionQuestError::Insufficient { .. } => ErrorCode::Unavailable,
    }
}

pub struct NativeCollectionService<'a, R> {
    store: &'a R,
}

impl<'a, R: CharacterRepository> NativeCollectionService<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }

    /// No save, no inferred empty legacy bag, no client response. A later
    /// real hand-in requires its own version/quest-state recheck and the
    /// complete original reward+cost transaction.
    pub fn inspect_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        state: NativeCollectionQuestState<'_>,
        quest: u16,
    ) -> Result<NativeCollectionReport, ErrorCode> {
        let level = validate_collection(caller, expected, state, quest)?;
        let row = self.store.load(expected.owner, expected.id)?;
        project_collection(&row, expected, quest, level)
    }
}

fn validate_collection(
    caller: AccountId,
    expected: CharacterVersion,
    state: NativeCollectionQuestState<'_>,
    quest: u16,
) -> Result<u8, ErrorCode> {
    if caller != expected.owner
        || expected.owner != state.version.owner
        || expected.id != state.version.id
    {
        return Err(ErrorCode::CharacterUnavailable);
    }
    if expected.revision != state.version.revision {
        return Err(ErrorCode::Conflict);
    }
    let collection = definition(quest).ok_or(ErrorCode::InvalidCommand)?;
    let (level, predecessor) = original_gate(quest).ok_or(ErrorCode::Unavailable)?;
    // Do not silently expand the live supported material subset if a
    // future catalogue entry is changed.
    if !collection
        .requirements
        .iter()
        .all(|&(item, _)| matches!(item, 0 | 3033..=3037))
    {
        return Err(ErrorCode::Unavailable);
    }
    if !state.accepted.contains(&quest)
        || state.effective_completed.contains(&quest)
        || !state.effective_completed.contains(&predecessor)
    {
        return Err(ErrorCode::EligibilityRequired);
    }
    Ok(level)
}

pub(crate) fn inspect_collection_snapshot(
    caller: AccountId,
    expected: CharacterVersion,
    state: NativeCollectionQuestState<'_>,
    quest: u16,
    row: &VersionedCharacter,
) -> Result<NativeCollectionReport, ErrorCode> {
    let level = validate_collection(caller, expected, state, quest)?;
    project_collection(row, expected, quest, level)
}

fn project_collection(
    row: &VersionedCharacter,
    expected: CharacterVersion,
    quest: u16,
    level: u8,
) -> Result<NativeCollectionReport, ErrorCode> {
    if row.state.owner() != expected.owner || row.state.id() != expected.id {
        return Err(ErrorCode::CharacterUnavailable);
    }
    if row.revision != expected.revision {
        return Err(ErrorCode::Conflict);
    }
    if row.state.level() < level {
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
    .map_err(map_collection_error)?;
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
            .map_err(map_collection_error)?,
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
