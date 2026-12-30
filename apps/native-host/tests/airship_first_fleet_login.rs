//! A103/A142 future actual native first own default fleet, source invariant only.
//! Requires separate generated original receipt; no source random state import.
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
#[path = "airship_first_fleet_source_receipt.rs"]
mod original_receipt;
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::Arc,
    time::Duration,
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
    fn select(&mut self) -> Vec<Vec<u8>> {
        let frames = self.exchange(4, &[0, 0]);
        assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
        frames
    }
}
fn fleet_panel(frames: &[Vec<u8>], visible: bool) -> Option<Vec<u8>> {
    // Full default panel only, never a section mutation, unrelated activity,
    // role reward, mail or bag activity. Ordinary C4 packets are preserved.
    assert!(!frames.iter().any(|f| f[0] == 0
        && matches!(
            op(f),
            2073..=2076 | 1340 | 1565 | 2055 | 2134 | 538 | 2110 | 2149 | 2163
        )));
    let found: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 2072)
        .collect();
    assert_eq!(found.len(), usize::from(visible));
    found.first().map(|f| match f[15] {
        0 => f[16..].to_vec(),
        1 => {
            let mut out = Vec::new();
            flate2::read::ZlibDecoder::new(&f[16..])
                .take(0x213a)
                .read_to_end(&mut out)
                .unwrap();
            assert_eq!(out.len(), 0x2139);
            out
        }
        _ => panic!("unsupported native fleet frame encoding"),
    })
}
fn no_activity_visibility_change(frames: &[Vec<u8>]) {
    assert!(!frames.iter().any(|f| f[0] == 0 && op(f) == 108));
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
            entry.enabled = enabled && entry.id == 2557;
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
    assert_eq!(next.enabled(2557), enabled);
    assert!(next.events.iter().all(|e| !e.enabled || e.id == 2557));
    assert!(next.events.iter().any(|e| e.id == 2403 && !e.enabled));
}

fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(profile, "飞空艇见证")
        .unwrap()
}
#[test]
fn actual_fixture_name_encoding() {
    let _ = fixture_name();
}
#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_first_fleet_login() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A103_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a103_native_")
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
    let owner = env("A103_NATIVE_OWNER");
    let password = env("A103_NATIVE_PASSWORD");
    let mac = env("A103_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A103_NATIVE_PRIVATE"));
    let root = PathBuf::from(env("RUNNER_TEMP"));
    let source_private = PathBuf::from(env("A103_SOURCE_PRIVATE"));
    let suffix = private
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|v| v.strip_prefix("airship-default-login-native-"))
        .unwrap();
    assert!(
        private.is_absolute()
            && root.is_absolute()
            && private.parent() == Some(root.as_path())
            && source_private != private
            && suffix.len() == 6
            && suffix.bytes().all(|b| b.is_ascii_alphanumeric())
    );
    assert!(
        std::fs::symlink_metadata(&root).is_ok_and(|m| m.file_type().is_dir())
            && root.canonicalize().is_ok_and(|p| p == root)
    );
    assert!(
        std::fs::symlink_metadata(&private).is_ok_and(|m| {
            use std::os::unix::fs::PermissionsExt;
            m.file_type().is_dir() && m.permissions().mode() & 0o777 == 0o700
        }) && private.canonicalize().is_ok_and(|p| p == private)
    );
    let day = dof100_native_host::journey::service_day(
        (SystemHostClock.unix_millis().unwrap() / 1000) as i64,
    )
    .unwrap();
    assert_eq!(
        std::env::var("SOURCE_COMMIT").unwrap(),
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let source =
        original_receipt::original_fleet_invariant(&source_private, &env("RUST_COMMIT"), day);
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
    assert_eq!(row.account_id, owner);
    assert_eq!(row.state().unwrap()["grow_type"], 1);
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
                SystemHostClock.unix_millis().unwrap(),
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
    let mut closed = join();
    let selection = closed.select();
    fleet_panel(&selection, false);
    let ready = closed.ready();
    fleet_panel(&ready, false);
    assert!(selection.iter().chain(&ready).any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
    exit(&mut closed);
    let baseline = capture(&mut sql);
    let globals: Value = serde_json::from_str(&baseline.world.1).unwrap();
    assert_eq!(globals["AdventureAccounts"][&owner]["LoginDay"], day);
    assert!(
        globals["AdventureAccounts"][&owner]["LoginDays"]
            .as_i64()
            .unwrap()
            >= 1
    );
    let old = baseline
        .docs
        .iter()
        .find(|(key, _, _)| key == "auction-mailbox");
    let mut expected:Value=old.map_or_else(
        || json!({"NextId":1,"Listings":[],"Bids":[],"History":[],"Mails":[],"GmDeliveries":{},
            "StoryCardDeliveries":[],"DevilHelperDeliveries":{},"Level100Deliveries":[],
            "BladeSongDeliveries":{},"AssaultGiftDays":{},"Festivals":{},"BotGoldPool":5000000000i64,
            "BotDailySpent":0,"BotDailyDate":"","BotListedCount":0,"BotBoughtCount":0}),
        |(_,_,raw)|serde_json::from_str(raw).unwrap(),
    );
    assert_eq!(expected["Festivals"], json!({}));
    configure(&control, true);
    assert!(baseline == capture(&mut sql));
    // Source #607 actually used factory default date anchor. Require actual
    // native operator config identical, not a test-provided market date.
    let activity = control.read().unwrap();
    let event = activity.events.iter().find(|e| e.id == 2557).unwrap();
    assert!(event.start_utc.is_none() && event.end_utc.is_none());
    let anchor = dof100_native_host::journey::service_day(0).unwrap();
    assert_eq!(source.anchor_day, anchor);
    let mut active = join();
    let first = fleet_panel(&active.select(), true).unwrap();
    original_receipt::compare_fixed_body(&first, &source, anchor);
    let committed = capture(&mut sql);
    assert!(
        committed.world == baseline.world
            && committed.accounts == baseline.accounts
            && committed.roles == baseline.roles
    );
    let doc = committed
        .docs
        .iter()
        .find(|(key, _, _)| key == "auction-mailbox")
        .unwrap();
    assert_eq!(doc.1, old.map_or(1, |(_, rev, _)| rev + 1));
    let actual: Value = serde_json::from_str(&doc.2).unwrap();
    let own = &actual["Festivals"][&owner];
    let mut default = dof100_native_host::festival::NativeFestivalCatalog::pinned()
        .unwrap()
        .normalize_account(None)
        .unwrap();
    let fleet = &own["Air2557"];
    let boxes = site_keys(&fleet["BoxSites"], 10);
    let treasures = site_keys(&fleet["TreasureSites"], 3);
    // Membership is independently extracted from the fixed original map
    // directory; neither the original randomized values nor positions are
    // included in the receipt or imported into this generated Rust record.
    check_sites_and_wire(&first, &boxes, &treasures);
    default["Air2557"]["Day"] = json!(day);
    default["Air2557"]["Version"] = json!(1);
    default["Air2557"]["BoxSites"] = json!(boxes);
    default["Air2557"]["TreasureSites"] = json!(treasures);
    default["Ship"]["Day"] = json!(day);
    default["Ship"]["Revision"] = json!(1);
    default["Ship"]["LastConnect"] = json!(day);
    default["Ship"]["Today"] = json!({"1":1,"7":1});
    expected["Festivals"][&owner] = default;
    assert_eq!(expected, actual);
    assert_eq!(
        committed
            .docs
            .iter()
            .filter(|(key, _, _)| key != "auction-mailbox")
            .collect::<Vec<_>>(),
        baseline
            .docs
            .iter()
            .filter(|(key, _, _)| key != "auction-mailbox")
            .collect::<Vec<_>>()
    );
    fleet_panel(&active.ready(), false);
    assert!(committed == capture(&mut sql));
    fleet_panel(&active.ready(), false);
    assert!(committed == capture(&mut sql));
    fleet_panel(&active.exchange(7, &[]), false);
    let repeated = fleet_panel(&active.select(), true).unwrap();
    assert_eq!(repeated, first);
    fleet_panel(&active.ready(), false);
    assert!(committed == capture(&mut sql));
    configure(&control, false);
    let frames = active.ready();
    fleet_panel(&frames, false);
    no_activity_visibility_change(&frames);
    configure(&control, true);
    let frames = active.ready();
    assert_eq!(fleet_panel(&frames, true).unwrap(), first);
    no_activity_visibility_change(&frames);
    fleet_panel(&active.ready(), false);
    assert!(committed == capture(&mut sql));
    exit(&mut active);
    assert!(committed == capture(&mut sql));
    let mut fresh = join();
    assert_eq!(fleet_panel(&fresh.select(), true).unwrap(), first);
    fleet_panel(&fresh.ready(), false);
    configure(&control, false);
    fleet_panel(&fresh.ready(), false);
    exit(&mut fresh);
    assert!(committed == capture(&mut sql));
    assert_eq!(
        day,
        dof100_native_host::journey::service_day(
            (SystemHostClock.unix_millis().unwrap() / 1000) as i64
        )
        .unwrap()
    );
    game.stop();
    println!(
        "NATIVE_A103_FIRST_FLEET_PASS real_auth=3 source_invariant_exact=4 actual_native_full_equal=4 gift_membership=10 treasure_membership=3 one_own_document_delta=1 same_day_no_redraw=true no_other_physical_or_claim_sail_trade_reward=true"
    );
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
