//! N2 ordinary roster body for current verified pinned native role projections.
//! No client session, role authority, GB18030 canonical table, or game state.
//! The caller must supply the complete trusted account roster in slot order.
use crate::{MessageKey, WireError};

pub const NATIVE_ROSTER2_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 2,
};
const MAX_ROWS: usize = 50;
const MAX_WORN: usize = 6;
// Same verified canonical creation careers as the closed native role store.
const BRANCH_COUNTS: [u8; 16] = [6, 5, 6, 6, 5, 5, 5, 5, 6, 1, 1, 6, 5, 5, 5, 5];

/// Structural cp54936 byte grammar only. The actual canonical mapping, Unicode
/// whitespace/control, and OrdinalIgnoreCase checks belong to the pinned domain.
fn valid_name_shape(raw: &[u8]) -> bool {
    let mut at = 0;
    let mut nonblank = false;
    while at < raw.len() {
        let b = raw[at];
        if (0x20..=0x7e).contains(&b) {
            nonblank |= b != b' ';
            at += 1;
        } else if (0x81..=0xfe).contains(&b) {
            let Some(&trail) = raw.get(at + 1) else {
                return false;
            };
            if trail.is_ascii_digit() {
                let Some(&third) = raw.get(at + 2) else {
                    return false;
                };
                let Some(&fourth) = raw.get(at + 3) else {
                    return false;
                };
                if !(0x81..=0xfe).contains(&third) || !fourth.is_ascii_digit() {
                    return false;
                }
                at += 4;
            } else if (0x40..=0x7e).contains(&trail) || (0x80..=0xfe).contains(&trail) {
                at += 2;
            } else {
                return false;
            }
            nonblank = true;
        } else {
            return false;
        }
    }
    nonblank
}

/// Projection of one current validated native role, not its immutable birth
/// equipment or a generic actor. Wear positions are already mapped to the
/// original client actor slots by the trusted producer (not bag/internal slots).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeRoster2Row {
    raw_name: Vec<u8>,
    job: u8,
    grow: u8,
    level: u8,
    worn: Vec<(u8, u32)>,
}
impl NativeRoster2Row {
    pub fn new(
        raw_name: Vec<u8>,
        job: u8,
        grow: u8,
        level: u8,
        mut worn: Vec<(u8, u32)>,
    ) -> Result<Self, WireError> {
        if !(1..=12).contains(&raw_name.len()) || worn.len() > MAX_WORN {
            return Err(WireError::InvalidBodyLength);
        }
        if !valid_name_shape(&raw_name)
            || !matches!(level, 1 | 2)
            || !BRANCH_COUNTS
                .get(usize::from(job))
                .is_some_and(|&count| grow < count)
        {
            return Err(WireError::InvalidBodyValue);
        }
        if worn
            .iter()
            .any(|&(slot, item)| !matches!(slot, 12 | 14..=18) || item == 0)
        {
            return Err(WireError::InvalidBodyValue);
        }
        worn.sort_unstable_by_key(|&(slot, _)| slot);
        if worn.windows(2).any(|w| w[0].0 == w[1].0) {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self {
            raw_name,
            job,
            grow,
            level,
            worn,
        })
    }
    pub fn raw_name(&self) -> &[u8] {
        &self.raw_name
    }
    pub fn job(&self) -> u8 {
        self.job
    }
    pub fn grow(&self) -> u8 {
        self.grow
    }
    pub fn level(&self) -> u8 {
        self.level
    }
    pub fn worn(&self) -> &[(u8, u32)] {
        &self.worn
    }
}

/// Exact ordered ordinary roster body with a bounded current native profile.
/// The display index is list order, not persistent role ID or physical slot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeRoster2 {
    capacity: u16,
    rows: Vec<NativeRoster2Row>,
}
impl NativeRoster2 {
    /// Configured slots are already normalized by the trusted role store.
    /// A reduced limit cannot hide present roles; capacity=max(count, limit).
    pub fn new(configured_slots: u16, rows: Vec<NativeRoster2Row>) -> Result<Self, WireError> {
        if usize::from(configured_slots) > MAX_ROWS || rows.len() > MAX_ROWS {
            return Err(WireError::InvalidBodyLength);
        }
        if rows
            .iter()
            .enumerate()
            .any(|(i, row)| rows[..i].iter().any(|old| old.raw_name == row.raw_name))
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self {
            capacity: configured_slots.max(rows.len() as u16),
            rows,
        })
    }
    pub fn capacity(&self) -> u16 {
        self.capacity
    }
    pub fn rows(&self) -> &[NativeRoster2Row] {
        &self.rows
    }
    /// Infallible once validated, so the application can prepare this complete
    /// body before commit and publish the already prepared bytes after success.
    pub fn encode_body(&self) -> Vec<u8> {
        let count = self.rows.len() as u16;
        let mut body = vec![2, count as u8, 5];
        body.extend(self.capacity.to_le_bytes());
        body.extend(self.capacity.to_le_bytes());
        body.extend(count.to_le_bytes());
        body.extend(0u32.to_le_bytes());
        body.extend(count.to_le_bytes());
        for (index, row) in self.rows.iter().enumerate() {
            body.extend((index as u16).to_le_bytes());
            body.extend((row.raw_name.len() as u32).to_le_bytes());
            body.extend(&row.raw_name);
            body.extend([
                0,
                0,
                row.job,
                row.grow,
                row.level,
                0,
                0,
                row.worn.len() as u8,
            ]);
            for &(slot, item) in &row.worn {
                body.push(slot);
                body.extend(item.to_le_bytes());
                body.extend([0; 20]);
            }
            // Exact Packets.Roster fixed row tail; no unsupported field invented.
            let mut tail = [0; 68];
            tail[36] = 4;
            tail[63] = 1;
            body.extend(tail);
        }
        body.extend([1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        body
    }
    pub fn encode(&self) -> Vec<u8> {
        self.encode_body()
    }
}
