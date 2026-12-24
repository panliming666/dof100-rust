//! Independent pinned-profile native live fixture, never the legacy character adapter or a real account service.
use dof100_domain::{
    AccountId, CharacterId, NativeBirthCareer, NativeRealmKey, NativeRosterAccount,
    native_encoded_name::{
        NativeEncodedNameError, NativeEncodedRoleName, VerifiedNativeNameProfile,
    },
    native_pinned_birth_candidate::{
        NativePinnedBirthCandidate, NativePinnedBirthCandidateError,
        plan_native_pinned_birth_candidate,
    },
    native_pinned_roster::{
        NativePinnedRosterCompleteness, NativePinnedRosterError, NativePinnedRosterMember,
        NativePinnedRosterObservation, NativePinnedRosterRequest, NativePinnedRosterView,
    },
    native_starter_move::{StarterMoveReceipt, StarterMoveRequest},
    native_tutorial::{
        NativeTutorialRun, PendingTutorialCompletion, TutorialError, TutorialRoute, TutorialScope,
    },
};
use dof100_storage::{
    native_pinned_birth_codec::{NativePinnedBirthCodec, NativePinnedBirthCodecError},
    native_pinned_live_codec::{
        NativePinnedLiveCodec, NativePinnedLiveCodecError, NativePinnedLiveSelection,
        NativePinnedLiveTransitionError, PendingNativePinnedStarterMove,
        ValidatedNativePinnedLivePayload,
    },
};
use mysql::{
    Conn, IsolationLevel, LocalInfileHandler, Opts, OptsBuilder, Transaction, TxOpts,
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

const DB: &str = "dof100_rust_pinned_live_test";
const USER: &str = "dof100_rust_pinned_live_test";
const AUTH_USER: &str = "dof100_rust_pinned_live_test@localhost";
const SCHEMA_VERSION: u32 = 7;
const PINNED_NAME_MODE: u8 = 3;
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
const ALL_ROLES: &str = "SELECT realm_id,role_id,owner_id,slot,raw_name,name_key,job,branch,role_revision,CASE WHEN OCTET_LENGTH(birth_payload) BETWEEN 1 AND 65535 THEN birth_payload ELSE NULL END,CASE WHEN OCTET_LENGTH(live_payload) BETWEEN 1 AND 131072 THEN live_payload ELSE NULL END FROM pinned_live_roles WHERE realm_id=? ORDER BY role_id";
const ONE_ROLE: &str = "SELECT realm_id,role_id,owner_id,slot,raw_name,name_key,job,branch,role_revision,CASE WHEN OCTET_LENGTH(birth_payload) BETWEEN 1 AND 65535 THEN birth_payload ELSE NULL END,CASE WHEN OCTET_LENGTH(live_payload) BETWEEN 1 AND 131072 THEN live_payload ELSE NULL END FROM pinned_live_roles WHERE realm_id=? AND role_id=? AND owner_id=?";
const ONE_ROLE_LOCKED: &str = "SELECT realm_id,role_id,owner_id,slot,raw_name,name_key,job,branch,role_revision,CASE WHEN OCTET_LENGTH(birth_payload) BETWEEN 1 AND 65535 THEN birth_payload ELSE NULL END,CASE WHEN OCTET_LENGTH(live_payload) BETWEEN 1 AND 131072 THEN live_payload ELSE NULL END FROM pinned_live_roles WHERE realm_id=? AND role_id=? AND owner_id=? FOR UPDATE";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MysqlPinnedLiveError {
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
    LiveCodec(NativePinnedLiveCodecError),
    Transition(NativePinnedLiveTransitionError),
    Tutorial(TutorialError),
    WrongRepository,
    NotSettled,
    StaleRole,
    InvalidRecord,
    AlreadyExists,
    RoleNotFound,
    CommitOutcomeUnknown,
}

pub struct SyntheticMysqlPinnedLiveConfig {
    socket_dir: PathBuf,
    opts: Opts,
    generation: NonZeroU64,
    marker: [u8; 16],
    realm: NativeRealmKey,
    profile: VerifiedNativeNameProfile,
}
impl SyntheticMysqlPinnedLiveConfig {
    /// No host/port, arbitrary database, SQL or authentication input beyond
    /// the disposable fixture's password and independent marker.
    pub fn new(
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
        realm: NativeRealmKey,
        profile_id: &str,
    ) -> Result<Self, MysqlPinnedLiveError> {
        use MysqlPinnedLiveError as E;
        if password.is_empty() || password.len() > 256 || marker == [0; 16] {
            return Err(E::Unavailable);
        }
        let profile = VerifiedNativeNameProfile::require(profile_id).map_err(E::Profile)?;
        let socket = verified_socket(socket_dir)?;
        let opts = OptsBuilder::new()
            .socket(Some(socket.to_str().ok_or(E::Unavailable)?))
            .prefer_socket(false)
            .db_name(Some(DB))
            .user(Some(USER))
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
            socket_dir: socket_dir.to_owned(),
            opts,
            generation,
            marker,
            realm,
            profile,
        })
    }
}
fn verified_socket(dir: &Path) -> Result<PathBuf, MysqlPinnedLiveError> {
    use MysqlPinnedLiveError as E;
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
pub struct MysqlPinnedLiveWalletObservation {
    profile: VerifiedNativeNameProfile,
    realm: NativeRealmKey,
    owner: AccountId,
    amount: i32,
    revision: u64,
}
impl MysqlPinnedLiveWalletObservation {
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
pub struct MysqlPinnedLiveAccountObservation {
    pub profile: VerifiedNativeNameProfile,
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub world_revision: u64,
    pub roster_revision: u64,
    pub wallet: Option<MysqlPinnedLiveWalletObservation>,
    pub roster: Vec<NativePinnedRosterMember>,
}

/// The SQL payload has been read from the scoped row within the transaction;
/// only a successful actual COMMIT returns this receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MysqlPinnedLiveBirthReceipt {
    role: ValidatedNativePinnedLivePayload,
    account: MysqlPinnedLiveAccountObservation,
    roster_index: u16,
    next_id: u32,
}
impl MysqlPinnedLiveBirthReceipt {
    pub fn role(&self) -> &ValidatedNativePinnedLivePayload {
        &self.role
    }
    pub fn account(&self) -> &MysqlPinnedLiveAccountObservation {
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
pub struct MysqlPinnedLiveMoveReceipt {
    role: ValidatedNativePinnedLivePayload,
    account: MysqlPinnedLiveAccountObservation,
    previous_role_revision: u64,
    movement: StarterMoveReceipt,
}
impl MysqlPinnedLiveMoveReceipt {
    pub fn role(&self) -> &ValidatedNativePinnedLivePayload {
        &self.role
    }
    pub fn account(&self) -> &MysqlPinnedLiveAccountObservation {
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
pub struct MysqlPinnedLiveMoveProposal {
    pending: PendingNativePinnedStarterMove,
    account: MysqlPinnedLiveAccountObservation,
}
impl MysqlPinnedLiveMoveProposal {
    pub fn pending(&self) -> &PendingNativePinnedStarterMove {
        &self.pending
    }
    pub fn account(&self) -> &MysqlPinnedLiveAccountObservation {
        &self.account
    }
}

/// Selected ordinary tutorial role and trusted host-allocated run ID.
/// Role revision and the local run observation revision are independent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MysqlPinnedLiveTutorialStart {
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
pub struct MysqlPinnedLiveTutorialSession<'a> {
    repository: &'a MysqlPinnedLiveRepository,
    selection: NativePinnedLiveSelection,
    account: MysqlPinnedLiveAccountObservation,
    before: ValidatedNativePinnedLivePayload,
    before_bytes: Vec<u8>,
    token: Arc<()>,
    origin: TutorialScope,
    run: NativeTutorialRun,
    settled: Option<PendingTutorialCompletion>,
}
impl MysqlPinnedLiveTutorialSession<'_> {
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
    ) -> Result<(), MysqlPinnedLiveError> {
        self.run
            .observe_loaded(scope, map, x, y)
            .map_err(MysqlPinnedLiveError::Tutorial)
    }

    /// Independent trusted combat observation, not a raw death/leave packet.
    /// This prepares a sealed run candidate, not a persistent write.
    pub fn observe_settlement(
        &mut self,
        scope: TutorialScope,
        map: u32,
        defeated: &[u16],
    ) -> Result<(), MysqlPinnedLiveError> {
        let candidate = self
            .run
            .observe_settlement(scope, map, defeated)
            .map_err(MysqlPinnedLiveError::Tutorial)?;
        self.settled = Some(candidate);
        Ok(())
    }
}

/// Actual successful SQL commit; session binding is not transferable to
/// another run/repository. No original return packet or XP/reward is issued.
pub struct MysqlPinnedLiveTutorialReceipt<'a> {
    repository: &'a MysqlPinnedLiveRepository,
    token: Arc<()>,
    candidate: PendingTutorialCompletion,
    settled_scope: TutorialScope,
    role: ValidatedNativePinnedLivePayload,
    account: MysqlPinnedLiveAccountObservation,
    previous_role_revision: u64,
}
impl MysqlPinnedLiveTutorialReceipt<'_> {
    pub fn role(&self) -> &ValidatedNativePinnedLivePayload {
        &self.role
    }
    pub fn account(&self) -> &MysqlPinnedLiveAccountObservation {
        &self.account
    }
    pub fn previous_role_revision(&self) -> u64 {
        self.previous_role_revision
    }

    pub fn belongs_to(&self, session: &MysqlPinnedLiveTutorialSession<'_>) -> bool {
        std::ptr::eq(self.repository, session.repository)
            && Arc::ptr_eq(&self.token, &session.token)
            && session.settled == Some(self.candidate)
            && session.scope() == self.settled_scope
            && session.before.revision() == self.previous_role_revision
            && session.before.identity() == self.role.identity()
            && self.role.tutorial_finished()
    }
}

