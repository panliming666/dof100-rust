//! A146 first same-owner Fleet selection-only actual fixture.
//! Prior #734 native actual A144 claim and fresh C1/C8, source #709.
//! One genuine fresh C4 only; no Ship claim, source import, or new runtime authority.
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    activity_control::ActivityControl,
    auth::{AuthService, PendingLogins},
    auth_http::{HostClock, SystemHostClock},
    festival::NativeFestivalCatalog,
    game::{NativeGameConfig, NativeGameServer},
    journey::service_day,
    journey_schedule::JourneySchedule,
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore, StoreError},
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
const SOURCE_ACTUAL_HEAD: &str = "71af318f53f581f1b1306e2231a40f4060e783bf";
const SOURCE_ACTUAL_RUN: &str = "52778466629";
const SOURCE_ACTUAL_JOB: &str = "163360945374";
const NATIVE_PREREQUISITE_HEAD: &str = "64b1301709155ae6978b2a307c7d669653ff04bf";
const NATIVE_PREREQUISITE_RUN: &str = "52877984639";
const NATIVE_PREREQUISITE_JOB: &str = "163699442801";
const BASELINE: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
fn put_i32(out: &mut [u8], at: usize, value: i32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn coord(out: &mut [u8], at: usize, value: i16) {
    out[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn panel(town: &Value, entered: bool) -> Vec<u8> {
    let mut out = vec![0; 0x34ec];
    out[0] = 1;
    put_i32(&mut out, 8, 500);
    let homes = town["Homes"]
        .as_array()
        .expect("fixed canonical initial homes");
    assert_eq!(homes.len(), 7);
    put_i32(&mut out, 0xc, 7);
    for (i, h) in homes.iter().enumerate() {
        let at = 0x10 + 12 * i;
        let value =
            |key| i32::try_from(h[key].as_i64().expect("fixed integer")).expect("fixed range");
        put_i32(&mut out, at, value("Id"));
        coord(&mut out, at + 4, i16::try_from(value("X")).unwrap());
        coord(&mut out, at + 6, i16::try_from(value("Y")).unwrap());
        out[at + 8] = u8::try_from(value("Level")).unwrap();
    }
    put_i32(&mut out, 0xe20, 4);
    for i in 0..4 {
        let at = 0xe24 + 80 * i;
        put_i32(&mut out, at, 10000 + i as i32);
        put_i32(&mut out, at + 4, 1);
        put_i32(&mut out, at + 12, 156);
        put_i32(&mut out, at + 32, 1000);
    }
    put_i32(&mut out, 0x1324, 1);
    put_i32(&mut out, 0x1328, 10);
    put_i32(&mut out, 0x132c, 10);
    if entered {
        put_i32(&mut out, 0x343c, 1);
        for i in 0..3 {
            put_i32(&mut out, 0x345c + 8 * i, 1);
        }
    }
    out
}

fn default_auction() -> Result<Value, StoreError> {
    // Existing pinned local default document, not a source account snapshot.
    let root: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/journey-catalog.json"
    ))
    .map_err(|_| StoreError::InvalidRecord)?;
    if root["Commit"] != BASELINE
        || !root["Auction"].is_object()
        || root["Auction"]["Festivals"] != json!({})
        || root["Auction"]["Mails"] != json!([])
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok(root["Auction"].clone())
}
fn with_owned_book(mut doc: Value, owner: &str, book: Value) -> Result<Value, StoreError> {
    doc["Festivals"]
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .insert(owner.to_owned(), book);
    Ok(doc)
}

fn generated_hex(s: &str, size: usize) -> bool {
    s.len() == size
        && s.as_bytes()
            .iter()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
}

fn fixture_name() -> NativeEncodedRoleName {
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let name = NativeEncodedRoleName::from_decoded(profile, "像素日领奖").unwrap();
    assert_eq!(name.raw().len(), 10);
    assert!(name.decoded() == "像素日领奖");
    name
}

#[test]
fn native_pixel_ship_cross_fleet_only_fixture_name_preflight() {
    let _ = fixture_name();
}
fn opcode(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
fn key(frame: &[u8], class: u8, op: u16) -> bool {
    frame[0] == class && opcode(frame) == op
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
        assert!(key(&client.frame(), 1, 1));
        client
    }
    fn frame(&mut self) -> Vec<u8> {
        let mut header = [0; 16];
        self.stream.read_exact(&mut header).unwrap();
        let length = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&length));
        let mut frame = vec![0; length];
        frame[..16].copy_from_slice(&header);
        self.stream.read_exact(&mut frame[16..]).unwrap();
        assert!(matches!(frame[15], 0 | 1));
        if frame[15] == 0 {
            assert!(dof100_wire::checksum(&frame[11..]).to_le_bytes() == frame[7..11]);
        }
        frame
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
    fn exchange(&mut self, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(op, body);
        self.send(637, &[]); // Existing bounded read-only barrier.
        let mut frames = Vec::new();
        for _ in 0..512 {
            let frame = self.frame();
            if key(&frame, 1, 637) {
                return frames;
            }
            frames.push(frame);
        }
        panic!("native read-only barrier missing");
    }
    fn ready(&mut self) -> Vec<Vec<u8>> {
        let frames = self.exchange(1715, &[0; 16]);
        assert!(
            frames
                .iter()
                .any(|f| key(f, 1, 1715) && f[16..] == [1, 0, 0, 0, 0])
        );
        frames
    }
    fn select(&mut self) -> Vec<Vec<u8>> {
        let frames = self.exchange(4, &[0, 0]);
        assert!(frames.iter().any(|f| key(f, 1, 4) && f[16] == 1));
        frames
    }
    fn exit(&mut self) {
        self.send(3, &[0]);
        let ack = self.frame();
        assert!(key(&ack, 1, 3) && ack[16..] == [1, 0, 0, 0, 0]);
        assert!(self.stream.read(&mut [0; 1]).unwrap() == 0);
    }
}

