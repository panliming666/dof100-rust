//! 仅用于独立、显式授权的 Unix socket 合成 MySQL 8.4 角色仓储。
//! 不开放 SQL、网络监听、库初始化或 C# 存档导入。
use dof100_domain::{
    AccountCargoHeader, AccountId, Character, CharacterId, InventoryRules, QuestCatalog,
};
use dof100_storage::{
    AccountCargoOpenRequest, AccountCargoReceipt, AccountCargoRepository,
    AccountCargoTransactionError, CharacterGoldTransferRepository, CharacterNativeBagRepository,
    CharacterNativeWearRepository, CharacterRepository, CharacterVersion, GoldTransfer,
    MAX_SNAPSHOT_BYTES, SnapshotCodec, StoreError, TransferError, TransferReceipt,
    VersionedAccountCargo, VersionedCharacter,
};
use mysql::prelude::Queryable;
use mysql::{Conn, IsolationLevel, LocalInfileHandler, Opts, OptsBuilder, Transaction, TxOpts};
use std::{
    fs, io,
    num::NonZeroU64,
    os::unix::fs::{FileTypeExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};

const DATABASE: &str = "dof100_rust_test";
const USER: &str = "dof100_rust_test";
const AUTHENTICATED_USER: &str = "dof100_rust_test@localhost";
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SyntheticSchema {
    CharactersV1,
    AccountCargoV2,
    AccountCargoFirstExpansionV3,
    OrdinaryBattlePassV4,
}
impl SyntheticSchema {
    fn version(self) -> u32 {
        match self {
            Self::CharactersV1 => 1,
            Self::AccountCargoV2 => 2,
            Self::AccountCargoFirstExpansionV3 => 3,
            Self::OrdinaryBattlePassV4 => 4,
        }
    }
}
const SOCKET_NAME: &str = "mysql.sock";
const DIRECTORY_PREFIX: &str = "dof100-rust-mysql-";
const MIN_PACKET_BYTES: u64 = MAX_SNAPSHOT_BYTES as u64 + 65536;

const SELECT_ROW: &str = "SELECT character_id,owner_id,revision,\
    CASE WHEN OCTET_LENGTH(snapshot) BETWEEN 1 AND 16777216 THEN snapshot ELSE NULL END \
    FROM dof100_rust_characters WHERE character_id=? AND owner_id=?";
const SELECT_ROW_LOCKED: &str = "SELECT character_id,owner_id,revision,\
    CASE WHEN OCTET_LENGTH(snapshot) BETWEEN 1 AND 16777216 THEN snapshot ELSE NULL END \
    FROM dof100_rust_characters WHERE character_id=? AND owner_id=? FOR UPDATE";
const INSERT_ROW: &str =
    "INSERT INTO dof100_rust_characters (character_id,owner_id,revision,snapshot) VALUES (?,?,?,?)";
const UPDATE_ROW: &str = "UPDATE dof100_rust_characters SET revision=?,snapshot=? WHERE character_id=? AND owner_id=? AND revision=?";
const SELECT_CARGO: &str =
    "SELECT account_id,revision,capacity FROM dof100_rust_account_cargo WHERE account_id=?";
const SELECT_CARGO_LOCKED: &str = "SELECT account_id,revision,capacity FROM dof100_rust_account_cargo WHERE account_id=? FOR UPDATE";
const UPDATE_CARGO: &str =
    "UPDATE dof100_rust_account_cargo SET revision=?,capacity=? WHERE account_id=? AND revision=?";
type SqlRow = (u64, u64, u64, Option<Vec<u8>>);
type CargoSqlRow = (u64, u64, u16);

fn decode_cargo_row(
    owner: AccountId,
    row: CargoSqlRow,
) -> Result<VersionedAccountCargo, StoreError> {
    let (account, revision, capacity) = row;
    if account != owner.get() {
        return Err(StoreError::Unavailable);
    }
    let state =
        AccountCargoHeader::restore_known(owner, capacity).ok_or(StoreError::Unavailable)?;
    Ok(VersionedAccountCargo { state, revision })
}
type SessionScope = (String, String, String, u64, u64, u64, u64);

fn verify_session_scope(scope: SessionScope) -> Result<(), StoreError> {
    let (db, user, version, local_infile, skip_networking, packet, autocommit) = scope;
    if db != DATABASE
        || user != AUTHENTICATED_USER
        || !version.starts_with("8.4.")
        || local_infile != 0
        || skip_networking != 1
        || packet < MIN_PACKET_BYTES
        || autocommit != 1
    {
        return Err(StoreError::Unavailable);
    }
    Ok(())
}

/// 不接受连接字符串、库名、用户名、服务器地址或客户端提供的 SQL。
/// socket_dir 必须是本次合成测试独立、已授权、不可由其他用户写入的绝对目录。
pub struct SyntheticMysqlConfig {
    socket_dir: PathBuf,
    opts: Opts,
    generation: NonZeroU64,
    marker: [u8; 16],
    schema: SyntheticSchema,
}

impl SyntheticMysqlConfig {
    pub fn new(
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
    ) -> Result<Self, StoreError> {
        Self::new_for_schema(
            socket_dir,
            password,
            generation,
            marker,
            SyntheticSchema::CharactersV1,
        )
    }

    /// 仅显式新建并授权的合成 schema v2；不自动探测/变更 v1。
    pub fn new_with_account_cargo(
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
    ) -> Result<Self, StoreError> {
        Self::new_for_schema(
            socket_dir,
            password,
            generation,
            marker,
            SyntheticSchema::AccountCargoV2,
        )
    }

    /// Only an explicitly initialized independent schema v3; no migration or auto-upgrade.
    pub fn new_with_account_cargo_first_expansion(
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
    ) -> Result<Self, StoreError> {
        Self::new_for_schema(
            socket_dir,
            password,
            generation,
            marker,
            SyntheticSchema::AccountCargoFirstExpansionV3,
        )
    }

    /// Explicit independent ordinary battle-pass fixture, not a v3 upgrade or superset.
    pub fn new_with_ordinary_battle_pass(
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
    ) -> Result<Self, StoreError> {
        Self::new_for_schema(
            socket_dir,
            password,
            generation,
            marker,
            SyntheticSchema::OrdinaryBattlePassV4,
        )
    }

    fn new_for_schema(
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
        schema: SyntheticSchema,
    ) -> Result<Self, StoreError> {
        if password.is_empty() || password.len() > 256 || marker == [0; 16] {
            return Err(StoreError::Unavailable);
        }
        let socket = verified_socket(socket_dir)?;
        let opts = build_opts(socket.to_str().ok_or(StoreError::Unavailable)?, password);
        Ok(Self {
            socket_dir: socket_dir.to_owned(),
            opts,
            generation,
            marker,
            schema,
        })
    }
}

fn verified_socket(dir: &Path) -> Result<PathBuf, StoreError> {
    let invalid = || StoreError::Unavailable;
    if !dir.is_absolute()
        || !dir
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with(DIRECTORY_PREFIX) && n.len() > DIRECTORY_PREFIX.len())
        || dir.canonicalize().map_err(|_| invalid())? != dir
    {
        return Err(invalid());
    }
    let md = fs::symlink_metadata(dir).map_err(|_| invalid())?;
    if !md.is_dir() || md.permissions().mode() & 0o022 != 0 {
        return Err(invalid());
    }
    let socket = dir.join(SOCKET_NAME);
    if !fs::symlink_metadata(&socket)
        .map_err(|_| invalid())?
        .file_type()
        .is_socket()
    {
        return Err(invalid());
    }
    Ok(socket)
}

