//! Original list0 C26/C235 disassembly request syntax only.
//! No equipment eligibility, extraction, machine/fee, reward or ACK.
use crate::{CheckedFrame, Direction, WireError};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeDisassemblyKind {
    /// Original C26 reference: FFFF means ordinary NPC, other values
    /// are only an extractor-slot candidate. Bytes3..6 are not read by
    /// this original handler; keep them opaque.
    Ordinary26 {
        reference: u16,
        opaque_middle: [u8; 4],
    },
    /// Original C235 references an own-machine owner role; this wire
    /// field has no authority to use that machine or select a role.
    OwnMachine235 { owner_role_candidate: u16 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeDisassemblyRequest<'a> {
    raw: &'a [u8],
    kind: NativeDisassemblyKind,
    slots: Vec<u16>,
}
impl<'a> NativeDisassemblyRequest<'a> {
    /// Closed original valid-list0 selection: exact 8+2n or 4+2n,
    /// n=1..56, unique slots9..64. C26 list47 has a separate handler
    /// and is not interpreted here. Current player, target instance,
    /// category, lock, owner, machine and saved outcomes are external.
    pub fn decode(opcode: u16, body: &'a [u8]) -> Result<Self, WireError> {
        let (start, list_offset, reference_offset) = match opcode {
            26 => (8, 0, 1),
            235 => (4, 2, 0),
            _ => return Err(WireError::UnsupportedMessage),
        };
        if body.len() < start {
            return Err(WireError::InvalidBodyLength);
        }
        if body[list_offset] != 0 {
            return Err(WireError::InvalidBodyValue);
        }
        let count = usize::from(body[start - 1]);
        if !(1..=56).contains(&count) || body.len() != start + 2 * count {
            return Err(WireError::InvalidBodyLength);
        }
        let reference = u16::from_le_bytes([body[reference_offset], body[reference_offset + 1]]);
        let kind = if opcode == 26 {
            NativeDisassemblyKind::Ordinary26 {
                reference,
                opaque_middle: [body[3], body[4], body[5], body[6]],
            }
        } else {
            NativeDisassemblyKind::OwnMachine235 {
                owner_role_candidate: reference,
            }
        };
        let mut seen = 0u64;
        let mut slots = Vec::with_capacity(count);
        for pair in body[start..].chunks_exact(2) {
            let slot = u16::from_le_bytes([pair[0], pair[1]]);
            if !(9..=64).contains(&slot) {
                return Err(WireError::InvalidBodyValue);
            }
            let bit = 1u64 << (slot - 9);
            if seen & bit != 0 {
                return Err(WireError::InvalidBodyValue);
            }
            seen |= bit;
            slots.push(slot);
        }
        Ok(Self {
            raw: body,
            kind,
            slots,
        })
    }

    pub fn kind(&self) -> NativeDisassemblyKind {
        self.kind
    }

    pub fn extractor_slot_candidate(&self) -> Option<u16> {
        match self.kind {
            NativeDisassemblyKind::Ordinary26 { reference, .. } if reference != u16::MAX => {
                Some(reference)
            }
            _ => None,
        }
    }

    pub fn equipment_slots(&self) -> &[u16] {
        &self.slots
    }

    /// Original order is retained; no sort/dedup changes request intent.
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    pub fn encode(&self) -> Vec<u8> {
        self.raw.to_vec()
    }

    pub fn inspect(frame: CheckedFrame<'a>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        Self::decode(view.key().opcode, view.body())
    }
}