#[derive(PartialEq)]
struct Snapshot {
    world: (i64, String),
    accounts: Vec<String>,
    roles: Vec<String>,
    documents: Vec<(String, i64, String)>,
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
        documents: sql
            .query(
                "SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",
            )
            .unwrap(),
    }
}
fn doc(image: &Snapshot) -> Option<&(String, i64, String)> {
    image
        .documents
        .iter()
        .find(|(key, _, _)| key == "auction-mailbox")
}
fn day_now() -> i32 {
    service_day((SystemHostClock.unix_millis().unwrap() / 1000) as i64).unwrap()
}
fn configure(control: &ActivityControl, active: u16) {
    assert!(matches!(active, 0 | 601 | 2557));
    let before = control.read().unwrap();
    let next = before
        .events
        .iter()
        .cloned()
        .map(|mut event| {
            event.enabled = active != 0 && event.id == active;
            event
        })
        .collect::<Vec<_>>();
    let updated = control
        .update_validated(before.revision, active != 0, &next, |candidate| {
            JourneySchedule::from_shared_json(
                &serde_json::to_string(candidate).map_err(std::io::Error::other)?,
            )
            .map(|_| ())
        })
        .unwrap();
    assert!(updated.revision == before.revision + 1);
    assert!(updated.enabled(601) == (active == 601) && updated.enabled(2557) == (active == 2557));
    assert!(
        updated
            .events
            .iter()
            .all(|e| e.enabled == (active != 0 && e.id == active))
    );
    assert!(updated.events.iter().any(|e| e.id == 2403 && !e.enabled));
    for id in [601, 2557] {
        let e = updated.events.iter().find(|e| e.id == id).unwrap();
        assert!(e.start_utc.is_none() && e.end_utc.is_none());
    }
}
fn position(frames: &[Vec<u8>], class: u8, opcode: u16) -> usize {
    frames
        .iter()
        .position(|f| key(f, class, opcode))
        .expect("required source frame")
}
fn pixel_visibility(frames: &[Vec<u8>]) {
    let notices = frames.iter().filter(|f| key(f, 0, 108)).collect::<Vec<_>>();
    assert!(notices.len() == 1 && notices[0][15] == 1);
    let mut raw = Vec::new();
    flate2::read::ZlibDecoder::new(&notices[0][16..])
        .take(512)
        .read_to_end(&mut raw)
        .unwrap();
    assert!(raw.len() == 2 + 15 * 5 + 1 && raw[..2] == 5u16.to_le_bytes());
    let ids = raw[2..raw.len() - 1]
        .chunks_exact(15)
        .map(|row| {
            assert!(row[2] == 1 && row[3..].iter().all(|&v| v == 0));
            u16::from_le_bytes(row[..2].try_into().unwrap())
        })
        .collect::<Vec<_>>();
    assert!(ids == [414, 462, 482, 601, 2449] && raw.last() == Some(&0));
}

