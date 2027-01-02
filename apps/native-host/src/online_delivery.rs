//! One native writer and sequence cursor per connection. The registry only
//! lends handles to that cursor; no recipient can allocate a second sequence.
use crate::{
    adventure::NativeAdventureProfile,
    adventure_session::AdventureSession,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use dof100_wire::{MessageKey, NativeServerWriter};
use sha2::{Digest, Sha256};
use std::{
    io,
    net::{Shutdown, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
mod adventure_share;
pub(crate) use adventure_share::AdventureActorView;

#[derive(Clone)]
pub(crate) struct SharedWriter {
    inner: Arc<Mutex<NativeServerWriter<TcpStream>>>,
    socket: Arc<TcpStream>,
    retired: Arc<AtomicBool>,
    points: Arc<std::sync::atomic::AtomicU32>,
}
impl SharedWriter {
    pub(crate) fn new(stream: TcpStream) -> io::Result<Self> {
        let socket = Arc::new(stream.try_clone()?);
        Ok(Self {
            inner: Arc::new(Mutex::new(NativeServerWriter::new(stream))),
            socket,
            retired: Arc::new(AtomicBool::new(false)),
            points: Default::default(),
        })
    }
    pub(crate) fn retired(&self) -> bool {
        self.retired.load(Ordering::Acquire)
    }
    pub(crate) fn retire(&self) {
        if !self.retired.swap(true, Ordering::AcqRel) {
            let _ = self.socket.shutdown(Shutdown::Both);
        }
    }
    pub(crate) fn write_packet(
        &self,
        key: MessageKey,
        body: &[u8],
        compressed: bool,
    ) -> io::Result<()> {
        if key.class == 0 && key.opcode == 1361 {
            let packets = crate::skill_switch_c1::upgrade_legacy_packet(EntryPacket {
                class: key.class,
                opcode: key.opcode,
                body: body.to_vec(),
                compressed,
            })
            .map_err(io::Error::other)?;
            for packet in packets {
                self.write_one(
                    MessageKey {
                        class: packet.class,
                        opcode: packet.opcode,
                    },
                    &packet.body,
                    packet.compressed,
                )?;
            }
            return Ok(());
        }
        self.write_one(key, body, compressed)
    }
    /// c1 producers are explicit; legacy writers keep using write_packet.
    pub(crate) fn write_c1_packet(
        &self,
        key: MessageKey,
        body: &[u8],
        compressed: bool,
    ) -> io::Result<()> {
        if key.class == 0 && key.opcode == 1361 {
            crate::skill_switch_c1::projected_packet(EntryPacket {
                class: key.class,
                opcode: key.opcode,
                body: body.to_vec(),
                compressed,
            })
            .map_err(io::Error::other)?;
        }
        self.write_one(key, body, compressed)
    }
    pub(crate) fn set_growth_points(&self, points: u32) {
        self.points.store(points, Ordering::Release);
    }
    fn write_one(&self, key: MessageKey, body: &[u8], compressed: bool) -> io::Result<()> {
        // All purchase paths emit N53, including the older paid-Cera handlers.
        // Do not let any of those clear a balance just published by C63.
        let mut wallet = [0u8; 13];
        let body = if key.class == 0
            && key.opcode == 53
            && body.len() == 13
            && body[0] == 1
            && crate::campaign86::s_profile()
        {
            wallet.copy_from_slice(body);
            wallet[5..9].copy_from_slice(&self.points.load(Ordering::Acquire).to_le_bytes());
            &wallet[..]
        } else {
            body
        };
        if self.retired() {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "native output is closed",
            ));
        }
        let result = {
            let mut writer = match self.inner.lock() {
                Ok(w) => w,
                Err(_) => {
                    self.retire();
                    return Err(io::Error::other("native send lock"));
                }
            };
            // Retirement can occur while this sender awaited the same cursor.
            if self.retired() {
                return Err(io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    "native output is closed",
                ));
            }
            #[cfg(not(test))]
            {
                writer.write_packet(key, body, compressed)
            }
            #[cfg(test)]
            {
                let induced = source_transport_fixture::before_write(
                    &self.socket,
                    key,
                    body,
                    compressed,
                    writer.next_sequence(),
                );
                let result = writer.write_packet(key, body, compressed);
                if induced {
                    source_transport_fixture::record_write(&result);
                }
                result
            }
        };
        if result.is_err() {
            self.retire();
        }
        result
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OwnerBinding {
    pub account: String,
    pub character: u16,
    generation: u64,
}
/// Ephemeral proof of the last successfully published ordinary warm Town
/// owner. No role content, endpoint instruction or persistent data escapes.
#[derive(Clone)]
pub(crate) struct WarmAdventurePeer {
    pub binding: OwnerBinding,
    selected: [u8; 32],
    pub cache: AdventureSession,
}
fn warm_selection_digest(row: &CharacterRecord) -> [u8; 32] {
    let mut sha = Sha256::new();
    sha.update([row.level, row.job]);
    sha.update(row.slot.to_le_bytes());
    sha.update((row.name.len() as u64).to_le_bytes());
    sha.update(row.name.as_bytes());
    sha.update(row.state_json.as_bytes());
    sha.finalize().into()
}
impl WarmAdventurePeer {
    pub(crate) fn matches_row(&self, row: &CharacterRecord) -> bool {
        self.binding.account == row.account_id
            && self.binding.character == row.id
            && self.selected == warm_selection_digest(row)
    }
    pub(crate) fn matches_cache(&self, cache: &AdventureSession) -> bool {
        self.cache.owner == cache.owner
            && self.cache.day == cache.day
            && self.cache.progress == cache.progress
            && self.cache.challenges == cache.challenges
            && self.cache.mastery_level == cache.mastery_level
            && self.cache.last_mastery_experience == cache.last_mastery_experience
    }
    pub(crate) fn same_view(&self, other: &Self) -> bool {
        self.binding == other.binding
            && self.selected == other.selected
            && self.matches_cache(&other.cache)
    }
}
/// A legitimate server-side guild membership change may update a different
/// local player's durable row. Adopt it only in that same transport generation.
pub(crate) struct GuildPeerUpdate {
    pub row: CharacterRecord,
    pub snapshot: NativeAccountSnapshot,
    pub guild: u32,
    pub circle: u32,
    pub circles: serde_json::Value,
}
#[derive(Default)]
struct PeerState {
    generation: u64,
    binding: Option<OwnerBinding>,
    adventure: Option<AdventureSession>,
    warm_adventure_selection: Option<[u8; 32]>,
    rest_profile_tick: Option<i64>,
    chat_ready: bool,
    guild_update: Option<GuildPeerUpdate>,
    beast: Option<crate::town_beast::Active>,
    // Read-only actor inputs, bound to the existing transport generation.
    // They never grant commit authority or replace the owner's Selected.
    adventure_actor: Option<AdventureActorView>,
    adventure_group_update: Option<String>,
}
pub(crate) struct PeerEndpoint {
    pub writer: SharedWriter,
    state: Mutex<PeerState>,
}
impl PeerEndpoint {
    pub(crate) fn new(stream: TcpStream) -> io::Result<Self> {
        Ok(Self {
            writer: SharedWriter::new(stream)?,
            state: Mutex::new(PeerState::default()),
        })
    }
    pub(crate) fn adventure(&self) -> Result<Option<AdventureSession>, StoreError> {
        Ok(self
            .state
            .lock()
            .map_err(|_| StoreError::Unavailable)?
            .adventure
            .clone())
    }
    pub(crate) fn set_adventure(&self, cache: Option<AdventureSession>) -> Result<(), StoreError> {
        let mut state = self.state.lock().map_err(|_| StoreError::Unavailable)?;
        if cache.as_ref().is_none_or(|value| {
            state
                .binding
                .as_ref()
                .is_none_or(|binding| binding.character != value.owner)
        }) {
            state.warm_adventure_selection = None;
        }
        state.adventure = cache;
        Ok(())
    }
    /// Only called after the normal selected Town publication completed under
    /// the existing command gate. Clear on any non-warm state/role transition.
    pub(crate) fn publish_warm_adventure_selection(
        &self,
        selected: Option<&CharacterRecord>,
    ) -> Result<(), StoreError> {
        let mut state = self.state.lock().map_err(|_| StoreError::Unavailable)?;
        state.warm_adventure_selection = selected
            .filter(|row| {
                !self.writer.retired()
                    && state.binding.as_ref().is_some_and(|binding| {
                        binding.account == row.account_id && binding.character == row.id
                    })
                    && state
                        .adventure
                        .as_ref()
                        .is_some_and(|cache| cache.owner == row.id)
            })
            .map(warm_selection_digest);
        Ok(())
    }
    /// Atomic generation/cache read; the caller still checks current online and
    /// Town authority and repeats this observation after planning.
    pub(crate) fn warm_adventure_peer(&self) -> Result<Option<WarmAdventurePeer>, StoreError> {
        let state = self.state.lock().map_err(|_| StoreError::Unavailable)?;
        if self.writer.retired() {
            return Ok(None);
        }
        let (Some(binding), Some(selected), Some(cache)) = (
            state.binding.as_ref(),
            state.warm_adventure_selection,
            state.adventure.as_ref(),
        ) else {
            return Ok(None);
        };
        if cache.owner != binding.character {
            return Ok(None);
        }
        Ok(Some(WarmAdventurePeer {
            binding: binding.clone(),
            selected,
            cache: cache.clone(),
        }))
    }
    /// A real public peer's full actor profile has Source ApplyTownRest
    /// semantics for the actor, not for its viewer. Bind this volatile signal
    /// to the same selected generation; it can never write storage.
    pub(crate) fn note_rest_profile(
        &self,
        binding: &OwnerBinding,
        tick: i64,
    ) -> Result<(), StoreError> {
        let mut state = self.state.lock().map_err(|_| StoreError::Unavailable)?;
        if !self.writer.retired() && state.binding.as_ref() == Some(binding) {
            state.rest_profile_tick.get_or_insert(tick);
        }
        Ok(())
    }
    pub(crate) fn take_rest_profile(
        &self,
        account: &str,
        character: u16,
    ) -> Result<Option<i64>, StoreError> {
        let mut state = self.state.lock().map_err(|_| StoreError::Unavailable)?;
        if self.writer.retired()
            || !state
                .binding
                .as_ref()
                .is_some_and(|b| b.account == account && b.character == character)
        {
            return Ok(None);
        }
        Ok(state.rest_profile_tick.take())
    }
    pub(crate) fn binding(&self) -> Result<Option<OwnerBinding>, StoreError> {
        if self.writer.retired() {
            return Ok(None);
        }
        Ok(self
            .state
            .lock()
            .map_err(|_| StoreError::Unavailable)?
            .binding
            .clone())
    }
    /// Called only at the source command gate, using the existing online
    /// character→peer map as the sole selection authority.
    pub(crate) fn bind(&self, binding: Option<(&str, u16)>) -> Result<(), StoreError> {
        let mut state = self.state.lock().map_err(|_| StoreError::Unavailable)?;
        let offered = if self.writer.retired() { None } else { binding };
        if state
            .binding
            .as_ref()
            .map(|b| (b.account.as_str(), b.character))
            == offered
        {
            return Ok(());
        }
        state.generation = state
            .generation
            .checked_add(1)
            .ok_or(StoreError::Unavailable)?;
        let generation = state.generation;
        state.rest_profile_tick = None;
        state.warm_adventure_selection = None;
        state.chat_ready = false;
        state.guild_update = None;
        state.beast = None;
        state.adventure_actor = None;
        state.adventure_group_update = None;
        state.binding = offered.map(|(account, character)| OwnerBinding {
            account: account.to_owned(),
            character,
            generation,
        });
        Ok(())
    }
    pub(crate) fn retire(&self) {
        self.writer.retire();
        if let Ok(mut state) = self.state.lock() {
            state.binding = None;
            state.adventure = None;
            state.warm_adventure_selection = None;
            state.rest_profile_tick = None;
            state.chat_ready = false;
            state.guild_update = None;
            state.beast = None;
            state.adventure_actor = None;
            state.adventure_group_update = None;
        }
    }
    /// Visual actions are bound to the currently selected owner generation.
    pub(crate) fn beast_action(
        &self,
        binding: &OwnerBinding,
        row: &CharacterRecord,
        action: u8,
        now: i64,
        tick: i64,
    ) -> Result<crate::town_beast::Transition, StoreError> {
        let mut state = self.state.lock().map_err(|_| StoreError::Unavailable)?;
        let eligible = !self.writer.retired()
            && state.binding.as_ref() == Some(binding)
            && binding.account == row.account_id
            && binding.character == row.id;
        crate::town_beast::apply(&mut state.beast, row, eligible, action, now, tick)
    }

    pub(crate) fn beast_appearance(
        &self,
        binding: &OwnerBinding,
        row: &CharacterRecord,
        now: i64,
    ) -> Result<(u8, u8), StoreError> {
        let mut state = self.state.lock().map_err(|_| StoreError::Unavailable)?;
        if self.writer.retired()
            || state.binding.as_ref() != Some(binding)
            || binding.account != row.account_id
            || binding.character != row.id
        {
            return Ok((0, u8::MAX));
        }
        if crate::town_beast::discard_changed(&mut state.beast, row, now).is_err() {
            state.beast = None;
        }
        Ok(crate::town_beast::appearance(row, state.beast, true, now).unwrap_or((0, u8::MAX)))
    }
    /// Updated under the source command gate after authoritative selection
    /// and phase changes. A bound roster socket is not eligible for chat.
    pub(crate) fn set_chat_ready(&self, ready: bool) -> Result<(), StoreError> {
        let mut state = self.state.lock().map_err(|_| StoreError::Unavailable)?;
        state.chat_ready = ready && state.binding.is_some() && !self.writer.retired();
        Ok(())
    }
    pub(crate) fn chat_binding(&self) -> Result<Option<OwnerBinding>, StoreError> {
        let state = self.state.lock().map_err(|_| StoreError::Unavailable)?;
        Ok(if state.chat_ready && !self.writer.retired() {
            state.binding.clone()
        } else {
            None
        })
    }
    /// Deliver only to the same owner generation that passed recipient
    /// resolution and privacy checks; never reuse a switched socket.
    pub(crate) fn publish_named_chat(
        &self,
        binding: &OwnerBinding,
        body: &[u8],
    ) -> io::Result<bool> {
        let state = self
            .state
            .lock()
            .map_err(|_| io::Error::other("online chat state"))?;
        if !state.chat_ready || state.binding.as_ref() != Some(binding) || self.writer.retired() {
            return Ok(false);
        }
        self.writer.write_packet(
            MessageKey {
                class: 0,
                opcode: crate::private_chat::NAMED_NOTICE,
            },
            body,
            false,
        )?;
        Ok(true)
    }

    pub(crate) fn publish_public_chat(
        &self,
        binding: &OwnerBinding,
        body: &[u8],
    ) -> io::Result<bool> {
        let state = self
            .state
            .lock()
            .map_err(|_| io::Error::other("online chat state"))?;
        if !state.chat_ready || state.binding.as_ref() != Some(binding) || self.writer.retired() {
            return Ok(false);
        }
        self.writer.write_packet(
            MessageKey {
                class: 0,
                opcode: crate::private_chat::ORDINARY_NOTICE,
            },
            body,
            false,
        )?;
        Ok(true)
    }
    /// Only the verified ordinary horn Town recipient on this local server.
    /// No generic opcode, cross-server endpoint or external publication API.
    pub(crate) fn ordinary_horn_binding(&self) -> Result<Option<OwnerBinding>, StoreError> {
        let state = self.state.lock().map_err(|_| StoreError::Unavailable)?;
        Ok(state
            .binding
            .as_ref()
            .filter(|binding| {
                state.chat_ready
                    && !self.writer.retired()
                    && state.adventure_actor.as_ref().is_some_and(|view| {
                        view.phase == "Town"
                            && view.selected.id == binding.character
                            && view.selected.account_id == binding.account
                    })
            })
            .cloned())
    }
    pub(crate) fn publish_ordinary_horn(
        &self,
        binding: &OwnerBinding,
        body: &[u8],
    ) -> io::Result<bool> {
        let state = self
            .state
            .lock()
            .map_err(|_| io::Error::other("online horn state"))?;
        if body.first() != Some(&crate::ordinary_horn::KIND)
            || !state.chat_ready
            || state.binding.as_ref() != Some(binding)
            || self.writer.retired()
            || !state.adventure_actor.as_ref().is_some_and(|view| {
                view.phase == "Town"
                    && view.selected.id == binding.character
                    && view.selected.account_id == binding.account
            })
        {
            return Ok(false);
        }
        self.writer.write_packet(
            MessageKey {
                class: 0,
                opcode: 118,
            },
            body,
            false,
        )?;
        Ok(true)
    }
    pub(crate) fn publish_guild(
        &self,
        binding: &OwnerBinding,
        packets: &[EntryPacket],
        update: Option<GuildPeerUpdate>,
    ) -> io::Result<bool> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| io::Error::other("online guild state"))?;
        if state.binding.as_ref() != Some(binding) || self.writer.retired() {
            return Ok(false);
        }
        if let Some(update) = update {
            if update.row.id != binding.character
                || update.row.account_id != binding.account
                || update.snapshot.account.id != binding.account
                || !update
                    .snapshot
                    .characters
                    .iter()
                    .any(|row| row == &update.row)
            {
                return Err(io::Error::other("guild update owner mismatch"));
            }
            state.guild_update = Some(update);
        }
        for packet in packets {
            self.writer.write_packet(
                MessageKey {
                    class: packet.class,
                    opcode: packet.opcode,
                },
                &packet.body,
                packet.compressed,
            )?;
        }
        Ok(true)
    }
    pub(crate) fn take_guild_update(
        &self,
        binding: &OwnerBinding,
    ) -> Result<Option<GuildPeerUpdate>, StoreError> {
        let mut state = self.state.lock().map_err(|_| StoreError::Unavailable)?;
        if state.binding.as_ref() != Some(binding) || self.writer.retired() {
            return Ok(None);
        }
        Ok(state.guild_update.take())
    }
    /// Friend lists belong to the watcher, not the character being watched.
    /// Bind delivery to the watcher's same owner generation.
    pub(crate) fn publish_role_friends(
        &self,
        binding: &OwnerBinding,
        body: &[u8],
    ) -> io::Result<bool> {
        let state = self
            .state
            .lock()
            .map_err(|_| io::Error::other("online friend state"))?;
        if state.binding.as_ref() != Some(binding) || self.writer.retired() {
            return Ok(false);
        }
        self.writer.write_packet(
            MessageKey {
                class: 0,
                opcode: 273,
            },
            body,
            false,
        )?;
        Ok(true)
    }
    /// Source ShareChallenges sends the complete changed account list to
    /// each currently bound sibling, not a per-role receipt or foreign peer.
    pub(crate) fn share_day_challenges(
        &self,
        binding: &OwnerBinding,
        body: &[u8],
    ) -> io::Result<bool> {
        let mut state = self
            .state
            .lock()
            .map_err(|_| io::Error::other("online publication state"))?;
        if state.binding.as_ref() != Some(binding) || self.writer.retired() {
            return Ok(false);
        }
        let Some(cache) = state
            .adventure
            .as_mut()
            .filter(|c| c.owner == binding.character)
        else {
            return Ok(false);
        };
        if cache.challenges == body {
            return Ok(false);
        }
        self.writer.write_packet(
            MessageKey {
                class: 0,
                opcode: 1763,
            },
            body,
            false,
        )?;
        cache.challenges = body.to_vec();
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Read, net::TcpListener, thread, time::Duration};
    #[test]
    fn shared_handles_allocate_one_sequence_cursor() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let (server, _) = listener.accept().unwrap();
        let first = SharedWriter::new(server).unwrap();
        let second = first.clone();
        let a = thread::spawn(move || {
            for i in 0..100u16 {
                first
                    .write_packet(
                        MessageKey {
                            class: 0,
                            opcode: 1331,
                        },
                        &i.to_le_bytes(),
                        false,
                    )
                    .unwrap();
            }
        });
        let b = thread::spawn(move || {
            for i in 100..200u16 {
                second
                    .write_packet(
                        MessageKey {
                            class: 0,
                            opcode: 13,
                        },
                        &i.to_le_bytes(),
                        false,
                    )
                    .unwrap();
            }
        });
        let mut payloads = std::collections::BTreeSet::new();
        for sequence in 0..200u16 {
            let mut header = [0; 16];
            client.read_exact(&mut header).unwrap();
            assert_eq!(u32::from_le_bytes(header[3..7].try_into().unwrap()), 18);
            assert_eq!(
                u16::from_le_bytes(header[11..13].try_into().unwrap()),
                sequence
            );
            let mut body = [0; 2];
            client.read_exact(&mut body).unwrap();
            let mut checked = header[11..].to_vec();
            checked.extend(body);
            assert_eq!(
                u32::from_le_bytes(header[7..11].try_into().unwrap()),
                dof100_wire::checksum(&checked)
            );
            assert!(payloads.insert(u16::from_le_bytes(body)));
        }
        a.join().unwrap();
        b.join().unwrap();
        assert_eq!(payloads.len(), 200);
    }
}

