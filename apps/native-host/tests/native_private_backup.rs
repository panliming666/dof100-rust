//! Actual explicit local backup test on one generated disposable schema.
//! Archive contents remain in the per-run private directory; only fixed
//! stages/summary are printed. No real accounts, backups or restore operation.
#![cfg(target_os = "linux")]
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    store::{NativeMysqlConfig, NativeMysqlStore},
};
use fs2::FileExt;
use mysql::{Conn, OptsBuilder, TxOpts, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    fs::{self, File, OpenOptions},
    io::Read,
    os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use zip::ZipArchive;

struct Fixture {
    database: String,
    user: String,
    sql_secret: String,
    owner: String,
    password: String,
    root: PathBuf,
    runtime: PathBuf,
    output: PathBuf,
}
fn generated(v: &str, prefix: &str, n: usize) -> bool {
    v.strip_prefix(prefix).is_some_and(|tail| {
        tail.len() == n
            && tail
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}
fn private_dir(path: &Path) {
    fs::DirBuilder::new().mode(0o700).create(path).unwrap();
    assert!(fs::metadata(path).unwrap().mode() & 0o777 == 0o700);
}
impl Fixture {
    fn new() -> Self {
        let req = |k: &str| std::env::var(k).expect("generated backup test environment");
        let root = PathBuf::from(req("PRIVATE_BACKUP_TEST_ROOT"));
        let m = fs::symlink_metadata(&root).unwrap();
        assert!(
            root.is_absolute()
                && fs::canonicalize(&root).unwrap().as_os_str() == root.as_os_str()
                && m.is_dir()
                && m.mode() & 0o077 == 0
                && m.uid() == fs::metadata("/proc/self").unwrap().uid()
        );
        let runtime = root.join("runtime");
        let output = root.join("output");
        private_dir(&runtime);
        private_dir(&output);
        let f = Self {
            database: req("PRIVATE_BACKUP_TEST_DATABASE"),
            user: req("PRIVATE_BACKUP_TEST_SQL_USER"),
            sql_secret: req("PRIVATE_BACKUP_TEST_SQL_PASSWORD"),
            owner: req("PRIVATE_BACKUP_TEST_OWNER"),
            password: req("PRIVATE_BACKUP_TEST_PASSWORD"),
            root,
            runtime,
            output,
        };
        assert!(
            f.database
                .strip_prefix("dnf100_o008_native_")
                .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
        );
        assert!(
            generated(&f.user, "audit_", 12)
                && generated(&f.sql_secret, "", 48)
                && generated(&f.owner, "fixture_", 12)
                && generated(&f.password, "", 48)
        );
        f
    }
    fn config(&self) -> NativeMysqlConfig {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &self.database,
            &self.user,
            self.sql_secret.clone(),
        )
        .unwrap()
    }
    fn sql(&self) -> Conn {
        Conn::new(
            OptsBuilder::new()
                .ip_or_hostname(Some("127.0.0.1"))
                .tcp_port(33360)
                .prefer_socket(false)
                .db_name(Some(&self.database))
                .user(Some(&self.user))
                .pass(Some(self.sql_secret.clone())),
        )
        .unwrap()
    }
    fn command(&self, target: &Path, runtime: bool) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_dof100-native-host"));
        c.env_clear()
            .env("DNF100_DB_ADDRESS", "127.0.0.1:33360")
            .env("DNF100_DATABASE", &self.database)
            .env("DNF100_DB_USER", &self.user)
            .env("DNF100_DB_PASSWORD", &self.sql_secret);
        if runtime {
            c.env("DNF100_RUNTIME_DIR", &self.runtime);
        }
        c.args(["backup-mysql", "--output"]).arg(target);
        c
    }
    fn cli(&self, target: &Path, runtime: bool) -> Output {
        let result = self.command(target, runtime).output().unwrap();
        for secret in [&self.owner, &self.password, &self.sql_secret, &self.user] {
            assert!(
                !result
                    .stdout
                    .windows(secret.len())
                    .any(|v| v == secret.as_bytes())
                    && !result
                        .stderr
                        .windows(secret.len())
                        .any(|v| v == secret.as_bytes()),
                "no private output"
            );
        }
        result
    }
}
fn success(output: &Output) -> bool {
    output.status.success()
        && output.stderr.is_empty()
        && output.stdout == b"Native private backup: ok (new source-compatible ZIP)\n"
}
fn refused(output: &Output) {
    assert!(
        !output.status.success() && output.stdout.is_empty(),
        "backup refusal, private stderr withheld"
    );
}
fn empty_target(path: &Path) {
    assert!(fs::symlink_metadata(path).is_err(), "no archive on failure");
}
fn physical(sql: &mut Conn) -> Value {
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    let accounts:Vec<(String,i32,String)>=sql.query("SELECT account_id,ordinal_value,snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id").unwrap();
    let characters:Vec<(u16,String,u16,String,i32,String)>=sql.query("SELECT character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id").unwrap();
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    json!({"Revision":revision,"Globals":globals,"Accounts":accounts.into_iter().map(|(id,ordinal,raw)|json!({"Id":id,"Ordinal":ordinal,"Json":raw})).collect::<Vec<_>>(),
        "Characters":characters.into_iter().map(|(id,account,slot,name,ordinal,raw)|json!({"Id":id,"AccountId":account,"Slot":slot,"Name":name,"Ordinal":ordinal,"Json":raw})).collect::<Vec<_>>(),
        "Documents":documents.into_iter().map(|(key,revision,raw)|json!({"Key":key,"Revision":revision,"Json":raw})).collect::<Vec<_>>()})
}
fn inspect(path: &Path) -> Value {
    let m = fs::symlink_metadata(path).unwrap();
    assert!(
        m.is_file()
            && m.mode() & 0o777 == 0o600
            && m.nlink() == 1
            && m.uid() == fs::metadata("/proc/self").unwrap().uid(),
        "owner-only completed archive"
    );
    let inspector = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/inspect-backup.py");
    let result = Command::new("python3")
        .arg(inspector)
        .arg(path)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "existing exact source O009 inspector accepts archive"
    );
    let meta: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert!(
        meta["format"] == 1
            && meta["schema"] == 1
            && meta["accounts"] == 1
            && meta["characters"] == 1
            && meta["documents"] == 1
    );
    let mut archive = ZipArchive::new(File::open(path).unwrap()).unwrap();
    assert!(archive.len() == 1);
    let mut entry = archive.by_name("mysql/native100.json").unwrap();
    let mut data = Vec::new();
    entry
        .by_ref()
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut data)
        .unwrap();
    assert!(data.len() <= 64 * 1024 * 1024);
    let image: Value = serde_json::from_slice(&data).unwrap();
    assert!(image["Revision"] == meta["revision"] && image["Format"] == 1 && image["Schema"] == 1);
    image
}
fn matches_physical(image: &Value, physical: &Value) {
    for key in ["Revision", "Globals", "Accounts", "Characters", "Documents"] {
        assert!(
            image[key] == physical[key],
            "archive exact source physical values"
        );
    }
}
fn no_temp(directory: &Path) {
    assert!(
        !fs::read_dir(directory).unwrap().any(|e| e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".dof100-backup-")),
        "no owned temporary archive remains"
    );
}
fn seed_generation(sql: &mut Conn, base: &Value, generation: u64) {
    // Only harmless generated fixture marker fields, never gameplay balances,
    // credentials, privileges or a real record. One atomic synthetic write.
    let mut global: Value = serde_json::from_str(base["Globals"].as_str().unwrap()).unwrap();
    global["backup_fixture_generation"] = json!(generation);
    let mut role: Value =
        serde_json::from_str(base["Characters"][0]["Json"].as_str().unwrap()).unwrap();
    let mut state: Value = serde_json::from_str(role["StateJson"].as_str().unwrap()).unwrap();
    state["backup_fixture_generation"] = json!(generation);
    role["StateJson"] = json!(state.to_string());
    let mut tx = sql.start_transaction(TxOpts::default()).unwrap();
    tx.exec_drop(
        "UPDATE cn100_world SET revision=revision+1,globals_json=:g WHERE singleton=1",
        params! {"g"=>global.to_string()},
    )
    .unwrap();
    tx.exec_drop(
        "UPDATE cn100_characters SET snapshot_json=:s WHERE character_id=:id",
        params! {"s"=>role.to_string(),"id"=>base["Characters"][0]["Id"].as_u64().unwrap()},
    )
    .unwrap();
    tx.exec_drop("UPDATE cn100_documents SET revision=revision+1,payload=:p WHERE document_key='backup-fixture'",params!{"p"=>json!({"backup_fixture_generation":generation}).to_string()}).unwrap();
    tx.commit().unwrap();
}
struct Writer {
    stop: Arc<AtomicBool>,
    commits: Arc<AtomicU64>,
    thread: Option<thread::JoinHandle<()>>,
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}
impl Writer {
    fn start(mut sql: Conn, base: Value) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let commits = Arc::new(AtomicU64::new(0));
        let s = stop.clone();
        let c = commits.clone();
        let thread = thread::spawn(move || {
            while !s.load(Ordering::SeqCst) {
                let n = c.load(Ordering::SeqCst) + 1;
                seed_generation(&mut sql, &base, n);
                c.store(n, Ordering::SeqCst);
                thread::sleep(Duration::from_millis(2));
            }
        });
        Self {
            stop,
            commits,
            thread: Some(thread),
        }
    }
    fn finish(mut self) -> u64 {
        self.stop.store(true, Ordering::SeqCst);
        self.thread.take().unwrap().join().unwrap();
        self.commits.load(Ordering::SeqCst)
    }
}

