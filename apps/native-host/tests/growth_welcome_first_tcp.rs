//! A030 independent actual native first source growth welcome.
//! Genuine current prior-zero designation; normal first active C4 and same-day retained views.
//! No conversion, progression, attachment claim, source state import or generic permission.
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
            entry.enabled = enabled && entry.id == 2107;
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
    assert_eq!(next.enabled(2107), enabled);
    assert!(next.events.iter().any(|e| e.id == 2403 && !e.enabled));
    assert!(
        next.events
            .iter()
            .any(|e| e.id == 2107 && e.start_utc.is_none() && e.end_utc.is_none())
    );
    assert!(next.events.iter().all(|e| !e.enabled || e.id == 2107));
}

const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
const NAME: &str = "成长指定证";
fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(profile, NAME).unwrap()
}
#[test]
fn actual_growth_welcome_fixture_name_encoding() {
    let name = fixture_name();
    assert!(name.raw().len() == 10 && name.decoded() == NAME);
}

const SOURCE_ACTUAL_HEAD: &str = "a3b6424d318c96f2e597dfdcf192ccf0519abc95";
const SOURCE_ACTUAL_RUN: &str = "52780790484";
const SOURCE_ACTUAL_JOB: &str = "163368867294";
fn now_s() -> i64 {
    i64::try_from(SystemHostClock.unix_millis().unwrap() / 1000).unwrap()
}
fn service_day() -> i32 {
    dof100_native_host::journey::service_day(now_s()).unwrap()
}
fn private_root(path: &std::path::Path) {
    let root = PathBuf::from(std::env::var("RUNNER_TEMP").unwrap());
    assert!(root.is_absolute() && root.canonicalize().unwrap() == root);
    assert!(
        std::fs::symlink_metadata(&root)
            .unwrap()
            .file_type()
            .is_dir()
    );
    assert!(
        path.is_absolute()
            && path.canonicalize().unwrap() == path
            && path.parent() == Some(root.as_path())
    );
    let suffix = path
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .strip_prefix("growth-welcome-native-")
        .unwrap();
    assert!(suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric()));
    let metadata = std::fs::symlink_metadata(path).unwrap();
    assert!(metadata.file_type().is_dir());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(metadata.permissions().mode() & 0o7777, 0o700);
    }
    #[cfg(not(unix))]
    panic!("private Unix directory required");
}
fn exit(client: &mut Client) {
    client.send(3, &[0]);
    let ack = client.frame();
    assert!(ack[0] == 1 && op(&ack) == 3 && ack[16..] == [1, 0, 0, 0, 0]);
    let mut one = [0; 1];
    assert_eq!(client.stream.read(&mut one).unwrap(), 0);
}
#[test]
#[ignore = "requires actual approved source-proven private native owned isolated MySQL/TCP; targeted only"]
fn actual_native_own_growth_first_welcome() {
    let env = |key| std::env::var(key).unwrap();
    assert!(
        env("A032_PRIOR_ZERO_SOURCE_ACTUAL_HEAD") == SOURCE_ACTUAL_HEAD
            && env("A032_PRIOR_ZERO_SOURCE_ACTUAL_RUN") == SOURCE_ACTUAL_RUN
            && env("A032_PRIOR_ZERO_SOURCE_ACTUAL_JOB") == SOURCE_ACTUAL_JOB
            && env("SOURCE_COMMIT") == SOURCE
    );
    assert_eq!(
        env("A030_SOURCE_ACTUAL_HEAD"),
        "e8d67b059a851833c4b59c7a041031e7f9692053"
    );
    assert_eq!(env("A030_SOURCE_ACTUAL_RUN"), "52776504117");
    assert_eq!(env("A030_SOURCE_ACTUAL_JOB"), "163354266524");
    assert_eq!(
        env("A030_PRIOR_NATIVE_HEAD"),
        "382fd6614702b19ef436b2732ddc328a6cb33ef0"
    );
    assert_eq!(env("A030_PRIOR_NATIVE_RUN"), "52903130987");
    assert_eq!(env("A030_PRIOR_NATIVE_JOB"), "163782459794");
    let database = env("A030_WELCOME_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a030_welcome_native_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let db_user = env("RUST_AUTH_TEST_USER");
    assert!(
        db_user
            .strip_prefix("audit_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let db_password = env("RUST_AUTH_TEST_PASSWORD");
    assert!(generated_hex(&db_password, 48));
    let owner = env("A030_WELCOME_NATIVE_OWNER");
    let password = env("A030_WELCOME_NATIVE_PASSWORD");
    let mac = env("A030_WELCOME_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A030_WELCOME_NATIVE_PRIVATE"));
    private_root(&private);
    let real_day = service_day();
    assert_eq!(
        dof100_native_host::journey::service_day(now_s() + 240).unwrap(),
        real_day
    );
    let file = private.join("native-a032-prior-zero-activities.json");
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
            (now / 1000) as i64
        )
        .unwrap()
        .status,
        200
    );
    let row = store
        .create_character(&owner, &fixture_name(), 2, 1, 50, (now / 1000) as i64)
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
    let connect = || {
        assert_eq!(
            auth.login(
                &serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac}))
                    .unwrap(),
                SystemHostClock.unix_millis().unwrap()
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
        assert!(
            client
                .exchange(1, &login)
                .iter()
                .any(|f| f[0] == 1 && op(f) == 1 && f[16] == 1)
        );
        let roster = client.exchange(8, &[]);
        assert!(roster.iter().any(|f| f[0] == 0 && op(f) == 2));
        client
    };
    let mut initial_owner = connect();
    ordinary_closed_ready(&mut initial_owner, row.id, &mut sql);
    exit(&mut initial_owner);
    let baseline = capture(&mut sql);
    let mut client = connect();
    assert!(capture(&mut sql) == baseline);
    assert_eq!((baseline.accounts.len(), baseline.roles.len()), (1, 1));
    let account: Value = serde_json::from_str(&baseline.accounts[0]).unwrap();
    assert!(account["Id"].as_str() == Some(owner.as_str()));
    let durable: CharacterRecord = serde_json::from_str(&baseline.roles[0]).unwrap();
    assert!(
        durable.id == row.id
            && durable.account_id == owner
            && durable.level == 1
            && durable.job == 2
            && durable.slot == 0
    );
    let own_state = durable.state().unwrap();
    assert_eq!(own_state["grow_type"], 1);
    assert!(own_state.get("cera").is_none_or(|v| v.as_i64() == Some(0)));
    assert!(
        serde_json::from_str::<Value>(&baseline.world.1).unwrap()["BladeSong"]
            .as_object()
            .unwrap()
            .is_empty()
    );
    let globals: Value = serde_json::from_str(&baseline.world.1).unwrap();
    let wallet = globals["AccountCera"].as_object().unwrap();
    let adventure = globals["AdventureAccounts"].as_object().unwrap();
    assert!(wallet.len() == 1 && wallet.get(&owner).and_then(Value::as_i64) == Some(0));
    assert!(
        adventure.len() == 1
            && adventure
                .get(&owner)
                .is_some_and(|own| own["LoginDay"] == real_day && own["LoginDays"] == 1)
    );
    configure(&control, true);
    assert!(capture(&mut sql) == baseline);
    let began = now_s();
    response(&client.exchange(681, &request(0)), true);
    let after = capture(&mut sql);
    first_registration(&baseline, &after, &owner, row.id, began, now_s());
    let first_start = now_s();
    welcome_select(&mut client, row.id, true, true, &mut sql);
    let final_state = capture(&mut sql);
    verify_welcome(&after, &final_state, &owner, row.id, first_start, now_s());
    welcome_return(&mut client, &mut sql, &final_state);
    welcome_select(&mut client, row.id, true, false, &mut sql);
    assert!(capture(&mut sql) == final_state);
    configure(&control, false);
    assert!(capture(&mut sql) == final_state);
    exit(&mut client);
    drop(client);
    assert!(capture(&mut sql) == final_state);
    let mut fresh = connect();
    assert!(capture(&mut sql) == final_state);
    welcome_select(&mut fresh, row.id, false, false, &mut sql);
    assert!(capture(&mut sql) == final_state);
    configure(&control, true);
    welcome_return(&mut fresh, &mut sql, &final_state);
    welcome_select(&mut fresh, row.id, true, false, &mut sql);
    assert!(capture(&mut sql) == final_state);
    configure(&control, false);
    exit(&mut fresh);
    assert!(capture(&mut sql) == final_state);
    assert_eq!(service_day(), real_day);
    game.stop();
    assert!(capture(&mut sql) == final_state);
    println!(
        "NATIVE_A030_WELCOME_PASS source_run=52776504117 native_prior0_run=52903130987 actual_auth=3 actual_designation=1 own_first_unclaimed_welcome=1 actual_reselect_unchanged=2 actual_fresh_closed=1 source_receipt=1 no_conversion_progress_attachment_or_other_assets=true"
    );
}