fn build_opts(socket: &str, password: String) -> Opts {
    OptsBuilder::new()
        .socket(Some(socket))
        .prefer_socket(false)
        .db_name(Some(DATABASE))
        .user(Some(USER))
        .pass(Some(password))
        .read_timeout(Some(Duration::from_secs(5)))
        .write_timeout(Some(Duration::from_secs(5)))
        .local_infile_handler(Some(LocalInfileHandler::new(|_, _| {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "LOCAL INFILE is not supported",
            ))
        })))
        .into()
}

/// 单仓储一次操作最多持有一个连接；每次操作独立打开/丢弃连接。
/// 并发真实性由独立仓储实例和 InnoDB 行锁提供，非连接池性能方案。
pub struct MysqlCharacterRepository<'a> {
    config: SyntheticMysqlConfig,
    codec: SnapshotCodec<'a>,
    rules: &'a InventoryRules,
    quests: &'a QuestCatalog,
    gate: Mutex<()>,
}

impl<'a> MysqlCharacterRepository<'a> {
    /// 显式只读校验专用库。没有默认连接、创建、迁移或修复动作。
    pub fn open(
        config: SyntheticMysqlConfig,
        rules: &'a InventoryRules,
        quests: &'a QuestCatalog,
    ) -> Result<Self, StoreError> {
        let codec = SnapshotCodec::new(config.generation, rules, quests);
        let store = Self {
            config,
            codec,
            rules,
            quests,
            gate: Mutex::new(()),
        };
        drop(store.connect_verified()?);
        Ok(store)
    }

