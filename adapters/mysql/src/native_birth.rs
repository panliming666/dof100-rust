//! Independent native birth fixture, never the legacy character adapter or a real account service.
use dof100_domain::{
    AccountId, CharacterId, NativeAsciiRoleName, NativeBirthCareer, NativeRealmKey,
    NativeRealmRosterView, NativeRosterAccount, NativeRosterCompleteness, NativeRosterError,
    NativeRosterMember, NativeRosterObservation, NativeRosterRequest,
    native_birth_candidate::{
        NativeBirthCandidate, NativeBirthCandidateError, plan_native_birth_candidate,
    },
};
use dof100_storage::native_birth_codec::{
    NativeBirthCodec, NativeBirthCodecError, ValidatedNativeBirthPayload,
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
    time::Duration,
};

const DB: &str = "dof100_rust_birth_test";
const USER: &str = "dof100_rust_birth_test";
const AUTH_USER: &str = "dof100_rust_birth_test@localhost";
const SCHEMA_VERSION: u32 = 5;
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
);
type SqlAccount = (u64, u64, Option<i32>, Option<u64>);
const ALL_ROLES: &str = "SELECT realm_id,role_id,owner_id,slot,raw_name,name_key,job,branch,role_revision,CASE WHEN OCTET_LENGTH(payload) BETWEEN 1 AND 65536 THEN payload ELSE NULL END FROM native_birth_roles WHERE realm_id=? ORDER BY role_id";
const ONE_ROLE: &str = "SELECT realm_id,role_id,owner_id,slot,raw_name,name_key,job,branch,role_revision,CASE WHEN OCTET_LENGTH(payload) BETWEEN 1 AND 65536 THEN payload ELSE NULL END FROM native_birth_roles WHERE realm_id=? AND role_id=? AND owner_id=?";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MysqlNativeBirthError {
    Unavailable,
    WrongRealm,
    UnknownAccount,
    UnknownWallet,
    WalletMismatch,
    Candidate(NativeBirthCandidateError),
    Roster(NativeRosterError),
    Codec(NativeBirthCodecError),
    InvalidRecord,
    AlreadyExists,
    RoleNotFound,
    CommitOutcomeUnknown,
}

