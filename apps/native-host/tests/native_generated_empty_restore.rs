//! Detached O010 isolated native source-format backup→generated empty target only.
//! No external data, no preexisting target mutation or source import.
use dof100_native_host::{
    activity_control::ActivityControl,
    auth::{AuthService, PendingLogins},
    auth_http::{HostClock, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    journey_schedule::JourneySchedule,
    store::{NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    os::unix::fs::{DirBuilderExt, MetadataExt},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

fn op(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
struct Client {
    stream: TcpStream,
    seq: u16,
}
impl Client {
    fn connect(address: SocketAddr) -> Self {
        let stream = TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        let mut client = Self { stream, seq: 0 };
        assert_eq!(&client.frame()[..3], &[1, 1, 0]);
        client
    }
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0; 16];
        self.stream.read_exact(&mut head).unwrap();
        let len = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&len));
        let mut f = vec![0; len];
        f[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut f[16..]).unwrap();
        if f[15] == 0 {
            assert_eq!(dof100_wire::checksum(&f[11..]).to_le_bytes(), f[7..11]);
        }
        f
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let mut frame = vec![1];
        frame.extend(opcode.to_le_bytes());
        frame.extend((13u32 + body.len() as u32).to_le_bytes());
        frame.extend([0; 4]);
        frame.extend(self.seq.to_le_bytes());
        self.seq = self.seq.wrapping_add(1);
        frame.extend(body);
        let checksum = dof100_wire::checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&checksum.to_le_bytes());
        self.stream.write_all(&frame).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        // Existing native read-only empty request barrier.
        self.send(637, &[]);
        let mut out = Vec::new();
        for _ in 0..512 {
            let f = self.frame();
            if f[0] == 1 && op(&f) == 637 {
                return out;
            }
            out.push(f);
        }
        panic!("native dispatcher barrier not reached");
    }
    fn ready(&mut self) -> Vec<Vec<u8>> {
        let frames = self.exchange(1715, &[0; 16]);
        assert!(
            frames
                .iter()
                .any(|f| { f[0] == 1 && op(f) == 1715 && f[16..] == [1, 0, 0, 0, 0] })
        );
        frames
    }
    fn select(&mut self, slot: u16) -> Vec<Vec<u8>> {
        let frames = self.exchange(4, &slot.to_le_bytes());
        assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
        frames
    }
}
fn now_s() -> i64 {
    (SystemHostClock.unix_millis().unwrap() / 1000) as i64
}
fn day() -> i32 {
    dof100_native_host::journey::service_day(now_s()).unwrap()
}
#[derive(PartialEq)]
struct Snapshot {
    schema: i32,
    world: (i64, String),
    accounts: Vec<(String, i32, String)>,
    roles: Vec<(u16, String, u16, String, i32, String)>,
    docs: Vec<(String, i64, String)>,
}
fn capture(sql: &mut Conn) -> Snapshot {
    Snapshot {
        schema:sql.query_first("SELECT version FROM cn100_schema WHERE singleton=1").unwrap().unwrap(),
        world: sql
            .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
            .unwrap()
            .unwrap(),
        accounts: sql
            .query("SELECT account_id,ordinal_value,snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
            .unwrap(),
        roles: sql
            .query("SELECT character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
            .unwrap(),
        docs: sql
            .query(
                "SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",
            )
            .unwrap(),
    }
}
fn generated_hex(value: &str, length: usize) -> bool {
    value.len() == length
        && value
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}
fn configure(control: &ActivityControl, enabled: bool) {
    let old = control.read().unwrap();
    let changes = old
        .events
        .iter()
        .cloned()
        .map(|mut entry| {
            entry.enabled = enabled && entry.id == 313;
            entry
        })
        .collect::<Vec<_>>();
    let next = control
        .update_validated(old.revision, enabled, &changes, |candidate| {
            let raw = serde_json::to_string(candidate).map_err(std::io::Error::other)?;
            JourneySchedule::from_shared_json(&raw).map(|_| ())
        })
        .unwrap();
    assert_eq!(next.revision, old.revision + 1);
    assert_eq!(next.enabled(313), enabled);
    assert!(next.events.iter().all(|e| !e.enabled || e.id == 313));
}

const EVENT: u32 = 313;
const STEP: i64 = 1_800_000;
const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
const SOURCE_ACTUAL_HEAD: &str = "6ec85afa1a6a8d7743d3f5851f71146dae68810b";
const SOURCE_ACTUAL_RUN: &str = "52909417360";
const SOURCE_ACTUAL_JOB: &str = "163802988384";
fn wall_ms() -> i64 {
    i64::try_from(SystemHostClock.unix_millis().unwrap()).unwrap()
}
fn request() -> Vec<u8> {
    let mut out = EVENT.to_le_bytes().to_vec();
    out.extend(0u32.to_le_bytes());
    out
}
fn num(v: &Value, key: &str) -> i64 {
    v[key].as_i64().unwrap()
}
fn document(s: &Snapshot) -> Option<(i64, Value)> {
    s.docs
        .iter()
        .find(|(k, _, _)| k == "auction-mailbox")
        .map(|(_, r, raw)| (*r, serde_json::from_str(raw).unwrap()))
}
fn book<'a>(doc: &'a Value, owner: &str) -> &'a Value {
    &doc["Festivals"][owner]["HoneyTime"]
}
fn unchanged_physical(a: &Snapshot, b: &Snapshot) {
    assert!(a.world == b.world && a.accounts == b.accounts && a.roles == b.roles);
    let other = |s: &Snapshot| {
        s.docs
            .iter()
            .filter(|(k, _, _)| k != "auction-mailbox")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert!(other(a) == other(b));
}

/// Source normal default mailbox, only the actual own timer may materialize.
fn source_catalog() -> Value {
    serde_json::from_str(include_str!(
        "../resources/native-entry/journey-catalog.json"
    ))
    .unwrap()
}
fn default_document() -> Value {
    source_catalog()["Auction"].clone()
}
fn only_timer(a: &Snapshot, b: &Snapshot, owner: &str) {
    unchanged_physical(a, b);
    let (ra, mut before) = document(a).unwrap();
    let (rb, mut after) = document(b).unwrap();
    assert!(rb >= ra);
    let old = book(&before, owner).clone();
    let new = book(&after, owner).clone();
    assert!(num(&new, "Through") >= num(&old, "Through"));
    assert!(num(&new, "Elapsed") >= num(&old, "Elapsed"));
    for doc in [&mut before, &mut after] {
        let timer = doc["Festivals"][owner]["HoneyTime"]
            .as_object_mut()
            .unwrap();
        timer.remove("Through");
        timer.remove("Elapsed");
    }
    assert!(before == after);
}
fn timer_initial(a: &Snapshot, b: &Snapshot, owner: &str, service_day: i32) {
    unchanged_physical(a, b);
    let mut after = document(b).unwrap().1;
    let h = book(&after, owner);
    assert_eq!(num(h, "Day"), i64::from(service_day));
    assert!((1..10_000).contains(&num(h, "Elapsed")));
    assert_eq!(
        (num(h, "DailyTaken"), num(h, "Days"), num(h, "PeriodTaken")),
        (0, 0, 0)
    );
    assert!(h["DailyRecipients"].is_null() && h["PeriodRecipients"].is_null());
    let old = document(a).map_or_else(default_document, |(_, d)| d);
    assert!(old["Mails"].as_array().unwrap().is_empty());
    let mut old_other = old.clone();
    let mut first_owner = after["Festivals"][owner].clone();
    first_owner.as_object_mut().unwrap().remove("HoneyTime");
    if let Some(old_owner) = old["Festivals"].get(owner) {
        let mut old_owner = old_owner.clone();
        old_owner.as_object_mut().unwrap().remove("HoneyTime");
        assert!(old_owner == first_owner);
    } else {
        // Original pinned passive defaults; no constructor output is inserted.
        let mut default_festival = source_catalog()["Festival"].clone();
        default_festival
            .as_object_mut()
            .unwrap()
            .remove("HoneyTime");
        assert!(first_owner == default_festival);
    }
    for doc in [&mut old_other, &mut after] {
        doc["Festivals"].as_object_mut().unwrap().remove(owner);
    }
    assert!(old_other == after);
}
fn assert_ack(frames: &[Vec<u8>], ok: bool) {
    let ack: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 1 && op(f) == 680)
        .collect();
    let mut body = vec![0; if ok { 45 } else { 7 }];
    body[0] = u8::from(ok);
    if !ok {
        body[1..3].copy_from_slice(&19u16.to_le_bytes());
    }
    let at = if ok { 1 } else { 3 };
    body[at..at + 4].copy_from_slice(&EVENT.to_le_bytes());
    assert!(ack.len() == 1 && ack[0][15] == 0 && ack[0][16..] == body);
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 14 | 53 | 916))
    );
}
fn assert_panel(frames: &[Vec<u8>], h: &Value) {
    let mut expected = [0u8; 52];
    for (at, value) in [
        (0, num(h, "Elapsed") / 1000),
        (5, num(h, "DailyTaken")),
        (9, num(h, "Days")),
        (14, num(h, "PeriodTaken")),
    ] {
        expected[at..at + 4].copy_from_slice(&i32::try_from(value).unwrap().to_le_bytes());
    }
    let panel = frames
        .iter()
        .rev()
        .find(|f| f[0] == 0 && op(f) == 1294)
        .unwrap();
    assert!(panel[15] == 0 && panel[16..] == expected);
}

