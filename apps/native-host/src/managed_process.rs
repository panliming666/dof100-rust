//! Explicit, cooperative local ownership of only the current executable's
//! ordinary run. No PID lookup, system service, signal, arbitrary executable,
//! automatic restart, or remote management path is provided.
use crate::runtime_lock;
use fs2::FileExt;
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, &'static str>;
const DIRECTORY: &str = "native managed runtime: invalid private runtime directory";
const STATE: &str = "native managed runtime: invalid private ownership record";
const BUSY: &str = "native managed runtime: operation already in progress";
const START_FAILED: &str = "native managed runtime: child exited before readiness";
const START_TIMEOUT: &str = "native managed runtime: readiness timeout; no forced termination";
const STOP_TIMEOUT: &str = "native managed runtime: stop timeout; no forced termination";
const NOT_MANAGED: &str = "native managed runtime: no current managed child";
const OWNER: &str = "dof100-managed.owner";
const GATE: &str = "dof100-managed.launch.lock";
const WAIT: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(25);
const RECORD_LIMIT: u64 = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Identity {
    generation: String,
    pid: u32,
}
impl Identity {
    fn new(pid: u32, generation: String) -> Result<Self> {
        let value = Self { generation, pid };
        if value.pid == 0
            || value.generation.len() != 32
            || !value
                .generation
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(STATE);
        }
        Ok(value)
    }
    fn parse(bytes: &[u8]) -> Result<Self> {
        let text = std::str::from_utf8(bytes).map_err(|_| STATE)?;
        let (generation, pid) = text
            .strip_suffix('\n')
            .ok_or(STATE)?
            .split_once(' ')
            .ok_or(STATE)?;
        let value = Self::new(pid.parse().map_err(|_| STATE)?, generation.into())?;
        if value.bytes() != bytes {
            return Err(STATE);
        }
        Ok(value)
    }
    fn bytes(&self) -> Vec<u8> {
        format!("{} {}\n", self.generation, self.pid).into_bytes()
    }
    fn filename(&self, kind: &str) -> String {
        format!("dof100-managed.{}.{kind}", self.generation)
    }
}
struct PrivateDir {
    path: PathBuf,
    uid: u32,
    dev: u64,
    ino: u64,
}
impl PrivateDir {
    fn open(path: &Path) -> Result<Self> {
        let m = fs::symlink_metadata(path).map_err(|_| DIRECTORY)?;
        // The current process's own procfs directory reports its effective
        // ownership; do not inspect other PIDs. On unsupported Unix layouts
        // fail closed rather than operate in a different user's directory.
        let own_uid = fs::metadata("/proc/self").map_err(|_| DIRECTORY)?.uid();
        if m.uid() != own_uid
            || !path.is_absolute()
            || !m.is_dir()
            || m.mode() & 0o077 != 0
            || fs::canonicalize(path).map_err(|_| DIRECTORY)? != path
        {
            return Err(DIRECTORY);
        }
        Ok(Self {
            path: path.into(),
            uid: m.uid(),
            dev: m.dev(),
            ino: m.ino(),
        })
    }
    fn configured() -> Result<Self> {
        Self::open(&PathBuf::from(
            std::env::var_os("DNF100_RUNTIME_DIR").ok_or(DIRECTORY)?,
        ))
    }
    fn check_dir(&self) -> Result<()> {
        let current = Self::open(&self.path)?;
        if (current.uid, current.dev, current.ino) != (self.uid, self.dev, self.ino) {
            return Err(DIRECTORY);
        }
        Ok(())
    }
    fn file_ok(&self, m: &Metadata, size: u64) -> bool {
        m.is_file()
            && m.uid() == self.uid
            && m.nlink() == 1
            && m.mode() & 0o077 == 0
            && m.len() <= size
    }
    fn existing(&self, name: &str, limit: u64, writable: bool) -> Result<Option<(File, Metadata)>> {
        self.check_dir()?;
        let path = self.path.join(name);
        let before = match fs::symlink_metadata(&path) {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(STATE),
        };
        if !self.file_ok(&before, limit) {
            return Err(STATE);
        }
        let f = OpenOptions::new()
            .read(true)
            .write(writable)
            .open(path)
            .map_err(|_| STATE)?;
        let after = f.metadata().map_err(|_| STATE)?;
        if !self.file_ok(&after, limit)
            || (before.dev(), before.ino()) != (after.dev(), after.ino())
        {
            return Err(STATE);
        }
        Ok(Some((f, after)))
    }
    fn create(&self, name: &str, bytes: &[u8]) -> Result<File> {
        self.check_dir()?;
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(self.path.join(name))
            .map_err(|_| STATE)?;
        if !self.file_ok(&file.metadata().map_err(|_| STATE)?, 0) {
            return Err(STATE);
        }
        file.write_all(bytes).map_err(|_| STATE)?;
        file.sync_all().map_err(|_| STATE)?;
        Ok(file)
    }
    fn record(&self, name: &str) -> Result<Option<Identity>> {
        let Some((file, _)) = self.existing(name, RECORD_LIMIT, false)? else {
            return Ok(None);
        };
        let mut bytes = Vec::new();
        file.take(RECORD_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| STATE)?;
        if bytes.len() as u64 > RECORD_LIMIT {
            return Err(STATE);
        }
        Identity::parse(&bytes).map(Some)
    }
    fn remove_record(&self, name: &str, expected: &Identity) -> Result<()> {
        let Some((f, m)) = self.existing(name, RECORD_LIMIT, false)? else {
            return Ok(());
        };
        let mut bytes = Vec::new();
        f.take(RECORD_LIMIT + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| STATE)?;
        if bytes != expected.bytes() {
            return Err(STATE);
        }
        self.remove_exact_file(name, &m, RECORD_LIMIT)
    }
    fn remove_exact_file(&self, name: &str, old: &Metadata, limit: u64) -> Result<()> {
        self.check_dir()?;
        let m = fs::symlink_metadata(self.path.join(name)).map_err(|_| STATE)?;
        if !self.file_ok(&m, limit) || (m.dev(), m.ino()) != (old.dev(), old.ino()) {
            return Err(STATE);
        }
        fs::remove_file(self.path.join(name)).map_err(|_| STATE)
    }
    fn empty_lock(&self, name: &str) -> Result<File> {
        let f = match self.existing(name, 0, true)? {
            Some((f, _)) => f,
            None => self.create(name, &[])?,
        };
        FileExt::try_lock_exclusive(&f).map_err(|_| BUSY)?;
        Ok(f)
    }
    fn active_lease(&self, id: &Identity) -> Result<bool> {
        let Some((f, _)) = self.existing(&id.filename("lease"), 0, false)? else {
            return Ok(false);
        };
        match FileExt::try_lock_shared(&f) {
            Ok(()) => Ok(false),
            Err(e) if e.kind() == fs2::lock_contended_error().kind() => Ok(true),
            Err(_) => Err(STATE),
        }
    }
    fn request_stop(&self, id: &Identity) -> Result<()> {
        if self.record(OWNER)?.as_ref() != Some(id) {
            return Err(NOT_MANAGED);
        }
        let name = id.filename("stop");
        match self.record(&name)? {
            Some(existing) if &existing == id => Ok(()),
            Some(_) => Err(STATE),
            None => self.create(&name, &id.bytes()).map(|_| ()),
        }
    }
    // The caller holds both the launch gate and the original runtime lock,
    // proving that no normal or managed child currently owns the root.
    fn clear_stale(&self) -> Result<()> {
        let Some(id) = self.record(OWNER)? else {
            return Ok(());
        };
        let lease_name = id.filename("lease");
        let lease = self.existing(&lease_name, 0, true)?;
        if let Some((f, _)) = &lease {
            FileExt::try_lock_exclusive(f).map_err(|_| BUSY)?;
        }
        for kind in ["ready", "stop"] {
            self.remove_record(&id.filename(kind), &id)?;
        }
        self.remove_record(OWNER, &id)?;
        if let Some((_f, m)) = lease {
            self.remove_exact_file(&lease_name, &m, 0)?;
        }
        Ok(())
    }
}

