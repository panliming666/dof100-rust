//! F187 future isolated native current-owner source closed Gabriel refusal.
//! No runtime registration, quote/encounter, payment, grant or source state import.
//! Actual current native C1800 intro is required, not a seeded prerequisite.
use dof100_native_host::{
    activity_control::ActivityControl,
    auth::{AuthService, PendingLogins},
    auth_http::{HostClock, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    journey_schedule::JourneySchedule,
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    os::unix::fs::{MetadataExt, PermissionsExt},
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
const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
const SCOPE: &str = "F187 source closed default shop refusal only";
const CASES: [(&str, u16); 6] = [
    ("closed-buy", 1803),
    ("closed-close", 1804),
    ("closed-buy-repeat", 1803),
    ("closed-close-repeat", 1804),
    ("fresh-closed-buy", 1803),
    ("fresh-closed-close", 1804),
];
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Receipt {
    source_commit: String,
    rust_commit: String,
    service_day: i32,
    scope: String,
    cases: Vec<Refusal>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Refusal {
    stage: String,
    opcode: u16,
    frames: Vec<FrameDigest>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct FrameDigest {
    category: u8,
    opcode: u16,
    body_length: usize,
    sha256: String,
}
fn digest(body: &[u8]) -> String {
    format!("{:x}", Sha256::digest(body))
}
fn day() -> i32 {
    dof100_native_host::journey::service_day((SystemHostClock.unix_millis().unwrap() / 1000) as i64)
        .unwrap()
}
fn private_dir(path: &std::path::Path, prefix: &str) {
    let root = PathBuf::from(std::env::var("RUNNER_TEMP").unwrap());
    assert!(root.is_absolute() && path.is_absolute() && path.parent() == Some(root.as_path()));
    assert_eq!(root.canonicalize().unwrap(), root);
    assert_eq!(path.canonicalize().unwrap(), path);
    let meta = fs::symlink_metadata(path).unwrap();
    assert!(fs::symlink_metadata(root).unwrap().file_type().is_dir());
    assert!(meta.file_type().is_dir() && meta.permissions().mode() & 0o777 == 0o700);
    let suffix = path
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .strip_prefix(prefix)
        .unwrap();
    assert!(suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric()));
}
fn source_receipt(head: &str, today: i32) -> Receipt {
    let private = PathBuf::from(std::env::var("F187_SOURCE_PRIVATE").unwrap());
    private_dir(&private, "arad-gabriel-closed-");
    let path = private.join("gabriel-closed-receipt.json");
    let meta = fs::symlink_metadata(&path).unwrap();
    assert!(
        meta.file_type().is_file()
            && meta.nlink() == 1
            && meta.permissions().mode() & 0o777 == 0o600
            && meta.len() <= 8192
    );
    let file = File::open(&path).unwrap();
    let actual = file.metadata().unwrap();
    assert!(
        actual.is_file()
            && actual.nlink() == 1
            && actual.permissions().mode() & 0o777 == 0o600
            && (actual.ino(), actual.dev()) == (meta.ino(), meta.dev())
    );
    assert_eq!(path.canonicalize().unwrap(), path);
    let mut bytes = Vec::new();
    file.take(8193).read_to_end(&mut bytes).unwrap();
    let expected = std::env::var("F187_SOURCE_RECEIPT_SHA256").unwrap();
    assert!(bytes.len() <= 8192 && generated_hex(&expected, 64) && digest(&bytes) == expected);
    let receipt: Receipt = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(receipt.source_commit, SOURCE);
    assert_eq!(receipt.rust_commit, head);
    assert_eq!(receipt.service_day, today);
    assert_eq!(receipt.scope, SCOPE);
    assert_eq!(receipt.cases.len(), CASES.len());
    for (case, (stage, opcode)) in receipt.cases.iter().zip(CASES) {
        assert_eq!((case.stage.as_str(), case.opcode), (stage, opcode));
        assert_eq!(case.frames.len(), if opcode == 1803 { 3 } else { 1 });
        assert_eq!(
            (
                case.frames[0].category,
                case.frames[0].opcode,
                case.frames[0].body_length
            ),
            (1, opcode, 3)
        );
        assert_eq!(case.frames[0].sha256, digest(&[0, 1, 0]));
        for frame in &case.frames[1..] {
            assert_eq!((frame.category, frame.opcode), (0, 488));
            assert!(
                frame.body_length > 5
                    && frame.body_length <= 1005
                    && generated_hex(&frame.sha256, 64)
            );
        }
        if opcode == 1803 {
            assert_eq!(case.frames[1].body_length, case.frames[2].body_length);
            assert_ne!(case.frames[1].sha256, case.frames[2].sha256);
            for index in 1..3 {
                assert_eq!(
                    case.frames[index].sha256,
                    receipt.cases[0].frames[index].sha256
                );
                assert_eq!(
                    case.frames[index].body_length,
                    receipt.cases[0].frames[index].body_length
                );
            }
        }
    }
    receipt
}
fn exact_denial(frames: &[Vec<u8>], source: &Refusal) {
    assert_eq!(frames.len(), source.frames.len());
    for (actual, expected) in frames.iter().zip(&source.frames) {
        assert_eq!(
            (actual[0], op(actual), actual[15]),
            (expected.category, expected.opcode, 0)
        );
        assert_eq!(actual.len() - 16, expected.body_length);
        assert_eq!(digest(&actual[16..]), expected.sha256);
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
fn configure(control: &ActivityControl) {
    let old = control.read().unwrap();
    let changes = old
        .events
        .iter()
        .cloned()
        .map(|mut entry| {
            entry.enabled = false;
            entry
        })
        .collect::<Vec<_>>();
    let next = control
        .update_validated(old.revision, true, &changes, |candidate| {
            let raw = serde_json::to_string(candidate).map_err(std::io::Error::other)?;
            JourneySchedule::from_shared_json(&raw).map(|_| ())
        })
        .unwrap();
    assert_eq!(next.revision, old.revision + 1);
    assert!(next.master_enabled && next.events.iter().all(|e| !e.enabled));
    assert!(next.events.iter().any(|e| e.id == 2403 && !e.enabled));
}
fn closed_account(
    image: &Snapshot,
    owner: &str,
    role_id: u16,
    today: i32,
    intro: bool,
) -> (Value, Value) {
    let world: Value = serde_json::from_str(&image.world.1).unwrap();
    let accounts = world["AdventureAccounts"].as_object().unwrap();
    assert_eq!(accounts.len(), 1);
    let account = &accounts[owner];
    let arad: Value = serde_json::from_str(account["AradState"].as_str().unwrap()).unwrap();
    let gabriel = &arad["Gabriel"];
    let roster = &arad["Roster"];
    let campaign = &arad["Campaign"];
    let campaign_day =
        i32::try_from((SystemHostClock.unix_millis().unwrap() / 1000 + 7200) / 86400).unwrap();
    assert_eq!(account["LoginDay"], today);
    assert_eq!(arad["Recruited"], false);
    assert_eq!(arad["FirstAdventure"], 0);
    assert!(arad.get("Current").is_some_and(Value::is_null));
    let heroes = roster["Heroes"].as_array().unwrap();
    assert_eq!(heroes.len(), 1);
    assert_eq!(heroes[0]["Id"], role_id);
    assert_eq!(heroes[0]["Grade"], 5);
    assert_eq!(heroes[0]["Job"], 9);
    assert_eq!(heroes[0]["Grow"], 1);
    for key in ["Mercenaries", "Presets"] {
        assert!(roster[key].as_array().unwrap().is_empty());
    }
    assert_eq!(campaign["Day"], campaign_day);
    assert_eq!(campaign["Week"], campaign_day / 7);
    assert_eq!(campaign["ConquerArea"], 0);
    for key in ["Runs", "Cleared", "SettledConquests"] {
        assert!(campaign[key].as_array().unwrap().is_empty());
    }
    for key in ["Claims", "RestCount", "RestUntil"] {
        assert!(campaign[key].as_object().unwrap().is_empty());
    }
    assert_eq!(arad["TutorialGift"], intro);
    assert_eq!(arad["ActivePlayer"], 0);
    assert!(arad["Campaign"]["Runs"].as_array().unwrap().is_empty());
    assert_eq!(gabriel["Day"], today);
    assert_eq!(gabriel["Opens"], 0);
    assert_eq!(gabriel["Item"], 0);
    assert_eq!(gabriel["Sold"], false);
    assert_eq!(account["Coins"], 0);
    assert_eq!(account["Materials"]["Ticket"], if intro { 10 } else { 0 });
    assert_eq!(day(), today);
    (world, arad)
}
struct OwnLogin<'a> {
    auth: &'a AuthService<NativeMysqlStore>,
    address: SocketAddr,
    owner: &'a str,
    password: &'a str,
    mac: &'a str,
    role_id: u16,
}
impl OwnLogin<'_> {
    fn enter(&self) -> Client {
        assert_eq!(
            self.auth
                .login(
                    &serde_json::to_vec(
                        &json!({"account":self.owner,"password":self.password,"mac":self.mac})
                    )
                    .unwrap(),
                    SystemHostClock.unix_millis().unwrap()
                )
                .unwrap()
                .status,
            200
        );
        let mut client = Client::connect(self.address);
        client.send(585, &[&[0; 8][..], self.mac.as_bytes()].concat());
        let mut login = (self.owner.len() as u32).to_le_bytes().to_vec();
        login.extend(self.owner.as_bytes());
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
        let mut select = client.select();
        assert!(select.iter().any(|f| f[0] == 0 && op(f) == 1880));
        select.extend(client.ready());
        let town = select
            .iter()
            .rev()
            .find(|f| f[0] == 0 && op(f) == 23)
            .expect("actual current own N23");
        assert_eq!((town.len(), town[15]), (29, 0));
        assert_eq!(
            u16::from_le_bytes(town[16..18].try_into().unwrap()),
            self.role_id
        );
        assert_eq!(u32::from_le_bytes(town[18..22].try_into().unwrap()), 38);
        assert_eq!(town[22], 1);
        client
    }
}
fn clean_exit(mut client: Client) {
    client.send(3, &[0]);
    let ack = client.frame();
    assert_eq!((ack[0], op(&ack)), (1, 3));
    assert_eq!(&ack[16..], &[1, 0, 0, 0, 0]);
    assert_eq!(client.stream.read(&mut [0; 1]).unwrap(), 0);
}
fn check_own_overview(client: &mut Client, id: u16, sql: &mut Conn, baseline: &Snapshot) {
    let frames = client.exchange(1395, &id.to_le_bytes());
    assert!(
        frames
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1395 && f[16] == 1)
    );
    assert!(frames.iter().any(|f| f[0] == 0 && op(f) == 1883));
    assert!(*baseline == capture(sql));
}
fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let name = dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(
        profile,
        "冒险观者",
    )
    .unwrap();
    assert_eq!(name.raw().len(), 8);
    assert_eq!(name.decoded(), "冒险观者");
    name
}
#[test]
fn native_gabriel_closed_fixture_name_preflight() {
    let _ = fixture_name();
}
#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_closed_gabriel_refusals() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("F187_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_f187_native_")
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
    let owner = env("F187_NATIVE_OWNER");
    let password = env("F187_NATIVE_PASSWORD");
    let mac = env("F187_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("F187_NATIVE_PRIVATE"));
    private_dir(&private, "arad-gabriel-native-");
    let head = env("RUST_COMMIT");
    assert!(generated_hex(&head, 40));
    assert_eq!(
        env("SOURCE_COMMIT"),
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let today = day();
    let source = source_receipt(&head, today);
    let file = private.join("native-activities.json");
    assert!(!file.exists());
    let control = ActivityControl::new(&file);
    configure(&control);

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
        .create_character(&owner, &name, 9, 0, 50, (now / 1000) as i64)
        .unwrap()
        .unwrap();
    assert_eq!((row.level, row.job, row.slot), (1, 9, 0));
    assert_eq!(row.state().unwrap()["grow_type"], 0);
    assert_eq!(row.account_id, owner);
    let role_id = row.id;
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
    let login = OwnLogin {
        auth: &auth,
        address,
        owner: &owner,
        password: &password,
        mac: &mac,
        role_id,
    };
    let mut preparing = login.enter();
    let before_intro = capture(&mut sql);
    assert_eq!(
        (before_intro.accounts.len(), before_intro.roles.len()),
        (1, 1)
    );
    let physical: CharacterRecord = serde_json::from_str(&before_intro.roles[0]).unwrap();
    assert_eq!(
        (
            physical.id,
            physical.account_id.as_str(),
            physical.job,
            physical.level,
            physical.slot
        ),
        (role_id, owner.as_str(), 9, 1, 0)
    );
    let (mut expected_world, mut expected_arad) =
        closed_account(&before_intro, &owner, role_id, today, false);
    // Only normal real existing native intro, never import the source
    // fixture/post-state or create a claimed welcome receipt in SQL.
    let intro = preparing.exchange(1800, &[0]);
    assert!(
        intro
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1800 && f[16..] == [1])
    );
    assert!(intro.iter().any(|f| f[0] == 0 && op(f) == 1880));
    assert!(intro.iter().any(|f| f[0] == 0 && op(f) == 1883));
    let after_intro = capture(&mut sql);
    let (actual_world, actual_arad) = closed_account(&after_intro, &owner, role_id, today, true);
    expected_arad["TutorialGift"] = json!(true);
    assert_eq!(expected_arad, actual_arad);
    expected_world["AdventureAccounts"][&owner]["Materials"]["Ticket"] = json!(10);
    expected_world["AdventureAccounts"][&owner]["AradState"] =
        actual_world["AdventureAccounts"][&owner]["AradState"].clone();
    assert_eq!(expected_world, actual_world);
    assert_eq!(before_intro.world.0 + 1, after_intro.world.0);
    assert!(
        before_intro.accounts == after_intro.accounts
            && before_intro.roles == after_intro.roles
            && before_intro.docs == after_intro.docs
    );
    clean_exit(preparing);
    let baseline = capture(&mut sql);
    assert!(baseline == after_intro);
    let mut active = login.enter();
    assert!(baseline == capture(&mut sql));
    check_own_overview(&mut active, role_id, &mut sql, &baseline);
    for (index, case) in source.cases.iter().enumerate() {
        if index == 4 {
            clean_exit(active);
            assert!(baseline == capture(&mut sql));
            active = login.enter();
            assert!(baseline == capture(&mut sql));
            check_own_overview(&mut active, role_id, &mut sql, &baseline);
        }
        let body = if case.opcode == 1803 {
            10319284u32.to_le_bytes().to_vec()
        } else {
            Vec::new()
        };
        let frames = active.exchange(case.opcode, &body);
        exact_denial(&frames, case);
        let current = capture(&mut sql);
        assert!(
            baseline == current,
            "closed shop refusal altered physical state"
        );
        let _ = closed_account(&current, &owner, role_id, today, true);
    }
    clean_exit(active);
    game.stop();
    let final_state = capture(&mut sql);
    assert!(baseline == final_state);
    let _ = closed_account(&final_state, &owner, role_id, today, true);
    println!(
        "NATIVE_F187_GABRIEL_CLOSED_PASS actual_auth=3 actual_intro=1 source_refusals_exact=6 private_feedback=6 no_shop_quote_encounter_payment_reward=true no_player_write=true"
    );
}