struct LockedRealm {
    view: NativePinnedRosterView,
    revision: u64,
    next_id: u32,
    accounts: BTreeMap<AccountId, (u64, Option<MysqlPinnedLiveWalletObservation>)>,
}
impl LockedRealm {
    fn observe(
        &self,
        realm: NativeRealmKey,
        owner: AccountId,
    ) -> Result<MysqlPinnedLiveAccountObservation, MysqlPinnedLiveError> {
        use MysqlPinnedLiveError as E;
        let (roster_revision, wallet) = self
            .accounts
            .get(&owner)
            .copied()
            .ok_or(E::UnknownAccount)?;
        let roster = self
            .view
            .observe_account_roster(realm, self.view.profile().id(), owner)
            .map_err(E::Roster)?;
        Ok(MysqlPinnedLiveAccountObservation {
            profile: self.view.profile(),
            realm,
            owner,
            world_revision: self.revision,
            roster_revision,
            wallet,
            roster,
        })
    }
}

pub struct MysqlPinnedLiveRepository {
    config: SyntheticMysqlPinnedLiveConfig,
    birth_codec: NativePinnedBirthCodec,
    live_codec: NativePinnedLiveCodec,
}
impl MysqlPinnedLiveRepository {
    pub fn open(config: SyntheticMysqlPinnedLiveConfig) -> Result<Self, MysqlPinnedLiveError> {
        let store = Self {
            birth_codec: NativePinnedBirthCodec::new(config.generation, config.profile.id())
                .map_err(MysqlPinnedLiveError::BirthCodec)?,
            live_codec: NativePinnedLiveCodec::new(config.generation, config.profile.id())
                .map_err(MysqlPinnedLiveError::LiveCodec)?,
            config,
        };
        drop(store.connect_verified()?);
        Ok(store)
    }

