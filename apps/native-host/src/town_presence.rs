//! Derived public-town view; game command gate serializes membership changes.
//! OwnerBinding is the transport generation authority, not this display cache.
use crate::{
    entry_actor::{ActorContext, detailed_actor, scene_actor},
    online_delivery::{OwnerBinding, PeerEndpoint},
    ordinary_party::{self, OrdinaryParties, Party},
    store::{NativeMysqlStore, StoreError},
};
use dof100_wire::MessageKey;
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    sync::Arc,
};

#[derive(Clone)]
pub(crate) struct Member {
    pub binding: OwnerBinding,
    pub endpoint: Arc<PeerEndpoint>,
    pub town: u32,
    pub area: u32,
    pub x: i32,
    pub y: i32,
    pub dir: u8,
    pub guild: (u32, u32),
    pub door_sent: i64,
}
impl Member {
    fn public(&self) -> bool {
        // The only supported native hall is the sole-founder scoped visit.
        // It is private: never let same Town8/area0 alone publish a peer of
        // another guild, or enable public chat/trade/profile visibility.
        !(self.town == 38 && self.area == 1 || self.town == 8 && self.area == 0)
    }
    fn current(&self) -> bool {
        matches!(self.endpoint.binding(), Ok(Some(binding)) if binding == self.binding)
    }
    fn shares(&self, other: &Self) -> bool {
        self.binding.character != other.binding.character
            && self.public()
            && other.public()
            && self.town == other.town
            && self.area == other.area
    }
    fn send(&self, opcode: u16, body: &[u8]) -> io::Result<()> {
        self.endpoint
            .writer
            .write_packet(MessageKey { class: 0, opcode }, body, false)
    }
}

/// Public source stall notice only: never a service, fee or private
/// profession record. Zero fee is the only supported self-owned scope.
#[derive(Clone, Copy)]
pub(crate) struct ExpertShop {
    pub kind: u8,
    pub grade: u8,
    pub town: u32,
    pub area: u32,
    pub x: u16,
    pub y: u16,
}
impl ExpertShop {
    pub(crate) fn notice(self, actor: u16) -> Vec<u8> {
        let mut body = vec![self.kind];
        body.extend(actor.to_le_bytes());
        body.extend(1u32.to_le_bytes());
        body.push(self.grade);
        body.extend(self.town.to_le_bytes());
        body.extend(self.area.to_le_bytes());
        body.extend(self.x.to_le_bytes());
        body.extend(self.y.to_le_bytes());
        body.extend(0u32.to_le_bytes());
        body.push(0);
        if self.kind == 3 {
            body.push(0);
        }
        body
    }
}
// A generation alone is scoped to its originating endpoint. Two distinct
// endpoints can hold otherwise equal binding values, so retain both proofs.
struct ExpertOwner<B, E> {
    binding: B,
    endpoint: Arc<E>,
}
impl<B: PartialEq, E> ExpertOwner<B, E> {
    fn same_endpoint(&self, endpoint: &Arc<E>) -> bool {
        Arc::ptr_eq(&self.endpoint, endpoint)
    }
    fn matches(&self, binding: &B, endpoint: &Arc<E>) -> bool {
        &self.binding == binding && self.same_endpoint(endpoint)
    }
}
struct ExpertStall {
    owner: ExpertOwner<OwnerBinding, PeerEndpoint>,
    shop: ExpertShop,
}
impl ExpertStall {
    fn current_for(&self, member: &Member) -> bool {
        member.current()
            && self.owner.matches(&member.binding, &member.endpoint)
            && member.town == self.shop.town
            && member.area == self.shop.area
    }
}
#[cfg(test)]
#[test]
fn expert_stall_endpoint_identity_is_not_reusable() {
    // No transport or external state: even otherwise equivalent generation
    // values cannot make a newly allocated endpoint the original owner.
    let old = Arc::new(42u8);
    let replacement = Arc::new(42u8);
    let original = ExpertOwner {
        binding: (7u16, 1u64),
        endpoint: old.clone(),
    };
    let new = ExpertOwner {
        binding: (7u16, 1u64),
        endpoint: replacement.clone(),
    };
    assert!(original.matches(&(7, 1), &old));
    assert!(!original.matches(&(7, 1), &replacement));
    assert!(!original.matches(&(7, 2), &old));
    // A delayed cleanup of the old endpoint has no authority over the new.
    assert!(!new.same_endpoint(&old));
    assert!(new.matches(&(7, 1), &replacement));
}

fn ordinary_party_create(body: &[u8], growth: bool) -> bool {
    // LocalPartyCreatePackets.Read: a preset title omits the length block.
    // For ordinary town parties the selected title and default difficulty
    // vary independently. The client can retain a mode after clearing the
    // semi-raid type. Never use these selectors as a dungeon admission.
    let [
        kind,
        title,
        4,
        0,
        0,
        0,
        0,
        difficulty,
        0,
        0,
        0,
        0,
        mode,
        0,
        options,
    ] = body
    else {
        return false;
    };
    *kind <= 1
        && *options <= 7
        && ((*title == 1 && *difficulty == 0 && *mode == 0)
            || (growth && (1..=5).contains(title) && *difficulty <= 5 && *mode <= 2))
}

