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
    pub(crate) fn retain_online(&mut self, online: &BTreeMap<u16, u32>) {
        self.members
            .retain(|id, m| online.get(&m.binding.character) == Some(id));
    }

    /// Original SeesScenePlayer requires not only matching public town and
    /// area but also the viewer's actual registered KnownTownActors entry.
    /// Source owner and each recipient use the same generation-bound writer.
    pub(crate) fn effect(
        &self,
        source: u32,
        binding: &OwnerBinding,
        body: &[u8],
    ) -> io::Result<u32> {
        let Some(member) = self
            .members
            .get(&source)
            .filter(|m| m.current() && m.binding == *binding)
        else {
            return Ok(0);
        };
        let mut failures = 0;
        for (id, target) in &self.members {
            if !member.current() {
                break;
            }
            if !target.current()
                || !member.shares(target)
                || !self.views.get(id).is_some_and(|v| {
                    v.owner == target.binding
                        && v.town == target.town
                        && v.area == target.area
                        && v.peers.contains(&member.binding.character)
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

    pub(crate) fn sync(
        &mut self,
        store: &NativeMysqlStore,
        source: u32,
        member: Option<Member>,
        opcode: u16,
        body: &[u8],
        time: (i64, i64),
    ) -> io::Result<u32> {
        let (now, tick) = time;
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
