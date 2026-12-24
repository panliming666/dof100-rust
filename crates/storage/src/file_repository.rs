//! Unix 单目录、独占持有的合成文件仓储参考。不是生产数据库。
use crate::{
    CharacterGoldTransferRepository, CharacterInventoryRepository, CharacterPurchaseRepository,
    CharacterQuestRepository, CharacterRepository, GoldTransfer, MemoryCharacterRepository,
    SnapshotCodec, StoreError, TransferError, TransferReceipt, VersionedCharacter, snapshot::crc32,
};
use dof100_domain::{AccountId, Character, CharacterId};
use std::{
    collections::BTreeMap,
    error::Error,
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{Mutex, RwLock},
};

const DATA: &str = "characters.snapshot";
const PENDING: &str = "characters.pending";
const LOCK: &str = "characters.lock";
const MAGIC: &[u8; 4] = b"DRW1";
const MAX_WORLD_BYTES: usize = 64 * 1024 * 1024;
type Rows = BTreeMap<CharacterId, VersionedCharacter>;

#[derive(Debug)]
pub enum FileRepositoryError {
    Io(io::Error),
    InvalidSnapshot,
    AlreadyInitialized,
    CommitOutcomeUnknown,
}

impl fmt::Display for FileRepositoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "file repository: {self:?}")
    }
}
impl Error for FileRepositoryError {}
impl From<io::Error> for FileRepositoryError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// 独占标记不自动清理崩溃遗留；运营者须核实没有活跃写入进程后处理。
struct DirectoryGuard {
    directory: PathBuf,
    _lock: File,
}
impl DirectoryGuard {
    fn acquire(directory: &Path) -> Result<Self, FileRepositoryError> {
        let directory = directory.canonicalize()?;
        let lock = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(directory.join(LOCK))?;
        Ok(Self {
            directory,
            _lock: lock,
        })
    }
}
impl Drop for DirectoryGuard {
    fn drop(&mut self) {
        // 正常关闭允许下一进程读取；若删除失败，后续打开会安全拒绝。
        let _ = fs::remove_file(self.directory.join(LOCK));
    }
}

/// 每次提交写完整世界文件；同一目录只允许一个仓储持有者。
/// 用于小规模真实文件往返测试，不是性能基线，也不是 MySQL 适配器。
pub struct SnapshotFileRepository<'a> {
    guard: DirectoryGuard,
    codec: SnapshotCodec<'a>,
    rows: Mutex<Option<Rows>>,
}

