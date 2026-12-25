//! Independent C31 prepared response wrapper over the existing actual SQL
//! authority. Nothing here can publish or authorize a network response.
use super::*;
use dof100_server::native_early_c31_parts::PreparedEarlyC31Parts;

impl MysqlPinnedJob9QuestRepository {
    /// Existing isolated C31 transaction exactly once, then a read-only
    /// current-role recheck. A postcommit recheck/projection failure is kept
    /// separate from the actual outcome, never changed into a rejection.
    /// A first-acceptance prefix lacks N342/N21 and must not be published.
    pub fn accept_c31_with_prepared_parts(
        &self,
        caller: AccountId,
        selected: &MysqlPinnedJob9QuestSelection<'_>,
        body: &[u8],
    ) -> Result<
        (
            MysqlPinnedJob9QuestOutcome,
            Result<PreparedEarlyC31Parts, E>,
        ),
        E,
    > {
        let outcome = self.accept_c31(caller, selected, body)?;
        let prepared = self.prepare_c31_current_parts(caller, selected, body, &outcome);
        Ok((outcome, prepared))
    }

    fn prepare_c31_current_parts(
        &self,
        caller: AccountId,
        selected: &MysqlPinnedJob9QuestSelection<'_>,
        body: &[u8],
        outcome: &MysqlPinnedJob9QuestOutcome,
    ) -> Result<PreparedEarlyC31Parts, E> {
        if !std::ptr::eq(self, selected.repository) || selected.current.account.owner != caller {
            return Err(E::WrongRepository);
        }
        let id = selected.current.role.identity().id;
        // load_role re-locks stage/realm/account/current role and its full
        // entry/document snapshots. This is an observation at its successful
        // read commit, not a lease or guarantee of later publication.
        let actual = self.load_role(caller, id)?;
        match outcome {
            MysqlPinnedJob9QuestOutcome::Committed(receipt)
            | MysqlPinnedJob9QuestOutcome::Replay(receipt) => {
                if actual != receipt.current || actual.identity().id != id {
                    return Err(E::StaleRole);
                }
                let is_new = matches!(outcome, MysqlPinnedJob9QuestOutcome::Committed(_));
                let raw_id = body
                    .get(2..4)
                    .ok_or(E::InvalidRecord)
                    .map(|raw| u16::from_le_bytes([raw[0], raw[1]]))?;
                if raw_id != 3145 || receipt.changed != is_new {
                    return Err(E::InvalidRecord);
                }
                let state = actual.accepted_state().ok_or(E::InvalidRecord)?;
                PreparedEarlyC31Parts::from_observed_active_3145(
                    is_new,
                    actual.raw_accepted_quests(),
                    actual.raw_completed_quests(),
                    state.quest_ready(),
                )
                .map_err(|_| E::InvalidRecord)
            }
            MysqlPinnedJob9QuestOutcome::RejectedKnown => {
                if actual.row != selected.current {
                    return Err(E::StaleRole);
                }
                // The current isolated repository has exactly two explicit
                // known rejection branches. Other errors never reach here.
                let known = body.len() < 4 || body[2..4] == 4873u16.to_le_bytes();
                if !known {
                    return Err(E::InvalidRecord);
                }
                PreparedEarlyC31Parts::from_observed_known_rejection().map_err(|_| E::InvalidRecord)
            }
        }
    }
}
