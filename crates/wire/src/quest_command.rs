//! 原版 C31/C32 的限定离线请求/Fail合同，复用既有成功 body。
//! 不提供真实任务事务、资格、状态切换或网络能力。
use crate::{
    CLIENT_HEADER_LENGTH, CheckedFrame, Direction, MAX_FRAME_LENGTH, MessageKey, ServerBody,
    WireError,
};

const MAX_REQUEST_BODY: usize = MAX_FRAME_LENGTH - CLIENT_HEADER_LENGTH;
pub const QUEST_ACCEPT31: u16 = 31;
pub const QUEST_GIVEUP32: u16 = 32;

/// C#入口只读取明确位置的 u16 任务号；未读取的前缀与尾字节逐字保留。
/// 不猜测前缀等于opcode、尾部长度或语义，不把它们当身份凭据。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuestCommandRequest<'a> {
    Accept31 {
        prefix: [u8; 2],
        quest_id: u16,
        opaque_tail: &'a [u8],
    },
    Giveup32Short {
        quest_id: u16,
        opaque_tail: Option<u8>,
    },
    Giveup32Long {
        prefix: [u8; 2],
        quest_id: u16,
        opaque_tail: &'a [u8],
    },
}

fn giveup_id(quest_id: u16) -> Result<u16, WireError> {
    if !(1..30000).contains(&quest_id) {
        return Err(WireError::InvalidBodyValue);
    }
    Ok(quest_id)
}

impl<'a> QuestCommandRequest<'a> {
    pub fn opcode(self) -> u16 {
        match self {
            Self::Accept31 { .. } => QUEST_ACCEPT31,
            _ => QUEST_GIVEUP32,
        }
    }
    pub fn quest_id(self) -> u16 {
        match self {
            Self::Accept31 { quest_id, .. }
            | Self::Giveup32Short { quest_id, .. }
            | Self::Giveup32Long { quest_id, .. } => quest_id,
        }
    }
    pub fn decode(opcode: u16, body: &'a [u8]) -> Result<Self, WireError> {
        if !matches!(opcode, QUEST_ACCEPT31 | QUEST_GIVEUP32) {
            return Err(WireError::UnsupportedMessage);
        }
        if body.len() > MAX_REQUEST_BODY {
            return Err(WireError::FrameTooLarge);
        }
        if body.len() >= 4 {
            let prefix = [body[0], body[1]];
            let quest_id = u16::from_le_bytes([body[2], body[3]]);
            let opaque_tail = &body[4..];
            if opcode == QUEST_ACCEPT31 {
                // C31在业务目录中判断合法性，此处不假定原版统一有效ID范围。
                return Ok(Self::Accept31 {
                    prefix,
                    quest_id,
                    opaque_tail,
                });
            }
            return Ok(Self::Giveup32Long {
                prefix,
                quest_id: giveup_id(quest_id)?,
                opaque_tail,
            });
        }
        if opcode == QUEST_GIVEUP32 && body.len() >= 2 {
            // C# 对长度2和3的旧兼容分支均从0取u16，第三个字节不读取。
            return Ok(Self::Giveup32Short {
                quest_id: giveup_id(u16::from_le_bytes([body[0], body[1]]))?,
                opaque_tail: body.get(2).copied(),
            });
        }
        Err(WireError::InvalidBodyLength)
    }
    /// 原样往返仅供离线检查，不生成客户端帧。
    pub fn encode(self) -> Result<Vec<u8>, WireError> {
        match self {
            Self::Accept31 {
                prefix,
                quest_id,
                opaque_tail,
            }
            | Self::Giveup32Long {
                prefix,
                quest_id,
                opaque_tail,
            } => {
                if opaque_tail.len() > MAX_REQUEST_BODY - 4 {
                    return Err(WireError::FrameTooLarge);
                }
                if matches!(self, Self::Giveup32Long { .. }) {
                    giveup_id(quest_id)?;
                }
                let mut body = Vec::with_capacity(4 + opaque_tail.len());
                body.extend(prefix);
                body.extend(quest_id.to_le_bytes());
                body.extend_from_slice(opaque_tail);
                Ok(body)
            }
            Self::Giveup32Short {
                quest_id,
                opaque_tail,
            } => {
                let mut body = giveup_id(quest_id)?.to_le_bytes().to_vec();
                if let Some(tail) = opaque_tail {
                    body.push(tail);
                }
                Ok(body)
            }
        }
    }
    pub fn inspect(frame: CheckedFrame<'a>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        Self::decode(view.key().opcode, view.body())
    }
}

