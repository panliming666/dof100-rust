//! A013 original #731 no-gift first-floor prerequisite only.
//! Genuine ordinary own closed C4/ready/fresh roster. No C1793, C1800,
//! C1805, pass publication, grant, source import or new runtime route.
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    activity_control::ActivityControl,
    arad_catalog::AradCatalog,
    arad_state::AradAccountState,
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
const SOURCE_ACTUAL_HEAD: &str = "0ddbd3db89947de401bd8b9bfc08d9e76edc5758";
const SOURCE_ACTUAL_RUN: &str = "52802674990";
const SOURCE_ACTUAL_JOB: &str = "163443934500";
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
fn native_arad_no_gift_fixture_name_preflight() {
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

fn configure_closed(control: &ActivityControl) {
    let before = control.read().unwrap();
    let next = before
        .events
        .iter()
        .cloned()
        .map(|mut event| {
            event.enabled = false;
            event
        })
        .collect::<Vec<_>>();
    let updated = control
        .update_validated(before.revision, false, &next, |candidate| {
            JourneySchedule::from_shared_json(
                &serde_json::to_string(candidate).map_err(std::io::Error::other)?,
            )
            .map(|_| ())
        })
        .unwrap();
    assert!(
        updated.revision == before.revision + 1
            && !updated.master_enabled
            && updated.events.iter().all(|e| !e.enabled)
    );
    for old in &before.events {
        let new = updated.events.iter().find(|e| e.id == old.id).unwrap();
        assert!(old.start_utc == new.start_utc && old.end_utc == new.end_utc);
    }
}
fn closed_frames(frames: &[Vec<u8>], require_visibility: bool) {
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(opcode(f), 1850..=1852))
    );
    let notices = frames.iter().filter(|f| key(f, 0, 108)).collect::<Vec<_>>();
    assert!(!require_visibility || !notices.is_empty());
    let mut expected = vec![0u8; 63];
    expected[..2].copy_from_slice(&4u16.to_le_bytes());
    for (i, id) in [414u16, 462, 482, 2449].into_iter().enumerate() {
        expected[2 + 15 * i..4 + 15 * i].copy_from_slice(&id.to_le_bytes());
        expected[4 + 15 * i] = 1;
    }
    for notice in notices {
        assert_eq!(notice[15], 1);
        let mut body = Vec::new();
        flate2::read::ZlibDecoder::new(&notice[16..])
            .take(512)
            .read_to_end(&mut body)
            .unwrap();
        assert_eq!(body, expected);
    }
}
fn exact_body(frames: &[Vec<u8>], op: u16) -> &[u8] {
    let mut found = frames.iter().filter(|f| key(f, 0, op));
    let frame = found
        .next()
        .expect("actual original-shape prerequisite frame");
    assert!(found.next().is_none() && frame.len() >= 16 && frame[15] == 0);
    &frame[16..]
}
fn no_gift_roster(frames: &[Vec<u8>], snap: &Snapshot, row: &CharacterRecord, owner: &str) {
    let globals: Value = serde_json::from_str(&snap.world.1).unwrap();
    assert!(globals["BattlePass"] == json!({}));
    let data = &globals["AdventureAccounts"][owner];
    let state = AradAccountState::read_native(data["AradState"].as_str()).unwrap();
    assert!(
        !state.tutorial_gift
            && !state.recruited
            && state.first_adventure == 0
            && state.active_player == 0
            && state.current.is_none()
    );
    assert!(
        state.roster.heroes.len() == 1
            && state.roster.mercenaries.is_empty()
            && state.roster.presets.is_empty()
            && state.campaign.runs.is_empty()
            && state.campaign.rest_until.is_empty()
    );
    assert!(
        state.roster.capsules == 0
            && state.connect_day < state.campaign.day
            && state.roster.login_paid == 0
            && state.roster.last_gold_day < 0
    );
    assert_eq!(data["Coins"], 0);
    let now = (SystemHostClock.unix_millis().unwrap() / 1000) as i64;
    let day = dof100_native_host::journey::service_day(now).unwrap();
    assert_eq!(state.campaign.day, day);
    assert_eq!(state.campaign.week, day / 7);
    let traits = &state.campaign.daily_attributes[&1];
    assert!(
        traits.len() == 3
            && (1..15).contains(&traits[0])
            && (15..20).contains(&traits[1])
            && (20..24).contains(&traits[2])
    );
    let hero = &state.roster.heroes[0];
    assert!((hero.id, hero.grade, hero.job, hero.grow) == (i32::from(row.id), 5, 2, 1));
    let catalog = AradCatalog::pinned().unwrap();
    let member = exact_body(frames, 1880);
    assert_eq!(member.len(), 77);
    assert_eq!(&member[..4], &0i32.to_le_bytes());
    assert_eq!(&member[4..8], &1i32.to_le_bytes());
    assert_eq!(member[8], 0);
    assert_eq!(&member[9..13], &u32::from(row.id).to_le_bytes());
    assert_eq!(&member[13..17], &0u32.to_le_bytes());
    assert_eq!(&member[47..51], &4i32.to_le_bytes());
    assert_eq!(&member[51..53], &[2, 1]);
    assert_eq!(&member[53..57], &catalog.unit_level(hero).to_le_bytes());
    assert_eq!(&member[57..61], &hero.exp.to_le_bytes());
    assert_eq!(&member[61..65], &catalog.unit_power(hero).to_le_bytes());
    assert_eq!(&member[69..73], &hero.reward_level.to_le_bytes());
    assert_eq!(&member[73..77], &0i32.to_le_bytes());
    let mut presets = vec![0u8; 807];
    presets[..4].copy_from_slice(&11i32.to_le_bytes());
    for i in 0..11usize {
        presets[4 + i * 73..8 + i * 73].copy_from_slice(&(i as i32).to_le_bytes());
    }
    assert_eq!(exact_body(frames, 1879), presets);
    assert_eq!(exact_body(frames, 1882), [0u8; 8]);
    assert_eq!(exact_body(frames, 1883), [0u8; 11]);
}
fn location(selected: &[Vec<u8>], ready: &[Vec<u8>], id: u16) {
    assert!(selected.iter().chain(ready).any(|f| key(f, 0, 23)
        && f[15] == 0
        && f.len() == 29
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == id
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
}

#[test]
#[ignore = "future isolated own actual TCP prerequisite only after #731 source proof; no imported state"]
fn actual_native_own_arad_no_gift_prerequisite() {
    let env = |key| std::env::var(key).expect("generated isolated fixture required");
    assert_eq!(env("SOURCE_COMMIT"), SOURCE);
    assert!(
        env("A013_SOURCE_ACTUAL_HEAD") == SOURCE_ACTUAL_HEAD
            && env("A013_SOURCE_ACTUAL_RUN") == SOURCE_ACTUAL_RUN
            && env("A013_SOURCE_ACTUAL_JOB") == SOURCE_ACTUAL_JOB
    );
    assert!(generated_hex(&env("RUST_COMMIT"), 40));
    let day = day_now();
    let database = env("A013_NO_GIFT_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a013_no_gift_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = env("RUST_AUTH_TEST_USER");
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let db_password = env("RUST_AUTH_TEST_PASSWORD");
    let owner = env("A013_NO_GIFT_OWNER");
    let password = env("A013_NO_GIFT_PASSWORD");
    let mac = env("A013_NO_GIFT_MAC");
    assert!(
        generated_hex(&db_password, 48) && generated_hex(&password, 48) && generated_hex(&mac, 12)
    );
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let private = PathBuf::from(env("A013_NO_GIFT_PRIVATE"));
    let root = PathBuf::from(env("RUNNER_TEMP"));
    let suffix = private
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|v| v.strip_prefix("arad-no-gift-native-"))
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
    configure_closed(&control);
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
    let begun = Instant::now();
    let mut client = join();
    let selected = client.select();
    closed_frames(&selected, true);
    let before_ready = capture(&mut sql);
    let ready = client.ready();
    closed_frames(&ready, false);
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
    let all = selected.into_iter().chain(ready).collect::<Vec<_>>();
    no_gift_roster(&all, &baseline, &physical, &owner);
    client.exit();
    drop(client);
    assert!(baseline == capture(&mut sql));
    let mut fresh = join();
    assert!(baseline == capture(&mut sql));
    let selected = fresh.select();
    closed_frames(&selected, true);
    let ready = fresh.ready();
    closed_frames(&ready, false);
    location(&selected, &ready, row.id);
    assert!(baseline == capture(&mut sql));
    let all = selected.into_iter().chain(ready).collect::<Vec<_>>();
    no_gift_roster(&all, &baseline, &physical, &owner);
    fresh.exit();
    drop(fresh);
    game.stop();
    assert!(
        baseline == capture(&mut sql)
            && day_now() == day
            && begun.elapsed() < Duration::from_secs(45)
    );
    println!(
        "NATIVE_A013_NO_GIFT_PREREQUISITE_PASS original_source_run=52802674990 actual_auth=2 actual_current_own_region0_roster=2 no_tutorial_gift=true no_arad_start_or_pass_fact=true"
    );
}