#[derive(Default)]
pub(crate) struct TownPresence {
    members: BTreeMap<u32, Member>,
    expert_stalls: BTreeMap<u32, ExpertStall>,
    views: BTreeMap<u32, View>,
    invitations: BTreeMap<u16, Invitation>,
    parties: OrdinaryParties,
    party_peers: BTreeMap<u32, Member>,
}
struct Invitation {
    from_peer: u32,
    to_peer: u32,
    from: Member,
    to: Member,
    expires: i64,
    application: bool,
    party_id: u16,
}
pub(crate) struct PartyInvitationCommand<'a> {
    pub peer: u32,
    pub selected: Option<&'a crate::store::CharacterRecord>,
    pub endpoint: &'a Arc<PeerEndpoint>,
    pub opcode: u16,
    pub body: &'a [u8],
    pub now: i64,
    pub tick: i64,
}
#[derive(Clone)]
struct View {
    town: u32,
    area: u32,
    owner: OwnerBinding,
    peers: BTreeSet<u16>,
}
fn actors(
    store: &NativeMysqlStore,
    member: &Member,
    now: i64,
    tick: i64,
) -> Result<[Vec<u8>; 2], StoreError> {
    let snapshot = store.account_snapshot(&member.binding.account)?;
    let raw = snapshot
        .characters
        .iter()
        .find(|r| r.id == member.binding.character)
        .ok_or(StoreError::InvalidRecord)?;
    crate::town_entry::validate_ordinary_entry_character_with_switch(raw)?;
    let mut row = raw.clone();
    let mut state = row.state()?;
    if state
        .get("equipment")
        .is_none_or(serde_json::Value::is_null)
    {
        state["equipment"] = serde_json::json!([]);
        row.state_json = state.to_string();
    }
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(&snapshot, now)?;
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    let facts = ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(now),
        speech_standing: crate::social_state::standing(
            &snapshot.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: member.guild.0,
        guild_group: member.guild.1,
    };
    let mut summary = scene_actor(&row, &facts, now)?;
    let (action, kind) = member
        .endpoint
        .beast_appearance(&member.binding, &row, now)?;
    summary[136] = action;
    summary[137] = kind;
    let mut details = detailed_actor(&row, &facts, true, now)?;
    let craft = crate::craft::NativeCraftView::read(&row.state()?)?;
    craft.project_packet(0, 2, &mut summary)?;
    craft.project_packet(0, 2, &mut details)?;
    member.endpoint.note_rest_profile(&member.binding, tick)?;
    Ok([summary, details])
}
fn area_users(owner: &Member, peers: &[&Member]) -> io::Result<Vec<u8>> {
    let mut body = owner.town.to_le_bytes().to_vec();
    body.push(owner.area as u8);
    body.extend(
        u16::try_from(peers.len() + 1)
            .map_err(io::Error::other)?
            .to_le_bytes(),
    );
    for member in std::iter::once(owner).chain(peers.iter().copied()) {
        body.extend(member.binding.character.to_le_bytes());
        body.extend((member.x as u16).to_le_bytes());
        body.extend((member.y as u16).to_le_bytes());
        body.extend([member.dir, 0, 1]);
    }
    Ok(body)
}
impl TownPresence {
    /// Refresh only the committed game-guild scene of this same current town
    /// owner. The ordinary actor projection retains all other visible fields.
    pub(crate) fn guild_actor_summary(
        &mut self,
        store: &NativeMysqlStore,
        binding: &OwnerBinding,
        identity: (u32, u32),
        now: i64,
        tick: i64,
    ) -> Result<Option<Vec<u8>>, StoreError> {
        let Some(member) = self
            .members
            .values_mut()
            .find(|member| &member.binding == binding && member.current())
        else {
            return Ok(None);
        };
        member.guild = identity;
        for peer in self.party_peers.values_mut() {
            if &peer.binding == binding && peer.current() {
                peer.guild = identity;
            }
        }
        let [summary, _] = actors(store, member, now, tick)?;
        Ok(Some(summary))
    }
    /// A visiting profile may name only a current subject actually
    /// published in this viewer's public town view. Account identity and
    /// generation are server-owned, never supplied in the request.
    pub(crate) fn public_subject(
        &self,
        viewer_peer: u32,
        viewer: &OwnerBinding,
        character: u16,
    ) -> Option<(u32, OwnerBinding)> {
        let source = self.members.get(&viewer_peer)?;
        let view = self.views.get(&viewer_peer)?;
        if source.binding != *viewer
            || !source.current()
            || view.owner != *viewer
            || view.town != source.town
            || view.area != source.area
            || !view.peers.contains(&character)
        {
            return None;
        }
        let mut subjects = self.members.iter().filter(|(_, target)| {
            target.binding.character == character
                && target.binding.account != viewer.account
                && target.current()
                && source.shares(target)
        });
        let (&peer, target) = subjects.next()?;
        if subjects.next().is_some() {
            return None;
        }
        Some((peer, target.binding.clone()))
    }

    // Source permits a current ordinary party member to inspect public adventure
    // information even when they stand in different public towns/areas.
    // Keep the existing published-town privacy boundary: no private Seria rooms,
    // stale actor views, dungeon sessions or party membership supplied by a client.
    pub(crate) fn party_public_subject(
        &self,
        viewer_peer: u32,
        viewer: &OwnerBinding,
        character: u16,
    ) -> Option<(u32, OwnerBinding)> {
        let current_public_member = |peer: &u32, member: &Member| {
            member.public()
                && member.current()
                && self.views.get(peer).is_some_and(|view| {
                    view.owner == member.binding
                        && view.town == member.town
                        && view.area == member.area
                })
                && self.party_peers.get(peer).is_some_and(|published| {
                    published.binding == member.binding && published.current()
                })
        };
        let source = self.members.get(&viewer_peer)?;
        if source.binding != *viewer || !current_public_member(&viewer_peer, source) {
            return None;
        }
        let party = self.current_party(viewer)?;
        let mut targets = self.members.iter().filter(|(peer, target)| {
            target.binding.character == character
                && target.binding.character != viewer.character
                && target.binding.account != viewer.account
                && !source.shares(target)
                && current_public_member(peer, target)
                && party.members.contains(&target.binding)
                && self
                    .current_party(&target.binding)
                    .is_some_and(|other| other.id == party.id)
        });
        let (&peer, target) = targets.next()?;
        if targets.next().is_some() {
            return None;
        }
        Some((peer, target.binding.clone()))
    }

    pub(crate) fn expert_owner_current(
        &self,
        peer: u32,
        endpoint: &Arc<PeerEndpoint>,
        binding: &OwnerBinding,
        town: u32,
        area: u32,
    ) -> bool {
        self.members.get(&peer).is_some_and(|member| {
            member.current()
                && &member.binding == binding
                && Arc::ptr_eq(&member.endpoint, endpoint)
                && member.town == town
                && member.area == area
        })
    }

    pub(crate) fn expert_current_shop(
        &self,
        peer: u32,
        endpoint: &Arc<PeerEndpoint>,
        binding: &OwnerBinding,
    ) -> Option<ExpertShop> {
        let member = self.members.get(&peer)?;
        let stall = self.expert_stalls.get(&peer)?;
        (stall.owner.matches(binding, endpoint) && stall.current_for(member)).then_some(stall.shop)
    }

