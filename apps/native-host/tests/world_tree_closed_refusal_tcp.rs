//! A126 future independent native TCP/SQL comparison of actual original
//! #683 closed weekly/challenge refusal after real prior first Tree login.
//! No source data import, no seeded progress, reward, mail, wallet or bag.
//! Actual ignored test must remain unrun until private scope is reviewed.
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
            entry.enabled = enabled && entry.id == 4182;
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
    assert_eq!(next.enabled(4182), enabled);
    assert!(next.events.iter().all(|e| !e.enabled || e.id == 4182));
    assert!(next.events.iter().any(|e| e.id == 2403 && !e.enabled));
    assert!(
        next.events
            .iter()
            .any(|e| e.id == 4182 && e.start_utc.is_none() && e.end_utc.is_none())
    );
}

fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let text = "树闭拒见证";
    let name =
        dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(profile, text)
            .unwrap();
    assert_eq!(text.chars().count(), 5);
    assert_eq!(name.raw().len(), 10);
    assert_eq!(name.decoded(), text);
    name
}
#[test]
fn actual_fixture_name_encoding() {
    let _ = fixture_name();
}

fn now_s() -> i64 {
    i64::try_from(SystemHostClock.unix_millis().unwrap() / 1000).unwrap()
}
fn service_day(at: i64) -> i32 {
    dof100_native_host::journey::service_day(at).unwrap()
}
fn private_root(path: &std::path::Path) {
    let root = PathBuf::from(std::env::var("RUNNER_TEMP").unwrap());
    let suffix = path
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|v| v.strip_prefix("world-tree-close-native-"))
        .unwrap();
    assert!(
        root.is_absolute()
            && path.is_absolute()
            && path.parent() == Some(root.as_path())
            && suffix.len() == 6
            && suffix.bytes().all(|v| v.is_ascii_alphanumeric())
    );
    assert!(
        std::fs::canonicalize(&root).unwrap() == root
            && std::fs::symlink_metadata(&root)
                .unwrap()
                .file_type()
                .is_dir()
    );
    assert!(std::fs::canonicalize(path).unwrap() == path);
    let meta = std::fs::symlink_metadata(path).unwrap();
    assert!(meta.file_type().is_dir());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(meta.permissions().mode() & 0o7777, 0o700);
    }
}
fn panel(frames: &[Vec<u8>], visible: bool) {
    let actual: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 2163)
        .collect();
    assert_eq!(actual.len(), usize::from(visible));
    if visible {
        let mut expected = [0u8; 238];
        expected[52..56].copy_from_slice(&1i32.to_le_bytes());
        expected[104..108].copy_from_slice(&1i32.to_le_bytes());
        assert!(actual[0][15] == 0 && actual[0][16..] == expected);
    }
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 1340 | 1565 | 2055 | 2134 | 538 | 2110 | 2149))
    );
}
fn select_ready(client: &mut Client, role: u16, visible: bool) {
    let selected = client.select();
    panel(&selected, visible);
    let ready = client.ready();
    panel(&ready, false);
    assert!(selected.iter().chain(&ready).any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == role
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
}
fn stable_pulse(client: &mut Client, visible: bool) {
    let frames = client.ready();
    panel(&frames, visible);
    no_activity_visibility_change(&frames);
}
fn exit(client: &mut Client) {
    client.send(3, &[0]);
    let ack = client.frame();
    assert_eq!((ack[0], op(&ack)), (1, 3));
    assert_eq!(ack[16..], [1, 0, 0, 0, 0]);
    assert_eq!(client.stream.read(&mut [0; 1]).unwrap(), 0);
}
fn closed_claim(client: &mut Client, group: u32, index: u32) {
    let request = [
        4182u32.to_le_bytes(),
        group.to_le_bytes(),
        index.to_le_bytes(),
    ]
    .concat();
    let frames = client.exchange(681, &request);
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 2163 | 99 | 53 | 14 | 13 | 108))
    );
    let actual: Vec<_> = frames
        .iter()
        .filter(|f| (f[0] == 0 && op(f) == 488) || (f[0] == 1 && op(f) == 681))
        .collect();
    assert_eq!(actual.len(), 3);
    let codec = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let text = codec
        .encode_text(
            "精灵传说·世界树 · 本次未发奖，请核对任务进度和已领标记，已达标的未领任务可重试",
        )
        .unwrap();
    for (i, packet) in actual[..2].iter().enumerate() {
        let mut expected = vec![2 + i as u8];
        expected.extend((text.len() as u32).to_le_bytes());
        expected.extend(&text);
        assert!(packet[0] == 0 && op(packet) == 488 && packet[15] == 0 && packet[16..] == expected);
    }
    let mut ack = vec![0, 19, 0];
    ack.extend(request);
    ack.resize(47, 0);
    assert!(
        actual[2][0] == 1 && op(actual[2]) == 681 && actual[2][15] == 0 && actual[2][16..] == ack
    );
}
fn first_tree(before: &Snapshot, after: &Snapshot, owner: &str, day: i32, week: i32) {
    assert!(
        before.world == after.world
            && before.accounts == after.accounts
            && before.roles == after.roles
    );
    let prior = before
        .docs
        .iter()
        .find(|(key, _, _)| key == "auction-mailbox");
    let saved = after
        .docs
        .iter()
        .find(|(key, _, _)| key == "auction-mailbox")
        .unwrap();
    assert_eq!(saved.1, prior.map_or(1, |(_, rev, _)| rev + 1));
    let pinned: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/journey-catalog.json"
    ))
    .unwrap();
    let mut expected = pinned["Auction"].clone();
    if let Some((_, _, raw)) = prior {
        assert!(serde_json::from_str::<Value>(raw).unwrap() == expected);
    }
    let mut festival = pinned["Festival"].clone();
    festival["Tree"]["Day"] = json!(day);
    festival["Tree"]["Week"] = json!(week);
    festival["Tree"]["LastLogin"] = json!(day);
    festival["Tree"]["LoginAll"] = json!(1);
    festival["Tree"]["LoginWeek"] = json!(1);
    assert_eq!(festival["Tree"]["Points"], 0);
    expected["Festivals"][owner] = festival;
    assert!(serde_json::from_str::<Value>(&saved.2).unwrap() == expected);
    assert!(
        before
            .docs
            .iter()
            .filter(|(key, _, _)| key != "auction-mailbox")
            .collect::<Vec<_>>()
            == after
                .docs
                .iter()
                .filter(|(key, _, _)| key != "auction-mailbox")
                .collect::<Vec<_>>()
    );
}
#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_world_tree_closed_claim_refusals() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A126_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a126_native_")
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
    let owner = env("A126_NATIVE_OWNER");
    let password = env("A126_NATIVE_PASSWORD");
    let mac = env("A126_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A126_NATIVE_PRIVATE"));
    private_root(&private);
    assert!(
        env("SOURCE_COMMIT") == "fd72e69992bcdf9cf46257469944832420df8a28"
            && env("A126_SOURCE_ACTUAL_HEAD") == "a7cf9cb398afcf15fe1210a7f81911319eedf308"
            && env("A126_SOURCE_ACTUAL_RUN") == "52758150371"
            && env("A126_SOURCE_ACTUAL_JOB") == "163291763822"
    );
    let day = service_day(now_s());
    let week = (day - 3) / 7;
    assert!(day > 0 && week > 0 && service_day(now_s() + 120) == day);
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
    let mut closed = join();
    select_ready(&mut closed, row.id, false);
    exit(&mut closed);
    let baseline = capture(&mut sql);
    assert_eq!((baseline.accounts.len(), baseline.roles.len()), (1, 1));
    let g: Value = serde_json::from_str(&baseline.world.1).unwrap();
    assert!(
        g["AdventureAccounts"][&owner]["LoginDay"] == day
            && g["AdventureAccounts"][&owner]["LoginDays"]
                .as_i64()
                .is_some_and(|n| n >= 1)
    );
    configure(&control, true);
    assert!(baseline == capture(&mut sql));
    let mut enabled = join();
    assert!(baseline == capture(&mut sql));
    select_ready(&mut enabled, row.id, true);
    let first = capture(&mut sql);
    first_tree(&baseline, &first, &owner, day, week);
    stable_pulse(&mut enabled, false);
    assert!(first == capture(&mut sql));
    let returned = enabled.exchange(7, &[]);
    assert!(returned.iter().any(|f| f[0] == 1 && op(f) == 7));
    panel(&returned, false);
    assert!(first == capture(&mut sql));
    select_ready(&mut enabled, row.id, true);
    assert!(first == capture(&mut sql));
    configure(&control, false);
    stable_pulse(&mut enabled, false);
    assert!(first == capture(&mut sql));
    for (group, index) in [(1, 4), (2, 0), (1, 4)] {
        closed_claim(&mut enabled, group, index);
        assert!(first == capture(&mut sql));
    }
    configure(&control, true);
    stable_pulse(&mut enabled, true);
    assert!(first == capture(&mut sql));
    stable_pulse(&mut enabled, false);
    assert!(first == capture(&mut sql));
    exit(&mut enabled);
    assert!(first == capture(&mut sql));
    let mut fresh = join();
    select_ready(&mut fresh, row.id, true);
    assert!(first == capture(&mut sql));
    configure(&control, false);
    stable_pulse(&mut fresh, false);
    assert!(first == capture(&mut sql));
    exit(&mut fresh);
    assert!(first == capture(&mut sql));
    let mut fresh_closed = join();
    select_ready(&mut fresh_closed, row.id, false);
    assert!(first == capture(&mut sql));
    closed_claim(&mut fresh_closed, 1, 4);
    assert!(first == capture(&mut sql));
    exit(&mut fresh_closed);
    assert!(first == capture(&mut sql));
    assert_eq!(service_day(now_s()), day);
    game.stop();
    assert!(first == capture(&mut sql));
    println!(
        "NATIVE_A126_WORLD_TREE_CLOSE_PASS original_source_run=52758150371 actual_auth=4 actual_prior_login=1 exact_closed_refusals=4 actual_weekly_login=1 not_qualified=true retained_physical_zero=true no_reward_mail_wallet_bag=true"
    );
}