fn request(index: u32) -> [u8; 16] {
    let mut body = [0u8; 16];
    body[..4].copy_from_slice(&368u32.to_le_bytes());
    body[4..8].copy_from_slice(&1u32.to_le_bytes());
    body[8..12].copy_from_slice(&index.to_le_bytes());
    body
}

fn response(frames: &[Vec<u8>], success: bool) {
    let relevant: Vec<_> = frames
        .iter()
        .filter(|f| (f[0] == 1 && op(f) == 681) || (f[0] == 0 && op(f) == 1588))
        .collect();
    let mut ack = vec![0u8; if success { 45 } else { 47 }];
    if success {
        ack[0] = 1;
        ack[1..5].copy_from_slice(&368u32.to_le_bytes());
        assert_eq!(relevant.len(), 2);
        assert!(
            relevant[0][0] == 0
                && op(relevant[0]) == 1588
                && relevant[0][15] == 0
                && relevant[0][16..] == [0, 1, 0, 0, 0, 0, 1, 0, 0]
        );
    } else {
        ack[1..3].copy_from_slice(&19u16.to_le_bytes());
        ack[3..7].copy_from_slice(&368u32.to_le_bytes());
        assert_eq!(relevant.len(), 1);
    }
    let last = relevant.last().unwrap();
    assert!(last[0] == 1 && op(last) == 681 && last[15] == 0 && last[16..] == ack);
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 99 | 14 | 53 | 1589 | 2085 | 1587))
    );
}