    fn connect_verified(&self) -> Result<Conn, MysqlPinnedLiveError> {
        use MysqlPinnedLiveError as E;
        let socket = verified_socket(&self.config.socket_dir)?;
        if socket.to_str() != self.config.opts.get_socket() {
            return Err(E::Unavailable);
        }
        let mut conn = Conn::new(self.config.opts.clone()).map_err(|_| E::Unavailable)?;
        let scope: (String, String, String, u64, u64, u64, u64) = conn.query_first_opt(
            "SELECT DATABASE(),CURRENT_USER(),VERSION(),CAST(@@GLOBAL.local_infile AS UNSIGNED),CAST(@@GLOBAL.skip_networking AS UNSIGNED),CAST(@@SESSION.max_allowed_packet AS UNSIGNED),CAST(@@SESSION.autocommit AS UNSIGNED)"
        ).map_err(|_| E::Unavailable)?.ok_or(E::Unavailable)?.map_err(|_| E::Unavailable)?;
        if scope.0 != DB
            || scope.1 != AUTH_USER
            || !scope.2.starts_with("8.4.")
            || scope.3 != 0
            || scope.4 != 1
            || scope.5 < 262144
            || scope.6 != 1
        {
            return Err(E::Unavailable);
        }
        let tables: u64 = conn.exec_first_opt(
            "SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA=? AND TABLE_NAME IN ('pinned_live_schema','pinned_live_realms','pinned_live_accounts','pinned_live_roles') AND ENGINE='InnoDB'",
            (DB,)
        ).map_err(|_| E::Unavailable)?.ok_or(E::Unavailable)?.map_err(|_| E::Unavailable)?;
        let marker: (u32, u64, Option<Vec<u8>>) = conn.exec_first_opt(
            "SELECT schema_version,rules_generation,CASE WHEN OCTET_LENGTH(marker)=16 THEN marker ELSE NULL END FROM pinned_live_schema WHERE singleton=1",
            ()
        ).map_err(|_| E::Unavailable)?.ok_or(E::Unavailable)?.map_err(|_| E::Unavailable)?;
        if tables != 4
            || marker.0 != SCHEMA_VERSION
            || marker.1 != self.config.generation.get()
            || marker.2.as_deref() != Some(self.config.marker.as_slice())
        {
            return Err(E::Unavailable);
        }
        let mode: (u8, Vec<u8>, Vec<u8>) = conn
            .exec_first_opt(
                "SELECT name_mode,profile_id,profile_hash FROM pinned_live_realms WHERE realm_id=?",
                (self.config.realm.get(),),
            )
            .map_err(|_| E::Unavailable)?
            .ok_or(E::InvalidRecord)?
            .map_err(|_| E::InvalidRecord)?;
        self.verify_mode(mode)?;
        Ok(conn)
    }

