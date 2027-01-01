//! Server-owned ordinary-party membership; current owner bindings identify participants.
use crate::online_delivery::OwnerBinding;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub(crate) struct Party {
    pub id: u16,
    pub members: Vec<OwnerBinding>,
}
#[derive(Default)]
pub(crate) struct OrdinaryParties {
    parties: BTreeMap<u16, Party>,
    next_id: u16,
}
impl OrdinaryParties {
    pub(crate) fn party(&self, member: &OwnerBinding) -> Option<&Party> {
        self.parties
            .values()
            .find(|party| party.members.contains(member))
    }
    pub(crate) fn create(&mut self, owner: &OwnerBinding) -> Option<Party> {
        if self.party(owner).is_some() {
            return None;
        }
        let mut id = self.next_id;
        loop {
            id = id.checked_add(1)?;
            if id != 9999 && !self.parties.contains_key(&id) {
                break;
            }
        }
        self.next_id = id;
        let party = Party {
            id,
            members: vec![owner.clone()],
        };
        self.parties.insert(id, party.clone());
        Some(party)
    }
    pub(crate) fn may_join(
        &self,
        leader: &OwnerBinding,
        applicant: &OwnerBinding,
        expected: u16,
    ) -> bool {
        if leader.account == applicant.account || self.party(applicant).is_some() {
            return false;
        }
        match self.party(leader) {
            Some(party) => {
                party.id == expected
                    && party.members.first() == Some(leader)
                    && party.members.len() < 4
                    && !party
                        .members
                        .iter()
                        .any(|member| member.account == applicant.account)
            }
            None => expected == 0,
        }
    }
    pub(crate) fn join(
        &mut self,
        leader: &OwnerBinding,
        applicant: &OwnerBinding,
        expected: u16,
    ) -> Option<Party> {
        if !self.may_join(leader, applicant, expected) {
            return None;
        }
        let id = match self.party(leader) {
            Some(party) => party.id,
            None => self.create(leader)?.id,
        };
        let party = self.parties.get_mut(&id)?;
        party.members.push(applicant.clone());
        Some(party.clone())
    }
    // The first member owns selection, movement and settlement. Always
    // republish the complete N9 roster after reordering, never just vitals.
    pub(crate) fn manage(
        &mut self,
        owner: &OwnerBinding,
        op: u16,
        body: &[u8],
    ) -> Option<(Party, OwnerBinding)> {
        if !matches!(op, 14 | 121)
            || !(1..=4).contains(&body.len())
            || !(1..4).contains(&body[0])
            || body[1..].iter().any(|&b| b != 0)
        {
            return None;
        }
        let id = self.party(owner)?.id;
        let party = self.parties.get_mut(&id)?;
        if party.members.first() != Some(owner) {
            return None;
        }
        let slot = usize::from(body[0]);
        let target = party.members.get(slot)?.clone();
        if op == 121 {
            party.members.swap(0, slot);
        } else {
            party.members.remove(slot);
        }
        Some((party.clone(), target))
    }

    pub(crate) fn leave(&mut self, member: &OwnerBinding) -> Option<Party> {
        let id = self.party(member)?.id;
        let party = self.parties.get_mut(&id)?;
        party.members.retain(|current| current != member);
        let updated = party.clone();
        if updated.members.is_empty() {
            self.parties.remove(&id);
        }
        Some(updated)
    }
    pub(crate) fn retain_current(
        &mut self,
        mut current: impl FnMut(&OwnerBinding) -> bool,
    ) -> Vec<Party> {
        let mut changed = Vec::new();
        self.parties.retain(|_, party| {
            let before = party.members.len();
            party.members.retain(&mut current);
            if party.members.len() != before {
                changed.push(party.clone());
            }
            !party.members.is_empty()
        });
        changed
    }
}
pub(crate) fn solo_view(group: u8, channel: u8, previous: u16) -> Vec<u8> {
    let mut body = vec![1, 0];
    body.extend(9999u16.to_le_bytes());
    body.extend(previous.to_le_bytes());
    body.extend([group, channel, 0, 3, 0]);
    body
}
pub(crate) fn view(
    party: &Party,
    group: u8,
    channel: u8,
    fatigue: &[(u16, u16)],
) -> Option<Vec<u8>> {
    view_with_refresh(party, group, channel, fatigue, false)
}

pub(crate) fn view_with_refresh(
    party: &Party,
    group: u8,
    channel: u8,
    fatigue: &[(u16, u16)],
    refresh: bool,
) -> Option<Vec<u8>> {
    if party.members.is_empty() || party.members.len() > 4 || fatigue.len() != party.members.len() {
        return None;
    }
    let mut body = vec![1, 0];
    body.extend(party.id.to_le_bytes());
    body.extend(party.id.to_le_bytes());
    body.extend([group, channel, 0, u8::from(refresh), 0, 0, 1, 1, 4]);
    body.extend([0; 24]);
    if !refresh {
        body.push(party.members.len() as u8);
        for (index, member) in party.members.iter().enumerate() {
            body.push(index as u8);
            body.extend(member.character.to_le_bytes());
            body.extend([0; 10]);
        }
        body.extend([0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    }
    body.extend((fatigue.len() as u32).to_le_bytes());
    for &(used, limit) in fatigue {
        body.extend(used.to_le_bytes());
        body.extend(limit.to_le_bytes());
    }
    body.push(0);
    Some(body)
}
