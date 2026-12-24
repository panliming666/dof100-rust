//! Same-role native faction answer CAS; no arbitrary role replacement,
//! schema change or original-client connection.
use super::MysqlCharacterRepository;
use dof100_domain::{
    native_faction_question::QuestionRequest,
    native_faction_state::{NativeFactionAnswerEffect, NativeFactionLocation},
};
use dof100_storage::{
    CharacterFactionRepository, CharacterVersion, FactionTransactionError, NativeFactionWrite,
};

impl CharacterFactionRepository for MysqlCharacterRepository<'_> {
    fn answer_native_faction(
        &self,
        expected: CharacterVersion,
        location: NativeFactionLocation,
        request: QuestionRequest,
    ) -> Result<NativeFactionWrite, FactionTransactionError> {
        self.write(|tx| {
            let current = self.read_row(tx, true, expected.owner, expected.id)?;
            let candidate = current.checked_faction_answer(expected, location, request)?;
            if candidate.effect() == NativeFactionAnswerEffect::Recorded {
                let payload = self.encode_checked(candidate.row())?;
                Self::update_checked(tx, candidate.row(), expected.revision, payload)?;
            }
            Ok(candidate)
        })
    }
}

impl dof100_storage::CharacterFactionAbandonRepository for MysqlCharacterRepository<'_> {
    fn abandon_native_faction(
        &self,
        expected: CharacterVersion,
        current_player: bool,
        quest: u16,
    ) -> Result<
        dof100_storage::NativeFactionAbandonWrite,
        dof100_storage::FactionAbandonTransactionError,
    > {
        self.write(|tx| {
            let current = self.read_row(tx, true, expected.owner, expected.id)?;
            let candidate = current.checked_faction_abandon(expected, current_player, quest)?;
            let payload = self.encode_checked(candidate.row())?;
            Self::update_checked(tx, candidate.row(), expected.revision, payload)?;
            Ok(candidate)
        })
    }
}
