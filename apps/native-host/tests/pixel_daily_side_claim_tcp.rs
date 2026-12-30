//! A144 fixed original daily-side first owned claim, detached test only.
//! Prior original #666 independent actual positive/refusal source proof.
//! Uses genuine native A091 entry; no source state import, no C95, no
//! player bag/wallet/other reward, no runtime registration.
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
use std::{
    fs,
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};
const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
const SOURCE_ACTUAL_HEAD: &str = "737efaff2cd1977c4bc84d42e896f5100072ecfd";
const SOURCE_ACTUAL_RUN: &str = "52749090252";
const SOURCE_ACTUAL_JOB: &str = "163261209940";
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
fn native_pixel_daily_side_claim_fixture_name_preflight() {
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
fn configure(control: &ActivityControl, enabled: bool) {
    let before = control.read().unwrap();
    let next = before
        .events
        .iter()
        .cloned()
        .map(|mut event| {
            event.enabled = enabled && event.id == 601;
            event
        })
        .collect::<Vec<_>>();
    let updated = control
        .update_validated(before.revision, enabled, &next, |candidate| {
            JourneySchedule::from_shared_json(
                &serde_json::to_string(candidate).map_err(std::io::Error::other)?,
            )
            .map(|_| ())
        })
        .unwrap();
    assert!(updated.revision == before.revision + 1 && updated.enabled(601) == enabled);
    assert!(updated.events.iter().all(|e| !e.enabled || e.id == 601));
    assert!(updated.events.iter().any(|e| e.id == 2403 && !e.enabled));
    let pixel = updated.events.iter().find(|e| e.id == 601).unwrap();
    assert!(pixel.start_utc.is_none() && pixel.end_utc.is_none());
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
            .any(|f| f[0] == 0 && matches!(opcode(f), 13 | 14 | 53 | 108 | 1941))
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
fn deny_claim(
    client: &mut Client,
    sql: &mut Conn,
    retained: &Snapshot,
    day: i32,
    active_panel: Option<&[u8]>,
) {
    assert!(day_now() == day && &capture(sql) == retained);
    let mut expected = vec![(1, 680, vec![0, 19, 0, 0x59, 2, 0, 0])];
    let reason = if let Some(panel) = active_panel {
        expected.push((0, 1940, panel.to_vec()));
        "像素勇士大创造 · 请核对进度与已领标记，达标未领时可重试。"
    } else {
        "像素勇士大创造 · 活动未开启。"
    };
    expected.extend([(0, 488, feedback(reason, 2)), (0, 488, feedback(reason, 3))]);
    assert!(relevant(&client.exchange(680, &daily_request())) == expected);
    assert!(day_now() == day && &capture(sql) == retained);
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

#[test]
#[ignore = "future isolated native current owner after independently actual source #666"]
fn actual_native_own_pixel_daily_side_claim() {
    let env = |key| std::env::var(key).expect("generated isolated fixture required");
    assert!(
        env("SOURCE_COMMIT") == SOURCE
            && env("A144_SOURCE_ACTUAL_HEAD") == SOURCE_ACTUAL_HEAD
            && env("A144_SOURCE_ACTUAL_RUN") == SOURCE_ACTUAL_RUN
            && env("A144_SOURCE_ACTUAL_JOB") == SOURCE_ACTUAL_JOB
    );
    assert!(generated_hex(&env("RUST_COMMIT"), 40));
    let day = day_now();
    let database = env("A144_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a144_side_claim_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = env("RUST_AUTH_TEST_USER");
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let db_password = env("RUST_AUTH_TEST_PASSWORD");
    let owner = env("A144_NATIVE_OWNER");
    let password = env("A144_NATIVE_PASSWORD");
    let mac = env("A144_NATIVE_MAC");
    assert!(
        generated_hex(&db_password, 48) && generated_hex(&password, 48) && generated_hex(&mac, 12)
    );
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let private = PathBuf::from(env("A144_NATIVE_PRIVATE"));
    let root = PathBuf::from(env("RUNNER_TEMP"));
    let suffix = private
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|v| v.strip_prefix("pixel-daily-side-claim-native-"))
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
    let activity_file = private.join("native-activities.json");
    assert!(!activity_file.exists());
    let control = ActivityControl::new(&activity_file);
    configure(&control, false);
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
    deny_claim(&mut client, &mut sql, &baseline, day, None);
    configure(&control, true);
    let shown = client.ready();
    panel_exact(&shown, Some(&panel(&book["Town601"], false)));
    pixel_visibility(&shown);
    assert!(
        position(&shown, 1, 1715) < position(&shown, 0, 108)
            && position(&shown, 0, 108) < position(&shown, 0, 1940)
    );
    assert!(baseline == capture(&mut sql));
    let default_panel = panel(&book["Town601"], false);
    deny_claim(&mut client, &mut sql, &baseline, day, Some(&default_panel));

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
    deny_claim(&mut client, &mut sql, &claimed, day, Some(&claimed_view));
    real_before_visitor(day, entry_clock, entry_wall);
    configure(&control, false);
    panel_exact(&client.ready(), None);
    assert!(claimed == capture(&mut sql));
    deny_claim(&mut client, &mut sql, &claimed, day, None);
    client.exit();
    assert!(claimed == capture(&mut sql));

    // Actual independent same-day reauth/closed ready, no seeded state.
    let mut fresh = join();
    let selected = fresh.select();
    let ready = fresh.ready();
    own_location(&selected, &ready, &row);
    panel_exact(&selected, None);
    panel_exact(&ready, None);
    assert!(claimed == capture(&mut sql));
    deny_claim(&mut fresh, &mut sql, &claimed, day, None);
    let reopen_clock = Instant::now();
    let reopen_wall = SystemHostClock.unix_millis().unwrap();
    configure(&control, true);
    let reopened = fresh.ready();
    pixel_visibility(&reopened);
    panel_exact(&reopened, Some(&claimed_view));
    assert!(claimed == capture(&mut sql));
    deny_claim(&mut fresh, &mut sql, &claimed, day, Some(&claimed_view));
    real_before_visitor(day, reopen_clock, reopen_wall);
    configure(&control, false);
    fresh.exit();
    assert!(claimed == capture(&mut sql) && day_now() == day);
    game.stop();
    assert!(claimed == capture(&mut sql));
    println!(
        "NATIVE_A144_PIXEL_DAILY_SIDE_CLAIM_PASS original_source_run=52749090252 actual_auth=2 actual_entry=1 daily_claim=1 exact_own_unclaimed_mail=1 source_virtual_coin_delta=500 duplicate_or_unqualified_denial=6 exact_no_extra_physical=true no_attachment_collection=true"
    );
}
