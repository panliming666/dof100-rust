//! Closed original CN100 shared-material NPC objectives 3622 and 3763.
//! Native summed remaining and read-only meeting candidates, not a C33 reply,
//! persisted dialogue, material debit, event completion or quest grant.
use crate::{
    native_quest_steps::{ChildEligibility, child_eligibility},
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialBalances, SharedMaterialKind,
    },
};
use std::collections::BTreeSet;

const REQUIREMENTS_3622: &[(SharedMaterialKind, u32)] = &[(SharedMaterialKind::ColorlessCube, 500)];
const REQUIREMENTS_3763: &[(SharedMaterialKind, u32)] = &[
    (SharedMaterialKind::Cube3033, 200),
    (SharedMaterialKind::Cube3034, 200),
    (SharedMaterialKind::Cube3035, 200),
    (SharedMaterialKind::Cube3036, 200),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompletionPath {
    RegularHandIn,
    NativeEventStep { parent: u16, previous_step: u16 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NpcMaterialDefinition {
    pub quest: u16,
    pub npc: u32,
    pub town: u32,
    pub area: u32,
    pub requirements: &'static [(SharedMaterialKind, u32)],
    pub completion: CompletionPath,
}

pub fn definition(quest: u16) -> Option<NpcMaterialDefinition> {
    match quest {
        3622 => Some(NpcMaterialDefinition {
            quest,
            npc: 126,
            town: 11,
            area: 0,
            requirements: REQUIREMENTS_3622,
            completion: CompletionPath::RegularHandIn,
        }),
        3763 => Some(NpcMaterialDefinition {
            quest,
            npc: 79,
            town: 14,
            area: 0,
            requirements: REQUIREMENTS_3763,
            completion: CompletionPath::NativeEventStep {
                parent: 3729,
                previous_step: 3762,
            },
        }),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct NpcLedgerObservation<'a> {
    pub actor: SharedMaterialActorScope,
    /// Source owner attests current selected original role, CharacterEligible,
    /// and any other original restriction; never from a raw client flag.
    pub current_owner_and_original_eligible: bool,
    pub level: u8,
    pub raw_accepted: &'a [u16],
    pub raw_completed: &'a [u16],
    /// The actual previously persisted NPC-ready flag, not C33 intent.
    pub met: bool,
    pub lock_evidence_complete: bool,
    pub locked: &'a [SharedMaterialKind],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NpcMaterialReport {
    pub actor: SharedMaterialActorScope,
    pub definition: NpcMaterialDefinition,
    /// Native raw remaining: summed deficits capped at 511; bit9 means
    /// the NPC meeting has not been saved. Not collection-pair bits.
    pub remaining: u32,
    /// Raw persisted objective readiness only, not authorization to hand in.
    pub objective_ready: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NpcMaterialError {
    UnsupportedQuest,
    WrongAccount,
    StaleObservation,
    Ineligible,
    UnknownLocks,
    WrongContext,
    TriggerNotConfirmed,
}

pub fn inspect(
    balances: &SharedMaterialBalances,
    expected: SharedMaterialActorScope,
    observation: NpcLedgerObservation<'_>,
    quest: u16,
) -> Result<NpcMaterialReport, NpcMaterialError> {
    use NpcMaterialError as E;
    let def = definition(quest).ok_or(E::UnsupportedQuest)?;
    let current = balances.scope();
    if current.realm != expected.account.realm
        || current.owner != expected.account.owner
        || observation.actor.account.realm != expected.account.realm
        || observation.actor.account.owner != expected.account.owner
    {
        return Err(E::WrongAccount);
    }
    if current != expected.account || observation.actor != expected {
        return Err(E::StaleObservation);
    }
    if !observation.current_owner_and_original_eligible
        || !(1..=100).contains(&observation.level)
        || !observation.raw_accepted.contains(&quest)
        || observation.raw_completed.contains(&quest)
    {
        return Err(E::Ineligible);
    }
    if matches!(def.completion, CompletionPath::NativeEventStep { .. })
        && child_eligibility(quest, observation.raw_accepted, observation.raw_completed)
            != ChildEligibility::Eligible
    {
        return Err(E::Ineligible);
    }
    let locked: BTreeSet<_> = observation.locked.iter().copied().collect();
    if !observation.lock_evidence_complete || locked.len() != observation.locked.len() {
        return Err(E::UnknownLocks);
    }
    let missing: u32 = def
        .requirements
        .iter()
        .map(|&(kind, required)| {
            let held = if locked.contains(&kind) {
                0
            } else {
                balances.quantity(kind)
            };
            required.saturating_sub(held)
        })
        .sum();
    let remaining = missing.min(511) | if observation.met { 0 } else { 1 << 9 };
    Ok(NpcMaterialReport {
        actor: expected,
        definition: def,
        remaining,
        objective_ready: remaining == 0,
    })
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NpcMeetingObservation {
    pub actor: SharedMaterialActorScope,
    pub town_phase: bool,
    pub town: u32,
    pub area: u32,
    /// Actual source destination observation, not an invented NPC wire field.
    pub destination_npc: u32,
    /// Actual native trigger shape and last-byte-zero validation by its owner.
    pub original_trigger_confirmed: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MeetingCandidate {
    MayRecordMeeting,
    AlreadyRecorded,
}

/// Original C33 meeting can be recorded before all materials are held.
/// This never sets met, computes a post-write result or emits a reply.
pub fn plan_meeting(
    balances: &SharedMaterialBalances,
    expected: SharedMaterialActorScope,
    ledger: NpcLedgerObservation<'_>,
    quest: u16,
    scene: NpcMeetingObservation,
) -> Result<MeetingCandidate, NpcMaterialError> {
    use NpcMaterialError as E;
    let report = inspect(balances, expected, ledger, quest)?;
    if scene.actor != expected {
        return Err(E::StaleObservation);
    }
    if !scene.original_trigger_confirmed {
        return Err(E::TriggerNotConfirmed);
    }
    let def = report.definition;
    if !scene.town_phase
        || scene.town != def.town
        || scene.area != def.area
        || scene.destination_npc != def.npc
    {
        return Err(E::WrongContext);
    }
    // C33 has an additional location eligibility rule for NPC126. The
    // original quest's previous 3621 is an acceptance condition, not a
    // second check here. The existing accepted 3763 uses the step rules.
    if quest == 3622 && (ledger.level < 75 || !ledger.raw_completed.contains(&3616)) {
        return Err(E::Ineligible);
    }
    if ledger.met {
        Ok(MeetingCandidate::AlreadyRecorded)
    } else {
        Ok(MeetingCandidate::MayRecordMeeting)
    }
}