#[test]
#[ignore = "disposable generated native MySQL/private output only, exact targeted CI"]
fn actual_local_private_source_backup() {
    let f = Fixture::new();
    let mut sql = f.sql();
    println!("NATIVE_PRIVATE_BACKUP_STAGE:empty-refusal");
    let path = f.output.join("empty.zip");
    refused(&f.cli(&path, true));
    empty_target(&path);
    let tables: u64 = sql
        .query_first("SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE()")
        .unwrap()
        .unwrap();
    assert!(tables == 0, "backup never initializes database");
    let store = Arc::new(NativeMysqlStore::initialize_empty(f.config()).unwrap());
    let auth = AuthService::new(store.clone(), Arc::new(PendingLogins::default()));
    let request = serde_json::to_vec(&json!({"account":f.owner,"password":f.password})).unwrap();
    assert!(auth.register(&request, 1_798_300_000).unwrap().status == 200);
    let name = NativeEncodedRoleName::from_decoded(
        VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap(),
        "备份测试角色",
    )
    .unwrap();
    let row = store
        .create_character(&f.owner, &name, 2, 1, 50, 1_798_300_000)
        .unwrap()
        .unwrap();
    assert!(row.level == 1 && row.job == 2 && row.account_id == f.owner);
    sql.exec_drop(
        "INSERT INTO cn100_documents(document_key,revision,payload) VALUES('backup-fixture',1,:p)",
        params! {"p"=>json!({"backup_fixture_generation":0}).to_string()},
    )
    .unwrap();
    let base = physical(&mut sql);
    seed_generation(&mut sql, &base, 0);
    let before = physical(&mut sql);
    println!("NATIVE_PRIVATE_BACKUP_STAGE:source-compatible");
    let good = f.output.join("complete.zip");
    assert!(success(&f.cli(&good, true)));
    let image = inspect(&good);
    matches_physical(&image, &before);
    assert!(
        physical(&mut sql) == before,
        "backup does not write database"
    );
    no_temp(&f.output);

    println!("NATIVE_PRIVATE_BACKUP_STAGE:path-lock-refusals");
    let locked = f.output.join("locked.zip");
    let missing = f.output.join("no-lock.zip");
    refused(&f.cli(&missing, false));
    empty_target(&missing);
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .open(f.runtime.join("dof100-native-host.lock"))
        .unwrap();
    FileExt::try_lock_exclusive(&lock).unwrap();
    refused(&f.cli(&locked, true));
    empty_target(&locked);
    drop(lock);
    let original = fs::read(&good).unwrap();
    refused(&f.cli(&good, true));
    assert!(
        fs::read(&good).unwrap() == original,
        "existing backup not overwritten"
    );
    let symbolic = f.output.join("symbolic.zip");
    symlink(&good, &symbolic).unwrap();
    refused(&f.cli(&symbolic, true));
    assert!(
        fs::symlink_metadata(&symbolic)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    let alias = f.root.join("alias");
    symlink(&f.output, &alias).unwrap();
    refused(&f.cli(&alias.join("clash.zip"), true));
    empty_target(&f.output.join("clash.zip"));
    let weaker = f.root.join("not-private");
    fs::DirBuilder::new().mode(0o700).create(&weaker).unwrap();
    fs::set_permissions(&weaker, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(fs::metadata(&weaker).unwrap().mode() & 0o077 != 0);
    refused(&f.cli(&weaker.join("unsafe.zip"), true));
    empty_target(&weaker.join("unsafe.zip"));
    refused(&f.cli(Path::new("relative.zip"), true));
    assert!(physical(&mut sql) == before);
    no_temp(&f.output);

    println!("NATIVE_PRIVATE_BACKUP_STAGE:malformed-source");
    sql.exec_drop(
        "UPDATE cn100_documents SET revision=0 WHERE document_key='backup-fixture'",
        (),
    )
    .unwrap();
    let malformed = physical(&mut sql);
    let bad = f.output.join("bad.zip");
    refused(&f.cli(&bad, true));
    empty_target(&bad);
    assert!(physical(&mut sql) == malformed);
    sql.exec_drop("UPDATE cn100_documents SET revision=:r,payload=:p WHERE document_key='backup-fixture'",params!{"r"=>before["Documents"][0]["Revision"].as_i64().unwrap(),"p"=>"{\"duplicate\":1,\"duplicate\":2}"}).unwrap();
    let ambiguous = physical(&mut sql);
    let duplicate = f.output.join("duplicate-json.zip");
    refused(&f.cli(&duplicate, true));
    empty_target(&duplicate);
    assert!(physical(&mut sql) == ambiguous);
    sql.exec_drop(
        "UPDATE cn100_documents SET payload=:p WHERE document_key='backup-fixture'",
        params! {"p"=>before["Documents"][0]["Json"].as_str().unwrap()},
    )
    .unwrap();
    assert!(physical(&mut sql) == before);
    no_temp(&f.output);

    println!("NATIVE_PRIVATE_BACKUP_STAGE:atomic-publication");
    let race = f.output.join("one-only.zip");
    let a = f
        .command(&race, true)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let b = f
        .command(&race, true)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let (a, b) = (a.wait_with_output().unwrap(), b.wait_with_output().unwrap());
    assert!(
        success(&a) != success(&b),
        "exactly one concurrent local publication"
    );
    matches_physical(&inspect(&race), &before);
    assert!(physical(&mut sql) == before);
    no_temp(&f.output);

    println!("NATIVE_PRIVATE_BACKUP_STAGE:consistent-concurrent-snapshot");
    let writer = Writer::start(f.sql(), before.clone());
    let t = Instant::now();
    while writer.commits.load(Ordering::SeqCst) == 0 {
        assert!(t.elapsed() < Duration::from_secs(10));
        thread::sleep(Duration::from_millis(5));
    }
    let prior = writer.commits.load(Ordering::SeqCst);
    let during = f.output.join("consistent.zip");
    assert!(success(&f.cli(&during, true)));
    let after = writer.finish();
    assert!(
        after > prior,
        "generated writer overlaps actual archive command"
    );
    let image = inspect(&during);
    let g: Value = serde_json::from_str(image["Globals"].as_str().unwrap()).unwrap();
    let c: Value = serde_json::from_str(image["Characters"][0]["Json"].as_str().unwrap()).unwrap();
    let st: Value = serde_json::from_str(c["StateJson"].as_str().unwrap()).unwrap();
    let d: Value = serde_json::from_str(image["Documents"][0]["Json"].as_str().unwrap()).unwrap();
    let n = g["backup_fixture_generation"].as_u64().unwrap();
    assert!(
        n <= after && st["backup_fixture_generation"] == n && d["backup_fixture_generation"] == n
    );
    assert!(
        image["Revision"].as_i64().unwrap()
            == before["Revision"].as_i64().unwrap() + i64::try_from(n).unwrap()
    );
    assert!(
        image["Documents"][0]["Revision"].as_i64().unwrap()
            == before["Documents"][0]["Revision"].as_i64().unwrap() + i64::try_from(n).unwrap()
    );
    let final_snapshot = physical(&mut sql);
    assert!(
        final_snapshot["Revision"].as_i64().unwrap()
            == before["Revision"].as_i64().unwrap() + i64::try_from(after).unwrap()
            && final_snapshot["Accounts"] == before["Accounts"]
    );
    no_temp(&f.output);
    println!(
        "NATIVE_PRIVATE_BACKUP_PASS source_inspector=true private_0600=true failure_no_write=true atomic_no_overwrite=true actual_concurrent_snapshot=true no_auto_schema=true"
    );
}
