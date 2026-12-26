//! Fresh explicit schema13: actual C31 raw [3145] / no-op replay.
//! Same private realm/role authority; not C4/online, raw client service,
//! ordinary combat, ready/hand-in/reward, or older stage content.
use super::super::{
    CurrentPinnedRole, MysqlPinnedCurrentEntryState, MysqlPinnedSharedDocumentObservation,
    MysqlPinnedSharedDocumentReceipt, MysqlPinnedSkillAccountObservation,
    MysqlPinnedSkillError as E, PinnedSkillNamespace, SyntheticMysqlPinnedSkillConfig,
};
use super::{
    CurrentJob9Payload, Job9CurrentRow, MysqlPinnedJob9CreationOutcome,
    MysqlPinnedJob9CreationSelection, MysqlPinnedJob9StageRepository,
    MysqlPinnedJob9TutorialEventReceipt, MysqlPinnedJob9TutorialSelection,
    SyntheticSqlJob9TutorialSession, role_selection,
};
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    content_stage::ContentStage,
    native_initial_career::InitialSkill,
    native_job9_tutorial_xp::TrustedJob9TutorialDeath,
    native_level_progression::{LevelProgressionPlan, OriginalLevelXp},
    native_pinned_roster::NativePinnedRosterMember,
    native_starter_move::NativeStarterMoveState,
};
use dof100_server::HostContentStageConfig;
use dof100_storage::{
    native_live_roster::NativeLiveRosterSnapshot,
    native_pinned_job9_quest_codec::{
        NativePinnedJob9QuestCodec, ValidatedNativePinnedJob9QuestPayload,
    },
    native_pinned_job9_story_entry_codec::{
        TrustedNativeJob9StoryEntrance, ValidatedNativePinnedJob9StoryEntryPayload,
    },
    native_pinned_job9_tutorial_codec::{
        TrustedJob9TutorialLoad, ValidatedNativePinnedJob9TutorialPayload,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
    native_shared_document::NativeSharedDocumentRevision,
};
use mysql::prelude::Queryable;
use std::{num::NonZeroU64, path::Path};

#[path = "pinned_native_job9_materials.rs"]
mod materials;
pub(super) use materials::read_materials;
pub use materials::{MysqlPinnedMaterialObservation, SyntheticMysqlPinnedMaterialConfig};
#[path = "pinned_native_job9_room_session.rs"]
mod room_session;
pub use room_session::{
    MysqlPinnedJob9FirstWearReceipt, MysqlPinnedJob9FirstXpReceipt,
    MysqlPinnedJob9FullCombatCurrentRole, MysqlPinnedJob9RoomObservation,
    MysqlPinnedStoryClearCommitted, MysqlPinnedStoryClearCurrentRole,
    MysqlPinnedStoryClearObservation, SyntheticMysqlPinnedCombatConfig,
    SyntheticMysqlPinnedFullCombatConfig, SyntheticMysqlPinnedStoryClearConfig,
    SyntheticSqlJob9FirstCombatHostObservation, SyntheticSqlJob9FullCombatSession,
    SyntheticSqlJob9RoomHostObservation, SyntheticSqlJob9StoryRoomSession,
};

pub struct SyntheticMysqlPinnedQuestConfig {
    inner: SyntheticMysqlPinnedSkillConfig,
}
impl SyntheticMysqlPinnedQuestConfig {
    pub fn new(
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
        realm: NativeRealmKey,
        profile_id: &str,
        requested: HostContentStageConfig,
    ) -> Result<Self, E> {
        // Only the proven CN100 source scope; no invented earlier stage map.
        if requested.requested() != ContentStage::Level100 {
            return Err(E::StageUnsupportedScope);
        }
        let mut inner = SyntheticMysqlPinnedSkillConfig::new_in_namespace(
            PinnedSkillNamespace::Quest13,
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

/// Separate fresh schema14, same private role store. No migration from schema13.
pub struct SyntheticMysqlPinnedStoryEntryConfig {
    inner: SyntheticMysqlPinnedSkillConfig,
}
impl SyntheticMysqlPinnedStoryEntryConfig {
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
            PinnedSkillNamespace::StoryEntry14,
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

/// One concrete fresh fixture authority; old Stage12 APIs cannot obtain
/// this handle or decode NPQ1. Reuse the exact C5/tutorial transaction core.
pub struct MysqlPinnedJob9QuestRepository {
    inner: MysqlPinnedJob9StageRepository,
}

/// Scope and current role are obtained from the actual locked selected fixture
/// observation, not the C31 body or a historical tutorial receipt.
pub struct MysqlPinnedJob9QuestSelection<'a> {
    repository: &'a MysqlPinnedJob9QuestRepository,
    current: Job9CurrentRow,
}
impl MysqlPinnedJob9QuestSelection<'_> {
    pub fn role_revision(&self) -> u64 {
        self.current.role.revision()
    }
}

// The old public fixed-six interface cannot represent a consumed role.
#[derive(Clone, Debug, Eq, PartialEq)]
enum LegacyJob9Payload {
    Combat(Box<dof100_storage::native_pinned_job9_first_combat_codec::ValidatedNativePinnedJob9FirstCombatPayload>),
    Tutorial(Box<ValidatedNativePinnedJob9TutorialPayload>),
    Accepted(Box<ValidatedNativePinnedJob9QuestPayload>),
    StoryEntry(Box<ValidatedNativePinnedJob9StoryEntryPayload>),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MysqlPinnedJob9QuestCurrentRole {
    row: Job9CurrentRow<LegacyJob9Payload>,
}
impl MysqlPinnedJob9QuestCurrentRole {
    fn from_current(row: Job9CurrentRow) -> Result<Self, E> {
        let role = match row.role {
            CurrentJob9Payload::Tutorial(p) => LegacyJob9Payload::Tutorial(p),
            CurrentJob9Payload::Accepted(p) => LegacyJob9Payload::Accepted(p),
            CurrentJob9Payload::StoryEntry(p) => LegacyJob9Payload::StoryEntry(p),
            CurrentJob9Payload::Combat(p) => LegacyJob9Payload::Combat(p),
            _ => return Err(E::StageUnsupportedScope),
        };
        Ok(Self {
            row: Job9CurrentRow {
                role,
                account: row.account,
                entry: row.entry,
                stage: row.stage,
                document: row.document,
                bytes: row.bytes,
            },
        })
    }
    pub fn identity(&self) -> &NativePinnedRosterMember {
        match &self.row.role {
            LegacyJob9Payload::Tutorial(p) => p.identity(),
            LegacyJob9Payload::Accepted(p) => p.identity(),
            LegacyJob9Payload::StoryEntry(p) => p.quest().identity(),
            LegacyJob9Payload::Combat(p) => p.identity(),
        }
    }
    pub fn revision(&self) -> u64 {
        match &self.row.role {
            LegacyJob9Payload::Tutorial(p) => p.revision(),
            LegacyJob9Payload::Accepted(p) => p.revision(),
            LegacyJob9Payload::StoryEntry(p) => p.revision(),
            LegacyJob9Payload::Combat(p) => p.revision(),
        }
    }
    pub fn live_progression(&self) -> OriginalLevelXp {
        match &self.row.role {
            LegacyJob9Payload::Tutorial(p) => p.live_progression(),
            LegacyJob9Payload::Accepted(p) => p.live_progression(),
            LegacyJob9Payload::StoryEntry(p) => p.quest().live_progression(),
            LegacyJob9Payload::Combat(p) => p.live_progression(),
        }
    }
    pub fn live_starter(&self) -> &NativeStarterMoveState {
        match &self.row.role {
            LegacyJob9Payload::Tutorial(p) => p.live_starter(),
            LegacyJob9Payload::Accepted(p) => p.live_starter(),
            LegacyJob9Payload::StoryEntry(p) => p.quest().live_starter(),
            LegacyJob9Payload::Combat(p) => p.live_starter(),
        }
    }
    pub fn live_gold(&self) -> u32 {
        match &self.row.role {
            LegacyJob9Payload::Tutorial(_) => 0,
            LegacyJob9Payload::Accepted(p) => p.live_gold(),
            LegacyJob9Payload::StoryEntry(p) => p.quest().live_gold(),
            LegacyJob9Payload::Combat(p) => p.live_gold(),
        }
    }
    pub fn current_skills(&self) -> &[InitialSkill] {
        match &self.row.role {
            LegacyJob9Payload::Tutorial(p) => p.current_skills(),
            LegacyJob9Payload::Accepted(p) => p.current_skills(),
            LegacyJob9Payload::StoryEntry(p) => p.quest().current_skills(),
            LegacyJob9Payload::Combat(p) => p.current_skills(),
        }
    }
    pub fn current_skill_paid_sp(&self) -> u16 {
        match &self.row.role {
            LegacyJob9Payload::Tutorial(p) => p.current_skill_paid_sp(),
            LegacyJob9Payload::Accepted(p) => p.current_skill_paid_sp(),
            LegacyJob9Payload::StoryEntry(p) => p.quest().current_skill_paid_sp(),
            LegacyJob9Payload::Combat(p) => p.current_skill_paid_sp(),
        }
    }
    pub fn raw_accepted_quests(&self) -> &[u32] {
        match &self.row.role {
            LegacyJob9Payload::Tutorial(p) => p.raw_accepted_quests(),
            LegacyJob9Payload::Accepted(p) => p.raw_accepted_quests(),
            LegacyJob9Payload::StoryEntry(p) => p.quest().raw_accepted_quests(),
            LegacyJob9Payload::Combat(p) => p.raw_accepted_quests(),
        }
    }
    pub fn raw_completed_quests(&self) -> &[u32] {
        match &self.row.role {
            LegacyJob9Payload::Tutorial(p) => p.raw_completed_quests(),
            LegacyJob9Payload::Accepted(p) => p.raw_completed_quests(),
            LegacyJob9Payload::StoryEntry(p) => p.quest().raw_completed_quests(),
            LegacyJob9Payload::Combat(p) => p.raw_completed_quests(),
        }
    }
    pub fn accepted_state(&self) -> Option<&ValidatedNativePinnedJob9QuestPayload> {
        match &self.row.role {
            LegacyJob9Payload::Accepted(p) => Some(p),
            LegacyJob9Payload::Tutorial(_)
            | LegacyJob9Payload::StoryEntry(_)
            | LegacyJob9Payload::Combat(_) => None,
        }
    }
    pub fn tutorial_state(&self) -> Option<&ValidatedNativePinnedJob9TutorialPayload> {
        match &self.row.role {
            LegacyJob9Payload::Tutorial(p) => Some(p),
            LegacyJob9Payload::Accepted(_)
            | LegacyJob9Payload::StoryEntry(_)
            | LegacyJob9Payload::Combat(_) => None,
        }
    }
    pub fn story_entry_state(&self) -> Option<&ValidatedNativePinnedJob9StoryEntryPayload> {
        match &self.row.role {
            LegacyJob9Payload::StoryEntry(p) => Some(p),
            _ => None,
        }
    }
    pub fn first_combat_state(&self) -> Option<&dof100_storage::native_pinned_job9_first_combat_codec::ValidatedNativePinnedJob9FirstCombatPayload>{
        match &self.row.role {
            LegacyJob9Payload::Combat(p) => Some(p),
            _ => None,
        }
    }
    pub fn account(&self) -> &MysqlPinnedSkillAccountObservation {
        &self.row.account
    }
    pub fn entry_state(&self) -> &MysqlPinnedCurrentEntryState {
        &self.row.entry
    }
    pub fn shared_document_revision(&self) -> NativeSharedDocumentRevision {
        self.row.document.revision()
    }
    pub fn stage(&self) -> ContentStage {
        self.row.stage.stage
    }
    pub fn stage_revision(&self) -> u64 {
        self.row.stage.revision
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MysqlPinnedJob9QuestReceipt {
    current: MysqlPinnedJob9QuestCurrentRole,
    changed: bool,
}
impl MysqlPinnedJob9QuestReceipt {
    pub fn current(&self) -> &MysqlPinnedJob9QuestCurrentRole {
        &self.current
    }
    pub fn changes_state(&self) -> bool {
        self.changed
    }
}

/// Typed isolated outcome, not a native ACK. Known locked next quest and short
/// body are rejected. Unknown or unsupported requests are typed errors.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MysqlPinnedJob9QuestOutcome {
    Committed(Box<MysqlPinnedJob9QuestReceipt>),
    Replay(Box<MysqlPinnedJob9QuestReceipt>),
    RejectedKnown,
}

impl MysqlPinnedJob9QuestRepository {
    pub fn open_story_entry(config: SyntheticMysqlPinnedStoryEntryConfig) -> Result<Self, E> {
        let codec =
            NativePinnedJob9QuestCodec::new(config.inner.generation, config.inner.profile.id())
                .map_err(E::Job9QuestCodec)?;
        Ok(Self {
            inner: MysqlPinnedJob9StageRepository::open_inner(config.inner, Some(codec))?,
        })
    }
    pub fn open(config: SyntheticMysqlPinnedQuestConfig) -> Result<Self, E> {
        let codec =
            NativePinnedJob9QuestCodec::new(config.inner.generation, config.inner.profile.id())
                .map_err(E::Job9QuestCodec)?;
        Ok(Self {
            inner: MysqlPinnedJob9StageRepository::open_inner(config.inner, Some(codec))?,
        })
    }
    pub fn observe_shared_document(&self) -> Result<MysqlPinnedSharedDocumentObservation<'_>, E> {
        self.inner.observe_shared_document()
    }
    pub fn commit_shared_genesis<'a>(
        &'a self,
        observed: &MysqlPinnedSharedDocumentObservation<'a>,
    ) -> Result<MysqlPinnedSharedDocumentReceipt<'a>, E> {
        self.inner.commit_shared_genesis(observed)
    }
    pub fn observe_account(
        &self,
        caller: AccountId,
    ) -> Result<MysqlPinnedSkillAccountObservation, E> {
        self.inner.observe_account(caller)
    }
    pub fn observe_native_roster(&self, caller: AccountId) -> Result<NativeLiveRosterSnapshot, E> {
        self.inner.observe_native_roster(caller)
    }
    pub fn observe_trusted_creation_list(
        &self,
        caller: AccountId,
    ) -> Result<MysqlPinnedJob9CreationSelection<'_>, E> {
        self.inner.observe_trusted_creation_list(caller)
    }
    pub fn create(
        &self,
        caller: AccountId,
        selected: &MysqlPinnedJob9CreationSelection<'_>,
        body: &[u8],
        trusted_utc_seconds: i64,
    ) -> Result<MysqlPinnedJob9CreationOutcome, E> {
        self.inner
            .create(caller, selected, body, trusted_utc_seconds)
    }
    pub fn observe_tutorial_selection<'a>(
        &'a self,
        caller: AccountId,
        selected: &MysqlPinnedJob9CreationSelection<'a>,
        index: u16,
    ) -> Result<MysqlPinnedJob9TutorialSelection<'a>, E> {
        self.inner
            .observe_tutorial_selection(caller, selected, index)
    }
    pub fn start_synthetic_tutorial<'a>(
        &'a self,
        caller: AccountId,
        selected: &MysqlPinnedJob9TutorialSelection<'a>,
        run: NonZeroU64,
    ) -> Result<
        (
            SyntheticSqlJob9TutorialSession<'a>,
            MysqlPinnedJob9TutorialEventReceipt,
        ),
        E,
    > {
        self.inner.start_synthetic_tutorial(caller, selected, run)
    }
    pub fn observe_synthetic_loaded(
        &self,
        session: &mut SyntheticSqlJob9TutorialSession<'_>,
        observation: TrustedJob9TutorialLoad,
    ) -> Result<MysqlPinnedJob9TutorialEventReceipt, E> {
        self.inner.observe_synthetic_loaded(session, observation)
    }
    pub fn observe_synthetic_death(
        &self,
        session: &mut SyntheticSqlJob9TutorialSession<'_>,
        observation: TrustedJob9TutorialDeath,
    ) -> Result<MysqlPinnedJob9TutorialEventReceipt, E> {
        self.inner.observe_synthetic_death(session, observation)
    }
    pub fn observe_c475_after_complete(
        &self,
        session: &SyntheticSqlJob9TutorialSession<'_>,
    ) -> Result<LevelProgressionPlan, E> {
        self.inner.observe_c475_after_complete(session)
    }

    pub fn load_role(
        &self,
        caller: AccountId,
        id: CharacterId,
    ) -> Result<MysqlPinnedJob9QuestCurrentRole, E> {
        self.inner.base.transaction(|tx| {
            let (stage, state) = self
                .inner
                .lock_stage(tx, Some(caller), ContentStage::Level100)?;
            MysqlPinnedJob9QuestCurrentRole::from_current(
                self.inner.read_current_any(tx, caller, id, stage, &state)?,
            )
        })
    }

    /// Isolated trusted host assertion of an already current selected role,
    /// independently matched to the full actual list/scope. This fixture
    /// does not implement real C4 online authority, client mapping or C42.
    pub fn observe_quest_selection<'a>(
        &'a self,
        caller: AccountId,
        issued: &MysqlPinnedJob9CreationSelection<'a>,
        index: u16,
        trusted_current: NativePinnedLiveSelection,
    ) -> Result<MysqlPinnedJob9QuestSelection<'a>, E> {
        self.inner.base.transaction(|tx| {
            let (stage, state, _) = self.inner.check_creation(tx, caller, issued)?;
            let roster = state.live_roster(self.inner.realm(), caller)?;
            let member = roster.rows.get(usize::from(index)).ok_or(E::RoleNotFound)?;
            if (
                member.identity.realm,
                member.identity.owner,
                member.identity.id,
                member.role_revision,
            ) != (
                trusted_current.realm,
                trusted_current.owner,
                trusted_current.character,
                trusted_current.expected_role_revision,
            ) {
                return Err(E::WrongRepository);
            }
            let current =
                self.inner
                    .read_current_any(tx, caller, member.identity.id, stage, &state)?;
            if !matches!(
                &current.role,
                CurrentJob9Payload::Tutorial(_) | CurrentJob9Payload::Accepted(_)
            ) {
                return Err(E::StageUnsupportedScope);
            }
            if let CurrentJob9Payload::Tutorial(role) = &current.role
                && (!role.tutorial_finished() || role.revision() != 24)
            {
                return Err(E::StageUnsupportedScope);
            }
            Ok(MysqlPinnedJob9QuestSelection {
                repository: self,
                current,
            })
        })
    }

    /// Source C31 first 3145 acceptance, only the closed original100 role.
    /// Body has no authority over owner/role/version; original ID is u16 at
    /// offset2 (minimum four bytes). No parsing of arbitrary other quests.
    pub fn accept_c31(
        &self,
        caller: AccountId,
        selected: &MysqlPinnedJob9QuestSelection<'_>,
        body: &[u8],
    ) -> Result<MysqlPinnedJob9QuestOutcome, E> {
        if !std::ptr::eq(self, selected.repository) || selected.current.account.owner != caller {
            return Err(E::WrongRepository);
        }
        let codec = self
            .inner
            .quest_codec
            .as_ref()
            .ok_or(E::StageUnsupportedScope)?;
        self.inner.base.transaction(|tx|{
            let (stage,before)=self.inner.lock_stage(tx,Some(caller),ContentStage::Level100)?;
            let current=self.inner.read_current_any(tx,caller,selected.current.role.identity().id,stage,&before)?;
            if current!=selected.current{return Err(E::StaleRole);}
            if body.len()<4{return Ok(MysqlPinnedJob9QuestOutcome::RejectedKnown);}
            let quest=u16::from_le_bytes([body[2],body[3]]);
            if quest==4873{return Ok(MysqlPinnedJob9QuestOutcome::RejectedKnown);}
            if quest!=3145{return Err(E::StageUnsupportedScope);}
            let role=match &current.role{
                CurrentJob9Payload::Accepted(role)=>{
                    let selection=NativePinnedLiveSelection{realm:role.identity().realm,owner:role.identity().owner,character:role.identity().id,expected_role_revision:role.revision()};
                    codec.verify_replay(&current.bytes,role,selection,quest).map_err(E::Job9QuestCodec)?;
                    return Ok(MysqlPinnedJob9QuestOutcome::Replay(Box::new(MysqlPinnedJob9QuestReceipt{
                        current:MysqlPinnedJob9QuestCurrentRole::from_current(current)?,changed:false,
                    })));
                }
                CurrentJob9Payload::Tutorial(role)=>role,
                _=>return Err(E::StageUnsupportedScope),
            };
            let selection=role_selection(role);
            let pending=codec.plan_first(&current.bytes,role,selection,quest).map_err(E::Job9QuestCodec)?;
            codec.revalidate_first(&current.bytes,role,selection,quest,&pending).map_err(E::Job9QuestCodec)?;
            let world=before.revision.checked_add(1).ok_or(E::InvalidRecord)?;
            tx.exec_drop(
                "UPDATE pinned_skill_roles SET role_revision=?,live_payload=? WHERE realm_id=? AND owner_id=? AND role_id=? AND role_revision=? AND live_payload=?",
                (pending.after().revision(),pending.after_bytes(),self.inner.realm().get(),caller.get(),selection.character.get(),selection.expected_role_revision,pending.before_bytes())
            ).map_err(|_|E::Unavailable)?;
            if tx.affected_rows()!=1{return Err(E::InvalidRecord);}
            tx.exec_drop(
                "UPDATE pinned_skill_realms SET world_revision=? WHERE realm_id=? AND world_revision=? AND next_id=? AND content_stage=? AND stage_revision=?",
                (world,self.inner.realm().get(),before.revision,before.next_id,stage.stage.max_level(),stage.revision)
            ).map_err(|_|E::Unavailable)?;
            if tx.affected_rows()!=1{return Err(E::InvalidRecord);}
            let (stamp,after)=self.inner.lock_stage(tx,Some(caller),ContentStage::Level100)?;
            let actual=self.inner.read_current_any(tx,caller,selection.character,stamp,&after)?;
            let CurrentJob9Payload::Accepted(applied)=&actual.role else{return Err(E::InvalidRecord);};
            let mut expected_account=current.account.clone();expected_account.world_revision=world;
            if stamp!=stage||applied.as_ref()!=pending.after()||actual.bytes!=pending.after_bytes()
                || actual.account!=expected_account||actual.entry!=current.entry||actual.document!=current.document
                || before.next_id!=after.next_id||before.accounts!=after.accounts||before.entry!=after.entry
                || before.caller_roles.iter().any(|(id,role)|*id!=selection.character&&after.caller_roles.get(id)!=Some(role))
            {return Err(E::InvalidRecord);}
            Ok(MysqlPinnedJob9QuestOutcome::Committed(Box::new(MysqlPinnedJob9QuestReceipt{
                current:MysqlPinnedJob9QuestCurrentRole::from_current(actual)?,changed:true,
            })))
        })
    }
    /// First exact paid story admission, no ACK/map-load or combat. The caller
    /// supplies an independently trusted synthetic host observation (not
    /// network authentication); it is bound to the actual current selected
    /// fixture and fresh closed role under the same realm lock.
    pub fn accept_c16(
        &self,
        caller: AccountId,
        selected: &MysqlPinnedJob9QuestSelection<'_>,
        observed: TrustedNativeJob9StoryEntrance,
        body: &[u8],
    ) -> Result<MysqlPinnedJob9QuestCurrentRole, E> {
        self.accept_c16_inner(caller, selected, observed, body, None)
            .map(|(role, _)| role)
    }
    fn accept_c16_inner(
        &self,
        caller: AccountId,
        selected: &MysqlPinnedJob9QuestSelection<'_>,
        observed: TrustedNativeJob9StoryEntrance,
        body: &[u8],
        effects: Option<
            dof100_server::native_job9_story_room_session_plan::NativeJob9StoryRoomEffects,
        >,
    ) -> Result<
        (
            MysqlPinnedJob9QuestCurrentRole,
            Option<room_session::RoomAnchor>,
        ),
        E,
    > {
        if matches!(
            self.inner.base.config.namespace,
            PinnedSkillNamespace::Combat17
                | PinnedSkillNamespace::FullCombat19
                | PinnedSkillNamespace::StoryClear20
        ) && effects.is_none()
        {
            return Err(E::StageUnsupportedScope);
        }
        if effects.is_some()
            && !matches!(
                self.inner.base.config.namespace,
                PinnedSkillNamespace::Material15
                    | PinnedSkillNamespace::Combat17
                    | PinnedSkillNamespace::FullCombat19
                    | PinnedSkillNamespace::StoryClear20
            )
        {
            return Err(E::StageUnsupportedScope);
        }
        if !std::ptr::eq(self, selected.repository) || selected.current.account.owner != caller {
            return Err(E::WrongRepository);
        }
        let codec = self
            .inner
            .story_entry_codec
            .as_ref()
            .ok_or(E::StageUnsupportedScope)?;
        self.inner.base.transaction(|tx|{
            let (stage,before)=self.inner.lock_stage(tx,Some(caller),ContentStage::Level100)?;
            let current=self.inner.read_current_any(tx,caller,selected.current.role.identity().id,stage,&before)?;
            if current!=selected.current{return Err(E::StaleRole);}
            let CurrentJob9Payload::Accepted(role)=&current.role else{return Err(E::StageUnsupportedScope);};
            let plan=codec.plan_first(&current.bytes,role,observed,body).map_err(E::Job9StoryEntryCodec)?;
            let entry=current.entry.role_record();
            let paid=entry.plan_paid(role.identity(),role.birth().profile(),observed.day,observed.run)?;
            let world=before.revision.checked_add(1).ok_or(E::InvalidRecord)?;
            if matches!(self.inner.base.config.namespace,PinnedSkillNamespace::FullCombat19|PinnedSkillNamespace::StoryClear20) {
                self.inner.full_combat_codec.as_ref().ok_or(E::StageUnsupportedScope)?.prepare_observed(plan.after_bytes(),role.identity(),paid.state(),&[]).map_err(E::Job9FullCombat)?;
            }
            let adventure=if self.inner.base.config.namespace==PinnedSkillNamespace::StoryClear20 {Some(room_session::read_existing_adventure_account(tx,&before,self.inner.realm(),caller,self.inner.base.config.generation)?)}else{None};
            let prepared=if let Some(effects)=effects {
                let materials=materials::read_materials(tx,&before,self.inner.realm(),caller)?;
                let room=room_session::prepare_after_debit(&current,plan.after(),paid.state(),world,&materials,effects)?;
                Some((materials,room,effects))
            }else{None};
            tx.exec_drop(
                "UPDATE pinned_skill_roles SET role_revision=?,live_payload=?,entry_revision=?,entry_payload=? WHERE realm_id=? AND owner_id=? AND role_id=? AND role_revision=? AND live_payload=? AND entry_revision=? AND entry_payload=?",
                (plan.after().revision(),plan.after_bytes(),paid.revision(),paid.bytes(),self.inner.realm().get(),caller.get(),role.identity().id.get(),role.revision(),plan.before_bytes(),entry.revision(),entry.bytes())
            ).map_err(|_|E::Unavailable)?;
            if tx.affected_rows()!=1{return Err(E::InvalidRecord);}
            tx.exec_drop(
                "UPDATE pinned_skill_realms SET world_revision=? WHERE realm_id=? AND world_revision=? AND next_id=? AND content_stage=? AND stage_revision=?",
                (world,self.inner.realm().get(),before.revision,before.next_id,stage.stage.max_level(),stage.revision)
            ).map_err(|_|E::Unavailable)?;
            if tx.affected_rows()!=1{return Err(E::InvalidRecord);}
            let (stamp,after)=self.inner.lock_stage(tx,Some(caller),ContentStage::Level100)?;
            let actual=self.inner.read_current_any(tx,caller,role.identity().id,stamp,&after)?;
            let CurrentJob9Payload::StoryEntry(applied)=&actual.role else{return Err(E::InvalidRecord);};
            let mut expected_account=current.account.clone();expected_account.world_revision=world;
            let old_entries=before.entry.as_ref().ok_or(E::EntryStateInvalid)?;
            let new_entries=after.entry.as_ref().ok_or(E::EntryStateInvalid)?;
            if stamp!=stage||applied.as_ref()!=plan.after()||actual.bytes!=plan.after_bytes()
                ||actual.account!=expected_account||actual.entry.role_record()!=&paid||actual.document!=current.document
                ||before.next_id!=after.next_id||before.accounts!=after.accounts
                ||!old_entries.same_except_paid_role(new_entries,role.identity().id,&paid)
                ||before.caller_roles.len()!=after.caller_roles.len()
                ||before.caller_roles.iter().any(|(id,row)|*id!=role.identity().id&&after.caller_roles.get(id)!=Some(row))
            {return Err(E::InvalidRecord);}
            let session=if let Some((old_materials,staged,effects))=prepared{
                let materials=materials::read_materials(tx,&after,self.inner.realm(),caller)?;
                if materials!=old_materials{return Err(E::InvalidRecord);}
                let mut anchor=room_session::verify_committed_candidate(&actual,materials,staged,effects)?;
                if let Some(expected)=adventure {
                    let observed=room_session::read_existing_adventure_account(tx,&after,self.inner.realm(),caller,self.inner.base.config.generation)?;
                    if expected!=observed{return Err(E::InvalidRecord);}
                    anchor.adventure=Some(observed);
                }
                Some(anchor)
            }else{None};
            Ok((MysqlPinnedJob9QuestCurrentRole::from_current(actual)?,session))
        })
    }
}

#[path = "pinned_native_job9_quest_response.rs"]
mod c31_response;
pub use c31_response::MysqlC31PreparedContinuation;
