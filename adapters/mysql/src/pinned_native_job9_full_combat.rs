//! Isolated synthetic ordinary first traversal of all 28 source enemies.
//! One actual current row; separate XP, wear and ready transactions;
//! no actual client, ground pickup, reward or restart session restoration.
use super::super::super::LockedRealm;
use super::super::{MysqlPinnedJob9StageRepository, SyntheticMysqlPinnedSkillConfig};
use super::*;
use dof100_domain::{
    CharacterId, NativeRealmKey, native_dgn3_ground_roll::NativeDgn3GroundFacts,
    native_dgn3_starter_wear::NativeDgn3WearDraw, native_early_story3145_run::CombatObservation,
    native_early_story3145_terminal::TerminalObservation,
};
use dof100_server::{
    HostContentStageConfig, native_job9_story_room_session_plan::validate_native_story_room_move,
};
use dof100_storage::{
    native_job9_story_combat_transcript::ObservedStoryWear,
    native_pinned_job9_quest_codec::NativePinnedJob9QuestCodec,
    native_pinned_job9_story_combat_codec::{
        NativePinnedJob9StoryCombatCodec, ObservedCombatHistory,
        PreparedNativePinnedJob9StoryCombat, ValidatedNativePinnedJob9StoryCombat,
    },
};
use mysql::{Transaction, prelude::Queryable};
use std::{num::NonZeroU64, path::Path};
#[path = "pinned_native_job9_story_clear.rs"]
mod story_clear;
pub use story_clear::{
    MysqlPinnedStoryClearCommitted, MysqlPinnedStoryClearCurrentRole,
    MysqlPinnedStoryClearObservation, SyntheticMysqlPinnedStoryClearConfig,
};

