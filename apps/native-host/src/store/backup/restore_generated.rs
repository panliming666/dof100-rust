//! Detached O010 generated empty-target restore candidate.
//! No general host or database route. Only the reviewed native O008 Stored image
//! from one generated local fixture, never a real or preexisting data target.
use super::*;
use std::io::Read;
use zip::ZipArchive;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrivateRestoreError {
    InvalidScope,
    InvalidArchive,
    TargetNotEmpty,
    Unavailable,
    OutcomeUnknown,
}
impl fmt::Display for PrivateRestoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "native isolated empty restore: {self:?}")
    }
}
impl std::error::Error for PrivateRestoreError {}
type RestoreResult<T> = std::result::Result<T, PrivateRestoreError>;
use PrivateRestoreError::{
    InvalidArchive, InvalidScope, OutcomeUnknown, TargetNotEmpty, Unavailable,
};

fn generated_suffix<'a>(name: &'a str, prefix: &str) -> Option<&'a str> {
    let s = name.strip_prefix(prefix)?;
    (!s.is_empty() && s.len() <= 32 && s.bytes().all(|b| b.is_ascii_digit())).then_some(s)
}
fn generated_user(user: &str) -> bool {
    user.strip_prefix("audit_").is_some_and(|s| {
        s.len() == 12
            && s.bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    })
}
fn generated_owner(owner: &str) -> bool {
    owner.strip_prefix("fixture_").is_some_and(|s| {
        s.len() == 12
            && s.bytes()
                .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
    })
}
fn fixed_capture_timestamp(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 27
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
        || b[19] != b'.'
        || b[26] != b'Z'
    {
        return false;
    }
    let num = |a: usize, z: usize| -> Option<u32> {
        let x = b.get(a..z)?;
        if !x.iter().all(u8::is_ascii_digit) {
            return None;
        }
        std::str::from_utf8(x).ok()?.parse().ok()
    };
    let (Some(y), Some(m), Some(d), Some(h), Some(min), Some(sec), Some(_)) = (
        num(0, 4),
        num(5, 7),
        num(8, 10),
        num(11, 13),
        num(14, 16),
        num(17, 19),
        num(20, 26),
    ) else {
        return false;
    };
    let leap = y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let days = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => 0,
    };
    y > 0 && d > 0 && d <= days && h < 24 && min < 60 && sec < 60
}
fn validate_image(image: &Image, owner: &str) -> RestoreResult<()> {
    if !generated_owner(owner)
        || image.format != 1
        || image.schema != 1
        || !(0..i64::MAX).contains(&image.revision)
        || !fixed_capture_timestamp(&image.created_utc)
        || image.accounts.len() != 1
        || image.characters.len() != 1
        || image.documents.is_empty()
        || image.documents.len() as u64 + 2 > MAX_ROWS
    {
        return Err(InvalidArchive);
    }
    let global = unique_json(&image.globals).map_err(|_| InvalidArchive)?;
    if !global.is_object() || global.get("Accounts").is_some() || global.get("Characters").is_some()
    {
        return Err(InvalidArchive);
    }
    let a = &image.accounts[0];
    let c = &image.characters[0];
    let account_json = unique_json(&a.json).map_err(|_| InvalidArchive)?;
    let character_json = unique_json(&c.json).map_err(|_| InvalidArchive)?;
    if account_json.get("Id").and_then(Value::as_str) != Some(owner)
        || account_json
            .get("Created")
            .and_then(Value::as_i64)
            .is_none()
        || account_json
            .get("PasswordHash")
            .is_some_and(|v| !v.is_null() && !v.is_string())
        || character_json.get("Id").and_then(Value::as_i64) != Some(i64::from(c.id))
        || character_json.get("AccountId").and_then(Value::as_str) != Some(owner)
        || character_json.get("Slot").and_then(Value::as_i64) != Some(i64::from(c.slot))
        || character_json.get("Name").and_then(Value::as_str) != Some(c.name.as_str())
        || character_json
            .get("Level")
            .and_then(Value::as_i64)
            .is_none()
        || character_json.get("Job").and_then(Value::as_i64).is_none()
        || character_json
            .get("StateJson")
            .and_then(Value::as_str)
            .is_none()
    {
        return Err(InvalidArchive);
    }
    let ao: AccountRecord = serde_json::from_str(&a.json).map_err(|_| InvalidArchive)?;
    let co: CharacterRecord = serde_json::from_str(&c.json).map_err(|_| InvalidArchive)?;
    if a.id != owner
        || a.ordinal < 0
        || ao.id != a.id
        || c.id == 0
        || c.account_id != owner
        || c.ordinal < 0
        || c.slot != 0
        || co.id != c.id
        || co.account_id != c.account_id
        || co.slot != c.slot
        || co.name != c.name
        || c.name.encode_utf16().count() > 128
        || !unique_json(&co.state_json)
            .map_err(|_| InvalidArchive)?
            .is_object()
        || !global
            .get("NextCharId")
            .and_then(Value::as_i64)
            .is_some_and(|v| v > i64::from(c.id) && v <= i64::from(i32::MAX))
    {
        return Err(InvalidArchive);
    }
    let mut raw = image
        .globals
        .len()
        .checked_add(a.id.len())
        .and_then(|v| v.checked_add(a.json.len()))
        .and_then(|v| v.checked_add(c.account_id.len()))
        .and_then(|v| v.checked_add(c.name.len()))
        .and_then(|v| v.checked_add(c.json.len()))
        .ok_or(InvalidArchive)?;
    let mut keys = BTreeSet::new();
    for d in &image.documents {
        if d.revision < 1
            || d.key.is_empty()
            || d.key.len() > 128
            || !d.key.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'.')
            })
            || !keys.insert(&d.key)
            || unique_json(&d.json).is_err()
        {
            return Err(InvalidArchive);
        }
        raw = raw
            .checked_add(d.key.len())
            .and_then(|v| v.checked_add(d.json.len()))
            .ok_or(InvalidArchive)?;
    }
    if raw as u64 > MAX_RAW || !keys.iter().any(|key| key.as_str() == "auction-mailbox") {
        return Err(InvalidArchive);
    }
    Ok(())
}

