//! Read-only shape validation for an already obtained ordinary C26/C235
//! successful reply body. No encoder, prepared ACK, or grant authority.
use crate::{CheckedFrame, Direction, NativeDisassemblyKind, NativeDisassemblyRequest, WireError};

/// One original grant row in reply order, NOT a final inventory/account
/// quantity. Several grants may legitimately use the same slot/template.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeDisassemblyGrantRow {
    pub slot: u16,
    pub item: u32,
    pub granted: u32,
}

/// Original C235-only trailing reported values. Not a payment, actual
/// current balance, durability observation or authorization token.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeOwnMachineReplyFields {
    pub reported_gold: u32,
    pub reported_durability: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeDisassemblyReplyShape<'a> {
    raw: &'a [u8],
    grants: Vec<NativeDisassemblyGrantRow>,
    own_machine: Option<NativeOwnMachineReplyFields>,
}
impl<'a> NativeDisassemblyReplyShape<'a> {
    /// The original success builder echoes the original ordered input
    /// slots, list0 and reference. It follows with a count and exactly
    /// ten bytes per granted row; C235 alone adds two u32 fields.
    /// Verify the known builder shape against the original request.
    /// Bytes do not prove the reply was sent by a real current server,
    /// that resources changed, or that any account transaction succeeded.
    pub fn decode(
        request: &NativeDisassemblyRequest<'_>,
        body: &'a [u8],
    ) -> Result<Self, WireError> {
        let slots = request.equipment_slots();
        let echo_end = 2 + 2 * slots.len();
        let header = echo_end + 4;
        if body.len() < header {
            return Err(WireError::InvalidBodyLength);
        }
        let (reference, machine) = match request.kind() {
            NativeDisassemblyKind::Ordinary26 { reference, .. } => (reference, false),
            NativeDisassemblyKind::OwnMachine235 {
                owner_role_candidate,
            } => (owner_role_candidate, true),
        };
        if body[0] != 1
            || usize::from(body[1]) != slots.len()
            || body[echo_end] != 0
            || u16::from_le_bytes([body[echo_end + 1], body[echo_end + 2]]) != reference
            || body[2..echo_end]
                .chunks_exact(2)
                .zip(slots)
                .any(|(pair, &slot)| u16::from_le_bytes([pair[0], pair[1]]) != slot)
        {
            return Err(WireError::InvalidBodyValue);
        }
        let count = usize::from(body[header - 1]);
        let rows_end = header + count * 10;
        if count == 0 || body.len() != rows_end + if machine { 8 } else { 0 } {
            return Err(WireError::InvalidBodyLength);
        }
        let read_u32 = |bytes: &[u8]| u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        let mut grants = Vec::with_capacity(count);
        for row in body[header..rows_end].chunks_exact(10) {
            let slot = u16::from_le_bytes([row[0], row[1]]);
            let item = read_u32(&row[2..6]);
            let granted = read_u32(&row[6..10]);
            // Original committed grant builder admits only nonzero item
            // and positive quantities at most Int32.MaxValue.
            if item == 0 || granted == 0 || granted > i32::MAX as u32 {
                return Err(WireError::InvalidBodyValue);
            }
            grants.push(NativeDisassemblyGrantRow {
                slot,
                item,
                granted,
            });
        }
        let own_machine = machine.then(|| NativeOwnMachineReplyFields {
            reported_gold: read_u32(&body[rows_end..rows_end + 4]),
            reported_durability: read_u32(&body[rows_end + 4..rows_end + 8]),
        });
        Ok(Self {
            raw: body,
            grants,
            own_machine,
        })
    }

    pub fn grants_in_source_order(&self) -> &[NativeDisassemblyGrantRow] {
        &self.grants
    }

    pub fn own_machine_fields(&self) -> Option<NativeOwnMachineReplyFields> {
        self.own_machine
    }

    /// Only the original observed bytes, no synthesized acknowledgement.
    pub fn raw(&self) -> &'a [u8] {
        self.raw
    }

    pub fn inspect(
        request: &NativeDisassemblyRequest<'_>,
        frame: CheckedFrame<'a>,
    ) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        let opcode = match request.kind() {
            NativeDisassemblyKind::Ordinary26 { .. } => 26,
            NativeDisassemblyKind::OwnMachine235 { .. } => 235,
        };
        if view.key().class != 1 || view.key().opcode != opcode {
            return Err(WireError::UnsupportedMessage);
        }
        Self::decode(request, view.body())
    }
}
