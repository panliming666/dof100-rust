//! 固定 C# Wire.cs 普通帧完整性及离线流式装配。
//! 此校验没有认证能力，且不覆盖 class/opcode/length；不支持登录、特殊channel、压缩或加密。
use crate::{
    Direction, InventoryNotification, MAX_FRAME_LENGTH, MessageKey, MoveItemspaceRequest,
    ServerBody, UnverifiedFrame, WireError, declared_length, parse_exact, parse_prefix,
};
const POLYNOMIAL: u32 = 0x4db89129;

const fn checksum_table() -> [u32; 256] {
    let mut table = [0; 256];
    let mut i = 0usize;
    while i < table.len() {
        let mut state = i as u32;
        let mut bit = 0;
        while bit < 8 {
            let feedback = if state & 1 == 0 { 0 } else { POLYNOMIAL };
            state = (state >> 1) ^ feedback;
            bit += 1;
        }
        table[i] = state;
        i += 1;
    }
    table
}
const TABLE: [u32; 256] = checksum_table();

/// 普通线格式的非密码学校验。此函数仅检测意外损坏，绝不能用作鉴权或身份验证。
pub fn checksum(bytes: &[u8]) -> u32 {
    let mut state = u32::MAX;
    for byte in bytes {
        state = (state >> 8) ^ TABLE[((state ^ u32::from(*byte)) & 0xff) as usize];
    }
    !state
}

/// 仅完整性符合的借用视图。长度、方向和CRC有效，身份/业务许可完全未判定。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CheckedFrame<'a> {
    frame: UnverifiedFrame<'a>,
}
impl<'a> CheckedFrame<'a> {
    pub fn view(self) -> UnverifiedFrame<'a> {
        self.frame
    }
}
fn check_view<'a>(view: UnverifiedFrame<'a>, bytes: &[u8]) -> Result<CheckedFrame<'a>, WireError> {
    // 不支持特殊channel和登录类opcode1，也不解释未知协议内容。
    if view.key().opcode == 1 {
        return Err(WireError::UnsupportedMessage);
    }
    if view.direction() == Direction::ServerToClient && view.extension() != [0, 0, 0] {
        return Err(WireError::UnsupportedExtension);
    }
    // 只覆盖sequence之后，不能覆盖之前的class/opcode/length或证明真实性。
    let expected = u32::from_le_bytes(view.integrity_field());
    if checksum(&bytes[11..]) != expected {
        return Err(WireError::InvalidChecksum);
    }
    Ok(CheckedFrame { frame: view })
}
pub fn check_exact(direction: Direction, bytes: &[u8]) -> Result<CheckedFrame<'_>, WireError> {
    check_view(parse_exact(direction, bytes)?, bytes)
}
pub fn check_prefix(
    direction: Direction,
    bytes: &[u8],
) -> Result<(CheckedFrame<'_>, &[u8]), WireError> {
    let (view, remaining) = parse_prefix(direction, bytes)?;
    let used = bytes.len() - remaining.len();
    Ok((check_view(view, &bytes[..used])?, remaining))
}

/// 私有通用构造器。仅供以下已经核实普通类型的离线编码函数；不开放任意原始客户端帧生成。
fn encode_ordinary(
    direction: Direction,
    key: MessageKey,
    sequence: u16,
    body: &[u8],
) -> Result<Vec<u8>, WireError> {
    let header = direction.header_len();
    if body.len() > MAX_FRAME_LENGTH - header {
        return Err(WireError::FrameTooLarge);
    }
    if key.opcode == 1 {
        return Err(WireError::UnsupportedMessage);
    }
    let length = header + body.len();
    let mut frame = vec![0; length];
    frame[0] = key.class;
    frame[1..3].copy_from_slice(&key.opcode.to_le_bytes());
    frame[3..7].copy_from_slice(&(length as i32).to_le_bytes());
    frame[11..13].copy_from_slice(&sequence.to_le_bytes());
    frame[header..].copy_from_slice(body);
    let crc = checksum(&frame[11..]);
    frame[7..11].copy_from_slice(&crc.to_le_bytes());
    Ok(frame)
}
/// 合成业务消息体的普通服务端帧封装，不表示对应游戏业务已授权或提交，不发送。
pub fn encode_server_body_frame(sequence: u16, body: ServerBody) -> Result<Vec<u8>, WireError> {
    encode_ordinary(
        Direction::ServerToClient,
        body.key(),
        sequence,
        &body.encode(),
    )
}
/// 仅已支持 N13/N14 限定通知，不生成完整穿戴快照、不发送。
pub fn encode_inventory_frame(
    sequence: u16,
    body: &InventoryNotification,
) -> Result<Vec<u8>, WireError> {
    encode_ordinary(
        Direction::ServerToClient,
        body.key(),
        sequence,
        &body.encode()?,
    )
}
/// 仅C19合成测试fixture，保留调用方给出的class（基线未证客户端class），不提供传输或认证。
pub fn encode_c19_fixture(
    class: u8,
    sequence: u16,
    body: MoveItemspaceRequest,
) -> Result<Vec<u8>, WireError> {
    encode_ordinary(
        Direction::ClientToServer,
        MessageKey { class, opcode: 19 },
        sequence,
        &body.encode(),
    )
}

