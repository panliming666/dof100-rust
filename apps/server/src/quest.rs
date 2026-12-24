//! 可信任务服务入口。绝不将网络输入直接当作已验证事件。
use crate::{ErrorCode, Response};
use dof100_domain::{
    AccountId, CharacterId, InventoryRules, QuestCatalog, QuestError, QuestId, VerifiedQuestEvent,
};
use dof100_storage::{CharacterQuestRepository, CharacterVersion, QuestTransactionError};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CharacterQuestEvent {
    pub owner: AccountId,
    pub character: CharacterId,
    pub quest: QuestId,
    pub step: usize,
    pub event: VerifiedQuestEvent,
}

/// 此对象由可信任务事件处理器持有；普通 Command 不含任务推进命令。
pub struct QuestService<'a, R> {
    store: &'a R,
    catalog: &'a QuestCatalog,
    rules: &'a InventoryRules,
}

impl From<QuestTransactionError> for ErrorCode {
    fn from(error: QuestTransactionError) -> Self {
        match error {
            QuestTransactionError::Store(error) => error.into(),
            QuestTransactionError::Domain(error) => match error {
                QuestError::Inventory(error) => error.into(),
                QuestError::Gold(error) => error.into(),
                QuestError::DuplicateEvent | QuestError::AlreadyStarted => Self::Conflict,
                _ => Self::InvalidCommand,
            },
        }
    }
}

impl<'a, R: CharacterQuestRepository> QuestService<'a, R> {
    pub fn new(store: &'a R, catalog: &'a QuestCatalog, rules: &'a InventoryRules) -> Self {
        Self {
            store,
            catalog,
            rules,
        }
    }

    pub fn start_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        quest: QuestId,
    ) -> Result<Response, ErrorCode> {
        if caller != expected.owner {
            return Err(ErrorCode::CharacterUnavailable);
        }
        Ok(Response::Character(self.store.start_quest(
            expected,
            self.catalog,
            quest,
        )?))
    }

    pub fn advance_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        event: CharacterQuestEvent,
    ) -> Result<Response, ErrorCode> {
        if caller != expected.owner || caller != event.owner || expected.id != event.character {
            return Err(ErrorCode::CharacterUnavailable);
        }
        Ok(Response::Character(self.store.advance_quest(
            expected,
            self.catalog,
            self.rules,
            event.quest,
            event.step,
            event.event,
        )?))
    }
}
