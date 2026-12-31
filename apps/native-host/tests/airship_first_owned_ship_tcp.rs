//! A105 actual original first new owned ship after ordinary combat: fixture only.
//! Real owner fleet/formation/departure then source enemy108 movement and battle.
//! Test-only; no source-state import, seeded assets, RNG override or registration.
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
    dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(profile, "飞艇战斗证")
        .unwrap()
}
#[test]
fn native_a105_owned_ship_fixture_name_preflight() {
    let name = fixture_name();
    assert_eq!(name.raw().len(), 10);
    assert_eq!(name.decoded(), "飞艇战斗证");
}
#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_first_paid_airship_ship() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A105_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a105_native_")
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
    let owner = env("A105_NATIVE_OWNER");
    let password = env("A105_NATIVE_PASSWORD");
    let mac = env("A105_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A105_NATIVE_PRIVATE"));
    let root = PathBuf::from(env("RUNNER_TEMP"));
    let suffix = private
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|v| v.strip_prefix("airship-owned-ship-native-"))
        .unwrap();
    assert!(
        private.is_absolute()
            && root.is_absolute()
            && private.parent() == Some(root.as_path())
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
    assert!(generated_hex(&env("RUST_COMMIT"), 40));
    assert_eq!(
        env("A105_SOURCE_ACTUAL_HEAD"),
        "6de4a5bc1561db494e380b1d5aeae7bcf7244921"
    );
    assert_eq!(env("A105_SOURCE_ACTUAL_RUN"), "52908358815");
    assert_eq!(env("A105_SOURCE_ACTUAL_JOB"), "163799534891");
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
    eprintln!("A105_STAGE:closed-prior");
    let mut closed = join();
    let selection = closed.select();
    fleet_panel(&selection, false);
    let ready = closed.ready();
    fleet_panel(&ready, false);
    own_location(&selection, &ready, row.id);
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
    eprintln!("A105_STAGE:first-fleet");
    let mut active = join();
    let active_select = active.select();
    let first = fleet_panel(&active_select, true).unwrap();
    // Actual #607 masked only independent random site coordinates and
    // market index. Check current own native site membership separately.
    check_first_source_invariant(&first, day, anchor);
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
    assert!(expected == actual);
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
    let ready = active.ready();
    fleet_panel(&ready, false);
    own_location(&active_select, &ready, row.id);
    assert!(committed == capture(&mut sql));
    // Exactly one actual valid own ship. Repeating the same valid
    // configuration would legitimately spend a second source allowance.
    let fleet = &actual["Festivals"][&owner]["Air2557"];
    assert_eq!(fleet["Version"], 1);
    assert_eq!(fleet["Ships"].as_array().unwrap().len(), 1);
    assert_eq!(fleet["Ships"][0]["Number"], 1);
    assert_eq!(fleet["Ships"][0]["Model"], 205);
    assert_eq!(fleet["Ships"][0]["Level"], 1);
    assert_eq!(fleet["Using"], json!([]));
    assert_eq!(fleet["Formations"], 2);
    assert_eq!(wire_i32(&first, 4), 1);
    assert_eq!(wire_i32(&first, 0x28), 2);
    assert_eq!(wire_i32(&first, 0x44), -1);
    assert_eq!(wire_i32(&first, 0x58), 205);
    assert!(committed == capture(&mut sql));
    eprintln!("A105_STAGE:formation");
    let frames = active.exchange(681, &formation([0, -1, -1, -1, -1]));
    formation_ack(&frames, true);
    let mut arranged_panel = first.clone();
    for (offset, value) in [
        (0x28, 1),
        (0x30, 13),
        (0x38, 13),
        (0x3c, 50),
        (0x40, 3),
        (0x44, 0),
    ] {
        arranged_panel[offset..offset + 4].copy_from_slice(&i32::to_le_bytes(value));
    }
    arranged_panel[0x60] = 1;
    let deck = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 2073)
        .collect::<Vec<_>>();
    assert_eq!(deck.len(), 1);
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 2072 | 2074..=2076))
    );
    assert_eq!(frame_body(deck[0], 0xd0), arranged_panel[..0xd0]);
    assert!(position(&frames, 0, 2073) < position(&frames, 1, 681));
    let arranged = capture(&mut sql);
    assert!(
        arranged.world == committed.world
            && arranged.accounts == committed.accounts
            && arranged.roles == committed.roles
    );
    assert!(
        arranged
            .docs
            .iter()
            .filter(|(key, _, _)| key != "auction-mailbox")
            .eq(committed
                .docs
                .iter()
                .filter(|(key, _, _)| key != "auction-mailbox"))
    );
    let arranged_doc = arranged
        .docs
        .iter()
        .find(|(key, _, _)| key == "auction-mailbox")
        .unwrap();
    assert_eq!(arranged_doc.1, doc.1 + 1);
    let mut after = actual.clone();
    let fleet = &mut after["Festivals"][&owner]["Air2557"];
    fleet["Version"] = json!(2);
    fleet["Using"] = json!([1]);
    fleet["Formations"] = json!(1);
    fleet["Endurance"] = json!(13);
    assert!(serde_json::from_str::<Value>(&arranged_doc.2).unwrap() == after);
    assert_eq!(actual_day(), day);
    fleet_panel(&active.ready(), false);
    assert!(arranged == capture(&mut sql));
    // Exact actual own starter205 arranged source scope from the
    // independently generated first fleet and true A104 formation.
    assert_eq!(wire_i32(&arranged_panel, 4), 1);
    assert_eq!(wire_i32(&arranged_panel, 8), 301);
    assert_eq!(wire_i32(&arranged_panel, 0x2c), 1000);
    assert_eq!(wire_i32(&arranged_panel, 0x30), 13);
    assert_eq!(wire_i32(&arranged_panel, 0x38), 13);
    assert_eq!(wire_i32(&arranged_panel, 0x40), 3);
    assert_eq!(wire_i32(&arranged_panel, 0xd0), 0);
    let own = &after["Festivals"][&owner];
    let fleet = &own["Air2557"];
    assert_eq!(fleet["Port"], 301);
    assert_eq!(fleet["Home"], 301);
    assert_eq!(fleet["Map"], 19);
    assert_eq!(fleet["Destination"], 0);
    assert_eq!(fleet["ArriveAt"], 0);
    assert_eq!(fleet["Visited"], json!([301]));
    assert_eq!(fleet["Silver"], 1000);
    assert_eq!(fleet["Endurance"], 13);
    assert_eq!(fleet["Cargo"], json!({}));
    assert_eq!(fleet["Purchases"], json!({}));
    assert_eq!(fleet["Treasures"], json!([]));
    assert_eq!(own["Ship"]["Total"], json!({}));

    // Actual fixed source region19 and source enemy108 at cell501 (11,14).
    // No destination, another region, auto-route or source-state import.
    const SPAWN: i32 = 328;
    const ENEMY_CELL: i32 = 501;
    const ENEMY: i32 = 108;
    const REGION_COLUMN: i32 = 4;
    const REGION_ROW: i32 = 3;
    assert_eq!(fleet["Cell"], SPAWN);
    assert_eq!(REGION_COORDS[18], (REGION_ROW, REGION_COLUMN));
    assert_eq!(wire_i32(&arranged_panel, 0), (day - anchor).rem_euclid(49));

    eprintln!("A105_STAGE:departure");
    let frames = active.exchange(681, &navigation_request(13, &[]));
    let mut departed_panel = arranged_panel.clone();
    put_i32(&mut departed_panel, 4, 0);
    put_i32(&mut departed_panel, 0x10, REGION_COLUMN);
    put_i32(&mut departed_panel, 0x14, REGION_ROW);
    put_i32(&mut departed_panel, 0x18, SPAWN % 35);
    put_i32(&mut departed_panel, 0x1c, SPAWN / 35);
    expect_navigation_frames(&frames, 13, 2072, &departed_panel, &[]);
    let departed = capture(&mut sql);
    let mut departed_doc = after.clone();
    let fleet = &mut departed_doc["Festivals"][&owner]["Air2557"];
    fleet["Version"] = json!(3);
    fleet["Port"] = json!(0);
    fleet["Cell"] = json!(SPAWN);
    assert_one_commit(&arranged, &departed, &departed_doc);
    assert!(actual_day() == day);

    // Genuine original same-region ordinary move: no new port discovery,
    // no fatigue/coin/mission progress or other map/route, and exactly
    // one cell change even though destination remains unset.
    eprintln!("A105_STAGE:same-region-enemy-cell");
    let frames = active.exchange(
        681,
        &navigation_request(21, &[ENEMY_CELL % 35, ENEMY_CELL / 35]),
    );
    let mut moved_panel = departed_panel.clone();
    put_i32(&mut moved_panel, 0x18, ENEMY_CELL % 35);
    put_i32(&mut moved_panel, 0x1c, ENEMY_CELL / 35);
    let cargo = [&moved_panel[..0x44], &moved_panel[0xd0..0x4d0]].concat();
    expect_navigation_frames(&frames, 21, 2075, &cargo, &[]);
    let moved = capture(&mut sql);
    let mut moved_doc = departed_doc.clone();
    let fleet = &mut moved_doc["Festivals"][&owner]["Air2557"];
    fleet["Version"] = json!(4);
    fleet["Cell"] = json!(ENEMY_CELL);
    assert_one_commit(&departed, &moved, &moved_doc);
    assert!(actual_day() == day);

    // Exact actual source first battle at the just reached fixed enemy cell.
    // Source table rate1000 for actual starter power50 vs enemy40. Fixture
    // never sets RNG or repeats a positive battle on failure.
    assert!(moved_doc["Festivals"][&owner]["Air2557"]["Collected"] == json!([]));
    assert!(moved_doc["Festivals"][&owner]["Ship"]["Revision"] == 1);
    assert!(moved_doc["Festivals"][&owner]["Ship"]["Total"] == json!({}));
    eprintln!("A105_STAGE:first-ordinary-battle");
    let battle_request = navigation_request(9, &[ENEMY, ENEMY_CELL % 35, ENEMY_CELL / 35]);
    let frames = active.exchange(681, &battle_request);
    let mut won_doc = moved_doc.clone();
    let fleet = &mut won_doc["Festivals"][&owner]["Air2557"];
    fleet["Version"] = json!(5);
    fleet["Endurance"] = json!(10);
    fleet["Silver"] = json!(1250);
    fleet["Collected"] = json!([19501]);
    let side = &mut won_doc["Festivals"][&owner]["Ship"];
    side["Revision"] = json!(4);
    side["EnduranceDay"] = json!(day);
    for id in [2, 3, 4] {
        side["Today"][id.to_string()] = json!(3);
    }
    for id in [8, 13, 14, 15, 16, 23, 24] {
        side["Total"][id.to_string()] = json!(1);
    }
    let mut won_panel = moved_panel.clone();
    put_i32(&mut won_panel, 0x2c, 1250);
    put_i32(&mut won_panel, 0x38, 10);
    for id in [2, 3, 4] {
        put_i32(&mut won_panel, 0x4d0 + 15 * (id - 1) + 4, 3);
    }
    for id in [8, 13, 14, 15, 16, 23, 24] {
        put_i32(&mut won_panel, 0x4d0 + 15 * (id - 1) + 4, 1);
    }
    won_panel[0x4d0 + 15 * (8 - 1) + 13] = 1;
    for (i, value) in [
        REGION_COLUMN,
        REGION_ROW,
        ENEMY_CELL % 35,
        ENEMY_CELL / 35,
        ENEMY,
    ]
    .into_iter()
    .enumerate()
    {
        put_i32(&mut won_panel, 0x8c0 + 4 * i, value);
    }
    let map = [
        &won_panel[..0x44],
        &won_panel[0x890..],
        &won_panel[0xd0..0x4d0],
    ]
    .concat();
    let missions = [&won_panel[..0x44], &won_panel[0x4d0..0x890]].concat();
    let sections = frames
        .iter()
        .filter(|f| f[0] == 0 && matches!(op(f), 2072..=2076))
        .collect::<Vec<_>>();
    assert_eq!(
        sections.iter().map(|f| op(f)).collect::<Vec<_>>(),
        vec![2076, 2074]
    );
    assert_eq!(frame_body(sections[0], map.len()), map);
    assert_eq!(frame_body(sections[1], missions.len()), missions);
    let acks = matching(&frames, 1, 681);
    assert_eq!(acks.len(), 1);
    assert_eq!(frame_body(acks[0], 45), navigation_ack(9, &[1, 250, 0, 0]));
    assert!(
        position(&frames, 0, 2076) < position(&frames, 0, 2074)
            && position(&frames, 0, 2074) < position(&frames, 1, 681)
    );
    assert!(matching(&frames, 0, 488).is_empty());
    assert_no_assets(&frames);
    let won = capture(&mut sql);
    assert_one_commit(&moved, &won, &won_doc);
    assert_eq!(actual_day(), day);

    // Source already-collected refusal, not another positive attempt.
    eprintln!("A105_STAGE:collected-repeat");
    let duplicate = active.exchange(681, &battle_request);
    assert_eq!(fleet_panel(&duplicate, true).unwrap(), won_panel);
    let rejected = matching(&duplicate, 1, 681);
    let mut fail = vec![0; 47];
    fail[1..3].copy_from_slice(&19u16.to_le_bytes());
    put_i32(&mut fail, 3, 2557);
    put_i32(&mut fail, 7, 9);
    assert_eq!(rejected.len(), 1);
    assert_eq!(frame_body(rejected[0], 47), fail);
    assert!(position(&duplicate, 0, 2072) < position(&duplicate, 1, 681));
    assert!(matching(&duplicate, 0, 488).is_empty());
    assert!(
        !duplicate
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 2073..=2076))
    );
    assert_no_assets(&duplicate);
    assert!(won == capture(&mut sql) && actual_day() == day);
    let (won, won_panel) = {
        let mut audit = BuildAudit {
            active: &mut active,
            sql: &mut sql,
            owner: &owner,
            day,
            durable: won,
            expected: won_doc,
            panel: won_panel,
            wins: 1,
            spent: 3,
        };
        audit.run();
        (audit.durable, audit.panel)
    };
    exit(&mut active);
    assert!(won == capture(&mut sql));

    eprintln!("A105_STAGE:won-relogin");
    let mut fresh = join();
    let selected = fresh.select();
    assert_eq!(fleet_panel(&selected, true).unwrap(), won_panel);
    let ready = fresh.ready();
    fleet_panel(&ready, false);
    own_location(&selected, &ready, row.id);
    assert!(won == capture(&mut sql) && actual_day() == day);
    configure(&control, false);
    fleet_panel(&fresh.ready(), false);
    exit(&mut fresh);
    assert!(won == capture(&mut sql) && actual_day() == day);
    game.stop();
    assert!(won == capture(&mut sql) && actual_day() == day);
    println!(
        "NATIVE_A105_FIRST_OWNED_SHIP_PASS actual_auth=3 actual_paid_first_new_ship=1 own_ordinary_wins=8 actual_silver1000_to3000_to0=1 actual_two_formation_allowances=2 final_port302=1 source_ship202=1 exact_retained_two_ships=1 own_doc_commits=28 other_physical_equal=true no_other_assets_or_route=true"
    );
}