    pub(crate) fn expert_open(
        &mut self,
        peer: u32,
        endpoint: &Arc<PeerEndpoint>,
        binding: &OwnerBinding,
        shop: ExpertShop,
    ) -> io::Result<u32> {
        if !self.expert_owner_current(peer, endpoint, binding, shop.town, shop.area) {
            return Err(io::Error::other("expert stall owner changed"));
        }
        self.expert_stalls.insert(
            peer,
            ExpertStall {
                owner: ExpertOwner {
                    binding: binding.clone(),
                    endpoint: Arc::clone(endpoint),
                },
                shop,
            },
        );
        self.expert_broadcast(
            peer,
            endpoint,
            binding,
            525,
            &shop.notice(binding.character),
        )
    }

    pub(crate) fn expert_remove(
        &mut self,
        peer: u32,
        endpoint: &Arc<PeerEndpoint>,
        binding: &OwnerBinding,
    ) -> bool {
        if self.expert_current_shop(peer, endpoint, binding).is_none() {
            return false;
        }
        self.expert_stalls.remove(&peer);
        true
    }

    pub(crate) fn expert_broadcast(
        &self,
        peer: u32,
        endpoint: &Arc<PeerEndpoint>,
        binding: &OwnerBinding,
        opcode: u16,
        body: &[u8],
    ) -> io::Result<u32> {
        let Some(origin) = self
            .members
            .get(&peer)
            .filter(|m| m.current() && &m.binding == binding && Arc::ptr_eq(&m.endpoint, endpoint))
        else {
            return Ok(0);
        };
        let mut failures = 0;
        for (&target_peer, target) in &self.members {
            if !target.current() || !origin.shares(target) {
                continue;
            }
            // Only an actually published same-town actor may acquire a
            // public stall notice. New views receive it during actor replay.
            if !self.views.get(&target_peer).is_some_and(|view| {
                view.owner == target.binding
                    && view.town == target.town
                    && view.area == target.area
                    && view.peers.contains(&binding.character)
            }) {
                continue;
            }
            if let Err(error) = target.send(opcode, body) {
                if target.endpoint.writer.retired() {
                    failures += 1;
                } else {
                    return Err(error);
                }
            }
        }
        Ok(failures)
    }

    fn prune_expert_stalls(&mut self) {
        self.expert_stalls.retain(|peer, stall| {
            self.members
                .get(peer)
                .is_some_and(|member| stall.current_for(member))
        });
    }

    pub(crate) fn current_town_binding(&self, binding: &OwnerBinding) -> bool {
        self.members
            .values()
            .any(|member| &member.binding == binding && member.current())
    }

    pub(crate) fn nearby_chat_bindings(&self, binding: &OwnerBinding) -> Vec<OwnerBinding> {
        let Some(origin) = self
            .members
            .values()
            .find(|member| &member.binding == binding && member.current())
        else {
            return Vec::new();
        };
        self.members
            .values()
            .filter(|member| origin.shares(member) && member.current())
            .map(|member| member.binding.clone())
            .collect()
    }
    pub(crate) fn current_party(&self, binding: &OwnerBinding) -> Option<&Party> {
        self.parties.party(binding).filter(|_| {
            self.party_peers
                .values()
                .any(|peer| &peer.binding == binding && peer.current())
        })
    }
    /// Ordinary party realtime is a requester-only projection of current
    /// authoritative bindings. The source duplicates the requester's current
    /// town position for each visible member; no request data is trusted.
    pub(crate) fn party_realtime(
        &self,
        binding: &OwnerBinding,
        peer: u32,
        endpoint: &Arc<PeerEndpoint>,
    ) -> Option<Vec<u8>> {
        let source = self.members.get(&peer).filter(|member| {
            member.binding == *binding
                && member.current()
                && Arc::ptr_eq(&member.endpoint, endpoint)
        })?;
        let Some(party) = self.current_party(binding) else {
            return Some(vec![0; 8]);
        };
        let members = party
            .members
            .iter()
            .filter(|member| {
                self.members
                    .values()
                    .any(|peer| peer.binding == **member && peer.current())
                    && self
                        .party_peers
                        .values()
                        .any(|peer| peer.binding == **member && peer.current())
            })
            .collect::<Vec<_>>();
        let mut body = Vec::with_capacity(8 + members.len() * 12);
        body.extend(u32::from(party.id).to_le_bytes());
        body.extend((members.len() as u32).to_le_bytes());
        for member in members {
            body.extend(u32::from(member.character).to_le_bytes());
            body.extend(source.x.to_le_bytes());
            body.extend(source.y.to_le_bytes());
        }
        Some(body)
    }

