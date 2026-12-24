//! 仅可信宿主当前选角的原版 C25 材料制作事务；不是网络授权、报文或 ACK。
use crate::ErrorCode;
use dof100_domain::{
    AccountId, InventoryRules, NativeBagError, NativeStack, QuestId, QuestProgress,
    RogerProductionDebit, RogerProductionError, RogerRecipe, plan_roger_production,
};
use dof100_storage::{CharacterRepository, CharacterVersion, VersionedCharacter};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RogerProductionPhase {
    Town,
    Other,
}

/// 只能由可信宿主从当前选角和实际场景构造；不得从 C25 或客户端自报字段反序列化。
/// 当前没有真实宿主接入。角色版本绑定 job 投影；None 表示未知，不猜默认职业。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RogerProductionContext {
    pub selected: Option<CharacterVersion>,
    pub current_player: bool,
    pub phase: RogerProductionPhase,
    pub dead: bool,
    pub special_run: u8,
    pub special_party: u32,
    pub raid: bool,
    pub town: u32,
    pub area: u32,
    pub job: Option<i32>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RogerProductionRequest {
    pub recipe: u32,
    pub quantity: u16,
}

/// 只从实际仓储 CAS 成功且完整返回记录符合候选时产生，不提供客户端 ACK。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommittedRogerProduction {
    character: VersionedCharacter,
    recipe: RogerRecipe,
    quantity: u16,
    gold_cost: u32,
    debits: Vec<RogerProductionDebit>,
    gained: NativeStack,
    resulting_stack: NativeStack,
}
impl CommittedRogerProduction {
    pub fn character(&self) -> &VersionedCharacter {
        &self.character
    }
    pub fn recipe(&self) -> RogerRecipe {
        self.recipe
    }
    pub fn quantity(&self) -> u16 {
        self.quantity
    }
    pub fn gold_cost(&self) -> u32 {
        self.gold_cost
    }
    pub fn debits(&self) -> &[RogerProductionDebit] {
        &self.debits
    }
    pub fn gained(&self) -> NativeStack {
        self.gained
    }
    pub fn resulting_stack(&self) -> NativeStack {
        self.resulting_stack
    }
}

impl From<RogerProductionError> for ErrorCode {
    fn from(e: RogerProductionError) -> Self {
        match e {
            RogerProductionError::InsufficientGold => Self::InsufficientGold,
            RogerProductionError::InsufficientUnlockedMaterials => Self::InsufficientItems,
            RogerProductionError::MaterialBagFull => Self::CapacityExceeded,
            RogerProductionError::GoldOutOfBounds => Self::Overflow,
            RogerProductionError::Bag(NativeBagError::MissingState) => Self::Unavailable,
            RogerProductionError::Inventory(e) => e.into(),
            _ => Self::InvalidCommand,
        }
    }
}

pub struct RogerProductionService<'a, R> {
    store: &'a R,
    rules: &'a InventoryRules,
}
impl<'a, R: CharacterRepository> RogerProductionService<'a, R> {
    pub fn new(store: &'a R, rules: &'a InventoryRules) -> Self {
        Self { store, rules }
    }

    /// 独立可信 caller、当前角色版本及场景均须由宿主保障。
    /// 不从客户端判断当前会话，不重试未知提交，也不生成成功报文。
    pub fn produce_trusted(
        &self,
        caller: AccountId,
        context: RogerProductionContext,
        request: RogerProductionRequest,
    ) -> Result<CommittedRogerProduction, ErrorCode> {
        let expected = context
            .selected
            .filter(|v| v.owner == caller && context.current_player)
            .ok_or(ErrorCode::CharacterUnavailable)?;
        if context.phase != RogerProductionPhase::Town
            || context.dead
            || context.special_run != 0
            || context.special_party != 0
            || context.raid
            || !context.job.is_some_and(|j| (0..16).contains(&j))
        {
            return Err(ErrorCode::EligibilityRequired);
        }
        let melvin = match (context.town, context.area) {
            (40, 0 | 3) => false,
            (6, 0) => true,
            _ => return Err(ErrorCode::EligibilityRequired),
        };
        let current = self.store.load(caller, expected.id)?;
        if current.state.owner() != caller || current.state.id() != expected.id {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if current.revision != expected.revision {
            return Err(ErrorCode::Conflict);
        }
        // EffectiveCompleted 的场景补充分支没有3515，必须持久完成记录。
        let gent_quest = QuestId::new(3515).map_err(|_| ErrorCode::Unavailable)?;
        if current.state.level() < 1
            || (melvin
                && (current.state.level() < 63
                    || current.state.quests().progress(gent_quest) != Some(QuestProgress::Completed)))
        {
            return Err(ErrorCode::EligibilityRequired);
        }
        let plan = plan_roger_production(
            &current.state,
            self.rules,
            request.recipe,
            request.quantity,
        )?;
        // 明确比较完整预期记录。仓储返回异常的成功态不能作为支付/奖励的证明。
        let next = current.checked_replacement(expected.revision, plan.replacement().clone())?;
        let saved = self.store.save(expected.revision, next.state.clone())?;
        if saved != next {
            return Err(ErrorCode::CommitOutcomeUnknown);
        }
        Ok(CommittedRogerProduction {
            character: saved,
            recipe: plan.recipe,
            quantity: plan.quantity,
            gold_cost: plan.gold_cost,
            debits: plan.debits,
            gained: plan.gained,
            resulting_stack: plan.resulting_stack,
        })
    }
}