struct BuildAudit<'a> {
    active: &'a mut Client,
    sql: &'a mut Conn,
    owner: &'a str,
    day: i32,
    durable: Snapshot,
    expected: Value,
    panel: Vec<u8>,
    wins: i32,
    spent: i32,
}
impl BuildAudit<'_> {
    fn fleet(&mut self) -> &mut Value {
        &mut self.expected["Festivals"][self.owner]["Air2557"]
    }
    fn side(&mut self) -> &mut Value {
        &mut self.expected["Festivals"][self.owner]["Ship"]
    }
    fn field(&self, key: &str) -> i32 {
        self.expected["Festivals"][self.owner]["Air2557"][key]
            .as_i64()
            .unwrap() as i32
    }
    fn step(
        &mut self,
        action: i32,
        args: &[i32],
        values: &[i32],
        opcodes: &[u16],
        change: impl FnOnce(&mut Self),
    ) {
        assert!(self.durable == capture(self.sql) && actual_day() == self.day);
        let v = self.field("Version");
        self.fleet()["Version"] = json!(v + 1);
        change(self);
        let frames = self.active.exchange(681, &navigation_request(action, args));
        let next = capture(self.sql);
        assert_one_commit(&self.durable, &next, &self.expected);
        let sections: Vec<_> = frames
            .iter()
            .filter(|f| f[0] == 0 && matches!(op(f), 2072..=2076))
            .collect();
        assert_eq!(sections.iter().map(|f| op(f)).collect::<Vec<_>>(), opcodes);
        let acks = matching(&frames, 1, 681);
        assert_eq!(acks.len(), 1);
        assert_eq!(frame_body(acks[0], 45), navigation_ack(action, values));
        for (i, opcode) in opcodes.iter().copied().enumerate() {
            let expected = match opcode {
                2072 => self.panel.clone(),
                2073 => self.panel[..0xd0].to_vec(),
                2074 => [&self.panel[..0x44], &self.panel[0x4d0..0x890]].concat(),
                2075 => [&self.panel[..0x44], &self.panel[0xd0..0x4d0]].concat(),
                2076 => [
                    &self.panel[..0x44],
                    &self.panel[0x890..],
                    &self.panel[0xd0..0x4d0],
                ]
                .concat(),
                _ => panic!("unexpected source section"),
            };
            assert_eq!(frame_body(sections[i], expected.len()), expected);
            if i > 0 {
                assert!(position(&frames, 0, opcodes[i - 1]) < position(&frames, 0, opcode));
            }
            assert!(position(&frames, 0, opcode) < position(&frames, 1, 681));
        }
        assert!(matching(&frames, 0, 488).is_empty());
        assert_no_assets(&frames);
        assert!(next == capture(self.sql) && actual_day() == self.day);
        self.durable = next;
    }
    fn point(&mut self, map: i32, cell: i32) {
        let (row, col) = REGION_COORDS[(map - 1) as usize];
        put_i32(&mut self.panel, 0x10, col);
        put_i32(&mut self.panel, 0x14, row);
        put_i32(&mut self.panel, 0x18, cell % 35);
        put_i32(&mut self.panel, 0x1c, cell / 35);
    }
    fn mission(&mut self, id: usize, count: i32, daily: bool, goal: i32) {
        self.side()[if daily { "Today" } else { "Total" }][id.to_string()] = json!(count);
        put_i32(&mut self.panel, 0x4d0 + 15 * (id - 1) + 4, count);
        self.panel[0x4d0 + 15 * (id - 1) + 13] = u8::from(count >= goal);
    }
    fn side_rev(&mut self, n: i64) {
        let old = self.side()["Revision"].as_i64().unwrap();
        self.side()["Revision"] = json!(old + n);
    }
    fn endurance_fact(&mut self, n: i32) {
        self.spent += n;
        self.side_rev(1);
        let day = self.day;
        self.side()["EnduranceDay"] = json!(day);
        let spent = self.spent;
        self.mission(2, spent.min(5), true, 5);
        self.mission(3, spent.min(20), true, 20);
        self.mission(4, spent.min(30), true, 30);
        self.mission(
            7,
            1 + (if spent >= 5 { 1 } else { 0 })
                + (if spent >= 20 { 1 } else { 0 })
                + (if spent >= 30 { 1 } else { 0 }),
            true,
            6,
        );
    }
    fn move_to(&mut self, map: i32, cell: i32) {
        assert_eq!((self.field("Map"), self.field("Port")), (map, 0));
        self.step(21, &[cell % 35, cell / 35], &[], &[2075], |a| {
            a.fleet()["Cell"] = json!(cell);
            a.point(map, cell);
        });
    }
    fn fight(&mut self, map: i32, cell: i32) {
        assert!(self.field("Endurance") >= 3);
        assert!(
            !self.fleet()["Collected"]
                .as_array()
                .unwrap()
                .contains(&json!(map * 1000 + cell))
        );
        self.move_to(map, cell);
        self.step(
            9,
            &[108, cell % 35, cell / 35],
            &[1, 250, 0, 0],
            &[2076, 2074],
            |a| {
                a.wins += 1;
                let end = a.field("Endurance") - 3;
                let silver = a.field("Silver") + 250;
                a.fleet()["Endurance"] = json!(end);
                a.fleet()["Silver"] = json!(silver);
                a.fleet()["Collected"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!(map * 1000 + cell));
                put_i32(&mut a.panel, 0x38, end);
                put_i32(&mut a.panel, 0x2c, silver);
                a.endurance_fact(3);
                a.side_rev(2);
                let wins = a.wins;
                a.mission(23, wins, false, 45);
                a.mission(24, wins, false, 95);
                let (row, col) = REGION_COORDS[(map - 1) as usize];
                for (i, value) in [col, row, cell % 35, cell / 35, 108]
                    .into_iter()
                    .enumerate()
                {
                    put_i32(
                        &mut a.panel,
                        0x8c0 + 20 * ((wins - 1) as usize) + 4 * i,
                        value,
                    );
                }
            },
        );
    }
    fn dock(&mut self, map: i32, cell: i32, port: i32, spawn: i32, discovered: bool) {
        self.move_to(map, cell);
        self.step(
            16,
            &[port, cell % 35, cell / 35],
            &[port, 1],
            &[2072],
            |a| {
                a.fleet()["Port"] = json!(port);
                a.fleet()["Home"] = json!(port);
                a.fleet()["Cell"] = json!(spawn);
                put_i32(&mut a.panel, 4, 1);
                put_i32(&mut a.panel, 8, port);
                put_i32(&mut a.panel, 12, port);
                a.point(map, spawn);
                if discovered {
                    a.fleet()["Visited"]
                        .as_array_mut()
                        .unwrap()
                        .push(json!(port));
                    a.side()["FoundCities"]
                        .as_array_mut()
                        .unwrap()
                        .push(json!(port));
                    a.side_rev(1);
                    a.mission(29, 1, false, 3);
                    a.mission(30, 1, false, 6);
                    a.panel[0x890 + 6 * ((port - 301) as usize) + 4] = 1;
                }
            },
        );
    }
    fn run(&mut self) {
        assert_eq!(
            (
                self.field("Version"),
                self.field("Silver"),
                self.field("Endurance"),
                self.field("Formations"),
                self.field("Map")
            ),
            (5, 1250, 10, 1, 19)
        );
        eprintln!("A105_STAGE:remaining-own-combat-first-leg");
        for cell in [126, 377, 517] {
            self.fight(19, cell);
        }
        assert_eq!((self.field("Silver"), self.field("Endurance")), (2000, 1));
        self.dock(19, 257, 301, 328, false);
        assert_eq!((self.field("Port"), self.field("Formations")), (301, 1));
        assert_eq!(self.fleet()["Using"], json!([1]));
        eprintln!("A105_STAGE:second-own-formation");
        self.step(4, &[0, -1, -1, -1, -1], &[], &[2075], |a| {
            a.fleet()["Formations"] = json!(0);
            a.fleet()["Endurance"] = json!(13);
            put_i32(&mut a.panel, 0x28, 0);
            put_i32(&mut a.panel, 0x38, 13);
        });
        self.step(13, &[], &[0], &[2072], |a| {
            a.fleet()["Port"] = json!(0);
            a.fleet()["Cell"] = json!(328);
            put_i32(&mut a.panel, 4, 0);
            a.point(19, 328);
        });
        self.fight(19, 540);
        self.move_to(19, 17);
        self.step(14, &[4, 2, 17, 23], &[], &[2074], |a| {
            let end = a.field("Endurance") - 1;
            a.fleet()["Map"] = json!(15);
            a.fleet()["Cell"] = json!(822);
            a.fleet()["Endurance"] = json!(end);
            a.point(15, 822);
            put_i32(&mut a.panel, 0x38, end);
            a.endurance_fact(1);
        });
        eprintln!("A105_STAGE:remaining-own-combat-second-leg");
        for cell in [163, 295, 712] {
            self.fight(15, cell);
        }
        assert_eq!(
            (
                self.wins,
                self.spent,
                self.field("Silver"),
                self.field("Endurance")
            ),
            (8, 25, 3000, 0)
        );
        self.dock(15, 793, 302, 795, true);
        assert_eq!(
            (
                self.field("Port"),
                self.field("Silver"),
                self.field("NextNumber")
            ),
            (302, 3000, 2)
        );
        assert_eq!(self.fleet()["Ships"].as_array().unwrap().len(), 1);
        eprintln!("A105_STAGE:actual-paid-new-ship");
        self.step(2, &[202], &[], &[2073], |a| {
            a.fleet()["Silver"] = json!(0);
            a.fleet()["Ships"]
                .as_array_mut()
                .unwrap()
                .push(json!({"Number":2,"Model":202,"Level":1}));
            a.fleet()["NextNumber"] = json!(3);
            put_i32(&mut a.panel, 0x2c, 0);
            put_i32(&mut a.panel, 0x58 + 12, 202);
        });
        assert_eq!(
            (
                self.field("Version"),
                self.field("Silver"),
                self.field("NextNumber")
            ),
            (28, 0, 3)
        );
        assert_eq!(self.side()["Revision"], 27);
        assert_eq!(self.fleet()["Ships"].as_array().unwrap().len(), 2);
    }
}

