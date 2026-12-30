//! A046 future narrow natural first online fruit delivery actual native test.
//! Prior independent original #662 verified; no source timer/state import,
//! simulated clock, forced time, attachment collection or other reward.
//! Future actual run only after dedicated owner-scoped runtime and approval.
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    activity_control::ActivityControl,
    auth::{AuthService, PendingLogins},
    auth_http::{HostClock, SystemHostClock},
    festival::NativeFestivalCatalog,
    game::{NativeGameConfig, NativeGameServer},
    journey_schedule::JourneySchedule,
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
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
            entry.enabled = enabled && entry.id == 2347;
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
    assert_eq!(next.enabled(2347), enabled);
    assert!(next.events.iter().all(|e| !e.enabled || e.id == 2347));
    assert!(next.events.iter().any(|e| e.id == 2403 && !e.enabled));
    assert!(next.events.iter().all(|e| e.id != 322 || !e.enabled));
    assert!(
        next.events
            .iter()
            .find(|e| e.id == 2347)
            .is_some_and(|e| e.start_utc.is_none() && e.end_utc.is_none())
    );
}

const CONTROL: u32 = 2347;
const STEP: i64 = 1_800_000;
const ITEM: u32 = 490_008_930;
const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
const SOURCE_ACTUAL_HEAD: &str = "76ea17f6158e32fa1c00c9e451a23cb773dd5e25";
const SOURCE_ACTUAL_RUN: &str = "52747548505";
const SOURCE_ACTUAL_JOB: &str = "163255997518";
fn wall_ms() -> i64 {
    i64::try_from(SystemHostClock.unix_millis().unwrap()).unwrap()
}
fn num(value: &Value, key: &str) -> i64 {
    value[key].as_i64().unwrap()
}
fn document(s: &Snapshot) -> Option<(i64, Value)> {
    s.docs
        .iter()
        .find(|(k, _, _)| k == "auction-mailbox")
        .map(|(_, r, raw)| (*r, serde_json::from_str(raw).unwrap()))
}
fn unchanged_physical(a: &Snapshot, b: &Snapshot) {
    assert!(a.world == b.world && a.accounts == b.accounts && a.roles == b.roles);
    assert!(
        a.docs
            .iter()
            .filter(|(k, _, _)| k != "auction-mailbox")
            .eq(b.docs.iter().filter(|(k, _, _)| k != "auction-mailbox"))
    );
}
fn default_market() -> Value {
    let pinned: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/journey-catalog.json"
    ))
    .unwrap();
    assert!(pinned["Commit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f");
    let auction = pinned["Auction"].clone();
    assert!(
        auction["NextId"] == 1
            && auction["Festivals"] == json!({})
            && auction["Mails"] == json!([])
    );
    auction
}
fn default_festival() -> Value {
    let book = NativeFestivalCatalog::pinned()
        .unwrap()
        .normalize_account(None)
        .unwrap();
    assert!(book["WelfareTime"] == json!({"Through":0,"TotalMs":0,"Day":-1,"TodayMs":0}));
    assert!(book["FruitTime03"] == json!({"Day":-1,"Elapsed":0,"Sent":0,"Recipients":null}));
    book
}
fn no_fruit(s: &Snapshot, owner: &str, id: u16) {
    assert!(s.accounts.len() == 1 && s.roles.len() == 1);
    let row: CharacterRecord = serde_json::from_str(&s.roles[0]).unwrap();
    assert!(
        row.id == id && row.account_id == owner && row.slot == 0 && row.job == 2 && row.level == 1
    );
    let state = row.state().unwrap();
    assert!(state["grow_type"] == 1);
    let raw = &state["inventory"];
    assert!(
        raw.is_null()
            || raw.as_array().is_some_and(|items| items.iter().all(|item| {
                item.as_array().is_some_and(|v| {
                    v.len() >= 3
                        && v[1].as_i64().is_some_and(|i| {
                            !(490_008_888..=490_008_904).contains(&i)
                                && !(490_008_930..=490_008_933).contains(&i)
                        })
                })
            }))
    );
}
fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    use dof100_domain::native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    };
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let name = NativeEncodedRoleName::from_decoded(profile, "水果在线验").unwrap();
    assert!(name.raw().len() == 10 && name.decoded() == "水果在线验");
    name
}
#[test]
fn native_fruit_welfare_fixture_name_preflight() {
    let _ = fixture_name();
}