fn generation() -> Result<String> {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| STATE)?;
    Ok(bytes.iter().map(|x| format!("{x:02x}")).collect())
}
fn read_bootstrap(mut reader: impl Read) -> Result<Identity> {
    let mut bytes = Vec::new();
    (&mut reader)
        .take(RECORD_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| STATE)?;
    if bytes.len() as u64 > RECORD_LIMIT {
        return Err(STATE);
    }
    let id = Identity::parse(&bytes)?;
    if id.pid != std::process::id() {
        return Err(NOT_MANAGED);
    }
    Ok(id)
}

/// One managed child owns the original runtime lock plus its unique generation
/// lease. Its owner record cannot be consumed by an unrelated normal run.
pub(crate) struct ManagedChild {
    directory: PrivateDir,
    id: Identity,
    _runtime: File,
    lease: File,
}
impl ManagedChild {
    fn enter(directory: PrivateDir, id: Identity) -> Result<Self> {
        if directory.record(OWNER)?.as_ref() != Some(&id) {
            return Err(NOT_MANAGED);
        }
        let runtime = runtime_lock::acquire_at(&directory.path)?;
        if directory.record(OWNER)?.as_ref() != Some(&id) {
            return Err(NOT_MANAGED);
        }
        let lease = directory.create(&id.filename("lease"), &[])?;
        FileExt::try_lock_exclusive(&lease).map_err(|_| BUSY)?;
        Ok(Self {
            directory,
            id,
            _runtime: runtime,
            lease,
        })
    }
    pub(crate) fn mark_ready(&self) -> Result<bool> {
        if self.stop_requested() {
            return Ok(false);
        }
        if self.directory.record(OWNER)?.as_ref() != Some(&self.id) {
            return Err(NOT_MANAGED);
        }
        self.directory
            .create(&self.id.filename("ready"), &self.id.bytes())?;
        Ok(true)
    }
    pub(crate) fn stop_requested(&self) -> bool {
        // A malformed, stale or foreign request is not a stop command.
        self.directory.record(OWNER).ok().flatten().as_ref() == Some(&self.id)
            && self
                .directory
                .record(&self.id.filename("stop"))
                .ok()
                .flatten()
                .as_ref()
                == Some(&self.id)
    }
    pub(crate) fn clear_ready(&self) -> Result<()> {
        self.directory
            .remove_record(&self.id.filename("ready"), &self.id)
    }
}
impl Drop for ManagedChild {
    fn drop(&mut self) {
        // Services have been cooperatively joined (or startup failed); clean
        // only records that still match this child. The runtime lock is held
        // until this destructor and its fields finish.
        let _ = self.clear_ready();
        let _ = self
            .directory
            .remove_record(&self.id.filename("stop"), &self.id);
        let _ = self.directory.remove_record(OWNER, &self.id);
        if let Ok(m) = self.lease.metadata() {
            let _ = self
                .directory
                .remove_exact_file(&self.id.filename("lease"), &m, 0);
        }
    }
}
pub(crate) fn enter_configured() -> Result<ManagedChild> {
    let directory = PrivateDir::configured()?;
    let id = read_bootstrap(io::stdin().lock())?;
    ManagedChild::enter(directory, id)
}

