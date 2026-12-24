//! C305 原版账号金库开通的可信 typed 应用边界。
//! 不提供网络、认证、普通 Command、C305 ACK 或 N13 仓库列表。
use crate::ErrorCode;
use dof100_domain::{AccountCargoError, AccountId};
use dof100_storage::{
    AccountCargoOpenRequest, AccountCargoReceipt, AccountCargoRepository,
    AccountCargoTransactionError, AccountCargoVersion, CharacterVersion, VersionedAccountCargo,
    VersionedCharacter,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountCargoPhase {
    Town,
    Other,
    Unknown,
}

/// 必须由已经独立核实身份、当前所选角色及场景的可信宿主提供；
/// 此值不是授权令牌，不能从客户端数据自行构造可信上下文。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountCargoContext {
    pub selected: Option<CharacterVersion>,
    pub phase: AccountCargoPhase,
}

/// 仅已知账号金库头。不假设完整物品列表或金库金币；不是 N13。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountCargoHeaderProjection {
    pub version: AccountCargoVersion,
    pub capacity: u16,
}

impl AccountCargoHeaderProjection {
    fn from_header(row: VersionedAccountCargo) -> Self {
        Self {
            version: AccountCargoVersion {
                owner: row.state.owner(),
                revision: row.revision,
            },
            capacity: row.state.capacity(),
        }
    }
}

/// 两次独立只读查询的结果，不是跨实体一致性快照或提交回执。
/// 后续开通必须再次通过真实仓储的双版本 CAS。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountCargoHeaderRead {
    pub character: CharacterVersion,
    pub header: AccountCargoHeaderProjection,
}

/// 只能由本服务在仓储成功提交并通过回执范围检查后构造。
/// 成功回执及派生头部只代表开通这笔提交，不代表之后仍为当前记录。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommittedAccountCargo {
    receipt: AccountCargoReceipt,
}

impl CommittedAccountCargo {
    pub fn receipt(&self) -> &AccountCargoReceipt {
        &self.receipt
    }

    pub fn header_projection(&self) -> AccountCargoHeaderProjection {
        AccountCargoHeaderProjection::from_header(self.receipt.cargo)
    }
}

impl From<AccountCargoTransactionError> for ErrorCode {
    fn from(value: AccountCargoTransactionError) -> Self {
        match value {
            AccountCargoTransactionError::Store(error) => error.into(),
            AccountCargoTransactionError::Domain(error) => match error {
                AccountCargoError::WrongAccount => Self::CharacterUnavailable,
                AccountCargoError::AlreadyOpened => Self::Conflict,
                AccountCargoError::InsufficientGold => Self::InsufficientGold,
                AccountCargoError::LevelTooLow | AccountCargoError::GoldOutsideOriginalRange => {
                    Self::InvalidCommand
                }
            },
        }
    }
}

pub struct AccountCargoService<'a, R> {
    store: &'a R,
}

fn selected_town_trusted(
    caller: AccountId,
    context: AccountCargoContext,
) -> Result<CharacterVersion, ErrorCode> {
    let selected = context.selected.ok_or(ErrorCode::CharacterUnavailable)?;
    if selected.owner != caller {
        return Err(ErrorCode::CharacterUnavailable);
    }
    if context.phase != AccountCargoPhase::Town {
        return Err(ErrorCode::InvalidCommand);
    }
    Ok(selected)
}

fn verify_selected(expected: CharacterVersion, row: &VersionedCharacter) -> Result<(), ErrorCode> {
    if row.state.owner() != expected.owner || row.state.id() != expected.id {
        return Err(ErrorCode::CharacterUnavailable);
    }
    if row.revision != expected.revision {
        return Err(ErrorCode::Conflict);
    }
    Ok(())
}

impl<'a, R: AccountCargoRepository> AccountCargoService<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }

    /// 仅可信宿主显式读取当前Town角色和账号金库头；
    /// 未知头返回仓储错误，不补建；不伪造完整仓库列表。
    pub fn read_header_trusted(
        &self,
        caller: AccountId,
        context: AccountCargoContext,
    ) -> Result<AccountCargoHeaderRead, ErrorCode> {
        let selected = selected_town_trusted(caller, context)?;
        let row = self.store.load(caller, selected.id)?;
        verify_selected(selected, &row)?;
        let cargo = self.store.load_account_cargo(caller)?;
        if cargo.state.owner() != caller {
            return Err(ErrorCode::CharacterUnavailable);
        }
        Ok(AccountCargoHeaderRead {
            character: selected,
            header: AccountCargoHeaderProjection::from_header(cargo),
        })
    }

    /// C305 的可信 typed 调用。请求中仅有角色/账号预期版本，不能提供
    /// 金币扣费、初始化容量或身份授权。所有上下文比较先于仓储访问。
    /// 真实仓储调用恰好一次；任何未知提交结果都不重试。
    pub fn open_trusted(
        &self,
        caller: AccountId,
        context: AccountCargoContext,
        request: AccountCargoOpenRequest,
    ) -> Result<CommittedAccountCargo, ErrorCode> {
        let selected = selected_town_trusted(caller, context)?;
        if caller != request.character.owner
            || caller != request.cargo.owner
            || selected.id != request.character.id
        {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if selected.revision != request.character.revision {
            return Err(ErrorCode::Conflict);
        }
        let receipt = self.store.open_account_cargo(request)?;
        // 仓储是实际提交权限边界。若它异常地返回了不属于这一笔的成功回执，
        // 我们不能断言没有提交，故保守返回未知结果，而非成功/普通拒绝或重试。
        if receipt.character.state.owner() != caller
            || receipt.character.state.id() != selected.id
            || Some(receipt.character.revision) != selected.revision.checked_add(1)
            || receipt.cargo.state.owner() != caller
            || Some(receipt.cargo.revision) != request.cargo.revision.checked_add(1)
            || receipt.cargo.state.capacity() != dof100_domain::ACCOUNT_CARGO_INITIAL_SLOTS
        {
            return Err(ErrorCode::CommitOutcomeUnknown);
        }
        Ok(CommittedAccountCargo { receipt })
    }
}
