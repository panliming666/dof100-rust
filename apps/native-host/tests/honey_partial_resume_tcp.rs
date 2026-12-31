//! A042 native actual same-day partial timer resume, original #766.
//! No source rerun, injected clock, imported timer, or production runtime test.
//! Run only after actual shared owner route integration and explicit root approval.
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
    world: (i64, String),
    accounts: Vec<String>,
    roles: Vec<String>,
    docs: Vec<(String, i64, String)>,
}
fn capture(sql: &mut Conn) -> Snapshot {
    Snapshot {
        world: sql
            .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
            .unwrap()
            .unwrap(),
        accounts: sql
            .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
            .unwrap(),
        roles: sql
            .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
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
        "在线恢复证",
    )
    .unwrap();
    assert_eq!(name.raw().len(), 10);
    assert_eq!(name.decoded(), "在线恢复证");
    name
}
#[test]
fn native_honey_partial_fixture_name_preflight() {
    let _ = fixture_name();
}

#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_honey_partial_resume() {
    let env = |key| std::env::var(key).unwrap();
    assert!(
        env("A042_REAL_TIMER_APPROVED") == "approved",
        "explicit dedicated isolated natural timer run approval required"
    );
    assert_eq!(env("SOURCE_COMMIT"), SOURCE);
    assert_eq!(env("A042_SOURCE_ACTUAL_HEAD"), SOURCE_ACTUAL_HEAD);
    assert_eq!(env("A042_SOURCE_ACTUAL_RUN"), SOURCE_ACTUAL_RUN);
    assert_eq!(env("A042_SOURCE_ACTUAL_JOB"), SOURCE_ACTUAL_JOB);
    let database = env("A042_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a042_native_")
            .is_some_and(|s| { !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) })
    );
    let db_user = env("RUST_AUTH_TEST_USER");
    assert!(
        db_user
            .strip_prefix("audit_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let db_password = env("RUST_AUTH_TEST_PASSWORD");
    assert!(generated_hex(&db_password, 48));
    let owner = env("A042_NATIVE_OWNER");
    let password = env("A042_NATIVE_PASSWORD");
    let mac = env("A042_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A042_NATIVE_PRIVATE"));
    assert!(private.is_absolute() && private.is_dir());
    let file = private.join("native-activities.json");
    assert!(!file.exists());
    let control = ActivityControl::new(&file);
    configure(&control, false);

    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &db_user,
                db_password.clone(),
            )
            .unwrap(),
        )
        .unwrap(),
    );
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(db_user))
            .pass(Some(db_password)),
    )
    .unwrap();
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
    std::thread::sleep(Duration::from_secs(65));
    assert_eq!(day(), service_day);
    let _ = first.ready();
    let read = first.exchange(680, &request());
    assert_ack(&read, true);
    let partial = capture(&mut sql);
    only_timer(&baseline, &partial, &owner);
    let p = document(&partial).unwrap().1;
    assert_panel(&read, book(&p, &owner));
    let e = num(book(&p, &owner), "Elapsed");
    let first_budget = || (started.elapsed().as_millis() as i64).min(wall_ms() - wall_started);
    assert!((60_000..STEP).contains(&e) && e <= first_budget());
    exit(&mut first);
    drop(first);
    let retired = capture(&mut sql);
    only_timer(&partial, &retired, &owner);
    let e0 = num(book(&document(&retired).unwrap().1, &owner), "Elapsed");
    assert!((e..STEP).contains(&e0) && e0 <= first_budget());
    let off = Instant::now();
    let off_wall = wall_ms();
    std::thread::sleep(Duration::from_secs(21));
    assert!(off.elapsed() >= Duration::from_secs(20) && wall_ms() - off_wall >= 20_000);
    assert!(capture(&mut sql) == retired);
    let resume = Instant::now();
    let resume_wall = wall_ms();
    let mut fresh = join();
    let mut fresh_ready = fresh.select(0);
    fresh_ready.extend(fresh.ready());
    assert!(fresh_ready.iter().any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
    let read = fresh.exchange(680, &request());
    assert_ack(&read, true);
    let resumed = capture(&mut sql);
    only_timer(&retired, &resumed, &owner);
    let d = document(&resumed).unwrap().1;
    assert_panel(&read, book(&d, &owner));
    let er = num(book(&d, &owner), "Elapsed");
    let budget = || (resume.elapsed().as_millis() as i64).min(wall_ms() - resume_wall);
    assert!(er >= e0 && er - e0 <= budget());
    std::thread::sleep(Duration::from_secs(65));
    let _ = fresh.ready();
    let read = fresh.exchange(680, &request());
    assert_ack(&read, true);
    let end = capture(&mut sql);
    only_timer(&resumed, &end, &owner);
    let d = document(&end).unwrap().1;
    let b = book(&d, &owner);
    assert_panel(&read, b);
    let ef = num(b, "Elapsed");
    assert!(ef - er >= 60_000 && ef - e0 <= budget() && ef < STEP);
    assert_eq!(
        (num(b, "DailyTaken"), num(b, "Days"), num(b, "PeriodTaken")),
        (0, 0, 0)
    );
    assert!(
        b["DailyRecipients"].is_null()
            && b["PeriodRecipients"].is_null()
            && d["Mails"].as_array().unwrap().is_empty()
    );
    assert_eq!(day(), service_day);
    assert_eq!(control.read().unwrap().revision, enabled_revision);
    exit(&mut fresh);
    drop(fresh);
    let stopped = capture(&mut sql);
    only_timer(&end, &stopped, &owner);
    assert!(num(book(&document(&stopped).unwrap().1, &owner), "Elapsed") - e0 <= budget());
    configure(&control, false);
    game.stop();
    assert!(capture(&mut sql) == stopped);
    println!(
        "NATIVE_A042_PARTIAL_RESUME_PASS real_auth=2 real_online_segments=2 real_offline=1 source_timer_retained=true no_reward=true"
    );
}
