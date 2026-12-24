//! 通用合成任务步骤；游戏事件必须由可信业务系统核验，不接受客户端自报完成。
use crate::{Character, DomainError, InventoryError, InventoryRules, ItemChange, ItemId};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fmt,
    num::NonZeroU64,
};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct QuestId(NonZeroU64);

impl QuestId {
    pub fn get(self) -> u64 {
        self.0.get()
    }
    pub fn new(id: u64) -> Result<Self, QuestError> {
        NonZeroU64::new(id)
            .map(Self)
            .ok_or(QuestError::InvalidDefinition)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuestSignal {
    NpcDialogue(NonZeroU64),
    ObjectInteraction(NonZeroU64),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct VerifiedQuestEvent {
    pub id: NonZeroU64,
    pub signal: QuestSignal,
}

/// 材料与奖励仅来自目录，不能由事件发送者指定。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuestStep {
    pub signal: QuestSignal,
    pub materials: Vec<(ItemId, u64)>,
    pub rewards: Vec<(ItemId, u64)>,
    pub reward_gold: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuestDefinition {
    pub id: QuestId,
    pub prerequisites: Vec<QuestId>,
    pub steps: Vec<QuestStep>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuestProgress {
    Active { next_step: usize },
    Completed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum QuestError {
    InvalidDefinition,
    InvalidJournal,
    UnknownQuest,
    PrerequisiteMissing,
    AlreadyStarted,
    NotActive,
    WrongStep,
    WrongSignal,
    DuplicateEvent,
    Inventory(InventoryError),
    Gold(DomainError),
}

impl fmt::Display for QuestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "synthetic quest failed: {self:?}")
    }
}
impl Error for QuestError {}
impl From<InventoryError> for QuestError {
    fn from(error: InventoryError) -> Self {
        Self::Inventory(error)
    }
}
impl From<DomainError> for QuestError {
    fn from(error: DomainError) -> Self {
        Self::Gold(error)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct QuestCatalog {
    definitions: BTreeMap<QuestId, QuestDefinition>,
}

impl QuestCatalog {
    pub fn new(definitions: impl IntoIterator<Item = QuestDefinition>) -> Result<Self, QuestError> {
        let mut entries = BTreeMap::new();
        for definition in definitions {
            if definition.steps.is_empty()
                || definition.steps.iter().any(|step| {
                    step.materials
                        .iter()
                        .chain(&step.rewards)
                        .any(|(_, qty)| *qty == 0)
                })
                || definition
                    .prerequisites
                    .iter()
                    .copied()
                    .collect::<BTreeSet<_>>()
                    .len()
                    != definition.prerequisites.len()
            {
                return Err(QuestError::InvalidDefinition);
            }
            if entries.insert(definition.id, definition).is_some() {
                return Err(QuestError::InvalidDefinition);
            }
        }
        // 非递归拓扑校验：未知依赖或环路均无法清空。
        let mut resolved = BTreeSet::new();
        loop {
            let before = resolved.len();
            for definition in entries.values() {
                if definition
                    .prerequisites
                    .iter()
                    .all(|id| resolved.contains(id))
                {
                    resolved.insert(definition.id);
                }
            }
            if resolved.len() == entries.len() {
                break;
            }
            if resolved.len() == before {
                return Err(QuestError::InvalidDefinition);
            }
        }
        Ok(Self {
            definitions: entries,
        })
    }

    fn get(&self, id: QuestId) -> Result<&QuestDefinition, QuestError> {
        self.definitions.get(&id).ok_or(QuestError::UnknownQuest)
    }
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct QuestJournal {
    progress: BTreeMap<QuestId, QuestProgress>,
    consumed_events: BTreeSet<NonZeroU64>,
}

impl QuestJournal {
    /// 仅用于可信快照恢复；检查目录依赖、活动索引、重复记录及事件计数。
    pub fn restore(
        catalog: &QuestCatalog,
        progress: impl IntoIterator<Item = (QuestId, QuestProgress)>,
        consumed_events: impl IntoIterator<Item = NonZeroU64>,
    ) -> Result<Self, QuestError> {
        let mut journal = Self::default();
        let mut completed_steps = 0_usize;
        for (id, progress) in progress {
            let definition = catalog.get(id)?;
            let steps = match progress {
                QuestProgress::Active { next_step } if next_step < definition.steps.len() => {
                    next_step
                }
                QuestProgress::Active { .. } => return Err(QuestError::InvalidJournal),
                QuestProgress::Completed => definition.steps.len(),
            };
            completed_steps = completed_steps
                .checked_add(steps)
                .ok_or(QuestError::InvalidJournal)?;
            if journal.progress.insert(id, progress).is_some() {
                return Err(QuestError::InvalidJournal);
            }
        }
        for id in journal.progress.keys() {
            if catalog
                .get(*id)?
                .prerequisites
                .iter()
                .any(|id| journal.progress(*id) != Some(QuestProgress::Completed))
            {
                return Err(QuestError::InvalidJournal);
            }
        }
        for event in consumed_events {
            if !journal.consumed_events.insert(event) {
                return Err(QuestError::InvalidJournal);
            }
        }
        if journal.consumed_events.len() != completed_steps {
            return Err(QuestError::InvalidJournal);
        }
        Ok(journal)
    }

    pub fn records(&self) -> impl Iterator<Item = (QuestId, QuestProgress)> + '_ {
        self.progress.iter().map(|(&id, &progress)| (id, progress))
    }

    pub fn consumed_events(&self) -> impl Iterator<Item = NonZeroU64> + '_ {
        self.consumed_events.iter().copied()
    }

    pub fn progress(&self, id: QuestId) -> Option<QuestProgress> {
        self.progress.get(&id).copied()
    }
}

impl Character {
    pub fn quests(&self) -> &QuestJournal {
        &self.quests
    }

    pub fn start_quest(&mut self, catalog: &QuestCatalog, id: QuestId) -> Result<(), QuestError> {
        let definition = catalog.get(id)?;
        if self.quests.progress(id).is_some() {
            return Err(QuestError::AlreadyStarted);
        }
        if definition
            .prerequisites
            .iter()
            .any(|id| self.quests.progress(*id) != Some(QuestProgress::Completed))
        {
            return Err(QuestError::PrerequisiteMissing);
        }
        self.quests
            .progress
            .insert(id, QuestProgress::Active { next_step: 0 });
        Ok(())
    }

    /// 事件由可信服务层提供；按指定活动步骤结算，失败不记录事件、不推进或部分入账。
    /// 目录在本阶段必须固定，目录变更/迁移及已消费事件生命周期尚未定义。
    pub fn advance_quest(
        &mut self,
        catalog: &QuestCatalog,
        rules: &InventoryRules,
        id: QuestId,
        expected_step: usize,
        event: VerifiedQuestEvent,
    ) -> Result<(), QuestError> {
        let definition = catalog.get(id)?;
        if self.quests.consumed_events.contains(&event.id) {
            return Err(QuestError::DuplicateEvent);
        }
        let Some(QuestProgress::Active { next_step }) = self.quests.progress(id) else {
            return Err(QuestError::NotActive);
        };
        if expected_step != next_step {
            return Err(QuestError::WrongStep);
        }
        let step = definition
            .steps
            .get(next_step)
            .ok_or(QuestError::WrongStep)?;
        if step.signal != event.signal {
            return Err(QuestError::WrongSignal);
        }
        let gold = self
            .gold
            .checked_add(step.reward_gold)
            .ok_or(DomainError::GoldOverflow)?;
        let changes: Vec<_> = step
            .materials
            .iter()
            .map(|&(item, quantity)| ItemChange::Deduct { item, quantity })
            .chain(
                step.rewards
                    .iter()
                    .map(|&(item, quantity)| ItemChange::Grant { item, quantity }),
            )
            .collect();
        // 既有背包事务成功之前不改变金币、进度或事件记录。
        if !changes.is_empty() {
            self.inventory.apply_batch(rules, &changes)?;
        }
        self.gold = gold;
        let next_step = next_step + 1; // 当前索引已通过 Vec::get，必小于 len。
        let progress = if next_step == definition.steps.len() {
            QuestProgress::Completed
        } else {
            QuestProgress::Active { next_step }
        };
        self.quests.progress.insert(id, progress);
        self.quests.consumed_events.insert(event.id);
        Ok(())
    }
}
