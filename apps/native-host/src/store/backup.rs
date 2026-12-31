//! Explicit local Linux backup writer. One trusted existing local DB and
//! mandatory operator runtime lock, source-compatible private new ZIP only.
//! No archive reads, restore, network listener or private diagnostic output.
use super::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore, validation};
use fs2::FileExt;
use mysql::{Conn, Row, from_row_opt, prelude::Queryable};
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    fmt,
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

const ENTRY: &str = "mysql/native100.json";
// Match the existing conservative O009 inspector limit. Bound raw input and
// row count before materializing the source image; also bound encoded output.
const MAX_IMAGE: u64 = 64 * 1024 * 1024;
const MAX_RAW: u64 = 32 * 1024 * 1024;
const MAX_ROWS: u64 = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrivateBackupError {
    RuntimeLock,
    InvalidPath,
    Occupied,
    Unavailable,
    InvalidData,
    TooLarge,
    OutputFailed,
    PublishedUncertain,
}
impl fmt::Display for PrivateBackupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "native private backup: {self:?}")
    }
}
impl std::error::Error for PrivateBackupError {}
type Result<T> = std::result::Result<T, PrivateBackupError>;
use PrivateBackupError::*;

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct AccountImage {
    id: String,
    ordinal: i32,
    json: String,
}
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct CharacterImage {
    id: u16,
    account_id: String,
    slot: u16,
    name: String,
    ordinal: i32,
    json: String,
}
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct DocumentImage {
    key: String,
    revision: i64,
    json: String,
}
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Image {
    format: u8,
    schema: u8,
    created_utc: String,
    revision: i64,
    globals: String,
    accounts: Vec<AccountImage>,
    characters: Vec<CharacterImage>,
    documents: Vec<DocumentImage>,
}

// O009 rejects duplicate JSON object keys at every level. Validate the
// original raw strings without reserializing or silently normalizing them.
struct UniqueJson(Value);
impl<'de> Deserialize<'de> for UniqueJson {
    fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        struct Strict;
        impl<'de> Visitor<'de> for Strict {
            type Value = UniqueJson;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("unique JSON")
            }
            fn visit_unit<E: de::Error>(self) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::Null))
            }
            fn visit_bool<E: de::Error>(self, v: bool) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::Bool(v)))
            }
            fn visit_i64<E: de::Error>(self, v: i64) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::from(v)))
            }
            fn visit_u64<E: de::Error>(self, v: u64) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::from(v)))
            }
            fn visit_f64<E: de::Error>(self, v: f64) -> std::result::Result<Self::Value, E> {
                serde_json::Number::from_f64(v)
                    .map(|v| UniqueJson(Value::Number(v)))
                    .ok_or_else(|| E::custom("invalid JSON number"))
            }
            fn visit_str<E: de::Error>(self, v: &str) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::String(v.into())))
            }
            fn visit_string<E: de::Error>(self, v: String) -> std::result::Result<Self::Value, E> {
                Ok(UniqueJson(Value::String(v)))
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut a: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut values = Vec::new();
                while let Some(v) = a.next_element::<UniqueJson>()? {
                    values.push(v.0);
                }
                Ok(UniqueJson(Value::Array(values)))
            }
            fn visit_map<A: MapAccess<'de>>(
                self,
                mut a: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut values = serde_json::Map::new();
                while let Some((k, v)) = a.next_entry::<String, UniqueJson>()? {
                    if values.insert(k, v.0).is_some() {
                        return Err(de::Error::custom("duplicate JSON member"));
                    }
                }
                Ok(UniqueJson(Value::Object(values)))
            }
        }
        d.deserialize_any(Strict)
    }
}
fn unique_json(raw: &str) -> Result<Value> {
    serde_json::from_str::<UniqueJson>(raw)
        .map(|v| v.0)
        .map_err(|_| InvalidData)
}

fn validation_error(e: validation::NativeDatabaseValidationError) -> PrivateBackupError {
    match e {
        validation::NativeDatabaseValidationError::Unavailable => Unavailable,
        _ => InvalidData,
    }
}

fn row<T: mysql::prelude::FromRow>(row: Row) -> Result<T> {
    from_row_opt(row).map_err(|_| InvalidData)
}

fn size(sql: &mut Conn, statement: &str) -> Result<u64> {
    row::<(u64,)>(
        sql.query_first::<Row, _>(statement)
            .map_err(|_| Unavailable)?
            .ok_or(InvalidData)?,
    )
    .map(|v| v.0)
}

