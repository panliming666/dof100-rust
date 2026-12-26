//! Explicit fresh observed-account schema20 synthetic ordinary C46.
//! No actual grant, account initialization, live client, or restart session.
use super::super::adventure_account::{
    project_existing_adventure_progress, read_existing_adventure_account,
};
use super::*;
use dof100_storage::native_pinned_live_codec::NativePinnedLiveSelection;
use dof100_storage::{
    native_adventure_account_codec::ValidatedAdventureAccount,
    native_adventure_account_progress::ObservedAdventureAccountProgress,
    native_pinned_job9_story_clear_codec::{
        NativePinnedJob9StoryClearCodec, ObservedOrdinaryStoryClear,
        PreparedNativePinnedJob9StoryClear, ValidatedNativePinnedJob9StoryClear,
    },
};

pub struct SyntheticMysqlPinnedStoryClearConfig {
    inner: SyntheticMysqlPinnedSkillConfig,
}
impl SyntheticMysqlPinnedStoryClearConfig {
    pub fn new(
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
        realm: NativeRealmKey,
        profile_id: &str,
        requested: HostContentStageConfig,
    ) -> Result<Self, E> {
        if requested.requested() != ContentStage::Level100 {
            return Err(E::StageUnsupportedScope);
        }
        let mut inner = SyntheticMysqlPinnedSkillConfig::new_in_namespace(
            PinnedSkillNamespace::StoryClear20,
            socket_dir,
            password,
            generation,
            marker,
            realm,
            profile_id,
        )?;
        inner.requested_stage = Some(requested.requested());
        Ok(Self { inner })
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MysqlPinnedStoryClearCurrentRole {
    row: Job9CurrentRow,
    account: ValidatedAdventureAccount,
}
impl MysqlPinnedStoryClearCurrentRole {
    fn from_current(row: Job9CurrentRow, account: ValidatedAdventureAccount) -> Result<Self, E> {
        if !matches!(&row.role, CurrentJob9Payload::StoryClear(_)) {
            return Err(E::InvalidRecord);
        }
        Ok(Self { row, account })
    }
    pub fn payload(&self) -> &ValidatedNativePinnedJob9StoryClear {
        match &self.row.role {
            CurrentJob9Payload::StoryClear(p) => p,
            _ => unreachable!("checked clear current role"),
        }
    }
    pub fn account(&self) -> &ValidatedAdventureAccount {
        &self.account
    }
    pub fn roster_account(
        &self,
    ) -> &super::super::super::super::MysqlPinnedSkillAccountObservation {
        &self.row.account
    }
    pub fn entry_state(&self) -> &super::super::super::super::MysqlPinnedCurrentEntryState {
        &self.row.entry
    }
}
#[derive(Debug)]
pub enum MysqlPinnedStoryClearObservation {
    Committed(Box<MysqlPinnedStoryClearCommitted>),
    ReplayNoNewResult,
}
#[derive(Debug)]
pub struct MysqlPinnedStoryClearCommitted {
    pub current: MysqlPinnedStoryClearCurrentRole,
    pub before_progress: ObservedAdventureAccountProgress,
    pub after_progress: ObservedAdventureAccountProgress,
    // Only in the observed in-process round, not in stored role.
    pub observed_frozen_round:
        dof100_storage::native_pinned_job9_story_clear_codec::ObservedOrdinaryFrozenRound,
}
impl MysqlPinnedJob9QuestRepository {
    pub fn open_story_clear(config: SyntheticMysqlPinnedStoryClearConfig) -> Result<Self, E> {
        let codec =
            NativePinnedJob9QuestCodec::new(config.inner.generation, config.inner.profile.id())
                .map_err(E::Job9QuestCodec)?;
        let repo = Self {
            inner: MysqlPinnedJob9StageRepository::open_inner(config.inner, Some(codec))?,
        };
        repo.inner.base.transaction(|tx| {
            let (_, state) = repo.inner.lock_stage(tx, None, ContentStage::Level100)?;
            for &owner in state.accounts.keys() {
                read_materials(tx, &state, repo.inner.realm(), owner)?;
            }
            Ok(())
        })?;
        Ok(repo)
    }
    fn story_clear_codec(&self) -> Result<&NativePinnedJob9StoryClearCodec, E> {
        self.inner
            .story_clear_codec
            .as_ref()
            .ok_or(E::StageUnsupportedScope)
    }
    /// Current isolated saved pending free card and explicit existing account
    /// only. No reconstruction of the private original round.
    pub fn load_story_clear_role(
        &self,
        caller: AccountId,
        id: CharacterId,
    ) -> Result<MysqlPinnedStoryClearCurrentRole, E> {
        self.story_clear_codec()?;
        self.inner.base.transaction(|tx| {
            let (stage, state) = self
                .inner
                .lock_stage(tx, Some(caller), ContentStage::Level100)?;
            let row = self.inner.read_current_any(tx, caller, id, stage, &state)?;
            let account = read_existing_adventure_account(
                tx,
                &state,
                self.inner.realm(),
                caller,
                self.inner.base.config.generation,
            )?;
            MysqlPinnedStoryClearCurrentRole::from_current(row, account)
        })
    }
    fn check_clear_host(
        &self,
        caller: AccountId,
        session: &SyntheticSqlJob9FullCombatSession<'_>,
        host: SyntheticSqlJob9RoomHostObservation,
    ) -> Result<(), E> {
        self.story_clear_codec()?;
        if !std::ptr::eq(self, session.repository) || session.anchor.current.account.owner != caller
        {
            return Err(E::WrongRepository);
        }
        if session.uncertain {
            return Err(E::Job9OutcomeUnknown);
        }
        let actual = epoch(&session.anchor.current, &session.anchor.materials)?;
        if host.trusted_day != actual.day
            || host.expected_observation_revision != session.observation_revision()
            || host.effects != session.anchor.effects
        {
            return Err(E::StaleRole);
        }
        if !session.projected.payload().quest_ready()
            || !session.projected.payload().complete_observation()
            || session.anchor.adventure.is_none()
        {
            return Err(E::StageUnsupportedScope);
        }
        Ok(())
    }
    fn commit_story_clear_row(
        &self,
        tx: &mut Transaction<'_>,
        before: &LockedRealm<CurrentJob9Payload>,
        current: &Job9CurrentRow,
        materials: &SharedMaterialBalances,
        account: &ValidatedAdventureAccount,
        prepared: &PreparedNativePinnedJob9StoryClear,
    ) -> Result<
        (
            MysqlPinnedStoryClearCurrentRole,
            ObservedAdventureAccountProgress,
        ),
        E,
    > {
        let p = prepared.payload();
        let caller = current.account.owner;
        let id = current.role.identity().id;
        let world = before.revision.checked_add(1).ok_or(E::InvalidRecord)?;
        let revision = current
            .role
            .revision()
            .checked_add(1)
            .ok_or(E::InvalidRecord)?;
        let CurrentJob9Payload::FullCombat(prior) = &current.role else {
            return Err(E::StaleRole);
        };
        if p.revision() != revision
            || p.identity() != current.role.identity()
            || p.prior_ready_witness() != prior.as_ref()
            || p.prior_ready_witness().paid_entry_witness() != current.entry.role()
        {
            return Err(E::InvalidRecord);
        }
        tx.exec_drop("UPDATE pinned_skill_roles SET role_revision=?,live_payload=? WHERE realm_id=? AND owner_id=? AND role_id=? AND role_revision=? AND live_payload=?",(revision,prepared.bytes(),self.inner.realm().get(),caller.get(),id.get(),current.role.revision(),&current.bytes)).map_err(|_|E::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(E::InvalidRecord);
        }
        tx.exec_drop("UPDATE pinned_skill_realms SET world_revision=? WHERE realm_id=? AND world_revision=? AND next_id=? AND content_stage=? AND stage_revision=?",(world,self.inner.realm().get(),before.revision,before.next_id,current.stage.stage.max_level(),current.stage.revision)).map_err(|_|E::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(E::InvalidRecord);
        }
        let (stage, after) = self
            .inner
            .lock_stage(tx, Some(caller), ContentStage::Level100)?;
        let actual = self.inner.read_current_any(tx, caller, id, stage, &after)?;
        let CurrentJob9Payload::StoryClear(stored) = &actual.role else {
            return Err(E::InvalidRecord);
        };
        let mut expected = current.account.clone();
        expected.world_revision = world;
        if stored.as_ref() != p
            || actual.bytes != prepared.bytes()
            || actual.account != expected
            || actual.stage != current.stage
            || actual.entry != current.entry
            || actual.document != current.document
            || before.next_id != after.next_id
            || before.accounts != after.accounts
            || before.entry != after.entry
            || before.caller_roles.len() != after.caller_roles.len()
            || before
                .caller_roles
                .iter()
                .any(|(other, row)| *other != id && after.caller_roles.get(other) != Some(row))
            || read_materials(tx, &after, self.inner.realm(), caller)? != *materials
        {
            return Err(E::InvalidRecord);
        }
        let actual_account = read_existing_adventure_account(
            tx,
            &after,
            self.inner.realm(),
            caller,
            self.inner.base.config.generation,
        )?;
        if &actual_account != account {
            return Err(E::InvalidRecord);
        }
        let progress = project_existing_adventure_progress(
            &actual_account,
            &after,
            NativePinnedLiveSelection {
                realm: self.inner.realm(),
                owner: caller,
                character: id,
                expected_role_revision: revision,
            },
            prior.paid_witness().run(),
            self.inner.base.config.generation,
        )?;
        Ok((
            MysqlPinnedStoryClearCurrentRole::from_current(actual, actual_account)?,
            progress,
        ))
    }
    /// First actual same-entry C46 save in the narrow synthetic fixture.
    /// On known rollback retain the same independently observed frozen
    /// round, never draw a new one. A committed replay requires no new input
    /// and produces no new result or role/account write.
    pub fn observe_full_story_clear(
        &self,
        caller: AccountId,
        session: &mut SyntheticSqlJob9FullCombatSession<'_>,
        host: SyntheticSqlJob9RoomHostObservation,
        observed: Option<ObservedOrdinaryStoryClear>,
    ) -> Result<MysqlPinnedStoryClearObservation, E> {
        self.check_clear_host(caller, session, host)?;
        if session.clear_committed {
            if observed.is_some() {
                return Err(E::StaleRole);
            }
            return self.inner.base.transaction(|tx| {
                let (_, current, _) = self.read_full_current(tx, caller, session)?;
                if !matches!(&current.role, CurrentJob9Payload::StoryClear(_)) {
                    return Err(E::InvalidRecord);
                }
                Ok(MysqlPinnedStoryClearObservation::ReplayNoNewResult)
            });
        }
        let observed = observed.ok_or(E::StaleRole)?;
        if session.clear_round.is_some_and(|frozen| frozen != observed) {
            return Err(E::StaleRole);
        }
        let mut freeze = false;
        let result = self.inner.base.transaction(|tx| {
            let (state, current, materials) = self.read_full_current(tx, caller, session)?;
            let CurrentJob9Payload::FullCombat(prior) = &current.role else {
                return Err(E::StaleRole);
            };
            if prior.as_ref() != session.projected.payload()
                || current.bytes != session.projected.bytes()
            {
                return Err(E::InvalidRecord);
            }
            let account = read_existing_adventure_account(
                tx,
                &state,
                self.inner.realm(),
                caller,
                self.inner.base.config.generation,
            )?;
            if session.anchor.adventure.as_ref() != Some(&account) {
                return Err(E::StaleRole);
            }
            // Same actual private paid run stamp binds this observation. It
            // is not a recovered selection generation or runtime account.
            let generation = prior.paid_witness().run();
            let before_progress = project_existing_adventure_progress(
                &account,
                &state,
                NativePinnedLiveSelection {
                    realm: self.inner.realm(),
                    owner: caller,
                    character: current.role.identity().id,
                    expected_role_revision: current.role.revision(),
                },
                generation,
                self.inner.base.config.generation,
            )?;
            if observed.facts.adventure_level != Some(before_progress.progress().level)
                || observed.effects.complete_account_unchanged_candidate != Some(true)
            {
                return Err(E::InvalidRecord);
            }
            let prepared = self
                .story_clear_codec()?
                .prepare_clear(&current.bytes, prior, current.entry.role(), observed)
                .map_err(E::Job9StoryClear)?;
            freeze = true;
            let (actual, after_progress) =
                self.commit_story_clear_row(tx, &state, &current, &materials, &account, &prepared)?;
            Ok((
                actual,
                before_progress,
                after_progress,
                prepared.observed_frozen_round(),
            ))
        });
        match result {
            Ok((actual, before_progress, after_progress, observed_frozen_round)) => {
                session.anchor.current = actual.row.clone();
                session.clear_committed = true;
                session.clear_round = Some(observed);
                Ok(MysqlPinnedStoryClearObservation::Committed(Box::new(
                    MysqlPinnedStoryClearCommitted {
                        current: actual,
                        before_progress,
                        after_progress,
                        observed_frozen_round,
                    },
                )))
            }
            Err(E::CommitOutcomeUnknown) => {
                session.uncertain = true;
                Err(E::Job9OutcomeUnknown)
            }
            Err(error) => {
                if freeze {
                    session.clear_round = Some(observed);
                }
                Err(error)
            }
        }
    }
}