/// The exact source-compatible native constructor used below, independently
/// checked before any SQL or real short online/offline test is started.
fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let name = dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(
        profile,
        "备份恢复证",
    )
    .unwrap();
    assert_eq!(name.raw().len(), 10);
    assert_eq!(name.decoded(), "备份恢复证");
    name
}
#[test]
fn native_o010_empty_restore_fixture_name_preflight() {
    let _ = fixture_name();
}

#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_generated_empty_restore() {
    let env = |key| std::env::var(key).unwrap();
    assert!(
        env("O010_EMPTY_RESTORE_APPROVED") == "approved",
        "explicit dedicated isolated natural timer run approval required"
    );
    assert_eq!(env("SOURCE_COMMIT"), SOURCE);
    assert_eq!(
        env("O010_SOURCE_ACTUAL_HEAD"),
        "0ae6d516b624bfc250b9b3c4f88345ba01737851"
    );
    assert_eq!(env("O010_SOURCE_ACTUAL_RUN"), "52917955721");
    assert_eq!(env("O010_SOURCE_ACTUAL_JOB"), "163830946453");
    assert_eq!(env("O010_PRIOR_HONEY_SOURCE_HEAD"), SOURCE_ACTUAL_HEAD);
    assert_eq!(env("O010_PRIOR_HONEY_SOURCE_RUN"), SOURCE_ACTUAL_RUN);
    assert_eq!(env("O010_PRIOR_HONEY_SOURCE_JOB"), SOURCE_ACTUAL_JOB);
    // Only independently generated same-run source/target schemas.
    let database = env("O010_NATIVE_DATABASE");
    let target = env("O010_NATIVE_TARGET");
    let run = env("GITHUB_RUN_ID");
    let attempt = env("GITHUB_RUN_ATTEMPT");
    assert!(
        !run.is_empty()
            && run.bytes().all(|b| b.is_ascii_digit())
            && !attempt.is_empty()
            && attempt.bytes().all(|b| b.is_ascii_digit())
    );
    let suffix = format!("{}{:04}", run, attempt.parse::<u32>().unwrap());
    assert!(
        database == format!("dnf100_o010_native_source_{suffix}")
            && target == format!("dnf100_o010_native_target_{suffix}")
            && target != database
    );
    let db_user = env("RUST_AUTH_TEST_USER");
    assert!(
        db_user
            .strip_prefix("audit_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let db_password = env("RUST_AUTH_TEST_PASSWORD");
    assert!(generated_hex(&db_password, 48));
    let target_user = env("O010_NATIVE_TARGET_USER");
    let target_password = env("O010_NATIVE_TARGET_PASSWORD");
    assert!(
        target_user
            .strip_prefix("audit_")
            .is_some_and(|s| generated_hex(s, 12))
            && generated_hex(&target_password, 48)
            && target_user != db_user
            && target_password != db_password
    );
    let source_config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &database,
            &db_user,
            db_password.clone(),
        )
        .unwrap()
    };
    let target_config = || {
        NativeMysqlConfig::local(
            "127.0.0.1:33360".parse().unwrap(),
            &target,
            &target_user,
            target_password.clone(),
        )
        .unwrap()
    };
    let owner = env("O010_NATIVE_OWNER");
    let password = env("O010_NATIVE_PASSWORD");
    let mac = env("O010_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("O010_NATIVE_PRIVATE"));
    let m = std::fs::symlink_metadata(&private).unwrap();
    assert!(
        private.is_absolute()
            && private.is_dir()
            && m.is_dir()
            && m.mode() & 0o077 == 0
            && m.uid() == std::fs::metadata("/proc/self").unwrap().uid()
            && std::fs::canonicalize(&private).unwrap() == private
            && private
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("o010-native-")
    );
    let file = private.join("native-o010-activities.json");
    assert!(!file.exists());
    let control = ActivityControl::new(&file);
    configure(&control, false);

    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database.clone()))
            .user(Some(db_user.clone()))
            .pass(Some(db_password.clone())),
    )
    .unwrap();
    let tables: u64 = sql
        .query_first("SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE()")
        .unwrap()
        .unwrap();
    assert_eq!(tables, 0, "new source has no tables");
    let store = Arc::new(NativeMysqlStore::initialize_empty(source_config()).unwrap());
    let empty = capture(&mut sql);
    assert!(empty.accounts.is_empty() && empty.roles.is_empty());
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let now = SystemHostClock.unix_millis().unwrap();
    assert_eq!(
        auth.register(
            &serde_json::to_vec(&json!({"account":owner,"password":password})).unwrap(),
            (now / 1000) as i64,
        )
        .unwrap()
        .status,
        200
    );
    let name = fixture_name();
    let row = store
        .create_character(&owner, &name, 2, 1, 50, (now / 1000) as i64)
        .unwrap()
        .unwrap();
    assert_eq!((row.level, row.job, row.slot), (1, 2, 0));
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(SystemHostClock),
        Some(file),
    )
    .unwrap();
    let join = || {
        assert_eq!(
            auth.login(
                &serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac}))
                    .unwrap(),
                SystemHostClock.unix_millis().unwrap()
            )
            .unwrap()
            .status,
            200
        );
        let mut client = Client::connect(address);
        client.send(585, &[&[0; 8][..], mac.as_bytes()].concat());
        let mut login = (owner.len() as u32).to_le_bytes().to_vec();
        login.extend(owner.as_bytes());
        login.push(0);
        login.extend(0u32.to_le_bytes());
        login.push(0);
        login.extend(0u32.to_le_bytes());
        login.extend(512u32.to_le_bytes());
        login.extend([0; 512 + 12 + 2]);
        let frames = client.exchange(1, &login);
        assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 1 && f[16] == 1));
        let roster = client.exchange(8, &[]);
        assert!(roster.iter().any(|f| f[0] == 0 && op(f) == 2));
        client
    };
    fn exit(client: &mut Client) {
        client.send(3, &[0]);
        let ack = client.frame();
        assert_eq!((ack[0], op(&ack)), (1, 3));
        assert_eq!(ack[16..], [1, 0, 0, 0, 0]);
        assert_eq!(client.stream.read(&mut [0; 1]).unwrap(), 0);
    }
    let service_day = day();
    // Same actual China 06:00 service day and enough real time in the
    // target runner. No wall or monotonic clock seam is used.
    assert_eq!(
        dof100_native_host::journey::service_day(now_s() + 6 * 60).unwrap(),
        service_day
    );
    let mut first = join();
    let mut ready = first.select(0);
    ready.extend(first.ready());
    assert!(ready.iter().any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
    assert!(!ready.iter().any(|f| f[0] == 0 && op(f) == 1294));
    let closed = capture(&mut sql);
    let closed_reply = first.exchange(680, &request());
    assert_ack(&closed_reply, false);
    assert!(!closed_reply.iter().any(|f| f[0] == 0 && op(f) == 1294));
    assert!(capture(&mut sql) == closed);

    // Credit starts only from actual existing selected authenticated Town
    // owner and the real operator update; no staged elapsed or imported book.
    let started = Instant::now();
    let wall_started = wall_ms();
    configure(&control, true);
    let enabled_revision = control.read().unwrap().revision;
    let opened = first.exchange(680, &request());
    assert_ack(&opened, true);
    std::thread::sleep(Duration::from_millis(1200));
    let initial_reply = first.exchange(680, &request());
    assert_ack(&initial_reply, true);
    let baseline = capture(&mut sql);
    timer_initial(&closed, &baseline, &owner, service_day);
    assert_panel(
        &initial_reply,
        book(&document(&baseline).unwrap().1, &owner),
    );
    let h = book(&document(&baseline).unwrap().1, &owner).clone();
    let elapsed = num(&h, "Elapsed");
    assert!(
        elapsed > 0
            && elapsed < STEP
            && elapsed <= i64::try_from(started.elapsed().as_millis()).unwrap()
            && elapsed <= wall_ms() - wall_started
    );
    assert_eq!(control.read().unwrap().revision, enabled_revision);
    exit(&mut first);
    drop(first);
    let retired = capture(&mut sql);
    only_timer(&baseline, &retired, &owner);
    configure(&control, false);
    game.stop();
    assert!(capture(&mut sql) == retired);
    let before = capture(&mut sql);
    assert!(
        before.schema == 1
            && before.accounts.len() == 1
            && before.roles.len() == 1
            && !before.docs.is_empty()
    );
    assert!(
        before.accounts[0].0 == owner && before.roles[0].0 == row.id && before.roles[0].1 == owner
    );
    assert!(num(book(&document(&before).unwrap().1, &owner), "Elapsed") > 0);
    eprintln!("NATIVE_O010_STAGE:source-backup");
    let source_runtime = private.join("source-runtime");
    let target_runtime = private.join("target-runtime");
    let archive_dir = private.join("source-archive");
    for dir in [&source_runtime, &target_runtime, &archive_dir] {
        std::fs::DirBuilder::new().mode(0o700).create(dir).unwrap();
    }
    let backup = archive_dir.join("source-backup.zip");
    let cli = |database: &str,
               user: &str,
               secret: &str,
               runtime: &std::path::Path,
               args: &[&str],
               input: &std::path::Path| {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_dof100-native-host"));
        command
            .env_clear()
            .env("DNF100_DB_ADDRESS", "127.0.0.1:33360")
            .env("DNF100_DATABASE", database)
            .env("DNF100_DB_USER", user)
            .env("DNF100_DB_PASSWORD", secret)
            .env("DNF100_RUNTIME_DIR", runtime);
        if args[0] == "backup-mysql" {
            command.args(args).arg(input);
        } else {
            command.args(&args[..2]).arg(input).args(&args[2..]);
        }
        let out = command.output().unwrap();
        for private_value in [
            &owner,
            &password,
            &mac,
            &db_user,
            &db_password,
            &target_user,
            &target_password,
        ] {
            assert!(
                !out.stdout
                    .windows(private_value.len())
                    .any(|b| b == private_value.as_bytes())
                    && !out
                        .stderr
                        .windows(private_value.len())
                        .any(|b| b == private_value.as_bytes()),
                "private generated values not emitted"
            );
        }
        out
    };
    let source_out = cli(
        &database,
        &db_user,
        &db_password,
        &source_runtime,
        &["backup-mysql", "--output"],
        &backup,
    );
    assert!(
        source_out.status.success()
            && source_out.stdout == b"Native private backup: ok (new source-compatible ZIP)\n"
            && source_out.stderr.is_empty()
    );
    let metadata = std::fs::symlink_metadata(&backup).unwrap();
    assert!(metadata.is_file() && metadata.mode() & 0o777 == 0o600 && metadata.nlink() == 1);
    let inspected = std::process::Command::new("python3")
        .arg(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/inspect-backup.py"))
        .arg(&backup)
        .output()
        .unwrap();
    assert!(inspected.status.success(), "existing O009 inspector");
    let meta: Value = serde_json::from_slice(&inspected.stdout).unwrap();
    assert!(
        meta["format"] == 1
            && meta["schema"] == 1
            && meta["revision"] == before.world.0
            && meta["accounts"] == 1
            && meta["characters"] == 1
            && meta["documents"] == before.docs.len()
    );
    assert!(capture(&mut sql) == before);
    eprintln!("NATIVE_O010_STAGE:fresh-target");
    let mut target_sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(target.clone()))
            .user(Some(target_user.clone()))
            .pass(Some(target_password.clone())),
    )
    .unwrap();
    let tables: u64 = target_sql
        .query_first("SELECT COUNT(*) FROM information_schema.tables WHERE table_schema=DATABASE()")
        .unwrap()
        .unwrap();
    assert_eq!(tables, 0, "new target has no tables");
    NativeMysqlStore::initialize_empty(target_config()).unwrap();
    let empty = capture(&mut target_sql);
    assert!(
        empty.schema == 1
            && empty.world.0 == 0
            && serde_json::from_str::<Value>(&empty.world.1).unwrap() == json!({})
            && empty.accounts.is_empty()
            && empty.roles.is_empty()
            && empty.docs.is_empty()
    );
    eprintln!("NATIVE_O010_STAGE:restore-once");
    let restore_args = [
        "restore-mysql",
        "--input",
        "--empty-target",
        target.as_str(),
        "--source-owner",
        owner.as_str(),
    ];
    let wrong_args = [
        "restore-mysql",
        "--input",
        "--empty-target",
        database.as_str(),
        "--source-owner",
        owner.as_str(),
    ];
    let wrong = cli(
        &target,
        &target_user,
        &target_password,
        &target_runtime,
        &wrong_args,
        &backup,
    );
    assert!(
        !wrong.status.success() && capture(&mut target_sql) == empty && capture(&mut sql) == before
    );
    let wrong_path = cli(
        &target,
        &target_user,
        &target_password,
        &target_runtime,
        &restore_args,
        &private.join("not-an-archive.zip"),
    );
    assert!(
        !wrong_path.status.success()
            && capture(&mut target_sql) == empty
            && capture(&mut sql) == before
    );
    let mut wrong_owner = owner.clone().into_bytes();
    wrong_owner[8] = if wrong_owner[8] == b'0' { b'1' } else { b'0' };
    let wrong_owner = String::from_utf8(wrong_owner).unwrap();
    let wrong_owner_args = [
        "restore-mysql",
        "--input",
        "--empty-target",
        target.as_str(),
        "--source-owner",
        wrong_owner.as_str(),
    ];
    let wrong_owner_result = cli(
        &target,
        &target_user,
        &target_password,
        &target_runtime,
        &wrong_owner_args,
        &backup,
    );
    assert!(
        !wrong_owner_result.status.success()
            && String::from_utf8_lossy(&wrong_owner_result.stderr).contains("InvalidArchive")
            && capture(&mut target_sql) == empty
            && capture(&mut sql) == before
    );
    let result = cli(
        &target,
        &target_user,
        &target_password,
        &target_runtime,
        &restore_args,
        &backup,
    );
    assert!(
        result.status.success()
            && result.stdout == b"Native isolated empty restore: ok (one generated local target)\n"
            && result.stderr.is_empty()
    );
    let restored = capture(&mut target_sql);
    assert!(
        restored.schema == before.schema
            && restored.world.0 == before.world.0.checked_add(1).unwrap()
            && restored.world.1 == before.world.1
            && restored.accounts == before.accounts
            && restored.roles == before.roles
            && restored.docs == before.docs
    );
    assert!(capture(&mut sql) == before);
    eprintln!("NATIVE_O010_STAGE:nonempty-refusal");
    let refusal = cli(
        &target,
        &target_user,
        &target_password,
        &target_runtime,
        &restore_args,
        &backup,
    );
    assert!(
        !refusal.status.success()
            && refusal.stdout.is_empty()
            && String::from_utf8_lossy(&refusal.stderr).contains("TargetNotEmpty")
    );
    assert!(capture(&mut target_sql) == restored && capture(&mut sql) == before);
    // Never export or retain generated source contents.
    std::fs::remove_file(&backup).unwrap();
    assert!(!backup.exists());
    println!(
        "NATIVE_O010_EMPTY_RESTORE_PASS actual_source_role=1 actual_document=1 native_backup_cli=1 source_inspector=1 restore_cli=1 fresh_target=1 wrong_target_path_owner_refusal=3 exact_physical_restore=1 world_revision_plus1=1 nonempty_refusal_unchanged=1 source_unchanged=1 private_archive_removed=1"
    );
}
