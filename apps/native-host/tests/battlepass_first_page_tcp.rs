//! A012 isolated original #728 first free battlepass page parity only.
//! Real ordinary fresh owner and actual closed/active C4 lifecycle.
//! No source import, C176x/paid/claim or new runtime authority.
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    activity_control::ActivityControl,
    auth::{AuthService, PendingLogins},
    auth_http::{HostClock, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    journey_schedule::JourneySchedule,
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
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
const SOURCE_ACTUAL_HEAD: &str = "5c576bdc6efadd3d760998fbe23695a88bd7ce3a";
const SOURCE_ACTUAL_RUN: &str = "52796302861";
const SOURCE_ACTUAL_JOB: &str = "163422177300";
fn generated_hex(s: &str, size: usize) -> bool {
    s.len() == size
        && s.as_bytes()
            .iter()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
}

fn fixture_name() -> NativeEncodedRoleName {
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let name = NativeEncodedRoleName::from_decoded(profile, "战令页面验").unwrap();
    assert_eq!(name.raw().len(), 10);
    assert!(name.decoded() == "战令页面验");
    name
}

#[test]
fn native_battlepass_first_page_fixture_name_preflight() {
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
fn day_now() -> i64 {
    ((SystemHostClock.unix_millis().unwrap() / 1000) as i64 + 7200) / 86400
}

fn configure(control: &ActivityControl, active: bool) {
    let before = control.read().unwrap();
    let next = before
        .events
        .iter()
        .cloned()
        .map(|mut event| {
            event.enabled = active && event.id == 2520;
            event
        })
        .collect::<Vec<_>>();
    let updated = control
        .update_validated(before.revision, active, &next, |candidate| {
            JourneySchedule::from_shared_json(
                &serde_json::to_string(candidate).map_err(std::io::Error::other)?,
            )
            .map(|_| ())
        })
        .unwrap();
    assert!(updated.revision == before.revision + 1 && updated.enabled(2520) == active);
    assert!(updated.events.iter().all(|e| !e.enabled || e.id == 2520));
    assert!(updated.events.iter().any(|e| e.id == 2403 && !e.enabled));
    for old in &before.events {
        let current = updated.events.iter().find(|e| e.id == old.id).unwrap();
        assert!(old.start_utc == current.start_utc && old.end_utc == current.end_utc);
    }
}

fn visibility(frames: &[Vec<u8>], active: bool, required: bool) {
    let notices = frames.iter().filter(|f| key(f, 0, 108)).collect::<Vec<_>>();
    assert!(!required || !notices.is_empty());
    let ids: &[u16] = if active {
        &[414, 462, 482, 2449, 2520]
    } else {
        &[414, 462, 482, 2449]
    };
    let end = 2 + ids.len() * 15;
    let mut expected = vec![0u8; end + 1 + if active { 50 } else { 0 }];
    expected[..2].copy_from_slice(&(ids.len() as u16).to_le_bytes());
    for (i, id) in ids.iter().enumerate() {
        expected[2 + 15 * i..4 + 15 * i].copy_from_slice(&id.to_le_bytes());
        expected[4 + 15 * i] = 1;
    }
    if active {
        expected[end] = 1;
        expected[end + 1..end + 3].copy_from_slice(&2520u16.to_le_bytes());
        expected[end + 3..end + 7].copy_from_slice(&i32::MAX.to_le_bytes());
    }
    for notice in notices {
        assert_eq!(notice[15], 1);
        let mut body = Vec::new();
        flate2::read::ZlibDecoder::new(&notice[16..])
            .take(512)
            .read_to_end(&mut body)
            .unwrap();
        assert!(body == expected);
    }
}
const FIRST_DAYS: [[u16; 6]; 7] = [
    [1, 2, 3, 4, 8, 16],
    [1, 2, 3, 5, 9, 17],
    [1, 2, 3, 6, 10, 18],
    [1, 2, 3, 7, 11, 19],
    [1, 2, 3, 5, 12, 20],
    [1, 2, 3, 6, 13, 21],
    [1, 2, 3, 5, 14, 11],
];
const FIRST_WEEK: [u16; 6] = [85, 32, 33, 35, 28, 78];
const SEASON: [u16; 32] = [
    86, 87, 49, 50, 79, 80, 47, 48, 76, 77, 51, 52, 53, 54, 55, 56, 57, 58, 83, 84, 61, 62, 67, 68,
    81, 82, 88, 71, 72, 73, 89, 74,
];
fn ids(day: i64) -> Vec<u16> {
    FIRST_DAYS[(day % 7) as usize]
        .into_iter()
        .chain(FIRST_WEEK)
        .chain(SEASON)
        .collect()
}
fn page(owner: &str, day: i64, rev: i64) -> Value {
    let rows = |ids: &[u16]| {
        ids.iter()
            .map(|id| json!({"Id":id,"Count":0,"Ready":false,"Claimed":false}))
            .collect::<Vec<_>>()
    };
    let ids = ids(day);
    let week = day - day % 7;
    json!({"AccountId":owner,"Revision":rev,"Level":1,"Experience":0,"Premium":false,"LuxuryPurchased":false,"Claimed":STANDARD.encode([0u8;28]),"WeeklyAnchor":week,"AnchorDay":week,"Day":day,"Week":week,"LastLoginDay":day,"LastClearCharacter":0,"LastClearEntry":0,"ReservedRaid":{},"Daily":rows(&ids[..6]),"Weekly":rows(&ids[6..12]),"Seasonal":rows(&ids[12..])})
}
fn panels(frames: &[Vec<u8>], active: bool, day: i64) {
    let relevant = frames
        .iter()
        .filter(|f| f[0] == 0 && matches!(opcode(f), 1850..=1852))
        .collect::<Vec<_>>();
    if !active {
        assert!(relevant.is_empty());
        return;
    }
    assert!(relevant.iter().map(|f| opcode(f)).eq([1850, 1851, 1852]));
    assert!(relevant.iter().all(|f| f[15] == 0));
    let mut info = [0u8; 21];
    info[4..8].copy_from_slice(&1u32.to_le_bytes());
    let mut rows = [0u8; 529];
    for (i, id) in ids(day).into_iter().enumerate() {
        rows[12 * i..12 * i + 2].copy_from_slice(&id.to_le_bytes());
    }
    assert!(
        relevant[0][16..] == info && relevant[1][16..] == rows && relevant[2][16..] == [0u8; 28]
    );
}
fn location(selected: &[Vec<u8>], ready: &[Vec<u8>], id: u16) {
    assert!(selected.iter().chain(ready).any(|f| key(f, 0, 23)
        && f[15] == 0
        && f.len() == 29
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == id
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
}

fn first_only(before: &Snapshot, after: &Snapshot, owner: &str, day: i64, rev: i64) {
    assert!(
        before.accounts == after.accounts
            && before.roles == after.roles
            && before.documents == after.documents
    );
    assert_eq!(after.world.0, before.world.0 + 1);
    let mut expected: Value = serde_json::from_str(&before.world.1).unwrap();
    let book = expected["BattlePass"].as_object_mut().unwrap();
    if rev == 1 {
        assert!(book.is_empty());
    } else {
        assert!(book.len() == 1 && book.get(owner) == Some(&page(owner, day, rev - 1)));
    }
    book.insert(owner.to_owned(), page(owner, day, rev));
    assert!(serde_json::from_str::<Value>(&after.world.1).unwrap() == expected);
}

#[test]
#[ignore = "future isolated own actual TCP only after #728 source proof; no imported state"]
fn actual_native_own_battlepass_first_page_prefix() {
    let env = |key| std::env::var(key).expect("generated isolated fixture required");
    assert_eq!(env("SOURCE_COMMIT"), SOURCE);
    assert!(
        env("A012_SOURCE_ACTUAL_HEAD") == SOURCE_ACTUAL_HEAD
            && env("A012_SOURCE_ACTUAL_RUN") == SOURCE_ACTUAL_RUN
            && env("A012_SOURCE_ACTUAL_JOB") == SOURCE_ACTUAL_JOB
    );
    assert!(generated_hex(&env("RUST_COMMIT"), 40));
    let day = day_now();
    let database = env("A012_BATTLEPASS_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a012_battlepass_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = env("RUST_AUTH_TEST_USER");
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let db_password = env("RUST_AUTH_TEST_PASSWORD");
    let owner = env("A012_BATTLEPASS_OWNER");
    let password = env("A012_BATTLEPASS_PASSWORD");
    let mac = env("A012_BATTLEPASS_MAC");
    assert!(
        generated_hex(&db_password, 48) && generated_hex(&password, 48) && generated_hex(&mac, 12)
    );
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let private = PathBuf::from(env("A012_BATTLEPASS_PRIVATE"));
    let root = PathBuf::from(env("RUNNER_TEMP"));
    let suffix = private
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|v| v.strip_prefix("battlepass-first-page-native-"))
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

    assert!(day > 0);
    println!("NATIVE_A012_BATTLEPASS_STAGE:closed-auth");
    let mut client = join();
    let selected = client.select();
    visibility(&selected, false, true);
    panels(&selected, false, day);
    let before_ready = capture(&mut sql);
    let ready = client.ready();
    visibility(&ready, false, false);
    panels(&ready, false, day);
    location(&selected, &ready, row.id);
    let baseline = capture(&mut sql);
    assert!(before_ready == baseline && baseline.accounts.len() == 1 && baseline.roles.len() == 1);
    let physical: CharacterRecord = serde_json::from_str(&baseline.roles[0]).unwrap();
    assert!(
        (
            physical.id,
            physical.account_id.as_str(),
            physical.slot,
            physical.level,
            physical.job
        ) == (row.id, owner.as_str(), 0, 1, 2)
    );
    assert_eq!(physical.state().unwrap()["grow_type"], 1);
    assert!(serde_json::from_str::<Value>(&baseline.world.1).unwrap()["BattlePass"] == json!({}));
    client.exit();
    assert!(baseline == capture(&mut sql));
    drop(client);

    configure(&control, true);
    assert!(baseline == capture(&mut sql));
    let started = Instant::now();
    println!("NATIVE_A012_BATTLEPASS_STAGE:active-first-auth");
    let mut first = join();
    assert!(baseline == capture(&mut sql));
    let selected = first.select();
    visibility(&selected, true, true);
    panels(&selected, true, day);
    let retained = capture(&mut sql);
    first_only(&baseline, &retained, &owner, day, 1);
    let ready = first.ready();
    visibility(&ready, true, false);
    panels(&ready, false, day);
    location(&selected, &ready, row.id);
    assert!(retained == capture(&mut sql));
    first.exit();
    assert!(retained == capture(&mut sql));
    drop(first);

    let final_image = retained;

    configure(&control, false);
    assert!(final_image == capture(&mut sql));
    println!("NATIVE_A012_BATTLEPASS_STAGE:fresh-closed-auth");
    let mut closed = join();
    assert!(final_image == capture(&mut sql));
    let selected = closed.select();
    visibility(&selected, false, true);
    panels(&selected, false, day);
    assert!(final_image == capture(&mut sql));
    let ready = closed.ready();
    visibility(&ready, false, false);
    panels(&ready, false, day);
    location(&selected, &ready, row.id);
    assert!(final_image == capture(&mut sql));
    closed.exit();
    assert!(final_image == capture(&mut sql));
    drop(closed);
    game.stop();
    assert!(
        final_image == capture(&mut sql)
            && day_now() == day
            && started.elapsed() < Duration::from_secs(45)
    );
    println!(
        "NATIVE_A012_BATTLEPASS_FIRST_PAGE_PREFIX_PASS original_source_run=52796302861 actual_auth=3 closed_page_zero=2 actual_first_page=1 exact_pass21_missions529_claim28=1 all_44_rows_zero=1 fresh_closed_retained=1 own_pass_commits=1 no_paid_no_claim_no_assets=true"
    );
}