    fn verify_mode(&self, mode: (u8, Vec<u8>, Vec<u8>)) -> Result<(), MysqlPinnedLiveError> {
        let (kind, id, hash) = mode;
        if kind != PINNED_NAME_MODE
            || id.as_slice() != self.config.profile.id().as_bytes()
            || hash.as_slice() != profile_hash(self.config.profile)?.as_slice()
        {
            return Err(MysqlPinnedLiveError::ProfileMismatch);
        }
        Ok(())
    }

    fn check_profile(&self, profile_id: &str) -> Result<(), MysqlPinnedLiveError> {
        if profile_id != self.config.profile.id() {
            return Err(MysqlPinnedLiveError::ProfileMismatch);
        }
        Ok(())
    }

    fn transaction<T>(
        &self,
        op: impl FnOnce(&mut Transaction<'_>) -> Result<T, MysqlPinnedLiveError>,
    ) -> Result<T, MysqlPinnedLiveError> {
        use MysqlPinnedLiveError as E;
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
                tx.rollback().map_err(|_| E::Unavailable)?;
                Err(error)
            }
        }
    }

    fn decode_role(
        &self,
        row: SqlRole,
    ) -> Result<ValidatedNativePinnedLivePayload, MysqlPinnedLiveError> {
        use MysqlPinnedLiveError as E;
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
        let live = self
            .live_codec
            .decode(&live_payload.ok_or(E::InvalidRecord)?, &identity, revision)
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
    ) -> Result<LockedRealm, MysqlPinnedLiveError> {
        use MysqlPinnedLiveError as E;
        if realm != self.config.realm {
            return Err(E::WrongRealm);
        }
        // Global realm writer serialization across all repository instances.
        let (revision, next_id, configured_max, mode, profile_id, hash): (u64, u32, i32, u8, Vec<u8>, Vec<u8>) = tx.exec_first_opt(
            "SELECT world_revision,next_id,configured_max,name_mode,profile_id,profile_hash FROM pinned_live_realms WHERE realm_id=? FOR UPDATE", (realm.get(),)
        ).map_err(|_| E::Unavailable)?.ok_or(E::InvalidRecord)?.map_err(|_| E::InvalidRecord)?;
        self.verify_mode((mode, profile_id, hash))?;
        // Existing account row and wallet are locked before loading the complete roster.
        let locked: SqlAccount = tx.exec_first_opt(
            "SELECT owner_id,roster_revision,cera_amount,wallet_revision FROM pinned_live_accounts WHERE realm_id=? AND owner_id=? FOR UPDATE",
            (realm.get(), caller.get())
        ).map_err(|_| E::Unavailable)?.ok_or(E::UnknownAccount)?.map_err(|_| E::InvalidRecord)?;
        let rows = tx.exec_iter(
            "SELECT owner_id,roster_revision,cera_amount,wallet_revision FROM pinned_live_accounts WHERE realm_id=? ORDER BY owner_id",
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
                    Some(MysqlPinnedLiveWalletObservation {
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
        let live = accounts.get(&caller).ok_or(E::UnknownAccount)?;
        let live_wallet = live.1;
        if locked
            != (
                caller.get(),
                live.0,
                live_wallet.map(|w| w.amount),
                live_wallet.map(|w| w.revision),
            )
        {
            return Err(E::InvalidRecord);
        }
        let mut members = Vec::new();
        for next in tx
            .exec_iter(ALL_ROLES, (realm.get(),))
            .map_err(|_| E::Unavailable)?
        {
            let row: SqlRole = mysql::from_row_opt(next.map_err(|_| E::Unavailable)?)
                .map_err(|_| E::InvalidRecord)?;
            members.push(self.decode_role(row)?.identity().clone());
        }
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
    ) -> Result<MysqlPinnedLiveAccountObservation, MysqlPinnedLiveError> {
        self.check_profile(profile_id)?;
        self.transaction(|tx| self.lock_realm(tx, realm, caller)?.observe(realm, caller))
    }

    pub fn plan_birth(
        &self,
        caller: AccountId,
        request: &NativePinnedRosterRequest,
        trusted_utc_seconds: i64,
    ) -> Result<NativePinnedBirthCandidate, MysqlPinnedLiveError> {
        self.check_profile(&request.profile_id)?;
        self.transaction(|tx| {
            let state = self.lock_realm(tx, request.realm, caller)?;
            plan_native_pinned_birth_candidate(&state.view, caller, request, trusted_utc_seconds)
                .map_err(MysqlPinnedLiveError::Candidate)
        })
    }

    pub fn commit_birth(
        &self,
        caller: AccountId,
        candidate: &NativePinnedBirthCandidate,
        expected_wallet: Option<MysqlPinnedLiveWalletObservation>,
    ) -> Result<MysqlPinnedLiveBirthReceipt, MysqlPinnedLiveError> {
        use MysqlPinnedLiveError as E;
        self.check_profile(&candidate.request().profile_id)?;
        self.transaction(|tx| {
            let request = candidate.request();
            let current = self.lock_realm(tx, request.realm, caller)?;
            candidate.revalidate(&current.view, caller, request).map_err(E::Candidate)?;
            let observation = current.observe(request.realm, caller)?;
            let wallet = observation.wallet.ok_or(E::UnknownWallet)?;
            if expected_wallet != Some(wallet) {
                return Err(E::WalletMismatch);
            }
            let allocation = candidate.allocation();
            let identity = allocation.member();
            let prepared = self.live_codec.prepare_uncommitted_birth(candidate).map_err(E::LiveCodec)?;
            tx.exec_drop(
                "INSERT INTO pinned_live_roles (realm_id,role_id,owner_id,slot,raw_name,name_key,job,branch,role_revision,birth_payload,live_payload) VALUES (?,?,?,?,?,?,?,?,?,?,?)",
                (identity.realm.get(), identity.id.get(), identity.owner.get(), identity.slot, identity.name.raw(), ordinal_key(&identity.name), identity.birth_career.job(), identity.birth_career.branch(), 0_u64, prepared.birth_bytes(), prepared.live_bytes())
            ).map_err(|err| match err {
                mysql::Error::MySqlError(e) if e.code == 1062 => E::AlreadyExists,
                _ => E::Unavailable,
            })?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            tx.exec_drop(
                "UPDATE pinned_live_accounts SET roster_revision=? WHERE realm_id=? AND owner_id=? AND roster_revision=? AND cera_amount=? AND wallet_revision=?",
                (allocation.proposed_account_revision(), identity.realm.get(), caller.get(), observation.roster_revision, wallet.amount, wallet.revision)
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            tx.exec_drop(
                "UPDATE pinned_live_realms SET next_id=?,world_revision=? WHERE realm_id=? AND next_id=? AND world_revision=?",
                (allocation.proposed_next_id(), allocation.proposed_world_revision(), identity.realm.get(), current.next_id, current.revision)
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            let locked = self.lock_realm(tx, identity.realm, caller)?;
            let account = locked.observe(identity.realm, caller)?;
            let role = self.read_on(tx, identity.realm, caller, identity.id)?;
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
            Ok(MysqlPinnedLiveBirthReceipt { role, account, roster_index: allocation.roster_index(), next_id: locked.next_id })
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
    ) -> Result<MysqlPinnedLiveMoveProposal, MysqlPinnedLiveError> {
        use MysqlPinnedLiveError as E;
        self.check_profile(profile_id)?;
        if caller != selection.owner {
            return Err(E::Transition(NativePinnedLiveTransitionError::WrongScope));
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
            Ok(MysqlPinnedLiveMoveProposal { pending, account })
        })
    }

    /// Reacquire actual DB locks, compare before bytes and account/realm
    /// observation, rederive the legal transition and update role+world only.
    pub fn commit_starter_move(
        &self,
        caller: AccountId,
        profile_id: &str,
        proposal: &MysqlPinnedLiveMoveProposal,
    ) -> Result<MysqlPinnedLiveMoveReceipt, MysqlPinnedLiveError> {
        use MysqlPinnedLiveError as E;
        self.check_profile(profile_id)?;
        let pending = &proposal.pending;
        let selection = pending.selection();
        if caller != selection.owner {
            return Err(E::Transition(NativePinnedLiveTransitionError::WrongScope));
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
                "UPDATE pinned_live_roles SET role_revision=?,live_payload=? WHERE realm_id=? AND owner_id=? AND role_id=? AND role_revision=? AND live_payload=?",
                (pending.after().revision(), pending.after_bytes(), selection.realm.get(), caller.get(),
                    selection.character.get(), selection.expected_role_revision, pending.before_bytes())
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            // The fixture's trigger deliberately rejects this step after a
            // role UPDATE for one test account; rollback covers both tables.
            tx.exec_drop(
                "UPDATE pinned_live_realms SET world_revision=? WHERE realm_id=? AND world_revision=? AND next_id=?",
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
            Ok(MysqlPinnedLiveMoveReceipt {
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
        request: MysqlPinnedLiveTutorialStart,
    ) -> Result<MysqlPinnedLiveTutorialSession<'_>, MysqlPinnedLiveError> {
        use MysqlPinnedLiveError as E;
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
                    NativePinnedLiveTransitionError::AlreadyFinished,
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
            Ok(MysqlPinnedLiveTutorialSession {
                repository: self,
                selection,
                account,
                before,
                before_bytes,
                token: Arc::new(()),
                origin,
                run,
                settled: None,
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
        session: &MysqlPinnedLiveTutorialSession<'a>,
    ) -> Result<MysqlPinnedLiveTutorialReceipt<'a>, MysqlPinnedLiveError> {
        use MysqlPinnedLiveError as E;
        self.check_profile(profile_id)?;
        if !std::ptr::eq(self, session.repository) {
            return Err(E::WrongRepository);
        }
        let selection = session.selection;
        if selection.realm != realm || selection.owner != caller {
            return Err(E::Transition(NativePinnedLiveTransitionError::WrongScope));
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
                "UPDATE pinned_live_roles SET role_revision=?,live_payload=? WHERE realm_id=? AND owner_id=? AND role_id=? AND role_revision=? AND live_payload=?",
                (pending.after().revision(), pending.after_bytes(), realm.get(), caller.get(), selection.character.get(),
                 selection.expected_role_revision, pending.before_bytes())
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            tx.exec_drop(
                "UPDATE pinned_live_realms SET world_revision=? WHERE realm_id=? AND world_revision=? AND next_id=?",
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
            Ok(MysqlPinnedLiveTutorialReceipt {
                repository: self, token: Arc::clone(&session.token), candidate,
                settled_scope: pending.settled_scope(),
                role, account, previous_role_revision: selection.expected_role_revision,
            })
        })
    }

    fn read_locked_on(
        &self,
        tx: &mut Transaction<'_>,
        realm: NativeRealmKey,
        caller: AccountId,
        id: CharacterId,
    ) -> Result<(ValidatedNativePinnedLivePayload, Vec<u8>), MysqlPinnedLiveError> {
        use MysqlPinnedLiveError as E;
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
    ) -> Result<ValidatedNativePinnedLivePayload, MysqlPinnedLiveError> {
        use MysqlPinnedLiveError as E;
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
    ) -> Result<ValidatedNativePinnedLivePayload, MysqlPinnedLiveError> {
        self.check_profile(profile_id)?;
        self.transaction(|tx| {
            use MysqlPinnedLiveError as E;
            if realm != self.config.realm { return Err(E::WrongRealm); }
            let mode: (u8, Vec<u8>, Vec<u8>) = tx.exec_first_opt(
                "SELECT name_mode,profile_id,profile_hash FROM pinned_live_realms WHERE realm_id=? FOR UPDATE", (realm.get(),)
            ).map_err(|_| E::Unavailable)?.ok_or(E::InvalidRecord)?.map_err(|_| E::InvalidRecord)?;
            self.verify_mode(mode)?;
            let stored_owner: u64 = tx.exec_first_opt(
                "SELECT owner_id FROM pinned_live_accounts WHERE realm_id=? AND owner_id=? FOR UPDATE",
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

fn profile_hash(profile: VerifiedNativeNameProfile) -> Result<[u8; 32], MysqlPinnedLiveError> {
    use MysqlPinnedLiveError as E;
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
