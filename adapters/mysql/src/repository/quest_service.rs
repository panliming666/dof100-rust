//! Existing synthetic quest journal service, bound to the configured codec catalogs.
use super::MysqlCharacterRepository;
use dof100_domain::{
    Character, InventoryRules, QuestCatalog, QuestError, QuestId, VerifiedQuestEvent,
};
use dof100_storage::{
    CharacterQuestRepository, CharacterVersion, QuestTransactionError, StoreError,
    VersionedCharacter,
};

impl MysqlCharacterRepository<'_> {
    fn quest_transaction(
        &self,
        expected: CharacterVersion,
        apply: impl FnOnce(&mut Character) -> Result<(), QuestError>,
    ) -> Result<VersionedCharacter, QuestTransactionError> {
        self.write(|tx| {
            let current = self.read_row(tx, true, expected.owner, expected.id)?;
            if current.revision != expected.revision {
                return Err(StoreError::RevisionConflict.into());
            }
            let mut candidate = current.state.clone();
            apply(&mut candidate)?;
            let next = current.checked_replacement(expected.revision, candidate)?;
            let payload = self.encode_checked(&next)?;
            Self::update_checked(tx, &next, expected.revision, payload)?;
            Ok(next)
        })
    }
}

impl CharacterQuestRepository for MysqlCharacterRepository<'_> {
    fn start_quest(
        &self,
        expected: CharacterVersion,
        catalog: &QuestCatalog,
        id: QuestId,
    ) -> Result<VersionedCharacter, QuestTransactionError> {
        // Same IDs and step counts do not establish the same quest definitions/rewards.
        if catalog != self.quests {
            return Err(StoreError::Unavailable.into());
        }
        self.quest_transaction(expected, |role| role.start_quest(self.quests, id))
    }

    fn advance_quest(
        &self,
        expected: CharacterVersion,
        catalog: &QuestCatalog,
        rules: &InventoryRules,
        id: QuestId,
        step: usize,
        event: VerifiedQuestEvent,
    ) -> Result<VersionedCharacter, QuestTransactionError> {
        if catalog != self.quests || rules != self.rules {
            return Err(StoreError::Unavailable.into());
        }
        self.quest_transaction(expected, |role| {
            role.advance_quest(self.quests, self.rules, id, step, event)
        })
    }
}