    pub(crate) fn party_chat_bindings(&self, binding: &OwnerBinding) -> Vec<OwnerBinding> {
        let Some(party) = self.current_party(binding) else {
            return Vec::new();
        };
        party
            .members
            .iter()
            .filter(|member| {
                *member != binding
                    && self
                        .party_peers
                        .values()
                        .any(|peer| &peer.binding == *member && peer.current())
            })
            .cloned()
            .collect()
    }
    pub(crate) fn has_multiple_current(&self, binding: &OwnerBinding) -> bool {
        self.current_party(binding).is_some_and(|party| {
            party
                .members
                .iter()
                .filter(|member| {
                    self.party_peers
                        .values()
                        .any(|peer| &peer.binding == *member && peer.current())
                })
                .count()
                > 1
        })
    }
    fn party_view(&self, store: &NativeMysqlStore, party: &Party, now: i64) -> io::Result<Vec<u8>> {
        self.party_view_with_refresh(store, party, now, false)
    }
    fn party_view_with_refresh(
        &self,
        store: &NativeMysqlStore,
        party: &Party,
        now: i64,
        refresh: bool,
    ) -> io::Result<Vec<u8>> {
        let mut fatigue = Vec::new();
        for member in &party.members {
            let row = store
                .characters(&member.account)
                .map_err(io::Error::other)?
                .into_iter()
                .find(|row| row.id == member.character)
                .ok_or_else(|| io::Error::other("ordinary party character missing"))?;
            let state = row.state().map_err(io::Error::other)?;
            let state =
                crate::daily_fatigue::normalize_fatigue(&state, now).map_err(io::Error::other)?;
            let limit = state
                .get("fatigue_limit")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or(156)
                .clamp(1, i64::from(u16::MAX));
            let left = state
                .get("fatigue")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or(limit)
                .clamp(0, limit);
            fatigue.push(((limit - left) as u16, limit as u16));
        }
        if refresh {
            ordinary_party::view_with_refresh(party, 99, 14, &fatigue, true)
        } else {
            ordinary_party::view(party, 99, 14, &fatigue)
        }
        .ok_or_else(|| io::Error::other("invalid ordinary party view"))
    }
    fn publish_party(&self, store: &NativeMysqlStore, party: &Party, now: i64) -> io::Result<u32> {
        if party.members.is_empty() {
            return Ok(0);
        }
        let view = self.party_view(store, party, now)?;
        let mut failed = 0;
        for member in &party.members {
            let Some(peer) = self
                .party_peers
                .values()
                .find(|p| p.binding == *member && p.current())
            else {
                continue;
            };
            if let Err(error) = peer.send(9, &view) {
                if peer.endpoint.writer.retired() {
                    failed += 1;
                } else {
                    return Err(error);
                }
            }
        }
        Ok(failed)
    }
    pub(crate) fn prune_parties(&mut self, store: &NativeMysqlStore, now: i64) -> io::Result<u32> {
        self.party_peers.retain(|_, peer| peer.current());
        let peers = &self.party_peers;
        let changed = self
            .parties
            .retain_current(|binding| peers.values().any(|peer| &peer.binding == binding));
        let mut failed = 0;
        for party in changed {
            failed += self.publish_party(store, &party, now)?;
        }
        Ok(failed)
    }
    pub(crate) fn party_command(
        &mut self,
        store: &NativeMysqlStore,
        command: PartyInvitationCommand<'_>,
    ) -> io::Result<u32> {
        let PartyInvitationCommand {
            peer,
            selected,
            endpoint,
            opcode,
            body,
            now,
            ..
        } = command;
        let writer = &endpoint.writer;
        let ack = |bytes: &[u8]| writer.write_packet(MessageKey { class: 1, opcode }, bytes, false);
        let Some(binding) = endpoint.binding().map_err(io::Error::other)? else {
            if opcode != 105 {
                ack(&[0, 20, 0])?;
            }
            return Ok(0);
        };
        if !selected
            .is_some_and(|row| row.id == binding.character && row.account_id == binding.account)
        {
            if opcode != 105 {
                ack(&[0, 20, 0])?;
            }
            return Ok(0);
        }
        match opcode {
            105 => {
                let packet = if let Some(party) = self.current_party(&binding) {
                    self.party_view(store, party, now / 1000)?
                } else {
                    ordinary_party::solo_view(99, 14, 0)
                };
                writer.write_packet(
                    MessageKey {
                        class: 0,
                        opcode: 9,
                    },
                    &packet,
                    false,
                )?;
                Ok(0)
            }
            12 => {
                let Some(member) = self
                    .members
                    .get(&peer)
                    .filter(|m| {
                        m.current() && m.binding == binding && Arc::ptr_eq(&m.endpoint, endpoint)
                    })
                    .cloned()
                else {
                    ack(&[0, 20, 0])?;
                    return Ok(0);
                };
                if !ordinary_party_create(body, crate::campaign86::k_profile()) {
                    ack(&[0, 20, 0])?;
                    return Ok(0);
                }
                let Some(party) = self.parties.create(&binding) else {
                    ack(&[0, 20, 0])?;
                    return Ok(0);
                };
                self.party_peers.insert(peer, member);
                ack(&[1])?;
                self.publish_party(store, &party, now / 1000)
            }
            14 | 121 => {
                // Only permit this while all participants are in town and
                // bound to their current connection, never on an active run.
                let current = self.current_party(&binding).is_some_and(|p| {
                    p.members.iter().all(|b| {
                        self.members
                            .values()
                            .any(|m| m.binding == *b && m.current())
                    })
                });
                if !current {
                    ack(&[0, 19, 0])?;
                    return Ok(0);
                }
                let Some((party, target)) = self.parties.manage(&binding, opcode, body) else {
                    ack(&[0, 19, 0])?;
                    return Ok(0);
                };
                self.invitations.retain(|_, inv| {
                    ![&inv.from.binding, &inv.to.binding]
                        .iter()
                        .any(|b| **b == target || party.members.contains(b))
                });
                let mut failures = 0;
                if opcode == 14 {
                    let removed = self
                        .party_peers
                        .values()
                        .find(|p| p.binding == target)
                        .cloned();
                    self.party_peers.retain(|_, p| p.binding != target);
                    if let Some(p) = removed
                        && p.current()
                        && p.send(10, &[body[0], 0])
                            .and_then(|_| p.send(9, &ordinary_party::solo_view(99, 14, party.id)))
                            .is_err()
                    {
                        p.endpoint.retire();
                        failures += 1;
                    }
                    if ack(&[1]).is_err() {
                        endpoint.retire();
                        failures += 1;
                    }
                }
                Ok(failures + self.publish_party(store, &party, now / 1000)?)
            }
            13 => {
                if body.len() != 4 {
                    ack(&[0, 20, 0])?;
                    return Ok(0);
                }
                let Some(party) = self.parties.leave(&binding) else {
                    ack(&[1])?;
                    return Ok(0);
                };
                self.party_peers.remove(&peer);
                self.invitations.retain(|_, invite| {
                    invite.from.binding != binding && invite.to.binding != binding
                });
                ack(&[1])?;
                writer.write_packet(
                    MessageKey {
                        class: 0,
                        opcode: 9,
                    },
                    &ordinary_party::solo_view(99, 14, party.id),
                    false,
                )?;
                self.publish_party(store, &party, now / 1000)
            }
            _ => Ok(0),
        }
    }
    /// Ordinary-town invitations/applications are tied to current role bindings.
    /// The command gate surrounds all membership lookup and publication.
    pub(crate) fn party_invitation(
        &mut self,
        store: &NativeMysqlStore,
        command: PartyInvitationCommand<'_>,
    ) -> io::Result<u32> {
        let PartyInvitationCommand {
            peer,
            selected,
            endpoint,
            opcode,
            body,
            now,
            tick,
        } = command;
        let writer = &endpoint.writer;
        let kind = body.get(2).copied().unwrap_or(0);
        let ack = |bytes: &[u8]| writer.write_packet(MessageKey { class: 1, opcode }, bytes, false);
        let deny = || {
            if opcode == 10 {
                ack(&[0, 18, 0, kind])
            } else {
                ack(&[0, 21, 0, kind])
            }
        };
        let Some(binding) = endpoint.binding().map_err(io::Error::other)? else {
            deny()?;
            return Ok(0);
        };
        let Some(row) =
            selected.filter(|row| row.id == binding.character && row.account_id == binding.account)
        else {
            deny()?;
            return Ok(0);
        };
        let from = self
            .members
            .get(&peer)
            .filter(|m| m.current() && m.binding == binding && Arc::ptr_eq(&m.endpoint, endpoint))
            .cloned();
        if opcode == 10 {
            let Some(from) = from else {
                deny()?;
                return Ok(0);
            };
            if body.len() != 13
                || !matches!(kind, 0 | 15)
                || body[9..] != [0; 4]
                || (kind == 15 && body[3..] != [0; 10])
            {
                deny()?;
                return Ok(0);
            }
            let target = u16::from_le_bytes([body[0], body[1]]);
            if kind == 15 {
                let Some(to) = self
                    .members
                    .values()
                    .find(|m| m.binding.character == target && m.current())
                else {
                    deny()?;
                    return Ok(0);
                };
                let target_party = self.current_party(&to.binding);
                let same_party = self
                    .current_party(&from.binding)
                    .filter(|party| target_party.is_some_and(|other| other.id == party.id));
                if (!from.shares(to) && same_party.is_none())
                    || target_party.is_some_and(|party| party.id == u16::MAX)
                {
                    deny()?;
                    return Ok(0);
                }
                // Only the local ordinary N9 refresh is supported. Never
                // emit or restore any network endpoint or special party host.
                if let Some(party) = same_party {
                    let view = self.party_view_with_refresh(store, party, now / 1000, true)?;
                    from.send(9, &view)?;
                }
                let mut packet = target.to_le_bytes().to_vec();
                packet.extend([15, 0, 0, 0, 0]);
                packet.extend(target_party.map_or(u16::MAX, |p| p.id).to_le_bytes());
                from.send(7, &packet)?;
                ack(&[1])?;
                return Ok(0);
            }
            let Some((&to_peer, to)) = self
                .members
                .iter()
                .find(|(_, m)| m.binding.character == target && m.current() && from.shares(m))
            else {
                deny()?;
                return Ok(0);
            };
            let mut to = to.clone();
            let mut to_peer = to_peer;
            if from.binding.account == to.binding.account {
                deny()?;
                return Ok(0);
            }
            let application = self.parties.party(&from.binding).is_none()
                && self.parties.party(&to.binding).is_some();
            if application {
                let leader = self
                    .parties
                    .party(&to.binding)
                    .and_then(|party| party.members.first())
                    .cloned();
                let Some(leader) = leader else {
                    deny()?;
                    return Ok(0);
                };
                let Some((&leader_peer, leader_member)) = self
                    .members
                    .iter()
                    .find(|(_, m)| m.binding == leader && m.current() && from.shares(m))
                else {
                    deny()?;
                    return Ok(0);
                };
                to_peer = leader_peer;
                to = leader_member.clone();
            } else if self.parties.party(&to.binding).is_some() {
                deny()?;
                return Ok(0);
            }
            let (leader, applicant) = if application {
                (&to.binding, &from.binding)
            } else {
                (&from.binding, &to.binding)
            };
            let party_id = self.parties.party(leader).map_or(0, |party| party.id);
            if !self.parties.may_join(leader, applicant, party_id) {
                deny()?;
                return Ok(0);
            }
            let target = to.binding.character;
            self.invitations.retain(|_, invite| {
                invite.expires > now && invite.from.current() && invite.to.current()
            });
            if self.invitations.get(&target).is_some_and(|invite| {
                !Arc::ptr_eq(&invite.from.endpoint, &from.endpoint)
                    || invite.from.binding != from.binding
            }) {
                deny()?;
                return Ok(0);
            }
            self.invitations.insert(
                target,
                Invitation {
                    from_peer: peer,
                    to_peer,
                    from: from.clone(),
                    to: to.clone(),
                    expires: now.saturating_add(60_000),
                    application,
                    party_id,
                },
            );
            // Existing C4 admission allows ordinary characters only. Do not
            // manufacture an invitation for a scene actor we cannot encode.
            if !self.views.get(&to_peer).is_some_and(|view| {
                view.owner == to.binding && view.peers.contains(&from.binding.character)
            }) {
                let packets = actors(store, &from, now / 1000, tick).map_err(io::Error::other)?;
                for packet in packets {
                    if let Err(error) = to.send(2, &packet) {
                        if to.endpoint.writer.retired() {
                            ack(&[1])?;
                            return Ok(1);
                        }
                        return Err(error);
                    }
                }
                if let Some(view) = self.views.get_mut(&to_peer) {
                    view.peers.insert(from.binding.character);
                }
            }
            let state = row.state().map_err(io::Error::other)?;
            let normalized = crate::daily_fatigue::normalize_fatigue(&state, now / 1000)
                .map_err(io::Error::other)?;
            let limit = state
                .get("fatigue_limit")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or(156)
                .max(0);
            let remaining = normalized
                .get("fatigue")
                .and_then(serde_json::Value::as_i64)
                .map_or(156, |n| n.clamp(0, limit))
                .clamp(0, i64::from(u16::MAX)) as u16;
            let mut packet = row.id.to_le_bytes().to_vec();
            packet.extend([0; 5]);
            packet.extend(remaining.to_le_bytes());
            packet.extend(100u16.to_le_bytes());
            packet.extend((row.level as u16).to_le_bytes());
            packet.extend([0; 4]);
            let failed = if let Err(error) = to.send(7, &packet) {
                if !to.endpoint.writer.retired() {
                    return Err(error);
                }
                1
            } else {
                0
            };
            ack(&[1])?;
            return Ok(failed);
        }
        if !matches!(body.len(), 7 | 9)
            || kind != 0
            || u32::from_le_bytes(body[3..7].try_into().unwrap()) > 255
        {
            deny()?;
            return Ok(0);
        }
        let Some(invite) = self.invitations.get(&row.id) else {
            deny()?;
            return Ok(0);
        };
        if invite.to.binding != binding
            || !Arc::ptr_eq(&invite.to.endpoint, endpoint)
            || invite.from.binding.character != u16::from_le_bytes([body[0], body[1]])
        {
            deny()?;
            return Ok(0);
        }
        let invite = self.invitations.remove(&row.id).unwrap();
        let Some(from) = from else {
            deny()?;
            return Ok(0);
        };
        let origin = self.members.values().find(|m| {
            m.binding == invite.from.binding
                && Arc::ptr_eq(&m.endpoint, &invite.from.endpoint)
                && m.current()
        });
        let Some(origin) = origin
            .filter(|m| from.shares(m) && invite.expires > now)
            .cloned()
        else {
            deny()?;
            return Ok(0);
        };
        let choice = if body.len() == 7 {
            u32::from_le_bytes(body[3..7].try_into().unwrap())
        } else {
            u32::from(u16::from_le_bytes([body[7], body[8]])).max(1)
        };
        if choice == 0 {
            let (leader, applicant) = if invite.application {
                (&from.binding, &origin.binding)
            } else {
                (&origin.binding, &from.binding)
            };
            let Some(party) = self.parties.join(leader, applicant, invite.party_id) else {
                deny()?;
                return Ok(0);
            };
            self.party_peers.insert(invite.from_peer, origin.clone());
            self.party_peers.insert(invite.to_peer, from.clone());
            ack(&[1, body[0], body[1], 0])?;
            return self.publish_party(store, &party, now / 1000);
        }
        ack(&[1, body[0], body[1], 0])?;
        let mut packet = row.id.to_le_bytes().to_vec();
        packet.push(0);
        packet.extend(choice.to_le_bytes());
        if let Err(error) = origin.send(8, &packet) {
            if origin.endpoint.writer.retired() {
                return Ok(1);
            }
            return Err(error);
        }
        Ok(0)
    }

