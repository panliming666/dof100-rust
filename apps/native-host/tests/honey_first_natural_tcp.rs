//! A040 future scoped native actual first HoneyTime tier test.
//! No source rerun, injected clock, imported timer, or production runtime test.
//! Run only after actual shared owner route integration and explicit root approval.
use base64::{Engine, engine::general_purpose::STANDARD};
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
use sha2::{Digest, Sha256};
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
const ITEM: u32 = 490021322;
const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
const SOURCE_ACTUAL_RUN: u64 = 52_699_131_202;
fn wall_ms() -> i64 {
    i64::try_from(SystemHostClock.unix_millis().unwrap()).unwrap()
}
fn request(group: u32, slot: Option<u32>) -> Vec<u8> {
    let mut out = EVENT.to_le_bytes().to_vec();
    out.extend(group.to_le_bytes());
    if let Some(slot) = slot {
        out.extend(slot.to_le_bytes());
    }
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

/// Optional preserved private original source packet evidence from an actual
/// existing run only. The successful #600 run predates this receipt mode;
/// no source rerun is required by this test. If no receipt is supplied, the
/// assertions remain original source exact ACK/panel/mail, not byte parity
/// of unretained optional notification text. Never read it before auth or
/// use source elapsed/identities as eligibility, state, or clock inputs.
fn compare_optional_source(label: &str, frames: &[Vec<u8>]) {
    let Ok(path) = std::env::var("A040_SOURCE_RECEIPT") else {
        return;
    };
    use std::os::unix::fs::PermissionsExt;
    let root = PathBuf::from(std::env::var("A040_NATIVE_PRIVATE").unwrap());
    assert!(root.is_absolute() && root.canonicalize().unwrap() == root);
    assert!(std::fs::metadata(&root).unwrap().permissions().mode() & 0o077 == 0);
    let expected = root.join("honey-first-claim-source-receipt.json");
    assert!(PathBuf::from(path) == expected);
    let info = std::fs::symlink_metadata(&expected).unwrap();
    assert!(info.is_file() && info.len() <= 512_000 && info.permissions().mode() & 0o077 == 0);
    let file = std::fs::File::open(&expected).unwrap();
    assert!(file.metadata().unwrap().is_file());
    let mut raw = Vec::new();
    file.take(512_001).read_to_end(&mut raw).unwrap();
    assert!(raw.len() <= 512_000);
    // The root runner must explicitly identify the authorized original
    // prior evidence head and actual source service day. No assumption that
    // the prior real run and future native run are the same day.
    let expected_head = std::env::var("A040_SOURCE_RECEIPT_RUST_COMMIT").unwrap();
    assert!(generated_hex(&expected_head, 40));
    let expected_day: i32 = std::env::var("A040_SOURCE_RECEIPT_DAY")
        .unwrap()
        .parse()
        .unwrap();
    assert!(expected_day > 0);
    assert_eq!(
        format!("{:x}", Sha256::digest(&raw)),
        std::env::var("A040_SOURCE_RECEIPT_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&raw).unwrap();
    assert!(
        source["SourceCommit"] == SOURCE
            && source["RustCommit"] == expected_head
            && source["ServiceDay"] == expected_day
            && source["Scope"] == "original-own-honey-first-natural-claim"
            && source["ActualSourceTcp"] == true
            && source["GeneratedOwnAccount"] == true
            && source["WholePhysicalVerified"] == true
            && source["RealMinimumMinutes"] == 30
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 9);
    let matches: Vec<_> = cases.iter().filter(|v| v["Label"] == label).collect();
    assert_eq!(matches.len(), 1);
    let src = matches[0];
    let mut expected = src["Replies"].as_array().unwrap().clone();
    let mut actual: Vec<_> = frames
        .iter()
        .filter(|f| (f[0] == 1 && op(f) == 680) || (f[0] == 0 && matches!(op(f), 1294 | 99 | 488)))
        .map(|f| {
            assert_eq!(f[15], 0);
            json!({"Class":f[0],"Opcode":op(f),"Body":&f[16..]})
        })
        .collect();
    // Each actual native panel is validated against its own independently
    // earned current durable elapsed by caller. Each original observed last
    // panel was validated by its original fixture against its own real book.
    // Only the four independently-earned elapsed seconds bytes are normalized.
    for packet in expected.iter_mut().chain(actual.iter_mut()) {
        if packet["Opcode"] == 1294 {
            let body = packet["Body"].as_array_mut().unwrap();
            assert_eq!(body.len(), 52);
            for b in &mut body[..4] {
                *b = json!(0);
            }
        }
    }
    assert!(
        expected == actual,
        "exact source packet order and non-clock fields"
    );
}
fn verify_mail(doc: &Value, owner: &str, role: u16, before: i64, after: i64) {
    let mails = doc["Mails"].as_array().unwrap();
    assert_eq!(mails.len(), 1);
    let m = &mails[0];
    let created = num(m, "CreatedAt");
    assert!((before..=after).contains(&created));
    let mut raw = [0u8; 153];
    raw[2..6].copy_from_slice(&ITEM.to_le_bytes());
    raw[6..10].copy_from_slice(&1u32.to_le_bytes());
    raw[11..13].copy_from_slice(&45u16.to_le_bytes());
    assert!(
        m == &json!({"Id":1,"ToCharId":role,"ToAccount":owner,
        "Sender":"累积在线得好礼","Title":"在线 30 分钟","Body":"在线 30 分钟奖励已寄出，附件为[期限]时间引导石礼盒 (20~100个) ×1。",
        "Gold":0,"Cera":0,"Items":[{"RawItem":STANDARD.encode(raw),"Transfer":null,"ItemId":ITEM,"Count":1,"Claimed":false}],
        "OnlineProof":{"Event":EVENT,"MailId":1,"Created":created,"Character":role,"Account":owner,"Item":ITEM,"Quantity":1},
        "CreatedAt":created,"ExpiresAt":created+30*86400,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false})
    );
}
/// The exact source-compatible native constructor used below, independently
/// checked before any SQL or real thirty-minute test is started.
fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let name = dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(
        profile,
        "在线首档证",
    )
    .unwrap();
    assert_eq!(name.raw().len(), 10);
    assert_eq!(name.decoded(), "在线首档证");
    name
}
#[test]
fn native_honey_first_fixture_name_preflight() {
    let _ = fixture_name();
}

#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_honey_natural_first_tier() {
    let env = |key| std::env::var(key).unwrap();
    assert!(
        env("A040_REAL_TIMER_APPROVED") == "approved",
        "explicit dedicated isolated natural timer run approval required"
    );
    let database = env("A040_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a040_native_")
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
    let owner = env("A040_NATIVE_OWNER");
    let password = env("A040_NATIVE_PASSWORD");
    let mac = env("A040_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A040_NATIVE_PRIVATE"));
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
        dof100_native_host::journey::service_day(now_s() + 35 * 60).unwrap(),
        service_day
    );
    let mut first = join();
    let mut ready = first.select(0);
    ready.extend(first.ready());
    assert!(ready.iter().any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
    assert!(!ready.iter().any(|f| f[0] == 0 && op(f) == 1294));
    let closed = capture(&mut sql);
    let closed_reply = first.exchange(680, &request(1, Some(0)));
    assert_ack(&closed_reply, false);
    assert!(!closed_reply.iter().any(|f| f[0] == 0 && op(f) == 1294));
    assert!(capture(&mut sql) == closed);
    compare_optional_source("closed-first", &closed_reply);

    // Credit starts only from actual existing selected authenticated Town
    // owner and the real operator update; no staged elapsed or imported book.
    let started = Instant::now();
    let wall_started = wall_ms();
    configure(&control, true);
    let enabled_revision = control.read().unwrap().revision;
    let opened = first.exchange(680, &request(0, None));
    assert_ack(&opened, true);
    std::thread::sleep(Duration::from_millis(1200));
    let initial_reply = first.exchange(680, &request(0, None));
    assert_ack(&initial_reply, true);
    let baseline = capture(&mut sql);
    timer_initial(&closed, &baseline, &owner, service_day);
    assert_panel(
        &initial_reply,
        book(&document(&baseline).unwrap().1, &owner),
    );
    compare_optional_source("initial-read", &initial_reply);
    let early = first.exchange(680, &request(1, Some(0)));
    assert_ack(&early, false);
    let mut prior = capture(&mut sql);
    only_timer(&baseline, &prior, &owner);
    assert_panel(&early, book(&document(&prior).unwrap().1, &owner));
    compare_optional_source("early-first", &early);

    // Real monotonic and wall elapsed minimum, exact source first tier only.
    // Repeated actual ready heartbeat and read command keep the same live
    // owner. The positive durable value must arise only from this server.
    loop {
        let doc = document(&prior).unwrap().1;
        let h = book(&doc, &owner);
        let elapsed = num(h, "Elapsed");
        assert!(elapsed < 2 * STEP);
        assert!(elapsed <= i64::try_from(started.elapsed().as_millis()).unwrap());
        assert!((wall_started..=wall_ms()).contains(&num(h, "Through")));
        if elapsed >= STEP {
            break;
        }
        assert!(started.elapsed() <= Duration::from_secs(32 * 60));
        std::thread::sleep(Duration::from_millis(
            u64::try_from((STEP - elapsed + 250).clamp(1000, 15000)).unwrap(),
        ));
        assert_eq!(day(), service_day);
        assert_eq!(control.read().unwrap().revision, enabled_revision);
        let _ = first.ready();
        let read = first.exchange(680, &request(0, None));
        assert_ack(&read, true);
        let next = capture(&mut sql);
        only_timer(&prior, &next, &owner);
        let doc = document(&next).unwrap().1;
        assert_panel(&read, book(&doc, &owner));
        prior = next;
    }
    assert!(started.elapsed() >= Duration::from_secs(30 * 60));
    assert!(wall_ms() - wall_started >= STEP);
    assert_eq!(day(), service_day);
    assert_eq!(control.read().unwrap().revision, enabled_revision);

    let higher = first.exchange(680, &request(1, Some(1)));
    assert_ack(&higher, false);
    let earned = capture(&mut sql);
    only_timer(&prior, &earned, &owner);
    assert_panel(&higher, book(&document(&earned).unwrap().1, &owner));
    compare_optional_source("higher-denied", &higher);

    // Genuine isolated SQL write failure, including pending timer credit.
    // Install trigger before capturing exact durable rollback image to avoid
    // background timer snapshot races; no fabricated gate/progress supplied.
    sql.query_drop("CREATE TRIGGER honey_first_claim_fault AFTER UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated own Honey first rollback'; END IF; END").unwrap();
    let before_fault = capture(&mut sql);
    only_timer(&earned, &before_fault, &owner);
    let denied = first.exchange(680, &request(1, Some(0)));
    let rolled_back = capture(&mut sql);
    sql.query_drop("DROP TRIGGER honey_first_claim_fault")
        .unwrap();
    assert_ack(&denied, false);
    assert!(before_fault == rolled_back);
    assert_panel(&denied, book(&document(&before_fault).unwrap().1, &owner));
    compare_optional_source("claim-rollback", &denied);

    let before_claim = capture(&mut sql);
    only_timer(&before_fault, &before_claim, &owner);
    let mail_before = now_s();
    let claim = first.exchange(680, &request(1, Some(0)));
    let mail_after = now_s();
    let claimed = capture(&mut sql);
    assert_ack(&claim, true);
    let (old_revision, mut before_doc) = document(&before_claim).unwrap();
    let (new_revision, mut claimed_doc) = document(&claimed).unwrap();
    assert!(new_revision > old_revision);
    unchanged_physical(&before_claim, &claimed);
    let h = book(&claimed_doc, &owner);
    assert_panel(&claim, h);
    assert!(
        num(h, "Elapsed") >= STEP
            && num(h, "Elapsed") <= i64::try_from(started.elapsed().as_millis()).unwrap()
    );
    assert_eq!(
        (num(h, "DailyTaken"), num(h, "Days"), num(h, "PeriodTaken")),
        (1, 0, 0)
    );
    assert!(h["DailyRecipients"] == json!([row.id, 0, 0, 0]) && h["PeriodRecipients"].is_null());
    verify_mail(&claimed_doc, &owner, row.id, mail_before, mail_after);
    assert_eq!(num(&claimed_doc, "NextId"), num(&before_doc, "NextId") + 1);
    assert!(
        claim
            .iter()
            .any(|f| f[0] == 0 && op(f) == 99 && f[15] == 0 && f[16..] == [1, 0])
    );
    compare_optional_source("first-claimed", &claim);
    for doc in [&mut before_doc, &mut claimed_doc] {
        doc["Festivals"][&owner]
            .as_object_mut()
            .unwrap()
            .remove("HoneyTime");
        doc.as_object_mut().unwrap().remove("NextId");
        doc.as_object_mut().unwrap().remove("Mails");
    }
    assert!(before_doc == claimed_doc);
    let duplicate = first.exchange(680, &request(1, Some(0)));
    assert_ack(&duplicate, false);
    let repeated = capture(&mut sql);
    only_timer(&claimed, &repeated, &owner);
    assert_panel(&duplicate, book(&document(&repeated).unwrap().1, &owner));
    compare_optional_source("same-role-duplicate", &duplicate);
    assert!(!duplicate.iter().any(|f| f[0] == 0 && op(f) == 99));
    exit(&mut first);
    drop(first);
    let retired = capture(&mut sql);
    only_timer(&repeated, &retired, &owner);
    let mut fresh = join();
    let _ = fresh.select(0);
    let _ = fresh.ready();
    let resumed = fresh.exchange(680, &request(0, None));
    assert_ack(&resumed, true);
    let resumed_image = capture(&mut sql);
    only_timer(&retired, &resumed_image, &owner);
    assert_panel(&resumed, book(&document(&resumed_image).unwrap().1, &owner));
    compare_optional_source("fresh-read", &resumed);
    let denied_again = fresh.exchange(680, &request(1, Some(0)));
    assert_ack(&denied_again, false);
    let final_image = capture(&mut sql);
    only_timer(&resumed_image, &final_image, &owner);
    assert_panel(
        &denied_again,
        book(&document(&final_image).unwrap().1, &owner),
    );
    verify_mail(
        &document(&final_image).unwrap().1,
        &owner,
        row.id,
        mail_before,
        mail_after,
    );
    compare_optional_source("fresh-duplicate", &denied_again);
    assert!(!denied_again.iter().any(|f| f[0] == 0 && op(f) == 99));
    assert_eq!(day(), service_day);
    assert_eq!(control.read().unwrap().revision, enabled_revision);
    configure(&control, false);
    exit(&mut fresh);
    drop(fresh);
    game.stop();
    // Fixed marker without private source/native row data or credentials.
    println!(
        "NATIVE_HONEY_FIRST_NATURAL_PASS source_prior_run={SOURCE_ACTUAL_RUN} actual_auth=2 real_minimum_minutes=30 own_first_mail=1 item={ITEM} count=1 rollback=1 early_denied=1 higher_denied=1 duplicate=2 no_other_asset=true"
    );
}