/// 只记录已证的两种原版失败代码，不推断细分业务原因。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuestRejectCode {
    Code7,
    Code20,
}
impl QuestRejectCode {
    fn as_byte(self) -> u8 {
        match self {
            Self::Code7 => 7,
            Self::Code20 => 20,
        }
    }
}

/// 离线解析的明确结果形状，不是业务完成凭据；未知提交不得映射。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuestCommandReply {
    Accepted31 { quest_id: u16 },
    GivenUp32 { quest_id: u16 },
    Rejected31(QuestRejectCode),
    Rejected32(QuestRejectCode),
}

impl QuestCommandReply {
    pub fn key(self) -> MessageKey {
        MessageKey {
            class: 1,
            opcode: match self {
                Self::Accepted31 { .. } | Self::Rejected31(_) => QUEST_ACCEPT31,
                _ => QUEST_GIVEUP32,
            },
        }
    }
    pub fn decode(key: MessageKey, body: &[u8]) -> Result<Self, WireError> {
        if key.class != 1 || !matches!(key.opcode, QUEST_ACCEPT31 | QUEST_GIVEUP32) {
            return Err(WireError::UnsupportedMessage);
        }
        if body.first() == Some(&0) {
            if body.len() != 3 {
                return Err(WireError::InvalidBodyLength);
            }
            if body[2] != 0 {
                return Err(WireError::InvalidBodyValue);
            }
            let reason = match body[1] {
                7 => QuestRejectCode::Code7,
                20 => QuestRejectCode::Code20,
                _ => return Err(WireError::InvalidBodyValue),
            };
            return Ok(if key.opcode == QUEST_ACCEPT31 {
                Self::Rejected31(reason)
            } else {
                Self::Rejected32(reason)
            });
        }
        match ServerBody::decode(key, body)? {
            ServerBody::QuestAccepted { quest_id } => Ok(Self::Accepted31 { quest_id }),
            ServerBody::QuestGivenUp { quest_id } => Ok(Self::GivenUp32 {
                quest_id: giveup_id(quest_id)?,
            }),
            _ => Err(WireError::UnsupportedMessage),
        }
    }
    pub fn encode(self) -> Result<Vec<u8>, WireError> {
        match self {
            Self::Accepted31 { quest_id } => Ok(ServerBody::QuestAccepted { quest_id }.encode()),
            Self::GivenUp32 { quest_id } => Ok(ServerBody::QuestGivenUp {
                quest_id: giveup_id(quest_id)?,
            }
            .encode()),
            Self::Rejected31(code) | Self::Rejected32(code) => Ok(vec![0, code.as_byte(), 0]),
        }
    }
    /// 只核对实际回显；失败体没有任务号，不能确认具体业务。
    pub fn matches_request(self, request: QuestCommandRequest<'_>) -> bool {
        if self.key().opcode != request.opcode() {
            return false;
        }
        match self {
            Self::Accepted31 { quest_id } | Self::GivenUp32 { quest_id } => {
                quest_id == request.quest_id()
            }
            _ => true,
        }
    }
    pub fn inspect(frame: CheckedFrame<'_>) -> Result<Self, WireError> {
        let view = frame.view();
        if view.direction() != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if view.extension() != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        Self::decode(view.key(), view.body())
    }
}
