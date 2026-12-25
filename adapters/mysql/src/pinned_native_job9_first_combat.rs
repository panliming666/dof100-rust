//! Explicit fresh schema17 first ordinary DGN3 actor. Isolated synthetic
//! observation only, no raw C39, actual auth/client, ground grant or ACK.
use super::super::super::LockedRealm;
use super::super::{MysqlPinnedJob9StageRepository, SyntheticMysqlPinnedSkillConfig};
use super::*;
use dof100_domain::{
    NativeRealmKey,
    native_dgn3_ground_ledger::{NativeDgn3GroundLedger, NativeDgn3GroundRecord},
    native_dgn3_ground_roll::{NativeDgn3GroundFacts, plan_native_dgn3_ground_roll},
    native_dgn3_starter_wear::NativeDgn3WearDraw,
    native_early_story3145::{
        ActorObservation, CurrentRoomObservation, DUNGEON, FIRST_MAP, MAZE, QUEST,
    },
    native_early_story3145_run::CombatObservation,
    native_level_progression::LevelProgressionPlan,
    native_story::RoomPhase,
};
use dof100_server::HostContentStageConfig;
use dof100_storage::{
    native_job9_story_run_xp_candidate::NativeJob9StoryRunXpCandidate,
    native_pinned_job9_first_combat_codec::{
        NativeJob9FirstCombatFacts, ValidatedNativePinnedJob9FirstCombatPayload,
    },
    native_pinned_job9_quest_codec::NativePinnedJob9QuestCodec,
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use mysql::{Transaction, prelude::Queryable};
use std::{num::NonZeroU64, path::Path};

pub struct SyntheticMysqlPinnedCombatConfig {
    inner: SyntheticMysqlPinnedSkillConfig,
}

impl SyntheticMysqlPinnedCombatConfig {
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
            PinnedSkillNamespace::Combat17,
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

/// Non-network fixture input for known closed source effects and current
/// room/day. Actual combat authority and random generation are out of scope.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SyntheticSqlJob9FirstCombatHostObservation {
    pub room: SyntheticSqlJob9RoomHostObservation,
    pub facts: NativeJob9FirstCombatFacts,
}

pub(super) struct CombatAnchor {
    run: NativeJob9StoryRunXpCandidate,
    ground: NativeDgn3GroundLedger,
    event: CombatObservation,
    facts: NativeJob9FirstCombatFacts,
    epoch: NativeJob9StoryRoomEpoch,
    wear_attempted: bool,
}
impl CombatAnchor {
    pub(super) fn visit(&self) -> RoomVisit {
        self.run.visit()
    }
    pub(super) fn loaded(&self) -> bool {
        self.run.loaded()
    }
    pub(super) fn observation_revision(&self) -> u64 {
        self.run.scope().observation_revision
    }
    pub(super) fn epoch(&self) -> NativeJob9StoryRoomEpoch {
        self.epoch
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MysqlPinnedJob9FirstXpReceipt {
    current: MysqlPinnedJob9QuestCurrentRole,
    progression: Option<LevelProgressionPlan>,
    // The source ground result remains a private observation, not a grant
    // or packet. A replay has no new rows or EXP projection.
    staged_ground: Vec<NativeDgn3GroundRecord>,
}
impl MysqlPinnedJob9FirstXpReceipt {
    pub fn current(&self) -> &MysqlPinnedJob9QuestCurrentRole {
        &self.current
    }
    pub fn progression(&self) -> Option<&LevelProgressionPlan> {
        self.progression.as_ref()
    }
    pub fn staged_ground(&self) -> &[NativeDgn3GroundRecord] {
        &self.staged_ground
    }
    pub fn changes_state(&self) -> bool {
        self.progression.is_some()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MysqlPinnedJob9FirstWearReceipt {
    current: MysqlPinnedJob9QuestCurrentRole,
    changed: bool,
}
impl MysqlPinnedJob9FirstWearReceipt {
    pub fn current(&self) -> &MysqlPinnedJob9QuestCurrentRole {
        &self.current
    }
    pub fn changes_state(&self) -> bool {
        self.changed
    }
}

fn selected(current: &Job9CurrentRow) -> NativePinnedLiveSelection {
    let identity = current.role.identity();
    NativePinnedLiveSelection {
        realm: identity.realm,
        owner: identity.owner,
        character: identity.id,
        expected_role_revision: current.role.revision(),
    }
}

fn ground_candidate(
    run: &NativeJob9StoryRunXpCandidate,
    event: CombatObservation,
    samples: &[u64],
) -> Result<dof100_domain::native_dgn3_ground_roll::NativeDgn3GroundRollCandidate, E> {
    let entry = event.visit.entry;
    let current = CurrentRoomObservation {
        entry,
        quest: QUEST,
        dungeon: DUNGEON,
        maze: MAZE,
        map: event.visit.map,
        phase: RoomPhase::Loaded,
        selected: true,
        ordinary_story: true,
        active_eligible_quest: true,
        completed_quest: false,
    };
    let facts = NativeDgn3GroundFacts {
        entry: Some(entry),
        job: Some(9),
        raw_grow: Some(0),
        character_level: Some(run.projected_xp().level()),
        difficulty: Some(0),
        party_members: Some(1),
        world_rate_percent: Some(100),
        equipment_rate_percent: Some(100),
        first_death_observed: Some(true),
        ordinary_story_drop_enabled: Some(true),
        settlement_started: Some(false),
        settlement_published: Some(false),
        activity_drops_active: Some(false),
        mod_drops_active: Some(false),
        special_run_active: Some(false),
        opal_active: Some(false),
        growth_contract_active: Some(false),
    };
    plan_native_dgn3_ground_roll(
        current,
        ActorObservation {
            entry,
            map: event.visit.map,
            placement: event.placement,
            template: event.template,
        },
        facts,
        samples,
    )
    .map_err(E::Job9GroundRoll)
}

impl MysqlPinnedJob9QuestRepository {
    pub fn open_first_combat(config: SyntheticMysqlPinnedCombatConfig) -> Result<Self, E> {
        let codec =
            NativePinnedJob9QuestCodec::new(config.inner.generation, config.inner.profile.id())
                .map_err(E::Job9QuestCodec)?;
        let store = Self {
            inner: MysqlPinnedJob9StageRepository::open_inner(config.inner, Some(codec))?,
        };
        store.inner.base.transaction(|tx| {
            let (_, state) = store.inner.lock_stage(tx, None, ContentStage::Level100)?;
            for &caller in state.accounts.keys() {
                read_materials(tx, &state, store.inner.realm(), caller)?;
            }
            Ok(())
        })?;
        Ok(store)
    }

    fn check_first_combat_host(
        &self,
        caller: AccountId,
        session: &SyntheticSqlJob9StoryRoomSession<'_>,
        host: SyntheticSqlJob9FirstCombatHostObservation,
    ) -> Result<(), E> {
        if !std::ptr::eq(self, session.repository) || session.anchor.current.account.owner != caller
        {
            return Err(E::WrongRepository);
        }
        if self.inner.base.config.namespace != PinnedSkillNamespace::Combat17 {
            return Err(E::StageUnsupportedScope);
        }
        if session.anchor.outcome_unknown {
            return Err(E::Job9OutcomeUnknown);
        }
        if host.room.trusted_day != session.epoch().day
            || host.room.expected_observation_revision != session.observation_revision()
            || host.room.effects != session.anchor.effects
        {
            return Err(E::StaleRole);
        }
        if session
            .anchor
            .combat
            .as_ref()
            .is_some_and(|combat| host.facts != combat.facts)
        {
            return Err(E::StaleRole);
        }
        Ok(())
    }

    fn read_first_combat_current(
        &self,
        tx: &mut Transaction<'_>,
        caller: AccountId,
        session: &SyntheticSqlJob9StoryRoomSession<'_>,
    ) -> Result<
        (
            LockedRealm<CurrentJob9Payload>,
            Job9CurrentRow,
            SharedMaterialBalances,
        ),
        E,
    > {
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
        Ok((state, current, materials))
    }

    // The same currently locked role and physical entry are used for both
    // independent transactions. After write, locked readback checks every
    // unaffected authority before successful COMMIT is allowed.
    fn commit_first_combat_role(
        &self,
        tx: &mut Transaction<'_>,
        before: &LockedRealm<CurrentJob9Payload>,
        current: &Job9CurrentRow,
        materials: &SharedMaterialBalances,
        after_payload: &ValidatedNativePinnedJob9FirstCombatPayload,
        after_bytes: &[u8],
    ) -> Result<Job9CurrentRow, E> {
        let caller = current.account.owner;
        let id = current.role.identity().id;
        let world = before.revision.checked_add(1).ok_or(E::InvalidRecord)?;
        let next_revision = current
            .role
            .revision()
            .checked_add(1)
            .ok_or(E::InvalidRecord)?;
        if after_payload.revision() != next_revision
            || after_payload.identity() != current.role.identity()
            || after_payload.paid_entry_witness() != current.entry.role()
        {
            return Err(E::InvalidRecord);
        }
        tx.exec_drop(
            "UPDATE pinned_skill_roles SET role_revision=?,live_payload=? WHERE realm_id=? AND owner_id=? AND role_id=? AND role_revision=? AND live_payload=?",
            (next_revision,after_bytes,self.inner.realm().get(),caller.get(),id.get(),current.role.revision(),&current.bytes)
        ).map_err(|_|E::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(E::InvalidRecord);
        }
        tx.exec_drop(
            "UPDATE pinned_skill_realms SET world_revision=? WHERE realm_id=? AND world_revision=? AND next_id=? AND content_stage=? AND stage_revision=?",
            (world,self.inner.realm().get(),before.revision,before.next_id,current.stage.stage.max_level(),current.stage.revision)
        ).map_err(|_|E::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(E::InvalidRecord);
        }
        let (stage, after) = self
            .inner
            .lock_stage(tx, Some(caller), ContentStage::Level100)?;
        let actual = self.inner.read_current_any(tx, caller, id, stage, &after)?;
        let CurrentJob9Payload::Combat(p) = &actual.role else {
            return Err(E::InvalidRecord);
        };
        let mut expected_account = current.account.clone();
        expected_account.world_revision = world;
        if p.as_ref() != after_payload
            || actual.bytes != after_bytes
            || actual.account != expected_account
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
        Ok(actual)
    }

    /// Same actual current loaded paid session, exact original first actor.
    /// A known replay reads the current role only and consumes no RNG tape.
    pub fn observe_synthetic_first_story_xp(
        &self,
        caller: AccountId,
        session: &mut SyntheticSqlJob9StoryRoomSession<'_>,
        host: SyntheticSqlJob9FirstCombatHostObservation,
        event: CombatObservation,
        samples: &[u64],
    ) -> Result<MysqlPinnedJob9FirstXpReceipt, E> {
        self.check_first_combat_host(caller, session, host)?;
        let result = self.inner.base.transaction(|tx| {
            let (state, current, materials) =
                self.read_first_combat_current(tx, caller, session)?;
            if let Some(combat) = &session.anchor.combat {
                if event != combat.event
                    || !samples.is_empty()
                    || combat.ground.observed_death_count() != 1
                {
                    return Err(E::StaleRole);
                }
                if !matches!(&current.role, CurrentJob9Payload::Combat(_)) {
                    return Err(E::InvalidRecord);
                }
                return Ok((
                    MysqlPinnedJob9FirstXpReceipt {
                        current: MysqlPinnedJob9QuestCurrentRole::from_current(current)?,
                        progression: None,
                        staged_ground: Vec::new(),
                    },
                    None,
                ));
            }
            let CurrentJob9Payload::StoryEntry(paid) = &current.role else {
                return Err(E::StaleRole);
            };
            let current_epoch = epoch(&current, &materials)?;
            let run = session
                .anchor
                .plan
                .observe_current_for_combat(NativeJob9StoryRoomCurrent {
                    paid,
                    entry: current.entry.role(),
                    epoch: current_epoch,
                    effects: host.room.effects,
                    observation_revision: host.room.expected_observation_revision,
                })
                .map_err(E::Job9StoryRoomPlan)?;
            if run.visit().map != FIRST_MAP || run.visit().ordinal != 0 || !run.loaded() {
                return Err(E::StaleRole);
            }
            let codec = self
                .inner
                .first_combat_codec
                .as_ref()
                .ok_or(E::StageUnsupportedScope)?;
            let (before, _) = codec
                .prepare_paid(&current.bytes, paid, current.entry.role())
                .map_err(E::Job9FirstCombat)?;
            let ground = ground_candidate(run, event, samples)?;
            let pending = codec
                .plan_first_xp(&before, selected(&current), run, event, host.facts, &ground)
                .map_err(E::Job9FirstCombat)?;
            // Staged historical admitted observer is only an empty source
            // ledger seed; it does not replace the actual current room above.
            let fresh = NativeJob9StoryRunXpCandidate::new(paid, current.entry.role())
                .map_err(|_| E::InvalidRecord)?;
            let initial = NativeDgn3GroundLedger::from_admitted_run(
                self.inner.realm(),
                fresh.run_observation(),
            )
            .map_err(E::Job9GroundLedger)?;
            let ground_pending = initial
                .plan_death(initial.stamp(), run.run_observation(), event, Some(&ground))
                .map_err(E::Job9GroundLedger)?;
            if ground_pending.next_run() != pending.after_run().run_observation()
                || !ground_pending.changes_observation()
            {
                return Err(E::InvalidRecord);
            }
            let actual = self.commit_first_combat_role(
                tx,
                &state,
                &current,
                &materials,
                pending.after(),
                pending.after_bytes(),
            )?;
            let actual_epoch = epoch(&actual, &materials)?;
            Ok((
                MysqlPinnedJob9FirstXpReceipt {
                    current: MysqlPinnedJob9QuestCurrentRole::from_current(actual.clone())?,
                    progression: Some(*pending.progression()),
                    staged_ground: ground_pending.appended().to_vec(),
                },
                Some((
                    actual,
                    CombatAnchor {
                        run: pending.after_run().clone(),
                        ground: ground_pending.after().clone(),
                        event,
                        facts: host.facts,
                        epoch: actual_epoch,
                        wear_attempted: false,
                    },
                )),
            ))
        });
        match result {
            Ok((receipt, Some((actual, combat)))) => {
                session.anchor.current = actual;
                session.anchor.combat = Some(combat);
                Ok(receipt)
            }
            Ok((receipt, None)) => Ok(receipt),
            Err(E::CommitOutcomeUnknown) => {
                session.anchor.outcome_unknown = true;
                Err(E::Job9OutcomeUnknown)
            }
            Err(error) => Err(error),
        }
    }

    /// Original first-room wear is independent AFTER the known XP commit.
    /// Nonempty changes save one role/world revision; no-wear is a read only
    /// known observation. Known rollback retains XP and consumes the wear
    /// attempt in this private session, never retries the actor for EXP.
    pub fn observe_synthetic_first_story_wear(
        &self,
        caller: AccountId,
        session: &mut SyntheticSqlJob9StoryRoomSession<'_>,
        host: SyntheticSqlJob9FirstCombatHostObservation,
        draw: NativeDgn3WearDraw,
    ) -> Result<MysqlPinnedJob9FirstWearReceipt, E> {
        self.check_first_combat_host(caller, session, host)?;
        let combat = session.anchor.combat.as_ref().ok_or(E::StaleRole)?;
        if combat.wear_attempted {
            return Err(E::StaleRole);
        }
        let mut attempted_write = false;
        let result = self.inner.base.transaction(|tx| {
            let (state, current, materials) =
                self.read_first_combat_current(tx, caller, session)?;
            let CurrentJob9Payload::Combat(payload) = &current.role else {
                return Err(E::StaleRole);
            };
            let codec = self
                .inner
                .first_combat_codec
                .as_ref()
                .ok_or(E::StageUnsupportedScope)?;
            let pending = codec
                .plan_first_wear(payload, selected(&current), &combat.run, host.facts, draw)
                .map_err(E::Job9FirstCombat)?;
            if pending.before_bytes() != current.bytes {
                return Err(E::InvalidRecord);
            }
            let changed = pending.changes_state();
            let actual = if changed {
                attempted_write = true;
                self.commit_first_combat_role(
                    tx,
                    &state,
                    &current,
                    &materials,
                    pending.after(),
                    pending.after_bytes(),
                )?
            } else {
                if pending.after() != payload.as_ref() || pending.after_bytes() != current.bytes {
                    return Err(E::InvalidRecord);
                }
                current
            };
            let actual_epoch = epoch(&actual, &materials)?;
            Ok((
                MysqlPinnedJob9FirstWearReceipt {
                    current: MysqlPinnedJob9QuestCurrentRole::from_current(actual.clone())?,
                    changed,
                },
                actual_epoch,
                actual,
            ))
        });
        match result {
            Ok((receipt, actual_epoch, actual)) => {
                session.anchor.current = actual;
                let combat = session.anchor.combat.as_mut().ok_or(E::InvalidRecord)?;
                combat.epoch = actual_epoch;
                combat.wear_attempted = true;
                Ok(receipt)
            }
            Err(E::CommitOutcomeUnknown) => {
                session.anchor.outcome_unknown = true;
                Err(E::Job9OutcomeUnknown)
            }
            Err(error) => {
                if attempted_write {
                    // Existing transaction contract only returns this error
                    // after known rollback. No new role/world or wear write.
                    session
                        .anchor
                        .combat
                        .as_mut()
                        .ok_or(E::InvalidRecord)?
                        .wear_attempted = true;
                }
                Err(error)
            }
        }
    }
}