/// 持有完整性已通过的单帧字节，内部不可修改。不是身份凭据。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CheckedOwnedFrame {
    direction: Direction,
    raw: Vec<u8>,
}
impl CheckedOwnedFrame {
    pub fn raw(&self) -> &[u8] {
        &self.raw
    }
    pub fn view(&self) -> CheckedFrame<'_> {
        // 构造时已校验，外部无可变访问；不重复计算CRC。
        CheckedFrame {
            frame: parse_exact(self.direction, &self.raw).expect("owned checked frame invariant"),
        }
    }
}

/// 纯内存增量收集器。一个调用最多消费至一帧、缓存不超过1MiB；
/// 下个帧留给调用者自己继续传入。非法长度、扩展或CRC失败时停止，不扫描猜测边界。
#[derive(Debug)]
pub struct FrameAssembler {
    direction: Direction,
    pending: Vec<u8>,
    total: Option<usize>,
    poisoned: bool,
    closed: bool,
}
impl FrameAssembler {
    pub fn new(direction: Direction) -> Self {
        Self {
            direction,
            pending: Vec::new(),
            total: None,
            poisoned: false,
            closed: false,
        }
    }
    pub fn buffered_len(&self) -> usize {
        self.pending.len()
    }
    pub fn is_poisoned(&self) -> bool {
        self.poisoned
    }
    /// 只在上游明确重新建立独立输入边界时重置；禁止错误后静默丢字节尝试续流。
    pub fn reset(&mut self) {
        self.pending = Vec::new();
        self.total = None;
        self.poisoned = false;
        self.closed = false;
    }
    fn poison(&mut self, error: WireError) -> WireError {
        self.pending = Vec::new();
        self.total = None;
        self.poisoned = true;
        error
    }
    fn append(&mut self, data: &[u8]) {
        // 增长只与实际输入字节有关，几何扩容，逻辑容量上限MAX。
        let needed = self.pending.len() + data.len();
        if needed > self.pending.capacity() {
            let target = self
                .pending
                .capacity()
                .saturating_mul(2)
                .max(needed)
                .min(MAX_FRAME_LENGTH);
            self.pending.reserve_exact(target - self.pending.len());
        }
        self.pending.extend_from_slice(data);
    }
    /// 返回 consumed 和可选完整帧；未完成时不会暴露任何部分。
    /// 错误时整个输入边界作废，调用方不得把未报告消费量当作可重新尝试的后缀。
    pub fn feed(&mut self, input: &[u8]) -> Result<(usize, Option<CheckedOwnedFrame>), WireError> {
        if self.poisoned {
            return Err(WireError::StreamPoisoned);
        }
        if self.closed {
            return Err(WireError::StreamClosed);
        }
        let mut consumed = 0;
        if self.total.is_none() {
            let n = (7 - self.pending.len()).min(input.len());
            self.append(&input[..n]);
            consumed += n;
            if self.pending.len() < 7 {
                return Ok((consumed, None));
            }
            match declared_length(self.direction, &self.pending) {
                Ok(total) => self.total = Some(total),
                Err(error) => return Err(self.poison(error)),
            }
        }
        let total = self.total.expect("length established");
        let n = (total - self.pending.len()).min(input.len() - consumed);
        self.append(&input[consumed..consumed + n]);
        consumed += n;
        if self.pending.len() < total {
            return Ok((consumed, None));
        }
        if let Err(error) = check_exact(self.direction, &self.pending) {
            return Err(self.poison(error));
        }
        let raw = std::mem::take(&mut self.pending);
        self.total = None;
        Ok((
            consumed,
            Some(CheckedOwnedFrame {
                direction: self.direction,
                raw,
            }),
        ))
    }
    /// EOF：若有未完成帧，报告最少所需总长并停止，绝不把截断当成功。
    pub fn finish(&mut self) -> Result<(), WireError> {
        if self.poisoned {
            return Err(WireError::StreamPoisoned);
        }
        if self.pending.is_empty() {
            self.closed = true;
            return Ok(());
        }
        let error = WireError::NeedMore {
            total: self.total.unwrap_or(7),
        };
        Err(self.poison(error))
    }
}
