//! Source-proven ordinary manual C23 reply body shape. No payment,
//! repair execution, receipt or complete notification sequence.
use crate::{MessageKey, WireError};

pub const NATIVE_ORDINARY_REPAIR_ACK23_KEY: MessageKey = MessageKey {
    class: 1,
    opcode: 23,
};
/// Actual C# isolated old-row duplicate/quantity rejection body, not a
/// decision to reject an arbitrary current request.
pub const NATIVE_ORDINARY_REPAIR_FAIL17_BODY: [u8; 3] = [0, 17, 0];
const BODY_BYTES: usize = 10;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeOrdinaryRepairReplyTarget {
    /// Exact already observed ordinary equipment bag slot.
    Bag(u16),
    /// The existing six original starter worn *actor* slots only.
    WornStarter(u16),
    /// Original ordinary all: list0, target FFFF.
    All,
}

/// Explicit reported current gold and target. A source already-full
/// response may have no save; a successful paid repair requires an actual
/// committed before/after transaction. This object proves neither.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeOrdinaryRepairReplyFacts {
    pub gold_after: u32,
    pub target: NativeOrdinaryRepairReplyTarget,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeOrdinaryRepairReplyShape {
    facts: NativeOrdinaryRepairReplyFacts,
}

impl NativeOrdinaryRepairReplyShape {
    pub fn from_observed(facts: NativeOrdinaryRepairReplyFacts) -> Result<Self, WireError> {
        use NativeOrdinaryRepairReplyTarget as T;
        let valid = match facts.target {
            T::Bag(slot) => (3..=64).contains(&slot),
            T::WornStarter(actor) => matches!(actor, 12 | 14 | 15 | 16 | 17 | 18),
            T::All => true,
        };
        if !valid || facts.gold_after > i32::MAX as u32 {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { facts })
    }

    pub fn facts(self) -> NativeOrdinaryRepairReplyFacts {
        self.facts
    }

    /// Original Packets.RepairSuccess builder (10B). Unknown item deltas,
    /// account services, coupons and actual response sequencing not here.
    pub fn encode_body(self) -> [u8; BODY_BYTES] {
        use NativeOrdinaryRepairReplyTarget as T;
        let (list, slot) = match self.facts.target {
            T::Bag(slot) => (0, slot),
            T::WornStarter(actor) => (3, actor),
            T::All => (0, u16::MAX),
        };
        let mut body = [0; BODY_BYTES];
        body[0] = 1;
        body[1..5].copy_from_slice(&self.facts.gold_after.to_le_bytes());
        body[5] = list;
        body[6..8].copy_from_slice(&slot.to_le_bytes());
        body
    }

    /// Decode only the known standalone shape from observed bytes.
    pub fn decode_body(body: &[u8]) -> Result<Self, WireError> {
        use NativeOrdinaryRepairReplyTarget as T;
        if body.len() != BODY_BYTES {
            return Err(WireError::InvalidBodyLength);
        }
        let slot = u16::from_le_bytes([body[6], body[7]]);
        let target = match (body[5], slot) {
            (0, u16::MAX) => T::All,
            (0, slot) => T::Bag(slot),
            (3, actor) => T::WornStarter(actor),
            _ => return Err(WireError::InvalidBodyValue),
        };
        let shape = Self::from_observed(NativeOrdinaryRepairReplyFacts {
            gold_after: u32::from_le_bytes(body[1..5].try_into().expect("checked shape")),
            target,
        })?;
        if shape.encode_body().as_slice() != body {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(shape)
    }
}
