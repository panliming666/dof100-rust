//! 合成本地、纯离线、已独立授权选角后的普通 C19 路由。
//! 仅可信宿主可打开/确认选角；不是实际身份认证、网络入口或原版序号算法。
use crate::{
    C19Intent, C19Result, C19Service, CommittedC19, ErrorCode, InventorySyncError,
    NativeMoveContext, TrustedInventoryProjection,
};
use dof100_domain::{
    AccountId, CharacterId, ExpectedNativeSlot, InventoryRules, NativeMoveRequest,
};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterNativeWearRepository, CharacterVersion,
    VersionedCharacter,
};
use dof100_wire::{
    Direction, FrameAssembler, WireError, encode_inventory_frame, encode_server_body_frame,
};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicU64, Ordering},
};
// 进程范围不重复，避免两个独立测试宿主误用同一值句柄；仍非网络令牌。
static NEXT_GENERATION: AtomicU64 = AtomicU64::new(1);

/// 由单个可信宿主发放的进程内句柄，不是网络鉴权令牌。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LocalSessionHandle {
    generation: u64,
    owner: AccountId,
    character: CharacterId,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LocalSessionError {
    NotCurrent,
    Closed,
    CharacterUnavailable,
    Conflict,
    NeedsPresentation,
    NeedsSync,
    MissingSync,
    PartialFrame,
    PipelinedCommand,
    SequenceMismatch,
    SequenceExhausted,
    UnsupportedRoute,
    NativeBagUnavailable,
    CommitOutcomeUnknown,
    Invariant,
    Store(ErrorCode),
    Wire(WireError),
    Sync(InventorySyncError),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LocalMoveReply {
    Committed { revision: u64, ack: Vec<u8> },
    Rejected { error: ErrorCode, ack: Vec<u8> },
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalFeed {
    pub consumed: usize,
    pub reply: Option<LocalMoveReply>,
}
struct ActiveSession {
    handle: LocalSessionHandle,
    assembler: FrameAssembler,
    closed: bool,
    next_input: u32,
    next_output: u32,
    // read/同步计划可提供展示候选，只有可信宿主显式确认后才变成C19身份投影。
    offered: Option<CharacterVersion>,
    presented: Option<VersionedCharacter>,
    pending_sync: Option<CommittedC19>,
    awaiting_sync_confirmation: bool,
}
impl ActiveSession {
    fn close(&mut self) {
        self.closed = true;
        self.assembler.reset();
        self.offered = None;
        self.presented = None;
        self.pending_sync = None;
        self.awaiting_sync_confirmation = false;
    }
    fn fail(&mut self, error: LocalSessionError) -> LocalSessionError {
        self.close();
        error
    }
    fn version(&self, row: &VersionedCharacter) -> CharacterVersion {
        CharacterVersion {
            owner: row.state.owner(),
            id: row.state.id(),
            revision: row.revision,
        }
    }
}

/// 单一可信本地宿主实例，内部每角色只允许一个当前句柄。
/// 上游必须已经独立完成身份授权；不会从任何客户端字节构造账号、选角或授权。
pub struct LocalSessionHost<'a, R> {
    store: &'a R,
    rules: &'a InventoryRules,
    sessions: BTreeMap<CharacterId, ActiveSession>,
}
impl<'a, R: CharacterNativeBagRepository + CharacterNativeWearRepository> LocalSessionHost<'a, R> {
    pub fn new(store: &'a R, rules: &'a InventoryRules) -> Self {
        Self {
            store,
            rules,
            sessions: BTreeMap::new(),
        }
    }
    /// 只供已经独立授权账号及所选角色的可信宿主。
    /// authorized_owner必须来自外部真实可信授权，不能由请求、CRC或连接地址推断。
    pub fn open_trusted(
        &mut self,
        authorized_owner: AccountId,
        expected: CharacterVersion,
    ) -> Result<LocalSessionHandle, LocalSessionError> {
        if authorized_owner != expected.owner {
            return Err(LocalSessionError::CharacterUnavailable);
        }
        let row = self
            .store
            .load(authorized_owner, expected.id)
            .map_err(map_store)?;
        if row.state.owner() != authorized_owner || row.state.id() != expected.id {
            return Err(LocalSessionError::CharacterUnavailable);
        }
        if row.revision != expected.revision {
            return Err(LocalSessionError::Conflict);
        }
        let generation = allocate_generation()?;
        let handle = LocalSessionHandle {
            generation,
            owner: authorized_owner,
            character: expected.id,
        };
        // 仅在真实角色所有权及版本已确认后替换旧句柄；旧句柄不可再读/执行/关闭新会话。
        self.sessions.insert(
            expected.id,
            ActiveSession {
                handle,
                assembler: FrameAssembler::new(Direction::ClientToServer),
                closed: false,
                next_input: 0,
                next_output: 0,
                offered: None,
                presented: None,
                pending_sync: None,
                awaiting_sync_confirmation: false,
            },
        );
        Ok(handle)
    }
    fn current_mut(
        &mut self,
        handle: LocalSessionHandle,
    ) -> Result<&mut ActiveSession, LocalSessionError> {
        let session = self
            .sessions
            .get_mut(&handle.character)
            .filter(|s| s.handle == handle)
            .ok_or(LocalSessionError::NotCurrent)?;
        if session.closed {
            return Err(LocalSessionError::Closed);
        }
        Ok(session)
    }
    /// 纯可信角色/背包读取；没有客户端读取opcode或任意角色参数。
    /// 读取不是展示确认，且不能跳过提交后必须准备N13的阶段。
    pub fn read_selected_trusted(
        &mut self,
        handle: LocalSessionHandle,
    ) -> Result<VersionedCharacter, LocalSessionError> {
        let store = self.store;
        let s = self.current_mut(handle)?;
        if s.assembler.buffered_len() != 0 {
            return Err(LocalSessionError::PartialFrame);
        }
        let row = store
            .load(handle.owner, handle.character)
            .map_err(map_store)?;
        if row.state.owner() != handle.owner || row.state.id() != handle.character {
            return Err(s.fail(LocalSessionError::CharacterUnavailable));
        }
        let version = s.version(&row);
        if s.awaiting_sync_confirmation && s.offered != Some(version) {
            return Err(s.fail(LocalSessionError::Conflict));
        }
        if s.pending_sync.is_none() {
            s.offered = Some(version);
            s.presented = None;
        }
        Ok(row)
    }
    /// 可信宿主已真实展示刚才读取/准备同步的同版本快照后显式确认。
    /// 无可信属性投影时不能绕过待同步阶段。任何实际版本变化都拒绝。
    pub fn confirm_presented_trusted(
        &mut self,
        handle: LocalSessionHandle,
        expected: CharacterVersion,
    ) -> Result<(), LocalSessionError> {
        let store = self.store;
        let s = self.current_mut(handle)?;
        if s.assembler.buffered_len() != 0 {
            return Err(LocalSessionError::PartialFrame);
        }
        if s.pending_sync.is_some() {
            return Err(LocalSessionError::NeedsSync);
        }
        if expected.owner != handle.owner
            || expected.id != handle.character
            || s.offered != Some(expected)
        {
            return Err(LocalSessionError::Conflict);
        }
        let row = store
            .load(handle.owner, handle.character)
            .map_err(map_store)?;
        if row.state.owner() != handle.owner || row.state.id() != handle.character {
            return Err(s.fail(LocalSessionError::CharacterUnavailable));
        }
        if row.revision != expected.revision {
            if s.awaiting_sync_confirmation {
                return Err(s.fail(LocalSessionError::Conflict));
            }
            s.offered = None;
            s.presented = None;
            return Err(LocalSessionError::Conflict);
        }
        s.presented = Some(row);
        s.offered = None;
        s.awaiting_sync_confirmation = false;
        Ok(())
    }
    /// 仅一帧/一次提交；字节所属句柄/方向来自可信宿主，不由CRC或消息体授予。
    /// 本地合成序号从0严格递增（不代表真实原版C19规则），耗尽不回绕；
    /// 出站序号保留最多ACK+N13所需两条，避免提交后无可用序号。
    pub fn feed(
        &mut self,
        handle: LocalSessionHandle,
        bytes: &[u8],
    ) -> Result<LocalFeed, LocalSessionError> {
        let store = self.store;
        let rules = self.rules;
        let s = self.current_mut(handle)?;
        if s.pending_sync.is_some() {
            return Err(LocalSessionError::NeedsSync);
        }
        if s.presented.is_none() {
            return Err(LocalSessionError::NeedsPresentation);
        }
        if s.next_input > u32::from(u16::MAX) || s.next_output >= u32::from(u16::MAX) {
            return Err(s.fail(LocalSessionError::SequenceExhausted));
        }
        let (consumed, checked) = s
            .assembler
            .feed(bytes)
            .map_err(|e| s.fail(LocalSessionError::Wire(e)))?;
        let Some(checked) = checked else {
            return Ok(LocalFeed {
                consumed,
                reply: None,
            });
        };
        // 每次移动都需重新可信展示。到达同一输入中的后续字节尚未有该展示，
        // 禁止将其跨展示阶段缓存/重新执行；在任何业务提交前关闭。
        if consumed < bytes.len() {
            return Err(s.fail(LocalSessionError::PipelinedCommand));
        }
        let frame = checked.view().view();
        if u32::from(frame.sequence()) != s.next_input {
            return Err(s.fail(LocalSessionError::SequenceMismatch));
        }
        let wire = frame
            .inspect_move_itemspace()
            .map_err(|e| s.fail(LocalSessionError::Wire(e)))?;
        if wire.source.list != 0 || wire.destination.list != 0 {
            return Err(s.fail(LocalSessionError::UnsupportedRoute));
        }
        let (expected, request) = {
            let row = s
                .presented
                .as_ref()
                .ok_or(LocalSessionError::NeedsPresentation)?;
            let Some(bag) = row.state.native_bag() else {
                return Err(s.fail(LocalSessionError::NativeBagUnavailable));
            };
            let position = |slot| ExpectedNativeSlot {
                slot,
                identity: bag.slot_identity(slot),
            };
            (
                s.version(row),
                NativeMoveRequest {
                    source: position(wire.source.slot),
                    destination: position(wire.destination.slot),
                    quantity: wire.count,
                },
            )
        };
        s.next_input += 1;
        let result = C19Service::new(store, rules).execute_with_receipt_trusted(
            handle.owner,
            expected,
            NativeMoveContext {
                owner: handle.owner,
                character: handle.character,
            },
            wire,
            C19Intent::Bag(request),
        );
        let reply = match result.result() {
            C19Result::Accepted { body, revision } => {
                let receipt = result
                    .committed()
                    .ok_or_else(|| s.fail(LocalSessionError::Invariant))?
                    .clone();
                if receipt.version().owner != handle.owner
                    || receipt.version().id != handle.character
                    || receipt.version().revision != revision
                {
                    return Err(s.fail(LocalSessionError::Invariant));
                }
                let ack = encode_server_body_frame(s.next_output as u16, body)
                    .map_err(|e| s.fail(LocalSessionError::Wire(e)))?;
                s.next_output += 1;
                s.presented = None;
                s.offered = None;
                s.pending_sync = Some(receipt);
                LocalMoveReply::Committed { revision, ack }
            }
            C19Result::Rejected { body, error } => {
                let ack = encode_server_body_frame(s.next_output as u16, body)
                    .map_err(|e| s.fail(LocalSessionError::Wire(e)))?;
                // 普通失败同样必须重新读/明确展示，不能自动重试旧动作。
                s.next_output += 1;
                s.presented = None;
                s.offered = None;
                LocalMoveReply::Rejected { error, ack }
            }
            C19Result::CommitUnknown => return Err(s.fail(LocalSessionError::CommitOutcomeUnknown)),
            C19Result::Unsupported => return Err(s.fail(LocalSessionError::UnsupportedRoute)),
        };
        Ok(LocalFeed {
            consumed,
            reply: Some(reply),
        })
    }
    /// 仅普通背包N13，要求真实同次commit receipt和显式完整可信钱包/属性投影。
    /// 返回离线内容，不等于发送完成；返回后仍须可信宿主确认展示。
    pub fn prepare_sync_trusted(
        &mut self,
        handle: LocalSessionHandle,
        projection: &TrustedInventoryProjection,
    ) -> Result<Vec<u8>, LocalSessionError> {
        let store = self.store;
        let s = self.current_mut(handle)?;
        let receipt = s
            .pending_sync
            .as_ref()
            .ok_or(LocalSessionError::MissingSync)?;
        let version = receipt.version();
        let latest = store
            .load(handle.owner, handle.character)
            .map_err(map_store)?;
        if s.version(&latest) != version {
            return Err(s.fail(LocalSessionError::Conflict));
        }
        let plan = receipt
            .plan_inventory_sync(projection)
            .map_err(LocalSessionError::Sync)?;
        if plan.requires_actor_refresh || plan.emptied_bag.is_some() || plan.worn_title.is_some() {
            return Err(s.fail(LocalSessionError::Invariant));
        }
        if s.next_output > u32::from(u16::MAX) {
            return Err(s.fail(LocalSessionError::SequenceExhausted));
        }
        let bytes = encode_inventory_frame(s.next_output as u16, &plan.main)
            .map_err(|e| s.fail(LocalSessionError::Wire(e)))?;
        s.next_output += 1;
        s.pending_sync = None;
        s.presented = None;
        s.offered = Some(version);
        s.awaiting_sync_confirmation = true;
        Ok(bytes)
    }
    pub fn close(&mut self, handle: LocalSessionHandle) -> Result<(), LocalSessionError> {
        self.current_mut(handle)?.close();
        Ok(())
    }
    /// 结束输入的真实边界。残留部分帧报告截断但无回复，并关闭句柄。
    pub fn finish(&mut self, handle: LocalSessionHandle) -> Result<(), LocalSessionError> {
        let s = self.current_mut(handle)?;
        let result = s.assembler.finish().map_err(LocalSessionError::Wire);
        s.close();
        result
    }
}
// compare_exchange_weak is available on the core Rust 1.85 baseline and avoids
// the newer deprecation of fetch_update without changing generation semantics.
fn allocate_generation() -> Result<u64, LocalSessionError> {
    let mut previous = NEXT_GENERATION.load(Ordering::Relaxed);
    loop {
        let next = previous
            .checked_add(1)
            .ok_or(LocalSessionError::SequenceExhausted)?;
        match NEXT_GENERATION.compare_exchange_weak(
            previous,
            next,
            Ordering::Relaxed,
            Ordering::Relaxed,
        ) {
            Ok(_) => return Ok(previous),
            Err(actual) => previous = actual,
        }
    }
}

fn map_store(error: dof100_storage::StoreError) -> LocalSessionError {
    match ErrorCode::from(error) {
        ErrorCode::CharacterUnavailable => LocalSessionError::CharacterUnavailable,
        ErrorCode::Conflict => LocalSessionError::Conflict,
        other => LocalSessionError::Store(other),
    }
}

#[cfg(test)]
mod sequence_boundary_tests {
    use super::*;
    use dof100_domain::Character;
    use dof100_storage::{CharacterRepository, MemoryCharacterRepository};

    #[test]
    fn exhausted_input_or_output_budget_closes_before_any_mutation() {
        let store = MemoryCharacterRepository::default();
        let owner = AccountId::new(1).unwrap();
        let id = CharacterId::new(1).unwrap();
        let row = store
            .create(Character::new(id, owner, "合成序号".into()).unwrap())
            .unwrap();
        let rules = InventoryRules::new(10, []).unwrap();
        let version = CharacterVersion {
            owner,
            id,
            revision: row.revision,
        };
        let mut host = LocalSessionHost::new(&store, &rules);
        for (input, output) in [(u32::from(u16::MAX) + 1, 0), (0, u32::from(u16::MAX))] {
            let h = host.open_trusted(owner, version).unwrap();
            host.read_selected_trusted(h).unwrap();
            host.confirm_presented_trusted(h, version).unwrap();
            let session = host.current_mut(h).unwrap();
            session.next_input = input;
            session.next_output = output;
            assert_eq!(host.feed(h, &[]), Err(LocalSessionError::SequenceExhausted));
            assert_eq!(
                host.read_selected_trusted(h),
                Err(LocalSessionError::Closed)
            );
            assert_eq!(store.load(owner, id).unwrap(), row);
        }
    }
}
