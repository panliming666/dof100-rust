use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    live_activity_schedule::{ActivitySession, LiveActivitySchedule, visibility_body},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use flate2::read::ZlibDecoder;
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicI64, AtomicU64, Ordering},
    },
    time::Duration,
};

struct ConfigFile {
    path: PathBuf,
}
impl ConfigFile {
    fn new(label: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "dof100-live-activity-{}-{label}",
            std::process::id()
        ));
        fs::create_dir(&dir).unwrap();
        Self {
            path: dir.join("activities.json"),
        }
    }
    fn set(&self, settings: &Value) {
        let temp = self.path.with_extension("new");
        fs::write(&temp, settings.to_string()).unwrap();
        fs::rename(temp, &self.path).unwrap();
    }
}
impl Drop for ConfigFile {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(self.path.parent().unwrap());
    }
}
fn config(revision: i64, master: bool, journey: bool, weekly: bool) -> Value {
    json!({"Revision":revision,"MasterEnabled":master,"Events":[
        {"Id":389,"Name":"Journey","Enabled":journey},
        {"Id":2208,"Name":"Weekly","Enabled":weekly},
        {"Id":2403,"Name":"Dust","Enabled":false}
    ]})
}
#[test]
fn validated_revision_transitions_are_fail_closed_and_per_session() {
    let file = ConfigFile::new("unit");
    file.set(&config(1, false, false, false));
    let schedule = LiveActivitySchedule::new(Some(file.path.clone()), None).unwrap();
    let baseline = schedule.refresh().unwrap();
    assert!(!baseline.schedule.enabled);
    let mut a = ActivitySession::default();
    let mut b = ActivitySession::default();
    assert!(!a.observe(&baseline));
    assert!(!b.observe(&baseline));
    let body = visibility_body(&baseline.schedule).unwrap();
    assert!(a.display_changed(&body));
    a.display_published(body.clone());
    assert!(!a.display_changed(&body));
    assert!(b.display_changed(&body));
    file.set(&config(2, true, true, false));
    let enabled = schedule.refresh().unwrap();
    assert!(enabled.schedule.enabled);
    assert!(a.observe(&enabled));
    assert!(b.observe(&enabled));
    assert!(!a.observe(&enabled));
    let active = visibility_body(&enabled.schedule).unwrap();
    assert_ne!(active, body);
    let mut bad = config(2, true, true, false);
    bad["Events"]
        .as_array_mut()
        .unwrap()
        .push(json!({"Id":601,"Name":"Unsupported","Enabled":true}));
    file.set(&bad);
    let rejected = schedule.refresh().unwrap();
    assert!(rejected.rejected);
    assert!(!rejected.schedule.enabled);
    assert!(a.observe(&rejected));
    assert!(!schedule.current().enabled);
    assert_eq!(rejected.schedule.revision, 2);
    file.set(&config(2, true, true, false));
    let restored = schedule.refresh().unwrap();
    assert!(!restored.rejected);
    assert!(restored.schedule.enabled);
    assert!(a.observe(&restored));
    file.set(&config(3, true, false, true));
    let weekly = schedule.refresh().unwrap();
    assert!(weekly.schedule.weekly_enabled);
    assert!(a.observe(&weekly));
    assert!(a.weekly_pending());
    a.weekly_published();
    assert!(!a.weekly_pending());
    assert!(b.observe(&weekly));
    assert!(b.weekly_pending());
    file.set(&config(2, true, true, false));
    let stale = schedule.refresh().unwrap();
    assert!(stale.rejected);
    assert!(!stale.schedule.enabled && !stale.schedule.weekly_enabled);
    assert!(a.observe(&stale));
    assert!(!a.weekly_pending());
}