#[cfg(test)]
pub(crate) mod source_transport_fixture {
    use super::*;
    use std::net::SocketAddr;

    struct WriteCut {
        peer: SocketAddr,
        remaining: usize,
        key: MessageKey,
        compressed: bool,
        fired: bool,
        actual_error: Option<io::ErrorKind>,
        attempted_frame: Option<Vec<u8>>,
        adventure_prefix: Option<AdventureSession>,
    }

    static CUT: Mutex<Option<WriteCut>> = Mutex::new(None);

    pub(crate) fn arm(peer: SocketAddr, prefix_frames: usize, key: MessageKey, compressed: bool) {
        assert!(peer.ip().is_loopback());
        let mut slot = CUT.lock().unwrap();
        assert!(slot.is_none());
        *slot = Some(WriteCut {
            peer,
            remaining: prefix_frames,
            key,
            compressed,
            fired: false,
            actual_error: None,
            attempted_frame: None,
            adventure_prefix: None,
        });
    }

    pub(super) fn before_write(
        socket: &TcpStream,
        key: MessageKey,
        body: &[u8],
        compressed: bool,
        sequence: u16,
    ) -> bool {
        let mut slot = CUT.lock().unwrap();
        let Some(cut) = slot.as_mut() else {
            return false;
        };
        if socket.peer_addr().ok() != Some(cut.peer) || cut.fired {
            return false;
        }
        if cut.remaining > 0 {
            cut.remaining -= 1;
            return false;
        }
        assert_eq!(
            key, cut.key,
            "actual source C4 failed packet key and ordinal"
        );
        assert_eq!(
            compressed, cut.compressed,
            "actual source C4 transport type"
        );
        // Break the real accepted socket's write side; the original
        // NativeServerWriter still attempts the OS write. Production builds
        // do not contain this state or any control entry point.
        cut.attempted_frame = Some(
            dof100_wire::encode_native_server_packet(
                key,
                if compressed { 0 } else { sequence },
                body,
                compressed,
            )
            .unwrap(),
        );
        socket.shutdown(Shutdown::Write).unwrap();
        cut.fired = true;
        true
    }

