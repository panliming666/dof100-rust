//! Ordinary C# initial self-only N23 and N24 body projections.
//! A trusted host must separately establish current role and location.
//! These bytes neither select a role nor establish Town or online presence,
//! nor enumerate other users in an area.
use crate::{MessageKey, WireError};

pub const NATIVE_USER_AREA23_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 23,
};
pub const NATIVE_AREA_USERS_SELF24_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 24,
};
pub const NATIVE_USER_AREA23_BYTES: usize = 13;
pub const NATIVE_AREA_USERS_SELF24_BYTES: usize = 16;

/// Explicit observations of one current selected role and its ordinary
/// initial placement. This value is not itself an authorization or a
/// committed selection receipt. There is no inferred initial location.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OrdinaryTownSelfFacts {
    pub ordinary_channel: bool,
    pub channel_type: u8,
    pub role_id: u64,
    pub town: u32,
    pub area: u32,
    pub x: u16,
    pub y: u16,
    pub direction: u8,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedOrdinaryTownSelf {
    area23: [u8; NATIVE_USER_AREA23_BYTES],
    self24: [u8; NATIVE_AREA_USERS_SELF24_BYTES],
}
impl PreparedOrdinaryTownSelf {
    /// Only the actual ordinary initial room observed in the C# entry oracle.
    /// Both bodies derive from the exact same role and placement facts.
    /// The N24 self row is the first self projection, not a complete census.
    pub fn new(facts: Option<OrdinaryTownSelfFacts>) -> Result<Self, WireError> {
        let facts = facts.ok_or(WireError::InvalidBodyValue)?;
        if !facts.ordinary_channel
            || (
                facts.channel_type,
                facts.town,
                facts.area,
                facts.x,
                facts.y,
                facts.direction,
            ) != (22, 38, 1, 450, 234, 5)
            || facts.role_id == 0
        {
            return Err(WireError::InvalidBodyValue);
        }
        let role = u16::try_from(facts.role_id).map_err(|_| WireError::InvalidBodyValue)?;
        let area = u8::try_from(facts.area).map_err(|_| WireError::InvalidBodyValue)?;
        let mut area23 = [0; NATIVE_USER_AREA23_BYTES];
        area23[..2].copy_from_slice(&role.to_le_bytes());
        area23[2..6].copy_from_slice(&facts.town.to_le_bytes());
        area23[6] = area;
        area23[7..9].copy_from_slice(&facts.x.to_le_bytes());
        area23[9..11].copy_from_slice(&facts.y.to_le_bytes());
        area23[11] = facts.direction;
        let mut self24 = [0; NATIVE_AREA_USERS_SELF24_BYTES];
        self24[..4].copy_from_slice(&facts.town.to_le_bytes());
        self24[4] = area;
        self24[5..7].copy_from_slice(&1u16.to_le_bytes());
        self24[7..9].copy_from_slice(&role.to_le_bytes());
        self24[9..11].copy_from_slice(&facts.x.to_le_bytes());
        self24[11..13].copy_from_slice(&facts.y.to_le_bytes());
        self24[13] = facts.direction;
        self24[15] = 1;
        Ok(Self { area23, self24 })
    }
    pub fn user_area23(&self) -> &[u8; NATIVE_USER_AREA23_BYTES] {
        &self.area23
    }
    pub fn area_users_self24(&self) -> &[u8; NATIVE_AREA_USERS_SELF24_BYTES] {
        &self.self24
    }
}
