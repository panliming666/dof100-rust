//! Independent C31 prepared response wrapper over the existing actual SQL
//! authority. Nothing here can publish or authorize a network response.
use super::*;
use dof100_domain::native_posttutorial_rewards::TownRewardScope;
use dof100_server::{
    native_completed_quest342::EffectiveCompletionSnapshot,
    native_early_c31_parts::{
        EarlyC31PartKind, ObservedFirstC31Availability, PreparedEarlyC31Parts,
    },
};

/// Exact repository-bound current observation after a genuine C31 operation.
/// No cloneable/reconstructable success token or actual publication authority.
pub struct MysqlC31PreparedContinuation<'a> {
    repository: &'a MysqlPinnedJob9QuestRepository,
    caller: AccountId,
    current: Option<MysqlPinnedJob9QuestCurrentRole>,
    parts: PreparedEarlyC31Parts,
}

impl MysqlC31PreparedContinuation<'_> {
    pub fn parts(&self) -> &PreparedEarlyC31Parts {
        &self.parts
    }

    /// Only a first actual committed receipt can complete the five parts.
    /// Re-lock/read the actual role again; do not repeat the transaction.
    /// The host selection generation is externally observed and matched,
    /// not inferred from the SQL role or asserted as authentication.
    pub fn complete_first(
        &self,
        expected_host_scope: TownRewardScope,
        completion: EffectiveCompletionSnapshot<'_>,
        available: ObservedFirstC31Availability<'_>,
    ) -> Result<PreparedEarlyC31Parts, E> {
        let captured = self.current.as_ref().ok_or(E::InvalidRecord)?;
        if self.parts.kind() != EarlyC31PartKind::IncompleteFirstAcceptance
            || expected_host_scope.realm != captured.identity().realm
            || expected_host_scope.owner != self.caller
            || expected_host_scope.owner != captured.identity().owner
            || expected_host_scope.character != captured.identity().id
            || expected_host_scope.role_revision != captured.revision()
        {
            return Err(E::WrongRepository);
        }
        let actual = self
            .repository
            .load_role(self.caller, captured.identity().id)?;
        if actual != *captured {
            return Err(E::StaleRole);
        }
        let state = actual.accepted_state().ok_or(E::InvalidRecord)?;
        if actual.live_progression().level() != 2
            || actual.raw_accepted_quests() != [3145]
            || !actual.raw_completed_quests().is_empty()
            || state.quest_ready()
            || completion.scope != expected_host_scope
            || available.scope != expected_host_scope
        {
            return Err(E::InvalidRecord);
        }
        self.parts
            .complete_first_acceptance(expected_host_scope, completion, available)
            .map_err(|_| E::InvalidRecord)
    }
}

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

    /// Genuine C31 operation once, with a sealed repo-bound continuation
    /// for separately proving the complete original first-response parts.
    /// Actual outcome is returned even if response preparation later fails.
    pub fn accept_c31_for_complete_preparation<'a>(
        &'a self,
        caller: AccountId,
        selected: &MysqlPinnedJob9QuestSelection<'_>,
        body: &[u8],
    ) -> Result<
        (
            MysqlPinnedJob9QuestOutcome,
            Result<MysqlC31PreparedContinuation<'a>, E>,
        ),
        E,
    > {
        let (outcome, prepared) = self.accept_c31_with_prepared_parts(caller, selected, body)?;
        let continuation = prepared.map(|parts| MysqlC31PreparedContinuation {
            repository: self,
            caller,
            current: match &outcome {
                MysqlPinnedJob9QuestOutcome::Committed(receipt) => Some(receipt.current().clone()),
                _ => None,
            },
            parts,
        });
        Ok((outcome, continuation))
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
                if actual
                    != MysqlPinnedJob9QuestCurrentRole::from_current(selected.current.clone())?
                {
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
