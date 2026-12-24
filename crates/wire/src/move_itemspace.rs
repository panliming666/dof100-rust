//! 原版 C19 的限定消息体布局；字段不表示身份认证，也不代表业务授权。
use crate::WireError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MovePosition {
    pub list: u8,
    pub slot: u16,
    /// 原始物品模板 code（0 或 MAX 表示空）；不是持久实例 ID。
    pub code: u32,
}
impl MovePosition {
    pub fn template(self) -> Option<u32> {
        if self.code == 0 || self.code == u32::MAX {
            None
        } else {
            Some(self.code)
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MoveItemspaceRequest {
    pub source: MovePosition,
    pub count: u32,
    pub destination: MovePosition,
    /// C#处理器读取并用于部分其他路线；本切片不推断含义。
    pub destination_stack: u32,
    pub actor: u32,
    /// 28B 中末尾2B未被基线处理器读取，原样保留，绝不赋予业务含义。
    pub opaque_tail: [u8; 2],
}
fn u16_at(bytes: &[u8], n: usize) -> u16 {
    u16::from_le_bytes([bytes[n], bytes[n + 1]])
}
fn u32_at(bytes: &[u8], n: usize) -> u32 {
    u32::from_le_bytes([bytes[n], bytes[n + 1], bytes[n + 2], bytes[n + 3]])
}
impl MoveItemspaceRequest {
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        if body.len() != 28 {
            return Err(WireError::InvalidBodyLength);
        }
        Ok(Self {
            source: MovePosition {
                list: body[0],
                slot: u16_at(body, 1),
                code: u32_at(body, 3),
            },
            count: u32_at(body, 7),
            destination: MovePosition {
                list: body[11],
                slot: u16_at(body, 12),
                code: u32_at(body, 14),
            },
            destination_stack: u32_at(body, 18),
            actor: u32_at(body, 22),
            opaque_tail: [body[26], body[27]],
        })
    }
    /// 仅用于独立合成测试/布局往返，不生成客户端帧。
    pub fn encode(self) -> [u8; 28] {
        let mut b = [0; 28];
        b[0] = self.source.list;
        b[1..3].copy_from_slice(&self.source.slot.to_le_bytes());
        b[3..7].copy_from_slice(&self.source.code.to_le_bytes());
        b[7..11].copy_from_slice(&self.count.to_le_bytes());
        b[11] = self.destination.list;
        b[12..14].copy_from_slice(&self.destination.slot.to_le_bytes());
        b[14..18].copy_from_slice(&self.destination.code.to_le_bytes());
        b[18..22].copy_from_slice(&self.destination_stack.to_le_bytes());
        b[22..26].copy_from_slice(&self.actor.to_le_bytes());
        b[26..28].copy_from_slice(&self.opaque_tail);
        b
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MoveItemspaceReply {
    Accepted {
        source_list: u8,
        source_slot: u16,
        move_value: u32,
        destination_list: u8,
        destination_slot: u16,
    },
    Rejected {
        error: u16,
        source_list: u8,
        destination_list: u8,
        raw_source_code: u32,
    },
}
impl MoveItemspaceReply {
    pub fn encode(self) -> Vec<u8> {
        match self {
            Self::Accepted {
                source_list,
                source_slot,
                move_value,
                destination_list,
                destination_slot,
            } => {
                let mut b = vec![1, source_list];
                b.extend(source_slot.to_le_bytes());
                b.extend(move_value.to_le_bytes());
                b.push(destination_list);
                b.extend(destination_slot.to_le_bytes());
                b
            }
            Self::Rejected {
                error,
                source_list,
                destination_list,
                raw_source_code,
            } => {
                let mut b = vec![0];
                b.extend(error.to_le_bytes());
                b.push(source_list);
                b.push(destination_list);
                b.extend(raw_source_code.to_le_bytes());
                b
            }
        }
    }
    pub fn decode(body: &[u8]) -> Result<Self, WireError> {
        match body.first() {
            Some(1) if body.len() == 11 => Ok(Self::Accepted {
                source_list: body[1],
                source_slot: u16_at(body, 2),
                move_value: u32_at(body, 4),
                destination_list: body[8],
                destination_slot: u16_at(body, 9),
            }),
            Some(0) if body.len() == 9 => Ok(Self::Rejected {
                error: u16_at(body, 1),
                source_list: body[3],
                destination_list: body[4],
                raw_source_code: u32_at(body, 5),
            }),
            Some(0 | 1) | None => Err(WireError::InvalidBodyLength),
            _ => Err(WireError::InvalidBodyValue),
        }
    }
}