    pub(crate) fn retain_online(&mut self, online: &BTreeMap<u16, u32>) {
        self.invitations.retain(|_, invite| {
            invite.from.current()
                && invite.to.current()
                && online.get(&invite.from.binding.character) == Some(&invite.from_peer)
                && online.get(&invite.to.binding.character) == Some(&invite.to_peer)
        });
        self.members
            .retain(|id, m| m.current() && online.get(&m.binding.character) == Some(id));
        self.prune_expert_stalls();
        // Views are disposable, owner-bound projections. Keep the still-current
        // owner's peer history for the next differential scene refresh, but do
        // not retain a view belonging to a departed or replaced owner.
        self.views.retain(|id, view| {
            self.members
                .get(id)
                .is_some_and(|member| member.binding == view.owner)
        });
        self.party_peers
            .retain(|id, m| m.current() && online.get(&m.binding.character) == Some(id));
    }

    /// Only viewers which the source actor was independently published to
    /// may receive its face playback; no cross-town or private-room fanout.
    pub(crate) fn emote(&self, source: u32, body: &[u8]) -> io::Result<u32> {
        let Some(member) = self.members.get(&source).filter(|m| m.current()) else {
            return Ok(0);
        };
        let mut failures = 0;
        for (id, target) in &self.members {
            if !target.current()
                || !member.shares(target)
                || !self.views.get(id).is_some_and(|v| {
                    v.owner == target.binding && v.peers.contains(&member.binding.character)
                })
            {
                continue;
            }
            if let Err(error) = target.send(1523, body) {
                if target.endpoint.writer.retired() {
                    failures += 1;
                } else {
                    return Err(error);
                }
            }
        }
        Ok(failures)
    }
    /// The current actor's effect is visible only to current-generation
    /// peers whose published public scene contains that actor.
    pub(crate) fn town_effect(&self, source: u32, body: &[u8]) -> io::Result<u32> {
        let Some(member) = self.members.get(&source).filter(|m| m.current()) else {
            return Ok(0);
        };
        let mut failures = 0;
        for (id, target) in &self.members {
            if !target.current()
                || !member.shares(target)
                || !self.views.get(id).is_some_and(|v| {
                    v.owner == target.binding && v.peers.contains(&member.binding.character)
                })
            {
                continue;
            }
            if let Err(error) = target.send(219, body) {
                if target.endpoint.writer.retired() {
                    failures += 1;
                } else {
                    return Err(error);
                }
            }
        }
        Ok(failures)
    }
    /// Refresh both actor views only for peers which already know this
    /// current role in the same public town. No area/member reload.
    pub(crate) fn refresh_actor(
        &self,
        store: &NativeMysqlStore,
        source: u32,
        time: (i64, i64),
    ) -> io::Result<u32> {
        let Some(member) = self.members.get(&source).filter(|member| member.current()) else {
            return Ok(0);
        };
        let mut packets = None;
        let mut failures = 0;
        for (id, target) in &self.members {
            if !target.current()
                || !member.shares(target)
                || !self.views.get(id).is_some_and(|view| {
                    view.owner == target.binding && view.peers.contains(&member.binding.character)
                })
            {
                continue;
            }
            if packets.is_none() {
                packets = Some(actors(store, member, time.0, time.1).map_err(io::Error::other)?);
            }
            for body in packets.as_ref().expect("actor view initialized") {
                if let Err(error) = target.send(2, body) {
                    if target.endpoint.writer.retired() {
                        failures += 1;
                        break;
                    } else {
                        return Err(error);
                    }
                }
            }
        }
        Ok(failures)
    }
    /// Disconnect/deselection is tied to the actual endpoint, not the
    /// transient numeric peer key. A delayed old source must never remove
    /// a still-current replacement's display cache.
    fn remove_source_view(&mut self, source: u32, endpoint: &Arc<PeerEndpoint>) -> bool {
        if self
            .members
            .get(&source)
            .is_some_and(|member| !Arc::ptr_eq(&member.endpoint, endpoint))
        {
            return false;
        }
        self.members.remove(&source);
        if self
            .expert_stalls
            .get(&source)
            .is_some_and(|stall| stall.owner.same_endpoint(endpoint))
        {
            self.expert_stalls.remove(&source);
        }
        self.views.remove(&source);
        true
    }
    pub(crate) fn sync(
        &mut self,
        store: &NativeMysqlStore,
        source: (u32, &Arc<PeerEndpoint>),
        member: Option<Member>,
        opcode: u16,
        body: &[u8],
        time: (i64, i64),
    ) -> io::Result<u32> {
        let (now, tick) = time;
        let (source, endpoint) = source;
        let source_current = if let Some(member) = member {
            self.members.insert(source, member);
            true
        } else {
            self.remove_source_view(source, endpoint)
        };
        self.members.retain(|_, member| member.current());
        self.prune_expert_stalls();
        self.views.retain(|id, _| self.members.contains_key(id));
        let mut failures = self.prune_parties(store, now)?;
        let mut actors_cache = BTreeMap::new();
        for (&target_id, target) in &self.members {
            if !target.current() {
                continue;
            }
            let mut peers: Vec<_> = self
                .members
                .values()
                .filter(|p| p.current() && target.shares(p))
                .collect();
            let last = self
                .views
                .get(&target_id)
                .filter(|v| v.owner == target.binding);
            let known = last.map(|v| v.peers.clone()).unwrap_or_default();
            let reload = (source_current
                && target_id == source
                && matches!(opcode, 36 | 42 | 120 | 132 | 143))
                || last.is_some_and(|v| v.town != target.town || v.area != target.area);
            // Don't advertise an actor whose native codec is not yet supported.
            // This is not a second storage authority; retry on future scene sync.
            peers.retain(|peer| {
                if !reload && known.contains(&peer.binding.character) {
                    return true;
                }
                actors_cache
                    .entry(peer.binding.character)
                    .or_insert_with(|| actors(store, peer, now, tick))
                    .is_ok()
            });
            let ids: BTreeSet<_> = peers.iter().map(|p| p.binding.character).collect();
            let deliver = (|| -> io::Result<()> {
                for id in known.difference(&ids) {
                    target.send(6, &id.to_le_bytes())?;
                }
                for peer in peers
                    .iter()
                    .filter(|p| reload || !known.contains(&p.binding.character))
                {
                    let packets = actors_cache[&peer.binding.character]
                        .as_ref()
                        .map_err(|error| io::Error::other(*error))?;
                    for packet in packets {
                        target.send(2, packet)?;
                    }
                    // Same public town replay only; the original opening
                    // snapshot is bound to the current owner generation.
                    if let Some(stall) = self
                        .expert_stalls
                        .values()
                        .find(|stall| stall.current_for(peer))
                    {
                        target.send(525, &stall.shop.notice(peer.binding.character))?;
                    }
                }
                if (reload || known != ids) && (!ids.is_empty() || !known.is_empty()) {
                    target.send(24, &area_users(target, &peers)?)?;
                }
                Ok(())
            })();
            if let Err(error) = deliver {
                // The originating save and other connections remain intact.
                if target.endpoint.writer.retired() {
                    failures += 1;
                    continue;
                }
                return Err(error);
            }
            self.views.insert(
                target_id,
                View {
                    town: target.town,
                    area: target.area,
                    owner: target.binding.clone(),
                    peers: ids,
                },
            );
        }
        if source_current
            && (opcode == 35 && body.len() == 7 || opcode == 623 && body.len() == 13)
            && let Some(member) = self.members.get(&source)
            && member.current()
            && (member.door_sent == 0
                || (member.x == i32::from(u16::from_le_bytes([body[0], body[1]]))
                    && member.y == i32::from(u16::from_le_bytes([body[2], body[3]]))))
        {
            let mut movement = member.binding.character.to_le_bytes().to_vec();
            movement.extend_from_slice(&body[..7]);
            for (_, target) in self.members.iter().filter(|(id, t)| {
                t.current()
                    && member.shares(t)
                    && self
                        .views
                        .get(id)
                        .is_some_and(|view| view.peers.contains(&member.binding.character))
            }) {
                if let Err(error) = target.send(22, &movement) {
                    if target.endpoint.writer.retired() {
                        failures += 1;
                    } else {
                        return Err(error);
                    }
                }
            }
        }
        Ok(failures)
    }
}

