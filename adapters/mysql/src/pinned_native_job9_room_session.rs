//! Same schema15 paid room observation only. No role/entry/account writes
//! after C16, no actual online/client/ACK/death/XP or restart resume.
use super::super::super::CurrentPinnedRole;
use super::{
    CurrentJob9Payload, E, Job9CurrentRow, MysqlPinnedJob9QuestCurrentRole,
    MysqlPinnedJob9QuestRepository, MysqlPinnedJob9QuestSelection, PinnedSkillNamespace,
    materials::read_materials,
};
use dof100_domain::{
    AccountId, FatigueDay,
    content_stage::ContentStage,
    native_early_story3145_run::{LoadObservation, MoveObservation, RoomVisit},
    native_entry_state::NativeEntryRoleState,
    native_shared_materials::SharedMaterialBalances,
};
use dof100_server::native_job9_story_room_session_plan::{
    NativeJob9StoryRoomCurrent, NativeJob9StoryRoomEffects, NativeJob9StoryRoomEpoch,
    NativeJob9StoryRoomSessionPlan, PendingNativeJob9StoryRoomPlan,
};
use dof100_storage::{
    native_pinned_job9_story_entry_codec::{
        TrustedNativeJob9StoryEntrance, ValidatedNativePinnedJob9StoryEntryPayload,
    },
    native_shared_document::NativeSharedDocumentRevision,
};

#[path = "pinned_native_job9_adventure_account.rs"]
mod adventure_account;
#[path = "pinned_native_job9_first_combat.rs"]
mod first_combat;
#[path = "pinned_native_job9_full_combat.rs"]
mod full_combat;
pub(super) use adventure_account::read_existing_adventure_account;
pub use first_combat::{
    MysqlPinnedJob9FirstWearReceipt, MysqlPinnedJob9FirstXpReceipt,
    SyntheticMysqlPinnedCombatConfig, SyntheticSqlJob9FirstCombatHostObservation,
};
pub use full_combat::{
    MysqlPinnedJob9FullCombatCurrentRole, SyntheticMysqlPinnedFullCombatConfig,
    SyntheticSqlJob9FullCombatSession,
};
pub use full_combat::{
    MysqlPinnedStoryClearCommitted, MysqlPinnedStoryClearCurrentRole,
    MysqlPinnedStoryClearObservation, SyntheticMysqlPinnedStoryClearConfig,
};

pub(super) struct RoomAnchor {
    current: Job9CurrentRow,
    materials: SharedMaterialBalances,
    plan: NativeJob9StoryRoomSessionPlan,
    effects: NativeJob9StoryRoomEffects,
    combat: Option<first_combat::CombatAnchor>,
    outcome_unknown: bool,
    pub(super) adventure:
        Option<dof100_storage::native_adventure_account_codec::ValidatedAdventureAccount>,
}

/// Private actual same in-process repo-bound synthetic host scope. No Clone,
/// public constructor, persisted token, or restore from a paid role read.
pub struct SyntheticSqlJob9StoryRoomSession<'a> {
    repository: &'a MysqlPinnedJob9QuestRepository,
    anchor: RoomAnchor,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MysqlPinnedJob9RoomObservation {
    visit: RoomVisit,
    loaded: bool,
    observation_revision: u64,
    changed: bool,
}
impl MysqlPinnedJob9RoomObservation {
    pub fn visit(&self) -> RoomVisit {
        self.visit
    }
    pub fn loaded(&self) -> bool {
        self.loaded
    }
    pub fn observation_revision(&self) -> u64 {
        self.observation_revision
    }
    pub fn changes_observation(&self) -> bool {
        self.changed
    }
}
impl SyntheticSqlJob9StoryRoomSession<'_> {
    pub fn visit(&self) -> RoomVisit {
        self.anchor
            .combat
            .as_ref()
            .map_or_else(|| self.anchor.plan.visit(), |combat| combat.visit())
    }
    pub fn loaded(&self) -> bool {
        self.anchor
            .combat
            .as_ref()
            .map_or_else(|| self.anchor.plan.loaded(), |combat| combat.loaded())
    }
    pub fn observation_revision(&self) -> u64 {
        self.anchor.combat.as_ref().map_or_else(
            || self.anchor.plan.observation_revision(),
            |combat| combat.observation_revision(),
        )
    }
    pub fn epoch(&self) -> NativeJob9StoryRoomEpoch {
        self.anchor
            .combat
            .as_ref()
            .map_or_else(|| self.anchor.plan.epoch(), |combat| combat.epoch())
    }
    pub fn materials(&self) -> &SharedMaterialBalances {
        &self.anchor.materials
    }
}

