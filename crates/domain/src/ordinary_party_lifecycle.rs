//! Isolated, two-participant ordinary-town membership lifecycle.
//!
//! This is an in-memory domain model only. The caller must supply bindings and
//! scene eligibility already verified by a trusted adapter; constructing an
//! input here never authenticates anyone or permits a native request. No
//! production party route currently calls this module. Connection preparation,
//! packet publication, special parties and persistence are intentionally absent.
//!
//! Source: PartyHub.cs (ordered account-unique membership and self-removal),
//! GameServer.PartyInvites.cs (offer, reply, singleton create and disconnect),
//! pinned at 68d38fbd5e2a26e6cbef6a500325a27299ddac1f.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnerKey {
    account: u64,
    character: u16,
    epoch: u64,
}

impl OwnerKey {
    /// Opaque synthetic identity and externally verified owner generation.
    /// This checks representation only; it is not an identity service.
    pub fn new(account: u64, character: u16, epoch: u64) -> Option<Self> {
        if account == 0 || character == 0 || epoch == 0 {
            return None;
        }
        Some(Self {
            account,
            character,
            epoch,
        })
    }

    fn same_principal(self, other: Self) -> bool {
        self.account == other.account && self.character == other.character
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CurrentTownActor {
    pub owner: OwnerKey,
    /// None represents a scene which the existing adapter does not admit for
    /// ordinary public-town party interactions.
    pub public_room: Option<(u32, u32)>,
    /// Already evaluated normal-party constraints, not a client claim.
    pub party_allowed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartyView {
    pub id: u32,
    /// Consent-bound members only, in source insertion order. The first
    /// role is the leader. No account keys or owner generations are exposed.
    pub roles: Vec<u16>,
}

impl PartyView {
    pub fn leader(&self) -> Option<u16> {
        self.roles.first().copied()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    Accepted(PartyView),
    Declined,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LeaveResult {
    pub previous_party: Option<u32>,
    pub remaining: Option<PartyView>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartyError {
    InvalidPair,
    NotCurrent,
    NotPublicTogether,
    Restricted,
    AlreadyGrouped,
    NotLeader,
    PendingInvitation,
    NoMatchingInvitation,
    Expired,
    MembershipChanged,
    Exhausted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Party {
    id: u32,
    members: Vec<OwnerKey>,
}

impl Party {
    fn view(&self) -> PartyView {
        PartyView {
            id: self.id,
            roles: self.members.iter().map(|key| key.character).collect(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Invitation {
    from: OwnerKey,
    to: OwnerKey,
    leader: OwnerKey,
    applicant: OwnerKey,
    leader_party: Option<u32>,
    expires_at: u64,
}

/// This bounded component works with exactly two previously verified
/// participants. It does not enumerate players or construct new principals.
/// It intentionally does not expose the original wider party capacity,
/// which requires separate validation of the host integration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrdinaryPartyLifecycle {
    principals: [OwnerKey; 2],
    current: [Option<CurrentTownActor>; 2],
    last_epoch: [u64; 2],
    next_party_id: u32,
    parties: Vec<Party>,
    invitations: Vec<Invitation>,
}

impl OrdinaryPartyLifecycle {
    pub fn new(first: CurrentTownActor, second: CurrentTownActor) -> Result<Self, PartyError> {
        if first.owner.account == second.owner.account
            || first.owner.character == second.owner.character
        {
            return Err(PartyError::InvalidPair);
        }
        Ok(Self {
            principals: [first.owner, second.owner],
            current: [Some(first), Some(second)],
            last_epoch: [first.owner.epoch, second.owner.epoch],
            next_party_id: 1,
            parties: Vec::new(),
            invitations: Vec::new(),
        })
    }

    fn principal_index(&self, owner: OwnerKey) -> Option<usize> {
        self.principals
            .iter()
            .position(|key| key.same_principal(owner))
    }

    fn current_index(&self, owner: OwnerKey) -> Option<usize> {
        self.current
            .iter()
            .position(|slot| slot.is_some_and(|actor| actor.owner == owner))
    }

    fn actor(&self, owner: OwnerKey) -> Result<CurrentTownActor, PartyError> {
        self.current_index(owner)
            .and_then(|index| self.current[index])
            .ok_or(PartyError::NotCurrent)
    }

    fn party(&self, owner: OwnerKey) -> Option<&Party> {
        self.parties
            .iter()
            .find(|party| party.members.contains(&owner))
    }

    fn together(
        &self,
        from: OwnerKey,
        to: OwnerKey,
    ) -> Result<(CurrentTownActor, CurrentTownActor), PartyError> {
        let first = self.actor(from)?;
        let second = self.actor(to)?;
        if from == to || first.public_room.is_none() || first.public_room != second.public_room {
            return Err(PartyError::NotPublicTogether);
        }
        Ok((first, second))
    }

    fn allowed(actor: CurrentTownActor) -> bool {
        actor.party_allowed && actor.public_room.is_some()
    }

    fn allocate(&mut self) -> Result<u32, PartyError> {
        let id = self.next_party_id;
        self.next_party_id = id.checked_add(1).ok_or(PartyError::Exhausted)?;
        Ok(id)
    }

    /// A member sees only their own consent-bound party.
    pub fn view(&self, owner: OwnerKey) -> Result<Option<PartyView>, PartyError> {
        self.actor(owner)?;
        Ok(self.party(owner).map(Party::view))
    }

    /// Original normal singleton creation; no other role is implicitly joined.
    pub fn create(&mut self, owner: OwnerKey) -> Result<PartyView, PartyError> {
        if !Self::allowed(self.actor(owner)?) {
            return Err(PartyError::Restricted);
        }
        if self.party(owner).is_some() {
            return Err(PartyError::AlreadyGrouped);
        }
        let id = self.allocate()?;
        let party = Party {
            id,
            members: vec![owner],
        };
        let view = party.view();
        self.parties.push(party);
        Ok(view)
    }

    /// Record an explicit offer directed to the other currently admitted
    /// participant. An ungrouped sender may apply to a singleton leader.
    pub fn invite(&mut self, from: OwnerKey, to: OwnerKey, now_ms: u64) -> Result<(), PartyError> {
        let (first, second) = self.together(from, to)?;
        if !Self::allowed(first) || !Self::allowed(second) {
            return Err(PartyError::Restricted);
        }
        let (leader, applicant, leader_party) = match (self.party(from), self.party(to)) {
            (None, None) => (from, to, None),
            (Some(party), None) if party.members.first() == Some(&from) => {
                (from, to, Some(party.id))
            }
            (None, Some(party)) if party.members.first() == Some(&to) => (to, from, Some(party.id)),
            (Some(_), Some(_)) => return Err(PartyError::AlreadyGrouped),
            _ => return Err(PartyError::NotLeader),
        };
        let expires_at = now_ms.checked_add(60_000).ok_or(PartyError::Exhausted)?;
        self.invitations.retain(|invite| invite.expires_at > now_ms);
        if let Some(existing) = self.invitations.iter_mut().find(|offer| offer.to == to) {
            if existing.from != from {
                return Err(PartyError::PendingInvitation);
            }
            *existing = Invitation {
                from,
                to,
                leader,
                applicant,
                leader_party,
                expires_at,
            };
        } else {
            self.invitations.push(Invitation {
                from,
                to,
                leader,
                applicant,
                leader_party,
                expires_at,
            });
        }
        Ok(())
    }

    /// Reply only to the exact current offer. A correct recipient consumes
    /// it once before expiry, room and membership are rechecked, matching the
    /// source lifecycle. No party is formed without an explicit acceptance.
    pub fn reply(
        &mut self,
        from: OwnerKey,
        recipient: OwnerKey,
        accept: bool,
        now_ms: u64,
    ) -> Result<Answer, PartyError> {
        self.actor(recipient)?;
        let index = self
            .invitations
            .iter()
            .position(|offer| offer.to == recipient && offer.from == from)
            .ok_or(PartyError::NoMatchingInvitation)?;
        let offer = self.invitations.remove(index);
        if offer.expires_at <= now_ms {
            return Err(PartyError::Expired);
        }
        let (first, second) = self.together(from, recipient)?;
        if !accept {
            return Ok(Answer::Declined);
        }
        if !Self::allowed(first) || !Self::allowed(second) {
            return Err(PartyError::Restricted);
        }
        if self.party(offer.applicant).is_some()
            || self.party(offer.leader).map(|party| party.id) != offer.leader_party
        {
            return Err(PartyError::MembershipChanged);
        }
        if let Some(id) = offer.leader_party {
            let party = self
                .parties
                .iter_mut()
                .find(|party| party.id == id)
                .ok_or(PartyError::MembershipChanged)?;
            if party.members.as_slice() != [offer.leader] {
                return Err(PartyError::MembershipChanged);
            }
            party.members.push(offer.applicant);
            Ok(Answer::Accepted(party.view()))
        } else {
            let id = self.allocate()?;
            let party = Party {
                id,
                members: vec![offer.leader, offer.applicant],
            };
            let view = party.view();
            self.parties.push(party);
            Ok(Answer::Accepted(view))
        }
    }

    fn remove_membership(&mut self, owner: OwnerKey) -> LeaveResult {
        let Some(index) = self
            .parties
            .iter()
            .position(|party| party.members.contains(&owner))
        else {
            return LeaveResult::default();
        };
        let party = &mut self.parties[index];
        let id = party.id;
        party.members.retain(|member| *member != owner);
        let remaining = if party.members.is_empty() {
            self.parties.remove(index);
            None
        } else {
            Some(party.view())
        };
        LeaveResult {
            previous_party: Some(id),
            remaining,
        }
    }

    /// Self-removal only. No target-character argument exists. A singleton
    /// remaining in the original party inherits leadership, not a new ID.
    pub fn leave(&mut self, owner: OwnerKey) -> Result<LeaveResult, PartyError> {
        self.actor(owner)?;
        Ok(self.remove_membership(owner))
    }

    /// Retire an exact owner generation and all of its pending offers. An
    /// old disconnect cannot affect a replacement owner.
    pub fn retire(&mut self, owner: OwnerKey) -> Option<LeaveResult> {
        let index = self.current_index(owner)?;
        self.current[index] = None;
        self.invitations
            .retain(|offer| offer.from != owner && offer.to != owner);
        Some(self.remove_membership(owner))
    }

    /// Observe a new trusted adapter snapshot for a fixed principal.
    /// A fresh generation retires its predecessor first. This observes
    /// existing authentication authority; it never creates or verifies it.
    pub fn observe(&mut self, actor: CurrentTownActor) -> Result<Option<LeaveResult>, PartyError> {
        let index = self
            .principal_index(actor.owner)
            .ok_or(PartyError::NotCurrent)?;
        if self.current[index].is_some_and(|previous| previous.owner == actor.owner) {
            self.current[index] = Some(actor);
            return Ok(None);
        }
        if actor.owner.epoch <= self.last_epoch[index] {
            return Err(PartyError::NotCurrent);
        }
        let previous = self.current[index].and_then(|old| self.retire(old.owner));
        self.last_epoch[index] = actor.owner.epoch;
        self.current[index] = Some(actor);
        Ok(previous)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(account: u64, role: u16, epoch: u64) -> CurrentTownActor {
        CurrentTownActor {
            owner: OwnerKey::new(account, role, epoch).unwrap(),
            public_room: Some((38, 0)),
            party_allowed: true,
        }
    }

    fn pair() -> (OrdinaryPartyLifecycle, CurrentTownActor, CurrentTownActor) {
        let a = actor(101, 11, 1);
        let b = actor(202, 22, 1);
        (OrdinaryPartyLifecycle::new(a, b).unwrap(), a, b)
    }

    fn joined(state: &mut OrdinaryPartyLifecycle, a: OwnerKey, b: OwnerKey) -> PartyView {
        state.invite(a, b, 10).unwrap();
        let Answer::Accepted(view) = state.reply(a, b, true, 11).unwrap() else {
            panic!("explicit acceptance");
        };
        view
    }

    #[test]
    fn invalid_pair_and_unknown_owner_do_not_enter() {
        let (_, a, b) = pair();
        assert!(OwnerKey::new(0, 11, 1).is_none());
        assert!(OwnerKey::new(101, 0, 1).is_none());
        assert!(OwnerKey::new(101, 11, 0).is_none());
        assert_eq!(
            OrdinaryPartyLifecycle::new(a, actor(101, 33, 1)),
            Err(PartyError::InvalidPair)
        );
        assert_eq!(
            OrdinaryPartyLifecycle::new(a, actor(303, 11, 1)),
            Err(PartyError::InvalidPair)
        );
        let mut state = OrdinaryPartyLifecycle::new(a, b).unwrap();
        let prior = state.clone();
        let outside = actor(303, 33, 1);
        assert_eq!(state.create(outside.owner), Err(PartyError::NotCurrent));
        assert_eq!(state.view(outside.owner), Err(PartyError::NotCurrent));
        assert_eq!(state.observe(outside), Err(PartyError::NotCurrent));
        assert_eq!(state, prior);
    }

    #[test]
    fn singleton_create_is_own_only_and_duplicate_does_not_change_id() {
        let (mut state, a, b) = pair();
        let view = state.create(a.owner).unwrap();
        assert_eq!(view.id, 1);
        assert_eq!(view.leader(), Some(11));
        assert_eq!(view.roles, [11]);
        assert_eq!(state.view(b.owner).unwrap(), None);
        let prior = state.clone();
        assert_eq!(state.create(a.owner), Err(PartyError::AlreadyGrouped));
        assert_eq!(state, prior);
    }

    #[test]
    fn direct_offer_requires_recipient_acceptance_once() {
        let (mut state, a, b) = pair();
        state.invite(a.owner, b.owner, 0).unwrap();
        assert_eq!(state.view(a.owner).unwrap(), None);
        assert_eq!(state.view(b.owner).unwrap(), None);
        let prior = state.clone();
        assert_eq!(
            state.reply(b.owner, a.owner, true, 1),
            Err(PartyError::NoMatchingInvitation)
        );
        assert_eq!(state, prior);
        let Answer::Accepted(view) = state.reply(a.owner, b.owner, true, 2).unwrap() else {
            panic!("accept");
        };
        assert_eq!(view.roles, [11, 22]);
        assert_eq!(state.view(a.owner).unwrap(), Some(view.clone()));
        assert_eq!(state.view(b.owner).unwrap(), Some(view));
        let prior = state.clone();
        assert_eq!(
            state.reply(a.owner, b.owner, true, 3),
            Err(PartyError::NoMatchingInvitation)
        );
        assert_eq!(state, prior);
    }

    #[test]
    fn direct_invite_preserves_existing_singleton_id_and_leader() {
        let (mut state, a, b) = pair();
        let solo = state.create(a.owner).unwrap();
        let view = joined(&mut state, a.owner, b.owner);
        assert_eq!(view.id, solo.id);
        assert_eq!(view.roles, [11, 22]);
    }

    #[test]
    fn application_requires_the_existing_leader_to_accept() {
        let (mut state, a, b) = pair();
        let solo = state.create(b.owner).unwrap();
        state.invite(a.owner, b.owner, 1).unwrap();
        assert_eq!(state.view(a.owner).unwrap(), None);
        assert_eq!(
            state.reply(b.owner, a.owner, true, 2),
            Err(PartyError::NoMatchingInvitation)
        );
        let Answer::Accepted(view) = state.reply(a.owner, b.owner, true, 3).unwrap() else {
            panic!("application accepted");
        };
        assert_eq!(view.id, solo.id);
        assert_eq!(view.roles, [22, 11]);
        assert_eq!(view.leader(), Some(22));
    }

    #[test]
    fn refusal_and_exact_expiry_consume_offer_without_membership() {
        let (mut state, a, b) = pair();
        state.invite(a.owner, b.owner, 0).unwrap();
        assert_eq!(
            state.reply(a.owner, b.owner, false, 1),
            Ok(Answer::Declined)
        );
        assert_eq!(
            state.reply(a.owner, b.owner, true, 2),
            Err(PartyError::NoMatchingInvitation)
        );
        state.invite(a.owner, b.owner, 10).unwrap();
        assert_eq!(
            state.reply(a.owner, b.owner, true, 60_010),
            Err(PartyError::Expired)
        );
        assert_eq!(
            state.reply(a.owner, b.owner, true, 60_011),
            Err(PartyError::NoMatchingInvitation)
        );
        assert_eq!(state.view(a.owner).unwrap(), None);
        assert_eq!(state.view(b.owner).unwrap(), None);
    }

    #[test]
    fn room_and_constraint_are_rechecked_before_acceptance() {
        let (mut state, a, mut b) = pair();
        state.invite(a.owner, b.owner, 10).unwrap();
        b.public_room = Some((38, 2));
        state.observe(b).unwrap();
        assert_eq!(
            state.reply(a.owner, b.owner, true, 11),
            Err(PartyError::NotPublicTogether)
        );
        b.public_room = Some((38, 0));
        state.observe(b).unwrap();
        state.invite(a.owner, b.owner, 12).unwrap();
        b.party_allowed = false;
        state.observe(b).unwrap();
        assert_eq!(
            state.reply(a.owner, b.owner, true, 13),
            Err(PartyError::Restricted)
        );
        assert_eq!(state.view(a.owner).unwrap(), None);
        assert_eq!(state.view(b.owner).unwrap(), None);
    }

    #[test]
    fn conflicting_offers_do_not_create_duplicate_membership() {
        let (mut state, a, b) = pair();
        state.invite(a.owner, b.owner, 0).unwrap();
        state.invite(b.owner, a.owner, 0).unwrap();
        let Answer::Accepted(view) = state.reply(a.owner, b.owner, true, 1).unwrap() else {
            panic!("first offer accepted");
        };
        assert_eq!(
            state.reply(b.owner, a.owner, true, 2),
            Err(PartyError::MembershipChanged)
        );
        assert_eq!(state.view(a.owner).unwrap(), Some(view.clone()));
        assert_eq!(state.view(b.owner).unwrap(), Some(view));
    }

    #[test]
    fn leadership_membership_change_invalidates_old_offer() {
        let (mut state, a, b) = pair();
        state.invite(a.owner, b.owner, 0).unwrap();
        let solo = state.create(a.owner).unwrap();
        assert_eq!(
            state.reply(a.owner, b.owner, true, 1),
            Err(PartyError::MembershipChanged)
        );
        assert_eq!(state.view(a.owner).unwrap(), Some(solo));
        assert_eq!(state.view(b.owner).unwrap(), None);
    }

    #[test]
    fn leader_self_leave_promotes_remaining_and_empty_party_is_removed() {
        let (mut state, a, b) = pair();
        let view = joined(&mut state, a.owner, b.owner);
        let left = state.leave(a.owner).unwrap();
        assert_eq!(left.previous_party, Some(view.id));
        let remaining = left.remaining.unwrap();
        assert_eq!(remaining.id, view.id);
        assert_eq!(remaining.roles, [22]);
        assert_eq!(remaining.leader(), Some(22));
        assert_eq!(state.view(a.owner).unwrap(), None);
        assert_eq!(state.view(b.owner).unwrap(), Some(remaining));
        assert_eq!(state.leave(a.owner).unwrap(), LeaveResult::default());
        let final_left = state.leave(b.owner).unwrap();
        assert_eq!(final_left.previous_party, Some(view.id));
        assert_eq!(final_left.remaining, None);
        assert!(state.parties.is_empty());
        assert_eq!(state.create(a.owner).unwrap().id, view.id + 1);
    }

    #[test]
    fn nonleader_leave_does_not_remove_leader() {
        let (mut state, a, b) = pair();
        let view = joined(&mut state, a.owner, b.owner);
        let left = state.leave(b.owner).unwrap();
        assert_eq!(left.previous_party, Some(view.id));
        let remaining = left.remaining.unwrap();
        assert_eq!(remaining.id, view.id);
        assert_eq!(remaining.roles, [11]);
        assert_eq!(state.view(a.owner).unwrap(), Some(remaining));
        assert_eq!(state.view(b.owner).unwrap(), None);
    }

    #[test]
    fn retirement_cancels_offers_and_old_generation_cannot_remove_replacement() {
        let (mut state, a, b) = pair();
        state.invite(a.owner, b.owner, 0).unwrap();
        assert_eq!(state.retire(a.owner), Some(LeaveResult::default()));
        assert_eq!(
            state.reply(a.owner, b.owner, true, 1),
            Err(PartyError::NoMatchingInvitation)
        );
        assert_eq!(state.observe(a), Err(PartyError::NotCurrent));
        let fresh = actor(101, 11, 2);
        state.observe(fresh).unwrap();
        let view = joined(&mut state, fresh.owner, b.owner);
        assert_eq!(state.retire(a.owner), None);
        assert_eq!(state.leave(a.owner), Err(PartyError::NotCurrent));
        assert_eq!(state.view(fresh.owner).unwrap(), Some(view.clone()));
        let newer = actor(101, 11, 3);
        let removed = state.observe(newer).unwrap().unwrap();
        assert_eq!(removed.previous_party, Some(view.id));
        assert_eq!(removed.remaining.unwrap().roles, [22]);
        assert_eq!(state.view(newer.owner).unwrap(), None);
        assert_eq!(state.view(b.owner).unwrap().unwrap().leader(), Some(22));
    }
}
