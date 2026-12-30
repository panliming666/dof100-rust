//! A100 actual isolated owned Pixel decoration comparison with original #609
//! source actual run52703950432; no source state import, currency seed or runtime
//! registration. Requires genuine existing A091 current owner entry first.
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
const BASELINE: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
fn put_i32(out: &mut [u8], at: usize, value: i32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn coord(out: &mut [u8], at: usize, value: i16) {
    out[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn panel(town: &Value, entered: bool, spent: bool) -> Vec<u8> {
    let mut out = vec![0; 0x34ec];
    out[0] = 1;
    put_i32(&mut out, 8, if spent { 0 } else { 500 });
    let homes = town["Homes"]
        .as_array()
        .expect("fixed canonical initial homes");
    assert!(matches!(homes.len(), 7 | 8));
    put_i32(&mut out, 0xc, homes.len() as i32);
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
    let name = NativeEncodedRoleName::from_decoded(profile, "像素访客验").unwrap();
    assert_eq!(name.raw().len(), 10);
    assert!(name.decoded() == "像素访客验");
    name
}

#[test]
fn native_pixel_decoration_fixture_name_preflight() {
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
#[test]
#[ignore = "future generated isolated native own decoration comparison only"]
fn actual_native_own_pixel_decoration_place_remove() {
    run_decoration_case(false);
}

#[test]
#[ignore = "future independently generated native interrupted own decoration comparison"]
fn actual_native_own_pixel_decoration_interrupted_remove() {
    run_decoration_case(true);
}

fn run_decoration_case(interrupted: bool) {
    let env = |key| std::env::var(key).expect("generated isolated fixture required");
    assert_eq!(env("SOURCE_COMMIT"), SOURCE);
    assert!(generated_hex(&env("RUST_COMMIT"), 40));
    let day = day_now();
    let database = env(if interrupted {
        "A100_RECOVERY_DATABASE"
    } else {
        "A100_LIVE_DATABASE"
    });
    assert!(
        database
            .strip_prefix(if interrupted {
                "dnf100_a100_recovery_"
            } else {
                "dnf100_a100_live_"
            })
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = env("RUST_AUTH_TEST_USER");
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let db_password = env("RUST_AUTH_TEST_PASSWORD");
    let owner = env(if interrupted {
        "A100_RECOVERY_OWNER"
    } else {
        "A100_LIVE_OWNER"
    });
    let password = env(if interrupted {
        "A100_RECOVERY_PASSWORD"
    } else {
        "A100_LIVE_PASSWORD"
    });
    let mac = env(if interrupted {
        "A100_RECOVERY_MAC"
    } else {
        "A100_LIVE_MAC"
    });
    assert!(
        generated_hex(&db_password, 48) && generated_hex(&password, 48) && generated_hex(&mac, 12)
    );
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let private = PathBuf::from(env(if interrupted {
        "A100_RECOVERY_PRIVATE"
    } else {
        "A100_LIVE_PRIVATE"
    }));
    let root = PathBuf::from(env("RUNNER_TEMP"));
    let suffix = private
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|v| {
            v.strip_prefix(if interrupted {
                "pixel-decoration-recovery-"
            } else {
                "pixel-decoration-native-"
            })
        })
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
    panel_exact(&client.select(), None);
    let before_ready = capture(&mut sql);
    panel_exact(&client.ready(), None);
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
    panel_exact(&shown, Some(&panel(&book["Town601"], false, false)));
    pixel_visibility(&shown);
    assert!(
        position(&shown, 1, 1715) < position(&shown, 0, 108)
            && position(&shown, 0, 108) < position(&shown, 0, 1940)
    );
    assert!(baseline == capture(&mut sql));

    let request = [601i32, 14, 1]
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect::<Vec<_>>();
    let entry_monotonic = Instant::now();
    let entry_wall = SystemHostClock.unix_millis().unwrap();
    let before_visitor_due = || {
        assert!(entry_monotonic.elapsed() < Duration::from_secs(8));
        assert!(
            SystemHostClock
                .unix_millis()
                .unwrap()
                .checked_sub(entry_wall)
                .is_some_and(|ms| ms < 8000)
        );
        assert_eq!(day_now(), day);
    };
    let entry = client.exchange(681, &request);
    let entered_panel = panel(&book["Town601"], true, false);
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
        serde_json::from_str::<Value>(raw).unwrap()
            == with_owned_book(base.clone(), &owner, book.clone()).unwrap()
    );

    assert_eq!(book["Pixel"]["PixelCoins"], 500);
    assert_eq!(book["Town601"]["Homes"].as_array().unwrap().len(), 7);
    assert_eq!(book["Town601"]["Bag"], json!({"10":10}));
    let action = |fields: &[i32]| {
        std::iter::once(601i32)
            .chain(fields.iter().copied())
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>()
    };
    let ack_exact = |frames: &[Vec<u8>], body: &[u8], ok: bool| {
        let mut ack = vec![0; if ok { 45 } else { 47 }];
        ack[0] = u8::from(ok);
        let offset = if ok { 1 } else { 3 };
        if !ok {
            ack[1..3].copy_from_slice(&19u16.to_le_bytes());
        }
        ack[offset..offset + body.len()].copy_from_slice(body);
        let replies = frames.iter().filter(|f| key(f, 1, 681)).collect::<Vec<_>>();
        assert!(replies.len() == 1 && replies[0][15] == 0 && replies[0][16..] == ack);
        assert!(!frames.iter().any(|f| key(f, 0, 14) || key(f, 0, 99)));
    };
    let exact_change = |before: &Snapshot, after: &Snapshot, expected: &Value| {
        assert!(
            before.world == after.world
                && before.accounts == after.accounts
                && before.roles == after.roles
        );
        assert!(
            before
                .documents
                .iter()
                .filter(|(k, _, _)| k != "auction-mailbox")
                .eq(after
                    .documents
                    .iter()
                    .filter(|(k, _, _)| k != "auction-mailbox"))
        );
        let (_, old_rev, _) = doc(before).expect("actual own prior document");
        let (_, new_rev, raw) = doc(after).expect("actual own saved document");
        assert_eq!(*new_rev, *old_rev + 1);
        assert!(
            serde_json::from_str::<Value>(raw).unwrap()
                == with_owned_book(base.clone(), &owner, expected.clone()).unwrap()
        );
    };
    let mut placed = book.clone();
    placed["Town601"]["Version"] = json!(2);
    placed["Town601"]["Homes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"Id":23100,"X":7,"Y":9,"Level":1}));
    placed["Pixel"]["PixelCoins"] = json!(0);
    let place = action(&[1, 23100, 7, 9]);
    println!("NATIVE_A100_DECORATION_STAGE:actual-paid-decoration");
    assert!(retained == capture(&mut sql) && day_now() == day);
    before_visitor_due();
    let frames = client.exchange(681, &place);
    before_visitor_due();
    ack_exact(&frames, &place, true);
    panel_exact(&frames, Some(&panel(&placed["Town601"], true, true)));
    assert!(position(&frames, 0, 1940) < position(&frames, 1, 681));
    let placed_physical = capture(&mut sql);
    exact_change(&retained, &placed_physical, &placed);
    let check_action_clock = |live: bool| {
        if live {
            before_visitor_due();
        } else {
            assert_eq!(day_now(), day);
        }
    };
    let deny = |client: &mut Client, sql: &mut Conn, body: &[u8], prior: &Snapshot, live: bool| {
        assert!(*prior == capture(sql) && day_now() == day);
        check_action_clock(live);
        let frames = client.exchange(681, body);
        check_action_clock(live);
        ack_exact(&frames, body, false);
        panel_exact(&frames, None);
        assert!(*prior == capture(sql));
    };
    println!("NATIVE_A100_DECORATION_STAGE:duplicate-place-denied");
    deny(&mut client, &mut sql, &place, &placed_physical, true);
    println!("NATIVE_A100_DECORATION_STAGE:wrong-coordinate-remove-denied");
    deny(
        &mut client,
        &mut sql,
        &action(&[3, 23100, 20016, 8, 9]),
        &placed_physical,
        true,
    );
    if interrupted {
        println!("NATIVE_A100_DECORATION_STAGE:placed-recovery-exit");
        client.exit();
        assert!(placed_physical == capture(&mut sql) && day_now() == day);
        println!("NATIVE_A100_DECORATION_STAGE:placed-recovery-entry");
        let mut resumed = join();
        let selected = resumed.select();
        pixel_visibility(&selected);
        let ready = resumed.ready();
        let displayed = panel(&placed["Town601"], true, true);
        let panels = selected
            .iter()
            .chain(&ready)
            .filter(|f| key(f, 0, 1940))
            .collect::<Vec<_>>();
        assert!(!panels.is_empty() && panels.iter().all(|f| f[15] == 0 && f[16..] == displayed));
        assert!(!selected.iter().chain(&ready).any(|f| key(f, 0, 1941)));
        assert!(placed_physical == capture(&mut sql) && day_now() == day);
        client = resumed;
    }
    let mut removed = placed.clone();
    removed["Town601"]["Version"] = json!(3);
    removed["Town601"]["Homes"]
        .as_array_mut()
        .unwrap()
        .remove(7);
    let remove = action(&[3, 23100, 20016, 7, 9]);
    println!("NATIVE_A100_DECORATION_STAGE:actual-remove-no-refund");
    check_action_clock(!interrupted);
    let frames = client.exchange(681, &remove);
    check_action_clock(!interrupted);
    ack_exact(&frames, &remove, true);
    let final_panel = panel(&removed["Town601"], true, true);
    panel_exact(&frames, Some(&final_panel));
    assert!(position(&frames, 0, 1940) < position(&frames, 1, 681));
    let final_state = capture(&mut sql);
    exact_change(&placed_physical, &final_state, &removed);
    println!("NATIVE_A100_DECORATION_STAGE:duplicate-remove-denied");
    deny(&mut client, &mut sql, &remove, &final_state, !interrupted);
    client.exit();
    assert!(final_state == capture(&mut sql));
    println!("NATIVE_A100_DECORATION_STAGE:fresh-retained");
    let mut fresh = join();
    let selection = fresh.select();
    pixel_visibility(&selection);
    panel_exact(&selection, Some(&final_panel));
    panel_exact(&fresh.ready(), None);
    assert!(final_state == capture(&mut sql) && day_now() == day);
    configure(&control, false);
    panel_exact(&fresh.ready(), None);
    assert!(final_state == capture(&mut sql));
    fresh.exit();
    assert!(final_state == capture(&mut sql));
    game.stop();
    if interrupted {
        println!(
            "NATIVE_A100_DECORATION_INTERRUPTED_PASS actual_auth=3 original_entry=1 actual_owned_balance=500 legal_place=1 source_cost=500 placed_relogin_zero=1 duplicate_place_denied=1 wrong_remove_denied=1 actual_fresh_remove=1 refund=0 duplicate_remove_denied=1 exact_own_doc_commits=3 fresh_retained=1 no_extra_asset_mail_reward=1"
        );
    } else {
        println!(
            "NATIVE_A100_DECORATION_PASS actual_auth=2 original_entry=1 actual_owned_balance=500 legal_place=1 source_cost=500 duplicate_place_denied=1 wrong_remove_denied=1 actual_remove=1 refund=0 duplicate_remove_denied=1 exact_own_doc_commits=3 fresh_retained=1 no_extra_asset_mail_reward=1"
        );
    }
}