    fn connect_verified(&self) -> Result<Conn, StoreError> {
        let socket = verified_socket(&self.config.socket_dir)?;
        if socket.to_str() != self.config.opts.get_socket() {
            return Err(StoreError::Unavailable);
        }
        let mut conn = Conn::new(self.config.opts.clone()).map_err(|_| StoreError::Unavailable)?;
        // 查询转换使用 fallible API；遇到非预期表形状不能 panic 或写入。
        let scope: SessionScope = conn.query_first_opt(
            "SELECT DATABASE(),CURRENT_USER(),VERSION(),CAST(@@GLOBAL.local_infile AS UNSIGNED),\
             CAST(@@GLOBAL.skip_networking AS UNSIGNED),CAST(@@SESSION.max_allowed_packet AS UNSIGNED),\
             CAST(@@SESSION.autocommit AS UNSIGNED)"
        ).map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::Unavailable)?
            .map_err(|_| StoreError::Unavailable)?;
        verify_session_scope(scope)?;
        let (tables_sql, expected_tables) = match self.config.schema {
            SyntheticSchema::CharactersV1 => (
                "SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA=? AND TABLE_NAME IN ('dof100_rust_schema','dof100_rust_characters') AND ENGINE='InnoDB'",
                2,
            ),
            SyntheticSchema::AccountCargoV2 | SyntheticSchema::AccountCargoFirstExpansionV3 => (
                "SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA=? AND TABLE_NAME IN ('dof100_rust_schema','dof100_rust_characters','dof100_rust_account_cargo') AND ENGINE='InnoDB'",
                3,
            ),
            SyntheticSchema::OrdinaryBattlePassV4 => (
                "SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA=? AND TABLE_NAME IN ('dof100_rust_schema','dof100_rust_characters','dof100_rust_battle_pass') AND ENGINE='InnoDB'",
                3,
            ),
        };
        let tables: u64 = conn
            .exec_first_opt(tables_sql, (DATABASE,))
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::Unavailable)?
            .map_err(|_| StoreError::Unavailable)?;
        if tables != expected_tables {
            return Err(StoreError::Unavailable);
        }
        let marker: (u32, u64, Option<Vec<u8>>) = conn.exec_first_opt(
            "SELECT schema_version,rules_generation,CASE WHEN OCTET_LENGTH(marker)=16 THEN marker ELSE NULL END FROM dof100_rust_schema WHERE singleton=?",
            (1_u8,),
        ).map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::Unavailable)?
            .map_err(|_| StoreError::Unavailable)?;
        if marker.0 != self.config.schema.version()
            || marker.1 != self.config.generation.get()
            || marker.2.as_deref() != Some(self.config.marker.as_slice())
        {
            return Err(StoreError::Unavailable);
        }
        Ok(conn)
    }

    fn read_row<Q: Queryable>(
        &self,
        query: &mut Q,
        locked: bool,
        owner: AccountId,
        id: CharacterId,
    ) -> Result<VersionedCharacter, StoreError> {
        let row: SqlRow = query
            .exec_first_opt(
                if locked {
                    SELECT_ROW_LOCKED
                } else {
                    SELECT_ROW
                },
                (id.get(), owner.get()),
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::NotFound)?
            .map_err(|_| StoreError::Unavailable)?;
        let (sql_id, sql_owner, sql_revision, payload) = row;
        let payload = payload.ok_or(StoreError::Unavailable)?;
        if payload.len() > MAX_SNAPSHOT_BYTES {
            return Err(StoreError::Unavailable);
        }
        let snapshot = self
            .codec
            .decode(&payload)
            .map_err(|_| StoreError::Unavailable)?;
        if sql_id != id.get()
            || sql_owner != owner.get()
            || snapshot.state.id().get() != sql_id
            || snapshot.state.owner().get() != sql_owner
            || snapshot.revision != sql_revision
        {
            return Err(StoreError::Unavailable);
        }
        Ok(snapshot)
    }

    fn require_account_cargo_schema(&self) -> Result<(), StoreError> {
        if !matches!(
            self.config.schema,
            SyntheticSchema::AccountCargoV2 | SyntheticSchema::AccountCargoFirstExpansionV3
        ) {
            return Err(StoreError::Unavailable);
        }
        Ok(())
    }

    fn read_cargo<Q: Queryable>(
        &self,
        query: &mut Q,
        locked: bool,
        owner: AccountId,
    ) -> Result<VersionedAccountCargo, StoreError> {
        self.require_account_cargo_schema()?;
        let row: CargoSqlRow = query
            .exec_first_opt(
                if locked {
                    SELECT_CARGO_LOCKED
                } else {
                    SELECT_CARGO
                },
                (owner.get(),),
            )
            .map_err(|_| StoreError::Unavailable)?
            .ok_or(StoreError::NotFound)?
            .map_err(|_| StoreError::Unavailable)?;
        match self.config.schema {
            SyntheticSchema::AccountCargoV2 => decode_cargo_row(owner, row),
            SyntheticSchema::AccountCargoFirstExpansionV3 => {
                cargo_expansion::decode_cargo_row_v3(owner, row)
            }
            SyntheticSchema::CharactersV1 | SyntheticSchema::OrdinaryBattlePassV4 => {
                Err(StoreError::Unavailable)
            }
        }
    }

    fn update_cargo(
        tx: &mut Transaction<'_>,
        row: VersionedAccountCargo,
        expected_revision: u64,
    ) -> Result<(), StoreError> {
        tx.exec_drop(
            UPDATE_CARGO,
            (
                row.revision,
                row.state.capacity(),
                row.state.owner().get(),
                expected_revision,
            ),
        )
        .map_err(|_| StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::Unavailable);
        }
        Ok(())
    }

    fn encode_checked(&self, row: &VersionedCharacter) -> Result<Vec<u8>, StoreError> {
        let payload = self
            .codec
            .encode(row)
            .map_err(|_| StoreError::Unavailable)?;
        if &self
            .codec
            .decode(&payload)
            .map_err(|_| StoreError::Unavailable)?
            != row
        {
            return Err(StoreError::Unavailable);
        }
        Ok(payload)
    }

    fn write<T, E: From<StoreError>>(
        &self,
        op: impl FnOnce(&mut Transaction<'_>) -> Result<T, E>,
    ) -> Result<T, E> {
        let _guard = self.gate.lock().map_err(|_| StoreError::Unavailable)?;
        let mut conn = self.connect_verified()?;
        let mut tx = conn
            .start_transaction(
                TxOpts::default().set_isolation_level(Some(IsolationLevel::ReadCommitted)),
            )
            .map_err(|_| StoreError::Unavailable)?;
        match op(&mut tx) {
            Ok(receipt) => committed_receipt(receipt, || tx.commit()).map_err(E::from),
            Err(error) => {
                // 未发送 COMMIT；确认回滚后才保留具体业务错误。
                tx.rollback().map_err(|_| StoreError::Unavailable)?;
                Err(error)
            }
        }
        // Conn 在任何分支离开时直接 drop，不可能归还 pool 或自动重放。
    }

    fn locked_optional(
        &self,
        tx: &mut Transaction<'_>,
        key: CharacterVersion,
    ) -> Result<Option<VersionedCharacter>, StoreError> {
        match self.read_row(tx, true, key.owner, key.id) {
            Ok(row) => Ok(Some(row)),
            Err(StoreError::NotFound) => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn update_checked(
        tx: &mut Transaction<'_>,
        row: &VersionedCharacter,
        expected_revision: u64,
        payload: Vec<u8>,
    ) -> Result<(), StoreError> {
        tx.exec_drop(
            UPDATE_ROW,
            (
                row.revision,
                payload,
                row.state.id().get(),
                row.state.owner().get(),
                expected_revision,
            ),
        )
        .map_err(|_| StoreError::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(StoreError::Unavailable);
        }
        Ok(())
    }
}

fn committed_receipt<T, E>(
    candidate: T,
    commit: impl FnOnce() -> Result<(), E>,
) -> Result<T, StoreError> {
    commit().map_err(|_| StoreError::CommitOutcomeUnknown)?;
    Ok(candidate)
}

impl CharacterRepository for MysqlCharacterRepository<'_> {
    fn create(&self, state: Character) -> Result<VersionedCharacter, StoreError> {
        let row = VersionedCharacter { state, revision: 0 };
        let payload = self.encode_checked(&row)?;
        self.write(|tx| {
            tx.exec_drop(
                INSERT_ROW,
                (
                    row.state.id().get(),
                    row.state.owner().get(),
                    row.revision,
                    payload,
                ),
            )
            .map_err(|err| match err {
                mysql::Error::MySqlError(e) if e.code == 1062 => StoreError::AlreadyExists,
                _ => StoreError::Unavailable,
            })?;
            if tx.affected_rows() != 1 {
                return Err(StoreError::Unavailable);
            }
            Ok(row)
        })
    }

    fn load(&self, owner: AccountId, id: CharacterId) -> Result<VersionedCharacter, StoreError> {
        let _guard = self.gate.lock().map_err(|_| StoreError::Unavailable)?;
        let mut conn = self.connect_verified()?;
        self.read_row(&mut conn, false, owner, id)
    }

    fn save(
        &self,
        expected_revision: u64,
        state: Character,
    ) -> Result<VersionedCharacter, StoreError> {
        self.write(|tx| {
            let current = self.read_row(tx, true, state.owner(), state.id())?;
            let next = current.checked_replacement(expected_revision, state)?;
            let payload = self.encode_checked(&next)?;
            Self::update_checked(tx, &next, expected_revision, payload)?;
            Ok(next)
        })
    }
}

// 默认实现使用同一个角色版本的完整快照 load -> 领域计划 -> save CAS。
// MySQL save 验证所有原生状态并仅在实际提交成功后返回，禁止再次尝试不明结果。
impl CharacterNativeBagRepository for MysqlCharacterRepository<'_> {}
impl CharacterNativeWearRepository for MysqlCharacterRepository<'_> {}

impl CharacterGoldTransferRepository for MysqlCharacterRepository<'_> {
    fn transfer_gold(&self, request: GoldTransfer) -> Result<TransferReceipt, TransferError> {
        request.validate_request()?;
        self.write(|tx| {
            // 物理锁与 SQL 写入都按全局角色 ID 升序；
            // 逆向转账或不同账号不能反转锁顺序。
            let source_first = request.source.id < request.target.id;
            let (source, target) = if source_first {
                let source = self.locked_optional(tx, request.source)?;
                let target = self.locked_optional(tx, request.target)?;
                (source, target)
            } else {
                let target = self.locked_optional(tx, request.target)?;
                let source = self.locked_optional(tx, request.source)?;
                (source, target)
            };

            // 逻辑错误仍按源到目标检查。任一读/版本/余额/编解码失败，
            // 即使已经取得两行锁，也不会发送第一条 UPDATE。
            let receipt = request.prepare_locked(source.as_ref(), target.as_ref())?;
            let source_payload = self.encode_checked(&receipt.source)?;
            let target_payload = self.encode_checked(&receipt.target)?;
            if source_first {
                Self::update_checked(tx, &receipt.source, request.source.revision, source_payload)?;
                Self::update_checked(tx, &receipt.target, request.target.revision, target_payload)?;
            } else {
                Self::update_checked(tx, &receipt.target, request.target.revision, target_payload)?;
                Self::update_checked(tx, &receipt.source, request.source.revision, source_payload)?;
            }
            // write 只有实际 COMMIT 成功才返回完整回执。
            Ok(receipt)
        })
    }
}