#[cfg(test)]
mod owner_cleanup_tests {
    use super::*;
    use std::net::{TcpListener, TcpStream};

    fn member(name: &str, character: u16) -> (Member, TcpStream) {
        // Private ephemeral loopback transport only; no server or application
        // protocol is started and no messages are sent.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        let endpoint = Arc::new(PeerEndpoint::new(server).unwrap());
        endpoint.bind(Some((name, character))).unwrap();
        let binding = endpoint.binding().unwrap().unwrap();
        (
            Member {
                binding,
                endpoint,
                town: 1,
                area: 1,
                x: 0,
                y: 0,
                dir: 0,
                guild: (0, 0),
                door_sent: 0,
            },
            client,
        )
    }

    #[test]
    fn starter86_esc_create_parses_ordinary_presets_without_admitting_raid_types() {
        let esc = [0, 5, 4, 0, 0, 0, 0, 5, 0, 0, 0, 0, 0, 0, 7];
        assert!(ordinary_party_create(&esc, true));
        assert!(!ordinary_party_create(&esc, false));
        for i in 0..esc.len() {
            let mut changed = esc;
            changed[i] ^= 1;
            if ![0, 1, 7, 12, 14].contains(&i) {
                assert!(!ordinary_party_create(&changed, true));
            }
            assert!(!ordinary_party_create(&esc[..i], true));
        }
        for mode in [0, 2] {
            let captured = [0, 3, 4, 0, 0, 0, 0, 5, 0, 0, 0, 0, mode, 0, 7];
            assert!(ordinary_party_create(&captured, true));
            assert!(!ordinary_party_create(&captured, false));
        }
        for (i, bad) in [(0, 2), (1, 0), (1, 6), (7, 6), (12, 3), (14, 8)] {
            let mut changed = esc;
            changed[i] = bad;
            assert!(!ordinary_party_create(&changed, true));
        }
        let mut legacy = [0; 15];
        legacy[1] = 1;
        legacy[2] = 4;
        for growth in [false, true] {
            for flag in [0, 1] {
                legacy[0] = flag;
                for tail in 0..=7 {
                    legacy[14] = tail;
                    assert!(ordinary_party_create(&legacy, growth));
                }
                legacy[14] = 8;
                assert!(!ordinary_party_create(&legacy, growth));
            }
        }
    }
    #[test]
    fn party_leadership_moves_with_authority_and_departure() {
        let (a, _ca) = member("a", 3);
        let (b, _cb) = member("b", 7);
        let (c, _cc) = member("c", 8);
        let mut parties = OrdinaryParties::default();
        let party = parties.join(&a.binding, &b.binding, 0).unwrap();
        let id = party.id;
        parties.join(&a.binding, &c.binding, id).unwrap();
        for body in [&[][..], &[0], &[3], &[1, 1], &[1, 0, 0, 0, 0]] {
            assert!(parties.manage(&a.binding, 121, body).is_none());
        }
        assert!(parties.manage(&c.binding, 14, &[1]).is_none());
        let (p, leader) = parties.manage(&a.binding, 121, &[1, 0, 0, 0]).unwrap();
        assert_eq!(p.id, id);
        assert_eq!(p.members[0], leader);
        assert_eq!(leader, b.binding);
        assert!(parties.manage(&a.binding, 14, &[2]).is_none());
        let (p, removed) = parties.manage(&leader, 14, &[2]).unwrap();
        assert_eq!(removed, c.binding);
        assert_eq!(p.members.len(), 2);
        let changed = parties.retain_current(|m| *m != leader);
        assert_eq!(changed[0].members, [a.binding]);
        assert!(parties.party(&leader).is_none());
    }
    fn view(member: &Member) -> View {
        View {
            town: member.town,
            area: member.area,
            owner: member.binding.clone(),
            peers: BTreeSet::from([30]),
        }
    }

