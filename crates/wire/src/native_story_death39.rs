//! Narrow original ordinary story C39 38-byte request observation.
//! This is not a death, kill/reward decision, object handler or response.
use crate::{CheckedFrame, Direction, WireError};

pub const NATIVE_STORY_DEATH39_BYTES: usize = 38;

/// Exact original QuestObjects.IsObjectReport envelope predicate. It is
/// only a byte shape, not proof of an object, its code, location, or action.
pub fn has_native_quest_object39_shape(body: &[u8]) -> bool {
    body.len() >= 70
        && body[4..6] == [0xff, 0xff]
        && body[6..36].iter().all(|&byte| byte == 0)
        && body[37] == 1
}

/// Exact 38-byte envelope observed in the ordinary story fixture.
/// Other original handlers accept different lengths. Even this parsed
/// shape cannot determine that an actor is hostile, alive, present in
/// the current loaded room, or that the sender is authorized.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeStoryDeath39Request<'a> {
    raw: &'a [u8],
    actor: u16,
}
impl<'a> NativeStoryDeath39Request<'a> {
    pub fn decode(body: &'a [u8]) -> Result<Self, WireError> {
        if body.len() != NATIVE_STORY_DEATH39_BYTES {
            return Err(WireError::InvalidBodyLength);
        }
        let candidate = u32::from_le_bytes([body[0], body[1], body[2], body[3]]);
        let actor = u16::try_from(candidate).map_err(|_| WireError::InvalidBodyValue)?;
        if actor == 0 {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { raw: body, actor })
    }

    pub fn actor_candidate(self) -> u16 {
        self.actor
    }

    /// The original diagnostic reads this wire field, but its presence
    /// does not prove a role, owning account, or authorized killer.
    pub fn reported_owner_field(self) -> u16 {
        u16::from_le_bytes([self.raw[4], self.raw[5]])
    }

    pub fn opaque_tail(self) -> &'a [u8] {
        &self.raw[4..]
    }

    /// The known ordinary fixture has 34 zero bytes after the actor.
    /// Nonzero tails remain preserved; no semantics are assigned to them.
    pub fn has_observed_zero_tail(self) -> bool {
        self.opaque_tail().iter().all(|&byte| byte == 0)
    }

    pub fn raw(self) -> &'a [u8] {
        self.raw
    }

    pub fn encode(self) -> Vec<u8> {
        self.raw.to_vec()
    }

    pub fn inspect(frame: CheckedFrame<'a>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        if view.key().opcode != 39 {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(view.body())
    }
}
