//! Fresh isolated schema12. One role authority, no migration or production combat/auth.
use super::{
    CurrentPinnedRole, LockedRealm, MysqlPinnedCurrentEntryState,
    MysqlPinnedSharedDocumentObservation, MysqlPinnedSharedDocumentReceipt,
    MysqlPinnedSkillAccountObservation, MysqlPinnedSkillError as E, MysqlPinnedSkillRepository,
    MysqlPinnedSkillWalletObservation, ONE_ROLE_LOCKED, PinnedSkillNamespace,
    SharedDocumentSnapshot, SqlRole, SyntheticMysqlPinnedSkillConfig, entry_state::RoleEntryRecord,
    ordinal_key, starter_worn_rows,
};
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey, NativeRosterError,
    content_stage::{ContentStage, ProgressionPolicy},
    native_current_role_assets::NativeAssetPosition,
    native_job9_tutorial_xp::{
        NativeJob9TutorialCompletion, NativeJob9TutorialScope, TrustedJob9TutorialDeath,
    },
    native_level_progression::{LevelProgressionPlan, OriginalLevelXp},
    native_pinned_birth_candidate::{
        NativePinnedBirthCandidateError, plan_native_pinned_birth_candidate,
    },
    native_pinned_roster::{NativePinnedRosterError, NativePinnedRosterMember},
    native_starter_equipment::starter_equipment_metadata,
};
use dof100_server::{
    HostContentStageConfig, NativeCreation5PreparationError, NativeCreation5ReceiptFacts,
    NativeCreation5ReplyParts, NativeCreation5RequestScope, NativeCreation5WalletFacts,
    parse_native_creation5_request, project_native_creation5_parts,
};
use dof100_storage::{
    native_live_roster::NativeLiveRosterSnapshot,
    native_pinned_birth_codec::ValidatedNativePinnedBirthPayload,
    native_pinned_job9_consumed_codec::{
        NativePinnedJob9ConsumedCodec, ValidatedNativePinnedJob9Consumed,
    },
    native_pinned_job9_first_combat_codec::{
        NativeJob9FirstCombatPhase, NativePinnedJob9FirstCombatCodec,
        ValidatedNativePinnedJob9FirstCombatPayload,
    },
    native_pinned_job9_quest_codec::{
        NativePinnedJob9QuestCodec, ValidatedNativePinnedJob9QuestPayload,
    },
    native_pinned_job9_story_clear_codec::{
        NativePinnedJob9StoryClearCodec, ValidatedNativePinnedJob9StoryClear,
    },
    native_pinned_job9_story_combat_codec::{
        NativePinnedJob9StoryCombatCodec, ValidatedNativePinnedJob9StoryCombat,
    },
    native_pinned_job9_story_entry_codec::{
        NativePinnedJob9StoryEntryCodec, ValidatedNativePinnedJob9StoryEntryPayload,
    },
    native_pinned_job9_town_move_codec::{
        NativePinnedJob9TownMoveCodec, ValidatedNativePinnedJob9TownMove,
    },
    native_pinned_job9_tutorial_codec::{
        NativePinnedJob9TutorialCodec, NativePinnedJob9TutorialEvent as Event,
        TrustedJob9TutorialLoad, ValidatedNativePinnedJob9TutorialPayload as Payload,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
    native_shared_document::NativeSharedDocumentRevision,
};
use mysql::{Transaction, params, prelude::Queryable};
use std::{num::NonZeroU64, path::Path};

impl CurrentPinnedRole for Payload {
    fn identity(&self) -> &NativePinnedRosterMember {
        self.identity()
    }
    fn birth(&self) -> &ValidatedNativePinnedBirthPayload {
        self.birth()
    }
    fn revision(&self) -> u64 {
        self.revision()
    }
    fn current_worn_rows(&self) -> Result<Vec<(u8, u32)>, E> {
        starter_worn_rows(self.live_starter().instances())
    }
    fn live_progression(&self) -> OriginalLevelXp {
        self.live_progression()
    }
}

// One private typed role decoder in both domains. NPQ1 is admitted only
// under the explicit Quest13 namespace, never under historical Stage12.
#[derive(Clone, Debug, Eq, PartialEq)]
enum CurrentJob9Payload {
    Tutorial(Box<Payload>),
    Accepted(Box<ValidatedNativePinnedJob9QuestPayload>),
    StoryEntry(Box<ValidatedNativePinnedJob9StoryEntryPayload>),
    Moved(Box<ValidatedNativePinnedJob9TownMove>),
    Consumed(Box<ValidatedNativePinnedJob9Consumed>),
    Combat(Box<ValidatedNativePinnedJob9FirstCombatPayload>),
    FullCombat(Box<ValidatedNativePinnedJob9StoryCombat>),
    StoryClear(Box<ValidatedNativePinnedJob9StoryClear>),
}
impl CurrentPinnedRole for CurrentJob9Payload {
    fn identity(&self) -> &NativePinnedRosterMember {
        match self {
            Self::Tutorial(p) => p.identity(),
            Self::Accepted(p) => p.identity(),
            Self::StoryEntry(p) => p.quest().identity(),
            Self::Moved(p) => p.identity(),
            Self::Consumed(p) => p.identity(),
            Self::Combat(p) => p.identity(),
            Self::FullCombat(p) => p.identity(),
            Self::StoryClear(p) => p.identity(),
        }
    }
    fn birth(&self) -> &ValidatedNativePinnedBirthPayload {
        match self {
            Self::Tutorial(p) => p.birth(),
            Self::Accepted(p) => p.birth(),
            Self::StoryEntry(p) => p.quest().birth(),
            Self::Moved(p) => p.historical_terminal().birth(),
            Self::Consumed(p) => p.historical_move().historical_terminal().birth(),
            Self::Combat(p) => p.paid_witness().quest().birth(),
            Self::FullCombat(p) => p.paid_witness().quest().birth(),
            Self::StoryClear(p) => p.prior_ready_witness().paid_witness().quest().birth(),
        }
    }
    fn revision(&self) -> u64 {
        match self {
            Self::Tutorial(p) => p.revision(),
            Self::Accepted(p) => p.revision(),
            Self::StoryEntry(p) => p.revision(),
            Self::Moved(p) => p.revision(),
            Self::Consumed(p) => p.revision(),
            Self::Combat(p) => p.revision(),
            Self::FullCombat(p) => p.revision(),
            Self::StoryClear(p) => p.revision(),
        }
    }
    fn current_worn_rows(&self) -> Result<Vec<(u8, u32)>, E> {
        match self {
            Self::Tutorial(p) => starter_worn_rows(p.live_starter().instances()),
            Self::Accepted(p) => starter_worn_rows(p.live_starter().instances()),
            Self::StoryEntry(p) => starter_worn_rows(p.quest().live_starter().instances()),
            Self::Moved(p) => starter_worn_rows(p.live_starter().instances()),
            Self::Consumed(p) => starter_worn_rows(p.remaining()),
            Self::Combat(p) => starter_worn_rows(p.live_starter().instances()),
            Self::FullCombat(p) => {
                let mut rows = Vec::new();
                for gear in p.live_assets().gear() {
                    if let NativeAssetPosition::Worn(slot) = gear.position {
                        let metadata =
                            starter_equipment_metadata(gear.item).ok_or(E::InvalidRecord)?;
                        if metadata.slot.internal_slot() != slot {
                            return Err(E::InvalidRecord);
                        }
                        rows.push((metadata.slot.actor_slot(), gear.item));
                    }
                }
                Ok(rows)
            }
            Self::StoryClear(p) => {
                let mut rows = Vec::new();
                for gear in p.live_assets().gear() {
                    if let NativeAssetPosition::Worn(slot) = gear.position {
                        let metadata =
                            starter_equipment_metadata(gear.item).ok_or(E::InvalidRecord)?;
                        if metadata.slot.internal_slot() != slot {
                            return Err(E::InvalidRecord);
                        }
                        rows.push((metadata.slot.actor_slot(), gear.item));
                    }
                }
                Ok(rows)
            }
        }
    }
    fn live_progression(&self) -> OriginalLevelXp {
        match self {
            Self::Tutorial(p) => p.live_progression(),
            Self::Accepted(p) => p.live_progression(),
            Self::StoryEntry(p) => p.quest().live_progression(),
            Self::Moved(p) => p.historical_terminal().live_progression(),
            Self::Consumed(p) => p.historical_move().historical_terminal().live_progression(),
            Self::Combat(p) => p.live_progression(),
            Self::FullCombat(p) => p.live_progression(),
            Self::StoryClear(p) => p.live_progression(),
        }
    }
    fn paid_story_entry(&self) -> Option<(dof100_domain::FatigueDay, NonZeroU64)> {
        match self {
            Self::StoryEntry(p) => Some((p.day(), p.run())),
            Self::Combat(p) => Some((p.paid_witness().day(), p.paid_witness().run())),
            Self::FullCombat(p) => Some((p.paid_witness().day(), p.paid_witness().run())),
            Self::StoryClear(p) => Some((
                p.prior_ready_witness().paid_witness().day(),
                p.prior_ready_witness().paid_witness().run(),
            )),
            _ => None,
        }
    }
}

#[path = "pinned_native_job9_disassembly.rs"]
mod disassembly;
pub use disassembly::{
    MysqlPinnedJob9DisassemblyRepository, MysqlPinnedJob9SeriaMaterialRepository,
    MysqlPinnedStarterMaterialCurrent, SyntheticMysqlPinnedDisassemblyConfig,
    SyntheticMysqlPinnedSeriaMaterialConfig, SyntheticSqlStarterSelection,
    TrustedSyntheticSeriaMaterialExchange,
};

#[path = "pinned_native_job9_quest.rs"]
mod quest;
pub use quest::MysqlC31PreparedContinuation;
pub use quest::{
    MysqlPinnedJob9FirstWearReceipt, MysqlPinnedJob9FirstXpReceipt,
    MysqlPinnedJob9QuestCurrentRole, MysqlPinnedJob9QuestOutcome, MysqlPinnedJob9QuestReceipt,
    MysqlPinnedJob9QuestRepository, MysqlPinnedJob9QuestSelection, MysqlPinnedJob9RoomObservation,
    MysqlPinnedMaterialObservation, SyntheticMysqlPinnedCombatConfig,
    SyntheticMysqlPinnedMaterialConfig, SyntheticMysqlPinnedQuestConfig,
    SyntheticMysqlPinnedStoryEntryConfig, SyntheticSqlJob9FirstCombatHostObservation,
    SyntheticSqlJob9RoomHostObservation, SyntheticSqlJob9StoryRoomSession,
};
pub use quest::{
    MysqlPinnedJob9FullCombatCurrentRole, SyntheticMysqlPinnedFullCombatConfig,
    SyntheticSqlJob9FullCombatSession,
};
pub use quest::{
    MysqlPinnedStoryClearCommitted, MysqlPinnedStoryClearCurrentRole,
    MysqlPinnedStoryClearObservation, SyntheticMysqlPinnedStoryClearConfig,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct StageStamp {
    stage: ContentStage,
    revision: u64,
}

impl MysqlPinnedSkillRepository {
    /// The caller holds/will acquire the same realm lock. Old namespaces have
    /// no stage column; they retain historical CN100 and no new writer.
    pub(super) fn verify_stage_locked(
        &self,
        tx: &mut Transaction<'_>,
        realm: NativeRealmKey,
        expected: Option<ContentStage>,
    ) -> Result<Option<StageStamp>, E> {
        if realm != self.config.realm {
            return Err(E::WrongRealm);
        }
        if !matches!(
            self.config.namespace,
            PinnedSkillNamespace::Stage12
                | PinnedSkillNamespace::Quest13
                | PinnedSkillNamespace::StoryEntry14
                | PinnedSkillNamespace::Material15
                | PinnedSkillNamespace::Disassembly16
                | PinnedSkillNamespace::Combat17
                | PinnedSkillNamespace::SeriaMaterial18
                | PinnedSkillNamespace::FullCombat19
                | PinnedSkillNamespace::StoryClear20
        ) {
            return if expected.is_none() {
                Ok(None)
            } else {
                Err(E::StageMismatch)
            };
        }
        let expected = expected.ok_or(E::StageInvalid)?;
        let (raw, revision): (u8, u64) = tx.exec_first_opt(
            "SELECT content_stage,stage_revision FROM pinned_skill_realms WHERE realm_id=? FOR UPDATE",
            (realm.get(),)
        ).map_err(|_| E::Unavailable)?.ok_or(E::StageInvalid)?.map_err(|_| E::StageInvalid)?;
        let stage = ContentStage::try_from(raw).map_err(E::StagePolicy)?;
        if stage != expected {
            return Err(E::StageMismatch);
        }
        if matches!(
            self.config.namespace,
            PinnedSkillNamespace::Quest13
                | PinnedSkillNamespace::StoryEntry14
                | PinnedSkillNamespace::Material15
                | PinnedSkillNamespace::Disassembly16
                | PinnedSkillNamespace::Combat17
                | PinnedSkillNamespace::SeriaMaterial18
                | PinnedSkillNamespace::FullCombat19
                | PinnedSkillNamespace::StoryClear20
        ) && (stage != ContentStage::Level100 || revision != 0)
        {
            return Err(E::StageUnsupportedScope);
        }
        Ok(Some(StageStamp { stage, revision }))
    }
}

pub struct SyntheticMysqlPinnedStageConfig {
    inner: SyntheticMysqlPinnedSkillConfig,
}

impl SyntheticMysqlPinnedStageConfig {
    /// A new disposable namespace, not a live host or an old-schema migration.
    pub fn new(
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
        realm: NativeRealmKey,
        profile_id: &str,
        requested: HostContentStageConfig,
    ) -> Result<Self, E> {
        let mut inner = SyntheticMysqlPinnedSkillConfig::new_in_namespace(
            PinnedSkillNamespace::Stage12,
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

/// Actual separate synthetic namespace handle. The old typed NPL3 repository
/// and its public mutation methods are never exposed from this wrapper.
pub struct MysqlPinnedJob9StageRepository {
    base: MysqlPinnedSkillRepository,
    codec: NativePinnedJob9TutorialCodec,
    quest_codec: Option<NativePinnedJob9QuestCodec>,
    story_entry_codec: Option<NativePinnedJob9StoryEntryCodec>,
    disassembly_codecs: Option<(NativePinnedJob9TownMoveCodec, NativePinnedJob9ConsumedCodec)>,
    first_combat_codec: Option<NativePinnedJob9FirstCombatCodec>,
    full_combat_codec: Option<NativePinnedJob9StoryCombatCodec>,
    story_clear_codec: Option<NativePinnedJob9StoryClearCodec>,
}

/// Repo-bound actual stage observation. Only trusted host/operator code can
/// call this fixture's scoped administrative interface; no wire mapping.
pub struct MysqlPinnedStageObservation<'a> {
    repository: &'a MysqlPinnedJob9StageRepository,
    stage: StageStamp,
    world: u64,
    next_id: u32,
}
impl MysqlPinnedStageObservation<'_> {
    pub fn stage(&self) -> ContentStage {
        self.stage.stage
    }
    pub fn stage_revision(&self) -> u64 {
        self.stage.revision
    }
    pub fn world_revision(&self) -> u64 {
        self.world
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MysqlPinnedStageUpgradeReceipt {
    stage: StageStamp,
    world: u64,
    changed: bool,
}
impl MysqlPinnedStageUpgradeReceipt {
    pub fn stage(&self) -> ContentStage {
        self.stage.stage
    }
    pub fn stage_revision(&self) -> u64 {
        self.stage.revision
    }
    pub fn world_revision(&self) -> u64 {
        self.world
    }
    pub fn changes_state(&self) -> bool {
        self.changed
    }
}

/// Actual full owner snapshot issued at the synthetic C5 boundary, not authentication.
pub struct MysqlPinnedJob9CreationSelection<'a> {
    repository: &'a MysqlPinnedJob9StageRepository,
    account: MysqlPinnedSkillAccountObservation,
    stage: StageStamp,
    document: SharedDocumentSnapshot,
    entry: super::LockedEntryState,
    roles: std::collections::BTreeMap<CharacterId, CurrentJob9Payload>,
}
impl MysqlPinnedJob9CreationSelection<'_> {
    pub fn account(&self) -> &MysqlPinnedSkillAccountObservation {
        &self.account
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MysqlPinnedJob9BirthReceipt {
    current: MysqlPinnedJob9CurrentRole,
    roster: NativeLiveRosterSnapshot,
    parts: NativeCreation5ReplyParts,
}
impl MysqlPinnedJob9BirthReceipt {
    pub fn current(&self) -> &MysqlPinnedJob9CurrentRole {
        &self.current
    }
    pub fn live_roster(&self) -> &NativeLiveRosterSnapshot {
        &self.roster
    }
    pub fn parts(&self) -> &NativeCreation5ReplyParts {
        &self.parts
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MysqlPinnedJob9CreationOutcome {
    Committed(Box<MysqlPinnedJob9BirthReceipt>),
    Rejected20,
}

/// Current data read under the actual realm/owner/role locks; not selected,
/// online, Town, or authority to replay a previously committed event.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MysqlPinnedJob9CurrentRole {
    role: Payload,
    account: MysqlPinnedSkillAccountObservation,
    entry: MysqlPinnedCurrentEntryState,
    stage: StageStamp,
    document: SharedDocumentSnapshot,
    bytes: Vec<u8>,
}
impl MysqlPinnedJob9CurrentRole {
    pub fn role(&self) -> &Payload {
        &self.role
    }
    pub fn account(&self) -> &MysqlPinnedSkillAccountObservation {
        &self.account
    }
    pub fn entry_state(&self) -> &MysqlPinnedCurrentEntryState {
        &self.entry
    }
    pub fn stage(&self) -> ContentStage {
        self.stage.stage
    }
    pub fn stage_revision(&self) -> u64 {
        self.stage.revision
    }
    pub fn shared_document_revision(&self) -> NativeSharedDocumentRevision {
        self.document.revision()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Job9CurrentRow<R = CurrentJob9Payload> {
    role: R,
    account: MysqlPinnedSkillAccountObservation,
    entry: MysqlPinnedCurrentEntryState,
    stage: StageStamp,
    document: SharedDocumentSnapshot,
    bytes: Vec<u8>,
}

/// Pending synthetic fixture host selection, not C4 success or real login.
pub struct MysqlPinnedJob9TutorialSelection<'a> {
    repository: &'a MysqlPinnedJob9StageRepository,
    current: MysqlPinnedJob9CurrentRole,
}
impl MysqlPinnedJob9TutorialSelection<'_> {
    pub fn current(&self) -> &MysqlPinnedJob9CurrentRole {
        &self.current
    }
}

/// The isolated test host owns this non-cloneable live run anchor. It is
/// never rebuilt from decoded data, a prior receipt, or raw client packets.
/// Actual caller authentication/combat observations are outside this fixture.
pub struct SyntheticSqlJob9TutorialSession<'a> {
    repository: &'a MysqlPinnedJob9StageRepository,
    scope: NativeJob9TutorialScope,
    current: MysqlPinnedJob9CurrentRole,
    outcome_unknown: bool,
}
impl SyntheticSqlJob9TutorialSession<'_> {
    pub fn scope(&self) -> NativeJob9TutorialScope {
        self.scope
    }
    pub fn role_revision(&self) -> u64 {
        self.current.role.revision()
    }
    pub fn local_revision(&self) -> u64 {
        self.current
            .role
            .ledger()
            .expect("actual started session")
            .revision()
    }
}

/// Known SQL commit receipt; a no-op reread is explicitly marked. Past
/// receipt data never constitutes a fresh current role or repeat authorization.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MysqlPinnedJob9TutorialEventReceipt {
    current: MysqlPinnedJob9CurrentRole,
    changed: bool,
    progression: Option<LevelProgressionPlan>,
    completion: Option<NativeJob9TutorialCompletion>,
}
impl MysqlPinnedJob9TutorialEventReceipt {
    pub fn current(&self) -> &MysqlPinnedJob9CurrentRole {
        &self.current
    }
    pub fn changes_state(&self) -> bool {
        self.changed
    }
    pub fn progression(&self) -> Option<LevelProgressionPlan> {
        self.progression
    }
    pub fn completion(&self) -> Option<NativeJob9TutorialCompletion> {
        self.completion
    }
}

fn creation_scope(account: &MysqlPinnedSkillAccountObservation) -> NativeCreation5RequestScope {
    NativeCreation5RequestScope {
        realm: account.realm,
        owner: account.owner,
        profile: account.profile,
        world_revision: account.world_revision,
        roster_revision: account.roster_revision,
    }
}
fn wallet_facts(wallet: MysqlPinnedSkillWalletObservation) -> NativeCreation5WalletFacts {
    NativeCreation5WalletFacts {
        realm: wallet.realm(),
        owner: wallet.owner(),
        profile: wallet.profile(),
        amount: wallet.amount(),
        revision: wallet.revision(),
    }
}
fn role_selection(role: &Payload) -> NativePinnedLiveSelection {
    NativePinnedLiveSelection {
        realm: role.identity().realm,
        owner: role.identity().owner,
        character: role.identity().id,
        expected_role_revision: role.revision(),
    }
}

impl MysqlPinnedJob9StageRepository {
    pub fn open(config: SyntheticMysqlPinnedStageConfig) -> Result<Self, E> {
        Self::open_inner(config.inner, None)
    }
    fn open_inner(
        config: SyntheticMysqlPinnedSkillConfig,
        quest_codec: Option<NativePinnedJob9QuestCodec>,
    ) -> Result<Self, E> {
        let codec = NativePinnedJob9TutorialCodec::new(config.generation, config.profile.id())
            .map_err(E::Job9Codec)?;
        let story_entry_codec = if matches!(
            config.namespace,
            PinnedSkillNamespace::StoryEntry14
                | PinnedSkillNamespace::Material15
                | PinnedSkillNamespace::Combat17
                | PinnedSkillNamespace::FullCombat19
                | PinnedSkillNamespace::StoryClear20
        ) {
            Some(
                NativePinnedJob9StoryEntryCodec::new(config.generation, config.profile.id())
                    .map_err(E::Job9StoryEntryCodec)?,
            )
        } else {
            None
        };
        let disassembly_codecs = if matches!(
            config.namespace,
            PinnedSkillNamespace::Disassembly16 | PinnedSkillNamespace::SeriaMaterial18
        ) {
            Some((
                NativePinnedJob9TownMoveCodec::new(config.generation, config.profile.id())
                    .map_err(|_| E::InvalidRecord)?,
                NativePinnedJob9ConsumedCodec::new(config.generation, config.profile.id())
                    .map_err(|_| E::InvalidRecord)?,
            ))
        } else {
            None
        };
        let first_combat_codec = if config.namespace == PinnedSkillNamespace::Combat17 {
            Some(
                NativePinnedJob9FirstCombatCodec::new(config.generation, config.profile.id())
                    .map_err(E::Job9FirstCombat)?,
            )
        } else {
            None
        };
        let full_combat_codec = if matches!(
            config.namespace,
            PinnedSkillNamespace::FullCombat19 | PinnedSkillNamespace::StoryClear20
        ) {
            Some(
                NativePinnedJob9StoryCombatCodec::new(config.generation, config.profile.id())
                    .map_err(E::Job9FullCombat)?,
            )
        } else {
            None
        };
        let story_clear_codec = if config.namespace == PinnedSkillNamespace::StoryClear20 {
            Some(
                NativePinnedJob9StoryClearCodec::new(config.generation, config.profile.id())
                    .map_err(E::Job9StoryClear)?,
            )
        } else {
            None
        };
        let store = Self {
            base: MysqlPinnedSkillRepository::open_config(config)?,
            codec,
            quest_codec,
            story_entry_codec,
            disassembly_codecs,
            first_combat_codec,
            full_combat_codec,
            story_clear_codec,
        };
        // Actual locked full scan, including authentic current role XP/entry
        // state and explicit pristine-or-present shared document.
        store.observe_stage()?;
        Ok(store)
    }

    fn requested(&self) -> ContentStage {
        self.base
            .config
            .requested_stage
            .expect("explicit Stage12 configuration")
    }

    fn realm(&self) -> NativeRealmKey {
        self.base.config.realm
    }

    fn decode_role(&self, row: SqlRole) -> Result<CurrentJob9Payload, E> {
        let (identity, birth, revision, bytes) = self.base.decode_role_parts(row)?;
        let role = if bytes.starts_with(b"NPD3") {
            let codec = self
                .story_clear_codec
                .as_ref()
                .ok_or(E::StageUnsupportedScope)?;
            let paid = codec
                .inspect_historical_paid_witness(&bytes, &identity)
                .map_err(E::Job9StoryClear)?;
            let entry=dof100_domain::native_entry_state::NativeEntryRoleState::validate_first_story_entry(paid.quest().birth().profile(),paid.day(),156,155,paid.run()).map_err(|_|E::EntryStateInvalid)?;
            CurrentJob9Payload::StoryClear(Box::new(
                codec
                    .decode(&bytes, &identity, revision, &entry)
                    .map_err(E::Job9StoryClear)?,
            ))
        } else if bytes.starts_with(b"NPD2") {
            let codec = self
                .full_combat_codec
                .as_ref()
                .ok_or(E::StageUnsupportedScope)?;
            let paid = codec
                .inspect_historical_paid_witness(&bytes, &identity)
                .map_err(E::Job9FullCombat)?;
            let entry=dof100_domain::native_entry_state::NativeEntryRoleState::validate_first_story_entry(paid.quest().birth().profile(),paid.day(),156,155,paid.run()).map_err(|_|E::EntryStateInvalid)?;
            let current = codec
                .decode(&bytes, &identity, revision, &entry)
                .map_err(E::Job9FullCombat)?;
            if current.revision() <= 26 {
                return Err(E::InvalidRecord);
            }
            CurrentJob9Payload::FullCombat(Box::new(current))
        } else if bytes.starts_with(b"NPD1") {
            let codec = self
                .first_combat_codec
                .as_ref()
                .ok_or(E::StageUnsupportedScope)?;
            let paid = codec
                .inspect_historical_paid_witness(&bytes, &identity)
                .map_err(E::Job9FirstCombat)?;
            // This is the *expected* physical entry state. The full locked
            // scanner separately validates the actual NER2 row for every role
            // via paid_story_entry(), never exposing role data first.
            let entry = dof100_domain::native_entry_state::NativeEntryRoleState::validate_first_story_entry(
                paid.quest().birth().profile(), paid.day(), 156, 155, paid.run(),
            ).map_err(|_| E::EntryStateInvalid)?;
            let current = codec
                .decode(&bytes, &identity, revision, &entry)
                .map_err(E::Job9FirstCombat)?;
            if current.phase() == NativeJob9FirstCombatPhase::Paid {
                return Err(E::InvalidRecord);
            }
            CurrentJob9Payload::Combat(Box::new(current))
        } else if bytes.starts_with(b"NTW1") {
            let codecs = self
                .disassembly_codecs
                .as_ref()
                .ok_or(E::StageUnsupportedScope)?;
            CurrentJob9Payload::Moved(Box::new(
                codecs
                    .0
                    .decode(&bytes, &identity, revision)
                    .map_err(|_| E::InvalidRecord)?,
            ))
        } else if bytes.starts_with(b"NTD1") {
            let codecs = self
                .disassembly_codecs
                .as_ref()
                .ok_or(E::StageUnsupportedScope)?;
            CurrentJob9Payload::Consumed(Box::new(
                codecs
                    .1
                    .decode(&bytes, &identity, revision)
                    .map_err(|_| E::InvalidRecord)?,
            ))
        } else if bytes.starts_with(b"NPQ2") {
            let codec = self
                .story_entry_codec
                .as_ref()
                .ok_or(E::StageUnsupportedScope)?;
            CurrentJob9Payload::StoryEntry(Box::new(
                codec
                    .decode(&bytes, &identity, revision)
                    .map_err(E::Job9StoryEntryCodec)?,
            ))
        } else if bytes.starts_with(b"NPQ1") {
            let codec = self.quest_codec.as_ref().ok_or(E::StageUnsupportedScope)?;
            CurrentJob9Payload::Accepted(Box::new(
                codec
                    .decode(&bytes, &identity, revision)
                    .map_err(E::Job9QuestCodec)?,
            ))
        } else {
            CurrentJob9Payload::Tutorial(Box::new(
                self.codec
                    .decode(&bytes, &identity, revision)
                    .map_err(E::Job9Codec)?,
            ))
        };
        if role.birth() != &birth {
            return Err(E::InvalidRecord);
        }
        Ok(role)
    }

    fn lock_stage(
        &self,
        tx: &mut Transaction<'_>,
        caller: Option<AccountId>,
        expected_stage: ContentStage,
    ) -> Result<(StageStamp, LockedRealm<CurrentJob9Payload>), E> {
        let stamp = self
            .base
            .verify_stage_locked(tx, self.realm(), Some(expected_stage))?
            .ok_or(E::StageInvalid)?;
        let policy = ProgressionPolicy::new(stamp.stage);
        let locked = self
            .base
            .lock_realm_using(tx, self.realm(), caller, |row| {
                let role = self.decode_role(row)?;
                policy
                    .validate_existing(role.live_progression())
                    .map_err(E::StagePolicy)?;
                Ok(role)
            })?;
        Ok((stamp, locked))
    }

    fn document(
        &self,
        tx: &mut Transaction<'_>,
        requested: ContentStage,
    ) -> Result<SharedDocumentSnapshot, E> {
        Ok(self
            .base
            .read_shared_locked_at_stage(tx, self.realm(), Some(requested))?
            .1)
    }

    fn present_document(
        &self,
        tx: &mut Transaction<'_>,
        requested: ContentStage,
    ) -> Result<SharedDocumentSnapshot, E> {
        let current = self.document(tx, requested)?;
        if current == SharedDocumentSnapshot::FreshAbsent {
            return Err(E::SharedDocumentUninitialized);
        }
        Ok(current)
    }

    pub fn observe_shared_document(&self) -> Result<MysqlPinnedSharedDocumentObservation<'_>, E> {
        self.base
            .observe_shared_document(self.realm(), self.base.config.profile.id())
    }

    pub fn commit_shared_genesis<'a>(
        &'a self,
        observed: &MysqlPinnedSharedDocumentObservation<'a>,
    ) -> Result<MysqlPinnedSharedDocumentReceipt<'a>, E> {
        self.base.commit_shared_genesis(observed)
    }

    pub fn observe_stage(&self) -> Result<MysqlPinnedStageObservation<'_>, E> {
        self.base.transaction(|tx| {
            let (stage, locked) = self.lock_stage(tx, None, self.requested())?;
            self.document(tx, stage.stage)?;
            Ok(MysqlPinnedStageObservation {
                repository: self,
                stage,
                world: locked.revision,
                next_id: locked.next_id,
            })
        })
    }

    /// Explicit fixture operator CAS. Same stage is a no-write observation.
    /// Known upgrade makes the old configured handle unusable; reopen a fresh
    /// handle with the new exact stage. Unknown commit is not retried.
    pub fn upgrade_stage(
        &self,
        observed: &MysqlPinnedStageObservation<'_>,
        target: HostContentStageConfig,
    ) -> Result<MysqlPinnedStageUpgradeReceipt, E> {
        if !std::ptr::eq(self, observed.repository) {
            return Err(E::WrongRepository);
        }
        self.base.transaction(|tx| {
            let (stage, before) = self.lock_stage(tx, None, self.requested())?;
            if stage != observed.stage || before.revision != observed.world || before.next_id != observed.next_id {
                return Err(E::StaleRole);
            }
            let target = stage.stage.upgrade_to(target.requested()).map_err(E::StagePolicy)?;
            let document = self.document(tx, stage.stage)?;
            if target == stage.stage {
                return Ok(MysqlPinnedStageUpgradeReceipt { stage, world: before.revision, changed: false });
            }
            let revision = stage.revision.checked_add(1).ok_or(E::StageInvalid)?;
            let world = before.revision.checked_add(1).ok_or(E::StageInvalid)?;
            tx.exec_drop(
                "UPDATE pinned_skill_realms SET content_stage=?,stage_revision=?,world_revision=? WHERE realm_id=? AND content_stage=? AND stage_revision=? AND world_revision=? AND next_id=?",
                (target.max_level(),revision,world,self.realm().get(),stage.stage.max_level(),stage.revision,before.revision,before.next_id)
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::StageInvalid); }
            let (after_stamp, after) = self.lock_stage(tx, None, target)?;
            if after_stamp != (StageStamp { stage: target, revision })
                || after.revision != world || after.next_id != before.next_id
                || after.accounts != before.accounts || after.caller_roles != before.caller_roles
                || after.admin_entry != before.admin_entry || after.view.limit() != before.view.limit()
                || self.document(tx, target)? != document
            {
                return Err(E::InvalidRecord);
            }
            Ok(MysqlPinnedStageUpgradeReceipt { stage: after_stamp, world, changed: true })
        })
    }

    pub fn observe_account(
        &self,
        caller: AccountId,
    ) -> Result<MysqlPinnedSkillAccountObservation, E> {
        self.base.transaction(|tx| {
            let (_, state) = self.lock_stage(tx, Some(caller), self.requested())?;
            state.observe(self.realm(), caller)
        })
    }

    pub fn observe_native_roster(&self, caller: AccountId) -> Result<NativeLiveRosterSnapshot, E> {
        self.base.transaction(|tx| {
            let (_, state) = self.lock_stage(tx, Some(caller), self.requested())?;
            state.live_roster(self.realm(), caller)
        })
    }

    pub fn observe_trusted_creation_list(
        &self,
        caller: AccountId,
    ) -> Result<MysqlPinnedJob9CreationSelection<'_>, E> {
        self.base.transaction(|tx| {
            let (stage, state) = self.lock_stage(tx, Some(caller), self.requested())?;
            let account = state.observe(self.realm(), caller)?;
            if account.wallet.is_none() {
                return Err(E::UnknownWallet);
            }
            let document = self.present_document(tx, stage.stage)?;
            Ok(MysqlPinnedJob9CreationSelection {
                repository: self,
                account,
                stage,
                document,
                entry: state.entry.ok_or(E::EntryStateInvalid)?,
                roles: state.caller_roles,
            })
        })
    }

    fn check_creation(
        &self,
        tx: &mut Transaction<'_>,
        caller: AccountId,
        selected: &MysqlPinnedJob9CreationSelection<'_>,
    ) -> Result<
        (
            StageStamp,
            LockedRealm<CurrentJob9Payload>,
            SharedDocumentSnapshot,
        ),
        E,
    > {
        if !std::ptr::eq(self, selected.repository) || selected.account.owner != caller {
            return Err(E::WrongRepository);
        }
        let (stage, state) = self.lock_stage(tx, Some(caller), self.requested())?;
        let document = self.present_document(tx, stage.stage)?;
        if stage != selected.stage
            || state.observe(self.realm(), caller)? != selected.account
            || state.entry.as_ref() != Some(&selected.entry)
            || state.caller_roles != selected.roles
            || document != selected.document
        {
            return Err(E::StaleRole);
        }
        Ok((stage, state, document))
    }

    /// Concrete isolated original C5 request/receipt projection for closed job9
    /// only. An unsupported scope is not an authoritative original rejection.
    pub fn create(
        &self,
        caller: AccountId,
        selected: &MysqlPinnedJob9CreationSelection<'_>,
        body: &[u8],
        trusted_utc_seconds: i64,
    ) -> Result<MysqlPinnedJob9CreationOutcome, E> {
        self.base.transaction(|tx| {
            let (stage, current, document) = self.check_creation(tx, caller, selected)?;
            let before = current.observe(self.realm(), caller)?;
            let wallet = before.wallet.ok_or(E::UnknownWallet)?;
            let request = match parse_native_creation5_request(creation_scope(&before), body) {
                Ok(request) => request,
                Err(NativeCreation5PreparationError::Rejected20) => return Ok(MysqlPinnedJob9CreationOutcome::Rejected20),
                Err(NativeCreation5PreparationError::NameProfile(e)) => return Err(E::Profile(e)),
            };
            if request.job != 9 { return Err(E::StageUnsupportedScope); }
            let candidate = match plan_native_pinned_birth_candidate(&current.view, caller, &request, trusted_utc_seconds) {
                Ok(candidate) => candidate,
                Err(NativePinnedBirthCandidateError::Roster(NativePinnedRosterError::Roster(
                    NativeRosterError::UnsupportedCareer | NativeRosterError::NameTaken
                    | NativeRosterError::RosterFull | NativeRosterError::IdExhausted
                ))) => return Ok(MysqlPinnedJob9CreationOutcome::Rejected20),
                Err(e) => return Err(E::Candidate(e)),
            };
            candidate.revalidate(&current.view, caller, &request).map_err(E::Candidate)?;
            let allocation = candidate.allocation();
            let identity = allocation.member();
            let prepared = self.codec.prepare_uncommitted_birth(&candidate).map_err(E::Job9Codec)?;
            let entry = RoleEntryRecord::fresh(identity, candidate.profile())?;
            tx.exec_drop(
                "INSERT INTO pinned_skill_roles (realm_id,role_id,owner_id,slot,raw_name,name_key,job,branch,role_revision,birth_payload,live_payload,entry_revision,entry_payload) VALUES (:realm,:id,:owner,:slot,:raw,:key,:job,:branch,0,:birth,:live,:entry_rev,:entry_payload)",
                params! {
                    "realm"=>identity.realm.get(),"id"=>identity.id.get(),"owner"=>identity.owner.get(),
                    "slot"=>identity.slot,"raw"=>identity.name.raw(),"key"=>ordinal_key(&identity.name),
                    "job"=>identity.birth_career.job(),"branch"=>identity.birth_career.branch(),
                    "birth"=>prepared.birth_bytes(),"live"=>prepared.live_bytes(),
                    "entry_rev"=>entry.revision(),"entry_payload"=>entry.bytes(),
                }
            ).map_err(|err| match err {
                mysql::Error::MySqlError(e) if e.code==1062 => E::AlreadyExists,
                _=>E::Unavailable,
            })?;
            if tx.affected_rows()!=1 { return Err(E::InvalidRecord); }
            tx.exec_drop(
                "UPDATE pinned_skill_accounts SET roster_revision=? WHERE realm_id=? AND owner_id=? AND roster_revision=? AND cera_amount=? AND wallet_revision=?",
                (allocation.proposed_account_revision(),self.realm().get(),caller.get(),before.roster_revision,wallet.amount(),wallet.revision())
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows()!=1 { return Err(E::InvalidRecord); }
            tx.exec_drop(
                "UPDATE pinned_skill_realms SET next_id=?,world_revision=? WHERE realm_id=? AND next_id=? AND world_revision=? AND content_stage=? AND stage_revision=?",
                (allocation.proposed_next_id(),allocation.proposed_world_revision(),self.realm().get(),current.next_id,current.revision,stage.stage.max_level(),stage.revision)
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows()!=1 { return Err(E::InvalidRecord); }
            let (stamp, locked) = self.lock_stage(tx, Some(caller), stage.stage)?;
            let readback = self.read_current(tx, caller, identity.id, stamp, &locked)?;
            let roster = locked.live_roster(self.realm(), caller)?;
            if stamp!=stage || readback.role()!=prepared.payload() || readback.bytes!=prepared.live_bytes()
                || readback.entry.role_record()!=&entry || readback.document!=document
                || readback.account.roster!=allocation.ordered_account_roster()
                || readback.account.wallet!=Some(wallet) || locked.next_id!=allocation.proposed_next_id()
                || readback.account.world_revision!=allocation.proposed_world_revision()
                || readback.account.roster_revision!=allocation.proposed_account_revision()
                || !current.caller_roles.iter().all(|(id, role)|locked.caller_roles.get(id)==Some(role))
                || !current.entry.as_ref().ok_or(E::EntryStateInvalid)?.same_account(locked.entry.as_ref().ok_or(E::EntryStateInvalid)?)
                || !current.entry.as_ref().ok_or(E::EntryStateInvalid)?.roles_preserved_in(locked.entry.as_ref().ok_or(E::EntryStateInvalid)?)
            { return Err(E::InvalidRecord); }
            let parts = project_native_creation5_parts(
                &candidate, wallet_facts(wallet), NativeCreation5ReceiptFacts {
                    scope: creation_scope(&readback.account), wallet: readback.account.wallet.map(wallet_facts),
                    role_identity: readback.role.identity(), role_revision: readback.role.revision(),
                    role_profile: readback.role.birth().profile(), role_items: readback.role.birth().items(),
                    roster_index: allocation.roster_index(), next_id: locked.next_id,
                    roster: &readback.account.roster, live_roster: &roster,
                }
            ).map_err(|_| E::Job9CreationProjection)?;
            Ok(MysqlPinnedJob9CreationOutcome::Committed(Box::new(MysqlPinnedJob9BirthReceipt { current: readback, roster, parts })))
        })
    }

    fn read_current(
        &self,
        tx: &mut Transaction<'_>,
        caller: AccountId,
        id: CharacterId,
        stage: StageStamp,
        state: &LockedRealm<CurrentJob9Payload>,
    ) -> Result<MysqlPinnedJob9CurrentRole, E> {
        let row = self.read_current_any(tx, caller, id, stage, state)?;
        let CurrentJob9Payload::Tutorial(role) = row.role else {
            return Err(E::StaleRole);
        };
        Ok(MysqlPinnedJob9CurrentRole {
            role: *role,
            account: row.account,
            entry: row.entry,
            stage: row.stage,
            document: row.document,
            bytes: row.bytes,
        })
    }

    fn read_current_any(
        &self,
        tx: &mut Transaction<'_>,
        caller: AccountId,
        id: CharacterId,
        stage: StageStamp,
        state: &LockedRealm<CurrentJob9Payload>,
    ) -> Result<Job9CurrentRow, E> {
        let row: SqlRole = tx
            .exec_first_opt(
                ONE_ROLE_LOCKED,
                (self.realm().get(), id.get(), caller.get()),
            )
            .map_err(|_| E::Unavailable)?
            .ok_or(E::RoleNotFound)?
            .map_err(|_| E::InvalidRecord)?;
        let bytes = row.10.clone().ok_or(E::InvalidRecord)?;
        let role = self.decode_role(row)?;
        if role.identity().owner != caller
            || role.identity().id != id
            || state.caller_roles.get(&id) != Some(&role)
        {
            return Err(E::InvalidRecord);
        }
        let account = state.observe(self.realm(), caller)?;
        if account.wallet.is_none() {
            return Err(E::UnknownWallet);
        }
        let entry = state
            .entry
            .as_ref()
            .ok_or(E::EntryStateInvalid)?
            .current(id)?;
        if matches!(&role, CurrentJob9Payload::Combat(p) if p.paid_entry_witness() != entry.role())
        {
            return Err(E::EntryStateInvalid);
        }
        if matches!(&role,CurrentJob9Payload::FullCombat(p) if p.paid_entry_witness()!=entry.role())
        {
            return Err(E::EntryStateInvalid);
        }
        if matches!(&role,CurrentJob9Payload::StoryClear(p) if p.prior_ready_witness().paid_entry_witness()!=entry.role())
        {
            return Err(E::EntryStateInvalid);
        }
        let document = self.present_document(tx, stage.stage)?;
        Ok(Job9CurrentRow {
            role,
            account,
            entry,
            stage,
            document,
            bytes,
        })
    }

    pub fn load_role(
        &self,
        caller: AccountId,
        id: CharacterId,
    ) -> Result<MysqlPinnedJob9CurrentRole, E> {
        self.base.transaction(|tx| {
            let (stage, state) = self.lock_stage(tx, Some(caller), self.requested())?;
            self.read_current(tx, caller, id, stage, &state)
        })
    }

    pub fn observe_tutorial_selection<'a>(
        &'a self,
        caller: AccountId,
        selected: &MysqlPinnedJob9CreationSelection<'a>,
        index: u16,
    ) -> Result<MysqlPinnedJob9TutorialSelection<'a>, E> {
        self.base.transaction(|tx| {
            let (stage, state, _) = self.check_creation(tx, caller, selected)?;
            let roster = state.live_roster(self.realm(), caller)?;
            let row = roster.rows.get(usize::from(index)).ok_or(E::RoleNotFound)?;
            let current = self.read_current(tx, caller, row.identity.id, stage, &state)?;
            Ok(MysqlPinnedJob9TutorialSelection {
                repository: self,
                current,
            })
        })
    }

    // The same actual role/world transaction is used for start, load and
    // observed death. No caller-supplied XP, no role clone replacement.
    fn commit_event(
        &self,
        anchor: &MysqlPinnedJob9CurrentRole,
        event: Event,
    ) -> Result<MysqlPinnedJob9TutorialEventReceipt, E> {
        let caller = anchor.account.owner;
        let selection = role_selection(&anchor.role);
        self.base.transaction(|tx|{
            let (stage,before)=self.lock_stage(tx,Some(caller),self.requested())?;
            let current=self.read_current(tx,caller,selection.character,stage,&before)?;
            if &current!=anchor { return Err(E::StaleRole); }
            let pending=self.codec.plan_event(&current.role,selection,event).map_err(E::Job9Transition)?;
            self.codec.revalidate_event(&current.role,selection,event,&pending).map_err(E::Job9Transition)?;
            if current.bytes!=pending.before_bytes(){return Err(E::InvalidRecord);}
            if let Some(progression)=pending.progression(){
                let allowed=ProgressionPolicy::new(stage.stage).plan_verified_amount(progression.before,progression.applied_character_exp).map_err(E::StagePolicy)?;
                if allowed.original!=progression || allowed.discarded_at_stage_cap!=0{return Err(E::StageInvalid);}
            }
            if !pending.changes_state(){
                if pending.after()!=&current.role||pending.after_bytes()!=current.bytes||pending.progression().is_some()||pending.completion().is_some(){
                    return Err(E::InvalidRecord);
                }
                return Ok(MysqlPinnedJob9TutorialEventReceipt{current,changed:false,progression:None,completion:None});
            }
            let world=before.revision.checked_add(1).ok_or(E::InvalidRecord)?;
            tx.exec_drop(
                "UPDATE pinned_skill_roles SET role_revision=?,live_payload=? WHERE realm_id=? AND owner_id=? AND role_id=? AND role_revision=? AND live_payload=?",
                (pending.after().revision(),pending.after_bytes(),self.realm().get(),caller.get(),selection.character.get(),selection.expected_role_revision,pending.before_bytes())
            ).map_err(|_|E::Unavailable)?;
            if tx.affected_rows()!=1{return Err(E::InvalidRecord);}
            tx.exec_drop(
                "UPDATE pinned_skill_realms SET world_revision=? WHERE realm_id=? AND world_revision=? AND next_id=? AND content_stage=? AND stage_revision=?",
                (world,self.realm().get(),before.revision,before.next_id,stage.stage.max_level(),stage.revision)
            ).map_err(|_|E::Unavailable)?;
            if tx.affected_rows()!=1{return Err(E::InvalidRecord);}
            let (stamp,after)=self.lock_stage(tx,Some(caller),stage.stage)?;
            let actual=self.read_current(tx,caller,selection.character,stamp,&after)?;
            let mut expected_account=current.account.clone();expected_account.world_revision=world;
            if stamp!=stage||actual.role()!=pending.after()||actual.bytes!=pending.after_bytes()
                || actual.account!=expected_account||actual.entry!=current.entry||actual.document!=current.document
                || before.next_id!=after.next_id||before.accounts!=after.accounts||before.entry!=after.entry
                || before.caller_roles.iter().any(|(id,role)|*id!=selection.character&&after.caller_roles.get(id)!=Some(role))
            {return Err(E::InvalidRecord);}
            Ok(MysqlPinnedJob9TutorialEventReceipt{current:actual,changed:true,progression:pending.progression(),completion:pending.completion()})
        })
    }

    /// Start only from the currently authorized isolated fixture role. No
    /// restart/session reissue is available from persisted partial data.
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
        if !std::ptr::eq(self, selected.repository) || selected.current.account.owner != caller {
            return Err(E::Job9WrongSession);
        }
        let scope = NativeJob9TutorialScope {
            realm: self.realm(),
            owner: caller,
            character: selected.current.role.identity().id,
            run,
        };
        let receipt = self.commit_event(&selected.current, Event::Start(scope))?;
        let session = SyntheticSqlJob9TutorialSession {
            repository: self,
            scope,
            current: receipt.current.clone(),
            outcome_unknown: false,
        };
        Ok((session, receipt))
    }

    fn advance_synthetic(
        &self,
        session: &mut SyntheticSqlJob9TutorialSession<'_>,
        event: Event,
    ) -> Result<MysqlPinnedJob9TutorialEventReceipt, E> {
        if !std::ptr::eq(self, session.repository) || session.outcome_unknown {
            return Err(E::Job9WrongSession);
        }
        let result = self.commit_event(&session.current, event);
        match result {
            Ok(receipt) => {
                session.current = receipt.current.clone();
                Ok(receipt)
            }
            Err(E::CommitOutcomeUnknown) => {
                session.outcome_unknown = true;
                Err(E::Job9OutcomeUnknown)
            }
            Err(error) => Err(error),
        }
    }

    /// Explicit trusted *fixture* observation only; not raw C37 or network dispatch.
    pub fn observe_synthetic_loaded(
        &self,
        session: &mut SyntheticSqlJob9TutorialSession<'_>,
        observation: TrustedJob9TutorialLoad,
    ) -> Result<MysqlPinnedJob9TutorialEventReceipt, E> {
        if observation.scope != session.scope {
            return Err(E::Job9WrongSession);
        }
        self.advance_synthetic(session, Event::Loaded(observation))
    }

    /// Explicit trusted *fixture* death fact, no raw C39, damage calculation
    /// or externally supplied XP. This adapter has no production combat authority.
    pub fn observe_synthetic_death(
        &self,
        session: &mut SyntheticSqlJob9TutorialSession<'_>,
        observation: TrustedJob9TutorialDeath,
    ) -> Result<MysqlPinnedJob9TutorialEventReceipt, E> {
        if observation.scope != session.scope {
            return Err(E::Job9WrongSession);
        }
        self.advance_synthetic(session, Event::Death(observation))
    }

    /// Complete source route already has 1248 XP. Actual current reread and
    /// pure zero-delta C475 plan only, no SQL write or return/ACK.
    pub fn observe_c475_after_complete(
        &self,
        session: &SyntheticSqlJob9TutorialSession<'_>,
    ) -> Result<LevelProgressionPlan, E> {
        if !std::ptr::eq(self, session.repository) || session.outcome_unknown {
            return Err(E::Job9WrongSession);
        }
        self.base.transaction(|tx| {
            let (stage, state) =
                self.lock_stage(tx, Some(session.scope.owner), self.requested())?;
            let current = self.read_current(
                tx,
                session.scope.owner,
                session.scope.character,
                stage,
                &state,
            )?;
            if current != session.current {
                return Err(E::StaleRole);
            }
            self.codec
                .plan_c475_after_complete(
                    &current.role,
                    role_selection(&current.role),
                    session.scope,
                    session.local_revision(),
                )
                .map_err(E::Job9Transition)
        })
    }
}