fn feedback(text: &str, kind: u8) -> Vec<u8> {
    use dof100_domain::native_encoded_name::{
        VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    };
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let raw = codec.encode_text(text).unwrap();
    let mut body = vec![kind];
    body.extend((raw.len() as u32).to_le_bytes());
    body.extend(raw);
    body
}
fn heartbeat(frames: &[Vec<u8>], reward: Option<&str>, visibility: Option<bool>) {
    assert!(
        !frames
            .iter()
            .any(|f| (f[0] == 0 && matches!(op(f), 13 | 14 | 53))
                || (f[0] == 1 && matches!(op(f), 680 | 681)))
    );
    let mut expected = vec![(1, 1715, vec![1, 0, 0, 0, 0])];
    if let Some(name) = reward {
        let msg = format!("水果补给 · 在线 30 分钟，突变草莓礼盒 ×1 已寄至「{name}」邮箱");
        expected.extend([
            (0, 99, vec![1, 0]),
            (0, 488, feedback(&msg, 2)),
            (0, 488, feedback(&msg, 3)),
        ]);
    }
    let relevant = frames
        .iter()
        .filter(|f| (f[0] == 1 && op(f) == 1715) || (f[0] == 0 && matches!(op(f), 99 | 488)))
        .map(|f| {
            assert_eq!(f[15], 0);
            (f[0], op(f), f[16..].to_vec())
        })
        .collect::<Vec<_>>();
    assert!(relevant == expected);
    let notices = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 108)
        .collect::<Vec<_>>();
    assert_eq!(notices.len(), usize::from(visibility.is_some()));
    if let Some(active) = visibility {
        assert_eq!(notices[0][15], 1);
        let ids: &[u16] = if active {
            &[322, 414, 462, 482, 2449]
        } else {
            &[414, 462, 482, 2449]
        };
        let mut raw = Vec::new();
        flate2::read::ZlibDecoder::new(&notices[0][16..])
            .take(128)
            .read_to_end(&mut raw)
            .unwrap();
        let mut exact = (ids.len() as u16).to_le_bytes().to_vec();
        for id in ids {
            exact.extend(id.to_le_bytes());
            exact.push(1);
            exact.extend([0; 12]);
        }
        exact.push(0);
        assert!(raw == exact);
    }
}
#[derive(Clone, Copy)]
struct RealSampleWindow {
    mono_start: Instant,
    mono_end: Instant,
    wall_start: i64,
    wall_end: i64,
}
fn pulse_window(client: &mut Client) -> (RealSampleWindow, Vec<Vec<u8>>) {
    let mono_start = Instant::now();
    let wall_start = wall_ms();
    let frames = client.exchange(1715, &[0; 16]);
    let wall_end = wall_ms();
    let mono_end = Instant::now();
    assert!(wall_end >= wall_start && mono_end >= mono_start);
    (
        RealSampleWindow {
            mono_start,
            mono_end,
            wall_start,
            wall_end,
        },
        frames,
    )
}
fn ms(interval: Duration) -> i64 {
    i64::try_from(interval.as_millis()).unwrap()
}
// Native actual clock is not exposed or replaced. The sample call must
// occur inside each real socket window. Durable Through supplies exact
// server wall sample for subsequent samples; bound its source min(wall,
// mono) elapsed formula using the two real exchange monotonic windows.
fn check_source_interval(
    previous: RealSampleWindow,
    current: RealSampleWindow,
    previous_through: Option<i64>,
    through: i64,
    delta: i64,
) {
    assert!((current.wall_start..=current.wall_end).contains(&through));
    // Source integer monotonic timestamps may round down at either
    // boundary; conservatively include the one-millisecond quantization.
    let mono_min = ms(current.mono_start.duration_since(previous.mono_end)) - 1;
    let mono_max = ms(current.mono_end.duration_since(previous.mono_start)) + 1;
    assert!(mono_min >= 60_000 && mono_max <= 72_000);
    let wall_min = through - previous_through.unwrap_or(previous.wall_end);
    let wall_max = through - previous_through.unwrap_or(previous.wall_start);
    assert!(wall_min > 0 && wall_max >= wall_min);
    assert!((wall_min.min(mono_min)..=wall_max.min(mono_max)).contains(&delta));
}
fn wait_from(window: RealSampleWindow, target_ms: u64, max_ms: u64) {
    let target = Duration::from_millis(target_ms);
    let delay = target.saturating_sub(window.mono_end.elapsed());
    if !delay.is_zero() {
        std::thread::sleep(delay);
    }
    assert!(
        window.mono_end.elapsed() >= target
            && window.mono_start.elapsed() <= Duration::from_millis(max_ms)
    );
}
fn select_ready(client: &mut Client, row_id: u16) {
    let mut frames = client.select(0);
    frames.extend(client.ready());
    assert!(frames.iter().any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row_id
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
}
fn verify_mail(actual: &Value, owner: &str, role: u16, window: RealSampleWindow) -> Value {
    let mails = actual["Mails"].as_array().unwrap();
    assert_eq!(mails.len(), 1);
    let observed = &mails[0];
    let created = num(observed, "CreatedAt");
    let expires = num(observed, "ExpiresAt");
    let expiry_base = expires.checked_sub(30 * 86_400).unwrap();
    assert!(
        window.wall_start / 1000 <= created
            && created <= expiry_base
            && expiry_base <= window.wall_end / 1000
    );
    let mut raw = [0u8; 153];
    raw[2..6].copy_from_slice(&ITEM.to_le_bytes());
    raw[6..10].copy_from_slice(&1u32.to_le_bytes());
    raw[11..13].copy_from_slice(&45u16.to_le_bytes());
    let mail = json!({
        "FruitBox":ITEM,
        "OnlineProof":{"Event":CONTROL,"MailId":1,"Created":created,"Character":role,"Account":owner,"Item":ITEM,"Quantity":1},
        "Id":1,"ToCharId":role,"ToAccount":owner,"Sender":"卡妮娜","Title":"在线福利 · 30分钟",
        "Body":"消暑果汁机 · 今天已累计在线 30 分钟，附件为突变草莓礼盒 ×1。请收取后在消耗品栏打开。",
        "Gold":0,"Cera":0,"Items":[{"RawItem":STANDARD.encode(raw),"Transfer":null,"ItemId":ITEM,"Count":1,"Claimed":false}],
        "CreatedAt":created,"ExpiresAt":expires,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false
    });
    assert!(observed == &mail);
    mail
}
fn private_root(path: &std::path::Path) {
    let root = PathBuf::from(std::env::var("RUNNER_TEMP").unwrap());
    let suffix = path
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|v| v.strip_prefix("fruit-welfare-native-"))
        .unwrap();
    assert!(
        root.is_absolute()
            && path.is_absolute()
            && path.parent() == Some(root.as_path())
            && suffix.len() == 6
            && suffix.bytes().all(|v| v.is_ascii_alphanumeric())
    );
    assert!(
        std::fs::canonicalize(&root).unwrap() == root
            && std::fs::symlink_metadata(&root)
                .unwrap()
                .file_type()
                .is_dir()
    );
    assert!(std::fs::canonicalize(path).unwrap() == path);
    let meta = std::fs::symlink_metadata(path).unwrap();
    assert!(meta.file_type().is_dir());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(meta.permissions().mode() & 0o7777, 0o700);
    }
}

