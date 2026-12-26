//! Only original literal town fragments. Dynamic producers and committed
//! session admission are required between them; this is not an entry batch.
use crate::store::StoreError;

pub fn pc_room_buff_body(buff: u32, now: i64) -> Result<Vec<u8>, StoreError> {
    if !matches!(buff, 1249 | 1250) {
        return Err(StoreError::InvalidRecord);
    }
    let reset = dof100_domain::FatigueDay::from_unix_seconds(now)
        .ordinal()
        .checked_add(1)
        .and_then(|day| day.checked_mul(86400))
        .and_then(|stamp| stamp.checked_sub(7200))
        .and_then(|stamp| u32::try_from(stamp).ok())
        .ok_or(StoreError::InvalidRecord)?;
    let mut body = vec![1];
    body.extend(buff.to_le_bytes());
    body.extend(reset.to_le_bytes());
    body.extend(0u32.to_le_bytes());
    body.extend(1u32.to_le_bytes());
    Ok(body)
}

#[derive(Clone, Copy)]
pub enum TownLiteral {
    ItemHead13,
    N1437,
    Dungeon537Part0,
    Dungeon537Part1,
    Dungeon537Part2,
    Dungeon537Part3,
    N1617,
    N251,
    Party105,
    N120,
    N172,
    N174,
    N528,
}
impl TownLiteral {
    pub const ALL: [Self; 13] = [
        Self::ItemHead13,
        Self::N1437,
        Self::Dungeon537Part0,
        Self::Dungeon537Part1,
        Self::Dungeon537Part2,
        Self::Dungeon537Part3,
        Self::N1617,
        Self::N251,
        Self::Party105,
        Self::N120,
        Self::N172,
        Self::N174,
        Self::N528,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::ItemHead13 => "ItemHead13",
            Self::N1437 => "Town1437",
            Self::Dungeon537Part0 => "Town537_0",
            Self::Dungeon537Part1 => "Town537_1",
            Self::Dungeon537Part2 => "Town537_2",
            Self::Dungeon537Part3 => "Town537_3",
            Self::N1617 => "Town1617",
            Self::N251 => "Town251",
            Self::Party105 => "TownParty105",
            Self::N120 => "TownOp120Noti",
            Self::N172 => "Town172",
            Self::N174 => "Town174",
            Self::N528 => "Town528",
        }
    }
    pub fn opcode(self) -> u16 {
        match self {
            Self::ItemHead13 => 13,
            Self::N1437 => 1437,
            Self::Dungeon537Part0
            | Self::Dungeon537Part1
            | Self::Dungeon537Part2
            | Self::Dungeon537Part3 => 537,
            Self::N1617 => 1617,
            Self::N251 => 251,
            Self::Party105 => 105,
            Self::N120 => 120,
            Self::N172 => 172,
            Self::N174 => 174,
            Self::N528 => 528,
        }
    }
    pub fn body(self) -> &'static [u8] {
        match self {
            Self::ItemHead13 => include_bytes!("../resources/native-entry/ItemHead13.bin"),
            Self::N1437 => include_bytes!("../resources/native-entry/Town1437.bin"),
            Self::Dungeon537Part0 => include_bytes!("../resources/native-entry/Town537_0.bin"),
            Self::Dungeon537Part1 => include_bytes!("../resources/native-entry/Town537_1.bin"),
            Self::Dungeon537Part2 => include_bytes!("../resources/native-entry/Town537_2.bin"),
            Self::Dungeon537Part3 => include_bytes!("../resources/native-entry/Town537_3.bin"),
            Self::N1617 => include_bytes!("../resources/native-entry/Town1617.bin"),
            Self::N251 => include_bytes!("../resources/native-entry/Town251.bin"),
            Self::Party105 => include_bytes!("../resources/native-entry/TownParty105.bin"),
            Self::N120 => include_bytes!("../resources/native-entry/TownOp120Noti.bin"),
            Self::N172 => include_bytes!("../resources/native-entry/Town172.bin"),
            Self::N174 => include_bytes!("../resources/native-entry/Town174.bin"),
            Self::N528 => include_bytes!("../resources/native-entry/Town528.bin"),
        }
    }
}
pub fn town86_body(actor: u16) -> Vec<u8> {
    let mut body = include_bytes!("../resources/native-entry/Town86.bin").to_vec();
    // Original field is intentionally a single low byte.
    body[1] = actor as u8;
    body
}
pub fn channel1_body(group: u8, channel: u8, now: i64) -> Result<Vec<u8>, StoreError> {
    let mut seconds = u32::try_from(now).map_err(|_| StoreError::InvalidRecord)?;
    let mut body = include_bytes!("../resources/native-entry/SelectOp1_28.bin").to_vec();
    body[7] = group;
    body[9] = channel;
    if seconds >= 1 << 28 {
        for byte in &mut body[13..17] {
            *byte = 0x80 | (seconds & 0x7f) as u8;
            seconds >>= 7;
        }
        body[17] = seconds as u8;
    }
    Ok(body)
}
