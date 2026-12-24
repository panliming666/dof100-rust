//! Original ordinary battle-pass N1850 / N1851 body layouts; no network dispatch or N1852.
use crate::{MessageKey, WireError};

pub const BATTLE_PASS1850_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 1850,
};
pub const BATTLE_PASS1851_KEY: MessageKey = MessageKey {
    class: 0,
    opcode: 1851,
};
pub const BATTLE_PASS1850_BYTES: usize = 21;
pub const BATTLE_PASS1851_BYTES: usize = 529;
const ROW_BYTES: usize = 12;
const ROW_COUNT: usize = 44;
const WEEKLY_LIMIT: usize = 3;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OrdinaryBattlePass1850 {
    level: u8,
    experience: u32,
}

impl OrdinaryBattlePass1850 {
    pub fn new(level: u8, experience: u32) -> Result<Self, WireError> {
        if !(1..=100).contains(&level) || experience > i32::MAX as u32 {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { level, experience })
    }

    pub fn encode(self) -> [u8; BATTLE_PASS1850_BYTES] {
        let mut body = [0; BATTLE_PASS1850_BYTES];
        // Only ordinary qualification is supported; premium and all reserved bytes stay zero.
        body[4..8].copy_from_slice(&u32::from(self.level).to_le_bytes());
        body[8..12].copy_from_slice(&self.experience.to_le_bytes());
        body
    }

    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        if body.len() != BATTLE_PASS1850_BYTES {
            return Err(WireError::InvalidBodyLength);
        }
        if body[..4] != [0; 4] || body[12..] != [0; 9] {
            return Err(WireError::InvalidBodyValue);
        }
        let level = u32::from_le_bytes(body[4..8].try_into().expect("checked body length"));
        let level = u8::try_from(level).map_err(|_| WireError::InvalidBodyValue)?;
        let experience = u32::from_le_bytes(body[8..12].try_into().expect("checked body length"));
        Self::new(level, experience)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BattlePass1851Row {
    pub id: u16,
    pub count: u32,
    pub ready: bool,
    pub claimed: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrdinaryBattlePass1851 {
    rows: [BattlePass1851Row; ROW_COUNT],
}

impl OrdinaryBattlePass1851 {
    /// Rows are already ordered by actual domain rotation: daily6, weekly6, seasonal32.
    /// This boundary validates layout only; the trusted application validates the actual catalog.
    pub fn new(rows: [BattlePass1851Row; ROW_COUNT]) -> Result<Self, WireError> {
        if rows.iter().enumerate().any(|(i, row)| {
            row.id == 0
                || row.count > i32::MAX as u32
                || (row.claimed && !row.ready)
                || rows[..i].iter().any(|other| other.id == row.id)
        }) || rows[6..12].iter().filter(|row| row.claimed).count() > WEEKLY_LIMIT
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { rows })
    }

    pub fn rows(&self) -> &[BattlePass1851Row; ROW_COUNT] {
        &self.rows
    }

    pub fn encode(&self) -> [u8; BATTLE_PASS1851_BYTES] {
        let mut body = [0; BATTLE_PASS1851_BYTES];
        for (row, bytes) in self
            .rows
            .iter()
            .zip(body[..528].chunks_exact_mut(ROW_BYTES))
        {
            bytes[..2].copy_from_slice(&row.id.to_le_bytes());
            bytes[4..8].copy_from_slice(&row.count.to_le_bytes());
            bytes[8] = u8::from(row.ready);
            bytes[9] = u8::from(row.claimed);
        }
        body[528] =
            u8::from(self.rows[6..12].iter().filter(|row| row.claimed).count() >= WEEKLY_LIMIT);
        body
    }

    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        if body.len() != BATTLE_PASS1851_BYTES {
            return Err(WireError::InvalidBodyLength);
        }
        let mut rows = [BattlePass1851Row {
            id: 0,
            count: 0,
            ready: false,
            claimed: false,
        }; ROW_COUNT];
        for (row, bytes) in rows.iter_mut().zip(body[..528].chunks_exact(ROW_BYTES)) {
            if bytes[2..4] != [0; 2] || bytes[10..12] != [0; 2] || bytes[8] > 1 || bytes[9] > 1 {
                return Err(WireError::InvalidBodyValue);
            }
            *row = BattlePass1851Row {
                id: u16::from_le_bytes([bytes[0], bytes[1]]),
                count: u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
                ready: bytes[8] == 1,
                claimed: bytes[9] == 1,
            };
        }
        let result = Self::new(rows)?;
        if body[528] != result.encode()[528] {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_status_golden_vector_and_bad_fields() {
        let status = OrdinaryBattlePass1850::new(5, 500).unwrap();
        let golden = [
            0, 0, 0, 0, 5, 0, 0, 0, 244, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        ];
        assert_eq!(status.encode(), golden);
        assert_eq!(OrdinaryBattlePass1850::decode(&golden), Ok(status));
        for offset in [0, 1, 3, 7, 11, 20] {
            let mut bad = golden;
            bad[offset] = 255;
            assert!(OrdinaryBattlePass1850::decode(&bad).is_err());
        }
        assert!(OrdinaryBattlePass1850::decode(&golden[..20]).is_err());
        assert!(OrdinaryBattlePass1850::new(0, 0).is_err());
        assert!(OrdinaryBattlePass1850::new(101, 0).is_err());
        assert!(OrdinaryBattlePass1850::new(100, i32::MAX as u32 + 1).is_err());
    }

    #[test]
    fn rows_keep_fixed_order_and_weekly_limit_at_last_byte() {
        let mut rows = std::array::from_fn(|i| BattlePass1851Row {
            id: (90 - i) as u16,
            count: 0,
            ready: false,
            claimed: false,
        });
        rows[0] = BattlePass1851Row {
            id: 90,
            count: 0x0102,
            ready: true,
            claimed: true,
        };
        for row in &mut rows[6..9] {
            row.count = 1;
            row.ready = true;
            row.claimed = true;
        }
        let message = OrdinaryBattlePass1851::new(rows).unwrap();
        let body = message.encode();
        assert_eq!(&body[..12], &[90, 0, 0, 0, 2, 1, 0, 0, 1, 1, 0, 0]);
        assert_eq!(&body[72..84], &[84, 0, 0, 0, 1, 0, 0, 0, 1, 1, 0, 0]);
        assert_eq!(&body[516..528], &[47, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(body[528], 1);
        assert_eq!(OrdinaryBattlePass1851::decode(&body), Ok(message));
        for offset in [2, 3, 8, 9, 10, 11, 528] {
            let mut bad = body;
            bad[offset] = 2;
            assert!(OrdinaryBattlePass1851::decode(&bad).is_err());
        }
        let mut bad = body;
        bad[528] = 0;
        assert!(OrdinaryBattlePass1851::decode(&bad).is_err());
        assert!(OrdinaryBattlePass1851::decode(&body[..528]).is_err());
        rows[9].ready = true;
        rows[9].claimed = true;
        assert!(OrdinaryBattlePass1851::new(rows).is_err());
    }
}
