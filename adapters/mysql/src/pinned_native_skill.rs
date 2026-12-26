//! Independent schema9 / explicit fresh schema10 and schema11 pinned-profile fixtures, not a legacy or real-account service.
use crate::pinned_native_creation5::TrustedMysqlNativeCreation5Selection;
use dof100_domain::{
    AccountId, CharacterId, NativeBirthCareer, NativeRealmKey, NativeRosterAccount,
    content_stage::{ContentStage, ContentStageError},
    native_birth_item_ledger::{BirthEquipmentInstance, BirthEquipmentPosition},
    native_encoded_name::{
        NativeEncodedNameError, NativeEncodedRoleName, VerifiedNativeNameProfile,
    },
    native_level_progression::OriginalLevelXp,
    native_pinned_birth_candidate::{
        NativePinnedBirthCandidate, NativePinnedBirthCandidateError,
        plan_native_pinned_birth_candidate,
    },
    native_pinned_roster::{
        NativePinnedRosterCompleteness, NativePinnedRosterError, NativePinnedRosterMember,
        NativePinnedRosterObservation, NativePinnedRosterRequest, NativePinnedRosterView,
    },
    native_skill179::{Skill179Plan, Skill179Request, Skill179Scene},
    native_starter_move::{StarterMoveReceipt, StarterMoveRequest},
    native_tutorial::{
        NativeTutorialRun, PendingTutorialCompletion, TutorialError, TutorialReturn, TutorialRoute,
        TutorialScope,
    },
};
use dof100_storage::{
    native_live_roster::{NativeLiveRosterRow, NativeLiveRosterSnapshot},
    native_pinned_birth_codec::{
        NativePinnedBirthCodec, NativePinnedBirthCodecError, ValidatedNativePinnedBirthPayload,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
    native_pinned_skill_codec::{
        NativePinnedSkillCodec, NativePinnedSkillCodecError, NativePinnedSkillTransitionError,
        PendingNativePinnedSkillStarterMove, PendingNativePinnedSkillTutorial,
        ValidatedNativePinnedSkillPayload,
    },
    native_shared_document::{NativeSharedDocumentError, NativeSharedDocumentRevision},
};
use mysql::{
    Conn, IsolationLevel, LocalInfileHandler, Opts, OptsBuilder, Transaction, TxOpts, params,
    prelude::Queryable,
};
use std::{
    collections::BTreeMap,
    fs, io,
    num::NonZeroU64,
    os::unix::fs::{FileTypeExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

const DB: &str = "dof100_rust_pinned_skill_test";
const USER: &str = "dof100_rust_pinned_skill_test";
const AUTH_USER: &str = "dof100_rust_pinned_skill_test@localhost";
const SCHEMA_VERSION: u32 = 9;
const PINNED_NAME_MODE: u8 = 5;
const SHARED_DB: &str = "dof100_rust_pinned_shared_test";
const SHARED_USER: &str = "dof100_rust_pinned_shared_test";
const SHARED_AUTH_USER: &str = "dof100_rust_pinned_shared_test@localhost";
const SHARED_SCHEMA_VERSION: u32 = 10;
const SHARED_NAME_MODE: u8 = 6;
const ENTRY_DB: &str = "dof100_rust_pinned_entry_test";
const ENTRY_USER: &str = "dof100_rust_pinned_entry_test";
const ENTRY_AUTH_USER: &str = "dof100_rust_pinned_entry_test@localhost";
const ENTRY_SCHEMA_VERSION: u32 = 11;
const ENTRY_NAME_MODE: u8 = 7;
const STAGE_DB: &str = "dof100_rust_pinned_stage_test";
const STAGE_USER: &str = "dof100_rust_pinned_stage_test";
const STAGE_AUTH_USER: &str = "dof100_rust_pinned_stage_test@localhost";
const STAGE_SCHEMA_VERSION: u32 = 12;
const STAGE_NAME_MODE: u8 = 8;
const QUEST_DB: &str = "dof100_rust_pinned_quest_test";
const QUEST_USER: &str = "dof100_rust_pinned_quest_test";
const QUEST_AUTH_USER: &str = "dof100_rust_pinned_quest_test@localhost";
const QUEST_SCHEMA_VERSION: u32 = 13;
const QUEST_NAME_MODE: u8 = 9;
const STORY_ENTRY_DB: &str = "dof100_rust_pinned_story_entry_test";
const STORY_ENTRY_USER: &str = "dof100_rust_story_entry_test";
const STORY_ENTRY_AUTH_USER: &str = "dof100_rust_story_entry_test@localhost";
const STORY_ENTRY_SCHEMA_VERSION: u32 = 14;
const STORY_ENTRY_NAME_MODE: u8 = 10;
const MATERIAL_DB: &str = "dof100_rust_pinned_material_test";
const MATERIAL_USER: &str = "dof100_rust_material_test";
const MATERIAL_AUTH_USER: &str = "dof100_rust_material_test@localhost";
const MATERIAL_SCHEMA_VERSION: u32 = 15;
const MATERIAL_NAME_MODE: u8 = 11;
const DISASSEMBLY_DB: &str = "dof100_rust_pinned_disassembly_test";
const DISASSEMBLY_USER: &str = "dof100_rust_disasm_test";
const DISASSEMBLY_AUTH_USER: &str = "dof100_rust_disasm_test@localhost";
const DISASSEMBLY_SCHEMA_VERSION: u32 = 16;
const DISASSEMBLY_NAME_MODE: u8 = 12;
const COMBAT_DB: &str = "dof100_rust_pinned_combat_test";
const COMBAT_USER: &str = "dof100_rust_combat_test";
const COMBAT_AUTH_USER: &str = "dof100_rust_combat_test@localhost";
const COMBAT_SCHEMA_VERSION: u32 = 17;
const COMBAT_NAME_MODE: u8 = 13;
const SERIA_MATERIAL_DB: &str = "dof100_rust_pinned_seria_mat_test";
const SERIA_MATERIAL_USER: &str = "dof100_rust_seria_mat_test";
const SERIA_MATERIAL_AUTH_USER: &str = "dof100_rust_seria_mat_test@localhost";
const SERIA_MATERIAL_SCHEMA_VERSION: u32 = 18;
const SERIA_MATERIAL_NAME_MODE: u8 = 14;
const FULL_COMBAT_DB: &str = "dof100_rust_pinned_full_combat_test";
const FULL_COMBAT_USER: &str = "dof100_rust_full_combat_test";
const FULL_COMBAT_AUTH_USER: &str = "dof100_rust_full_combat_test@localhost";
const FULL_COMBAT_SCHEMA_VERSION: u32 = 19;
const FULL_COMBAT_NAME_MODE: u8 = 15;
const STORY_CLEAR_DB: &str = "dof100_rust_pinned_story_clear_test";
const STORY_CLEAR_USER: &str = "dof100_rust_story_clear_test";
const STORY_CLEAR_AUTH_USER: &str = "dof100_rust_story_clear_test@localhost";
const STORY_CLEAR_SCHEMA_VERSION: u32 = 20;
const STORY_CLEAR_NAME_MODE: u8 = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum PinnedSkillNamespace {
    Skill9,
    Shared10,
    Entry11,
    Stage12,
    Quest13,
    StoryEntry14,
    Material15,
    Disassembly16,
    Combat17,
    SeriaMaterial18,
    FullCombat19,
    StoryClear20,
}
impl PinnedSkillNamespace {
    fn db(self) -> &'static str {
        match self {
            Self::Skill9 => DB,
            Self::Shared10 => SHARED_DB,
            Self::Entry11 => ENTRY_DB,
            Self::Stage12 => STAGE_DB,
            Self::Quest13 => QUEST_DB,
            Self::StoryEntry14 => STORY_ENTRY_DB,
            Self::Material15 => MATERIAL_DB,
            Self::Disassembly16 => DISASSEMBLY_DB,
            Self::Combat17 => COMBAT_DB,
            Self::SeriaMaterial18 => SERIA_MATERIAL_DB,
            Self::FullCombat19 => FULL_COMBAT_DB,
            Self::StoryClear20 => STORY_CLEAR_DB,
        }
    }
    fn user(self) -> &'static str {
        match self {
            Self::Skill9 => USER,
            Self::Shared10 => SHARED_USER,
            Self::Entry11 => ENTRY_USER,
            Self::Stage12 => STAGE_USER,
            Self::Quest13 => QUEST_USER,
            Self::StoryEntry14 => STORY_ENTRY_USER,
            Self::Material15 => MATERIAL_USER,
            Self::Disassembly16 => DISASSEMBLY_USER,
            Self::Combat17 => COMBAT_USER,
            Self::SeriaMaterial18 => SERIA_MATERIAL_USER,
            Self::FullCombat19 => FULL_COMBAT_USER,
            Self::StoryClear20 => STORY_CLEAR_USER,
        }
    }
    fn auth_user(self) -> &'static str {
        match self {
            Self::Skill9 => AUTH_USER,
            Self::Shared10 => SHARED_AUTH_USER,
            Self::Entry11 => ENTRY_AUTH_USER,
            Self::Stage12 => STAGE_AUTH_USER,
            Self::Quest13 => QUEST_AUTH_USER,
            Self::StoryEntry14 => STORY_ENTRY_AUTH_USER,
            Self::Material15 => MATERIAL_AUTH_USER,
            Self::Disassembly16 => DISASSEMBLY_AUTH_USER,
            Self::Combat17 => COMBAT_AUTH_USER,
            Self::SeriaMaterial18 => SERIA_MATERIAL_AUTH_USER,
            Self::FullCombat19 => FULL_COMBAT_AUTH_USER,
            Self::StoryClear20 => STORY_CLEAR_AUTH_USER,
        }
    }
    fn schema_version(self) -> u32 {
        match self {
            Self::Skill9 => SCHEMA_VERSION,
            Self::Shared10 => SHARED_SCHEMA_VERSION,
            Self::Entry11 => ENTRY_SCHEMA_VERSION,
            Self::Stage12 => STAGE_SCHEMA_VERSION,
            Self::Quest13 => QUEST_SCHEMA_VERSION,
            Self::StoryEntry14 => STORY_ENTRY_SCHEMA_VERSION,
            Self::Material15 => MATERIAL_SCHEMA_VERSION,
            Self::Disassembly16 => DISASSEMBLY_SCHEMA_VERSION,
            Self::Combat17 => COMBAT_SCHEMA_VERSION,
            Self::SeriaMaterial18 => SERIA_MATERIAL_SCHEMA_VERSION,
            Self::FullCombat19 => FULL_COMBAT_SCHEMA_VERSION,
            Self::StoryClear20 => STORY_CLEAR_SCHEMA_VERSION,
        }
    }
    fn has_shared_document(self) -> bool {
        self != Self::Skill9
    }
    fn has_entry_state(self) -> bool {
        matches!(
            self,
            Self::Entry11
                | Self::Stage12
                | Self::Quest13
                | Self::StoryEntry14
                | Self::Material15
                | Self::Disassembly16
                | Self::Combat17
                | Self::SeriaMaterial18
                | Self::FullCombat19
                | Self::StoryClear20
        )
    }
    fn name_mode(self) -> u8 {
        match self {
            Self::Skill9 => PINNED_NAME_MODE,
            Self::Shared10 => SHARED_NAME_MODE,
            Self::Entry11 => ENTRY_NAME_MODE,
            Self::Stage12 => STAGE_NAME_MODE,
            Self::Quest13 => QUEST_NAME_MODE,
            Self::StoryEntry14 => STORY_ENTRY_NAME_MODE,
            Self::Material15 => MATERIAL_NAME_MODE,
            Self::Disassembly16 => DISASSEMBLY_NAME_MODE,
            Self::Combat17 => COMBAT_NAME_MODE,
            Self::SeriaMaterial18 => SERIA_MATERIAL_NAME_MODE,
            Self::FullCombat19 => FULL_COMBAT_NAME_MODE,
            Self::StoryClear20 => STORY_CLEAR_NAME_MODE,
        }
    }
}
#[path = "pinned_native_shared_document.rs"]
mod shared_document;
use shared_document::SharedDocumentSnapshot;
pub use shared_document::{MysqlPinnedSharedDocumentObservation, MysqlPinnedSharedDocumentReceipt};