struct Clock {
    unix: AtomicU64,
    mono: AtomicI64,
}
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.unix.load(Ordering::SeqCst))
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(self.mono.load(Ordering::SeqCst))
    }
}
impl Clock {
    fn advance(&self, delta: u64) {
        self.unix.fetch_add(delta, Ordering::SeqCst);
        self.mono.fetch_add(delta as i64, Ordering::SeqCst);
    }
}
fn op(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
struct Client {
    stream: TcpStream,
    outbound: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0u8; 16];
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
        frame.extend(self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        frame.extend(body);
        let sum = dof100_wire::checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&sum.to_le_bytes());
        self.stream.write_all(&frame).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        self.send(637, &[]);
        let mut out = Vec::new();
        for _ in 0..512 {
            let f = self.frame();
            if f[0] == 1 && op(&f) == 637 {
                return out;
            }
            out.push(f);
        }
        panic!("native dispatcher barrier not reached")
    }
    fn heartbeat(&mut self) -> Vec<Vec<u8>> {
        let frames = self.exchange(1715, &[0; 16]);
        assert!(
            frames
                .iter()
                .any(|f| f[0] == 1 && op(f) == 1715 && f[16] == 1)
        );
        frames
    }
}
fn count(frames: &[Vec<u8>], opcode: u16) -> usize {
    frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == opcode)
        .count()
}
fn verify_display(frames: &[Vec<u8>], source: &Value) {
    let display = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 108)
        .collect::<Vec<_>>();
    assert_eq!(display.len(), 1, "display {}", source["Label"]);
    assert_eq!(display[0][15], 1);
    let mut raw = Vec::new();
    ZlibDecoder::new(&display[0][16..])
        .read_to_end(&mut raw)
        .unwrap();
    assert_eq!(
        raw,
        STANDARD
            .decode(source["Visibility"].as_str().unwrap())
            .unwrap(),
        "source visibility {}",
        source["Label"]
    );
}
fn total(store: &NativeMysqlStore) -> i64 {
    store
        .native_document("auction-mailbox")
        .unwrap()
        .as_ref()
        .and_then(|v| v["Festivals"]["privacy_owner"]["ExploreTime"]["TotalMs"].as_i64())
        .unwrap_or(0)
}
#[test]
#[ignore = "pinned C# visibility and isolated runtime native TCP/MySQL, GitHub Actions only"]
fn source_visibility_heartbeat_reload_and_closed_claim_guard() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_LIVE_ACTIVITY_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let database = std::env::var("RUST_LIVE_ACTIVITY_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_live_activity_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        "cn100_audit",
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    let initial = &source["Initial"];
    for (ordinal, raw) in initial["Accounts"].as_array().unwrap().iter().enumerate() {
        let account: AccountRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)",
            params!{"id"=>account.id,"ordinal"=>ordinal,"json"=>raw.as_str().unwrap()}).unwrap();
    }
    for (ordinal, raw) in initial["Characters"].as_array().unwrap().iter().enumerate() {
        let row: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
            params!{"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal,"json"=>raw.as_str().unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",
        params!{"rev"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].as_str().unwrap()}).unwrap();
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 7);
    let file = ConfigFile::new("tcp");
    file.set(&cases[0]["Settings"]);
    let now = (source["Now"].as_u64().unwrap() / 86400 * 86400 + 4 * 3600) * 1000;
    let clock = Arc::new(Clock {
        unix: AtomicU64::new(now),
        mono: AtomicI64::new(10000),
    });
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            br#"{"account":"privacy_owner","password":"social-test-only","mac":"aabbccddee10"}"#,
            now
        )
        .unwrap()
        .status,
        200
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let _server = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
        Some(file.path.clone()),
    )
    .unwrap();
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let mut client = Client {
        stream,
        outbound: 0,
    };
    assert_eq!(&client.frame()[..3], &[1, 1, 0]);
    client.send(585, &[vec![0; 8], b"aabbccddee10".to_vec()].concat());
    let account = b"privacy_owner";
    let mut login = (account.len() as u32).to_le_bytes().to_vec();
    login.extend(account);
    login.push(0);
    login.extend(0u32.to_le_bytes());
    login.push(0);
    login.extend(0u32.to_le_bytes());
    login.extend(512u32.to_le_bytes());
    login.extend([0; 512 + 12 + 2]);
    let login_frames = client.exchange(1, &login);
    assert!(
        login_frames
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1 && f[16] == 1)
    );
    verify_display(&client.exchange(8, &[]), &cases[0]);
    let selected = client.exchange(4, &[0, 0]);
    assert!(
        selected
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    verify_display(&selected, &cases[0]);
    let _ = client.heartbeat();
    let mut area = [0; 20];
    area[..4].copy_from_slice(&38u32.to_le_bytes());
    area[4] = 0;
    area[5..7].copy_from_slice(&622u16.to_le_bytes());
    area[7..9].copy_from_slice(&196u16.to_le_bytes());
    area[9] = 5;
    let _ = client.exchange(36, &area);
    assert_eq!(count(&client.heartbeat(), 108), 0);
    // Enable Journey while the same current player stays connected.
    file.set(&cases[1]["Settings"]);
    let first = client.heartbeat();
    verify_display(&first, &cases[1]);
    assert!(
        count(&first, 1292) + count(&first, 1785) > 0,
        "journey window"
    );
    assert_eq!(count(&client.heartbeat(), 108), 0);
    let open = client.exchange(681, &389u32.to_le_bytes());
    assert!(open.iter().any(|f| f[0] == 1 && op(f) == 681 && f[16] == 1));
    let accrued = total(&store);
    clock.advance(120_000);
    let mut invalid = cases[1]["Settings"].clone();
    invalid["Events"]
        .as_array_mut()
        .unwrap()
        .push(json!({"Id":601,"Name":"Unsupported","Enabled":true}));
    file.set(&invalid);
    verify_display(&client.heartbeat(), &cases[0]);
    let before = store.native_document("auction-mailbox").unwrap();
    let closed = client.exchange(680, &[389u32.to_le_bytes(), 0u32.to_le_bytes()].concat());
    assert!(
        closed
            .iter()
            .any(|f| f[0] == 1 && op(f) == 680 && f[16] == 0)
    );
    assert_eq!(store.native_document("auction-mailbox").unwrap(), before);
    clock.advance(120_000);
    file.set(&cases[1]["Settings"]);
    verify_display(&client.heartbeat(), &cases[1]);
    assert_eq!(
        total(&store),
        accrued,
        "online time must not cross invalid switch interval"
    );
    file.set(&cases[2]["Settings"]);
    assert_eq!(
        count(&client.heartbeat(), 108),
        0,
        "revision-only change does not re-send identical directory"
    );
    file.set(&cases[3]["Settings"]);
    verify_display(&client.heartbeat(), &cases[3]);
    file.set(&cases[4]["Settings"]);
    let weekly = client.heartbeat();
    verify_display(&weekly, &cases[4]);
    assert_eq!(
        count(&weekly, 1084),
        1,
        "newly enabled weekly attendance gets its existing page"
    );
    let repeated = client.heartbeat();
    assert_eq!(count(&repeated, 108), 0);
    assert_eq!(count(&repeated, 1084), 0);
    file.set(&cases[5]["Settings"]);
    verify_display(&client.heartbeat(), &cases[5]);
    // A stale operator file cannot re-open weekly rewards.
    file.set(&cases[4]["Settings"]);
    assert_eq!(count(&client.heartbeat(), 108), 0);
    let before = store.native_document("auction-mailbox").unwrap();
    let mut claim = [0; 16];
    claim[..4].copy_from_slice(&2208u32.to_le_bytes());
    let closed = client.exchange(681, &claim);
    assert!(
        closed
            .iter()
            .any(|f| f[0] == 1 && op(f) == 681 && f[16] == 0)
    );
    assert_eq!(store.native_document("auction-mailbox").unwrap(), before);
    file.set(&cases[6]["Settings"]);
    verify_display(&client.heartbeat(), &cases[6]);
    assert_eq!(count(&client.heartbeat(), 108), 0);
    println!(
        "LIVE_ACTIVITY_NATIVE_PASS cases={} changed_only=true fail_closed=true same_session=true",
        cases.len()
    );
}
