//! Bounded native C31 3145 dry-run using the existing child entry helper.
//! The complete input must be supplied by a future authoritative selected-role owner.
use crate::{AccountId, CharacterId, native_quest_steps::missing_child_entries};
use std::collections::BTreeSet;

pub const QUEST: u16 = 3145;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AcceptanceScope {
    pub owner: AccountId,
    pub character: CharacterId,
    pub revision: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AcceptanceError {
    UnsupportedQuest,
    IncompleteLedger,
    InvalidLedger,
    WrongScope,
    Ineligible,
    Completed,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TrustedAcceptanceSnapshot {
    scope: AcceptanceScope,
    accepted: Vec<u16>,
    completed: Vec<u16>,
    original_eligible: bool,
}

impl TrustedAcceptanceSnapshot {
    /// The caller attests original CurrentPlayer/PastQuests/CanAccept
    /// qualification for 3145 and the complete raw accepted/completed lists.
    /// Do not construct from C31 body, guessed high-level roles or wire N561.
    pub fn new(
        scope: AcceptanceScope,
        complete: bool,
        selected_original_eligible: bool,
        accepted: &[u32],
        completed: &[u32],
    ) -> Result<Self, AcceptanceError> {
        use AcceptanceError as E;
        if !complete {
            return Err(E::IncompleteLedger);
        }
        fn exact_list(raw: &[u32]) -> Option<Vec<u16>> {
            let mut result = Vec::with_capacity(raw.len());
            let mut seen = BTreeSet::new();
            for &id in raw {
                let narrow = u16::try_from(id).ok()?;
                if narrow == 0 || !seen.insert(narrow) {
                    return None;
                }
                result.push(narrow);
            }
            Some(result)
        }
        let accepted = exact_list(accepted).ok_or(E::InvalidLedger)?;
        let completed = exact_list(completed).ok_or(E::InvalidLedger)?;
        let done: BTreeSet<_> = completed.iter().copied().collect();
        // Legacy contradictory states require the original cleanup owner;
        // this closed dry-run will not erase or repair unrelated history.
        if accepted.iter().any(|id| done.contains(id)) {
            return Err(E::InvalidLedger);
        }
        Ok(Self {
            scope,
            accepted,
            completed,
            original_eligible: selected_original_eligible,
        })
    }

    pub fn accepted(&self) -> &[u16] {
        &self.accepted
    }

    pub fn completed(&self) -> &[u16] {
        &self.completed
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AcceptanceCandidate {
    base: AcceptanceScope,
    accepted: Vec<u16>,
    new_requested_quest: bool,
    appended_children: Vec<u16>,
}

impl AcceptanceCandidate {
    pub fn scope(&self) -> AcceptanceScope {
        self.base
    }

    pub fn accepted_candidate(&self) -> &[u16] {
        &self.accepted
    }

    pub fn appended_requested_quest(&self) -> bool {
        self.new_requested_quest
    }

    pub fn appended_children(&self) -> &[u16] {
        &self.appended_children
    }

    /// A candidate still requires the real native role/world CAS. An unchanged
    /// accepted list is the original no-op, never permission to emit an ACK.
    pub fn changed(&self) -> bool {
        self.new_requested_quest || !self.appended_children.is_empty()
    }
}

pub fn plan(
    snapshot: &TrustedAcceptanceSnapshot,
    expected: AcceptanceScope,
    requested: u16,
) -> Result<AcceptanceCandidate, AcceptanceError> {
    use AcceptanceError as E;
    if requested != QUEST {
        return Err(E::UnsupportedQuest);
    }
    if snapshot.scope != expected {
        return Err(E::WrongScope);
    }
    if snapshot.completed.contains(&QUEST) {
        return Err(E::Completed);
    }
    if !snapshot.original_eligible {
        return Err(E::Ineligible);
    }
    let mut accepted = snapshot.accepted.clone();
    let new_requested_quest = !accepted.contains(&QUEST);
    if new_requested_quest {
        accepted.push(QUEST);
    }
    let appended_children = missing_child_entries(&accepted, &snapshot.completed);
    accepted.extend_from_slice(&appended_children);
    Ok(AcceptanceCandidate {
        base: snapshot.scope,
        accepted,
        new_requested_quest,
        appended_children,
    })
}
