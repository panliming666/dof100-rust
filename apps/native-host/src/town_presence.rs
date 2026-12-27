//! Derived public-town view; game command gate serializes membership changes.
//! OwnerBinding is the transport generation authority, not this display cache.
use crate::{
    entry_actor::{ActorContext, detailed_actor, scene_actor},
    online_delivery::{OwnerBinding, PeerEndpoint},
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
    pub rest_cache: Option<crate::town_rest::TownRestCache>,
}
impl Member {
    fn public(&self) -> bool {
        !(self.town == 38 && self.area == 1)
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

#[derive(Default)]
pub(crate) struct TownPresence {
    members: BTreeMap<u32, Member>,
    views: BTreeMap<u32, View>,
    invitations: BTreeMap<u16, Invitation>,
    parties: BTreeMap<u16, Vec<(u32, Member)>>,
    next_party: u16,
    host_sent: BTreeSet<u32>,
    udp_reports: BTreeMap<u32, UdpReport>,
}
/// Source PartyUdp.ParseReport fields are transport presentation, never login
/// or membership authority. No network send is performed using this address.
struct UdpReport {
    kind: u8,
    addr0: [u8; 4],
    addr1: [u8; 4],
    port: [u8; 2],
    native_size: [u8; 4],
    local_transport: bool,
}
impl UdpReport {
    fn parse(body: &[u8], local_transport: bool) -> Option<Self> {
        if !matches!(body.len(), 19 | 31)
            || i32::from_le_bytes(body[15..19].try_into().ok()?) != (body.len() - 19) as i32
        {
            return None;
        }
        Some(Self {
            kind: body[0],
            addr0: body[1..5].try_into().ok()?,
            addr1: body[5..9].try_into().ok()?,
            port: body[9..11].try_into().ok()?,
            native_size: body[11..15].try_into().ok()?,
            local_transport,
        })
    }
}
impl UdpReport {
    fn supported(&self) -> bool {
        self.local_transport && self.addr0[0] == 127 && self.addr1[0] == 127
    }
}
struct Invitation {
    from_peer: u32,
    to_peer: u32,
    from: Member,
    to: Member,
    expires: i64,
    application: bool,
    party: u16,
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
fn actors(store: &NativeMysqlStore, member: &Member, now: i64) -> Result<[Vec<u8>; 2], StoreError> {
    let snapshot = store.account_snapshot(&member.binding.account)?;
    let raw = snapshot
        .characters
        .iter()
        .find(|r| r.id == member.binding.character)
        .ok_or(StoreError::InvalidRecord)?;
    crate::town_entry::validate_ordinary_entry_character_with_switch(raw)?;
    if crate::town_rest::rest_seconds(raw)? != 0 {
        return Err(StoreError::InvalidRecord);
    }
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
    let mut details = detailed_actor(&row, &facts, true, now)?;
    let craft = crate::craft::NativeCraftView::read(&row.state()?)?;
    craft.project_packet(0, 2, &mut summary)?;
    craft.project_packet(0, 2, &mut details)?;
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
    pub(crate) fn party_id(&self, peer: u32) -> u16 {
        self.parties
            .iter()
            .find(|(_, members)| members.iter().any(|(id, m)| *id == peer && m.current()))
            .map_or(0, |(id, _)| *id)
    }
    fn party_for_member(&self, member: &Member) -> u16 {
        self.parties
            .iter()
            .find(|(_, members)| {
                members.iter().any(|(_, m)| {
                    m.binding == member.binding
                        && Arc::ptr_eq(&m.endpoint, &member.endpoint)
                        && m.current()
                })
            })
            .map_or(0, |(id, _)| *id)
    }
    fn same_party(&self, a: &Member, b: &Member) -> u16 {
        let party = self.party_for_member(a);
        if party != 0 && party == self.party_for_member(b) {
            party
        } else {
            0
        }
    }
    /// Source C166 ignores its request body. Every member position is the
    /// requesting session's current position, not a guessed peer position.
    pub(crate) fn party_realtime(&self, peer: u32, x: i32, y: i32) -> Vec<u8> {
        let party = self.party_id(peer);
        let members = self.parties.get(&party);
        let mut body = u32::from(party).to_le_bytes().to_vec();
        let count = members.map_or(0, Vec::len) as u32;
        body.extend(count.to_le_bytes());
        if let Some(members) = members {
            for (_, member) in members {
                body.extend(u32::from(member.binding.character).to_le_bytes());
                body.extend(x.to_le_bytes());
                body.extend(y.to_le_bytes());
            }
        }
        body
    }
    /// Valid C2 report changes only the presenting socket's address. The
    /// source resends the complete non-empty member endpoint list before ACK2.
    pub(crate) fn note_udp_report(
        &mut self,
        peer: u32,
        body: &[u8],
        tick: i64,
        local_transport: bool,
    ) -> io::Result<u32> {
        let Some(report) = UdpReport::parse(body, local_transport) else {
            return Ok(0);
        };
        self.udp_reports.insert(peer, report);
        let party = self.party_id(peer);
        if party == 0 {
            return Ok(0);
        }
        let mut failures = self.publish_endpoints(party, tick)?;
        failures += self.publish_hosts(party)?;
        Ok(failures)
    }
    fn unsupported_udp(&self, peer: u32) -> bool {
        self.udp_reports
            .get(&peer)
            .is_some_and(|r| r.port != [0, 0] && !r.supported())
    }
    fn publish_endpoints(&self, party: u16, tick: i64) -> io::Result<u32> {
        let Some(members) = self.parties.get(&party) else {
            return Ok(0);
        };
        let mut failures = 0;
        for (target_peer, target) in members {
            // Ordinary Town peers only. Shared dungeon networking is not an
            // admitted parent route; no endpoint map is sent to non-town actors.
            if self.unsupported_udp(*target_peer)
                || !target.current()
                || !self
                    .members
                    .get(target_peer)
                    .is_some_and(|m| m.binding == target.binding && m.current())
            {
                continue;
            }
            let mut packet = vec![0];
            for (other_peer, other) in members {
                if target_peer == other_peer || *other_peer == 0 || !other.current() {
                    continue;
                }
                let Some(current) = self
                    .members
                    .get(other_peer)
                    .filter(|m| m.binding == other.binding && m.current())
                else {
                    continue;
                };
                let Some(report) = self
                    .udp_reports
                    .get(other_peer)
                    .filter(|r| r.port != [0, 0] && r.supported())
                else {
                    continue;
                };
                packet.extend(other.binding.character.to_le_bytes());
                packet.extend(report.addr0);
                packet.extend(report.addr1);
                packet.extend(report.port);
                packet.extend(other_peer.to_le_bytes());
                packet.push(report.kind);
                packet.extend(report.native_size);
                let seconds = current
                    .rest_cache
                    .as_ref()
                    .filter(|r| r.character == other.binding.character)
                    .map_or(0, |r| r.current(tick));
                packet.push(crate::town_rest::stamina(seconds));
                packet[0] += 1;
            }
            if packet[0] > 0 {
                failures += Self::peer_send(target, 11, &packet)?;
            }
        }
        Ok(failures)
    }
    fn publish_hosts(&mut self, party: u16) -> io::Result<u32> {
        let Some(members) = self.parties.get(&party) else {
            return Ok(0);
        };
        let mut failures = 0;
        for (peer, member) in members {
            if member.current() && self.host_sent.insert(*peer) {
                failures += Self::peer_send(member, 26, &[0])?;
            }
        }
        Ok(failures)
    }
    fn create_party(&mut self, peer: u32, member: Member) -> io::Result<u16> {
        self.next_party = self
            .next_party
            .checked_add(1)
            .filter(|id| *id < u16::MAX)
            .ok_or_else(|| io::Error::other("party id exhausted"))?;
        let id = self.next_party;
        self.parties.insert(id, vec![(peer, member)]);
        Ok(id)
    }
    fn party_removal(id: u16) -> Vec<u8> {
        let mut body = vec![1, 0];
        body.extend(9999u16.to_le_bytes());
        body.extend(id.to_le_bytes());
        body.extend([99, 14, 0, 3, 0]);
        body
    }
    fn party_body(
        store: &NativeMysqlStore,
        id: u16,
        members: &[(u32, Member)],
        now: i64,
        refresh: bool,
    ) -> io::Result<Vec<u8>> {
        let mut body = vec![1, 0];
        body.extend(id.to_le_bytes());
        body.extend(id.to_le_bytes());
        body.extend([99, 14, 0, u8::from(refresh), 0, 0, 1, 1, 4]);
        body.extend([0; 24]);
        // NativePartyInfo fixed fields end at byte 39 (roster count).
        if !refresh {
            body.push(members.len() as u8);
            for (slot, (_, m)) in members.iter().enumerate() {
                body.push(slot as u8);
                body.extend(m.binding.character.to_le_bytes());
                body.extend([0; 10]);
            }
            body.extend([0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        }
        body.extend((members.len() as u32).to_le_bytes());
        for (_, m) in members {
            let snapshot = store
                .account_snapshot(&m.binding.account)
                .map_err(io::Error::other)?;
            let row = snapshot
                .characters
                .iter()
                .find(|r| r.id == m.binding.character)
                .ok_or_else(|| io::Error::other("party owner is missing"))?;
            let state = row.state().map_err(io::Error::other)?;
            let normalized =
                crate::daily_fatigue::normalize_fatigue(&state, now).map_err(io::Error::other)?;
            let limit = state
                .get("fatigue_limit")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or(156)
                .clamp(1, i64::from(u16::MAX)) as u16;
            let remaining = normalized
                .get("fatigue")
                .and_then(serde_json::Value::as_i64)
                .unwrap_or(156)
                .clamp(0, i64::from(limit)) as u16;
            body.extend((limit - remaining).to_le_bytes());
            body.extend(limit.to_le_bytes());
        }
        body.push(0);
        Ok(body)
    }
    fn peer_send(target: &Member, op: u16, body: &[u8]) -> io::Result<u32> {
        match target.send(op, body) {
            Ok(()) => Ok(0),
            Err(e) if target.endpoint.writer.retired() => {
                let _ = e;
                Ok(1)
            }
            Err(e) => Err(e),
        }
    }
    fn broadcast_party(&self, store: &NativeMysqlStore, id: u16, now: i64) -> io::Result<u32> {
        let Some(members) = self.parties.get(&id).filter(|m| !m.is_empty()) else {
            return Ok(0);
        };
        let body = Self::party_body(store, id, members, now, false)?;
        let mut count = 0;
        for (_, member) in members {
            count += Self::peer_send(member, 9, &body)?;
        }
        Ok(count)
    }
    pub(crate) fn cleanup_parties(
        &mut self,
        store: &NativeMysqlStore,
        online: &BTreeMap<u16, u32>,
        now: i64,
    ) -> io::Result<u32> {
        let mut changed = Vec::new();
        for (&id, members) in &mut self.parties {
            let before = members.len();
            members
                .retain(|(peer, m)| m.current() && online.get(&m.binding.character) == Some(peer));
            if members.len() != before {
                changed.push(id);
            }
        }
        self.parties.retain(|_, members| !members.is_empty());
        let mut failures = 0;
        for id in changed {
            failures += self.broadcast_party(store, id, now)?;
        }
        Ok(failures)
    }
    pub(crate) fn forget_connection(&mut self, peer: u32) {
        self.host_sent.remove(&peer);
        self.udp_reports.remove(&peer);
    }
    /// Ordinary town membership, including source N11 report publication.
    /// This does not admit UDP relay traffic or shared dungeon runs.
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
        let deny = || match opcode {
            10 => ack(&[0, 18, 0, kind]),
            11 => ack(&[0, 21, 0, kind]),
            _ => ack(&[0, 20, 0]),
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
        let party = self.party_id(peer);
        if opcode == 12 {
            let Some(member) = from else {
                deny()?;
                return Ok(0);
            };
            if party != 0
                || self.unsupported_udp(peer)
                || body.len() != 15
                || body[0] > 1
                || body[1] != 1
                || body[2] != 4
                || body[3..14] != [0; 11]
                || body[14] > 7
            {
                deny()?;
                return Ok(0);
            }
            let id = self.create_party(peer, member)?;
            ack(&[1])?;
            return self.broadcast_party(store, id, now / 1000);
        }
        if opcode == 13 {
            if body.len() != 4 {
                deny()?;
                return Ok(0);
            }
            if party == 0 {
                ack(&[1])?;
                return Ok(0);
            }
            let members = self.parties.get_mut(&party).unwrap();
            members.retain(|(id, _)| *id != peer);
            if members.is_empty() {
                self.parties.remove(&party);
            }
            ack(&[1])?;
            writer.write_packet(
                MessageKey {
                    class: 0,
                    opcode: 9,
                },
                &Self::party_removal(party),
                false,
            )?;
            return self.broadcast_party(store, party, now / 1000);
        }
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
            let Some((&mut_to_peer, to)) = self
                .members
                .iter()
                .find(|(_, m)| m.binding.character == target && m.current())
            else {
                deny()?;
                return Ok(0);
            };
            let mut to_peer = mut_to_peer;
            let mut to = to.clone();
            let target_party = self.party_id(to_peer);
            if kind == 15 {
                let same = self.same_party(&from, &to);
                if !from.shares(&to) && same == 0 {
                    deny()?;
                    return Ok(0);
                }
                let mut failures = 0;
                if same != 0 {
                    failures += self.publish_endpoints(same, tick)?;
                    let body =
                        Self::party_body(store, same, &self.parties[&same], now / 1000, true)?;
                    from.send(9, &body)?;
                    self.host_sent.insert(peer);
                    from.send(26, &[0])?;
                }
                let mut packet = target.to_le_bytes().to_vec();
                packet.extend([15, 0, 0, 0, 0]);
                packet.extend(
                    if target_party == 0 {
                        u16::MAX
                    } else {
                        target_party
                    }
                    .to_le_bytes(),
                );
                from.send(7, &packet)?;
                ack(&[1])?;
                return Ok(failures);
            }
            if !from.shares(&to) {
                deny()?;
                return Ok(0);
            }
            if from.binding.account == to.binding.account {
                deny()?;
                return Ok(0);
            }
            let application = party == 0 && target_party != 0;
            if application {
                let (leader, member) = self.parties[&target_party].first().unwrap();
                let Some(current) = self
                    .members
                    .get(leader)
                    .filter(|m| m.current() && m.binding == member.binding && from.shares(m))
                else {
                    deny()?;
                    return Ok(0);
                };
                to_peer = *leader;
                to = current.clone();
            } else if target_party != 0 {
                deny()?;
                return Ok(0);
            }
            let owner_party = if application { target_party } else { party };
            let owner_peer = if application { to_peer } else { peer };
            if owner_party != 0
                && (self.parties[&owner_party].len() >= 4
                    || self.parties[&owner_party][0].0 != owner_peer)
            {
                deny()?;
                return Ok(0);
            }
            if self.unsupported_udp(peer) || self.unsupported_udp(to_peer) {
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
                    party: owner_party,
                },
            );
            // Existing C4 admission allows ordinary characters only. Do not
            // manufacture an invitation for a scene actor we cannot encode.
            if !self.views.get(&to_peer).is_some_and(|view| {
                view.owner == to.binding && view.peers.contains(&from.binding.character)
            }) {
                let packets = actors(store, &from, now / 1000).map_err(io::Error::other)?;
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
        let Some(origin) = origin.filter(|m| from.shares(m) && invite.expires > now) else {
            deny()?;
            return Ok(0);
        };
        let choice = if body.len() == 7 {
            u32::from_le_bytes(body[3..7].try_into().unwrap())
        } else {
            u32::from(u16::from_le_bytes([body[7], body[8]])).max(1)
        };
        if choice == 0 {
            let (leader_peer, leader, applicant_peer, applicant) = if invite.application {
                (peer, from.clone(), invite.from_peer, origin.clone())
            } else {
                (invite.from_peer, origin.clone(), peer, from.clone())
            };
            let leader_party = self.party_id(leader_peer);
            if leader_party != invite.party
                || self.party_id(applicant_peer) != 0
                || leader.binding.account == applicant.binding.account
                || self.unsupported_udp(leader_peer)
                || self.unsupported_udp(applicant_peer)
                || (leader_party != 0
                    && (self.parties[&leader_party].len() >= 4
                        || self.parties[&leader_party][0].0 != leader_peer
                        || self.parties[&leader_party]
                            .iter()
                            .any(|(_, m)| m.binding.account == applicant.binding.account)))
            {
                deny()?;
                return Ok(0);
            }
            let id = if leader_party == 0 {
                self.create_party(leader_peer, leader)?
            } else {
                leader_party
            };
            self.parties
                .get_mut(&id)
                .unwrap()
                .push((applicant_peer, applicant));
            ack(&[1, body[0], body[1], 0])?;
            let mut failures = 0;
            let members = self.parties[&id].clone();
            for (target_peer, target) in &members {
                for (_, other) in &members {
                    if target.binding.character == other.binding.character {
                        continue;
                    }
                    if !self
                        .views
                        .get(target_peer)
                        .is_some_and(|view| view.peers.contains(&other.binding.character))
                    {
                        for packet in actors(store, other, now / 1000).map_err(io::Error::other)? {
                            failures += Self::peer_send(target, 2, &packet)?;
                        }
                    }
                }
            }
            failures += self.publish_endpoints(id, tick)?;
            failures += self.broadcast_party(store, id, now / 1000)?;
            failures += self.publish_hosts(id)?;
            return Ok(failures);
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
            .retain(|id, m| online.get(&m.binding.character) == Some(id));
    }

    pub(crate) fn sync(
        &mut self,
        store: &NativeMysqlStore,
        source: u32,
        member: Option<Member>,
        opcode: u16,
        body: &[u8],
        clock: (i64, i64),
    ) -> io::Result<u32> {
        let (now, tick) = clock;
        if let Some(member) = member {
            self.members.insert(source, member);
        } else {
            self.members.remove(&source);
            self.views.remove(&source);
        }
        self.members.retain(|_, member| member.current());
        self.views.retain(|id, _| self.members.contains_key(id));
        let mut failures = 0;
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
            let reload = (target_id == source && matches!(opcode, 36 | 42 | 120 | 132 | 143))
                || last.is_some_and(|v| v.town != target.town || v.area != target.area);
            // Don't advertise an actor whose native codec is not yet supported.
            // This is not a second storage authority; retry on future scene sync.
            peers.retain(|peer| {
                if !reload && known.contains(&peer.binding.character) {
                    return true;
                }
                actors_cache
                    .entry(peer.binding.character)
                    .or_insert_with(|| actors(store, peer, now))
                    .is_ok()
            });
            let ids: BTreeSet<_> = peers.iter().map(|p| p.binding.character).collect();
            let deliver = (|| -> io::Result<()> {
                for id in known.difference(&ids) {
                    target.send(6, &id.to_le_bytes())?;
                    if let Some(departed) = self
                        .members
                        .values()
                        .find(|m| m.binding.character == *id && m.current())
                    {
                        let party = self.same_party(target, departed);
                        if party != 0 {
                            for packet in actors(store, departed, now).map_err(io::Error::other)? {
                                target.send(2, &packet)?;
                            }
                            failures += self.publish_endpoints(party, tick)?;
                            target.send(
                                9,
                                &Self::party_body(store, party, &self.parties[&party], now, true)?,
                            )?;
                            target.send(26, &[0])?;
                        }
                    }
                }
                for peer in peers
                    .iter()
                    .filter(|p| reload || !known.contains(&p.binding.character))
                {
                    if known.contains(&peer.binding.character) && self.same_party(target, peer) != 0
                    {
                        continue;
                    }
                    let packets = actors_cache[&peer.binding.character]
                        .as_ref()
                        .map_err(|error| io::Error::other(*error))?;
                    for packet in packets {
                        target.send(2, packet)?;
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
        if (opcode == 35 && body.len() == 7 || opcode == 623 && body.len() == 13)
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