    pub(super) fn record_write(result: &io::Result<()>) {
        let mut slot = CUT.lock().unwrap();
        let cut = slot.as_mut().unwrap();
        assert!(cut.fired);
        cut.actual_error = Some(
            result
                .as_ref()
                .expect_err("OS write must actually fail")
                .kind(),
        );
    }

    pub(crate) fn reset() {
        if let Ok(mut slot) = CUT.lock() {
            *slot = None;
        }
    }
    /// Observe only the real helper's cache immediately before its shared
    /// writes. This test-only field never changes the cache or send outcome.
    pub(crate) fn observe_adventure_prefix(cache: &AdventureSession) {
        if let Some(cut) = CUT.lock().unwrap().as_mut() {
            cut.adventure_prefix = Some(cache.clone());
        }
    }

    pub(crate) fn finish() -> (io::ErrorKind, Vec<u8>) {
        let (error, frame, _) = finish_with_adventure();
        (error, frame)
    }
    pub(crate) fn finish_with_adventure() -> (io::ErrorKind, Vec<u8>, Option<AdventureSession>) {
        let cut = CUT
            .lock()
            .unwrap()
            .take()
            .expect("test transport cut armed");
        assert!(cut.fired && cut.remaining == 0);
        (
            cut.actual_error.expect("actual socket write result"),
            cut.attempted_frame.expect("actual encoded attempted frame"),
            cut.adventure_prefix,
        )
    }
}

