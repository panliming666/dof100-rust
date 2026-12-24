//! 可信普通同背包移动服务；不解析或发送真实C19。
use crate::ErrorCode;
use dof100_domain::{AccountId, CharacterId, NativeBagError, NativeMoveRequest};
use dof100_storage::{
    CharacterNativeBagRepository, CharacterVersion, NativeBagTransactionError, NativeMoveReceipt,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeMoveContext {
    pub owner: AccountId,
    pub character: CharacterId,
}
impl From<NativeBagTransactionError> for ErrorCode {
    fn from(error: NativeBagTransactionError) -> Self {
        match error {
            NativeBagTransactionError::Store(error) => error.into(),
            NativeBagTransactionError::Domain(error) => match error {
                NativeBagError::MissingState => Self::Unavailable,
                NativeBagError::IdentityMismatch => Self::Conflict,
                NativeBagError::LockedSlot => Self::ItemLocked,
                NativeBagError::StackLimit => Self::CapacityExceeded,
                _ => Self::InvalidCommand,
            },
        }
    }
}
pub struct NativeMoveService<'a, R> {
    store: &'a R,
}
impl<'a, R: CharacterNativeBagRepository> NativeMoveService<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }
    /// caller/context来自可信会话，双槽完整身份来自已验证请求，不接真实客户端。
    pub fn move_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        context: NativeMoveContext,
        request: NativeMoveRequest,
    ) -> Result<NativeMoveReceipt, ErrorCode> {
        if caller != expected.owner || caller != context.owner || expected.id != context.character {
            return Err(ErrorCode::CharacterUnavailable);
        }
        Ok(self.store.move_native_bag(expected, request)?)
    }
}
