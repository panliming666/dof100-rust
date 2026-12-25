//! Source-known 4873 offer and destination-meeting predicates.
//! Neither result mutates a role, confirms an NPC interaction, nor grants rewards.
use crate::{AccountId, CharacterId};

pub const QUEST: u16 = 4873;
pub const PREVIOUS: u16 = 3145;
pub const HIDE_ON_COMPLETE: u16 = 3156;
pub const MIN_LEVEL: u8 = 1;
pub const ORIGIN_NPC: u32 = 1247;
pub const DESTINATION_NPC: u32 = 1;
pub const DESTINATION_TOWN: u32 = 38;
pub const DESTINATION_AREA: u32 = 0;

/// A read-only projection of an authoritative selected role, never raw client
/// input. The future owner must validate the actual role and the full lists.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QuestScope {
    pub owner: AccountId,
    pub character: CharacterId,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct QuestSnapshot<'a> {
    pub scope: QuestScope,
    pub selected: bool,
    pub ordinary_eligible: bool,
    pub level: u8,
    pub accepted: &'a [u16],
    pub completed: &'a [u16],
    pub ready: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Offer {
    EligibleNew,
    AlreadyAccepted,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Meeting {
    MayRecordReady,
    AlreadyReady,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuestError {
    WrongScope,
    IneligibleCharacter,
    InvalidSnapshot,
    Completed,
    MissingPrevious,
    Hidden,
    NotAccepted,
    WrongDestination,
}

fn validate(snapshot: QuestSnapshot<'_>, expected: QuestScope) -> Result<(), QuestError> {
    use QuestError as E;
    if snapshot.scope != expected {
        return Err(E::WrongScope);
    }
    if !snapshot.selected
        || !snapshot.ordinary_eligible
        || !(MIN_LEVEL..=100).contains(&snapshot.level)
    {
        return Err(E::IneligibleCharacter);
    }
    let accepted = snapshot.accepted.contains(&QUEST);
    let completed = snapshot.completed.contains(&QUEST);
    if completed {
        return Err(E::Completed);
    }
    if snapshot.ready && !accepted {
        return Err(E::InvalidSnapshot);
    }
    Ok(())
}

/// Native C31 new-offer gate. The previous and hidden-on conditions only
/// control NEW acceptance; the original active quest retains its progress.
pub fn offer(snapshot: QuestSnapshot<'_>, expected: QuestScope) -> Result<Offer, QuestError> {
    validate(snapshot, expected)?;
    if snapshot.accepted.contains(&QUEST) {
        return Ok(Offer::AlreadyAccepted);
    }
    if snapshot.completed.contains(&HIDE_ON_COMPLETE) {
        return Err(QuestError::Hidden);
    }
    if !snapshot.completed.contains(&PREVIOUS) {
        return Err(QuestError::MissingPrevious);
    }
    Ok(Offer::EligibleNew)
}

/// Trusted observed current scene. C33 on this original path selects the
/// destination by quest and town/area; no NPC id is decoded from the request.
/// The extra named destination field is a source-observation consistency
/// check, not an invented client field or additional NPC proximity rule.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DestinationObservation {
    pub scope: QuestScope,
    pub town_phase: bool,
    pub town: u32,
    pub area: u32,
    pub destination_npc: u32,
}

/// Validate a native already-accepted 4873 meeting, without saving anything.
/// This follows the native split between new offers and existing progress:
/// a saved active quest does not require a second new-offer check.
pub fn meeting(
    snapshot: QuestSnapshot<'_>,
    observed: DestinationObservation,
) -> Result<Meeting, QuestError> {
    validate(snapshot, observed.scope)?;
    if !snapshot.accepted.contains(&QUEST) {
        return Err(QuestError::NotAccepted);
    }
    if !observed.town_phase
        || observed.town != DESTINATION_TOWN
        || observed.area != DESTINATION_AREA
        || observed.destination_npc != DESTINATION_NPC
    {
        return Err(QuestError::WrongDestination);
    }
    if snapshot.ready {
        return Ok(Meeting::AlreadyReady);
    }
    Ok(Meeting::MayRecordReady)
}