fn capture(sql: &mut Conn) -> Result<Image> {
    validation::schema(sql).map_err(validation_error)?;
    let counts = validation::data(sql).map_err(validation_error)?;
    if counts
        .accounts
        .saturating_add(counts.characters)
        .saturating_add(counts.documents)
        > MAX_ROWS
    {
        return Err(TooLarge);
    }
    let mut total = 0u64;
    for statement in [
        "SELECT CAST(COALESCE(SUM(OCTET_LENGTH(globals_json)),0) AS UNSIGNED) FROM cn100_world",
        "SELECT CAST(COALESCE(SUM(OCTET_LENGTH(account_id)+OCTET_LENGTH(snapshot_json)),0) AS UNSIGNED) FROM cn100_accounts",
        "SELECT CAST(COALESCE(SUM(OCTET_LENGTH(account_id)+OCTET_LENGTH(character_name)+OCTET_LENGTH(snapshot_json)),0) AS UNSIGNED) FROM cn100_characters",
        "SELECT CAST(COALESCE(SUM(OCTET_LENGTH(document_key)+OCTET_LENGTH(payload)),0) AS UNSIGNED) FROM cn100_documents",
    ] {
        total = total.checked_add(size(sql, statement)?).ok_or(TooLarge)?;
        if total > MAX_RAW {
            return Err(TooLarge);
        }
    }
    let (revision, globals, created_utc):(i64,String,String)=row(
        sql.query_first::<Row,_>("SELECT revision,globals_json,DATE_FORMAT(UTC_TIMESTAMP(6),'%Y-%m-%dT%H:%i:%s.%fZ') FROM cn100_world WHERE singleton=1")
            .map_err(|_|Unavailable)?.ok_or(InvalidData)?
    )?;
    if !(0..i64::MAX).contains(&revision) {
        return Err(InvalidData);
    }
    let global = unique_json(&globals)?;
    if !global.is_object() || global.get("Accounts").is_some() || global.get("Characters").is_some()
    {
        return Err(InvalidData);
    }
    let mut ids = BTreeSet::new();
    let mut account_ordinals = BTreeSet::new();
    let mut accounts = Vec::new();
    for raw in sql.query_iter("SELECT account_id,ordinal_value,snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id").map_err(|_|Unavailable)? {
        let (id,ordinal,json):(String,i32,String)=row(raw.map_err(|_|Unavailable)?)?;
        let _=unique_json(&json)?;
        let original:AccountRecord=serde_json::from_str(&json).map_err(|_|InvalidData)?;
        if ordinal<0||id.trim().is_empty()||id.encode_utf16().count()>128||original.id!=id||!account_ordinals.insert(ordinal)||!ids.insert(id.clone()){return Err(InvalidData);}
        accounts.push(AccountImage{id,ordinal,json});
    }
    let mut character_ids = BTreeSet::new();
    let mut slots = BTreeSet::new();
    let mut ordinals = BTreeSet::new();
    let mut characters = Vec::new();
    for raw in sql.query_iter("SELECT character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id").map_err(|_|Unavailable)? {
        let (id,account_id,slot,name,ordinal,json):(u16,String,u16,String,i32,String)=row(raw.map_err(|_|Unavailable)?)?;
        let _=unique_json(&json)?;
        let original:CharacterRecord=serde_json::from_str(&json).map_err(|_|InvalidData)?;
        if id==0||ordinal<0||!ids.contains(&account_id)||original.id!=id||original.account_id!=account_id||original.slot!=slot||original.name!=name||
            !unique_json(&original.state_json)?.is_object()||!character_ids.insert(id)||!ordinals.insert(ordinal)||!slots.insert((account_id.clone(),slot)){return Err(InvalidData);}
        characters.push(CharacterImage{id,account_id,slot,name,ordinal,json});
    }
    if let Some(max) = character_ids.last() {
        if !global
            .get("NextCharId")
            .and_then(Value::as_i64)
            .is_some_and(|n| n > i64::from(*max) && n <= i64::from(i32::MAX))
        {
            return Err(InvalidData);
        }
    }
    let mut keys = BTreeSet::new();
    let mut documents = Vec::new();
    for raw in sql
        .query_iter(
            "SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",
        )
        .map_err(|_| Unavailable)?
    {
        let (key, revision, json): (String, i64, String) = row(raw.map_err(|_| Unavailable)?)?;
        // Original ValidateKey and O009 exact key convention.
        if revision < 1
            || key.is_empty()
            || key.len() > 128
            || !key.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.')
            })
            || !keys.insert(key.clone())
            || unique_json(&json).is_err()
        {
            return Err(InvalidData);
        }
        documents.push(DocumentImage {
            key,
            revision,
            json,
        });
    }
    if (
        accounts.len() as u64,
        characters.len() as u64,
        documents.len() as u64,
    ) != (counts.accounts, counts.characters, counts.documents)
    {
        return Err(InvalidData);
    }
    Ok(Image {
        format: 1,
        schema: 1,
        created_utc,
        revision,
        globals,
        accounts,
        characters,
        documents,
    })
}