impl AccountCargoRepository for MysqlCharacterRepository<'_> {
    fn load_account_cargo(&self, owner: AccountId) -> Result<VersionedAccountCargo, StoreError> {
        // v1 不查询不存在的表，不创建、迁移或假定未开通。
        self.require_account_cargo_schema()?;
        let _guard = self.gate.lock().map_err(|_| StoreError::Unavailable)?;
        let mut conn = self.connect_verified()?;
        self.read_cargo(&mut conn, false, owner)
    }

    fn open_account_cargo(
        &self,
        request: AccountCargoOpenRequest,
    ) -> Result<AccountCargoReceipt, AccountCargoTransactionError> {
        self.require_account_cargo_schema()?;
        request.validate_scope()?;
        self.write(|tx| {
            // SQL 全局顺序：账号金库主键 -> 角色主键。现有角色/金币事务
            // 绝不在持有角色锁后请求任何账号锁。两锁持续到同一次提交。
            let cargo = match self.read_cargo(tx, true, request.cargo.owner) {
                Ok(row) => Some(row),
                Err(StoreError::NotFound) => None,
                Err(error) => return Err(error.into()),
            };
            let character = self.locked_optional(tx, request.character)?;
            let receipt = request.prepare_locked(character.as_ref(), cargo.as_ref())?;
            // 两侧候选、版本及角色完整快照均已验证后才发送第一个 UPDATE。
            let payload = self.encode_checked(&receipt.character)?;
            Self::update_cargo(tx, receipt.cargo, request.cargo.revision)?;
            Self::update_checked(tx, &receipt.character, request.character.revision, payload)?;
            Ok(receipt)
        })
    }
}

mod battle_pass;
mod cargo_expansion;
mod quest_service;
mod native_faction;

#[cfg(test)]
mod tests;