fn panel_exact(frames: &[Vec<u8>], body: Option<&[u8]>) {
    let panels = frames
        .iter()
        .filter(|f| key(f, 0, 1940))
        .collect::<Vec<_>>();
    assert_eq!(panels.len(), usize::from(body.is_some()));
    if let Some(body) = body {
        assert!(panels[0][15] == 0 && panels[0][16..] == *body);
    }
    assert!(!frames.iter().any(|f| key(f, 0, 1941)));
}
// Fixed source C680 daily row0 request; no general mission claim.
fn daily_request() -> Vec<u8> {
    [601i32, 2, 0]
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect()
}
fn claimed_panel(town: &Value) -> Vec<u8> {
    let mut body = panel(town, true);
    put_i32(&mut body, 8, 1000);
    put_i32(&mut body, 0x3440, 1);
    body
}
fn feedback(text: &str, kind: u8) -> Vec<u8> {
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let bytes = codec.encode_text(text).unwrap();
    let mut body = vec![kind];
    body.extend((bytes.len() as u32).to_le_bytes());
    body.extend(bytes);
    body
}
fn relevant(frames: &[Vec<u8>]) -> Vec<(u8, u16, Vec<u8>)> {
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(opcode(f), 13 | 14 | 53 | 108 | 1941 | 2072..=2076))
    );
    frames
        .iter()
        .filter(|f| key(f, 1, 680) || (f[0] == 0 && matches!(opcode(f), 99 | 1940 | 488)))
        .map(|f| {
            assert_eq!(f[15], 0);
            (f[0], opcode(f), f[16..].to_vec())
        })
        .collect()
}
fn own_location(selected: &[Vec<u8>], ready: &[Vec<u8>], row: &CharacterRecord) {
    assert!(selected.iter().chain(ready).any(|f| key(f, 0, 23)
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
}
fn equal_other(prior: &Snapshot, after: &Snapshot) {
    assert!(
        prior.world == after.world
            && prior.accounts == after.accounts
            && prior.roles == after.roles
    );
    assert!(
        prior
            .documents
            .iter()
            .filter(|(k, _, _)| k != "auction-mailbox")
            .eq(after
                .documents
                .iter()
                .filter(|(k, _, _)| k != "auction-mailbox"))
    );
}
fn real_before_visitor(day: i32, began: Instant, wall: u64) {
    let elapsed = SystemHostClock
        .unix_millis()
        .unwrap()
        .checked_sub(wall)
        .unwrap();
    assert!(day_now() == day && began.elapsed() < Duration::from_secs(8) && elapsed < 8000);
}
fn now_s() -> i64 {
    i64::try_from(SystemHostClock.unix_millis().unwrap() / 1000).unwrap()
}

// Independently extracted fixed original AirMap.Pvf.cs membership and
// row/column mapping for the actual test; never passed to native as seed.
const BOX_POOL: [i32; 85] = [
    1113, 1837, 2233, 2292, 2501, 2543, 3267, 3742, 3772, 3801, 4045, 4121, 4438, 4617, 4698, 4816,
    5122, 5133, 5564, 5567, 5696, 6465, 6834, 7294, 7556, 8148, 8634, 8802, 9312, 9370, 9659, 9806,
    10204, 10369, 10443, 10802, 11320, 11766, 12196, 12365, 12642, 12681, 12694, 13188, 13583,
    13659, 13751, 14102, 14108, 14704, 15114, 15506, 15512, 16037, 16405, 16505, 16522, 17136,
    17146, 17606, 18284, 18389, 18600, 18658, 19072, 19706, 20136, 20738, 21180, 21402, 21742,
    22631, 23277, 23577, 24297, 25223, 26231, 27115, 27832, 28323, 28565, 29062, 29218, 30061,
    30613,
];
const TREASURE_POOLS: [[i32; 3]; 3] = [
    [24036, 30068, 30796],
    [6054, 10267, 10633],
    [21399, 21817, 25045],
];
const REGION_COORDS: [(i32, i32); 30] = [
    (0, 0),
    (0, 1),
    (0, 2),
    (0, 3),
    (0, 4),
    (0, 5),
    (1, 0),
    (1, 3),
    (1, 4),
    (1, 5),
    (2, 0),
    (2, 1),
    (2, 2),
    (2, 3),
    (2, 4),
    (2, 5),
    (3, 0),
    (3, 3),
    (3, 4),
    (3, 5),
    (4, 0),
    (4, 1),
    (4, 4),
    (4, 5),
    (5, 0),
    (5, 1),
    (5, 2),
    (5, 3),
    (5, 4),
    (5, 5),
];
fn site_keys(value: &Value, count: usize) -> Vec<i32> {
    let keys = value
        .as_array()
        .unwrap()
        .iter()
        .map(|v| i32::try_from(v.as_i64().unwrap()).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(keys.len(), count);
    keys
}
fn check_sites_and_wire(raw: &[u8], boxes: &[i32], treasures: &[i32]) {
    assert_eq!(raw.len(), 0x2139);
    assert_eq!(
        boxes
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        10
    );
    assert!(boxes.iter().all(|site| BOX_POOL.contains(site)));
    assert!(
        treasures
            .iter()
            .zip(TREASURE_POOLS.iter())
            .all(|(site, pool)| pool.contains(site))
    );
    let at = |p: usize| i32::from_le_bytes(raw[p..p + 4].try_into().unwrap());
    let wire_point = |p: usize, key: i32| {
        let (row, col) = REGION_COORDS[(key / 1000 - 1) as usize];
        let cell = key % 1000;
        assert_eq!(
            [at(p), at(p + 4), at(p + 8), at(p + 12)],
            [col, row, cell % 35, cell / 35]
        );
    };
    for (i, key) in boxes.iter().copied().enumerate() {
        let off = 0x2050 + 17 * i;
        wire_point(off, key);
        assert_eq!(raw[off + 16], 0);
    }
    for (i, key) in treasures.iter().copied().enumerate() {
        let off = 0x20fa + 21 * i;
        wire_point(off, key);
        assert_eq!(raw[off + 16], 0);
        assert_eq!(at(off + 17), 701 + i as i32);
    }
}
fn decode_fleet(frame: &[u8], size: usize) -> Vec<u8> {
    match frame[15] {
        0 => {
            assert_eq!(frame.len(), 16 + size);
            frame[16..].to_vec()
        }
        1 => {
            let mut out = Vec::new();
            flate2::read::ZlibDecoder::new(&frame[16..])
                .take((size + 1) as u64)
                .read_to_end(&mut out)
                .unwrap();
            assert_eq!(out.len(), size);
            out
        }
        _ => panic!("unsupported actual native fleet frame"),
    }
}
fn fleet_full(frames: &[Vec<u8>], present: bool) -> Option<Vec<u8>> {
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(opcode(f), 1940 | 1941 | 1944 | 2073..=2076))
    );
    let found = frames
        .iter()
        .filter(|f| key(f, 0, 2072))
        .collect::<Vec<_>>();
    assert_eq!(found.len(), usize::from(present));
    found.first().map(|f| decode_fleet(f, 0x2139))
}
fn fixed_initial_fleet(raw: &[u8], day: i32, boxes: &[i32], treasures: &[i32]) {
    check_sites_and_wire(raw, boxes, treasures);
    let anchor = service_day(0).unwrap();
    assert_eq!(
        i32::from_le_bytes(raw[..4].try_into().unwrap()),
        (day - anchor).rem_euclid(49)
    );
    let mut normalized = raw.to_vec();
    normalized[..4].fill(0);
    for n in 0..10 {
        normalized[0x2050 + 17 * n..0x2050 + 17 * n + 16].fill(0);
    }
    for n in 0..3 {
        normalized[0x20fa + 21 * n..0x20fa + 21 * n + 16].fill(0);
    }
    // The fixed independent original prior A103/A142 actual panel digest.
    // A146 source actual first Fleet/Ship image is the same canonical default,
    // no random coordinates or durable source state are imported.
    assert_eq!(
        format!("{:x}", Sha256::digest(normalized)),
        "7afcfea0cbee46cc028b5a45ed3807b11193f1cb00c6142520288a61c1310028"
    );
}
#[test]
#[ignore = "isolated genuine own first fleet C4 after actual native prerequisite #734"]
fn actual_native_own_pixel_ship_cross_fleet_only() {
    let env = |key| std::env::var(key).expect("generated isolated fixture required");
    assert!(
        env("SOURCE_COMMIT") == SOURCE
            && env("A146_SOURCE_ACTUAL_HEAD") == SOURCE_ACTUAL_HEAD
            && env("A146_SOURCE_ACTUAL_RUN") == SOURCE_ACTUAL_RUN
            && env("A146_SOURCE_ACTUAL_JOB") == SOURCE_ACTUAL_JOB
            && env("A146_NATIVE_PREREQUISITE_HEAD") == NATIVE_PREREQUISITE_HEAD
            && env("A146_NATIVE_PREREQUISITE_RUN") == NATIVE_PREREQUISITE_RUN
            && env("A146_NATIVE_PREREQUISITE_JOB") == NATIVE_PREREQUISITE_JOB
    );
    assert!(generated_hex(&env("RUST_COMMIT"), 40));
    let day = day_now();
    let database = env("A146_FLEET_ONLY_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a146_cross_fleet_only_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = env("RUST_AUTH_TEST_USER");
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let db_password = env("RUST_AUTH_TEST_PASSWORD");
    let owner = env("A146_FLEET_ONLY_NATIVE_OWNER");
    let password = env("A146_FLEET_ONLY_NATIVE_PASSWORD");
    let mac = env("A146_FLEET_ONLY_NATIVE_MAC");
    assert!(
        generated_hex(&db_password, 48) && generated_hex(&password, 48) && generated_hex(&mac, 12)
    );
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let private = PathBuf::from(env("A146_FLEET_ONLY_NATIVE_PRIVATE"));
    let root = PathBuf::from(env("RUNNER_TEMP"));
    let suffix = private
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|v| v.strip_prefix("pixel-cross-fleet-only-native-"))
        .expect("private generated native directory");
    assert!(
        root.is_absolute()
            && private.is_absolute()
            && private.parent() == Some(root.as_path())
            && suffix.len() == 6
            && suffix.bytes().all(|v| v.is_ascii_alphanumeric())
    );
    assert!(
        fs::symlink_metadata(&root).is_ok_and(|m| m.file_type().is_dir())
            && fs::canonicalize(&root).is_ok_and(|p| p == root)
            && fs::symlink_metadata(&private).is_ok_and(|m| {
                use std::os::unix::fs::PermissionsExt;
                m.file_type().is_dir() && m.permissions().mode() & 0o7777 == 0o700
            })
            && fs::canonicalize(&private).is_ok_and(|p| p == private)
    );
    let activity_file = private.join("native-cross-fleet-only-activities.json");
    assert!(!activity_file.exists());
    let control = ActivityControl::new(&activity_file);
    configure(&control, 0);
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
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
            .user(Some(user))
            .pass(Some(db_password)),
    )
    .unwrap();
    let empty = capture(&mut sql);
    assert!(empty.accounts.is_empty() && empty.roles.is_empty());
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let now = SystemHostClock.unix_millis().unwrap();
    assert!(
        auth.register(
            &serde_json::to_vec(&json!({"account":owner,"password":password})).unwrap(),
            (now / 1000) as i64
        )
        .unwrap()
        .status
            == 200
    );
    let row = store
        .create_character(&owner, &fixture_name(), 2, 1, 50, (now / 1000) as i64)
        .unwrap()
        .unwrap();
    assert!((row.level, row.job, row.slot) == (1, 2, 0) && row.account_id == owner);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(SystemHostClock),
        Some(activity_file),
    )
    .unwrap();
    let join = || {
        assert!(
            auth.login(
                &serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac}))
                    .unwrap(),
                SystemHostClock.unix_millis().unwrap()
            )
            .unwrap()
            .status
                == 200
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
        assert!(
            client
                .exchange(1, &login)
                .iter()
                .any(|f| key(f, 1, 1) && f[16] == 1)
        );
        assert!(client.exchange(8, &[]).iter().any(|f| key(f, 0, 2)));
        client
    };

    let mut client = join();
    let selected = client.select();
    panel_exact(&selected, None);
    let before_ready = capture(&mut sql);
    let ready = client.ready();
    panel_exact(&ready, None);
    own_location(&selected, &ready, &row);
    let baseline = capture(&mut sql);
    assert!(before_ready == baseline && baseline.accounts.len() == 1 && baseline.roles.len() == 1);
    let physical: CharacterRecord = serde_json::from_str(&baseline.roles[0]).unwrap();
    assert_eq!(
        (
            physical.id,
            physical.account_id.as_str(),
            physical.slot,
            physical.level,
            physical.job
        ),
        (row.id, owner.as_str(), 0, 1, 2)
    );
    assert_eq!(physical.state().unwrap()["grow_type"], 1);
    let base = default_auction().unwrap();
    let mut book = NativeFestivalCatalog::pinned()
        .unwrap()
        .normalize_account(None)
        .unwrap();
    assert_eq!(book["Town601"]["Version"], 0);
    assert_eq!(book["Town601"]["NextTrip"], 0);
    assert!(book["Town601"]["Roster"].as_object().unwrap().is_empty());
    let initial = with_owned_book(base.clone(), &owner, book.clone()).unwrap();
    if let Some((_, r, raw)) = doc(&baseline) {
        assert!(*r > 0);
        let stored: Value = serde_json::from_str(raw).unwrap();
        assert!(stored == base || stored == initial);
    }
    configure(&control, 601);
    let shown = client.ready();
    panel_exact(&shown, Some(&panel(&book["Town601"], false)));
    pixel_visibility(&shown);
    assert!(
        position(&shown, 1, 1715) < position(&shown, 0, 108)
            && position(&shown, 0, 108) < position(&shown, 0, 1940)
    );
    assert!(baseline == capture(&mut sql));

    let entry_clock = Instant::now();
    let entry_wall = SystemHostClock.unix_millis().unwrap();
    let request = [601i32, 14, 1]
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect::<Vec<_>>();
    let entry = client.exchange(681, &request);
    let entered_panel = panel(&book["Town601"], true);
    panel_exact(&entry, Some(&entered_panel));
    let mut ack = vec![0; 45];
    ack[0] = 1;
    ack[1..1 + request.len()].copy_from_slice(&request);
    let acks = entry.iter().filter(|f| key(f, 1, 681)).collect::<Vec<_>>();
    assert!(acks.len() == 1 && acks[0][15] == 0 && acks[0][16..] == ack);
    assert!(position(&entry, 0, 1940) < position(&entry, 1, 681));
    assert!(!entry.iter().any(|f| key(f, 0, 14) || key(f, 0, 99)));
    book["Town601"]["Version"] = json!(1);
    book["Pixel"]["Day"] = json!(day);
    book["Pixel"]["Revision"] = json!(1);
    book["Pixel"]["LastConnect"] = json!(day);
    book["Pixel"]["PixelBossMask"] = json!(0);
    book["Pixel"]["Today"] = json!({"0":1,"3":0});
    book["Pixel"]["Total"] = json!({"0":1,"1":1,"2":1,"17":0});
    let retained = capture(&mut sql);
    assert!(
        baseline.world == retained.world
            && baseline.accounts == retained.accounts
            && baseline.roles == retained.roles
    );
    assert!(
        baseline
            .documents
            .iter()
            .filter(|(k, _, _)| k != "auction-mailbox")
            .eq(retained
                .documents
                .iter()
                .filter(|(k, _, _)| k != "auction-mailbox"))
    );
    let (_, revision, raw) = doc(&retained).expect("actual own A091 entry");
    assert_eq!(*revision, doc(&baseline).map_or(0, |(_, r, _)| *r) + 1);
    assert!(
        serde_json::from_str::<Value>(raw).unwrap() == with_owned_book(base, &owner, book).unwrap()
    );

    // Actual original own earned daily entry fact, no fixture state imported.
    real_before_visitor(day, entry_clock, entry_wall);
    let (_, prior_revision, prior_raw) = doc(&retained).unwrap();
    let mut expected: Value = serde_json::from_str(prior_raw).unwrap();
    assert!(
        expected["Festivals"].as_object().unwrap().len() == 1
            && expected["Mails"] == json!([])
            && expected["NextId"] == 1
    );
    let prior_book = &expected["Festivals"][owner.as_str()];
    assert!(
        prior_book["Town601"]["Version"] == 1
            && prior_book["Pixel"]["Day"] == day
            && prior_book["Pixel"]["LastConnect"] == day
            && prior_book["Pixel"]["Revision"] == 1
            && prior_book["Pixel"]["Today"]["0"] == 1
            && prior_book["Pixel"]["DailyClaims"] == 0
            && prior_book["Pixel"]["OnceClaims"] == 0
            && prior_book["Pixel"]["PixelCoins"] == 500
    );
    let before_claim = now_s();
    let actual = client.exchange(680, &daily_request());
    let after_claim = now_s();
    let claimed = capture(&mut sql);
    real_before_visitor(day, entry_clock, entry_wall);
    equal_other(&retained, &claimed);
    let (_, revision, raw) = doc(&claimed).expect("actual own source daily claim saved");
    assert_eq!(*revision, *prior_revision + 1);
    let result: Value = serde_json::from_str(raw).unwrap();
    let mails = result["Mails"].as_array().unwrap();
    assert_eq!(mails.len(), 1);
    let created = mails[0]["CreatedAt"].as_i64().unwrap();
    let expires = mails[0]["ExpiresAt"].as_i64().unwrap();
    let expiry_base = expires.checked_sub(30 * 86400).unwrap();
    assert!(before_claim <= created && created <= expiry_base && expiry_base <= after_claim);
    let mail = json!({
        "Id":1,"ToCharId":row.id,"ToAccount":owner,
        "Sender":"像素勇士大创造","Title":"像素勇士大创造",
        "Body":"像素勇士大创造任务奖励已送达。","Gold":0,"Cera":0,
        "Items":[{"RawItem":null,"Transfer":null,"ItemId":490020712,"Count":40,"Claimed":false}],
        "CreatedAt":created,"ExpiresAt":expires,"Read":false,"Claimed":false,
        "GoldClaimed":false,"Saved":false
    });
    assert!(mails[0] == mail);
    expected["NextId"] = json!(2);
    expected["Mails"] = json!([mail]);
    expected["Festivals"][owner.as_str()]["Pixel"]["DailyClaims"] = json!(1);
    expected["Festivals"][owner.as_str()]["Pixel"]["PixelCoins"] = json!(1000);
    expected["Festivals"][owner.as_str()]["Pixel"]["Revision"] = json!(2);
    assert!(result == expected);
    let claimed_view = claimed_panel(&result["Festivals"][owner.as_str()]["Town601"]);
    let mut claim_ack = vec![0; 45];
    claim_ack[0] = 1;
    claim_ack[1..13].copy_from_slice(&daily_request());
    let title = format!(
        "像素勇士大创造 · 复古像素碎片 ×40 已寄到「{}」邮箱",
        row.name
    );
    let expected_frames = vec![
        (0, 99, vec![1, 0]),
        (0, 488, feedback(&title, 2)),
        (0, 488, feedback(&title, 3)),
        (0, 1940, claimed_view.clone()),
        (1, 680, claim_ack),
        (
            0,
            488,
            feedback("像素勇士大创造 · 像素城镇金币 +500，已存入城镇。", 2),
        ),
    ];
    assert!(relevant(&actual) == expected_frames);
    real_before_visitor(day, entry_clock, entry_wall);
    let claimed_book = &result["Festivals"][owner.as_str()];
    assert!(
        claimed_book["Ship"]["Day"] == -1
            && claimed_book["Ship"]["Revision"] == 0
            && claimed_book["Air2557"]["Day"] == -1
            && claimed_book["Air2557"]["Version"] == 0
    );
    configure(&control, 0);
    panel_exact(&client.ready(), None);
    assert!(claimed == capture(&mut sql));
    client.exit();
    assert!(claimed == capture(&mut sql));

    // Independently actual current own Adventure login fact, not seeded.
    let globals: Value = serde_json::from_str(&claimed.world.1).unwrap();
    assert_eq!(
        globals["AdventureAccounts"][owner.as_str()]["LoginDay"],
        day
    );
    assert!(globals["AdventureAccounts"].as_object().is_some_and(|v| v.len()==1 && v.get(&owner).is_some_and(|own| own["LoginDays"]==1)));
    configure(&control, 2557);
    assert!(claimed == capture(&mut sql));
    let mut ship = join();
    assert!(claimed == capture(&mut sql));
    assert_eq!(day_now(), day);
    let selected = ship.select();
    let first_saved = capture(&mut sql);
    if !selected.iter().any(|f| key(f, 0, 2072)) {
        assert!(first_saved == claimed);
        ship.exit();
        game.stop();
        assert!(claimed == capture(&mut sql));
        assert_eq!(day_now(), day);
        println!(
            "NATIVE_A146_CROSS_FLEET_ONLY_GAP actual_c4_accepted=true source_n2072_absent=true whole_prior_unchanged=true"
        );
        panic!("A146 actual ordinary C4 accepted but first source Fleet publication absent");
    }
    let first = fleet_full(&selected, true).unwrap();
    let ready = ship.ready();
    fleet_full(&ready, false);
    own_location(&selected, &ready, &row);
    assert!(first_saved == capture(&mut sql));
    equal_other(&claimed, &first_saved);
    let (_, prior_revision, prior_raw) = doc(&claimed).unwrap();
    let (_, first_revision, first_raw) =
        doc(&first_saved).expect("actual first same-own Fleet/Ship login");
    assert_eq!(*first_revision, *prior_revision + 1);
    let mut expected_first: Value = serde_json::from_str(prior_raw).unwrap();
    let actual_first: Value = serde_json::from_str(first_raw).unwrap();
    let fleet = &actual_first["Festivals"][owner.as_str()]["Air2557"];
    let boxes = site_keys(&fleet["BoxSites"], 10);
    let treasures = site_keys(&fleet["TreasureSites"], 3);
    fixed_initial_fleet(&first, day, &boxes, &treasures);
    let own = &mut expected_first["Festivals"][owner.as_str()];
    own["Air2557"]["Day"] = json!(day);
    own["Air2557"]["Version"] = json!(1);
    own["Air2557"]["BoxSites"] = json!(boxes);
    own["Air2557"]["TreasureSites"] = json!(treasures);
    own["Ship"]["Day"] = json!(day);
    own["Ship"]["Revision"] = json!(1);
    own["Ship"]["LastConnect"] = json!(day);
    own["Ship"]["Today"] = json!({"1":1,"7":1});
    assert!(actual_first == expected_first);
    // No earlier Pixel state or prior unclaimed mail is removed/reissued.
    assert!(
        actual_first["Festivals"][owner.as_str()]["Pixel"] == claimed_book["Pixel"]
            && actual_first["Festivals"][owner.as_str()]["Town601"] == claimed_book["Town601"]
            && actual_first["Mails"] == result["Mails"]
    );

    configure(&control, 0);
    let closed = ship.ready();
    fleet_full(&closed, false);
    assert!(first_saved == capture(&mut sql));
    ship.exit();
    game.stop();
    assert!(first_saved == capture(&mut sql) && day_now() == day);
    println!(
        "NATIVE_A146_CROSS_FLEET_ONLY_PASS original_source_run=52778466629 native_prerequisite_run=52877984639 actual_auth=2 actual_pixel_entry=1 actual_pixel_claim=1 actual_new_fleet_c4=1 exact_own_unclaimed_mail=1 pixel_virtual_coins=1000 one_fleet_doc_commit=1 no_ship_claim_or_other_asset=true"
    );
}