#[cfg(test)]
mod warm_adventure_peer_tests {
    use super::*;

    fn row() -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "synthetic-owner".into(),
            slot: 0,
            name: "synthetic-role".into(),
            level: 1,
            job: 9,
            state_json: "{}".into(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }

    // Pure synthetic token checks only, no role creation, session admission,
    // reward or claim. The real warm views are proved by the native/source TCP test.
    fn view(row: &CharacterRecord) -> WarmAdventurePeer {
        WarmAdventurePeer {
            binding: OwnerBinding {
                account: row.account_id.clone(),
                character: row.id,
                generation: 1,
            },
            selected: warm_selection_digest(row),
            cache: AdventureSession {
                challenge_award_pending: false,
                last_challenge_state: String::new(),
                owner: row.id,
                day: 1,
                progress: crate::adventure_session::AdventureProgress {
                    level: 1,
                    experience: 0,
                    next: 0,
                    capsule: 0,
                    points: 0,
                    point_units: 0,
                    glory: 0,
                    coins: 0,
                    materials: serde_json::Value::Null,
                },
                challenges: vec![],
                mastery_level: 0,
                last_mastery_experience: 0,
            },
        }
    }

    #[test]
    fn selection_digest_rejects_different_runtime_or_identity() {
        let current = row();
        let ready = view(&current);
        assert!(ready.matches_row(&current));
        let mut changed = current.clone();
        changed.state_json = "{\"unrelated\":0}".into();
        assert!(!ready.matches_row(&changed));
        let mut changed = current.clone();
        changed.level = 2;
        assert!(!ready.matches_row(&changed));
        let mut changed = current;
        changed.account_id = "other-synthetic-owner".into();
        assert!(!ready.matches_row(&changed));
    }

    #[test]
    fn generation_and_every_relevant_cache_mismatch_is_rejected() {
        let ready = view(&row());
        assert!(ready.same_view(&ready));
        let mut changed = ready.clone();
        changed.binding.generation += 1;
        assert!(!ready.same_view(&changed));
        let mut changed = ready.clone();
        changed.cache.day += 1;
        assert!(!ready.same_view(&changed));
        let mut changed = ready.clone();
        changed.cache.challenges.push(1);
        assert!(!ready.same_view(&changed));
        let mut changed = ready.clone();
        changed.cache.mastery_level += 1;
        assert!(!ready.same_view(&changed));
        let mut changed = ready.clone();
        changed.cache.last_mastery_experience += 1;
        assert!(!ready.same_view(&changed));
        let mut changed = ready.clone();
        changed.cache.progress.next += 1;
        assert!(!ready.same_view(&changed));
    }
}