    #[test]
    fn retains_current_owner_and_prunes_departed_projection() {
        let (current, _current_transport) = member("synthetic-current", 11);
        let (departed, _departed_transport) = member("synthetic-departed", 12);
        let mut presence = TownPresence::default();
        presence.members.insert(1, current.clone());
        presence.members.insert(2, departed.clone());
        presence.views.insert(1, view(&current));
        presence.views.insert(2, view(&departed));
        departed.endpoint.bind(None).unwrap();

        presence.retain_online(&BTreeMap::from([(11, 1), (12, 2)]));
        assert_eq!(presence.members.len(), 1);
        assert_eq!(presence.members[&1].binding, current.binding);
        assert_eq!(presence.views.len(), 1);
        assert_eq!(presence.views[&1].owner, current.binding);
        assert_eq!(presence.views[&1].peers, BTreeSet::from([30]));
    }

    #[test]
    fn owner_generation_change_keeps_current_member_not_old_view() {
        let (old, _transport) = member("synthetic-owner", 21);
        let old_view = view(&old);
        old.endpoint.bind(None).unwrap();
        old.endpoint.bind(Some(("synthetic-owner", 21))).unwrap();
        let mut current = old.clone();
        current.binding = old.endpoint.binding().unwrap().unwrap();
        assert_ne!(old.binding, current.binding);

        let (unrelated, _unrelated_transport) = member("synthetic-other", 22);
        let mut presence = TownPresence::default();
        presence.members.insert(1, current.clone());
        presence.views.insert(1, old_view);
        presence.members.insert(2, unrelated.clone());
        presence.views.insert(2, view(&unrelated));

        presence.retain_online(&BTreeMap::from([(21, 1), (22, 2)]));
        assert_eq!(presence.members.len(), 2);
        assert_eq!(presence.members[&1].binding, current.binding);
        assert!(!presence.views.contains_key(&1));
        assert_eq!(presence.views[&2].owner, unrelated.binding);
        assert_eq!(presence.views[&2].peers, BTreeSet::from([30]));
    }