// Only start() constructs the production command, precisely the current
// executable and fixed ordinary managed run mode. A test-only caller uses the
// same controller with its own synthetic test process.
fn start_command(directory: &PrivateDir, mut command: Command, timeout: Duration) -> Result<Child> {
    let _gate = directory.empty_lock(GATE)?;
    let original = runtime_lock::acquire_at(&directory.path)?;
    directory.clear_stale()?;
    let token = generation()?;
    drop(original);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let mut child = command.spawn().map_err(|_| START_FAILED)?;
    let id = Identity::new(child.id(), token)?;
    let mut pipe = child.stdin.take().ok_or(START_FAILED)?;
    directory.create(OWNER, &id.bytes())?;
    pipe.write_all(&id.bytes()).map_err(|_| START_FAILED)?;
    drop(pipe);
    let deadline = Instant::now() + timeout;
    loop {
        if child.try_wait().map_err(|_| START_FAILED)?.is_some() {
            if let Ok(_runtime) = runtime_lock::acquire_at(&directory.path) {
                let _ = directory.clear_stale();
            }
            return Err(START_FAILED);
        }
        let observed = directory.record(&id.filename("ready"));
        if observed.as_ref().is_ok_and(|r| r.as_ref() == Some(&id))
            && matches!(directory.active_lease(&id), Ok(true))
            && matches!(runtime_lock::is_held_at(&directory.path), Ok(true))
            && child.try_wait().map_err(|_| START_FAILED)?.is_none()
        {
            return Ok(child);
        }
        // A newly created ready file can briefly be incomplete. Never
        // interpret that as ready; poll until the exact record is available.
        if Instant::now() >= deadline {
            // The parent holds the real Child it just launched. This is a
            // cooperative request for that one generation, never a kill.
            let _ = directory.request_stop(&id);
            return Err(START_TIMEOUT);
        }
        thread::sleep(POLL);
    }
}
fn stop_command(directory: &PrivateDir, timeout: Duration) -> Result<()> {
    let _gate = directory.empty_lock(GATE)?;
    let id = directory.record(OWNER)?.ok_or(NOT_MANAGED)?;
    if !directory.active_lease(&id)? || !runtime_lock::is_held_at(&directory.path)? {
        return Err(NOT_MANAGED);
    }
    directory.request_stop(&id)?;
    let deadline = Instant::now() + timeout;
    loop {
        let current = directory.record(OWNER)?;
        if current.is_none()
            && !directory.active_lease(&id)?
            && !runtime_lock::is_held_at(&directory.path)?
        {
            return Ok(());
        }
        if current.as_ref().is_some_and(|record| record != &id) || Instant::now() >= deadline {
            return Err(STOP_TIMEOUT);
        }
        thread::sleep(POLL);
    }
}