fn first_registration(
    before: &Snapshot,
    after: &Snapshot,
    owner: &str,
    role: u16,
    began: i64,
    ended: i64,
) {
    assert_eq!(after.world.0, before.world.0 + 1);
    assert!(
        before.accounts == after.accounts
            && before.roles == after.roles
            && before.docs == after.docs
    );
    let mut old: Value = serde_json::from_str(&before.world.1).unwrap();
    let new: Value = serde_json::from_str(&after.world.1).unwrap();
    let prior = old["BladeSong"].as_object().unwrap();
    let next = new["BladeSong"].as_object().unwrap();
    assert!(prior.is_empty() && next.len() == 1);
    let actual = &next[owner];
    let at = actual["RegisteredAt"].as_i64().unwrap();
    assert!((began..=ended).contains(&at));
    let expected = json!({
        "AccountId":owner,"Revision":1,"CharId":role,"RosterIndex":0,"InitialLevel":1,
        "RegisteredAt":at,"RequiresAccelerationChoice":true,"AccelerationConfirmed":false,
        "AccelerationPrompt":0,"AccelerationGuideManual":false,"AdditionalCharacters":null,
        "FirstRewardSent":false,"GrowthWelcomePending":true,"GuidePreference":false,
        "InfoFirstPending":true,"ClaimedLevelReward":0,
        "Missions":(0..100).map(|id|json!({"Id":id,"Progress":0,"Claimed":false})).collect::<Vec<_>>(),
        "MissionDay":"","MissionWeek":"","GrowthEntryDay":"","GrowthEntries":{},
        "TrainLevel":0,"TrainExp":0,"BadgeExchanges":[]
    });
    assert!(actual == &expected);
    old["BladeSong"][owner] = expected;
    // Source #714 actual first prior existing own wallet must remain
    // exactly unchanged. No missing-key normalization or actual grant.
    let prior_wallet = old["AccountCera"].as_object().unwrap();
    let next_wallet = new["AccountCera"].as_object().unwrap();
    assert!(prior_wallet.len() == 1 && prior_wallet.get(owner).and_then(Value::as_i64) == Some(0));
    assert!(prior_wallet == next_wallet);
    assert!(old == new);
}