    #[test]
    fn stale_online_mapping_and_orphan_view_do_not_remove_other_owner() {
        let (old, _old_transport) = member("synthetic-old", 31);
        let (current, _current_transport) = member("synthetic-current", 32);
        let mut presence = TownPresence::default();
        presence.members.insert(1, old.clone());
        presence.views.insert(1, view(&old));
        presence.members.insert(2, current.clone());
        presence.views.insert(2, view(&current));
        presence.views.insert(3, view(&old));

        presence.retain_online(&BTreeMap::from([(31, 4), (32, 2)]));
        assert_eq!(presence.members.len(), 1);
        assert_eq!(presence.views.len(), 1);
        assert_eq!(presence.members[&2].binding, current.binding);
        assert_eq!(presence.views[&2].owner, current.binding);
    }
    #[test]
    fn delayed_disconnect_never_removes_same_number_replacement_view() {
        // Endpoint generations are local to each object: the replacement
        // can even hold exactly the same OwnerBinding as the old endpoint.
        let (old, _old_transport) = member("synthetic-owner", 41);
        let (current, _current_transport) = member("synthetic-owner", 41);
        let (other, _other_transport) = member("synthetic-other", 42);
        assert_eq!(old.binding, current.binding);
        assert!(!Arc::ptr_eq(&old.endpoint, &current.endpoint));
        let mut presence = TownPresence::default();
        presence.members.insert(1, current.clone());
        presence.views.insert(1, view(&current));
        presence.members.insert(2, other.clone());
        presence.views.insert(2, view(&other));
        old.endpoint.retire();
        presence.retain_online(&BTreeMap::from([(41, 1), (42, 2)]));
        assert!(!presence.remove_source_view(1, &old.endpoint));
        assert!(Arc::ptr_eq(
            &presence.members[&1].endpoint,
            &current.endpoint
        ));
        assert_eq!(presence.views[&1].owner, current.binding);
        assert_eq!(presence.views[&1].peers, BTreeSet::from([30]));
        assert_eq!(presence.views[&2].owner, other.binding);
        assert!(presence.remove_source_view(1, &current.endpoint));
        assert!(!presence.members.contains_key(&1));
        assert!(!presence.views.contains_key(&1));
        assert_eq!(presence.views[&2].owner, other.binding);
        assert!(presence.remove_source_view(1, &old.endpoint));
        assert_eq!(presence.members.len(), 1);
    }
}