fn matching(frames: &[Vec<u8>], class: u8, opcode: u16) -> Vec<&Vec<u8>> {
    frames
        .iter()
        .filter(|f| f[0] == class && op(f) == opcode)
        .collect()
}
fn put_i32(body: &mut [u8], offset: usize, value: i32) {
    body[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}
fn navigation_request(action: i32, values: &[i32]) -> Vec<u8> {
    [2557i32, action]
        .into_iter()
        .chain(values.iter().copied())
        .flat_map(i32::to_le_bytes)
        .collect()
}
fn navigation_ack(action: i32, values: &[i32]) -> Vec<u8> {
    let mut ack = vec![0; 45];
    ack[0] = 1;
    put_i32(&mut ack, 1, 2557);
    put_i32(&mut ack, 5, action);
    for (i, value) in values.iter().copied().enumerate() {
        put_i32(&mut ack, 13 + 4 * i, value);
    }
    ack
}
fn assert_no_assets(frames: &[Vec<u8>]) {
    assert!(!frames.iter().any(|f| f[0] == 0
        && matches!(
            op(f),
            13 | 14 | 53 | 99 | 1340 | 1565 | 2055 | 2134 | 538 | 2110 | 2149 | 2163
        )));
}
fn expect_navigation_frames(
    frames: &[Vec<u8>],
    action: i32,
    section_opcode: u16,
    expected_section: &[u8],
    values: &[i32],
) {
    let sections: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 0 && matches!(op(f), 2072..=2076))
        .collect();
    assert_eq!(sections.len(), 1);
    assert_eq!(op(sections[0]), section_opcode);
    assert_eq!(
        frame_body(sections[0], expected_section.len()),
        expected_section
    );
    let acks = matching(frames, 1, 681);
    assert_eq!(acks.len(), 1);
    let expected_ack = navigation_ack(action, values);
    assert_eq!(frame_body(acks[0], expected_ack.len()), expected_ack);
    assert!(position(frames, 0, section_opcode) < position(frames, 1, 681));
    assert!(matching(frames, 0, 488).is_empty());
    assert_no_assets(frames);
}
fn assert_one_commit(before: &Snapshot, after: &Snapshot, expected: &Value) {
    assert!(
        before.world == after.world
            && before.accounts == after.accounts
            && before.roles == after.roles
    );
    assert!(
        before
            .docs
            .iter()
            .filter(|(key, _, _)| key != "auction-mailbox")
            .eq(after
                .docs
                .iter()
                .filter(|(key, _, _)| key != "auction-mailbox"))
    );
    let prior = before
        .docs
        .iter()
        .find(|(key, _, _)| key == "auction-mailbox")
        .unwrap();
    let next = after
        .docs
        .iter()
        .find(|(key, _, _)| key == "auction-mailbox")
        .unwrap();
    assert_eq!(next.1, prior.1 + 1);
    assert!(&serde_json::from_str::<Value>(&next.2).unwrap() == expected);
}