fn ordinary_closed_ready(client: &mut Client, role: u16, sql: &mut Conn) {
    let selected = client.exchange(4, &[0, 0]);
    assert!(
        selected
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    assert!(selected.iter().any(|f| f[0] == 0 && op(f) == 1));
    assert!(
        !selected
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 1589 | 2085))
    );
    let before = capture(sql);
    let ready = client.exchange(1715, &[0; 16]);
    assert!(
        ready
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1715 && f[16..] == [1, 0, 0, 0, 0])
    );
    assert!(
        !ready
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 1589 | 2085))
    );
    assert!(selected.iter().chain(&ready).any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == role
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
    assert!(capture(sql) == before);
}

fn expected_welcome_feedback(kind: u8) -> Vec<u8> {
    let bytes = [
        179, 201, 179, 164, 188, 211, 203, 217, 32, 161, 164, 32, 214, 184, 182, 168, 189, 199,
        201, 171, 32, 161, 164, 32, 179, 201, 179, 164, 188, 211, 203, 217, 189, 199, 201, 171,
        215, 168, 207, 237, 192, 241, 186, 208, 32, 161, 193, 49, 32, 210, 209, 188, 196, 181, 189,
        181, 177, 199, 176, 189, 199, 201, 171, 211, 202, 207, 228, 163, 172, 199, 235, 178, 233,
        202, 213, 184, 189, 188, 254, 161, 163,
    ];
    let mut body = vec![kind];
    body.extend((bytes.len() as u32).to_le_bytes());
    body.extend(bytes);
    body
}
fn plain_body(frame: &[u8], length: usize) -> Vec<u8> {
    let body = if frame[15] == 0 {
        frame[16..].to_vec()
    } else {
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(&frame[16..])
            .take((length + 1) as u64)
            .read_to_end(&mut out)
            .unwrap();
        out
    };
    assert_eq!(body.len(), length);
    body
}
fn welcome_select(client: &mut Client, role: u16, active: bool, first: bool, sql: &mut Conn) {
    let selected = client.exchange(4, &[0, 0]);
    assert!(
        selected
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    let panels: Vec<_> = selected
        .iter()
        .filter(|f| f[0] == 0 && matches!(op(f), 1589 | 2085))
        .collect();
    if active {
        let offers: Vec<_> = selected
            .iter()
            .filter(|f| f[0] == 0 && matches!(op(f), 1605 | 1606))
            .collect();
        assert_eq!(offers.len(), 2);
        assert_eq!(op(offers[0]), 1605);
        assert_eq!(op(offers[1]), 1606);
        assert_eq!(plain_body(offers[0], 14), [0; 14]);
        assert_eq!(plain_body(offers[1], 12), [0; 12]);
        assert_eq!(panels.len(), 2);
        assert_eq!(op(panels[0]), 1589);
        assert_eq!(op(panels[1]), 2085);
        let mut info = vec![0; 43];
        info[0] = 1;
        info[4] = u8::from(!first);
        assert_eq!(plain_body(panels[0], 43), info);
        assert_eq!(plain_body(panels[1], 808), vec![0; 808]);
    } else {
        assert!(panels.is_empty());
    }
    let feedback_positions: Vec<_> = selected
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            f[0] == 0
                && op(f) == 488
                && f[15] == 0
                && [expected_welcome_feedback(2), expected_welcome_feedback(3)]
                    .iter()
                    .any(|b| f[16..] == b[..])
        })
        .map(|(i, _)| i)
        .collect();
    if first {
        let alarm = selected
            .iter()
            .position(|f| f[0] == 0 && op(f) == 99 && f[15] == 0 && f[16..] == [1, 0])
            .expect("actual welcome alarm");
        assert_eq!(feedback_positions.len(), 2);
        assert!(
            alarm < feedback_positions[0]
                && feedback_positions[0] < feedback_positions[1]
                && feedback_positions[1]
                    < selected
                        .iter()
                        .position(|f| f[0] == 0 && op(f) == 1589)
                        .unwrap()
        );
        assert_eq!(
            selected[feedback_positions[0]][16..],
            expected_welcome_feedback(2)
        );
        assert_eq!(
            selected[feedback_positions[1]][16..],
            expected_welcome_feedback(3)
        );
    } else {
        assert!(feedback_positions.is_empty());
    }
    let retained = capture(sql);
    let ready = client.exchange(1715, &[0; 16]);
    assert!(
        ready
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1715 && f[16..] == [1, 0, 0, 0, 0])
    );
    assert!(
        !ready
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 1589 | 2085))
    );
    assert!(selected.iter().chain(&ready).any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == role
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
    assert!(capture(sql) == retained);
}
fn welcome_return(c: &mut Client, sql: &mut Conn, final_state: &Snapshot) {
    let out = c.exchange(7, &[]);
    assert!(
        out.iter()
            .any(|f| f[0] == 1 && op(f) == 7 && f[16..] == [1, 0, 0, 0, 0])
    );
    assert!(out.iter().any(|f| f[0] == 0 && op(f) == 2));
    assert!(capture(sql) == *final_state);
}
fn verify_welcome(
    before: &Snapshot,
    after: &Snapshot,
    owner: &str,
    role: u16,
    began: i64,
    ended: i64,
) {
    assert_eq!(after.world.0, before.world.0 + 2);
    assert!(before.accounts == after.accounts && before.roles == after.roles);
    let mut old: Value = serde_json::from_str(&before.world.1).unwrap();
    let own = &mut old["BladeSong"][owner];
    assert_eq!(own["Revision"], 1);
    assert_eq!(own["FirstRewardSent"], false);
    assert_eq!(own["GrowthWelcomePending"], true);
    assert_eq!(own["InfoFirstPending"], true);
    own["Revision"] = json!(3);
    own["FirstRewardSent"] = json!(true);
    own["GrowthWelcomePending"] = json!(false);
    own["InfoFirstPending"] = json!(false);
    assert!(old == serde_json::from_str::<Value>(&after.world.1).unwrap());
    let (rev, mut expected) = match before.docs.as_slice() {
        [] => (
            0,
            json!({"NextId":1,"Listings":[],"Bids":[],"History":[],"Mails":[],"GmDeliveries":{},"StoryCardDeliveries":[],"DevilHelperDeliveries":{},"Level100Deliveries":[],"BladeSongDeliveries":{},"AssaultGiftDays":{},"Festivals":{},"BotGoldPool":5000000000i64,"BotDailySpent":0,"BotDailyDate":"","BotListedCount":0,"BotBoughtCount":0}),
        ),
        [(key, r, raw)] if key == "auction-mailbox" => (*r, serde_json::from_str(raw).unwrap()),
        _ => panic!("exact original empty doc prior"),
    };
    assert_eq!(expected["NextId"], 1);
    assert_eq!(expected["Mails"], json!([]));
    assert_eq!(expected["BladeSongDeliveries"], json!({}));
    let [(key, actual_rev, raw)] = after.docs.as_slice() else {
        panic!("one own welcome document")
    };
    assert_eq!(key, "auction-mailbox");
    assert_eq!(*actual_rev, rev + 1);
    let actual: Value = serde_json::from_str(raw).unwrap();
    let created = actual["Mails"][0]["CreatedAt"].as_i64().unwrap();
    let expires = actual["Mails"][0]["ExpiresAt"].as_i64().unwrap();
    assert!(began <= created && created <= expires - 30 * 86400 && expires - 30 * 86400 <= ended);
    let mail = json!({"Id":1,"ToCharId":role,"ToAccount":owner,"Sender":"成长加速作战！","Title":"成长加速作战！","Body":"[成长加速作战！]活动奖励已送达， 请注意查收。","Gold":0,"Cera":0,"Items":[{"RawItem":null,"Transfer":null,"ItemId":490025807,"Count":1,"Claimed":false}],"CreatedAt":created,"ExpiresAt":expires,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false});
    expected["NextId"] = json!(2);
    expected["BladeSongDeliveries"][format!("{owner}/welcome")] = json!("");
    expected["Mails"] = json!([mail]);
    assert!(expected == actual);
}
