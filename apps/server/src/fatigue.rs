//! 仅可信内部入口，未开放网络命令或真实场景切换。
use crate::ErrorCode;
use dof100_domain::{
    AccountId, CharacterId, DungeonId, FatigueDay, FatigueError, OrdinaryDungeonCatalog,
};
use dof100_storage::{
    CharacterFatigueRepository, CharacterVersion, FatigueTransactionError, VersionedCharacter,
};
use dof100_wire::ServerBody;
use std::num::NonZeroU64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OrdinaryEntryEvent {
    pub owner: AccountId,
    pub character: CharacterId,
    pub dungeon: DungeonId,
    pub entry_id: NonZeroU64,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FatigueReceipt {
    pub character: VersionedCharacter,
    /// 仅已完成仓储提交的疲劳快照产生 N36 消息体，不是实际发送。
    pub notification: ServerBody,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FatigueRefreshReceipt {
    pub character: VersionedCharacter,
    /// 同日无需更新时不生成重复的日常 N36 通知。
    pub notification: Option<ServerBody>,
}
impl From<FatigueTransactionError> for ErrorCode {
    fn from(error: FatigueTransactionError) -> Self {
        match error {
            FatigueTransactionError::Store(error) => error.into(),
            FatigueTransactionError::Domain(
                FatigueError::DuplicateEntry | FatigueError::AlreadyInitialized,
            ) => Self::Conflict,
            FatigueTransactionError::Domain(FatigueError::InsufficientFatigue) => {
                Self::InsufficientFatigue
            }
            FatigueTransactionError::Domain(FatigueError::Uninitialized) => Self::Unavailable,
            _ => Self::InvalidCommand,
        }
    }
}
/// 时钟由可信服务端提供，不接受事件或客户端传递的日期。
pub struct OrdinaryEntryService<'a, R, C> {
    store: &'a R,
    catalog: &'a OrdinaryDungeonCatalog,
    clock: C,
}
impl<'a, R: CharacterFatigueRepository, C: Fn() -> i64> OrdinaryEntryService<'a, R, C> {
    pub fn new(store: &'a R, catalog: &'a OrdinaryDungeonCatalog, clock: C) -> Self {
        Self {
            store,
            catalog,
            clock,
        }
    }
    fn receipt(character: VersionedCharacter) -> Result<FatigueReceipt, ErrorCode> {
        let state = character.state.fatigue().ok_or(ErrorCode::Unavailable)?;
        let notification = ServerBody::Fatigue {
            used: state.used(),
            limit: state.limit(),
        };
        Ok(FatigueReceipt {
            character,
            notification,
        })
    }
    pub fn refresh_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
    ) -> Result<FatigueRefreshReceipt, ErrorCode> {
        if caller != expected.owner {
            return Err(ErrorCode::CharacterUnavailable);
        }
        let receipt = Self::receipt(
            self.store
                .refresh_fatigue(expected, FatigueDay::from_unix_seconds((self.clock)()))?,
        )?;
        let notification =
            (receipt.character.revision != expected.revision).then_some(receipt.notification);
        Ok(FatigueRefreshReceipt {
            character: receipt.character,
            notification,
        })
    }
    /// 外层必须先验证副本类型、单人场景、角色状态与实际入场资格，并生成可信唯一事件。
    pub fn admit_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        event: OrdinaryEntryEvent,
    ) -> Result<FatigueReceipt, ErrorCode> {
        if caller != expected.owner || caller != event.owner || expected.id != event.character {
            return Err(ErrorCode::CharacterUnavailable);
        }
        Self::receipt(self.store.admit_ordinary(
            expected,
            self.catalog,
            event.dungeon,
            FatigueDay::from_unix_seconds((self.clock)()),
            event.entry_id,
        )?)
    }
}