pub struct SyntheticMysqlPinnedFullCombatConfig {
    inner: SyntheticMysqlPinnedSkillConfig,
}
impl SyntheticMysqlPinnedFullCombatConfig {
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
            PinnedSkillNamespace::FullCombat19,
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
pub struct MysqlPinnedJob9FullCombatCurrentRole {
    row: Job9CurrentRow,
}
impl MysqlPinnedJob9FullCombatCurrentRole {
    fn from_current(row: Job9CurrentRow) -> Result<Self, E> {
        if !matches!(&row.role, CurrentJob9Payload::FullCombat(_)) {
            return Err(E::InvalidRecord);
        }
        Ok(Self { row })
    }
    pub fn payload(&self) -> &ValidatedNativePinnedJob9StoryCombat {
        // Only the checked private constructor can create this readback.
        match &self.row.role {
            CurrentJob9Payload::FullCombat(p) => p,
            _ => unreachable!("checked full combat current role"),
        }
    }
    pub fn account(&self) -> &super::super::super::MysqlPinnedSkillAccountObservation {
        &self.row.account
    }
    pub fn entry_state(&self) -> &super::super::super::MysqlPinnedCurrentEntryState {
        &self.row.entry
    }
}
/// Actual paid in-process anchor only. No clone, public constructor, or
/// ability to resume it from a decoded role on restart.
pub struct SyntheticSqlJob9FullCombatSession<'a> {
    repository: &'a MysqlPinnedJob9QuestRepository,
    anchor: RoomAnchor,
    history: Vec<ObservedCombatHistory>,
    paid_bytes: Vec<u8>,
    projected: PreparedNativePinnedJob9StoryCombat,
    uncertain: bool,
    clear_committed: bool,
    clear_round:
        Option<dof100_storage::native_pinned_job9_story_clear_codec::ObservedOrdinaryStoryClear>,
}
impl SyntheticSqlJob9FullCombatSession<'_> {
    pub fn visit(&self) -> RoomVisit {
        self.projected.payload().observed_visit()
    }
    pub fn loaded(&self) -> bool {
        self.projected.payload().observed_loaded()
    }
    pub fn observation_revision(&self) -> u64 {
        self.projected.payload().history_revision()
    }
    pub fn awaiting_wear(&self) -> bool {
        self.projected.payload().awaiting_first_room_wear()
    }
    pub fn current_role_revision(&self) -> u64 {
        self.anchor.current.role.revision()
    }
    pub fn materials(&self) -> &SharedMaterialBalances {
        &self.anchor.materials
    }
}
type LockedCurrent = (
    LockedRealm<CurrentJob9Payload>,
    Job9CurrentRow,
    SharedMaterialBalances,
);
impl MysqlPinnedJob9QuestRepository {
    pub fn open_full_combat(config: SyntheticMysqlPinnedFullCombatConfig) -> Result<Self, E> {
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
    fn full_codec(&self) -> Result<&NativePinnedJob9StoryCombatCodec, E> {
        self.inner
            .full_combat_codec
            .as_ref()
            .ok_or(E::StageUnsupportedScope)
    }
    pub fn load_full_combat_role(
        &self,
        caller: AccountId,
        id: CharacterId,
    ) -> Result<MysqlPinnedJob9FullCombatCurrentRole, E> {
        self.full_codec()?;
        self.inner.base.transaction(|tx| {
            let (stage, state) = self
                .inner
                .lock_stage(tx, Some(caller), ContentStage::Level100)?;
            let row = self.inner.read_current_any(tx, caller, id, stage, &state)?;
            MysqlPinnedJob9FullCombatCurrentRole::from_current(row)
        })
    }
    pub fn accept_c16_with_full_combat<'a>(
        &'a self,
        caller: AccountId,
        selected: &MysqlPinnedJob9QuestSelection<'a>,
        observed: TrustedNativeJob9StoryEntrance,
        body: &[u8],
        effects: NativeJob9StoryRoomEffects,
    ) -> Result<
        (
            MysqlPinnedJob9QuestCurrentRole,
            SyntheticSqlJob9FullCombatSession<'a>,
        ),
        E,
    > {
        self.full_codec()?;
        let (paid, anchor) =
            self.accept_c16_inner(caller, selected, observed, body, Some(effects))?;
        let anchor = anchor.ok_or(E::InvalidRecord)?;
        let paid_bytes = anchor.current.bytes.clone();
        // Identical empty candidate was prechecked in the actual C16
        // transaction, before debit, and read back under the same lock.
        let projected = self
            .full_codec()?
            .prepare_observed(
                &paid_bytes,
                anchor.current.role.identity(),
                anchor.current.entry.role(),
                &[],
            )
            .map_err(E::Job9FullCombat)?;
        Ok((
            paid,
            SyntheticSqlJob9FullCombatSession {
                repository: self,
                anchor,
                history: Vec::new(),
                paid_bytes,
                projected,
                uncertain: false,
                clear_committed: false,
                clear_round: None,
            },
        ))
    }
    fn check_full_host(
        &self,
        caller: AccountId,
        session: &SyntheticSqlJob9FullCombatSession<'_>,
        host: SyntheticSqlJob9RoomHostObservation,
    ) -> Result<(), E> {
        self.full_codec()?;
        if !std::ptr::eq(self, session.repository) || session.anchor.current.account.owner != caller
        {
            return Err(E::WrongRepository);
        }
        if session.uncertain {
            return Err(E::Job9OutcomeUnknown);
        }
        let actual_epoch = epoch(&session.anchor.current, &session.anchor.materials)?;
        if host.trusted_day != actual_epoch.day
            || host.expected_observation_revision != session.observation_revision()
            || host.effects != session.anchor.effects
        {
            return Err(E::StaleRole);
        }
        if session.projected.payload().quest_ready() {
            return Err(E::StageUnsupportedScope);
        }
        Ok(())
    }
    fn read_full_current(
        &self,
        tx: &mut Transaction<'_>,
        caller: AccountId,
        session: &SyntheticSqlJob9FullCombatSession<'_>,
    ) -> Result<LockedCurrent, E> {
        let (stage, state) = self
            .inner
            .lock_stage(tx, Some(caller), ContentStage::Level100)?;
        let current = self.inner.read_current_any(
            tx,
            caller,
            session.anchor.current.role.identity().id,
            stage,
            &state,
        )?;
        let materials = read_materials(tx, &state, self.inner.realm(), caller)?;
        if current != session.anchor.current || materials != session.anchor.materials {
            return Err(E::StaleRole);
        }
        if self.inner.base.config.namespace == PinnedSkillNamespace::StoryClear20 {
            let before = super::adventure_account::read_existing_adventure_account(
                tx,
                &state,
                self.inner.realm(),
                caller,
                self.inner.base.config.generation,
            )?;
            if session.anchor.adventure.as_ref() != Some(&before) {
                return Err(E::StaleRole);
            }
        }
        Ok((state, current, materials))
    }
    fn next_full(
        &self,
        session: &SyntheticSqlJob9FullCombatSession<'_>,
        input: ObservedCombatHistory,
    ) -> Result<
        (
            Vec<ObservedCombatHistory>,
            PreparedNativePinnedJob9StoryCombat,
        ),
        E,
    > {
        let mut history = session.history.clone();
        history.push(input);
        let next = self
            .full_codec()?
            .prepare_observed(
                &session.paid_bytes,
                session.anchor.current.role.identity(),
                session.anchor.current.entry.role(),
                &history,
            )
            .map_err(E::Job9FullCombat)?;
        Ok((history, next))
    }
    /// Read-only room observation, no durable world or role revision.
    pub fn observe_full_story_load(
        &self,
        caller: AccountId,
        session: &mut SyntheticSqlJob9FullCombatSession<'_>,
        host: SyntheticSqlJob9RoomHostObservation,
        load: LoadObservation,
    ) -> Result<bool, E> {
        self.check_full_host(caller, session, host)?;
        if !load.original_load_confirmed || load.visit != session.visit() {
            return Err(E::StaleRole);
        }
        self.inner.base.transaction(|tx| {
            self.read_full_current(tx, caller, session)?;
            Ok(())
        })?;
        if session.loaded() {
            return Ok(false);
        }
        let (history, next) = self.next_full(session, ObservedCombatHistory::Load(load))?;
        if next.payload().revision() != session.current_role_revision() {
            return Err(E::InvalidRecord);
        }
        session.history = history;
        session.projected = next;
        Ok(true)
    }
    pub fn observe_full_story_move(
        &self,
        caller: AccountId,
        session: &mut SyntheticSqlJob9FullCombatSession<'_>,
        host: SyntheticSqlJob9RoomHostObservation,
        body: &[u8],
        movement: MoveObservation,
    ) -> Result<(), E> {
        self.check_full_host(caller, session, host)?;
        validate_native_story_room_move(body, movement).map_err(E::Job9StoryRoomPlan)?;
        self.inner.base.transaction(|tx| {
            self.read_full_current(tx, caller, session)?;
            Ok(())
        })?;
        let (history, next) = self.next_full(session, ObservedCombatHistory::Move(movement))?;
        if next.payload().revision() != session.current_role_revision() {
            return Err(E::InvalidRecord);
        }
        session.history = history;
        session.projected = next;
        Ok(())
    }
    fn commit_full_role(
        &self,
        tx: &mut Transaction<'_>,
        before: &LockedRealm<CurrentJob9Payload>,
        current: &Job9CurrentRow,
        materials: &SharedMaterialBalances,
        prepared: &PreparedNativePinnedJob9StoryCombat,
    ) -> Result<Job9CurrentRow, E> {
        let p = prepared.payload();
        let caller = current.account.owner;
        let id = current.role.identity().id;
        let world = before.revision.checked_add(1).ok_or(E::InvalidRecord)?;
        let revision = current
            .role
            .revision()
            .checked_add(1)
            .ok_or(E::InvalidRecord)?;
        if p.revision() != revision
            || p.identity() != current.role.identity()
            || p.paid_entry_witness() != current.entry.role()
        {
            return Err(E::InvalidRecord);
        }
        let adventure = if self.inner.base.config.namespace == PinnedSkillNamespace::StoryClear20 {
            Some(super::adventure_account::read_existing_adventure_account(
                tx,
                before,
                self.inner.realm(),
                caller,
                self.inner.base.config.generation,
            )?)
        } else {
            None
        };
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
        let CurrentJob9Payload::FullCombat(stored) = &actual.role else {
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
        if let Some(expected) = adventure {
            let observed = super::adventure_account::read_existing_adventure_account(
                tx,
                &after,
                self.inner.realm(),
                caller,
                self.inner.base.config.generation,
            )?;
            if expected != observed {
                return Err(E::InvalidRecord);
            }
        }
        Ok(actual)
    }
    /// A replay supplies no new roll or RNG and reads the real current row.
    pub fn observe_full_story_death(
        &self,
        caller: AccountId,
        session: &mut SyntheticSqlJob9FullCombatSession<'_>,
        host: SyntheticSqlJob9FirstCombatHostObservation,
        event: CombatObservation,
        ground: Option<NativeDgn3GroundFacts>,
        samples: &[u64],
    ) -> Result<MysqlPinnedJob9FullCombatCurrentRole, E> {
        self.check_full_host(caller, session, host.room)?;
        if event.visit != session.visit() || !event.original_death_confirmed || !session.loaded() {
            return Err(E::StaleRole);
        }
        let replay = session.history.iter().any(
            |h| matches!(h,ObservedCombatHistory::Death{observation,..} if *observation==event),
        );
        if replay {
            if ground.is_some() || !samples.is_empty() {
                return Err(E::StaleRole);
            }
            // Closed eligibility still checked against the real earlier observation.
            if !session.history.iter().any(|h|matches!(h,ObservedCombatHistory::Death{observation,facts,..} if *observation==event&&*facts==host.facts)){return Err(E::StaleRole);}
            return self.inner.base.transaction(|tx| {
                let (_, row, _) = self.read_full_current(tx, caller, session)?;
                MysqlPinnedJob9FullCombatCurrentRole::from_current(row)
            });
        }
        let (history, next) = self.next_full(
            session,
            ObservedCombatHistory::Death {
                observation: event,
                facts: host.facts,
                ground: ground.ok_or(E::InvalidRecord)?,
                samples: samples.to_vec(),
            },
        )?;
        let result = self.inner.base.transaction(|tx| {
            let (state, current, materials) = self.read_full_current(tx, caller, session)?;
            self.commit_full_role(tx, &state, &current, &materials, &next)
        });
        match result {
            Ok(actual) => {
                let receipt = MysqlPinnedJob9FullCombatCurrentRole::from_current(actual.clone())?;
                session.anchor.current = actual;
                session.history = history;
                session.projected = next;
                Ok(receipt)
            }
            Err(E::CommitOutcomeUnknown) => {
                session.uncertain = true;
                Err(E::Job9OutcomeUnknown)
            }
            Err(error) => Err(error),
        }
    }
    /// Independent actual first-room wear transaction. No-change and known
    /// rollback update only private observation history; unknown stops it.
    pub fn observe_full_story_wear(
        &self,
        caller: AccountId,
        session: &mut SyntheticSqlJob9FullCombatSession<'_>,
        host: SyntheticSqlJob9FirstCombatHostObservation,
        event: CombatObservation,
        draw: NativeDgn3WearDraw,
    ) -> Result<bool, E> {
        self.check_full_host(caller, session, host.room)?;
        if !session.awaiting_wear() {
            return Err(E::StaleRole);
        }
        let candidate = |outcome| {
            self.next_full(
                session,
                ObservedCombatHistory::Wear {
                    observation: event,
                    facts: host.facts,
                    outcome,
                },
            )
        };
        let (history, next, changed) = match candidate(ObservedStoryWear::KnownCommitted(draw)) {
            Ok((h, p)) => (h, p, true),
            Err(_) => {
                let (h, p) = candidate(ObservedStoryWear::KnownNoChange(draw))?;
                (h, p, false)
            }
        };
        let rolled_back = if changed {
            Some(candidate(ObservedStoryWear::KnownRolledBack(draw))?)
        } else {
            None
        };
        let mut attempted = false;
        let result = self.inner.base.transaction(|tx| {
            let (state, current, materials) = self.read_full_current(tx, caller, session)?;
            if changed {
                attempted = true;
                self.commit_full_role(tx, &state, &current, &materials, &next)
            } else {
                if next.payload().revision() != current.role.revision() {
                    return Err(E::InvalidRecord);
                }
                Ok(current)
            }
        });
        match result {
            Ok(actual) => {
                session.anchor.current = actual;
                session.history = history;
                session.projected = next;
                Ok(changed)
            }
            Err(E::CommitOutcomeUnknown) => {
                session.uncertain = true;
                Err(E::Job9OutcomeUnknown)
            }
            Err(error) => {
                if attempted && let Some((history, projection)) = rolled_back {
                    session.history = history;
                    session.projected = projection;
                }
                Err(error)
            }
        }
    }
    /// Terminal ready is a separate role/world save after the complete
    /// current observed history. No settlement/result or reward.
    pub fn observe_full_story_ready(
        &self,
        caller: AccountId,
        session: &mut SyntheticSqlJob9FullCombatSession<'_>,
        host: SyntheticSqlJob9RoomHostObservation,
        observed: TerminalObservation,
    ) -> Result<MysqlPinnedJob9FullCombatCurrentRole, E> {
        self.check_full_host(caller, session, host)?;
        let next = self
            .full_codec()?
            .plan_terminal_ready(session.projected.payload(), observed)
            .map_err(E::Job9FullCombat)?;
        let result = self.inner.base.transaction(|tx| {
            let (state, current, materials) = self.read_full_current(tx, caller, session)?;
            self.commit_full_role(tx, &state, &current, &materials, &next)
        });
        match result {
            Ok(actual) => {
                let receipt = MysqlPinnedJob9FullCombatCurrentRole::from_current(actual.clone())?;
                session.anchor.current = actual;
                session.projected = next;
                Ok(receipt)
            }
            Err(E::CommitOutcomeUnknown) => {
                session.uncertain = true;
                Err(E::Job9OutcomeUnknown)
            }
            Err(error) => Err(error),
        }
    }
}