/// Read-only observation of a previously completed managed startup.
/// A positive result is not a service-health check or an authorization.
/// Resample the exact owner generation, its readiness/stop records and
/// both existing locks. An absent, malformed or changing record is not ready.
fn startup_observed(directory: &PrivateDir) -> bool {
    let Some(id) = directory.record(OWNER).ok().flatten() else {
        return false;
    };
    (0..2).all(|_| {
        directory.record(OWNER).ok().flatten().as_ref() == Some(&id)
            && directory
                .record(&id.filename("ready"))
                .ok()
                .flatten()
                .as_ref()
                == Some(&id)
            && matches!(directory.active_lease(&id), Ok(true))
            && matches!(runtime_lock::is_held_at(&directory.path), Ok(true))
            && matches!(directory.record(&id.filename("stop")), Ok(None))
    })
}

pub(crate) fn configured_startup_observation() -> &'static str {
    if PrivateDir::configured().is_ok_and(|directory| startup_observed(&directory)) {
        "startup completed (observed marker, not a health check)"
    } else {
        "not confirmed"
    }
}

pub(crate) fn start() -> Result<()> {
    let directory = PrivateDir::configured()?;
    // Linux executes our existing image rather than resolving a mutable
    // installation path again. This is only our own procfs entry.
    let executable = Path::new("/proc/self/exe");
    if !fs::metadata(executable)
        .map_err(|_| START_FAILED)?
        .is_file()
    {
        return Err(START_FAILED);
    }
    let cwd = std::env::current_dir()
        .and_then(fs::canonicalize)
        .map_err(|_| DIRECTORY)?;
    let mut command = Command::new(executable);
    command.args(["run", "--managed-local"]).current_dir(cwd);
    let _child = start_command(&directory, command, WAIT)?;
    println!("Native managed runtime: ready");
    Ok(())
}
pub(crate) fn stop() -> Result<()> {
    stop_command(&PrivateDir::configured()?, WAIT)?;
    println!("Native managed runtime: stopped");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt, symlink};
    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            let path = std::env::temp_dir()
                .canonicalize()
                .unwrap()
                .join(format!("native-managed-{}", generation().unwrap()));
            fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            Self(path)
        }
        fn dir(&self) -> PrivateDir {
            PrivateDir::open(&self.0).unwrap()
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn synthetic(directory: &PrivateDir, mode: &str) -> Command {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .env_clear()
            .env("DNF100_RUNTIME_DIR", &directory.path)
            .env("MANAGED_SYNTHETIC_MODE", mode)
            .args([
                "--ignored",
                "--exact",
                "managed_process::tests::synthetic_child",
            ]);
        command
    }
    #[test]
    #[ignore = "synthetic subprocess selected only by local controller tests"]
    fn synthetic_child() {
        let mode = std::env::var("MANAGED_SYNTHETIC_MODE").unwrap();
        let child = enter_configured().unwrap();
        if mode == "fail" {
            return;
        }
        if mode == "slow" {
            thread::sleep(Duration::from_millis(400));
        }
        let ready = child.mark_ready().unwrap();
        if mode == "slow" {
            assert!(!ready);
            return;
        }
        assert!(ready);
        if mode == "ignore" {
            thread::sleep(Duration::from_millis(600));
            return;
        }
        let until = Instant::now() + Duration::from_secs(4);
        while !child.stop_requested() && Instant::now() < until {
            thread::sleep(POLL);
        }
        assert!(child.stop_requested());
    }
    #[test]
    fn startup_status_is_read_only_and_requires_exact_active_generation() {
        // Synthetic private marker/lock fixtures only. No child or service
        // is started. The status observer itself creates or removes nothing.
        let temp = Temp::new();
        let directory = temp.dir();
        let read_image = || {
            fs::read_dir(&directory.path)
                .unwrap()
                .map(|entry| {
                    let entry = entry.unwrap();
                    (entry.file_name(), fs::read(entry.path()).unwrap())
                })
                .collect::<std::collections::BTreeMap<_, _>>()
        };
        let observe = |expected| {
            let before = read_image();
            assert_eq!(startup_observed(&directory), expected);
            assert_eq!(read_image(), before);
        };
        observe(false);
        let original = runtime_lock::acquire_at(&directory.path).unwrap();
        observe(false); // foreground ownership is not managed readiness
        let id = Identity::new(1, generation().unwrap()).unwrap();
        let foreign = Identity::new(1, generation().unwrap()).unwrap();
        directory.create(OWNER, &id.bytes()).unwrap();
        observe(false); // no readiness or generation lease
        let lease = directory.create(&id.filename("lease"), &[]).unwrap();
        FileExt::try_lock_exclusive(&lease).unwrap();
        observe(false); // startup not complete
        let ready = id.filename("ready");
        directory.create(&ready, &foreign.bytes()).unwrap();
        observe(false); // wrong generation, even if the PID is identical
        directory.remove_record(&ready, &foreign).unwrap();
        directory.create(&ready, &id.bytes()).unwrap();
        observe(true);
        directory.create(&id.filename("stop"), b"invalid").unwrap();
        observe(false); // unreadable stop record does not permit positive
        fs::remove_file(directory.path.join(id.filename("stop"))).unwrap();
        directory.create(&id.filename("stop"), &id.bytes()).unwrap();
        observe(false); // exact stop already requested
        directory.remove_record(&id.filename("stop"), &id).unwrap();
        observe(true);
        drop(original);
        observe(false); // marker + lease without runtime ownership
        let original = runtime_lock::acquire_at(&directory.path).unwrap();
        drop(lease);
        observe(false); // stale ready/owner even with a foreground lock
        drop(original);
        observe(false);
    }

    const TEST_WAIT: Duration = Duration::from_secs(3);
    #[test]
    fn real_child_ready_duplicate_rejection_and_cooperative_stop() {
        let tmp = Temp::new();
        let dir = tmp.dir();
        let mut child = start_command(&dir, synthetic(&dir, "normal"), TEST_WAIT).unwrap();
        let record = dir.record(OWNER).unwrap().unwrap();
        assert_eq!(child.id(), record.pid);
        assert!(dir.active_lease(&record).unwrap());
        assert!(start_command(&dir, synthetic(&dir, "normal"), TEST_WAIT).is_err());
        let foreign = Identity::new(record.pid, generation().unwrap()).unwrap();
        dir.create(&foreign.filename("stop"), &foreign.bytes())
            .unwrap();
        assert!(child.try_wait().unwrap().is_none());
        stop_command(&dir, TEST_WAIT).unwrap();
        assert!(child.wait().unwrap().success());
        assert!(dir.record(OWNER).unwrap().is_none());
        assert_eq!(
            dir.record(&foreign.filename("stop")).unwrap(),
            Some(foreign)
        );
        assert!(!runtime_lock::is_held_at(&dir.path).unwrap());
    }
    #[test]
    fn stale_generation_and_other_root_cannot_stop_current_child() {
        let a = Temp::new();
        let b = Temp::new();
        let da = a.dir();
        let db = b.dir();
        let mut child = start_command(&da, synthetic(&da, "normal"), TEST_WAIT).unwrap();
        let owner = da.record(OWNER).unwrap().unwrap();
        let stale = Identity::new(owner.pid, generation().unwrap()).unwrap();
        db.create(OWNER, &stale.bytes()).unwrap();
        assert_eq!(stop_command(&db, TEST_WAIT), Err(NOT_MANAGED));
        assert!(db.record(&stale.filename("stop")).unwrap().is_none());
        assert!(child.try_wait().unwrap().is_none());
        let mut second = start_command(&db, synthetic(&db, "normal"), TEST_WAIT).unwrap();
        assert_ne!(db.record(OWNER).unwrap().unwrap(), stale);
        stop_command(&db, TEST_WAIT).unwrap();
        assert!(second.wait().unwrap().success());
        assert!(child.try_wait().unwrap().is_none());
        stop_command(&da, TEST_WAIT).unwrap();
        assert!(child.wait().unwrap().success());
    }
    #[test]
    fn failed_start_no_ready_and_recovery() {
        let t = Temp::new();
        let d = t.dir();
        assert_eq!(
            start_command(&d, synthetic(&d, "fail"), TEST_WAIT).unwrap_err(),
            START_FAILED
        );
        assert!(d.record(OWNER).unwrap().is_none());
        let mut child = start_command(&d, synthetic(&d, "normal"), TEST_WAIT).unwrap();
        stop_command(&d, TEST_WAIT).unwrap();
        assert!(child.wait().unwrap().success());
    }
    #[test]
    fn startup_and_stop_timeouts_never_force_exit() {
        let t = Temp::new();
        let d = t.dir();
        assert_eq!(
            start_command(&d, synthetic(&d, "slow"), Duration::from_millis(100)).unwrap_err(),
            START_TIMEOUT
        );
        let until = Instant::now() + TEST_WAIT;
        while d.record(OWNER).unwrap().is_some() && Instant::now() < until {
            thread::sleep(POLL);
        }
        assert!(d.record(OWNER).unwrap().is_none());
        let mut child = start_command(&d, synthetic(&d, "ignore"), TEST_WAIT).unwrap();
        assert_eq!(
            stop_command(&d, Duration::from_millis(50)),
            Err(STOP_TIMEOUT)
        );
        assert!(child.try_wait().unwrap().is_none());
        assert!(child.wait().unwrap().success());
        assert!(d.record(OWNER).unwrap().is_none());
    }
    #[test]
    fn malformed_links_and_nonprivate_directory_are_rejected() {
        let t = Temp::new();
        let d = t.dir();
        let unrelated = t.0.join("unrelated");
        fs::write(&unrelated, b"synthetic").unwrap();
        symlink(&unrelated, t.0.join(OWNER)).unwrap();
        assert!(start_command(&d, synthetic(&d, "normal"), TEST_WAIT).is_err());
        assert_eq!(fs::read(&unrelated).unwrap(), b"synthetic");
        fs::remove_file(t.0.join(OWNER)).unwrap();
        fs::hard_link(&unrelated, t.0.join(OWNER)).unwrap();
        assert!(stop_command(&d, TEST_WAIT).is_err());
        assert_eq!(fs::read(&unrelated).unwrap(), b"synthetic");
        fs::remove_file(t.0.join(OWNER)).unwrap();
        fs::set_permissions(&t.0, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(PrivateDir::open(&t.0).is_err());
    }
    #[test]
    fn identity_is_canonical_not_a_pid_only() {
        for invalid in [
            b"1\n".as_slice(),
            b"ffffffffffffffffffffffffffffffff 0\n",
            b"ffffffffffffffffffffffffffffffff 0001\n",
            b"../bad 1\n",
        ] {
            assert!(Identity::parse(invalid).is_err());
        }
        let id = Identity::new(std::process::id(), generation().unwrap()).unwrap();
        assert_eq!(read_bootstrap(id.bytes().as_slice()).unwrap(), id);
    }
}
