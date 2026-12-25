//! Negative-only original CN100 early main-story catch-up proof.
//! No quest eligibility calculation, EXP award, role write, or receipt.
use crate::native_level_progression::OriginalLevelXp;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeEarlyCatchUpDefinition {
    pub finished: u16,
    /// The sole catalog row whose prerequisite includes this finished quest.
    /// Presence here does not prove eligibility or availability.
    pub potential_successor: u16,
    pub successor_floor: u8,
}

pub const fn native_early_catch_up_definition(finished: u16) -> Option<NativeEarlyCatchUpDefinition> {
    let (potential_successor, successor_floor) = match finished {
        3145 => (4873, 1),
        4873 => (3146, 3),
        _ => return None,
    };
    Some(NativeEarlyCatchUpDefinition {
        finished,
        potential_successor,
        successor_floor,
    })
}

/// Complete current planned-role observations immediately *after* the
/// ordinary quest's real base/modified reward and completion changes, before
/// its catch-up step. None is unknown. No caller-provided eligibility flag
/// or supplied amount can be used to compute a positive floor award here.
/// The eventual authoritative repository must prove the same identity and
/// current version; this descriptive shape establishes no such authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeEarlyCatchUpFacts<'a> {
    pub job: Option<u8>,
    pub raw_grow: Option<u8>,
    pub ordinary_campaign: Option<bool>,
    pub progression_after_base: Option<OriginalLevelXp>,
    pub accepted: Option<&'a [u16]>,
    pub completed: Option<&'a [u16]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeEarlyCatchUpError {
    UnknownQuest,
    UnknownObservation,
    UnsupportedScope,
    UnsupportedLedger,
    /// The sole potential successor can raise this level. Its complete
    /// actual eligibility/context is not resolved by this negative proof.
    SuccessorEligibilityUnresolved,
}

/// A negative-only observation: the sole source candidate floor cannot raise
/// this already-observed level. It is not proof the quest was validly
/// completed, that its successor may be accepted, or of a committed role.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeEarlyCatchUpNoIncrease {
    definition: NativeEarlyCatchUpDefinition,
    progression_after_base: OriginalLevelXp,
}

impl NativeEarlyCatchUpNoIncrease {
    pub fn definition(self) -> NativeEarlyCatchUpDefinition {
        self.definition
    }

    pub fn progression_after_base(self) -> OriginalLevelXp {
        self.progression_after_base
    }
}

/// Original NextStoryLevel searches the complete source catalog, filtering
/// direct successor rows by actual completed/active, eligibility, visibility,
/// restrictions and range. For these two finished quests the source catalog
/// has exactly one potential successor each; neither has a special floor
/// override. When the observed post-reward level already meets that floor,
/// any of those filters can only remove the candidate, never raise the level.
/// A lower level is deliberately unresolved rather than a fabricated award.
pub fn observe_no_native_early_catch_up(
    finished: u16,
    facts: NativeEarlyCatchUpFacts<'_>,
) -> Result<NativeEarlyCatchUpNoIncrease, NativeEarlyCatchUpError> {
    use NativeEarlyCatchUpError as E;
    let definition = native_early_catch_up_definition(finished).ok_or(E::UnknownQuest)?;
    let (Some(job), Some(grow), Some(ordinary), Some(progression), Some(accepted), Some(completed)) =
        (
            facts.job,
            facts.raw_grow,
            facts.ordinary_campaign,
            facts.progression_after_base,
            facts.accepted,
            facts.completed,
        )
    else {
        return Err(E::UnknownObservation);
    };
    if !ordinary || (job, grow) != (9, 0) {
        return Err(E::UnsupportedScope);
    }
    // This first closed slice accepts only the observed early path, with no
    // extra completed quest state. Either the successor is not active or it
    // is the only active entry. Duplicate/missing/foreign rows are not filled.
    let expected_completed: &[u16] = match finished {
        3145 => &[3145],
        4873 => &[3145, 4873],
        _ => return Err(E::UnknownQuest),
    };
    let valid_completed = completed.len() == expected_completed.len()
        && expected_completed.iter().all(|id| completed.contains(id));
    let valid_accepted = accepted.is_empty() || accepted == [definition.potential_successor];
    if !valid_completed || !valid_accepted {
        return Err(E::UnsupportedLedger);
    }
    if progression.level() < definition.successor_floor {
        return Err(E::SuccessorEligibilityUnresolved);
    }
    Ok(NativeEarlyCatchUpNoIncrease {
        definition,
        progression_after_base: progression,
    })
}
