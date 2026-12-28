//! Isolated single-player practice room rules from the frozen C# practice branch.
//!
//! No host route, channel, map, network endpoint, character authority, reward,
//! or persistent state is provided here. A future host must independently
//! establish its existing authenticated lobby and owner context before use.

pub const SOURCE_COMMIT: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
pub const SOURCE_BLOB: &str = "b8a595983ad92b90a6532dc9bc055d47282e3dcc";
const PRACTICE_ROOM: u16 = 50000;

/// Observations supplied by the already qualified local lobby. This is not
/// an authentication token or an admission implementation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LobbyContext {
    pub current_player: bool,
    pub town_phase: bool,
    pub channel_type: u8,
    pub town: u32,
    pub area: u8,
    pub level: u8,
    pub in_party: bool,
    pub in_formal_room: bool,
}

impl LobbyContext {
    fn reaches_practice_branch(self) -> bool {
        self.current_player
            && self.town_phase
            && matches!(self.channel_type, 8 | 13)
            && self.town == 10
            && matches!(self.area, 0 | 4)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Difficulty {
    One,
    Two,
    Three,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PracticeMode {
    Standard,
    Difficulty(Difficulty),
}

impl PracticeMode {
    pub fn source_mode(self) -> u8 {
        match self {
            Self::Standard => 6,
            Self::Difficulty(_) => 10,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RoomView {
    pub room: u16,
    pub mode: PracticeMode,
}

/// Semantic publication intents only, not serialized frames. No remote
/// destination, player identity, or transport is part of this domain.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Notice {
    CreateAccepted,
    LocalRoomList(RoomView),
    WaitingRoom(RoomView),
    LocalSeatLeft(RoomView),
    RemovedRoom(RoomView),
    RestoreLobbyArea,
    RestoreLobbyUsers,
    Rejected { command: u16, reason: u8 },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Disposition {
    PassThrough,
    Silent,
    Rejected,
    Created { repeated: bool },
    Exited,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ActivePractice {
    room: RoomView,
    original_request: Vec<u8>,
}

/// Per-local-session practice state, separate from the unimplemented duel
/// lobby mother. It cannot create or join a formal room.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PracticeState {
    active: Option<ActivePractice>,
}

fn recognizes_create(command: u16, request: &[u8]) -> bool {
    command == 50 && request.len() >= 10 && matches!(request[request.len() - 2], 1 | 3)
}

fn valid_mode(context: LobbyContext, request: &[u8]) -> Option<PracticeMode> {
    // Called only after the source creation shape has been recognized.
    let declared = i32::from_le_bytes(request.get(1..5)?.try_into().ok()?);
    let length = usize::try_from(declared).ok().filter(|n| *n <= 128)?;
    if request.first() != Some(&0)
        || request.len() != length + 10
        || request.get(5 + length..8 + length)? != [0, 0, 0]
        || context.level < 50
        || context.in_party
        || context.in_formal_room
    {
        return None;
    }
    match (request[length + 8], request[length + 9]) {
        (1, 0) => Some(PracticeMode::Standard),
        (3, difficulty) if context.area == 4 => {
            let difficulty = match difficulty {
                1 => Difficulty::One,
                2 => Difficulty::Two,
                3 => Difficulty::Three,
                _ => return None,
            };
            Some(PracticeMode::Difficulty(difficulty))
        }
        _ => None,
    }
}

impl PracticeState {
    pub fn room(&self) -> Option<RoomView> {
        self.active.as_ref().map(|active| active.room)
    }

    pub fn active(&self) -> bool {
        self.active.is_some()
    }

    /// Original local practice branch. Unrecognized commands are not consumed
    /// or authorized by this module. The caller retains all existing routing
    /// and ownership checks, and no host invokes this module yet.
    ///
    /// The publisher is an isolated intent callback. Its failures leave the
    /// exact state transition prefix: a create adopts before its two notices,
    /// an exit clears only after waiting/seat-left/removed all succeed.
    pub fn apply<E>(
        &mut self,
        context: LobbyContext,
        command: u16,
        request: &[u8],
        mut publish: impl FnMut(Notice) -> Result<(), E>,
    ) -> Result<Disposition, E> {
        if !context.reaches_practice_branch() {
            return Ok(Disposition::PassThrough);
        }
        let rejection = Notice::Rejected {
            command,
            reason: 19,
        };
        if recognizes_create(command, request) {
            let Some(mode) = valid_mode(context, request) else {
                publish(rejection)?;
                return Ok(Disposition::Rejected);
            };
            if self
                .active
                .as_ref()
                .is_some_and(|active| active.original_request.as_slice() != request)
            {
                publish(rejection)?;
                return Ok(Disposition::Rejected);
            }
            let repeated = self.active.is_some();
            let room = RoomView {
                room: PRACTICE_ROOM,
                mode,
            };
            self.active = Some(ActivePractice {
                room,
                original_request: request.to_vec(),
            });
            publish(Notice::CreateAccepted)?;
            publish(Notice::LocalRoomList(room))?;
            return Ok(Disposition::Created { repeated });
        }
        let Some(room) = self.room() else {
            return Ok(Disposition::PassThrough);
        };
        if command == 52 && request == [0, 254] {
            publish(Notice::WaitingRoom(room))?;
            publish(Notice::LocalSeatLeft(room))?;
            publish(Notice::RemovedRoom(room))?;
            self.active = None;
            publish(Notice::RestoreLobbyArea)?;
            publish(Notice::RestoreLobbyUsers)?;
            return Ok(Disposition::Exited);
        }
        if command == 1279 {
            // The original local callback grants no authoritative award.
            return Ok(Disposition::Silent);
        }
        if (50..=59).contains(&command) {
            publish(rejection)?;
            return Ok(Disposition::Rejected);
        }
        // Formal-room restrictions belong to their own, unopened mother.
        Ok(Disposition::PassThrough)
    }

    /// The practice portion of original disconnect cleanup. No reward,
    /// formal-room notification, or database state is generated.
    pub fn clear_on_disconnect(&mut self) {
        self.active = None;
    }
}