fn epoch(
    current: &Job9CurrentRow,
    materials: &SharedMaterialBalances,
) -> Result<NativeJob9StoryRoomEpoch, E> {
    let identity = current.role.identity();
    let observed = materials.scope();
    if observed.realm != identity.realm
        || observed.owner != identity.owner
        || current.account.owner != identity.owner
    {
        return Err(E::InvalidRecord);
    }
    let wallet = current.account.wallet.ok_or(E::UnknownWallet)?;
    let NativeSharedDocumentRevision::Present(document) = current.document.revision() else {
        return Err(E::InvalidRecord);
    };
    Ok(NativeJob9StoryRoomEpoch {
        realm: identity.realm,
        owner: identity.owner,
        character: identity.id,
        stage: current.stage.stage,
        stage_revision: current.stage.revision,
        world_revision: current.account.world_revision,
        role_revision: current.role.revision(),
        role_entry_revision: current.entry.role_revision(),
        roster_revision: current.account.roster_revision,
        wallet_revision: wallet.revision(),
        account_entry_revision: current.entry.account_revision(),
        material_revision: Some(observed.revision),
        shared_document_revision: document,
        day: current
            .entry
            .role()
            .fatigue()
            .day()
            .ok_or(E::EntryStateInvalid)?,
    })
}

pub(super) fn prepare_after_debit(
    current: &Job9CurrentRow,
    paid: &ValidatedNativePinnedJob9StoryEntryPayload,
    entry: &NativeEntryRoleState,
    world: u64,
    materials: &SharedMaterialBalances,
    effects: NativeJob9StoryRoomEffects,
) -> Result<NativeJob9StoryRoomSessionPlan, E> {
    // Compute only the closed prospective paid state and source conditions
    // before any role update. The actual locked readback must be identical.
    let expected = NativeJob9StoryRoomEpoch {
        role_revision: paid.revision(),
        role_entry_revision: paid.entry_revision(),
        world_revision: world,
        ..epoch(current, materials)?
    };
    NativeJob9StoryRoomSessionPlan::prepare(paid, entry, expected, effects)
        .map_err(E::Job9StoryRoomPlan)
}

pub(super) fn verify_committed_candidate(
    actual: &Job9CurrentRow,
    materials: SharedMaterialBalances,
    staged: NativeJob9StoryRoomSessionPlan,
    effects: NativeJob9StoryRoomEffects,
) -> Result<RoomAnchor, E> {
    let CurrentJob9Payload::StoryEntry(paid) = &actual.role else {
        return Err(E::InvalidRecord);
    };
    let current_epoch = epoch(actual, &materials)?;
    let actual_plan =
        NativeJob9StoryRoomSessionPlan::prepare(paid, actual.entry.role(), current_epoch, effects)
            .map_err(E::Job9StoryRoomPlan)?;
    if actual_plan != staged {
        return Err(E::InvalidRecord);
    }
    Ok(RoomAnchor {
        current: actual.clone(),
        materials,
        plan: staged,
        effects,
        combat: None,
        outcome_unknown: false,
        adventure: None,
    })
}

/// Fresh independently trusted host day and observed current epoch.
/// The stored fatigue day alone does not show that the real clock remains same-day.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SyntheticSqlJob9RoomHostObservation {
    pub expected_observation_revision: u64,
    pub trusted_day: FatigueDay,
    pub effects: NativeJob9StoryRoomEffects,
}
enum RoomEvent<'a> {
    Loaded(LoadObservation),
    Move(&'a [u8], MoveObservation),
}

