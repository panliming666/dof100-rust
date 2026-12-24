//! 可信称号穿戴交换入口，不能直接映射客户端请求为资格批准。
use crate::ErrorCode;
use dof100_domain::{
    AccountId, CharacterId, InventoryRules, NativeWearError, TitleExchangeRequest,
    TrustedTitleRecordProjection, VerifiedTitleEligibility,
};
use dof100_storage::{
    CharacterNativeWearRepository, CharacterVersion, NativeWearTransactionError,
    TitleExchangeReceipt,
};
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeWearContext {
    pub owner: AccountId,
    pub character: CharacterId,
}
impl From<NativeWearTransactionError> for ErrorCode {
    fn from(error: NativeWearTransactionError) -> Self {
        match error {
            NativeWearTransactionError::Store(error) => error.into(),
            NativeWearTransactionError::Domain(error) => match error {
                NativeWearError::MissingState => Self::Unavailable,
                NativeWearError::MismatchedIdentity | NativeWearError::RecordScopeMismatch => {
                    Self::Conflict
                }
                NativeWearError::LockedSlot => Self::ItemLocked,
                NativeWearError::NoFreeEquipmentSlot => Self::CapacityExceeded,
                NativeWearError::EligibilityRequired | NativeWearError::RecordScopeRequired => {
                    Self::EligibilityRequired
                }
                NativeWearError::Inventory(error) => error.into(),
                _ => Self::InvalidCommand,
            },
        }
    }
}
pub struct NativeWearService<'a, R> {
    store: &'a R,
    rules: &'a InventoryRules,
}
impl<'a, R: CharacterNativeWearRepository> NativeWearService<'a, R> {
    pub fn new(store: &'a R, rules: &'a InventoryRules) -> Self {
        Self { store, rules }
    }
    /// 仅支持实际固定称号模板的服务器资格检查。
    /// projection须独立可信地确认两侧原始装备记录/换装引用不存在；
    /// 该类型并非认证凭证，缺失或真实属性未知拒绝，不能由客户端构造。
    pub fn exchange_original_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        context: NativeWearContext,
        request: TitleExchangeRequest,
        projection: Option<TrustedTitleRecordProjection>,
    ) -> Result<TitleExchangeReceipt, ErrorCode> {
        if caller != expected.owner || caller != context.owner || expected.id != context.character {
            return Err(ErrorCode::CharacterUnavailable);
        }
        Ok(self
            .store
            .exchange_original_title(expected, self.rules, request, projection)?)
    }
    /// 申请动作与可信业务层资格批准是分开的参数，后者不能从未验证客户端输入生成。
    pub fn exchange_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        context: NativeWearContext,
        request: TitleExchangeRequest,
        approval: Option<VerifiedTitleEligibility>,
    ) -> Result<TitleExchangeReceipt, ErrorCode> {
        if caller != expected.owner || caller != context.owner || expected.id != context.character {
            return Err(ErrorCode::CharacterUnavailable);
        }
        Ok(self
            .store
            .exchange_native_title(expected, self.rules, request, approval)?)
    }
}