pub struct SyntheticMysqlNativeBirthConfig {
    socket_dir: PathBuf,
    opts: Opts,
    generation: NonZeroU64,
    marker: [u8; 16],
    realm: NativeRealmKey,
}
impl SyntheticMysqlNativeBirthConfig {
    /// No host/port, arbitrary database, SQL or authentication input beyond
    /// the disposable fixture's password and independent marker.
    pub fn new(
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
        realm: NativeRealmKey,
    ) -> Result<Self, MysqlNativeBirthError> {
        use MysqlNativeBirthError as E;
        if password.is_empty() || password.len() > 256 || marker == [0; 16] {
            return Err(E::Unavailable);
        }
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
        })
    }
}
fn verified_socket(dir: &Path) -> Result<PathBuf, MysqlNativeBirthError> {
    use MysqlNativeBirthError as E;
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
pub struct MysqlBirthWalletObservation {
    realm: NativeRealmKey,
    owner: AccountId,
    amount: i32,
    revision: u64,
}
impl MysqlBirthWalletObservation {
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
pub struct MysqlBirthAccountObservation {
    pub realm: NativeRealmKey,
    pub owner: AccountId,
    pub world_revision: u64,
    pub roster_revision: u64,
    pub wallet: Option<MysqlBirthWalletObservation>,
    pub roster: Vec<NativeRosterMember>,
}

/// The SQL payload has been read from the scoped row within the transaction;
/// only a successful actual COMMIT returns this receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MysqlNativeBirthReceipt {
    pub role: ValidatedNativeBirthPayload,
    pub account: MysqlBirthAccountObservation,
    pub roster_index: u16,
    pub next_id: u32,
}

struct LockedRealm {
    view: NativeRealmRosterView,
    revision: u64,
    next_id: u32,
    accounts: BTreeMap<AccountId, (u64, Option<MysqlBirthWalletObservation>)>,
}
impl LockedRealm {
    fn observe(
        &self,
        realm: NativeRealmKey,
        owner: AccountId,
    ) -> Result<MysqlBirthAccountObservation, MysqlNativeBirthError> {
        use MysqlNativeBirthError as E;
        let (roster_revision, wallet) = self
            .accounts
            .get(&owner)
            .copied()
            .ok_or(E::UnknownAccount)?;
        let roster = self
            .view
            .observe_account_roster(realm, owner)
            .map_err(E::Roster)?;
        Ok(MysqlBirthAccountObservation {
            realm,
            owner,
            world_revision: self.revision,
            roster_revision,
            wallet,
            roster,
        })
    }
}

pub struct MysqlNativeBirthRepository {
    config: SyntheticMysqlNativeBirthConfig,
    codec: NativeBirthCodec,
}
impl MysqlNativeBirthRepository {
    pub fn open(config: SyntheticMysqlNativeBirthConfig) -> Result<Self, MysqlNativeBirthError> {
        let store = Self {
            codec: NativeBirthCodec::new(config.generation),
            config,
        };
        drop(store.connect_verified()?);
        Ok(store)
    }

    fn connect_verified(&self) -> Result<Conn, MysqlNativeBirthError> {
        use MysqlNativeBirthError as E;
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
            || scope.5 < 131072
            || scope.6 != 1
        {
            return Err(E::Unavailable);
        }
        let tables: u64 = conn.exec_first_opt(
            "SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA=? AND TABLE_NAME IN ('native_birth_schema','native_birth_realms','native_birth_accounts','native_birth_roles') AND ENGINE='InnoDB'",
            (DB,)
        ).map_err(|_| E::Unavailable)?.ok_or(E::Unavailable)?.map_err(|_| E::Unavailable)?;
        let marker: (u32, u64, Option<Vec<u8>>) = conn.exec_first_opt(
            "SELECT schema_version,rules_generation,CASE WHEN OCTET_LENGTH(marker)=16 THEN marker ELSE NULL END FROM native_birth_schema WHERE singleton=1",
            ()
        ).map_err(|_| E::Unavailable)?.ok_or(E::Unavailable)?.map_err(|_| E::Unavailable)?;
        if tables != 4
            || marker.0 != SCHEMA_VERSION
            || marker.1 != self.config.generation.get()
            || marker.2.as_deref() != Some(self.config.marker.as_slice())
        {
            return Err(E::Unavailable);
        }
        Ok(conn)
    }

    fn transaction<T>(
        &self,
        op: impl FnOnce(&mut Transaction<'_>) -> Result<T, MysqlNativeBirthError>,
    ) -> Result<T, MysqlNativeBirthError> {
        use MysqlNativeBirthError as E;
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
    ) -> Result<ValidatedNativeBirthPayload, MysqlNativeBirthError> {
        use MysqlNativeBirthError as E;
        let (realm, id, owner, slot, raw, key, job, branch, revision, payload) = row;
        if realm != self.config.realm.get() {
            return Err(E::InvalidRecord);
        }
        let name = NativeAsciiRoleName::new(&raw).map_err(E::Roster)?;
        if name.comparison_key().as_bytes() != key.as_slice() {
            return Err(E::InvalidRecord);
        }
        let career = NativeBirthCareer::from_raw_creation(job, branch).map_err(E::Roster)?;
        if career.branch() != branch {
            return Err(E::InvalidRecord);
        }
        let identity = NativeRosterMember {
            realm: self.config.realm,
            id: CharacterId::new(id).map_err(|_| E::InvalidRecord)?,
            owner: AccountId::new(owner).map_err(|_| E::InvalidRecord)?,
            slot,
            name,
            birth_career: career,
        };
        self.codec
            .decode(&payload.ok_or(E::InvalidRecord)?, &identity, revision)
            .map_err(E::Codec)
    }

    fn lock_realm(
        &self,
        tx: &mut Transaction<'_>,
        realm: NativeRealmKey,
        caller: AccountId,
    ) -> Result<LockedRealm, MysqlNativeBirthError> {
        use MysqlNativeBirthError as E;
        if realm != self.config.realm {
            return Err(E::WrongRealm);
        }
        // Global realm writer serialization across all repository instances.
        let (revision, next_id, configured_max): (u64, u32, i32) = tx.exec_first_opt(
            "SELECT world_revision,next_id,configured_max FROM native_birth_realms WHERE realm_id=? FOR UPDATE", (realm.get(),)
        ).map_err(|_| E::Unavailable)?.ok_or(E::InvalidRecord)?.map_err(|_| E::InvalidRecord)?;
        // Existing account row and wallet are locked before loading the complete roster.
        let locked: SqlAccount = tx.exec_first_opt(
            "SELECT owner_id,roster_revision,cera_amount,wallet_revision FROM native_birth_accounts WHERE realm_id=? AND owner_id=? FOR UPDATE",
            (realm.get(), caller.get())
        ).map_err(|_| E::Unavailable)?.ok_or(E::UnknownAccount)?.map_err(|_| E::InvalidRecord)?;
        let rows = tx.exec_iter(
            "SELECT owner_id,roster_revision,cera_amount,wallet_revision FROM native_birth_accounts WHERE realm_id=? ORDER BY owner_id",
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
                    Some(MysqlBirthWalletObservation {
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
        let view = NativeRealmRosterView::new_trusted(NativeRosterObservation {
            completeness: NativeRosterCompleteness::CompleteClosedAsciiSyntheticRealm,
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
        caller: AccountId,
    ) -> Result<MysqlBirthAccountObservation, MysqlNativeBirthError> {
        self.transaction(|tx| self.lock_realm(tx, realm, caller)?.observe(realm, caller))
    }

    pub fn plan_birth(
        &self,
        caller: AccountId,
        request: &NativeRosterRequest,
        trusted_utc_seconds: i64,
    ) -> Result<NativeBirthCandidate, MysqlNativeBirthError> {
        self.transaction(|tx| {
            let state = self.lock_realm(tx, request.realm, caller)?;
            plan_native_birth_candidate(&state.view, caller, request, trusted_utc_seconds)
                .map_err(MysqlNativeBirthError::Candidate)
        })
    }

    pub fn commit_birth(
        &self,
        caller: AccountId,
        candidate: &NativeBirthCandidate,
        expected_wallet: Option<MysqlBirthWalletObservation>,
    ) -> Result<MysqlNativeBirthReceipt, MysqlNativeBirthError> {
        use MysqlNativeBirthError as E;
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
            let payload = self.codec.prepare_uncommitted(candidate).map_err(E::Codec)?;
            tx.exec_drop(
                "INSERT INTO native_birth_roles (realm_id,role_id,owner_id,slot,raw_name,name_key,job,branch,role_revision,payload) VALUES (?,?,?,?,?,?,?,?,?,?)",
                (identity.realm.get(), identity.id.get(), identity.owner.get(), identity.slot, identity.name.raw().as_bytes(), identity.name.comparison_key().as_bytes(), identity.birth_career.job(), identity.birth_career.branch(), 0_u64, payload)
            ).map_err(|err| match err {
                mysql::Error::MySqlError(e) if e.code == 1062 => E::AlreadyExists,
                _ => E::Unavailable,
            })?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            tx.exec_drop(
                "UPDATE native_birth_accounts SET roster_revision=? WHERE realm_id=? AND owner_id=? AND roster_revision=? AND cera_amount=? AND wallet_revision=?",
                (allocation.proposed_account_revision(), identity.realm.get(), caller.get(), observation.roster_revision, wallet.amount, wallet.revision)
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            tx.exec_drop(
                "UPDATE native_birth_realms SET next_id=?,world_revision=? WHERE realm_id=? AND next_id=? AND world_revision=?",
                (allocation.proposed_next_id(), allocation.proposed_world_revision(), identity.realm.get(), current.next_id, current.revision)
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::InvalidRecord); }
            let locked = self.lock_realm(tx, identity.realm, caller)?;
            let account = locked.observe(identity.realm, caller)?;
            let role = self.read_on(tx, identity.realm, caller, identity.id)?;
            if role.identity() != identity || role.profile() != candidate.profile() || role.items() != candidate.items()
                || account.roster != allocation.ordered_account_roster()
                || account.roster.get(usize::from(allocation.roster_index())) != Some(identity)
                || account.wallet != Some(wallet)
                || locked.next_id != allocation.proposed_next_id()
                || account.world_revision != allocation.proposed_world_revision()
                || account.roster_revision != allocation.proposed_account_revision()
            {
                return Err(E::InvalidRecord);
            }
            Ok(MysqlNativeBirthReceipt { role, account, roster_index: allocation.roster_index(), next_id: locked.next_id })
        })
    }

    fn read_on(
        &self,
        tx: &mut Transaction<'_>,
        realm: NativeRealmKey,
        caller: AccountId,
        id: CharacterId,
    ) -> Result<ValidatedNativeBirthPayload, MysqlNativeBirthError> {
        use MysqlNativeBirthError as E;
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
        caller: AccountId,
        id: CharacterId,
    ) -> Result<ValidatedNativeBirthPayload, MysqlNativeBirthError> {
        self.transaction(|tx| {
            use MysqlNativeBirthError as E;
            if realm != self.config.realm { return Err(E::WrongRealm); }
            let _: u64 = tx.exec_first_opt(
                "SELECT world_revision FROM native_birth_realms WHERE realm_id=? FOR UPDATE", (realm.get(),)
            ).map_err(|_| E::Unavailable)?.ok_or(E::InvalidRecord)?.map_err(|_| E::InvalidRecord)?;
            let stored_owner: u64 = tx.exec_first_opt(
                "SELECT owner_id FROM native_birth_accounts WHERE realm_id=? AND owner_id=? FOR UPDATE",
                (realm.get(), caller.get())
            ).map_err(|_| E::Unavailable)?.ok_or(E::UnknownAccount)?.map_err(|_| E::InvalidRecord)?;
            if stored_owner != caller.get() { return Err(E::InvalidRecord); }
            self.read_on(tx, realm, caller, id)
        })
    }
}