#[path = "pinned_native_entry_state.rs"]
mod entry_state;
use entry_state::{AdminEntryState, EntryRows, LockedEntryState};
pub use entry_state::{
    MysqlPinnedCurrentEntryState, MysqlPinnedEntryPhaseAdmission, MysqlPinnedPreparedEntrySubset,
    MysqlPinnedPreparedEntrySubsetError,
};

#[path = "pinned_native_job9_stage.rs"]
mod job9_stage;
pub use job9_stage::MysqlC31PreparedContinuation;
pub use job9_stage::{
    MysqlPinnedJob9BirthReceipt, MysqlPinnedJob9CreationOutcome, MysqlPinnedJob9CreationSelection,
    MysqlPinnedJob9CurrentRole, MysqlPinnedJob9DisassemblyRepository,
    MysqlPinnedJob9FirstWearReceipt, MysqlPinnedJob9FirstXpReceipt,
    MysqlPinnedJob9QuestCurrentRole, MysqlPinnedJob9QuestOutcome, MysqlPinnedJob9QuestReceipt,
    MysqlPinnedJob9QuestRepository, MysqlPinnedJob9QuestSelection, MysqlPinnedJob9RoomObservation,
    MysqlPinnedJob9StageRepository, MysqlPinnedJob9TutorialEventReceipt,
    MysqlPinnedJob9TutorialSelection, MysqlPinnedMaterialObservation, MysqlPinnedStageObservation,
    MysqlPinnedStageUpgradeReceipt, MysqlPinnedStarterMaterialCurrent,
    SyntheticMysqlPinnedCombatConfig, SyntheticMysqlPinnedDisassemblyConfig,
    SyntheticMysqlPinnedMaterialConfig, SyntheticMysqlPinnedQuestConfig,
    SyntheticMysqlPinnedStageConfig, SyntheticMysqlPinnedStoryEntryConfig,
    SyntheticSqlJob9FirstCombatHostObservation, SyntheticSqlJob9RoomHostObservation,
    SyntheticSqlJob9StoryRoomSession, SyntheticSqlJob9TutorialSession,
    SyntheticSqlStarterSelection,
};
pub use job9_stage::{
    MysqlPinnedJob9FullCombatCurrentRole, SyntheticMysqlPinnedFullCombatConfig,
    SyntheticSqlJob9FullCombatSession,
};
pub use job9_stage::{
    MysqlPinnedJob9SeriaMaterialRepository, SyntheticMysqlPinnedSeriaMaterialConfig,
    TrustedSyntheticSeriaMaterialExchange,
};
pub use job9_stage::{
    MysqlPinnedStoryClearCommitted, MysqlPinnedStoryClearCurrentRole,
    MysqlPinnedStoryClearObservation, SyntheticMysqlPinnedStoryClearConfig,
};

const SOCKET_PREFIX: &str = "dof100-rust-mysql-";
type SqlRole = (
    u64,
    u64,
    u64,
    u8,
    Vec<u8>,
    Vec<u8>,
    u8,
    u8,
    u64,
    Option<Vec<u8>>,
    Option<Vec<u8>>,
);
type SqlAccount = (u64, u64, Option<i32>, Option<u64>);
const ALL_ROLES: &str = "SELECT realm_id,role_id,owner_id,slot,raw_name,name_key,job,branch,role_revision,CASE WHEN OCTET_LENGTH(birth_payload) BETWEEN 1 AND 65535 THEN birth_payload ELSE NULL END,CASE WHEN OCTET_LENGTH(live_payload) BETWEEN 1 AND 131072 THEN live_payload ELSE NULL END FROM pinned_skill_roles WHERE realm_id=? ORDER BY role_id";
const ONE_ROLE: &str = "SELECT realm_id,role_id,owner_id,slot,raw_name,name_key,job,branch,role_revision,CASE WHEN OCTET_LENGTH(birth_payload) BETWEEN 1 AND 65535 THEN birth_payload ELSE NULL END,CASE WHEN OCTET_LENGTH(live_payload) BETWEEN 1 AND 131072 THEN live_payload ELSE NULL END FROM pinned_skill_roles WHERE realm_id=? AND role_id=? AND owner_id=?";
const ONE_ROLE_LOCKED: &str = "SELECT realm_id,role_id,owner_id,slot,raw_name,name_key,job,branch,role_revision,CASE WHEN OCTET_LENGTH(birth_payload) BETWEEN 1 AND 65535 THEN birth_payload ELSE NULL END,CASE WHEN OCTET_LENGTH(live_payload) BETWEEN 1 AND 131072 THEN live_payload ELSE NULL END FROM pinned_skill_roles WHERE realm_id=? AND role_id=? AND owner_id=? FOR UPDATE";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MysqlPinnedSkillError {
    Unavailable,
    WrongRealm,
    Profile(NativeEncodedNameError),
    ProfileMismatch,
    UnknownAccount,
    UnknownWallet,
    WalletMismatch,
    Candidate(NativePinnedBirthCandidateError),
    Roster(NativePinnedRosterError),
    BirthCodec(NativePinnedBirthCodecError),
    LiveCodec(NativePinnedSkillCodecError),
    Transition(NativePinnedSkillTransitionError),
    Tutorial(TutorialError),
    WrongRepository,
    NotSettled,
    WrongTutorialReceipt,
    WrongTown,
    MissingReturn,
    StaleRole,
    InvalidRecord,
    AlreadyExists,
    RoleNotFound,
    CommitOutcomeUnknown,
    SharedDocument(NativeSharedDocumentError),
    SharedDocumentWrongNamespace,
    SharedDocumentUninitialized,
    SharedDocumentMissing,
    SharedDocumentInvalidState,
    SharedDocumentStale,
    EntryStateInvalid,
    EntryStateUnsupported,
    EntryStateWrongNamespace,
    EntryStateClock,
    StageMismatch,
    StageInvalid,
    StagePolicy(ContentStageError),
    StageUnsupportedScope,
    Job9Codec(
        dof100_storage::native_pinned_job9_tutorial_codec::NativePinnedJob9TutorialCodecError,
    ),
    Job9Transition(
        dof100_storage::native_pinned_job9_tutorial_codec::NativePinnedJob9TutorialTransitionError,
    ),
    Job9WrongSession,
    Job9OutcomeUnknown,
    Job9CreationProjection,
    Job9QuestCodec(dof100_storage::native_pinned_job9_quest_codec::NativePinnedJob9QuestCodecError),
    Job9FirstCombat(
        dof100_storage::native_pinned_job9_first_combat_codec::NativePinnedJob9FirstCombatError,
    ),
    Job9GroundRoll(dof100_domain::native_dgn3_ground_roll::NativeDgn3GroundError),
    Job9GroundLedger(dof100_domain::native_dgn3_ground_ledger::NativeDgn3GroundLedgerError),
    Job9FullCombat(
        dof100_storage::native_pinned_job9_story_combat_codec::NativePinnedJob9StoryCombatError,
    ),
    Job9StoryClear(
        dof100_storage::native_pinned_job9_story_clear_codec::NativePinnedJob9StoryClearError,
    ),
    Job9StoryRoomPlan(
        dof100_server::native_job9_story_room_session_plan::NativeJob9StoryRoomPlanError,
    ),
    Job9StoryEntryCodec(
        dof100_storage::native_pinned_job9_story_entry_codec::NativePinnedJob9StoryEntryError,
    ),
}

pub struct SyntheticMysqlPinnedSkillConfig {
    namespace: PinnedSkillNamespace,
    socket_dir: PathBuf,
    opts: Opts,
    generation: NonZeroU64,
    marker: [u8; 16],
    realm: NativeRealmKey,
    profile: VerifiedNativeNameProfile,
    requested_stage: Option<ContentStage>,
}
impl SyntheticMysqlPinnedSkillConfig {
    /// No host/port, arbitrary database, SQL or authentication input beyond
    /// the disposable fixture's password and independent marker.
    pub fn new(
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
        realm: NativeRealmKey,
        profile_id: &str,
    ) -> Result<Self, MysqlPinnedSkillError> {
        Self::new_in_namespace(
            PinnedSkillNamespace::Skill9,
            socket_dir,
            password,
            generation,
            marker,
            realm,
            profile_id,
        )
    }

    fn new_in_namespace(
        namespace: PinnedSkillNamespace,
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
        realm: NativeRealmKey,
        profile_id: &str,
    ) -> Result<Self, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        if password.is_empty() || password.len() > 256 || marker == [0; 16] {
            return Err(E::Unavailable);
        }
        let profile = VerifiedNativeNameProfile::require(profile_id).map_err(E::Profile)?;
        let socket = verified_socket(socket_dir)?;
        let opts = OptsBuilder::new()
            .socket(Some(socket.to_str().ok_or(E::Unavailable)?))
            .prefer_socket(false)
            .db_name(Some(namespace.db()))
            .user(Some(namespace.user()))
            .pass(Some(password))
            .read_timeout(Some(Duration::from_secs(5)))
            .write_timeout(Some(Duration::from_secs(5)))
            .local_infile_handler(Some(LocalInfileHandler::new(|_, _| {
                Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "LOCAL INFILE disabled",
                ))
            })))
            .into();
        Ok(Self {
            namespace,
            socket_dir: socket_dir.to_owned(),
            opts,
            generation,
            marker,
            realm,
            profile,
            requested_stage: None,
        })
    }
}
/// Only explicitly provisioned fresh schema10. No arbitrary DSN, namespace,
/// old database, automatic migration or legacy import.
pub struct SyntheticMysqlPinnedSharedConfig {
    inner: SyntheticMysqlPinnedSkillConfig,
}
impl SyntheticMysqlPinnedSharedConfig {
    pub fn new(
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
        realm: NativeRealmKey,
        profile_id: &str,
    ) -> Result<Self, MysqlPinnedSkillError> {
        Ok(Self {
            inner: SyntheticMysqlPinnedSkillConfig::new_in_namespace(
                PinnedSkillNamespace::Shared10,
                socket_dir,
                password,
                generation,
                marker,
                realm,
                profile_id,
            )?,
        })
    }
}