impl<'a> SnapshotFileRepository<'a> {
    pub fn create(directory: &Path, codec: SnapshotCodec<'a>) -> Result<Self, FileRepositoryError> {
        let guard = DirectoryGuard::acquire(directory)?;
        match fs::symlink_metadata(guard.directory.join(DATA)) {
            Ok(_) => return Err(FileRepositoryError::AlreadyInitialized),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
        let rows = Rows::new();
        write_rows(&guard.directory, &codec, &rows)?;
        Ok(Self {
            guard,
            codec,
            rows: Mutex::new(Some(rows)),
        })
    }

    pub fn open(directory: &Path, codec: SnapshotCodec<'a>) -> Result<Self, FileRepositoryError> {
        let guard = DirectoryGuard::acquire(directory)?;
        let path = guard.directory.join(DATA);
        if !fs::symlink_metadata(&path)?.file_type().is_file() {
            return Err(FileRepositoryError::InvalidSnapshot);
        }
        let mut bytes = Vec::new();
        File::open(path)?
            .take(MAX_WORLD_BYTES as u64 + 1)
            .read_to_end(&mut bytes)?;
        let rows = decode_rows(&codec, &bytes)?;
        Ok(Self {
            guard,
            codec,
            rows: Mutex::new(Some(rows)),
        })
    }

    /// 复用既有内存事务的全部校验；在副本中执行后再真实提交文件。
    fn transaction<T, E: From<StoreError>>(
        &self,
        op: impl FnOnce(&MemoryCharacterRepository) -> Result<T, E>,
    ) -> Result<T, E> {
        self.transaction_with_replay(false, op)
    }

    fn transaction_with_replay<T, E: From<StoreError>>(
        &self,
        skip_equal: bool,
        op: impl FnOnce(&MemoryCharacterRepository) -> Result<T, E>,
    ) -> Result<T, E> {
        let mut current = self.rows.lock().map_err(|_| StoreError::Unavailable)?;
        let rows = current.as_ref().ok_or(StoreError::CommitOutcomeUnknown)?;
        let candidate = MemoryCharacterRepository {
            rows: RwLock::new(rows.clone()),
            ..MemoryCharacterRepository::default()
        };
        let result = op(&candidate)?;
        let next = candidate
            .rows
            .into_inner()
            .map_err(|_| StoreError::Unavailable)?;
        if skip_equal && &next == rows {
            return Ok(result);
        }
        match write_rows(&self.guard.directory, &self.codec, &next) {
            Ok(()) => {
                *current = Some(next);
                Ok(result)
            }
            Err(FileRepositoryError::CommitOutcomeUnknown) => {
                // rename 已完成但目录同步失败，禁止盲目重试或继续读旧内存。
                *current = None;
                Err(StoreError::CommitOutcomeUnknown.into())
            }
            Err(_) => Err(StoreError::Unavailable.into()),
        }
    }
}

impl CharacterRepository for SnapshotFileRepository<'_> {
    fn create(&self, state: Character) -> Result<VersionedCharacter, StoreError> {
        self.transaction(|store| store.create(state))
    }
    fn load(&self, owner: AccountId, id: CharacterId) -> Result<VersionedCharacter, StoreError> {
        self.rows
            .lock()
            .map_err(|_| StoreError::Unavailable)?
            .as_ref()
            .ok_or(StoreError::CommitOutcomeUnknown)?
            .get(&id)
            .filter(|row| row.state.owner() == owner)
            .cloned()
            .ok_or(StoreError::NotFound)
    }
    fn save(
        &self,
        expected_revision: u64,
        state: Character,
    ) -> Result<VersionedCharacter, StoreError> {
        self.transaction(|store| store.save(expected_revision, state))
    }
}
impl CharacterInventoryRepository for SnapshotFileRepository<'_> {}
impl CharacterPurchaseRepository for SnapshotFileRepository<'_> {}
impl CharacterQuestRepository for SnapshotFileRepository<'_> {}

impl crate::CharacterFactionRepository for SnapshotFileRepository<'_> {
    fn answer_native_faction(
        &self,
        expected: crate::CharacterVersion,
        location: dof100_domain::native_faction_state::NativeFactionLocation,
        request: dof100_domain::native_faction_question::QuestionRequest,
    ) -> Result<crate::NativeFactionWrite, crate::FactionTransactionError> {
        // Same directory lock and atomic replacement. A genuine same-answer
        // replay leaves the file inode/content and role revision untouched.
        self.transaction_with_replay(true, |store| {
            crate::CharacterFactionRepository::answer_native_faction(
                store, expected, location, request,
            )
        })
    }
}
impl CharacterGoldTransferRepository for SnapshotFileRepository<'_> {
    fn transfer_gold(&self, request: GoldTransfer) -> Result<TransferReceipt, TransferError> {
        self.transaction(|store| store.transfer_gold(request))
    }
}

impl crate::CharacterFactionAbandonRepository for SnapshotFileRepository<'_> {
    fn abandon_native_faction(
        &self,
        expected: crate::CharacterVersion,
        current_player: bool,
        quest: u16,
    ) -> Result<crate::NativeFactionAbandonWrite, crate::FactionAbandonTransactionError> {
        self.transaction(|store| {
            crate::CharacterFactionAbandonRepository::abandon_native_faction(
                store,
                expected,
                current_player,
                quest,
            )
        })
    }
}

