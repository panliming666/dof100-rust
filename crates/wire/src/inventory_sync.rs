//! 已知 N13 主背包及限定 N14 单行布局。其余 143B 是不透明属性投影。
use crate::{MAX_FRAME_LENGTH, MessageKey, SERVER_HEADER_LENGTH, WireError};
pub const ROW_LENGTH: usize = 153;
const MAX_BODY: usize = MAX_FRAME_LENGTH - SERVER_HEADER_LENGTH;
const WORN_TITLE: u32 = 400330062;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InventoryRow153 {
    pub slot: u16,
    pub template: u32,
    pub quantity: u32,
    /// 未解释的属性字段；不能由实际装备模板推断为零。
    pub attributes: [u8; 143],
}
impl InventoryRow153 {
    /// 仅用于原版明确的删除行；MAX/0 且所有属性为零。
    pub fn cleared(slot: u16) -> Self {
        Self {
            slot,
            template: u32::MAX,
            quantity: 0,
            attributes: [0; 143],
        }
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, WireError> {
        if bytes.len() != ROW_LENGTH {
            return Err(WireError::InvalidBodyLength);
        }
        let u16_at = |n| u16::from_le_bytes([bytes[n], bytes[n + 1]]);
        let u32_at = |n| u32::from_le_bytes([bytes[n], bytes[n + 1], bytes[n + 2], bytes[n + 3]]);
        Ok(Self {
            slot: u16_at(0),
            template: u32_at(2),
            quantity: u32_at(6),
            attributes: bytes[10..].try_into().expect("exact row length"),
        })
    }
    pub fn encode(&self) -> [u8; ROW_LENGTH] {
        let mut b = [0; ROW_LENGTH];
        b[..2].copy_from_slice(&self.slot.to_le_bytes());
        b[2..6].copy_from_slice(&self.template.to_le_bytes());
        b[6..10].copy_from_slice(&self.quantity.to_le_bytes());
        b[10..].copy_from_slice(&self.attributes);
        b
    }
    fn valid_item(&self) -> bool {
        self.template > 1 && self.template < u32::MAX && self.quantity > 0
    }
    fn valid_clear(&self) -> bool {
        self.template == u32::MAX && self.quantity == 0 && self.attributes == [0; 143]
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MainBag13 {
    extra_slots: u16,
    rows: Vec<InventoryRow153>,
}
impl MainBag13 {
    pub fn new(extra_slots: u16, rows: Vec<InventoryRow153>) -> Result<Self, WireError> {
        if rows.len() > (MAX_BODY - 5) / ROW_LENGTH || rows.len() > usize::from(u16::MAX) {
            return Err(WireError::FrameTooLarge);
        }
        // 固定钱包行优先，随后按槽严格递增；主快照不得含删除行或重复模板1。
        if rows.len() < 2
            || rows[0].slot != 0
            || rows[0].template != 0
            || rows[1].slot != 1
            || rows[1].template != 1
            || rows.windows(2).any(|w| w[0].slot >= w[1].slot)
            || rows[2..].iter().any(|r| !r.valid_item())
        {
            return Err(WireError::InvalidBodyValue);
        }
        Ok(Self { extra_slots, rows })
    }
    pub fn extra_slots(&self) -> u16 {
        self.extra_slots
    }
    pub fn rows(&self) -> &[InventoryRow153] {
        &self.rows
    }
    fn decode(body: &[u8]) -> Result<Self, WireError> {
        if body.len() < 5 {
            return Err(WireError::InvalidBodyLength);
        }
        if body.len() > MAX_BODY {
            return Err(WireError::FrameTooLarge);
        }
        if body[0] != 0 {
            return Err(WireError::UnsupportedMessage);
        }
        let extra = u16::from_le_bytes([body[1], body[2]]);
        let count = usize::from(u16::from_le_bytes([body[3], body[4]]));
        if count > (MAX_BODY - 5) / ROW_LENGTH {
            return Err(WireError::FrameTooLarge);
        }
        if body.len() != 5 + count * ROW_LENGTH {
            return Err(WireError::InvalidBodyLength);
        }
        let rows = body[5..]
            .chunks_exact(ROW_LENGTH)
            .map(InventoryRow153::decode)
            .collect::<Result<Vec<_>, _>>()?;
        Self::new(extra, rows)
    }
    fn encode(&self) -> Vec<u8> {
        let mut b = Vec::with_capacity(5 + self.rows.len() * ROW_LENGTH);
        b.push(0);
        b.extend(self.extra_slots.to_le_bytes());
        b.extend((self.rows.len() as u16).to_le_bytes());
        for row in &self.rows {
            b.extend(row.encode());
        }
        b
    }
}

/// 不实现完整穿戴 N13（含宠物/护石等），不推断其他容器或外观扩展。
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum InventoryNotification {
    MainBag(MainBag13),
    BagDelta(InventoryRow153),
    WornTitleDelta(InventoryRow153),
}
impl InventoryNotification {
    pub fn key(&self) -> MessageKey {
        MessageKey {
            class: 0,
            opcode: if matches!(self, Self::MainBag(_)) {
                13
            } else {
                14
            },
        }
    }
    pub fn encode(&self) -> Result<Vec<u8>, WireError> {
        match self {
            Self::MainBag(main) => Ok(main.encode()),
            Self::BagDelta(row) => Self::delta(0, row),
            Self::WornTitleDelta(row) => Self::delta(3, row),
        }
    }
    fn delta(container: u8, row: &InventoryRow153) -> Result<Vec<u8>, WireError> {
        let valid = match container {
            0 => row.slot >= 2 && (row.valid_item() || row.valid_clear()),
            3 => {
                row.slot == 13
                    && (row.valid_clear() || (row.template == WORN_TITLE && row.quantity == 1))
            }
            _ => false,
        };
        if !valid {
            return Err(WireError::InvalidBodyValue);
        }
        let mut b = vec![container, 1, 0];
        b.extend(row.encode());
        Ok(b)
    }
    pub fn decode(key: MessageKey, body: &[u8]) -> Result<Self, WireError> {
        match (key.class, key.opcode) {
            (0, 13) => MainBag13::decode(body).map(Self::MainBag),
            (0, 14) => {
                if body.len() != 3 + ROW_LENGTH {
                    return Err(WireError::InvalidBodyLength);
                }
                if body[1..3] != [1, 0] {
                    return Err(WireError::InvalidBodyValue);
                }
                let row = InventoryRow153::decode(&body[3..])?;
                match body[0] {
                    0 => {
                        Self::delta(0, &row)?;
                        Ok(Self::BagDelta(row))
                    }
                    3 => {
                        Self::delta(3, &row)?;
                        Ok(Self::WornTitleDelta(row))
                    }
                    _ => Err(WireError::UnsupportedMessage),
                }
            }
            _ => Err(WireError::UnsupportedMessage),
        }
    }
}