/// Fresh schema11 only, with explicit current entry state authority.
pub struct SyntheticMysqlPinnedEntryConfig {
    inner: SyntheticMysqlPinnedSkillConfig,
}
impl SyntheticMysqlPinnedEntryConfig {
    pub fn new(
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
        realm: NativeRealmKey,
        profile_id: &str,
    ) -> Result<Self, MysqlPinnedSkillError> {
        Ok(Self {
            inner: SyntheticMysqlPinnedSkillConfig::new_in_namespace(
                PinnedSkillNamespace::Entry11,
                socket_dir,
                password,
                generation,
                marker,
                realm,
                profile_id,
            )?,
        })
    }
}

fn verified_socket(dir: &Path) -> Result<PathBuf, MysqlPinnedSkillError> {
    use MysqlPinnedSkillError as E;
    if !dir.is_absolute()
        || !dir
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with(SOCKET_PREFIX) && n.len() > SOCKET_PREFIX.len())
        || dir.canonicalize().map_err(|_| E::Unavailable)? != dir
    {
        return Err(E::Unavailable);
    }
    let meta = fs::symlink_metadata(dir).map_err(|_| E::Unavailable)?;
    if !meta.is_dir() || meta.permissions().mode() & 0o022 != 0 {
        return Err(E::Unavailable);
    }
    let socket = dir.join("mysql.sock");
    if !fs::symlink_metadata(&socket)
        .map_err(|_| E::Unavailable)?
        .file_type()
        .is_socket()
    {
        return Err(E::Unavailable);
    }
    Ok(socket)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MysqlPinnedSkillWalletObservation {
    profile: VerifiedNativeNameProfile,
    realm: NativeRealmKey,
    owner: AccountId,
    amount: i32,
    revision: u64,
}
impl MysqlPinnedSkillWalletObservation {
    pub fn profile(self) -> VerifiedNativeNameProfile {
        self.profile
    }
    pub fn amount(self) -> i32 {
        self.amount
    }
    pub fn revision(self) -> u64 {
        self.revision
    }
    pub fn realm(self) -> NativeRealmKey {
        self.realm
    }
    pub fn owner(self) -> AccountId {
        self.owner
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MysqlPinnedSkillAccountObservation {
    pub profile: VerifiedNativeNameProfile,
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub world_revision: u64,
    pub roster_revision: u64,
    pub wallet: Option<MysqlPinnedSkillWalletObservation>,
    pub roster: Vec<NativePinnedRosterMember>,
}

/// The SQL payload has been read from the scoped row within the transaction;
/// only a successful actual COMMIT returns this receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MysqlPinnedSkillBirthReceipt {
    role: ValidatedNativePinnedSkillPayload,
    entry: Option<MysqlPinnedCurrentEntryState>,
    live_roster: NativeLiveRosterSnapshot,
    account: MysqlPinnedSkillAccountObservation,
    roster_index: u16,
    next_id: u32,
}
impl MysqlPinnedSkillBirthReceipt {
    /// Actual current entry fields from same creation readback in schema11 only.
    pub fn entry_state(&self) -> Option<&MysqlPinnedCurrentEntryState> {
        self.entry.as_ref()
    }
    /// Complete current owner roster read in the same actual creation transaction.
    pub fn live_roster(&self) -> &NativeLiveRosterSnapshot {
        &self.live_roster
    }
    pub fn role(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.role
    }
    pub fn account(&self) -> &MysqlPinnedSkillAccountObservation {
        &self.account
    }
    pub fn roster_index(&self) -> u16 {
        self.roster_index
    }
    pub fn next_id(&self) -> u32 {
        self.next_id
    }
}

/// Only returned after the actual role and realm revision updates commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MysqlPinnedSkillMoveReceipt {
    role: ValidatedNativePinnedSkillPayload,
    account: MysqlPinnedSkillAccountObservation,
    previous_role_revision: u64,
    movement: StarterMoveReceipt,
}
impl MysqlPinnedSkillMoveReceipt {
    pub fn role(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.role
    }
    pub fn account(&self) -> &MysqlPinnedSkillAccountObservation {
        &self.account
    }
    pub fn previous_role_revision(&self) -> u64 {
        self.previous_role_revision
    }
    pub fn movement(&self) -> StarterMoveReceipt {
        self.movement
    }
}

/// A pure proposal from an actual observed SQL row, not a database mutation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MysqlPinnedSkillMoveProposal {
    pending: PendingNativePinnedSkillStarterMove,
    account: MysqlPinnedSkillAccountObservation,
}
impl MysqlPinnedSkillMoveProposal {
    pub fn pending(&self) -> &PendingNativePinnedSkillStarterMove {
        &self.pending
    }
    pub fn account(&self) -> &MysqlPinnedSkillAccountObservation {
        &self.account
    }
}

/// Selected ordinary tutorial role and trusted host-allocated run ID.
/// Role revision and the local run observation revision are independent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MysqlPinnedSkillTutorialStart {
    pub realm: NativeRealmKey,
    pub profile_id: String,
    pub character: CharacterId,
    pub expected_role_revision: u64,
    pub run: NonZeroU64,
    pub dungeon: u32,
}

/// Bound to an actual SQL observation and this repository instance.
/// Only the trusted host can feed verified original room/combat observations;
/// neither native client packets nor an arbitrary flag constitute this proof.
pub struct MysqlPinnedSkillTutorialSession<'a> {
    repository: &'a MysqlPinnedSkillRepository,
    selection: NativePinnedLiveSelection,
    account: MysqlPinnedSkillAccountObservation,
    before: ValidatedNativePinnedSkillPayload,
    before_bytes: Vec<u8>,
    token: Arc<()>,
    origin: TutorialScope,
    run: NativeTutorialRun,
    settled: Option<PendingTutorialCompletion>,
    returned: Option<SkillReturnAnchor>,
}
impl MysqlPinnedSkillTutorialSession<'_> {
    pub fn scope(&self) -> TutorialScope {
        self.run.scope()
    }
    pub fn route(&self) -> &'static TutorialRoute {
        self.run.route()
    }

    pub fn observe_loaded(
        &mut self,
        scope: TutorialScope,
        map: u32,
        x: u8,
        y: u8,
    ) -> Result<(), MysqlPinnedSkillError> {
        self.run
            .observe_loaded(scope, map, x, y)
            .map_err(MysqlPinnedSkillError::Tutorial)
    }

    /// Independent trusted combat observation, not a raw death/leave packet.
    /// This prepares a sealed run candidate, not a persistent write.
    pub fn observe_settlement(
        &mut self,
        scope: TutorialScope,
        map: u32,
        defeated: &[u16],
    ) -> Result<(), MysqlPinnedSkillError> {
        let candidate = self
            .run
            .observe_settlement(scope, map, defeated)
            .map_err(MysqlPinnedSkillError::Tutorial)?;
        self.settled = Some(candidate);
        Ok(())
    }
}

/// Actual successful SQL commit; session binding is not transferable to
/// another run/repository. No original return packet or XP/reward is issued.
pub struct MysqlPinnedSkillTutorialReceipt<'a> {
    repository: &'a MysqlPinnedSkillRepository,
    token: Arc<()>,
    candidate: PendingTutorialCompletion,
    settled_scope: TutorialScope,
    pending: PendingNativePinnedSkillTutorial,
    role: ValidatedNativePinnedSkillPayload,
    account: MysqlPinnedSkillAccountObservation,
    previous_role_revision: u64,
}
impl MysqlPinnedSkillTutorialReceipt<'_> {
    pub fn role(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.role
    }
    pub fn account(&self) -> &MysqlPinnedSkillAccountObservation {
        &self.account
    }
    pub fn previous_role_revision(&self) -> u64 {
        self.previous_role_revision
    }

    pub fn belongs_to(&self, session: &MysqlPinnedSkillTutorialSession<'_>) -> bool {
        std::ptr::eq(self.repository, session.repository)
            && Arc::ptr_eq(&self.token, &session.token)
            && session.settled == Some(self.candidate)
            && session.scope() == self.settled_scope
            && session.before.revision() == self.previous_role_revision
            && session.before.identity() == self.role.identity()
            && self.role.tutorial_finished()
    }
}

/// Actual committed fixed Lv2 transition. No network return is implied.
pub struct MysqlPinnedSkillLevel2Receipt<'a> {
    repository: &'a MysqlPinnedSkillRepository,
    token: Arc<()>,
    candidate: PendingTutorialCompletion,
    settled_scope: TutorialScope,
    after_bytes: Vec<u8>,
    role: ValidatedNativePinnedSkillPayload,
    account: MysqlPinnedSkillAccountObservation,
    previous_role_revision: u64,
}
impl MysqlPinnedSkillLevel2Receipt<'_> {
    pub fn role(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.role
    }
    pub fn account(&self) -> &MysqlPinnedSkillAccountObservation {
        &self.account
    }
    pub fn previous_role_revision(&self) -> u64 {
        self.previous_role_revision
    }
}

/// Independent trusted host observation after return planning, not a
/// packet-provided location or proof manufactured from the return plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SyntheticSqlPinnedTownObservation {
    pub realm: NativeRealmKey,
    pub profile_id: &'static str,
    pub owner: AccountId,
    pub character: CharacterId,
    pub role_revision: u64,
    pub town: u16,
    pub area: u8,
    pub x: u16,
    pub y: u16,
    pub direction: u8,
}

impl SyntheticSqlPinnedTownObservation {
    fn is_supported(self) -> bool {
        (self.town, self.area, self.x, self.y, self.direction) == (38, 0, 1677, 222, 5)
    }
}

struct SkillReturnAnchor {
    role: ValidatedNativePinnedSkillPayload,
    account: MysqlPinnedSkillAccountObservation,
    bytes: Vec<u8>,
}

pub struct MysqlPinnedSkill179Selection<'a> {
    repository: &'a MysqlPinnedSkillRepository,
    token: Arc<()>,
    town: SyntheticSqlPinnedTownObservation,
    before: ValidatedNativePinnedSkillPayload,
    account: MysqlPinnedSkillAccountObservation,
    before_bytes: Vec<u8>,
}
impl MysqlPinnedSkill179Selection<'_> {
    pub fn role(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.before
    }
}

/// Actual SQL-only commit receipt, never a native network ACK.
pub struct MysqlPinnedSkill179Receipt {
    role: ValidatedNativePinnedSkillPayload,
    account: MysqlPinnedSkillAccountObservation,
    change: Skill179Plan,
}
impl MysqlPinnedSkill179Receipt {
    pub fn role(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.role
    }
    pub fn account(&self) -> &MysqlPinnedSkillAccountObservation {
        &self.account
    }
    pub fn change(&self) -> Skill179Plan {
        self.change
    }
}

trait CurrentPinnedRole {
    fn identity(&self) -> &NativePinnedRosterMember;
    fn birth(&self) -> &ValidatedNativePinnedBirthPayload;
    fn revision(&self) -> u64;
    fn current_worn_rows(&self) -> Result<Vec<(u8, u32)>, MysqlPinnedSkillError>;
    fn live_progression(&self) -> OriginalLevelXp;
    fn paid_story_entry(&self) -> Option<(dof100_domain::FatigueDay, NonZeroU64)> {
        None
    }
}
impl CurrentPinnedRole for ValidatedNativePinnedSkillPayload {
    fn identity(&self) -> &NativePinnedRosterMember {
        self.identity()
    }
    fn birth(&self) -> &ValidatedNativePinnedBirthPayload {
        self.birth()
    }
    fn revision(&self) -> u64 {
        self.revision()
    }
    fn current_worn_rows(&self) -> Result<Vec<(u8, u32)>, MysqlPinnedSkillError> {
        starter_worn_rows(self.live_starter().instances())
    }
    fn live_progression(&self) -> OriginalLevelXp {
        self.live_progression()
    }
}

