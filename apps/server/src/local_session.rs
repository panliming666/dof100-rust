//! 合成本地、纯离线、已独立授权选角后的普通 C19 路由。
//! 仅可信宿主可打开/确认选角；不是实际身份认证、网络入口或原版序号算法。
use crate::{
    C19Intent, C19Result, C19Service, CharmC19Context, CharmC19Service, CommittedC19,
    CommittedCharmC19, ErrorCode, InventorySyncError, NativeMoveContext,
    TrustedInventoryProjection,
};
use dof100_domain::native_charm::{CharmRecordEvidence, TrustedCharmMoveEvidence, is_native_charm};
use dof100_domain::{
    AccountId, CharacterId, ExpectedNativeSlot, InventoryRules, NativeMoveRequest,
    TITLE_ACTOR_SLOT, TITLE_ITEM, TitleBagPosition, TitleExchangeRequest, TitleRecordEvidence,
    TrustedTitleRecordProjection,
};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterNativeWearRepository, CharacterVersion,
    VersionedCharacter,
};
use dof100_wire::{
    Direction, FrameAssembler, InventoryNotification, MoveItemspaceRequest, WireError,
    encode_inventory_frame, encode_server_body_frame,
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
    NeedsTitleSync,
    NeedsActorRefresh,
    TitleScopeMismatch,
    TitleScopeAlreadyArmed,
    CharmScopeMismatch,
    CharmScopeAlreadyArmed,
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
/// 仅原版称号的同步前置输出，worn N14 在可信外部人物刷新确认前不会提供。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocalTitleSyncPrelude {
    pub version: CharacterVersion,
    pub main: Vec<u8>,
    pub emptied_bag: Option<Vec<u8>>,
}
struct ArmedTitleScope {
    sequence: u16,
    wire: MoveItemspaceRequest,
    request: TitleExchangeRequest,
    projection: TrustedTitleRecordProjection,
}
struct ArmedCharmScope {
    sequence: u16,
    wire: MoveItemspaceRequest,
    request: NativeMoveRequest,
    evidence: TrustedCharmMoveEvidence,
}
struct DeferredTitleSync {
    version: CharacterVersion,
    worn: InventoryNotification,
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
    pending_charm: Option<CommittedCharmC19>,
    charm_scope: Option<ArmedCharmScope>,
    title_scope: Option<ArmedTitleScope>,
    deferred_title_sync: Option<DeferredTitleSync>,
    awaiting_sync_confirmation: bool,
}
impl ActiveSession {
    fn close(&mut self) {
        self.closed = true;
        self.assembler.reset();
        self.offered = None;
        self.presented = None;
        self.pending_sync = None;
        self.pending_charm = None;
        self.charm_scope = None;
        self.title_scope = None;
        self.deferred_title_sync = None;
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
                pending_charm: None,
                charm_scope: None,
                title_scope: None,
                deferred_title_sync: None,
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
        if s.deferred_title_sync
            .as_ref()
            .is_some_and(|pending| pending.version != version)
        {
            return Err(s.fail(LocalSessionError::Conflict));
        }
        if s.pending_sync.is_none() && s.pending_charm.is_none() && s.deferred_title_sync.is_none()
        {
            s.offered = Some(version);
            s.presented = None;
            s.title_scope = None;
            s.charm_scope = None;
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
        if s.pending_sync.is_some() || s.pending_charm.is_some() {
            return Err(LocalSessionError::NeedsSync);
        }
        if s.deferred_title_sync.is_some() {
            return Err(LocalSessionError::NeedsActorRefresh);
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
        s.title_scope = None;
        s.charm_scope = None;
        s.offered = None;
        s.awaiting_sync_confirmation = false;
        Ok(())
    }
    /// 独立可信宿主须为下一合成序号、精确预期C19和已展示完整两位置登记一次性记录证据。
    /// 不能从客户端请求中的模板、actor或校验等推断授权、记录为空或资格。
    pub fn arm_original_title_trusted(
        &mut self,
        handle: LocalSessionHandle,
        sequence: u16,
        wire: MoveItemspaceRequest,
        projection: TrustedTitleRecordProjection,
    ) -> Result<(), LocalSessionError> {
        let s = self.current_mut(handle)?;
        if s.assembler.buffered_len() != 0 {
            return Err(LocalSessionError::PartialFrame);
        }
        if s.pending_sync.is_some() || s.pending_charm.is_some() {
            return Err(LocalSessionError::NeedsSync);
        }
        if s.deferred_title_sync.is_some() {
            return Err(LocalSessionError::NeedsActorRefresh);
        }
        if s.title_scope.is_some() || s.charm_scope.is_some() {
            return Err(LocalSessionError::TitleScopeAlreadyArmed);
        }
        if u32::from(sequence) != s.next_input {
            return Err(LocalSessionError::SequenceMismatch);
        }
        let row = s
            .presented
            .as_ref()
            .ok_or(LocalSessionError::NeedsPresentation)?;
        let (request, resolved_bag) = title_request(row, wire)?;
        let version = s.version(row);
        if projection.owner != version.owner
            || projection.character != version.id
            || projection.revision != version.revision
            || projection.bag != resolved_bag
            || projection.worn != request.expected_worn
            || projection.equipment_records != TitleRecordEvidence::ConfirmedAbsent
            || projection.skill_switch_records != TitleRecordEvidence::ConfirmedAbsent
        {
            return Err(LocalSessionError::TitleScopeMismatch);
        }
        s.title_scope = Some(ArmedTitleScope {
            sequence,
            wire,
            request,
            projection,
        });
        Ok(())
    }

    /// 独立可信宿主为唯一下一合成序号/精确原始 C19 body 绑定同版本纹章实例与外部记录证明。
    /// 仅已确认展示的0->0位置；不能从客户端字节推断记录不存在或角色授权。
    pub fn arm_charm_trusted(
        &mut self,
        handle: LocalSessionHandle,
        sequence: u16,
        wire: MoveItemspaceRequest,
        evidence: TrustedCharmMoveEvidence,
    ) -> Result<(), LocalSessionError> {
        let s = self.current_mut(handle)?;
        if s.assembler.buffered_len() != 0 {
            return Err(LocalSessionError::PartialFrame);
        }
        if s.pending_sync.is_some() || s.pending_charm.is_some() {
            return Err(LocalSessionError::NeedsSync);
        }
        if s.deferred_title_sync.is_some() {
            return Err(LocalSessionError::NeedsActorRefresh);
        }
        if s.title_scope.is_some() || s.charm_scope.is_some() {
            return Err(LocalSessionError::CharmScopeAlreadyArmed);
        }
        if u32::from(sequence) != s.next_input {
            return Err(LocalSessionError::SequenceMismatch);
        }
        let row = s
            .presented
            .as_ref()
            .ok_or(LocalSessionError::NeedsPresentation)?;
        let bag = row
            .state
            .native_bag()
            .ok_or(LocalSessionError::NativeBagUnavailable)?;
        let pos = |slot| ExpectedNativeSlot {
            slot,
            identity: bag.slot_identity(slot),
        };
        let request = NativeMoveRequest {
            source: pos(wire.source.slot),
            destination: pos(wire.destination.slot),
            quantity: wire.count,
        };
        let code = |p: ExpectedNativeSlot| p.identity.map(|i| i.item.get());
        let version = s.version(row);
        if wire.source.list != 0
            || wire.destination.list != 0
            || wire.source.slot == wire.destination.slot
            || wire.count > 1
            || wire.source.template().map(u64::from) != code(request.source)
            || wire.destination.template().map(u64::from) != code(request.destination)
            || ![request.source, request.destination]
                .iter()
                .any(|p| p.identity.is_some_and(|i| is_native_charm(i.item)))
            || [request.source, request.destination]
                .iter()
                .any(|p| p.identity.is_some_and(|i| !is_native_charm(i.item)))
            || evidence.owner != version.owner
            || evidence.character != version.id
            || evidence.revision != version.revision
            || evidence.source != request.source
            || evidence.destination != request.destination
            || evidence.equipment_records != CharmRecordEvidence::ConfirmedAbsent
            || evidence.skill_switch_records != CharmRecordEvidence::ConfirmedAbsent
        {
            return Err(LocalSessionError::CharmScopeMismatch);
        }
        s.charm_scope = Some(ArmedCharmScope {
            sequence,
            wire,
            request,
            evidence,
        });
        Ok(())
    }

    /// 仅一帧/一次提交；字节所属句柄/方向来自可信宿主，不由CRC或消息体授予。
    /// 本地合成序号从0严格递增（不代表真实原版C19规则），耗尽不回绕；
    /// 普通保留ACK+N13两条，称号另预留两个N14；提交前检查可用序号。
    pub fn feed(
        &mut self,
        handle: LocalSessionHandle,
        bytes: &[u8],
    ) -> Result<LocalFeed, LocalSessionError> {
        let store = self.store;
        let rules = self.rules;
        let s = self.current_mut(handle)?;
        if s.pending_sync.is_some() || s.pending_charm.is_some() {
            return Err(LocalSessionError::NeedsSync);
        }
        if s.deferred_title_sync.is_some() {
            return Err(LocalSessionError::NeedsActorRefresh);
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
        if let Some(armed) = s.charm_scope.take() {
            if armed.sequence != frame.sequence() || armed.wire != wire {
                return Err(s.fail(LocalSessionError::CharmScopeMismatch));
            }
            let expected = s.version(
                s.presented
                    .as_ref()
                    .ok_or(LocalSessionError::NeedsPresentation)?,
            );
            s.next_input += 1;
            let receipt = match CharmC19Service::new(store).execute_trusted(
                handle.owner,
                CharmC19Context {
                    selected: Some(expected),
                    current_player: true,
                },
                wire,
                armed.request,
                Some(armed.evidence),
            ) {
                Ok(receipt) => receipt,
                Err(ErrorCode::CommitOutcomeUnknown) => {
                    return Err(s.fail(LocalSessionError::CommitOutcomeUnknown));
                }
                Err(error) => return Err(s.fail(LocalSessionError::Store(error))),
            };
            let version = s.version(receipt.receipt().character());
            if version.owner != handle.owner
                || version.id != handle.character
                || Some(version.revision) != expected.revision.checked_add(1)
            {
                return Err(s.fail(LocalSessionError::Invariant));
            }
            let ack = encode_server_body_frame(s.next_output as u16, receipt.ack())
                .map_err(|e| s.fail(LocalSessionError::Wire(e)))?;
            s.next_output += 1;
            s.presented = None;
            s.offered = None;
            s.pending_charm = Some(receipt);
            return Ok(LocalFeed {
                consumed,
                reply: Some(LocalMoveReply::Committed {
                    revision: version.revision,
                    ack,
                }),
            });
        }
        let armed = s.title_scope.take();
        // 已登记的可信授权只可使用一次，且不能被另一条普通/称号命令替换。
        if armed
            .as_ref()
            .is_some_and(|a| a.sequence != frame.sequence() || a.wire != wire)
        {
            return Err(s.fail(LocalSessionError::TitleScopeMismatch));
        }
        let ordinary = wire.source.list == 0 && wire.destination.list == 0;
        let (expected, intent) = {
            let row = s
                .presented
                .as_ref()
                .ok_or(LocalSessionError::NeedsPresentation)?;
            let expected = s.version(row);
            if ordinary {
                let Some(bag) = row.state.native_bag() else {
                    return Err(s.fail(LocalSessionError::NativeBagUnavailable));
                };
                let position = |slot| ExpectedNativeSlot {
                    slot,
                    identity: bag.slot_identity(slot),
                };
                (
                    expected,
                    C19Intent::Bag(NativeMoveRequest {
                        source: position(wire.source.slot),
                        destination: position(wire.destination.slot),
                        quantity: wire.count,
                    }),
                )
            } else {
                // 原有未登记称号/其他路线仍拒绝，不使用手动批准或从报文创建投影。
                let Some(armed) = armed else {
                    return Err(s.fail(LocalSessionError::UnsupportedRoute));
                };
                if s.next_output > u32::from(u16::MAX) - 3 {
                    return Err(s.fail(LocalSessionError::SequenceExhausted));
                }
                (
                    expected,
                    C19Intent::OriginalTitle {
                        request: armed.request,
                        projection: Some(armed.projection),
                    },
                )
            }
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
            intent,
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
        if s.deferred_title_sync.is_some() {
            return Err(LocalSessionError::NeedsActorRefresh);
        }
        if let Some(receipt) = s.pending_charm.as_ref() {
            let saved = receipt.receipt().character();
            let version = s.version(saved);
            let latest = store
                .load(handle.owner, handle.character)
                .map_err(map_store)?;
            if &latest != saved {
                return Err(s.fail(LocalSessionError::Conflict));
            }
            let main = receipt
                .plan_main_sync(Some(projection))
                .map_err(LocalSessionError::Sync)?;
            if s.next_output > u32::from(u16::MAX) {
                return Err(s.fail(LocalSessionError::SequenceExhausted));
            }
            let bytes = encode_inventory_frame(s.next_output as u16, &main)
                .map_err(|e| s.fail(LocalSessionError::Wire(e)))?;
            s.next_output += 1;
            s.pending_charm = None;
            s.presented = None;
            s.offered = Some(version);
            s.awaiting_sync_confirmation = true;
            return Ok(bytes);
        }
        let receipt = s
            .pending_sync
            .as_ref()
            .ok_or(LocalSessionError::MissingSync)?;
        if receipt.title_bag_slot.is_some() {
            return Err(LocalSessionError::NeedsTitleSync);
        }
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
    /// 同次称号提交的N13及必要空bag N14，实际完整钱包/属性投影缺失就不产生前置输出。
    /// 不生成N2或提前释放穿戴N14；后续必须由可信独立人物刷新确认门控。
    pub fn prepare_title_sync_trusted(
        &mut self,
        handle: LocalSessionHandle,
        projection: &TrustedInventoryProjection,
    ) -> Result<LocalTitleSyncPrelude, LocalSessionError> {
        let store = self.store;
        let s = self.current_mut(handle)?;
        if s.deferred_title_sync.is_some() {
            return Err(LocalSessionError::NeedsActorRefresh);
        }
        let receipt = s
            .pending_sync
            .as_ref()
            .ok_or(LocalSessionError::MissingSync)?;
        if receipt.title_bag_slot.is_none() {
            return Err(LocalSessionError::MissingSync);
        }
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
        let Some(worn) = plan.worn_title else {
            return Err(s.fail(LocalSessionError::Invariant));
        };
        if !plan.requires_actor_refresh {
            return Err(s.fail(LocalSessionError::Invariant));
        }
        let prelude_count = 1 + u32::from(plan.emptied_bag.is_some());
        // 为剩余完整前置通知与随后worn N14预留；N2不计入本合成序列。
        if s.next_output + prelude_count > u32::from(u16::MAX) {
            return Err(s.fail(LocalSessionError::SequenceExhausted));
        }
        let main = encode_inventory_frame(s.next_output as u16, &plan.main)
            .map_err(|e| s.fail(LocalSessionError::Wire(e)))?;
        let emptied_bag = plan
            .emptied_bag
            .as_ref()
            .map(|body| encode_inventory_frame((s.next_output + 1) as u16, body))
            .transpose()
            .map_err(|e| s.fail(LocalSessionError::Wire(e)))?;
        s.next_output += prelude_count;
        s.pending_sync = None;
        s.presented = None;
        s.offered = None;
        s.deferred_title_sync = Some(DeferredTitleSync { version, worn });
        Ok(LocalTitleSyncPrelude {
            version,
            main,
            emptied_bag,
        })
    }

    /// 仅在可信外部实际完成前置输出及人物刷新后确认同次角色版本。
    /// 本实现没有真实N2来源/发送，客户端任意声明不可调用此方法；合成测试可模拟独立完成边界。
    /// 只有此时释放此前保留的称号N14，之后仍需确认实际展示。
    pub fn confirm_title_actor_refresh_trusted(
        &mut self,
        handle: LocalSessionHandle,
        version: CharacterVersion,
    ) -> Result<Vec<u8>, LocalSessionError> {
        let store = self.store;
        let s = self.current_mut(handle)?;
        let deferred = s
            .deferred_title_sync
            .as_ref()
            .ok_or(LocalSessionError::MissingSync)?;
        if deferred.version != version {
            return Err(s.fail(LocalSessionError::Conflict));
        }
        let latest = store
            .load(handle.owner, handle.character)
            .map_err(map_store)?;
        if s.version(&latest) != version {
            return Err(s.fail(LocalSessionError::Conflict));
        }
        if s.next_output > u32::from(u16::MAX) {
            return Err(s.fail(LocalSessionError::SequenceExhausted));
        }
        let bytes = encode_inventory_frame(s.next_output as u16, &deferred.worn)
            .map_err(|e| s.fail(LocalSessionError::Wire(e)))?;
        s.next_output += 1;
        s.deferred_title_sync = None;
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
// 从已经确认的历史快照定位完整双身份，不用模板code推断实例。
// 自动槽预校验遵循原版首个未锁空装备栏；实际存档域仍会再次校验及决议。
fn title_request(
    row: &VersionedCharacter,
    wire: MoveItemspaceRequest,
) -> Result<(TitleExchangeRequest, ExpectedNativeSlot), LocalSessionError> {
    let worn = |list| matches!(list, 3 | 17);
    let worn_first = worn(wire.source.list);
    if !(worn_first && wire.destination.list == 0
        || wire.source.list == 0 && worn(wire.destination.list))
        || wire.source.slot == u16::MAX
        || wire.count > 1
    {
        return Err(LocalSessionError::UnsupportedRoute);
    }
    let bag = row
        .state
        .native_bag()
        .ok_or(LocalSessionError::NativeBagUnavailable)?;
    let wear = row
        .state
        .native_wear()
        .ok_or(LocalSessionError::NativeBagUnavailable)?;
    let auto = wire.destination.slot == u16::MAX;
    let actor = if worn_first {
        wire.source.slot
    } else if auto {
        TITLE_ACTOR_SLOT
    } else {
        wire.destination.slot
    };
    if actor != TITLE_ACTOR_SLOT {
        return Err(LocalSessionError::UnsupportedRoute);
    }
    let slot = if worn_first && auto {
        (9..=40 + bag.extra_slots())
            .find(|slot| {
                bag.slot_identity(*slot).is_none() && !bag.locked_slots().any(|s| s == *slot)
            })
            .ok_or(LocalSessionError::TitleScopeMismatch)?
    } else if worn_first {
        wire.destination.slot
    } else {
        wire.source.slot
    };
    let resolved = ExpectedNativeSlot {
        slot,
        identity: bag.slot_identity(slot),
    };
    let item = resolved.identity.map(|i| i.item.get());
    let wore = wear.title().map(|i| i.item.get());
    if item.is_some_and(|i| i != u64::from(TITLE_ITEM))
        || wore.is_some_and(|i| i != u64::from(TITLE_ITEM))
        || item.is_none() && wore.is_none()
    {
        return Err(LocalSessionError::UnsupportedRoute);
    }
    let request = TitleExchangeRequest {
        bag: if worn_first && auto {
            TitleBagPosition::AutoUnequip
        } else {
            TitleBagPosition::Explicit(resolved)
        },
        actor_slot: actor,
        expected_worn: wear.title(),
        count: wire.count,
    };
    Ok((request, resolved))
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
    #[test]
    fn title_requires_four_output_positions_before_actual_commit() {
        use dof100_domain::{
            EquipmentInstance, Inventory, ItemId, NativeBagState, NativeStack, NativeWearState,
        };
        use dof100_wire::{MovePosition, encode_c19_fixture};
        use std::num::NonZeroU64;
        let store = MemoryCharacterRepository::default();
        let owner = AccountId::new(1).unwrap();
        let id = CharacterId::new(1).unwrap();
        let item = ItemId::new(u64::from(TITLE_ITEM)).unwrap();
        let rules = InventoryRules::new(10, [(item, 1)]).unwrap();
        let mut state = Character::restore_with_inventory(
            id,
            owner,
            "合成序号".into(),
            1,
            0,
            Inventory::from_counts(&rules, [(item, 1)]).unwrap(),
        )
        .unwrap();
        state
            .initialize_native_bag(
                NativeBagState::restore(
                    0,
                    vec![NativeStack {
                        slot: 9,
                        item,
                        quantity: 1,
                    }],
                    [],
                    [EquipmentInstance {
                        slot: 9,
                        id: NonZeroU64::MIN,
                    }],
                    NonZeroU64::new(2).unwrap(),
                )
                .unwrap(),
            )
            .unwrap();
        state
            .initialize_native_wear(NativeWearState::empty())
            .unwrap();
        let row = store.create(state).unwrap();
        let version = CharacterVersion {
            owner,
            id,
            revision: row.revision,
        };
        let mut host = LocalSessionHost::new(&store, &rules);
        let wire = MoveItemspaceRequest {
            source: MovePosition {
                list: 0,
                slot: 9,
                code: TITLE_ITEM,
            },
            count: 1,
            destination: MovePosition {
                list: 3,
                slot: TITLE_ACTOR_SLOT,
                code: 0,
            },
            destination_stack: 0,
            actor: 0,
            opaque_tail: [0; 2],
        };
        let projection = TrustedTitleRecordProjection {
            owner,
            character: id,
            revision: row.revision,
            bag: ExpectedNativeSlot {
                slot: 9,
                identity: row.state.native_bag().unwrap().slot_identity(9),
            },
            worn: None,
            equipment_records: TitleRecordEvidence::ConfirmedAbsent,
            skill_switch_records: TitleRecordEvidence::ConfirmedAbsent,
        };
        let h = host.open_trusted(owner, version).unwrap();
        host.read_selected_trusted(h).unwrap();
        host.confirm_presented_trusted(h, version).unwrap();
        host.arm_original_title_trusted(h, 0, wire, projection)
            .unwrap();
        host.current_mut(h).unwrap().next_output = u32::from(u16::MAX) - 2;
        assert_eq!(
            host.feed(h, &encode_c19_fixture(1, 0, wire).unwrap()),
            Err(LocalSessionError::SequenceExhausted)
        );
        assert_eq!(store.load(owner, id).unwrap(), row);
        assert_eq!(
            host.read_selected_trusted(h),
            Err(LocalSessionError::Closed)
        );
    }
}
