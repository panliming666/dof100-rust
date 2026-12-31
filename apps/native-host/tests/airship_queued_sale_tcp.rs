//! A109/A110 future scoped native-only test, original #658/#667 actual trade.
//! A103 first owned fleet and A104 first formation must be real native
//! prerequisites in this same generated own session. No source state import.
//! No test or runtime support is activated by this detached fixture.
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
    fn request_frame(&mut self, opcode: u16, body: &[u8]) -> Vec<u8> {
        let mut frame = vec![1];
        frame.extend(opcode.to_le_bytes());
        frame.extend((13u32 + body.len() as u32).to_le_bytes());
        frame.extend([0; 4]);
        frame.extend(self.seq.to_le_bytes());
        self.seq = self.seq.wrapping_add(1);
        frame.extend(body);
        let checksum = dof100_wire::checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&checksum.to_le_bytes());
        frame
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let frame = self.request_frame(opcode, body);
        self.stream.write_all(&frame).unwrap();
    }
    fn exchange_two_sales(&mut self, body: &[u8]) -> Vec<Vec<u8>> {
        let mut pair = self.request_frame(681, body);
        pair.extend(self.request_frame(681, body));
        pair.extend(self.request_frame(637, &[]));
        self.stream.write_all(&pair).unwrap();
        let mut out = Vec::new();
        for _ in 0..512 {
            let f = self.frame();
            if f[0] == 1 && op(&f) == 637 {
                return out;
            }
            out.push(f);
        }
        panic!("native ordinary paired sale barrier not reached");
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
    dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(profile, "飞艇商贸证")
        .unwrap()
}
#[test]
fn actual_queued_sale_fixture_name_encoding() {
    let name = fixture_name();
    assert_eq!(name.raw().len(), 10);
    assert_eq!(name.decoded(), "飞艇商贸证");
}
#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_first_queued_sale() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A113_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a113_native_")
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
    let owner = env("A113_NATIVE_OWNER");
    let password = env("A113_NATIVE_PASSWORD");
    let mac = env("A113_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A113_NATIVE_PRIVATE"));
    let root = PathBuf::from(env("RUNNER_TEMP"));
    let suffix = private
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|v| v.strip_prefix("airship-queued-sale-native-"))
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
        env("A109_SOURCE_ACTUAL_HEAD"),
        "a8352a0dfd79b8ad326e4647101473bd5ba7b6f7"
    );
    assert_eq!(env("A109_SOURCE_ACTUAL_RUN"), "52744189077");
    assert_eq!(env("A109_SOURCE_ACTUAL_JOB"), "163244677909");
    assert_eq!(
        env("A110_SOURCE_ACTUAL_HEAD"),
        "c864b227add27948b8e49aa5f82cb3d9cc20bdc5"
    );
    assert_eq!(env("A110_SOURCE_ACTUAL_RUN"), "52750117329");
    assert_eq!(env("A110_SOURCE_ACTUAL_JOB"), "163264711013");
    assert_eq!(
        env("A113_SOURCE_ACTUAL_HEAD"),
        "e9544a507b916c58cce06934869fa2f9ee84f451"
    );
    assert_eq!(env("A113_SOURCE_ACTUAL_RUN"), "52784075582");
    assert_eq!(env("A113_SOURCE_ACTUAL_JOB"), "163380149999");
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
    eprintln!("A113_STAGE:closed-prior");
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
    eprintln!("A113_STAGE:first-fleet");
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
    eprintln!("A113_STAGE:formation");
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
    // Genuine native first arranged fleet, not fabricated cargo or market.
    assert_eq!(wire_i32(&arranged_panel, 8), 301);
    assert_eq!(wire_i32(&arranged_panel, 0x2c), 1000);
    assert_eq!(wire_i32(&arranged_panel, 0x40), 3);
    assert_eq!(wire_i32(&arranged_panel, 0xd0), 0);
    let own = &after["Festivals"][&owner];
    assert_eq!(own["Air2557"]["Port"], 301);
    assert_eq!(own["Air2557"]["Destination"], 0);
    assert_eq!(own["Air2557"]["Cargo"], json!({}));
    assert_eq!(own["Air2557"]["Purchases"], json!({}));
    assert_eq!(own["Air2557"]["Treasures"], json!([]));
    assert_eq!(own["Ship"]["Total"], json!({}));

    eprintln!("A113_STAGE:buy");
    let frames = active.exchange(681, &trade_request(7, 1));
    let mut bought_panel = arranged_panel.clone();
    put_i32(&mut bought_panel, 0x2c, 800);
    put_i32(&mut bought_panel, 0xd0, 1);
    expect_trade_frames(
        &frames,
        &bought_panel,
        7,
        false,
        "飞空艇 · 购入赫顿玛尔 · 越桔 ×1，已装入货舱。花费 200 银币，余额 800。",
    );
    let bought = capture(&mut sql);
    let mut bought_doc = after.clone();
    let fleet = &mut bought_doc["Festivals"][&owner]["Air2557"];
    fleet["Version"] = json!(3);
    fleet["Silver"] = json!(800);
    fleet["Cargo"] = json!({"1":1});
    fleet["Purchases"] = json!({"1":1});
    assert_one_commit(&arranged, &bought, &bought_doc);
    assert!(actual_day() == day);
    exit(&mut active);
    assert!(bought == capture(&mut sql));

    // Source #667: actual fresh own auth before sale, not just a repeated
    // packet or inferred cached eligibility. The same held cargo must be
    // visible in the returned full N2072 without a write.
    eprintln!("A113_STAGE:bought-relogin");
    let mut fresh = join();
    let selected = fresh.select();
    assert_eq!(fleet_panel(&selected, true).unwrap(), bought_panel);
    let ready = fresh.ready();
    fleet_panel(&ready, false);
    own_location(&selected, &ready, row.id);
    assert!(bought == capture(&mut sql) && actual_day() == day);

    // Fixed original item1 at its origin port301 has ordinary quote190
    // throughout all49 source market rows with no matching trend entry.
    // Market index itself comes only from the actual trusted source day.
    assert_eq!(wire_i32(&bought_panel, 0), (day - anchor).rem_euclid(49));
    eprintln!("A113_STAGE:sale");
    let pair = fresh.exchange_two_sales(&trade_request(5, 0));
    assert_eq!(matching(&pair, 1, 681).len(), 2);
    let split = position(&pair, 0, 2072);
    let (frames, denied) = pair.split_at(split);
    let mut sold_panel = bought_panel.clone();
    put_i32(&mut sold_panel, 0x2c, 990);
    put_i32(&mut sold_panel, 0xd0, 0);
    for id in 17..=21 {
        let at = 0x4d0 + 15 * (id - 1);
        assert_eq!(wire_i32(&sold_panel, at), id as i32);
        assert_eq!(wire_i32(&sold_panel, at + 4), 0);
        put_i32(&mut sold_panel, at + 4, 190);
    }
    expect_trade_frames(
        frames,
        &sold_panel,
        5,
        true,
        "飞空艇 · 售出赫顿玛尔 · 越桔 ×1，获得 190 银币，余额 990。",
    );
    let sold = capture(&mut sql);
    let mut sold_doc = bought_doc.clone();
    let festival = &mut sold_doc["Festivals"][&owner];
    let fleet = &mut festival["Air2557"];
    fleet["Version"] = json!(4);
    fleet["Silver"] = json!(990);
    fleet["Cargo"] = json!({});
    let side = &mut festival["Ship"];
    assert_eq!(side["Revision"], 1);
    side["Revision"] = json!(3);
    for id in 17..=21 {
        side["Total"][id.to_string()] = json!(190);
    }
    assert_one_commit(&bought, &sold, &sold_doc);
    assert!(actual_day() == day);

    eprintln!("A113_STAGE:empty-sale-refusal");
    // Denial came from the second complete normal coalesced local sale frame; no extra request.
    assert_eq!(fleet_panel(denied, true).unwrap(), sold_panel);
    let expected_ack = trade_ack(5, false);
    let acks = matching(denied, 1, 681);
    assert_eq!(acks.len(), 1);
    assert_eq!(frame_body(acks[0], expected_ack.len()), expected_ack);
    let feedback = matching(denied, 0, 488);
    assert_eq!(feedback.len(), 2);
    assert!(position(denied, 0, 2072) < position(denied, 1, 681));
    assert!(position(denied, 1, 681) < position(denied, 0, 488));
    assert_no_assets(denied);
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let raw = profile
        .encode_text(
            "飞空艇 · 上一笔交易后该格的货物有变化，请看刷新后的货舱再选。本次未扣货物或银币。",
        )
        .unwrap();
    for (index, frame) in feedback.into_iter().enumerate() {
        let mut expected = vec![2 + index as u8];
        expected.extend((raw.len() as u32).to_le_bytes());
        expected.extend(&raw);
        assert_eq!(frame_body(frame, expected.len()), expected);
    }
    // Exact source #718 stale-slot rejection is distinct from ordinary sequential empty cargo.
    assert!(sold == capture(&mut sql) && actual_day() == day);
    exit(&mut fresh);
    assert!(sold == capture(&mut sql));

    eprintln!("A113_STAGE:sold-relogin");
    let mut final_actor = join();
    let selected = final_actor.select();
    assert_eq!(fleet_panel(&selected, true).unwrap(), sold_panel);
    let ready = final_actor.ready();
    fleet_panel(&ready, false);
    own_location(&selected, &ready, row.id);
    assert!(sold == capture(&mut sql) && actual_day() == day);
    configure(&control, false);
    fleet_panel(&final_actor.ready(), false);
    exit(&mut final_actor);
    assert!(sold == capture(&mut sql) && actual_day() == day);
    game.stop();
    assert!(sold == capture(&mut sql) && actual_day() == day);
    println!(
        "NATIVE_A113_QUEUED_SALE_REFUSAL_PASS actual_auth=4 actual_first_owned_buy=1 actual_fresh_sale_owner=1 ordinary_local_pair=1 sale_once=1 source_stale_slot_refusal=1 exact_refusal_feedback=1 one_sale_document_commit=1 fresh_sold_retained=1 no_extra_assets_or_route=true"
    );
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
fn trade_request(action: i32, item_or_slot: i32) -> Vec<u8> {
    [2557i32, action, item_or_slot]
        .into_iter()
        .flat_map(i32::to_le_bytes)
        .collect()
}
fn trade_ack(action: i32, success: bool) -> Vec<u8> {
    let mut ack = vec![0; if success { 45 } else { 47 }];
    ack[0] = u8::from(success);
    let offset = if success { 1 } else { 3 };
    if !success {
        ack[1..3].copy_from_slice(&19u16.to_le_bytes());
    }
    put_i32(&mut ack, offset, 2557);
    put_i32(&mut ack, offset + 4, action);
    ack
}
fn assert_no_assets(frames: &[Vec<u8>]) {
    assert!(!frames.iter().any(|f| f[0] == 0
        && matches!(
            op(f),
            13 | 14 | 53 | 99 | 1340 | 1565 | 2055 | 2134 | 538 | 2110 | 2149 | 2163
        )));
}
fn expect_trade_frames(frames: &[Vec<u8>], panel: &[u8], action: i32, sale: bool, notice: &str) {
    let actual: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 0 && matches!(op(f), 2072..=2076))
        .collect();
    let expected_ops: &[u16] = if sale { &[2075, 2074] } else { &[2075] };
    assert_eq!(
        actual.iter().map(|f| op(f)).collect::<Vec<_>>(),
        expected_ops
    );
    let cargo = [&panel[..0x44], &panel[0xd0..0x4d0]].concat();
    assert_eq!(frame_body(actual[0], cargo.len()), cargo);
    if sale {
        let missions = [&panel[..0x44], &panel[0x4d0..0x890]].concat();
        assert_eq!(frame_body(actual[1], missions.len()), missions);
        assert!(position(frames, 0, 2075) < position(frames, 0, 2074));
        assert!(position(frames, 0, 2074) < position(frames, 1, 681));
    } else {
        assert!(position(frames, 0, 2075) < position(frames, 1, 681));
    }
    let acks = matching(frames, 1, 681);
    assert_eq!(acks.len(), 1);
    let expected = trade_ack(action, true);
    assert_eq!(frame_body(acks[0], expected.len()), expected);
    let feedback = matching(frames, 0, 488);
    assert_eq!(feedback.len(), 2);
    let positions: Vec<_> = frames
        .iter()
        .enumerate()
        .filter(|(_, f)| f[0] == 0 && op(f) == 488)
        .map(|(i, _)| i)
        .collect();
    assert!(position(frames, 1, 681) < positions[0] && positions[0] < positions[1]);
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let raw = profile.encode_text(notice).unwrap();
    for (index, frame) in feedback.into_iter().enumerate() {
        let mut body = vec![2 + index as u8];
        body.extend((raw.len() as u32).to_le_bytes());
        body.extend(&raw);
        assert_eq!(frame_body(frame, body.len()), body);
    }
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