impl MysqlPinnedJob9QuestRepository {
    /// The only session issuer. C16 actual role+entry/world CAS and full
    /// material/readback verification occur in the same DB transaction.
    /// Unknown source effects refuse before debit; an uncertain commit
    /// cannot publish this session. This fixture is not actual C4/online.
    pub fn accept_c16_with_room_session<'a>(
        &'a self,
        caller: AccountId,
        selected: &MysqlPinnedJob9QuestSelection<'a>,
        observed: TrustedNativeJob9StoryEntrance,
        body: &[u8],
        effects: NativeJob9StoryRoomEffects,
    ) -> Result<
        (
            MysqlPinnedJob9QuestCurrentRole,
            SyntheticSqlJob9StoryRoomSession<'a>,
        ),
        E,
    > {
        if matches!(
            self.inner.base.config.namespace,
            PinnedSkillNamespace::FullCombat19 | PinnedSkillNamespace::StoryClear20
        ) {
            return Err(E::StageUnsupportedScope);
        }
        let (role, anchor) =
            self.accept_c16_inner(caller, selected, observed, body, Some(effects))?;
        let anchor = anchor.ok_or(E::InvalidRecord)?;
        Ok((
            role,
            SyntheticSqlJob9StoryRoomSession {
                repository: self,
                anchor,
            },
        ))
    }

    pub fn observe_synthetic_story_c37(
        &self,
        caller: AccountId,
        session: &mut SyntheticSqlJob9StoryRoomSession<'_>,
        host: SyntheticSqlJob9RoomHostObservation,
        load: LoadObservation,
    ) -> Result<MysqlPinnedJob9RoomObservation, E> {
        self.observe_room_event(caller, session, host, RoomEvent::Loaded(load))
    }
    pub fn observe_synthetic_story_c45(
        &self,
        caller: AccountId,
        session: &mut SyntheticSqlJob9StoryRoomSession<'_>,
        host: SyntheticSqlJob9RoomHostObservation,
        body: &[u8],
        movement: MoveObservation,
    ) -> Result<MysqlPinnedJob9RoomObservation, E> {
        self.observe_room_event(caller, session, host, RoomEvent::Move(body, movement))
    }
    fn observe_room_event(
        &self,
        caller: AccountId,
        session: &mut SyntheticSqlJob9StoryRoomSession<'_>,
        host: SyntheticSqlJob9RoomHostObservation,
        event: RoomEvent<'_>,
    ) -> Result<MysqlPinnedJob9RoomObservation, E> {
        if !std::ptr::eq(self, session.repository) || session.anchor.current.account.owner != caller
        {
            return Err(E::WrongRepository);
        }
        if !matches!(
            self.inner.base.config.namespace,
            PinnedSkillNamespace::Material15 | PinnedSkillNamespace::Combat17
        ) {
            return Err(E::StageUnsupportedScope);
        }
        if session.anchor.outcome_unknown {
            return Err(E::Job9OutcomeUnknown);
        }
        if session.anchor.combat.is_some() {
            return Err(E::StageUnsupportedScope);
        }
        let pending: PendingNativeJob9StoryRoomPlan = self.inner.base.transaction(|tx| {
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
            // Compare all current decoded role/entry/account/shared-document
            // values and account material quantities, not just a version.
            if current != session.anchor.current || materials != session.anchor.materials {
                return Err(E::StaleRole);
            }
            let CurrentJob9Payload::StoryEntry(paid) = &current.role else {
                return Err(E::StaleRole);
            };
            let actual_epoch = epoch(&current, &materials)?;
            if host.trusted_day != actual_epoch.day {
                return Err(E::StaleRole);
            }
            let current_facts = NativeJob9StoryRoomCurrent {
                paid,
                entry: current.entry.role(),
                epoch: actual_epoch,
                effects: host.effects,
                observation_revision: host.expected_observation_revision,
            };
            match event {
                RoomEvent::Loaded(load) => session.anchor.plan.plan_loaded(current_facts, load),
                RoomEvent::Move(body, movement) => {
                    session.anchor.plan.plan_move(current_facts, body, movement)
                }
            }
            .map_err(E::Job9StoryRoomPlan)
            // Read-only transaction; no actual durable revision or packet.
        })?;
        let observation = MysqlPinnedJob9RoomObservation {
            visit: pending.after().visit(),
            loaded: pending.after().loaded(),
            observation_revision: pending.after().observation_revision(),
            changed: pending.changes_observation(),
        };
        session.anchor.plan = pending.after().clone();
        Ok(observation)
    }
}