fn actual_day() -> i32 {
    dof100_native_host::journey::service_day((SystemHostClock.unix_millis().unwrap() / 1000) as i64)
        .unwrap()
}
fn own_location(selected: &[Vec<u8>], ready: &[Vec<u8>], role: u16) {
    assert!(selected.iter().chain(ready).any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() == 29
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == role
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
}
fn position(frames: &[Vec<u8>], class: u8, opcode: u16) -> usize {
    frames
        .iter()
        .position(|f| f[0] == class && op(f) == opcode)
        .unwrap()
}
fn frame_body(frame: &[u8], length: usize) -> Vec<u8> {
    let out = match frame[15] {
        0 => frame[16..].to_vec(),
        1 => {
            let mut out = Vec::new();
            flate2::read::ZlibDecoder::new(&frame[16..])
                .take((length + 1) as u64)
                .read_to_end(&mut out)
                .unwrap();
            out
        }
        _ => panic!("unsupported source body encoding"),
    };
    assert_eq!(out.len(), length);
    out
}
fn wire_i32(body: &[u8], offset: usize) -> i32 {
    i32::from_le_bytes(body[offset..offset + 4].try_into().unwrap())
}
fn formation(slots: [i32; 5]) -> Vec<u8> {
    [2557i32, 4]
        .into_iter()
        .chain(slots)
        .flat_map(i32::to_le_bytes)
        .collect()
}
fn formation_ack(frames: &[Vec<u8>], success: bool) {
    let mut expected = vec![0; if success { 45 } else { 47 }];
    expected[0] = u8::from(success);
    let offset = if success { 1 } else { 3 };
    if !success {
        expected[1..3].copy_from_slice(&19u16.to_le_bytes());
    }
    expected[offset..offset + 4].copy_from_slice(&2557i32.to_le_bytes());
    expected[offset + 4..offset + 8].copy_from_slice(&4i32.to_le_bytes());
    let acks = frames
        .iter()
        .filter(|f| f[0] == 1 && op(f) == 681)
        .collect::<Vec<_>>();
    assert_eq!(acks.len(), 1);
    assert_eq!(frame_body(acks[0], expected.len()), expected);
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 13 | 14 | 53 | 99 | 1340 | 1565 | 2055))
    );
}
fn check_first_source_invariant(raw: &[u8], day: i32, anchor: i32) {
    assert_eq!(raw.len(), 0x2139);
    assert!(anchor > 0 && anchor <= day);
    assert_eq!(wire_i32(raw, 0), (day - anchor).rem_euclid(49));
    let mut bytes = raw.to_vec();
    bytes[..4].fill(0);
    for n in 0..10 {
        bytes[0x2050 + 17 * n..0x2050 + 17 * n + 16].fill(0);
    }
    for n in 0..3 {
        bytes[0x20fa + 21 * n..0x20fa + 21 * n + 16].fill(0);
    }
    assert_eq!(
        format!("{:x}", Sha256::digest(bytes)),
        "7afcfea0cbee46cc028b5a45ed3807b11193f1cb00c6142520288a61c1310028"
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