fn encode_rows(codec: &SnapshotCodec<'_>, rows: &Rows) -> Result<Vec<u8>, FileRepositoryError> {
    let mut bytes = Vec::new();
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&codec.generation().to_le_bytes());
    let count = u32::try_from(rows.len()).map_err(|_| FileRepositoryError::InvalidSnapshot)?;
    bytes.extend_from_slice(&count.to_le_bytes());
    for row in rows.values() {
        let entry = codec
            .encode(row)
            .map_err(|_| FileRepositoryError::InvalidSnapshot)?;
        if entry.len()
            > MAX_WORLD_BYTES
                .saturating_sub(bytes.len())
                .saturating_sub(8)
        {
            return Err(FileRepositoryError::InvalidSnapshot);
        }
        let len = u32::try_from(entry.len()).map_err(|_| FileRepositoryError::InvalidSnapshot)?;
        bytes.extend_from_slice(&len.to_le_bytes());
        bytes.extend_from_slice(&entry);
    }
    let crc = crc32(&bytes);
    bytes.extend_from_slice(&crc.to_le_bytes());
    Ok(bytes)
}

fn decode_rows(codec: &SnapshotCodec<'_>, bytes: &[u8]) -> Result<Rows, FileRepositoryError> {
    let invalid = FileRepositoryError::InvalidSnapshot;
    if bytes.len() < 20 || bytes.len() > MAX_WORLD_BYTES || &bytes[..4] != MAGIC {
        return Err(invalid);
    }
    let (mut payload, checksum) = bytes.split_at(bytes.len() - 4);
    if crc32(payload)
        != u32::from_le_bytes(
            checksum
                .try_into()
                .map_err(|_| FileRepositoryError::InvalidSnapshot)?,
        )
    {
        return Err(invalid);
    }
    let generation = u64::from_le_bytes(
        payload[4..12]
            .try_into()
            .map_err(|_| FileRepositoryError::InvalidSnapshot)?,
    );
    if generation != codec.generation() {
        return Err(invalid);
    }
    payload = &payload[12..];
    let read_u32 = |data: &mut &[u8]| {
        let (n, rest) = data
            .split_at_checked(4)
            .ok_or(FileRepositoryError::InvalidSnapshot)?;
        *data = rest;
        Ok::<_, FileRepositoryError>(u32::from_le_bytes(
            n.try_into()
                .map_err(|_| FileRepositoryError::InvalidSnapshot)?,
        ))
    };
    let count = read_u32(&mut payload)?;
    if count as usize > payload.len() / 4 {
        return Err(invalid);
    }
    let mut rows = Rows::new();
    for _ in 0..count {
        let len = read_u32(&mut payload)? as usize;
        let (data, rest) = payload
            .split_at_checked(len)
            .ok_or(FileRepositoryError::InvalidSnapshot)?;
        payload = rest;
        let row = codec
            .decode(data)
            .map_err(|_| FileRepositoryError::InvalidSnapshot)?;
        if rows.insert(row.state.id(), row).is_some() {
            return Err(FileRepositoryError::InvalidSnapshot);
        }
    }
    if !payload.is_empty() {
        return Err(FileRepositoryError::InvalidSnapshot);
    }
    Ok(rows)
}

fn write_rows(
    directory: &Path,
    codec: &SnapshotCodec<'_>,
    rows: &Rows,
) -> Result<(), FileRepositoryError> {
    let bytes = encode_rows(codec, rows)?;
    let pending = directory.join(PENDING);
    let destination = directory.join(DATA);
    // create_new 不覆盖已有临时文件，包括事故遗留；不清理非自己创建的文件。
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&pending)?;
    let before_rename = file.write_all(&bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = before_rename.and_then(|()| fs::rename(&pending, &destination)) {
        let _ = fs::remove_file(&pending);
        return Err(error.into());
    }
    // rename 已成功，若同步目录失败后无法确定崩溃恢复结果，不返回普通成功或回滚。
    File::open(directory)
        .and_then(|dir| dir.sync_all())
        .map_err(|_| FileRepositoryError::CommitOutcomeUnknown)?;
    Ok(())
}