fn snapshot(config: &NativeMysqlConfig) -> Result<Image> {
    let mut sql = NativeMysqlStore::connection(config).map_err(|_| Unavailable)?;
    // A single read-only, repeatable-read consistent snapshot for validation
    // and all physical source rows. No initialization or SQL mutation.
    sql.query_drop("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ")
        .map_err(|_| Unavailable)?;
    sql.query_drop("START TRANSACTION WITH CONSISTENT SNAPSHOT, READ ONLY")
        .map_err(|_| Unavailable)?;
    let image = capture(&mut sql);
    sql.query_drop("ROLLBACK").map_err(|_| Unavailable)?;
    image
}

fn identity(m: &Metadata) -> (u64, u64, u32) {
    (m.dev(), m.ino(), m.uid())
}
struct PrivateDir {
    path: PathBuf,
    file: File,
    owner: (u64, u64, u32),
}
impl PrivateDir {
    fn open(path: &Path) -> Result<Self> {
        let uid = fs::metadata("/proc/self").map_err(|_| InvalidPath)?.uid();
        let before = fs::symlink_metadata(path).map_err(|_| InvalidPath)?;
        if !path.is_absolute()
            || !before.is_dir()
            || before.uid() != uid
            || before.mode() & 0o077 != 0
            || fs::canonicalize(path).map_err(|_| InvalidPath)?.as_os_str() != path.as_os_str()
        {
            return Err(InvalidPath);
        }
        let file = File::open(path).map_err(|_| InvalidPath)?;
        if identity(&file.metadata().map_err(|_| InvalidPath)?) != identity(&before) {
            return Err(InvalidPath);
        }
        Ok(Self {
            path: path.into(),
            file,
            owner: identity(&before),
        })
    }
    fn check(&self) -> Result<()> {
        let m = fs::symlink_metadata(&self.path).map_err(|_| InvalidPath)?;
        if !m.is_dir()
            || m.mode() & 0o077 != 0
            || identity(&m) != self.owner
            || fs::canonicalize(&self.path)
                .map_err(|_| InvalidPath)?
                .as_os_str()
                != self.path.as_os_str()
            || identity(&self.file.metadata().map_err(|_| InvalidPath)?) != self.owner
        {
            return Err(InvalidPath);
        }
        Ok(())
    }
    // Anchor all filesystem operations to this process's already-open own
    // directory descriptor. A renamed/replaced parent cannot redirect them.
    fn anchored(&self, name: &str) -> PathBuf {
        PathBuf::from(format!("/proc/self/fd/{}", self.file.as_raw_fd())).join(name)
    }
    fn new_name(&self, name: &str) -> Result<()> {
        self.check()?;
        match fs::symlink_metadata(self.anchored(name)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Ok(_) => Err(Occupied),
            Err(_) => Err(InvalidPath),
        }
    }
}

fn lock_required(runtime: &Path, lock: &File) -> Result<()> {
    let directory = PrivateDir::open(runtime).map_err(|_| RuntimeLock)?;
    let actual = fs::symlink_metadata(directory.anchored("dof100-native-host.lock"))
        .map_err(|_| RuntimeLock)?;
    let held = lock.metadata().map_err(|_| RuntimeLock)?;
    if !actual.is_file()
        || actual.nlink() != 1
        || actual.len() != 0
        || actual.mode() & 0o077 != 0
        || actual.uid() != directory.owner.2
        || identity(&actual) != identity(&held)
    {
        return Err(RuntimeLock);
    }
    // Also requires the exact file handle to have/acquire the exclusive lock.
    FileExt::try_lock_exclusive(lock).map_err(|_| RuntimeLock)?;
    directory.check().map_err(|_| RuntimeLock)
}

struct Temporary<'a> {
    dir: &'a PrivateDir,
    name: String,
    file_id: (u64, u64, u32),
}
impl Temporary<'_> {
    fn check(&self) -> Result<()> {
        self.dir.check()?;
        let m = fs::symlink_metadata(self.dir.anchored(&self.name)).map_err(|_| OutputFailed)?;
        if !m.is_file() || m.mode() & 0o077 != 0 || m.nlink() != 1 || identity(&m) != self.file_id {
            return Err(OutputFailed);
        }
        Ok(())
    }
    fn remove(&self) -> Result<()> {
        // Remove only this verified inode. A failed cleanup can never remove
        // the published path or another process's replacement temporary file.
        let path = self.dir.anchored(&self.name);
        let m = fs::symlink_metadata(&path).map_err(|_| OutputFailed)?;
        if !m.is_file()
            || identity(&m) != self.file_id
            || m.mode() & 0o077 != 0
            || !(1..=2).contains(&m.nlink())
        {
            return Err(OutputFailed);
        }
        fs::remove_file(path).map_err(|_| OutputFailed)
    }
}
impl Drop for Temporary<'_> {
    fn drop(&mut self) {
        let _ = self.remove();
    }
}

