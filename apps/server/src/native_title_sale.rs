//! 原版普通称号卖出可信应用层；不实现 C22 原始报文或实际网络。
use dof100_domain::{
    AccountId, ExpectedNativeSlot, InventoryRules, NativeTitleSaleError, NativeTitleSaleLine,
    TrustedTitleSaleEvidence, plan_native_title_sale,
};
use dof100_storage::{CharacterRepository, CharacterVersion, StoreError, VersionedCharacter};

/// 只能由独立可信宿主确认当前选角与实际普通商店资格。
/// 本切片保守限制为存活普通城镇、非特殊会话；不推断原版其他入口。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeTitleSaleContext {
    pub selected: Option<CharacterVersion>,
    pub current_player: bool,
    pub town: bool,
    pub dead: bool,
    pub special_run: u8,
    pub special_party: u32,
    pub raid: bool,
    pub ordinary_shop_verified: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeTitleSaleServiceError {
    EligibilityRequired,
    Domain(NativeTitleSaleError),
    Store(StoreError),
}

impl From<NativeTitleSaleError> for NativeTitleSaleServiceError {
    fn from(error: NativeTitleSaleError) -> Self {
        Self::Domain(error)
    }
}

impl From<StoreError> for NativeTitleSaleServiceError {
    fn from(error: StoreError) -> Self {
        Self::Store(error)
    }
}

/// 封闭真实提交回执，仅实际 CAS 后完整记录相符才产生。
/// 不是原版客户端 ACK；暂不编码原版 C22 请求或响应。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommittedNativeTitleSale {
    character: VersionedCharacter,
    sold: Vec<ExpectedNativeSlot>,
    gold_before: u64,
    gold_after: u64,
}

impl CommittedNativeTitleSale {
    pub fn character(&self) -> &VersionedCharacter {
        &self.character
    }
    pub fn sold(&self) -> &[ExpectedNativeSlot] {
        &self.sold
    }
    pub fn gold_before(&self) -> u64 {
        self.gold_before
    }
    pub fn gold_after(&self) -> u64 {
        self.gold_after
    }
}

pub struct NativeTitleSaleService<'a, R> {
    store: &'a R,
    rules: &'a InventoryRules,
}
impl<'a, R: CharacterRepository> NativeTitleSaleService<'a, R> {
    pub fn new(store: &'a R, rules: &'a InventoryRules) -> Self {
        Self { store, rules }
    }

    /// 一个真实角色版本一次 load + CAS。未知提交不重试。
    pub fn sell_trusted(
        &self,
        caller: AccountId,
        context: NativeTitleSaleContext,
        lines: &[NativeTitleSaleLine],
        evidence: Option<TrustedTitleSaleEvidence<'_>>,
    ) -> Result<CommittedNativeTitleSale, NativeTitleSaleServiceError> {
        use NativeTitleSaleServiceError as E;
        let expected = context
            .selected
            .filter(|v| v.owner == caller && context.current_player)
            .ok_or(StoreError::NotFound)?;
        if !context.town
            || context.dead
            || context.special_run != 0
            || context.special_party != 0
            || context.raid
            || !context.ordinary_shop_verified
        {
            return Err(E::EligibilityRequired);
        }
        let current = self.store.load(caller, expected.id)?;
        if current.state.owner() != caller || current.state.id() != expected.id {
            return Err(StoreError::NotFound.into());
        }
        if current.revision != expected.revision {
            return Err(StoreError::RevisionConflict.into());
        }
        let plan = plan_native_title_sale(
            &current.state,
            current.revision,
            self.rules,
            lines,
            evidence,
        )?;
        let next = current.checked_replacement(expected.revision, plan.replacement().clone())?;
        let saved = self.store.save(expected.revision, next.state.clone())?;
        if saved != next {
            return Err(StoreError::CommitOutcomeUnknown.into());
        }
        Ok(CommittedNativeTitleSale {
            character: saved,
            sold: plan.sold().to_vec(),
            gold_before: plan.gold_before(),
            gold_after: plan.gold_after(),
        })
    }
}
