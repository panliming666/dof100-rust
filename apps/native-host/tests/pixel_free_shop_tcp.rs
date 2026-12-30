//! A092 future actual native first free shop and fresh Version2 read-only.
//! Original #594 proved first placement but reopened Version3 after product;
//! the separate same-run Version2 source digest proof is required.
//! No source state import, extra product, visitor, reward, or generic route.
//! Held test-only; real native default refusal must be verified first.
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
    let name = NativeEncodedRoleName::from_decoded(profile, "像素店铺验").unwrap();
    assert_eq!(name.raw().len(), 10);
    assert!(name.decoded() == "像素店铺验");
    name
}

#[test]
fn native_pixel_free_shop_fixture_name_preflight() {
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
// Original same-run proof contains only private bounded packet digests.
// It never supplies character, inventory, progression or authorization.
fn source_receipt() -> Value {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let env = |k| std::env::var(k).expect("generated same-run source evidence");
    let root = PathBuf::from(env("RUNNER_TEMP"));
    let dir = PathBuf::from(env("A092_FREE_SOURCE_PRIVATE"));
    assert!(root.is_absolute() && root.canonicalize().unwrap() == root);
    assert!(
        dir.is_absolute()
            && dir.canonicalize().unwrap() == dir
            && dir.parent() == Some(root.as_path())
    );
    let suffix = dir
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .strip_prefix("pixel-free-product-source-")
        .unwrap();
    assert!(suffix.len() == 6 && suffix.bytes().all(|v| v.is_ascii_alphanumeric()));
    let dm = fs::symlink_metadata(&dir).unwrap();
    assert!(dm.file_type().is_dir() && dm.permissions().mode() & 0o7777 == 0o700);
    let path = dir.join("free-placement-receipt.json");
    let before = fs::symlink_metadata(&path).unwrap();
    assert!(
        before.file_type().is_file()
            && before.nlink() == 1
            && before.permissions().mode() & 0o7777 == 0o600
            && before.len() > 0
            && before.len() <= 8192
    );
    let file = fs::File::open(&path).unwrap();
    let opened = file.metadata().unwrap();
    assert!(
        opened.is_file()
            && opened.nlink() == 1
            && opened.ino() == before.ino()
            && opened.dev() == before.dev()
            && opened.len() == before.len()
            && opened.permissions().mode() & 0o7777 == 0o600
    );
    let mut raw = Vec::new();
    file.take(8193).read_to_end(&mut raw).unwrap();
    let sha = env("A092_FREE_SOURCE_RECEIPT_SHA256");
    assert!(
        generated_hex(&sha, 64)
            && raw.len() as u64 == before.len()
            && format!("{:x}", Sha256::digest(&raw)) == sha
    );
    let data: Value = serde_json::from_slice(&raw).unwrap();
    let head = env("RUST_COMMIT");
    assert!(
        generated_hex(&head, 40)
            && data["Schema"] == 1
            && data["SourceCommit"] == SOURCE
            && data["RustCommit"] == head
            && data["Day"] == day_now()
            && data["ActualOwnCases"] == 5
            && data["NoPhysicalImport"] == true
    );
    let cases = data["Cases"].as_array().unwrap();
    let phases = [
        "entry",
        "placement",
        "duplicate",
        "fresh-select",
        "fresh-ready",
    ];
    let expected: [&[(u8, u16, usize)]; 5] = [
        &[(0, 1940, 0x34ec), (1, 681, 45)],
        &[(0, 1940, 0x34ec), (1, 681, 45)],
        &[(1, 681, 47)],
        &[(0, 1940, 0x34ec)],
        &[],
    ];
    assert_eq!(cases.len(), 5);
    for (i, case) in cases.iter().enumerate() {
        assert_eq!(case["Phase"], phases[i]);
        let frames = case["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), expected[i].len());
        for (f, (kind, op, len)) in frames.iter().zip(expected[i]) {
            assert!(
                f["Kind"] == *kind
                    && f["Op"] == *op
                    && f["Length"] == *len
                    && f["Sha256"].as_str().is_some_and(|s| generated_hex(s, 64))
            );
        }
    }
    data
}
fn verify_source_phase(receipt: &Value, index: usize, frames: &[Vec<u8>]) {
    assert!(!frames.iter().any(|f| key(f, 0, 1941)));
    if index < 3 {
        assert!(
            !frames
                .iter()
                .any(|f| f[0] == 0 && matches!(opcode(f), 13 | 14 | 53 | 99))
        );
    }
    let actual:Vec<_>=frames.iter().filter(|f|key(f,0,1940)||key(f,1,681)).map(|f|{
        assert_eq!(f[15],0);
        json!({"Kind":f[0],"Op":opcode(f),"Length":f.len()-16,"Sha256":format!("{:x}",Sha256::digest(&f[16..]))})
    }).collect();
    assert!(receipt["Cases"][index]["Frames"] == json!(actual));
}
fn placed_panel(entered: &[u8]) -> Vec<u8> {
    // Independent expected original stage2 projection; source fixture's
    // digest is checked against actual native output, not replayed.
    assert_eq!(entered.len(), 0x34ec);
    let mut out = entered.to_vec();
    put_i32(&mut out, 0xc, 8);
    let at = 0x10 + 12 * 7;
    put_i32(&mut out, at, 20004);
    coord(&mut out, at + 4, 7);
    coord(&mut out, at + 6, 9);
    out[at + 8] = 1;
    put_i32(&mut out, 0xe20, 5);
    let hero = 0xe24 + 80 * 4;
    put_i32(&mut out, hero, 10007);
    put_i32(&mut out, hero + 4, 1);
    put_i32(&mut out, hero + 12, 156);
    put_i32(&mut out, hero + 32, 1000);
    out
}

#[test]
#[ignore = "future exact free-only original same-run receipt and prior actual native default refusal required"]
fn actual_native_own_pixel_free_placement_only() {
    let env = |key| std::env::var(key).expect("generated isolated fixture required");
    assert_eq!(env("SOURCE_COMMIT"), SOURCE);
    assert!(generated_hex(&env("RUST_COMMIT"), 40));
    let receipt = source_receipt();
    let day = day_now();
    assert_eq!(receipt["Day"], day);
    let database = env("A092_FREE_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a092_free_shop_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = env("RUST_AUTH_TEST_USER");
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let db_password = env("RUST_AUTH_TEST_PASSWORD");
    let owner = env("A092_FREE_NATIVE_OWNER");
    let password = env("A092_FREE_NATIVE_PASSWORD");
    let mac = env("A092_FREE_NATIVE_MAC");
    assert!(
        generated_hex(&db_password, 48) && generated_hex(&password, 48) && generated_hex(&mac, 12)
    );
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let private = PathBuf::from(env("A092_FREE_NATIVE_PRIVATE"));
    let root = PathBuf::from(env("RUNNER_TEMP"));
    let suffix = private
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|v| v.strip_prefix("pixel-free-shop-native-"))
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
                m.file_type().is_dir() && m.permissions().mode() & 0o777 == 0o700
            })
            && fs::canonicalize(&private).is_ok_and(|p| p == private)
    );
    assert_ne!(private, PathBuf::from(env("A092_FREE_SOURCE_PRIVATE")));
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
    assert!(selected.iter().chain(&ready).any(|f| key(f, 0, 23)
        && f[15] == 0
        && f.len() >= 23
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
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
    configure(&control, true);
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
    verify_source_phase(&receipt, 0, &entry);
    assert!(
        serde_json::from_str::<Value>(raw).unwrap()
            == with_owned_book(base.clone(), &owner, book.clone()).unwrap()
    );

    // Exact genuine current own first Version1 and visible source default.
    // Original source free shop at legal 7/9, one original instance.
    let request = [601i32, 1, 20004, 7, 9]
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect::<Vec<_>>();
    assert!(
        day_now() == day
            && entry_clock.elapsed() < Duration::from_secs(8)
            && retained == capture(&mut sql)
    );
    let build = client.exchange(681, &request);
    let expected_panel = placed_panel(&entered_panel);
    panel_exact(&build, Some(&expected_panel));
    let mut ack = vec![0; 45];
    ack[0] = 1;
    ack[1..1 + request.len()].copy_from_slice(&request);
    let reply = build.iter().filter(|f| key(f, 1, 681)).collect::<Vec<_>>();
    assert!(reply.len() == 1 && reply[0][15] == 0 && reply[0][16..] == ack);
    assert!(position(&build, 0, 1940) < position(&build, 1, 681));
    verify_source_phase(&receipt, 1, &build);
    let built = capture(&mut sql);
    assert!(
        retained.world == built.world
            && retained.roles == built.roles
            && retained.accounts == built.accounts
    );
    assert!(
        retained
            .documents
            .iter()
            .filter(|(k, _, _)| k != "auction-mailbox")
            .eq(built
                .documents
                .iter()
                .filter(|(k, _, _)| k != "auction-mailbox"))
    );
    book["Town601"]["Version"] = json!(2);
    book["Town601"]["Homes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"Id":20004,"X":7,"Y":9,"Level":1}));
    book["Pixel"]["Revision"] = json!(2);
    let (_, new_rev, raw) = doc(&built).expect("actual committed own free shop");
    assert_eq!(*new_rev, *revision + 1);
    assert!(
        serde_json::from_str::<Value>(raw).unwrap() == with_owned_book(base, &owner, book).unwrap()
    );
    let duplicate = client.exchange(681, &request);
    panel_exact(&duplicate, None);
    let mut deny = vec![0; 47];
    deny[1..3].copy_from_slice(&19u16.to_le_bytes());
    deny[3..3 + request.len()].copy_from_slice(&request);
    let reply = duplicate
        .iter()
        .filter(|f| key(f, 1, 681))
        .collect::<Vec<_>>();
    assert!(reply.len() == 1 && reply[0][15] == 0 && reply[0][16..] == deny);
    verify_source_phase(&receipt, 2, &duplicate);
    let elapsed_wall = SystemHostClock
        .unix_millis()
        .unwrap()
        .checked_sub(entry_wall)
        .unwrap();
    assert!(
        entry_clock.elapsed() < Duration::from_secs(8)
            && elapsed_wall < 8000
            && day_now() == day
            && built == capture(&mut sql)
    );
    client.exit();
    assert!(built == capture(&mut sql));
    // Genuine new current owner auth, C4 read-only placed Version2 display
    // and C1715 no duplicate. No product or second entry.
    let mut fresh = join();
    let selected = fresh.select();
    panel_exact(&selected, Some(&expected_panel));
    pixel_visibility(&selected);
    verify_source_phase(&receipt, 3, &selected);
    let ready = fresh.ready();
    panel_exact(&ready, None);
    verify_source_phase(&receipt, 4, &ready);
    assert!(built == capture(&mut sql) && day_now() == day);
    configure(&control, false);
    panel_exact(&fresh.ready(), None);
    assert!(built == capture(&mut sql));
    fresh.exit();
    assert!(built == capture(&mut sql));
    game.stop();
    assert!(built == capture(&mut sql) && day_now() == day);
    println!(
        "NATIVE_A092_FREE_PLACEMENT_ONLY_PASS actual_auth=2 entry_once=1 free_shop=1 duplicate_build_denied=1 own_doc_commits=2 fresh_version2_readonly=1 exact_source_digest=true no_product_visitor_asset_reward=true"
    );
}