struct Bounded<'a, W> {
    inner: &'a mut W,
    remaining: u64,
    exceeded: bool,
}
impl<W: Write> Write for Bounded<'_, W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() as u64 > self.remaining {
            self.exceeded = true;
            return Err(io::ErrorKind::InvalidData.into());
        }
        let n = self.inner.write(bytes)?;
        self.remaining -= n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

fn publish(image: &Image, dir: &PrivateDir, name: &str) -> Result<()> {
    dir.new_name(name)?;
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|_| OutputFailed)?;
    let temp_name = format!(
        ".dof100-backup-{}.tmp",
        random
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect::<String>()
    );
    let file = OpenOptions::new()
        .write(true)
        .read(true)
        .create_new(true)
        .mode(0o600)
        .open(dir.anchored(&temp_name))
        .map_err(|_| OutputFailed)?;
    let m = file.metadata().map_err(|_| OutputFailed)?;
    let temp = Temporary {
        dir,
        name: temp_name,
        file_id: identity(&m),
    };
    if !m.is_file() || m.uid() != dir.owner.2 || m.nlink() != 1 || m.mode() & 0o777 != 0o600 {
        return Err(OutputFailed);
    }
    temp.check()?;
    let mut zip = ZipWriter::new(file);
    zip.start_file(
        ENTRY,
        SimpleFileOptions::default()
            .compression_method(CompressionMethod::Stored)
            .unix_permissions(0o600),
    )
    .map_err(|_| OutputFailed)?;
    let mut bounded = Bounded {
        inner: &mut zip,
        remaining: MAX_IMAGE,
        exceeded: false,
    };
    if serde_json::to_writer(&mut bounded, image).is_err() {
        return Err(if bounded.exceeded {
            TooLarge
        } else {
            OutputFailed
        });
    }
    let file = zip.finish().map_err(|_| OutputFailed)?;
    file.sync_all().map_err(|_| OutputFailed)?;
    temp.check()?;
    dir.new_name(name)?;
    // Atomic create-only publication in the same private directory. Unlike
    // rename on Unix, hard_link cannot overwrite an existing destination.
    fs::hard_link(dir.anchored(&temp.name), dir.anchored(name)).map_err(|e| {
        if e.kind() == io::ErrorKind::AlreadyExists {
            Occupied
        } else {
            OutputFailed
        }
    })?;
    // After the link succeeds, never delete or overwrite the destination even
    // if a final directory fsync fails. Report uncertain publication instead.
    (|| {
        let dest = fs::symlink_metadata(dir.anchored(name)).map_err(|_| PublishedUncertain)?;
        if !dest.is_file()
            || identity(&dest) != temp.file_id
            || dest.mode() & 0o777 != 0o600
            || dest.nlink() != 2
        {
            return Err(PublishedUncertain);
        }
        dir.file.sync_all().map_err(|_| PublishedUncertain)?;
        temp.remove().map_err(|_| PublishedUncertain)?;
        dir.file.sync_all().map_err(|_| PublishedUncertain)?;
        dir.check().map_err(|_| PublishedUncertain)
    })()
}

impl NativeMysqlStore {
    /// Validate the explicit runtime directory's current private ownership
    /// before the caller may create/acquire the normal local lock file.
    pub fn validate_private_backup_runtime(runtime: &Path) -> Result<()> {
        PrivateDir::open(runtime)?.check().map_err(|_| RuntimeLock)
    }
    /// Explicit local operator, existing private configured runtime lock and
    /// new owner-only ZIP path. No source row is returned to caller/stdout.
    pub fn create_private_backup(
        config: NativeMysqlConfig,
        runtime: &Path,
        lock: &File,
        destination: &Path,
    ) -> Result<()> {
        lock_required(runtime, lock)?;
        if !destination.is_absolute() {
            return Err(InvalidPath);
        }
        let parent = destination.parent().ok_or(InvalidPath)?;
        let name = destination
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or(InvalidPath)?;
        if name.len() > 128
            || !name.ends_with(".zip")
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
            || name.starts_with('.')
            || destination.as_os_str() != parent.join(name).as_os_str()
        {
            return Err(InvalidPath);
        }
        let dir = PrivateDir::open(parent)?;
        dir.new_name(name)?;
        let image = snapshot(&config)?;
        lock_required(runtime, lock)?;
        publish(&image, &dir, name)
    }
}

mod restore_generated;
pub use restore_generated::PrivateRestoreError;