// The only accepted filename is fixed by this detached generated fixture;
// no extraction, path enumeration, archive upload, or arbitrary directory read.
fn read_generated_archive(directory: &Path, owner: &str) -> RestoreResult<Image> {
    let dir = PrivateDir::open(directory).map_err(|_| InvalidScope)?;
    let path = dir.anchored("source-backup.zip");
    let m = fs::symlink_metadata(&path).map_err(|_| InvalidArchive)?;
    if !m.is_file()
        || m.uid() != dir.owner.2
        || m.nlink() != 1
        || m.mode() & 0o777 != 0o600
        || m.len() > MAX_IMAGE + 4096
    {
        return Err(InvalidArchive);
    }
    // Linux x86_64 O_NOFOLLOW: refuse symbolic links at open, including
    // replacements after metadata check. Other architectures are not enabled.
    let no_follow = if cfg!(target_arch = "x86_64") {
        0o400000
    } else {
        return Err(InvalidScope);
    };
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(no_follow)
        .open(&path)
        .map_err(|_| InvalidArchive)?;
    if identity(&file.metadata().map_err(|_| InvalidArchive)?) != identity(&m) {
        return Err(InvalidArchive);
    }
    let mut zip = ZipArchive::new(file).map_err(|_| InvalidArchive)?;
    if zip.len() != 1 || !zip.comment().is_empty() {
        return Err(InvalidArchive);
    }
    let entry = zip.by_index(0).map_err(|_| InvalidArchive)?;
    if entry.name() != ENTRY
        || entry.name_raw() != ENTRY.as_bytes()
        || !entry.is_file()
        || entry.compression() != CompressionMethod::Stored
        || entry.size() < 2
        || entry.size() > MAX_IMAGE
        || entry.compressed_size() != entry.size()
    {
        return Err(InvalidArchive);
    }
    let expected_size = entry.size();
    let mut bytes = Vec::new();
    entry
        .take(MAX_IMAGE + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| InvalidArchive)?;
    if bytes.len() as u64 != expected_size {
        return Err(InvalidArchive);
    }
    dir.check().map_err(|_| InvalidScope)?;
    let end = fs::symlink_metadata(&path).map_err(|_| InvalidArchive)?;
    if !end.is_file()
        || identity(&end) != identity(&m)
        || end.len() != m.len()
        || end.mtime() != m.mtime()
        || end.mtime_nsec() != m.mtime_nsec()
        || end.ctime() != m.ctime()
        || end.ctime_nsec() != m.ctime_nsec()
        || end.nlink() != 1
        || end.mode() & 0o777 != 0o600
    {
        return Err(InvalidArchive);
    }
    let json = std::str::from_utf8(&bytes).map_err(|_| InvalidArchive)?;
    let value = unique_json(json).map_err(|_| InvalidArchive)?;
    let image: Image = serde_json::from_value(value).map_err(|_| InvalidArchive)?;
    validate_image(&image, owner)?;
    Ok(image)
}