#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_natural_first_fruit_delivery() {
    let env = |key| std::env::var(key).unwrap();
    assert!(
        env("A046_REAL_TIMER_APPROVED") == "approved",
        "explicit dedicated isolated natural timer run approval required"
    );
    assert!(
        env("SOURCE_COMMIT") == SOURCE
            && env("A046_SOURCE_ACTUAL_HEAD") == SOURCE_ACTUAL_HEAD
            && env("A046_SOURCE_ACTUAL_RUN") == SOURCE_ACTUAL_RUN
            && env("A046_SOURCE_ACTUAL_JOB") == SOURCE_ACTUAL_JOB
    );
    let database = env("A046_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a046_native_")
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
    let owner = env("A046_NATIVE_OWNER");
    let password = env("A046_NATIVE_PASSWORD");
    let mac = env("A046_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A046_NATIVE_PRIVATE"));
    private_root(&private);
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
    assert_eq!(
        dof100_native_host::journey::service_day(now_s() + 40 * 60).unwrap(),
        service_day
    );
    let mut first = join();
    select_ready(&mut first, row.id);
    let closed = capture(&mut sql);
    no_fruit(&closed, &owner, row.id);
    let mut expected = default_market();
    let mut book = default_festival();
    if let Some((_, doc)) = document(&closed) {
        assert!(doc == expected);
    }
    configure(&control, true);
    let active_revision = control.read().unwrap().revision;
    let (initial, opened) = pulse_window(&mut first);
    heartbeat(&opened, None, Some(true));
    assert!(closed == capture(&mut sql));
    let mut previous = initial;
    let mut previous_through = None;
    let mut total = 0i64;
    let mut prior = closed;
    let mut minutes = 0u32;
    let mut earned = 0i64;
    println!("A046_NATIVE_STAGE:natural-online");
    while earned == 0 {
        assert!(initial.mono_start.elapsed() < Duration::from_secs(1950) && minutes < 32);
        assert_eq!(day(), service_day);
        assert_eq!(control.read().unwrap().revision, active_revision);
        // Genuine actual normal source pre-threshold heartbeat. No timer
        // mutation, reward, or visibility output on these stable samples.
        for target in [15_000, 30_000, 45_000] {
            wait_from(previous, target, target + 5_000);
            let (_, frames) = pulse_window(&mut first);
            heartbeat(&frames, None, None);
            assert!(previous.mono_start.elapsed() < Duration::from_secs(60));
            assert!(prior == capture(&mut sql));
        }
        wait_from(previous, 61_000, 70_000);
        let (current, credited) = pulse_window(&mut first);
        let durable = capture(&mut sql);
        unchanged_physical(&prior, &durable);
        no_fruit(&durable, &owner, row.id);
        let (revision, actual) =
            document(&durable).expect("actual source-equivalent minute document");
        assert_eq!(revision, document(&prior).map_or(0, |(r, _)| r) + 1);
        let own = &actual["Festivals"][owner.as_str()];
        let welfare = &own["WelfareTime"];
        let through = num(welfare, "Through");
        let next_total = num(welfare, "TotalMs");
        let delta = next_total.checked_sub(total).unwrap();
        assert!(delta > 0);
        check_source_interval(previous, current, previous_through, through, delta);
        total = next_total;
        earned = total / STEP;
        assert!(
            total > 0
                && total < 2 * STEP
                && total <= ms(initial.mono_start.elapsed())
                && total <= through - initial.wall_start
        );
        assert!(earned == 0 || earned == 1);
        book["WelfareTime"] =
            json!({"Through":through,"TotalMs":total,"Day":service_day,"TodayMs":total});
        book["FruitTime03"] = json!({"Day":service_day,"Elapsed":total,"Sent":earned,
            "Recipients":if earned==1{json!([row.id,0,0,0])}else{Value::Null}});
        expected["Festivals"][owner.as_str()] = book.clone();
        if earned == 1 {
            let mail = verify_mail(&actual, &owner, row.id, current);
            expected["NextId"] = json!(2);
            expected["Mails"] = json!([mail]);
        }
        assert!(expected == actual);
        heartbeat(
            &credited,
            if earned == 1 {
                Some(row.name.as_str())
            } else {
                None
            },
            None,
        );
        previous = current;
        previous_through = Some(through);
        prior = durable;
        minutes += 1;
    }
    assert!(
        total >= STEP
            && initial.mono_start.elapsed() >= Duration::from_millis(STEP as u64)
            && wall_ms() - initial.wall_start >= STEP
    );
    assert_eq!(earned, 1);
    let final_image = prior;
    configure(&control, false);
    let (_, closed_pulse) = pulse_window(&mut first);
    heartbeat(&closed_pulse, None, Some(false));
    assert!(previous.mono_start.elapsed() < Duration::from_secs(60));
    assert!(final_image == capture(&mut sql));
    exit(&mut first);
    assert!(final_image == capture(&mut sql));
    let mut fresh = join();
    select_ready(&mut fresh, row.id);
    assert!(final_image == capture(&mut sql));
    let (_, fresh_pulse) = pulse_window(&mut fresh);
    heartbeat(&fresh_pulse, None, None);
    assert!(final_image == capture(&mut sql));
    exit(&mut fresh);
    assert!(final_image == capture(&mut sql));
    game.stop();
    assert!(final_image == capture(&mut sql) && day() == service_day);
    println!(
        "NATIVE_A046_FRUIT_WELFARE_PASS original_source_run=52747548505 actual_auth=2 natural_first_30min=1 exact_source_minute_windows=true one_own_unclaimed_box490008930=1 online_proof_exact=true closed_fresh_zero_extra=true no_other_physical_or_attachment_claim=true"
    );
}