fn starter_worn_rows(
    instances: &[BirthEquipmentInstance],
) -> Result<Vec<(u8, u32)>, MysqlPinnedSkillError> {
    let mut worn = Vec::new();
    for instance in instances {
        match instance.position {
            BirthEquipmentPosition::Worn(slot) => worn.push((
                slot.actor_slot(),
                u32::try_from(instance.item.get())
                    .map_err(|_| MysqlPinnedSkillError::InvalidRecord)?,
            )),
            BirthEquipmentPosition::Bag(_) => {}
            BirthEquipmentPosition::WornTitle => return Err(MysqlPinnedSkillError::InvalidRecord),
        }
    }
    Ok(worn)
}

struct LockedRealm<R = ValidatedNativePinnedSkillPayload> {
    view: NativePinnedRosterView,
    // Only this caller's full validated current rows; no unrelated role data
    // can escape through the projection.
    caller_roles: BTreeMap<CharacterId, R>,
    entry: Option<LockedEntryState>,
    admin_entry: Option<AdminEntryState>,
    revision: u64,
    next_id: u32,
    accounts: BTreeMap<AccountId, (u64, Option<MysqlPinnedSkillWalletObservation>)>,
}
impl<R: CurrentPinnedRole> LockedRealm<R> {
    fn observe(
        &self,
        realm: NativeRealmKey,
        owner: AccountId,
    ) -> Result<MysqlPinnedSkillAccountObservation, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        let (roster_revision, wallet) = self
            .accounts
            .get(&owner)
            .copied()
            .ok_or(E::UnknownAccount)?;
        let roster = self
            .view
            .observe_account_roster(realm, self.view.profile().id(), owner)
            .map_err(E::Roster)?;
        Ok(MysqlPinnedSkillAccountObservation {
            profile: self.view.profile(),
            realm,
            owner,
            world_revision: self.revision,
            roster_revision,
            wallet,
            roster,
        })
    }
    fn live_roster(
        &self,
        realm: NativeRealmKey,
        owner: AccountId,
    ) -> Result<NativeLiveRosterSnapshot, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        let account = self.observe(realm, owner)?;
        if account.roster.len() != self.caller_roles.len() {
            return Err(E::InvalidRecord);
        }
        let mut rows = Vec::with_capacity(account.roster.len());
        // Existing native view supplies authoritative slot order (not ID order).
        for identity in &account.roster {
            let current = self
                .caller_roles
                .get(&identity.id)
                .ok_or(E::InvalidRecord)?;
            if current.identity() != identity || identity.owner != owner || identity.realm != realm
            {
                return Err(E::InvalidRecord);
            }
            let mut worn = current.current_worn_rows()?;
            worn.sort_unstable_by_key(|&(slot, _)| slot);
            if worn.windows(2).any(|pair| pair[0].0 == pair[1].0) {
                return Err(E::InvalidRecord);
            }
            rows.push(NativeLiveRosterRow {
                identity: identity.clone(),
                role_revision: current.revision(),
                level: current.live_progression().level(),
                grow: identity.birth_career.branch(),
                worn,
            });
        }
        let snapshot = NativeLiveRosterSnapshot {
            realm,
            owner,
            profile: account.profile,
            world_revision: account.world_revision,
            roster_revision: account.roster_revision,
            configured_slots: self.view.limit(),
            rows,
        };
        snapshot.validate().map_err(|e| E::Roster(e.into()))?;
        Ok(snapshot)
    }
}

/// Read-only admission errors, not C4 success/failure packets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MysqlPinnedSkillSelectionError {
    WrongSelection,
    WrongChannel,
    StaleSelection,
    InvalidIndex,
    Storage(MysqlPinnedSkillError),
}

/// Issued only by this actual repository after an already-authorized host
/// list observation. Public descriptive rows cannot mint or restore it.
pub struct MysqlPinnedSkillSelectionList<'a> {
    repository: &'a MysqlPinnedSkillRepository,
    token: Arc<()>,
    account: MysqlPinnedSkillAccountObservation,
    snapshot: NativeLiveRosterSnapshot,
    shared_document: Option<SharedDocumentSnapshot>,
    entry: Option<LockedEntryState>,
    roles: BTreeMap<CharacterId, ValidatedNativePinnedSkillPayload>,
}
impl MysqlPinnedSkillSelectionList<'_> {
    pub fn account(&self) -> &MysqlPinnedSkillAccountObservation {
        &self.account
    }
    pub fn snapshot(&self) -> &NativeLiveRosterSnapshot {
        &self.snapshot
    }
    /// None is the original schema9 read-only proof without shared authority.
    pub fn shared_document_revision(&self) -> Option<NativeSharedDocumentRevision> {
        self.shared_document
            .as_ref()
            .map(SharedDocumentSnapshot::revision)
    }
}

/// Actual scoped current row read, not an online registration, a selected
/// game session, a Town transition or permission to send any C4 ACK.
pub struct MysqlPinnedSkillSelectionAdmission<'a> {
    repository: &'a MysqlPinnedSkillRepository,
    token: Arc<()>,
    role: ValidatedNativePinnedSkillPayload,
    account: MysqlPinnedSkillAccountObservation,
    roster_index: u16,
    shared_document: Option<SharedDocumentSnapshot>,
    entry: Option<MysqlPinnedCurrentEntryState>,
}
impl MysqlPinnedSkillSelectionAdmission<'_> {
    pub fn role(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.role
    }
    pub fn account(&self) -> &MysqlPinnedSkillAccountObservation {
        &self.account
    }
    pub fn roster_index(&self) -> u16 {
        self.roster_index
    }
    pub fn shared_document_revision(&self) -> Option<NativeSharedDocumentRevision> {
        self.shared_document
            .as_ref()
            .map(SharedDocumentSnapshot::revision)
    }
    pub fn entry_state(&self) -> Option<&MysqlPinnedCurrentEntryState> {
        self.entry.as_ref()
    }
    pub fn belongs_to(&self, list: &MysqlPinnedSkillSelectionList<'_>) -> bool {
        std::ptr::eq(self.repository, list.repository)
            && Arc::ptr_eq(&self.token, &list.token)
            && self.account == list.account
            && self.shared_document == list.shared_document
            && self.entry
                == list
                    .entry
                    .as_ref()
                    .and_then(|entry| entry.current(self.role.identity().id).ok())
            && list
                .snapshot
                .rows
                .get(usize::from(self.roster_index))
                .is_some_and(|row| {
                    &row.identity == self.role.identity()
                        && row.role_revision == self.role.revision()
                })
            && list.roles.get(&self.role.identity().id) == Some(&self.role)
    }
}

pub struct MysqlPinnedSkillRepository {
    config: SyntheticMysqlPinnedSkillConfig,
    birth_codec: NativePinnedBirthCodec,
    live_codec: NativePinnedSkillCodec,
}
impl MysqlPinnedSkillRepository {
    pub fn open(config: SyntheticMysqlPinnedSkillConfig) -> Result<Self, MysqlPinnedSkillError> {
        Self::open_config(config)
    }

    pub fn open_shared(
        config: SyntheticMysqlPinnedSharedConfig,
    ) -> Result<Self, MysqlPinnedSkillError> {
        Self::open_config(config.inner)
    }

    pub fn open_entry(
        config: SyntheticMysqlPinnedEntryConfig,
    ) -> Result<Self, MysqlPinnedSkillError> {
        Self::open_config(config.inner)
    }

    fn open_config(config: SyntheticMysqlPinnedSkillConfig) -> Result<Self, MysqlPinnedSkillError> {
        let store = Self {
            birth_codec: NativePinnedBirthCodec::new(config.generation, config.profile.id())
                .map_err(MysqlPinnedSkillError::BirthCodec)?,
            live_codec: NativePinnedSkillCodec::new(config.generation, config.profile.id())
                .map_err(MysqlPinnedSkillError::LiveCodec)?,
            config,
        };
        drop(store.connect_verified()?);
        Ok(store)
    }