fn scalar<T: mysql::prelude::FromRow>(sql: &mut Conn, statement: &str) -> RestoreResult<T> {
    sql.query_first(statement)
        .map_err(|_| Unavailable)?
        .ok_or(Unavailable)
}
fn exact_target(sql: &mut Conn, target: &str, user: &str) -> RestoreResult<()> {
    let selected: String = scalar(sql, "SELECT DATABASE()")?;
    if selected != target {
        return Err(InvalidScope);
    }
    let current: String = scalar(sql, "SELECT CURRENT_USER()")?;
    if current.strip_suffix("@%") != Some(user) || !generated_user(user) {
        return Err(InvalidScope);
    }
    validation::schema(sql).map_err(|_| InvalidScope)?;
    if scalar::<u64>(
        sql,
        "SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE()",
    )? != 5
        || scalar::<u64>(
            sql,
            "SELECT COUNT(*) FROM information_schema.triggers WHERE trigger_schema=DATABASE()",
        )? != 0
    {
        return Err(InvalidScope);
    }
    Ok(())
}

fn restore_rows(
    sql: &mut Conn,
    target: &str,
    user: &str,
    image: &Image,
    runtime: &Path,
    lock: &File,
) -> RestoreResult<()> {
    exact_target(sql, target, user)?;
    if scalar::<u64>(sql, "SELECT COUNT(*) FROM cn100_schema")? != 1
        || scalar::<u64>(sql, "SELECT COUNT(*) FROM cn100_world")? != 1
        || scalar::<i32>(sql, "SELECT version FROM cn100_schema WHERE singleton=1")? != 1
    {
        return Err(InvalidScope);
    }
    // Source locks the singleton first. SQL-side boolean projection refuses
    // nonempty globals without transferring any prior target payload.
    let empty:Option<u8>=sql.query_first("SELECT (revision=0 AND JSON_TYPE(globals_json)='OBJECT' AND JSON_LENGTH(globals_json)=0) FROM cn100_world WHERE singleton=1 FOR UPDATE").map_err(|_|Unavailable)?;
    if empty != Some(1) {
        return Err(TargetNotEmpty);
    }
    for q in [
        "SELECT COUNT(*) FROM cn100_accounts",
        "SELECT COUNT(*) FROM cn100_characters",
        "SELECT COUNT(*) FROM cn100_documents",
    ] {
        if scalar::<u64>(sql, q)? != 0 {
            return Err(TargetNotEmpty);
        }
    }
    lock_required(runtime, lock).map_err(|_| InvalidScope)?;
    for a in &image.accounts {
        sql.exec_drop(
            "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(?,?,?)",
            (&a.id, a.ordinal, &a.json),
        )
        .map_err(|_| Unavailable)?;
    }
    for c in &image.characters {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(?,?,?,?,?,?)",(c.id,&c.account_id,c.slot,&c.name,c.ordinal,&c.json)).map_err(|_|Unavailable)?;
    }
    for d in &image.documents {
        sql.exec_drop(
            "INSERT INTO cn100_documents(document_key,revision,payload) VALUES(?,?,?)",
            (&d.key, d.revision, &d.json),
        )
        .map_err(|_| Unavailable)?;
    }
    let revision = image.revision.checked_add(1).ok_or(InvalidArchive)?;
    sql.exec_drop(
        "UPDATE cn100_world SET revision=?,globals_json=? WHERE singleton=1 AND revision=0",
        (revision, &image.globals),
    )
    .map_err(|_| Unavailable)?;
    if sql.affected_rows() != 1 {
        return Err(Unavailable);
    }
    let next = capture(sql).map_err(|_| Unavailable)?;
    if next.revision != revision
        || next.globals != image.globals
        || next.accounts != image.accounts
        || next.characters != image.characters
        || next.documents != image.documents
    {
        return Err(Unavailable);
    }
    lock_required(runtime, lock).map_err(|_| InvalidScope)?;
    Ok(())
}
impl NativeMysqlStore {
    /// Explicit local one-run generated target only; no arbitrary restore target.
    pub fn restore_generated_empty_backup(
        config: NativeMysqlConfig,
        runtime: &Path,
        lock: &File,
        archive_dir: &Path,
        source: &str,
        target: &str,
        owner: &str,
    ) -> std::result::Result<(), PrivateRestoreError> {
        let user = config
            .options
            .get_user()
            .filter(|u| generated_user(u))
            .ok_or(InvalidScope)?
            .to_owned();
        if config.options.get_ip_or_hostname() != "127.0.0.1"
            || config.options.get_tcp_port() != 33360
            || config.options.get_db_name() != Some(target)
        {
            return Err(InvalidScope);
        }
        let source_suffix =
            generated_suffix(source, "dnf100_o010_native_source_").ok_or(InvalidScope)?;
        let target_suffix =
            generated_suffix(target, "dnf100_o010_native_target_").ok_or(InvalidScope)?;
        if source_suffix != target_suffix
            || source == target
            || !generated_owner(owner)
            || runtime.file_name().and_then(|n| n.to_str()) != Some("target-runtime")
            || archive_dir.file_name().and_then(|n| n.to_str()) != Some("source-archive")
            || runtime.parent() != archive_dir.parent()
        {
            return Err(InvalidScope);
        }
        let parent = runtime.parent().ok_or(InvalidScope)?;
        if !parent
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("o010-native-"))
        {
            return Err(InvalidScope);
        }
        PrivateDir::open(parent).map_err(|_| InvalidScope)?;
        lock_required(runtime, lock).map_err(|_| InvalidScope)?;
        let image = read_generated_archive(archive_dir, owner)?;
        let mut sql = NativeMysqlStore::connection(&config).map_err(|_| Unavailable)?;
        exact_target(&mut sql, target, &user)?;
        sql.query_drop("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
            .map_err(|_| Unavailable)?;
        sql.query_drop("START TRANSACTION")
            .map_err(|_| Unavailable)?;
        match restore_rows(&mut sql, target, &user, &image, runtime, lock) {
            Ok(()) => sql.query_drop("COMMIT").map_err(|_| OutcomeUnknown),
            Err(e) => {
                sql.query_drop("ROLLBACK").map_err(|_| OutcomeUnknown)?;
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_generated_scope_and_stored_timestamp_only() {
        assert_eq!(
            generated_suffix(
                "dnf100_o010_native_target_1230001",
                "dnf100_o010_native_target_"
            ),
            Some("1230001")
        );
        assert!(generated_suffix("ordinary_live", "dnf100_o010_native_target_").is_none());
        assert!(
            generated_suffix(
                "dnf100_o010_native_target_123x",
                "dnf100_o010_native_target_"
            )
            .is_none()
        );
        assert!(generated_owner("fixture_0123456789ab"));
        assert!(!generated_owner("ordinary"));
        assert!(fixed_capture_timestamp("2028-02-29T23:59:58.123456Z"));
        for bad in [
            "2027-02-29T23:59:58.123456Z",
            "2028-02-29T24:00:00.123456Z",
            "2028-02-29T23:59:58Z",
        ] {
            assert!(!fixed_capture_timestamp(bad));
        }
    }
}