    fn connect_verified(&self) -> Result<Conn, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        let socket = verified_socket(&self.config.socket_dir)?;
        if socket.to_str() != self.config.opts.get_socket() {
            return Err(E::Unavailable);
        }
        let mut conn = Conn::new(self.config.opts.clone()).map_err(|_| E::Unavailable)?;
        let scope: (String, String, String, u64, u64, u64, u64) = conn.query_first_opt(
            "SELECT DATABASE(),CURRENT_USER(),VERSION(),CAST(@@GLOBAL.local_infile AS UNSIGNED),CAST(@@GLOBAL.skip_networking AS UNSIGNED),CAST(@@SESSION.max_allowed_packet AS UNSIGNED),CAST(@@SESSION.autocommit AS UNSIGNED)"
        ).map_err(|_| E::Unavailable)?.ok_or(E::Unavailable)?.map_err(|_| E::Unavailable)?;
        if scope.0 != self.config.namespace.db()
            || scope.1 != self.config.namespace.auth_user()
            || !scope.2.starts_with("8.4.")
            || scope.3 != 0
            || scope.4 != 1
            || scope.5 < 262144
            || scope.6 != 1
        {
            return Err(E::Unavailable);
        }
        let tables: u64 = conn.exec_first_opt(
            "SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA=? AND TABLE_NAME IN ('pinned_skill_schema','pinned_skill_realms','pinned_skill_accounts','pinned_skill_roles') AND ENGINE='InnoDB'",
            (self.config.namespace.db(),)
        ).map_err(|_| E::Unavailable)?.ok_or(E::Unavailable)?.map_err(|_| E::Unavailable)?;
        let marker: (u32, u64, Option<Vec<u8>>) = conn.exec_first_opt(
            "SELECT schema_version,rules_generation,CASE WHEN OCTET_LENGTH(marker)=16 THEN marker ELSE NULL END FROM pinned_skill_schema WHERE singleton=1",
            ()
        ).map_err(|_| E::Unavailable)?.ok_or(E::Unavailable)?.map_err(|_| E::Unavailable)?;
        if tables != 4
            || marker.0 != self.config.namespace.schema_version()
            || marker.1 != self.config.generation.get()
            || marker.2.as_deref() != Some(self.config.marker.as_slice())
        {
            return Err(E::Unavailable);
        }
        if self.config.namespace.has_shared_document() {
            let doc_table:u64=conn.exec_first_opt(
                "SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA=? AND TABLE_NAME='pinned_skill_documents' AND ENGINE='InnoDB'",
                (self.config.namespace.db(),)
            ).map_err(|_|E::Unavailable)?.ok_or(E::Unavailable)?.map_err(|_|E::Unavailable)?;
            if doc_table != 1 {
                return Err(E::Unavailable);
            }
        }
        let mode: (u8, Vec<u8>, Vec<u8>) = conn
            .exec_first_opt(
                "SELECT name_mode,profile_id,profile_hash FROM pinned_skill_realms WHERE realm_id=?",
                (self.config.realm.get(),),
            )
            .map_err(|_| E::Unavailable)?
            .ok_or(E::InvalidRecord)?
            .map_err(|_| E::InvalidRecord)?;
        self.verify_mode(mode)?;
        Ok(conn)
    }

    fn verify_mode(&self, mode: (u8, Vec<u8>, Vec<u8>)) -> Result<(), MysqlPinnedSkillError> {
        let (kind, id, hash) = mode;
        if kind != self.config.namespace.name_mode()
            || id.as_slice() != self.config.profile.id().as_bytes()
            || hash.as_slice() != profile_hash(self.config.profile)?.as_slice()
        {
            return Err(MysqlPinnedSkillError::ProfileMismatch);
        }
        Ok(())
    }

    fn check_profile(&self, profile_id: &str) -> Result<(), MysqlPinnedSkillError> {
        if profile_id != self.config.profile.id() {
            return Err(MysqlPinnedSkillError::ProfileMismatch);
        }
        Ok(())
    }

    fn transaction<T>(
        &self,
        op: impl FnOnce(&mut Transaction<'_>) -> Result<T, MysqlPinnedSkillError>,
    ) -> Result<T, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        let mut conn = self.connect_verified()?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::ReadCommitted)),
            )
            .map_err(|_| E::Unavailable)?;
        match op(&mut tx) {
            Ok(receipt) => {
                tx.commit().map_err(|_| E::CommitOutcomeUnknown)?;
                Ok(receipt)
            }
            Err(error) => {
                tx.rollback().map_err(|_| {
                    if matches!(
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
                        E::CommitOutcomeUnknown
                    } else {
                        E::Unavailable
                    }
                })?;
                Err(error)
            }
        }
    }

    fn decode_role_parts(
        &self,
        row: SqlRole,
    ) -> Result<
        (
            NativePinnedRosterMember,
            ValidatedNativePinnedBirthPayload,
            u64,
            Vec<u8>,
        ),
        MysqlPinnedSkillError,
    > {
        use MysqlPinnedSkillError as E;
        let (realm, id, owner, slot, raw, key, job, branch, revision, birth_payload, live_payload) =
            row;
        if realm != self.config.realm.get() {
            return Err(E::InvalidRecord);
        }
        let name = NativeEncodedRoleName::new(self.config.profile, &raw).map_err(E::Profile)?;
        if ordinal_key(&name) != key {
            return Err(E::InvalidRecord);
        }
        let career =
            NativeBirthCareer::from_raw_creation(job, branch).map_err(|e| E::Roster(e.into()))?;
        if career.branch() != branch {
            return Err(E::InvalidRecord);
        }
        let identity = NativePinnedRosterMember {
            realm: self.config.realm,
            id: CharacterId::new(id).map_err(|_| E::InvalidRecord)?,
            owner: AccountId::new(owner).map_err(|_| E::InvalidRecord)?,
            slot,
            name,
            birth_career: career,
        };
        let birth = self
            .birth_codec
            .decode(&birth_payload.ok_or(E::InvalidRecord)?, &identity, 0)
            .map_err(E::BirthCodec)?;
        Ok((
            identity,
            birth,
            revision,
            live_payload.ok_or(E::InvalidRecord)?,
        ))
    }

    fn decode_role(
        &self,
        row: SqlRole,
    ) -> Result<ValidatedNativePinnedSkillPayload, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        let (identity, birth, revision, bytes) = self.decode_role_parts(row)?;
        let live = self
            .live_codec
            .decode(&bytes, &identity, revision)
            .map_err(E::LiveCodec)?;
        if live.birth() != &birth {
            return Err(E::InvalidRecord);
        }
        Ok(live)
    }

    fn lock_realm(
        &self,
        tx: &mut Transaction<'_>,
        realm: NativeRealmKey,
        caller: AccountId,
    ) -> Result<LockedRealm, MysqlPinnedSkillError> {
        self.lock_realm_using(tx, realm, Some(caller), |row| self.decode_role(row))
    }

    // The same locked authority validates every actual role with its explicit
    // namespace codec. No-caller is private administrative/startup validation.
    fn lock_realm_using<R: CurrentPinnedRole>(
        &self,
        tx: &mut Transaction<'_>,
        realm: NativeRealmKey,
        caller: Option<AccountId>,
        decode: impl Fn(SqlRole) -> Result<R, MysqlPinnedSkillError>,
    ) -> Result<LockedRealm<R>, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        if realm != self.config.realm {
            return Err(E::WrongRealm);
        }
        // Global realm writer serialization across all repository instances.
        let (revision, next_id, configured_max, mode, profile_id, hash): (u64, u32, i32, u8, Vec<u8>, Vec<u8>) = tx.exec_first_opt(
            "SELECT world_revision,next_id,configured_max,name_mode,profile_id,profile_hash FROM pinned_skill_realms WHERE realm_id=? FOR UPDATE", (realm.get(),)
        ).map_err(|_| E::Unavailable)?.ok_or(E::InvalidRecord)?.map_err(|_| E::InvalidRecord)?;
        self.verify_mode((mode, profile_id, hash))?;
        // Existing account row and wallet are locked before loading the complete roster.
        let locked: Option<SqlAccount> = if let Some(caller) = caller {
            Some(tx.exec_first_opt(
                "SELECT owner_id,roster_revision,cera_amount,wallet_revision FROM pinned_skill_accounts WHERE realm_id=? AND owner_id=? FOR UPDATE",
                (realm.get(), caller.get())
            ).map_err(|_| E::Unavailable)?.ok_or(E::UnknownAccount)?.map_err(|_| E::InvalidRecord)?)
        } else {
            None
        };
        let rows = tx.exec_iter(
            "SELECT owner_id,roster_revision,cera_amount,wallet_revision FROM pinned_skill_accounts WHERE realm_id=? ORDER BY owner_id",
            (realm.get(),)
        ).map_err(|_| E::Unavailable)?;
        let mut accounts = BTreeMap::new();
        for next in rows {
            let (owner_id, roster_revision, amount, wallet_revision): SqlAccount =
                mysql::from_row_opt(next.map_err(|_| E::Unavailable)?)
                    .map_err(|_| E::InvalidRecord)?;
            let owner = AccountId::new(owner_id).map_err(|_| E::InvalidRecord)?;
            let wallet = match (amount, wallet_revision) {
                (None, None) => None,
                (Some(amount), Some(revision)) if amount >= 0 => {
                    Some(MysqlPinnedSkillWalletObservation {
                        profile: self.config.profile,
                        realm,
                        owner,
                        amount,
                        revision,
                    })
                }
                _ => return Err(E::InvalidRecord),
            };
            if accounts.insert(owner, (roster_revision, wallet)).is_some() {
                return Err(E::InvalidRecord);
            }
        }
        if let Some(caller) = caller {
            let live = accounts.get(&caller).ok_or(E::UnknownAccount)?;
            let live_wallet = live.1;
            if locked
                != Some((
                    caller.get(),
                    live.0,
                    live_wallet.map(|w| w.amount),
                    live_wallet.map(|w| w.revision),
                ))
            {
                return Err(E::InvalidRecord);
            }
        }
        let mut entry_rows = if self.config.namespace.has_entry_state() {
            Some(EntryRows::read_locked(tx, realm, accounts.keys().copied())?)
        } else {
            None
        };
        let mut members = Vec::new();
        let mut caller_roles = BTreeMap::new();
        for next in tx
            .exec_iter(ALL_ROLES, (realm.get(),))
            .map_err(|_| E::Unavailable)?
        {
            let row: SqlRole = mysql::from_row_opt(next.map_err(|_| E::Unavailable)?)
                .map_err(|_| E::InvalidRecord)?;
            let decoded = decode(row)?;
            let identity = decoded.identity().clone();
            if let Some(rows) = entry_rows.as_mut() {
                rows.validate_role(
                    &identity,
                    decoded.birth().profile(),
                    caller,
                    decoded.paid_story_entry(),
                )?;
            }
            if caller.is_none_or(|owner| identity.owner == owner)
                && caller_roles.insert(identity.id, decoded).is_some()
            {
                return Err(E::InvalidRecord);
            }
            members.push(identity);
        }
        let (entry, admin_entry) = match (entry_rows, caller) {
            (Some(rows), Some(caller)) => (Some(rows.finish(caller)?), None),
            (Some(rows), None) => (None, Some(rows.finish_admin()?)),
            (None, _) => (None, None),
        };
        let view = NativePinnedRosterView::new_trusted(NativePinnedRosterObservation {
            completeness: NativePinnedRosterCompleteness::CompleteClosedPinnedSyntheticRealm,
            profile_id: self.config.profile.id().to_owned(),
            realm,
            world_revision: revision,
            next_id: i32::try_from(next_id).map_err(|_| E::InvalidRecord)?,
            configured_max,
            accounts: accounts
                .iter()
                .map(|(&owner, &(revision, _))| NativeRosterAccount { owner, revision })
                .collect(),
            members,
        })
        .map_err(E::Roster)?;
        Ok(LockedRealm {
            view,
            caller_roles,
            entry,
            admin_entry,
            revision,
            next_id,
            accounts,
        })
    }

    pub fn observe_account(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
    ) -> Result<MysqlPinnedSkillAccountObservation, MysqlPinnedSkillError> {
        self.check_profile(profile_id)?;
        self.transaction(|tx| self.lock_realm(tx, realm, caller)?.observe(realm, caller))
    }

    /// One actual serialized realm/account observation of all current live
    /// rows. No per-role follow-up, write, or network packet is performed.
    pub fn observe_native_roster(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
    ) -> Result<NativeLiveRosterSnapshot, MysqlPinnedSkillError> {
        self.check_profile(profile_id)?;
        self.transaction(|tx| {
            self.lock_realm(tx, realm, caller)?
                .live_roster(realm, caller)
        })
    }

    /// Restrict this prerequisite to trusted host ordinary-channel type 22.
    /// A current C5/list-boundary selection from this concrete repository
    /// is required; neither raw N2 nor arbitrary public account data suffice.
    pub fn issue_ordinary_selection_list<'a>(
        &'a self,
        authorized_caller: AccountId,
        host_selection: &TrustedMysqlNativeCreation5Selection<'a>,
        trusted_host_channel_type: u8,
    ) -> Result<MysqlPinnedSkillSelectionList<'a>, MysqlPinnedSkillSelectionError> {
        use MysqlPinnedSkillSelectionError as E;
        if !host_selection.belongs_to(self) || host_selection.account().owner != authorized_caller {
            return Err(E::WrongSelection);
        }
        if trusted_host_channel_type != 22 {
            return Err(E::WrongChannel);
        }
        let before = host_selection.account();
        self.transaction(|tx| {
            let current = self.lock_realm(tx, before.realm, authorized_caller)?;
            let account = current.observe(before.realm, authorized_caller)?;
            if account.wallet.is_none() {
                return Err(MysqlPinnedSkillError::UnknownWallet);
            }
            if &account != before {
                return Err(MysqlPinnedSkillError::StaleRole);
            }
            let snapshot = current.live_roster(before.realm, authorized_caller)?;
            let shared_document = self.require_shared_document_if_configured(tx, before.realm)?;
            Ok(MysqlPinnedSkillSelectionList {
                repository: self,
                token: Arc::new(()),
                account,
                snapshot,
                shared_document,
                entry: current.entry,
                roles: current.caller_roles,
            })
        })
        .map_err(|e| {
            if e == MysqlPinnedSkillError::StaleRole {
                E::StaleSelection
            } else {
                E::Storage(e)
            }
        })
    }

    /// Resolve the original display index using the exact complete list that
    /// was actually issued in this process. Re-read every current scoped
    /// row beneath the realm/account lock, with no state mutation.
    pub fn observe_selection_admission<'a>(
        &'a self,
        authorized_caller: AccountId,
        issued: &MysqlPinnedSkillSelectionList<'a>,
        roster_index: u16,
    ) -> Result<MysqlPinnedSkillSelectionAdmission<'a>, MysqlPinnedSkillSelectionError> {
        use MysqlPinnedSkillSelectionError as E;
        if !std::ptr::eq(self, issued.repository) || issued.account.owner != authorized_caller {
            return Err(E::WrongSelection);
        }
        // The nested result distinguishes valid readonly rejection from
        // repository/transaction errors without substituting a fake ACK.
        self.transaction(|tx| {
            let current = self.lock_realm(tx, issued.account.realm, authorized_caller)?;
            let account = current.observe(issued.account.realm, authorized_caller)?;
            if account.wallet.is_none() {
                return Ok(Err(E::Storage(MysqlPinnedSkillError::UnknownWallet)));
            }
            let snapshot = current.live_roster(issued.account.realm, authorized_caller)?;
            let shared_document =
                self.require_shared_document_if_configured(tx, issued.account.realm)?;
            if account != issued.account
                || snapshot != issued.snapshot
                || current.caller_roles != issued.roles
                || shared_document != issued.shared_document
                || current.entry != issued.entry
            {
                return Ok(Err(E::StaleSelection));
            }
            let Some(row) = snapshot.rows.get(usize::from(roster_index)) else {
                return Ok(Err(E::InvalidIndex));
            };
            let role = current
                .caller_roles
                .get(&row.identity.id)
                .ok_or(MysqlPinnedSkillError::InvalidRecord)?;
            if role.identity() != &row.identity
                || role.revision() != row.role_revision
                || row.identity.owner != authorized_caller
            {
                return Err(MysqlPinnedSkillError::InvalidRecord);
            }
            let entry = current
                .entry
                .as_ref()
                .map(|entry| entry.current(row.identity.id))
                .transpose()?;
            Ok(Ok(MysqlPinnedSkillSelectionAdmission {
                repository: self,
                token: Arc::clone(&issued.token),
                role: role.clone(),
                account,
                roster_index,
                shared_document,
                entry,
            }))
        })
        .map_err(E::Storage)?
    }

    pub fn plan_birth(
        &self,
        caller: AccountId,
        request: &NativePinnedRosterRequest,
        trusted_utc_seconds: i64,
    ) -> Result<NativePinnedBirthCandidate, MysqlPinnedSkillError> {
        self.check_profile(&request.profile_id)?;
        self.transaction(|tx| {
            let state = self.lock_realm(tx, request.realm, caller)?;
            // Explicit synthetic schema10 bootstrap constraint only; schema9 unchanged.
            self.require_shared_document_if_configured(tx, request.realm)?;
            plan_native_pinned_birth_candidate(&state.view, caller, request, trusted_utc_seconds)
                .map_err(MysqlPinnedSkillError::Candidate)
        })
    }

    pub fn commit_birth(
        &self,
        caller: AccountId,
        candidate: &NativePinnedBirthCandidate,
        expected_wallet: Option<MysqlPinnedSkillWalletObservation>,
    ) -> Result<MysqlPinnedSkillBirthReceipt, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        self.check_profile(&candidate.request().profile_id)?;
        self.transaction(|tx| {
            let request = candidate.request();
            let current = self.lock_realm(tx, request.realm, caller)?;
            self.require_shared_document_if_configured(tx,request.realm)?;
            candidate.revalidate(&current.view, caller, request).map_err(E::Candidate)?;
            let observation = current.observe(request.realm, caller)?;
            let wallet = observation.wallet.ok_or(E::UnknownWallet)?;
            if expected_wallet != Some(wallet) {
                return Err(E::WalletMismatch);
            }
            let allocation = candidate.allocation();
            let identity = allocation.member();
            let prepared = self.live_codec.prepare_uncommitted_birth(candidate).map_err(E::LiveCodec)?;
            let expected_entry=if self.config.namespace.has_entry_state(){
                Some(entry_state::RoleEntryRecord::fresh(identity,candidate.profile())?)
            }else{None};
            let inserted=if let Some(entry)=expected_entry.as_ref(){
                tx.exec_drop(
                    "INSERT INTO pinned_skill_roles (realm_id,role_id,owner_id,slot,raw_name,name_key,job,branch,role_revision,birth_payload,live_payload,entry_revision,entry_payload) VALUES (:realm,:id,:owner,:slot,:raw,:key,:job,:branch,0,:birth,:live,:entry_rev,:entry_payload)",
                    params! {
                        "realm"=>identity.realm.get(),"id"=>identity.id.get(),"owner"=>identity.owner.get(),
                        "slot"=>identity.slot,"raw"=>identity.name.raw(),"key"=>ordinal_key(&identity.name),
                        "job"=>identity.birth_career.job(),"branch"=>identity.birth_career.branch(),
                        "birth"=>prepared.birth_bytes(),"live"=>prepared.live_bytes(),
                        "entry_rev"=>entry.revision(),"entry_payload"=>entry.bytes(),
                    }
                )
            }else{
                tx.exec_drop(
                    "INSERT INTO pinned_skill_roles (realm_id,role_id,owner_id,slot,raw_name,name_key,job,branch,role_revision,birth_payload,live_payload) VALUES (?,?,?,?,?,?,?,?,?,?,?)",
                    (identity.realm.get(), identity.id.get(), identity.owner.get(), identity.slot, identity.name.raw(), ordinal_key(&identity.name), identity.birth_career.job(), identity.birth_career.branch(), 0_u64, prepared.birth_bytes(), prepared.live_bytes())
                )
            };
            inserted.map_err(|err| match err {
                mysql::Error::MySqlError(e) if e.code == 1062 => E::AlreadyExists,
                _ => E::Unavailable,
            })?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            tx.exec_drop(
                "UPDATE pinned_skill_accounts SET roster_revision=? WHERE realm_id=? AND owner_id=? AND roster_revision=? AND cera_amount=? AND wallet_revision=?",
                (allocation.proposed_account_revision(), identity.realm.get(), caller.get(), observation.roster_revision, wallet.amount, wallet.revision)
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            tx.exec_drop(
                "UPDATE pinned_skill_realms SET next_id=?,world_revision=? WHERE realm_id=? AND next_id=? AND world_revision=?",
                (allocation.proposed_next_id(), allocation.proposed_world_revision(), identity.realm.get(), current.next_id, current.revision)
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            let locked = self.lock_realm(tx, identity.realm, caller)?;
            let account = locked.observe(identity.realm, caller)?;
            let role = locked.caller_roles.get(&identity.id).ok_or(E::InvalidRecord)?.clone();
            let live_roster = locked.live_roster(identity.realm,caller)?;
            if role.identity() != identity || &role != prepared.payload()
                || account.roster != allocation.ordered_account_roster()
                || account.roster.get(usize::from(allocation.roster_index())) != Some(identity)
                || account.wallet != Some(wallet)
                || locked.next_id != allocation.proposed_next_id()
                || account.world_revision != allocation.proposed_world_revision()
                || account.roster_revision != allocation.proposed_account_revision()
            {
                return Err(E::InvalidRecord);
            }
            if live_roster.rows.get(usize::from(allocation.roster_index())).map(|row|&row.identity)!=Some(identity) {
                return Err(E::InvalidRecord);
            }
            let entry=locked.entry.as_ref().map(|state|state.current(identity.id)).transpose()?;
            if entry.as_ref().map(MysqlPinnedCurrentEntryState::role_record)!=expected_entry.as_ref(){ return Err(E::InvalidRecord); }
            if let (Some(before), Some(after)) = (&current.entry, &locked.entry)
                && (!before.same_account(after) || !before.roles_preserved_in(after))
            {
                return Err(E::InvalidRecord);
            }
            Ok(MysqlPinnedSkillBirthReceipt { role, account, live_roster, entry, roster_index: allocation.roster_index(), next_id: locked.next_id })
        })
    }

    /// Read the actual current SQL role and construct only an uncommitted
    /// legal starter movement. Both the role and asset versions are explicit.
    pub fn plan_starter_move(
        &self,
        caller: AccountId,
        profile_id: &str,
        selection: NativePinnedLiveSelection,
        request: StarterMoveRequest,
    ) -> Result<MysqlPinnedSkillMoveProposal, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        self.check_profile(profile_id)?;
        if caller != selection.owner {
            return Err(E::Transition(NativePinnedSkillTransitionError::WrongScope));
        }
        self.transaction(|tx| {
            let current = self.lock_realm(tx, selection.realm, caller)?;
            let account = current.observe(selection.realm, caller)?;
            if account.wallet.is_none() {
                return Err(E::UnknownWallet);
            }
            let (role, bytes) =
                self.read_locked_on(tx, selection.realm, caller, selection.character)?;
            let pending = self
                .live_codec
                .plan_starter_move(&role, selection, request)
                .map_err(E::Transition)?;
            if pending.before_bytes() != bytes.as_slice() {
                return Err(E::InvalidRecord);
            }
            Ok(MysqlPinnedSkillMoveProposal { pending, account })
        })
    }

    /// Reacquire actual DB locks, compare before bytes and account/realm
    /// observation, rederive the legal transition and update role+world only.
    pub fn commit_starter_move(
        &self,
        caller: AccountId,
        profile_id: &str,
        proposal: &MysqlPinnedSkillMoveProposal,
    ) -> Result<MysqlPinnedSkillMoveReceipt, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        self.check_profile(profile_id)?;
        let pending = &proposal.pending;
        let selection = pending.selection();
        if caller != selection.owner {
            return Err(E::Transition(NativePinnedSkillTransitionError::WrongScope));
        }
        self.transaction(|tx| {
            let current = self.lock_realm(tx, selection.realm, caller)?;
            let before_account = current.observe(selection.realm, caller)?;
            if before_account.wallet.is_none() { return Err(E::UnknownWallet); }
            if before_account != proposal.account { return Err(E::StaleRole); }
            let (role, before_bytes) = self.read_locked_on(tx, selection.realm, caller, selection.character)?;
            if role.revision() != selection.expected_role_revision || before_bytes.as_slice() != pending.before_bytes() {
                return Err(E::StaleRole);
            }
            self.live_codec.revalidate_starter_move(&role, selection, pending.request(), pending).map_err(E::Transition)?;
            let world_revision = current.revision.checked_add(1).ok_or(E::InvalidRecord)?;
            tx.exec_drop(
                "UPDATE pinned_skill_roles SET role_revision=?,live_payload=? WHERE realm_id=? AND owner_id=? AND role_id=? AND role_revision=? AND live_payload=?",
                (pending.after().revision(), pending.after_bytes(), selection.realm.get(), caller.get(),
                    selection.character.get(), selection.expected_role_revision, pending.before_bytes())
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            // The fixture's trigger deliberately rejects this step after a
            // role UPDATE for one test account; rollback covers both tables.
            tx.exec_drop(
                "UPDATE pinned_skill_realms SET world_revision=? WHERE realm_id=? AND world_revision=? AND next_id=?",
                (world_revision, selection.realm.get(), current.revision, current.next_id)
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            let after = self.lock_realm(tx, selection.realm, caller)?;
            let account = after.observe(selection.realm, caller)?;
            let (role, actual_bytes) = self.read_locked_on(tx, selection.realm, caller, selection.character)?;
            if &role != pending.after() || actual_bytes.as_slice() != pending.after_bytes()
                || role.birth() != pending.before().birth()
                || account.wallet != before_account.wallet
                || account.roster != before_account.roster
                || account.roster_revision != before_account.roster_revision
                || account.world_revision != world_revision
                || after.next_id != current.next_id
            {
                return Err(E::InvalidRecord);
            }
            Ok(MysqlPinnedSkillMoveReceipt {
                role, account, previous_role_revision: selection.expected_role_revision,
                movement: pending.movement(),
            })
        })
    }

    /// Select the actual current SQL role under the realm/owner/role locks,
    /// then create a strictly scoped ordinary tutorial session.
    pub fn start_pinned_tutorial(
        &self,
        caller: AccountId,
        request: MysqlPinnedSkillTutorialStart,
    ) -> Result<MysqlPinnedSkillTutorialSession<'_>, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        self.check_profile(&request.profile_id)?;
        self.transaction(|tx| {
            let current = self.lock_realm(tx, request.realm, caller)?;
            let account = current.observe(request.realm, caller)?;
            if account.wallet.is_none() {
                return Err(E::UnknownWallet);
            }
            let (before, before_bytes) =
                self.read_locked_on(tx, request.realm, caller, request.character)?;
            if before.revision() != request.expected_role_revision {
                return Err(E::StaleRole);
            }
            if before.tutorial_finished() {
                return Err(E::Transition(
                    NativePinnedSkillTransitionError::AlreadyFinished,
                ));
            }
            let selection = NativePinnedLiveSelection {
                realm: request.realm,
                owner: caller,
                character: request.character,
                expected_role_revision: request.expected_role_revision,
            };
            let origin = TutorialScope {
                owner: caller,
                character: request.character,
                run: request.run,
                revision: 0,
            };
            let run = NativeTutorialRun::start(origin, before.birth().profile(), request.dungeon)
                .map_err(E::Tutorial)?;
            Ok(MysqlPinnedSkillTutorialSession {
                repository: self,
                selection,
                account,
                before,
                before_bytes,
                token: Arc::new(()),
                origin,
                run,
                settled: None,
                returned: None,
            })
        })
    }

    /// Only a repository-issued real settled session can commit the flag.
    /// Role/world revisions advance once; all assets, birth facts, roster and
    /// cash wallet remain unchanged. Actual commit errors are not retried.
    pub fn commit_pinned_tutorial<'a>(
        &'a self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
        session: &MysqlPinnedSkillTutorialSession<'a>,
    ) -> Result<MysqlPinnedSkillTutorialReceipt<'a>, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        self.check_profile(profile_id)?;
        if !std::ptr::eq(self, session.repository) {
            return Err(E::WrongRepository);
        }
        let selection = session.selection;
        if selection.realm != realm || selection.owner != caller {
            return Err(E::Transition(NativePinnedSkillTransitionError::WrongScope));
        }
        let candidate = session.settled.ok_or(E::NotSettled)?;
        session
            .run
            .verify_settled_candidate(session.origin, candidate)
            .map_err(E::Tutorial)?;
        self.transaction(|tx| {
            let current = self.lock_realm(tx, realm, caller)?;
            let before_account = current.observe(realm, caller)?;
            if before_account.wallet.is_none() { return Err(E::UnknownWallet); }
            if before_account != session.account { return Err(E::StaleRole); }
            let (role, before_bytes) = self.read_locked_on(tx, realm, caller, selection.character)?;
            if role != session.before || before_bytes != session.before_bytes {
                return Err(E::StaleRole);
            }
            let pending = self.live_codec.plan_tutorial_completion(
                &session.before, selection, session.origin, &session.run, candidate,
            ).map_err(E::Transition)?;
            self.live_codec.revalidate_tutorial_completion(
                &role, selection, session.origin, &session.run, candidate, &pending,
            ).map_err(E::Transition)?;
            if before_bytes.as_slice() != pending.before_bytes() {
                return Err(E::InvalidRecord);
            }
            let world_revision = current.revision.checked_add(1).ok_or(E::InvalidRecord)?;
            tx.exec_drop(
                "UPDATE pinned_skill_roles SET role_revision=?,live_payload=? WHERE realm_id=? AND owner_id=? AND role_id=? AND role_revision=? AND live_payload=?",
                (pending.after().revision(), pending.after_bytes(), realm.get(), caller.get(), selection.character.get(),
                 selection.expected_role_revision, pending.before_bytes())
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            tx.exec_drop(
                "UPDATE pinned_skill_realms SET world_revision=? WHERE realm_id=? AND world_revision=? AND next_id=?",
                (world_revision, realm.get(), current.revision, current.next_id)
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            let locked = self.lock_realm(tx, realm, caller)?;
            let account = locked.observe(realm, caller)?;
            let (role, bytes) = self.read_locked_on(tx, realm, caller, selection.character)?;
            if &role != pending.after()
                || bytes.as_slice() != pending.after_bytes()
                || !role.tutorial_finished()
                || role.birth() != pending.before().birth()
                || role.live_starter() != pending.before().live_starter()
                || account.wallet != before_account.wallet
                || account.roster != before_account.roster
                || account.roster_revision != before_account.roster_revision
                || account.world_revision != world_revision
                || locked.next_id != current.next_id
            {
                return Err(E::InvalidRecord);
            }
            Ok(MysqlPinnedSkillTutorialReceipt {
                repository: self, token: Arc::clone(&session.token), candidate,
                settled_scope: pending.settled_scope(), pending,
                role, account, previous_role_revision: selection.expected_role_revision,
            })
        })
    }

    /// Fixed original tutorial level floor only, in the same pre-return session
    /// as the actual SQL tutorial commit. No arbitrary XP or receipt import.
    pub fn commit_fixed_level2<'a>(
        &'a self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
        session: &MysqlPinnedSkillTutorialSession<'a>,
        tutorial: &MysqlPinnedSkillTutorialReceipt<'a>,
    ) -> Result<MysqlPinnedSkillLevel2Receipt<'a>, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        self.check_profile(profile_id)?;
        if !std::ptr::eq(self, session.repository) || !std::ptr::eq(self, tutorial.repository) {
            return Err(E::WrongRepository);
        }
        if session.returned.is_some() || !tutorial.belongs_to(session) {
            return Err(E::WrongTutorialReceipt);
        }
        if realm != session.selection.realm || caller != session.selection.owner {
            return Err(E::Transition(NativePinnedSkillTransitionError::WrongScope));
        }
        let candidate = session.settled.ok_or(E::NotSettled)?;
        session
            .run
            .verify_settled_candidate(session.origin, candidate)
            .map_err(E::Tutorial)?;
        let selection = NativePinnedLiveSelection {
            expected_role_revision: tutorial.role.revision(),
            ..session.selection
        };
        self.transaction(|tx| {
            let current = self.lock_realm(tx, realm, caller)?;
            let before_account = current.observe(realm, caller)?;
            if before_account.wallet.is_none() { return Err(E::UnknownWallet); }
            if before_account != tutorial.account { return Err(E::StaleRole); }
            let (role, before_bytes) = self.read_locked_on(tx, realm, caller, selection.character)?;
            if role != tutorial.role || before_bytes.as_slice() != tutorial.pending.after_bytes() {
                return Err(E::StaleRole);
            }
            let pending = self.live_codec.plan_fixed_level2(
                &role, selection, &tutorial.pending, session.origin, &session.run, candidate,
            ).map_err(E::Transition)?;
            self.live_codec.revalidate_fixed_level2(
                &role, selection, &tutorial.pending, session.origin, &session.run, candidate, &pending,
            ).map_err(E::Transition)?;
            if before_bytes.as_slice() != pending.before_bytes() {
                return Err(E::InvalidRecord);
            }
            let world_revision = current.revision.checked_add(1).ok_or(E::InvalidRecord)?;
            tx.exec_drop(
                "UPDATE pinned_skill_roles SET role_revision=?,live_payload=? WHERE realm_id=? AND owner_id=? AND role_id=? AND role_revision=? AND live_payload=?",
                (pending.after().revision(), pending.after_bytes(), realm.get(), caller.get(), selection.character.get(),
                 selection.expected_role_revision, pending.before_bytes())
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            tx.exec_drop(
                "UPDATE pinned_skill_realms SET world_revision=? WHERE realm_id=? AND world_revision=? AND next_id=?",
                (world_revision, realm.get(), current.revision, current.next_id)
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            let locked = self.lock_realm(tx, realm, caller)?;
            let account = locked.observe(realm, caller)?;
            let (role, bytes) = self.read_locked_on(tx, realm, caller, selection.character)?;
            if &role != pending.after()
                || bytes.as_slice() != pending.after_bytes()
                || !role.tutorial_finished()
                || role.live_progression().level() != 2
                || role.live_progression().total_exp() != 1000
                || role.birth() != pending.before().birth()
                || role.live_starter() != pending.before().live_starter()
                || account.wallet != before_account.wallet
                || account.roster != before_account.roster
                || account.roster_revision != before_account.roster_revision
                || account.world_revision != world_revision
                || locked.next_id != current.next_id
            {
                return Err(E::InvalidRecord);
            }
            Ok(MysqlPinnedSkillLevel2Receipt { repository:self, token:Arc::clone(&session.token), candidate, settled_scope:session.scope(), after_bytes:bytes, role, account, previous_role_revision: selection.expected_role_revision })
        })
    }

    /// Plan the source-exact ordinary return only after actual tutorial and
    /// fixed level2 SQL commits from this same session and current role.
    /// The plan is not arrival evidence; it does not write a location or emit a packet.
    pub fn plan_pinned_return<'a>(
        &'a self,
        caller: AccountId,
        session: &mut MysqlPinnedSkillTutorialSession<'a>,
        tutorial: &MysqlPinnedSkillTutorialReceipt<'a>,
        level2: &MysqlPinnedSkillLevel2Receipt<'a>,
    ) -> Result<TutorialReturn, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        if !std::ptr::eq(self, session.repository)
            || !std::ptr::eq(self, tutorial.repository)
            || !std::ptr::eq(self, level2.repository)
        {
            return Err(E::WrongRepository);
        }
        if session.returned.is_some()
            || !tutorial.belongs_to(session)
            || !Arc::ptr_eq(&session.token, &level2.token)
            || session.settled != Some(level2.candidate)
            || session.scope() != level2.settled_scope
            || tutorial.role.revision() != level2.previous_role_revision
            || tutorial.role.identity() != level2.role.identity()
        {
            return Err(E::WrongTutorialReceipt);
        }
        let selection = session.selection;
        if caller != selection.owner {
            return Err(E::Transition(NativePinnedSkillTransitionError::WrongScope));
        }
        let candidate = session.settled.ok_or(E::NotSettled)?;
        session
            .run
            .verify_settled_candidate(session.origin, candidate)
            .map_err(E::Tutorial)?;
        let anchor = self.transaction(|tx| {
            let current = self.lock_realm(tx, selection.realm, caller)?;
            let account = current.observe(selection.realm, caller)?;
            let (role, bytes) =
                self.read_locked_on(tx, selection.realm, caller, selection.character)?;
            if account.wallet.is_none() {
                return Err(E::UnknownWallet);
            }
            if account != level2.account || role != level2.role || bytes != level2.after_bytes {
                return Err(E::StaleRole);
            }
            if !role.tutorial_finished()
                || role.live_progression().level() != 2
                || role.live_progression().total_exp() != 1000
                || role.live_skill179().is_none()
            {
                return Err(E::InvalidRecord);
            }
            Ok(SkillReturnAnchor {
                role,
                account,
                bytes,
            })
        })?;
        session.returned = Some(anchor);
        Ok(TutorialReturn {
            town: 38,
            area: 0,
            x: 1677,
            y: 222,
            direction: 5,
        })
    }

    /// Require the actual in-process return anchor plus independent trusted
    /// host evidence of the current selected role in the original Town.
    pub fn select_skill179_role<'a>(
        &'a self,
        caller: AccountId,
        session: &MysqlPinnedSkillTutorialSession<'a>,
        town: SyntheticSqlPinnedTownObservation,
    ) -> Result<MysqlPinnedSkill179Selection<'a>, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        self.check_profile(town.profile_id)?;
        if !std::ptr::eq(self, session.repository) {
            return Err(E::WrongRepository);
        }
        let anchor = session.returned.as_ref().ok_or(E::MissingReturn)?;
        let identity = anchor.role.identity();
        if caller != identity.owner
            || town.owner != caller
            || town.realm != identity.realm
            || town.character != identity.id
        {
            return Err(E::Transition(NativePinnedSkillTransitionError::WrongScope));
        }
        if !town.is_supported() {
            return Err(E::WrongTown);
        }
        if town.role_revision != anchor.role.revision() {
            return Err(E::StaleRole);
        }
        self.transaction(|tx| {
            let current = self.lock_realm(tx, town.realm, caller)?;
            let account = current.observe(town.realm, caller)?;
            let (role, bytes) = self.read_locked_on(tx, town.realm, caller, town.character)?;
            if account.wallet.is_none() {
                return Err(E::UnknownWallet);
            }
            if account != anchor.account || role != anchor.role || bytes != anchor.bytes {
                return Err(E::StaleRole);
            }
            if !role.tutorial_finished()
                || role.live_progression().level() != 2
                || role.live_progression().total_exp() != 1000
                || role.live_skill179().is_none()
            {
                return Err(E::InvalidRecord);
            }
            Ok(MysqlPinnedSkill179Selection {
                repository: self,
                token: Arc::clone(&session.token),
                town,
                before: role,
                account,
                before_bytes: bytes,
            })
        })
    }

    /// Fresh independent Town evidence is required at the actual transaction
    /// boundary. The in-process anchor advances only after a known COMMIT.
    pub fn commit_skill179<'a>(
        &'a self,
        caller: AccountId,
        session: &mut MysqlPinnedSkillTutorialSession<'a>,
        selected: &MysqlPinnedSkill179Selection<'a>,
        town: SyntheticSqlPinnedTownObservation,
        request: Skill179Request,
    ) -> Result<MysqlPinnedSkill179Receipt, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        self.check_profile(town.profile_id)?;
        if !std::ptr::eq(self, session.repository) || !std::ptr::eq(self, selected.repository) {
            return Err(E::WrongRepository);
        }
        if !Arc::ptr_eq(&session.token, &selected.token) {
            return Err(E::WrongTutorialReceipt);
        }
        let anchor = session.returned.as_ref().ok_or(E::MissingReturn)?;
        let identity = anchor.role.identity();
        if caller != identity.owner
            || town.owner != caller
            || town.realm != identity.realm
            || town.character != identity.id
            || request.scope.owner != caller
            || request.scope.character != identity.id
        {
            return Err(E::Transition(NativePinnedSkillTransitionError::WrongScope));
        }
        if !town.is_supported() || request.scene != Skill179Scene::Town {
            return Err(E::WrongTown);
        }
        if town != selected.town
            || town.role_revision != anchor.role.revision()
            || selected.before != anchor.role
            || selected.account != anchor.account
            || selected.before_bytes != anchor.bytes
        {
            return Err(E::StaleRole);
        }
        let selection = NativePinnedLiveSelection {
            realm: town.realm,
            owner: caller,
            character: town.character,
            expected_role_revision: town.role_revision,
        };
        let (receipt,next_anchor)=self.transaction(|tx| {
            let current=self.lock_realm(tx,town.realm,caller)?;
            let before_account=current.observe(town.realm,caller)?;
            let (role,before_bytes)=self.read_locked_on(tx,town.realm,caller,town.character)?;
            if before_account.wallet.is_none() { return Err(E::UnknownWallet); }
            if before_account!=selected.account || role!=selected.before || before_bytes!=selected.before_bytes {
                return Err(E::StaleRole);
            }
            let pending=self.live_codec.plan_skill179(&role,selection,request).map_err(E::Transition)?;
            self.live_codec.revalidate_skill179(&role,selection,request,&pending).map_err(E::Transition)?;
            if before_bytes.as_slice()!=pending.before_bytes() { return Err(E::InvalidRecord); }
            let world_revision=current.revision.checked_add(1).ok_or(E::InvalidRecord)?;
            tx.exec_drop(
                "UPDATE pinned_skill_roles SET role_revision=?,live_payload=? WHERE realm_id=? AND owner_id=? AND role_id=? AND role_revision=? AND live_payload=?",
                (pending.after().revision(),pending.after_bytes(),town.realm.get(),caller.get(),town.character.get(),
                selection.expected_role_revision,pending.before_bytes())
            ).map_err(|_|E::Unavailable)?;
            if tx.affected_rows()!=1 { return Err(E::InvalidRecord); }
            tx.exec_drop(
                "UPDATE pinned_skill_realms SET world_revision=? WHERE realm_id=? AND world_revision=? AND next_id=?",
                (world_revision,town.realm.get(),current.revision,current.next_id)
            ).map_err(|_|E::Unavailable)?;
            if tx.affected_rows()!=1 { return Err(E::InvalidRecord); }
            let locked=self.lock_realm(tx,town.realm,caller)?;
            let account=locked.observe(town.realm,caller)?;
            let (role,bytes)=self.read_locked_on(tx,town.realm,caller,town.character)?;
            if &role!=pending.after() || bytes.as_slice()!=pending.after_bytes()
                || role.birth()!=pending.before().birth()
                || role.live_starter()!=pending.before().live_starter()
                || role.live_progression()!=pending.before().live_progression()
                || role.tutorial_finished()!=pending.before().tutorial_finished()
                || account.wallet!=before_account.wallet || account.roster!=before_account.roster
                || account.roster_revision!=before_account.roster_revision
                || account.world_revision!=world_revision || locked.next_id!=current.next_id
            { return Err(E::InvalidRecord); }
            Ok((MysqlPinnedSkill179Receipt{role:role.clone(),account:account.clone(),change:pending.change()},
                SkillReturnAnchor{role,account,bytes}))
        })?;
        // The tuple was prepared before COMMIT, and only an actual successful
        // COMMIT reaches here. No fallible operation follows publication.
        session.returned = Some(next_anchor);
        Ok(receipt)
    }

    fn read_locked_on(
        &self,
        tx: &mut Transaction<'_>,
        realm: NativeRealmKey,
        caller: AccountId,
        id: CharacterId,
    ) -> Result<(ValidatedNativePinnedSkillPayload, Vec<u8>), MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        if realm != self.config.realm {
            return Err(E::WrongRealm);
        }
        let row: SqlRole = tx
            .exec_first_opt(ONE_ROLE_LOCKED, (realm.get(), id.get(), caller.get()))
            .map_err(|_| E::Unavailable)?
            .ok_or(E::RoleNotFound)?
            .map_err(|_| E::InvalidRecord)?;
        let bytes = row.10.clone().ok_or(E::InvalidRecord)?;
        let role = self.decode_role(row)?;
        if role.identity().owner != caller || role.identity().id != id {
            return Err(E::InvalidRecord);
        }
        Ok((role, bytes))
    }

    fn read_on(
        &self,
        tx: &mut Transaction<'_>,
        realm: NativeRealmKey,
        caller: AccountId,
        id: CharacterId,
    ) -> Result<ValidatedNativePinnedSkillPayload, MysqlPinnedSkillError> {
        use MysqlPinnedSkillError as E;
        if realm != self.config.realm {
            return Err(E::WrongRealm);
        }
        let row: SqlRole = tx
            .exec_first_opt(ONE_ROLE, (realm.get(), id.get(), caller.get()))
            .map_err(|_| E::Unavailable)?
            .ok_or(E::RoleNotFound)?
            .map_err(|_| E::InvalidRecord)?;
        let decoded = self.decode_role(row)?;
        if decoded.identity().owner != caller || decoded.identity().id != id {
            return Err(E::InvalidRecord);
        }
        Ok(decoded)
    }

    pub fn load_role(
        &self,
        realm: NativeRealmKey,
        profile_id: &str,
        caller: AccountId,
        id: CharacterId,
    ) -> Result<ValidatedNativePinnedSkillPayload, MysqlPinnedSkillError> {
        self.check_profile(profile_id)?;
        self.transaction(|tx| {
            use MysqlPinnedSkillError as E;
            if realm != self.config.realm { return Err(E::WrongRealm); }
            let mode: (u8, Vec<u8>, Vec<u8>) = tx.exec_first_opt(
                "SELECT name_mode,profile_id,profile_hash FROM pinned_skill_realms WHERE realm_id=? FOR UPDATE", (realm.get(),)
            ).map_err(|_| E::Unavailable)?.ok_or(E::InvalidRecord)?.map_err(|_| E::InvalidRecord)?;
            self.verify_mode(mode)?;
            let stored_owner: u64 = tx.exec_first_opt(
                "SELECT owner_id FROM pinned_skill_accounts WHERE realm_id=? AND owner_id=? FOR UPDATE",
                (realm.get(), caller.get())
            ).map_err(|_| E::Unavailable)?.ok_or(E::UnknownAccount)?.map_err(|_| E::InvalidRecord)?;
            if stored_owner != caller.get() { return Err(E::InvalidRecord); }
            self.read_on(tx, realm, caller, id)
        })
    }
}

fn ordinal_key(name: &NativeEncodedRoleName) -> Vec<u8> {
    name.comparison_key()
        .iter()
        .flat_map(|scalar| scalar.to_le_bytes())
        .collect()
}

fn profile_hash(profile: VerifiedNativeNameProfile) -> Result<[u8; 32], MysqlPinnedSkillError> {
    use MysqlPinnedSkillError as E;
    let (_, hash) = profile.id().rsplit_once(':').ok_or(E::ProfileMismatch)?;
    if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(E::ProfileMismatch);
    }
    let mut result = [0; 32];
    for (i, byte) in result.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&hash[2 * i..2 * i + 2], 16).map_err(|_| E::ProfileMismatch)?;
    }
    Ok(result)
}
