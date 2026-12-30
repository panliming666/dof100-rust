//! F213-F217 future actual isolated ordinary owner no-input refusals.
//! No source state import, runtime registration, generic visibility, positive craft or funding.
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
use serde_json::json;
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
const SCOPE: &str =
    "F213-F217 original current ordinary no held jade/compass or placement refusal only";
const CASES: [(&str, u16); 5] = [
    ("odd-compound", 1783),
    ("odd-seal", 1784),
    ("compass-compound", 1822),
    ("compass-fusion", 1823),
    ("funding-no-preview", 1891),
];
const PHASES: [(&str, bool); 4] = [
    ("closed-craft", false),
    ("active-craft", true),
    ("reclosed-craft", false),
    ("fresh-closed-craft", false),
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
    case: String,
    opcode: u16,
    enabled: bool,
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
    assert!(fs::symlink_metadata(root).unwrap().file_type().is_dir());
    let suffix = path
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .strip_prefix(prefix)
        .unwrap();
    assert!(suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric()));
    let meta = fs::symlink_metadata(path).unwrap();
    assert!(meta.file_type().is_dir() && meta.permissions().mode() & 0o777 == 0o700);
}
fn receipt(head: &str, today: i32) -> Receipt {
    let private = PathBuf::from(std::env::var("F213_GROUP_SOURCE_PRIVATE").unwrap());
    private_dir(&private, "miang-preview-refusal-");
    let path = private.join("group-source-receipt.json");
    let meta = fs::symlink_metadata(&path).unwrap();
    assert!(
        meta.file_type().is_file()
            && meta.nlink() == 1
            && meta.permissions().mode() & 0o777 == 0o600
            && meta.len() <= 16384
    );
    let file = File::open(&path).unwrap();
    let opened = file.metadata().unwrap();
    assert!(
        opened.is_file()
            && opened.nlink() == 1
            && opened.permissions().mode() & 0o777 == 0o600
            && opened.len() == meta.len()
            && (opened.dev(), opened.ino()) == (meta.dev(), meta.ino())
    );
    assert_eq!(path.canonicalize().unwrap(), path);
    let mut data = Vec::new();
    file.take(16385).read_to_end(&mut data).unwrap();
    let expected = std::env::var("F213_GROUP_SOURCE_RECEIPT_SHA256").unwrap();
    assert!(data.len() <= 16384 && generated_hex(&expected, 64) && digest(&data) == expected);
    let value: Receipt = serde_json::from_slice(&data).unwrap();
    assert_eq!(value.source_commit, SOURCE);
    assert_eq!(value.rust_commit, head);
    assert_eq!(value.service_day, today);
    assert_eq!(value.scope, SCOPE);
    assert_eq!(value.cases.len(), 20);
    for (index, case) in value.cases.iter().enumerate() {
        let (phase, enabled) = PHASES[index / 5];
        let (label, opcode) = CASES[index % 5];
        assert_eq!(
            (&case.case, case.opcode, case.enabled),
            (&format!("{phase}-{label}"), opcode, enabled)
        );
        let funding = opcode == 1891;
        assert_eq!(
            case.frames.len(),
            if enabled {
                1
            } else if funding {
                4
            } else {
                3
            }
        );
        let mut i = 0;
        if funding && !enabled {
            let f = &case.frames[i];
            assert_eq!((f.category, f.opcode, f.body_length), (0, 1927, 1));
            assert_eq!(f.sha256, digest(&[1]));
            i += 1;
        }
        let f = &case.frames[i];
        let ack: Vec<u8> = if funding {
            vec![0, 19, 0]
        } else {
            [&[1][..], &4u32.to_le_bytes(), &(-1i32).to_le_bytes()].concat()
        };
        assert_eq!(
            (f.category, f.opcode, f.body_length),
            (1, opcode, ack.len())
        );
        assert_eq!(f.sha256, digest(&ack));
        i += 1;
        if !enabled {
            for (j, f) in case.frames[i..].iter().enumerate() {
                assert_eq!((f.category, f.opcode), (0, 488));
                assert!(f.body_length > 5 && f.body_length <= 1005 && generated_hex(&f.sha256, 64));
                assert_eq!(f.sha256, value.cases[0].frames[1 + j].sha256);
                assert_eq!(f.body_length, value.cases[0].frames[1 + j].body_length);
            }
            assert_ne!(case.frames[i].sha256, case.frames[i + 1].sha256);
        }
    }
    value
}
fn exact_case(frames: &[Vec<u8>], source: &Refusal) {
    // Source case receipt excludes barrier; every actual packet here must
    // be a source-proven denial or empty preview. No later room/award.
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
fn configure(control: &ActivityControl, enabled: bool) {
    let old = control.read().unwrap();
    let changes = old
        .events
        .iter()
        .cloned()
        .map(|mut entry| {
            entry.enabled = enabled && entry.id == 2535;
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
    assert_eq!(next.master_enabled, enabled);
    assert_eq!(next.enabled(2535), enabled);
    assert!(
        next.events
            .iter()
            .all(|e| e.enabled == (enabled && e.id == 2535))
    );
    assert!(next.events.iter().any(|e| e.id == 2403 && !e.enabled));
    assert!(
        next.events
            .iter()
            .any(|e| e.id == 2535 && e.start_utc.is_none() && e.end_utc.is_none())
    );
}
fn no_inputs(image: &Snapshot, owner: &str, id: u16) {
    assert_eq!((image.accounts.len(), image.roles.len()), (1, 1));
    let row: CharacterRecord = serde_json::from_str(&image.roles[0]).unwrap();
    assert_eq!(
        (
            row.id,
            row.account_id.as_str(),
            row.level,
            row.job,
            row.slot
        ),
        (id, owner, 1, 2, 0)
    );
    let state = row.state().unwrap();
    assert_eq!(state["grow_type"], 1);
    for field in ["miang_compasses", "jade_inventory"] {
        let held = &state[field];
        assert!(held.is_null() || held.as_array().is_some_and(Vec::is_empty));
    }
}
struct OwnLogin<'a> {
    auth: &'a AuthService<NativeMysqlStore>,
    address: SocketAddr,
    owner: &'a str,
    password: &'a str,
    mac: &'a str,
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
        select.extend(client.ready());
        // Existing actual own C4/C1715 empty compass bag and current ordinary
        // Town location are observed, not synthesized as a source preview.
        assert!(
            select
                .iter()
                .any(|f| f[0] == 0 && op(f) == 13 && f[15] == 0 && f[16..] == [48, 0, 0])
        );
        assert!(
            select
                .iter()
                .any(|f| f[0] == 0 && op(f) == 13 && f[15] == 0 && f[16..] == [47, 0, 0])
        );
        assert!(select.iter().any(|f| f[0] == 0
            && op(f) == 23
            && f[15] == 0
            && f.len() >= 23
            && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
            && f[22] == 1));
        assert!(!select.iter().any(|f| f[0] == 0 && matches!(op(f), 28 | 29)));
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
fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let name = dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(
        profile,
        "司南拒绝证",
    )
    .unwrap();
    assert_eq!(name.raw().len(), 10);
    assert_eq!(name.decoded(), "司南拒绝证");
    name
}
#[test]
fn native_miang_craft_refusal_fixture_name_preflight() {
    let _ = fixture_name();
}
#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_miang_no_input_craft_refusals() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("F213_GROUP_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_f213_group_native_")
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
    let owner = env("F213_GROUP_NATIVE_OWNER");
    let password = env("F213_GROUP_NATIVE_PASSWORD");
    let mac = env("F213_GROUP_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("F213_GROUP_NATIVE_PRIVATE"));
    private_dir(&private, "miang-craft-native-");
    let head = env("RUST_COMMIT");
    assert!(generated_hex(&head, 40));
    assert_eq!(
        env("SOURCE_COMMIT"),
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let today = day();
    let source = receipt(&head, today);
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
    };
    let id = row.id;
    let mut client = login.enter();
    let baseline = capture(&mut sql);
    no_inputs(&baseline, &owner, id);
    // The actual owner has never placed a positive preview or entered a
    // run. Only these exact negative commands follow.
    for (index, case) in source.cases.iter().enumerate() {
        if matches!(index, 5 | 10) {
            configure(&control, index == 5);
            let pulse = client.ready();
            // Original C1715 source active alias is context, not this
            // native no-input craft refusal parity claim: no task to open generic N108.
            assert!(
                !pulse
                    .iter()
                    .any(|f| f[0] == 0 && matches!(op(f), 14 | 28 | 29 | 99))
            );
            assert!(baseline == capture(&mut sql));
        }
        if index == 15 {
            clean_exit(client);
            assert!(baseline == capture(&mut sql));
            client = login.enter();
            assert!(baseline == capture(&mut sql));
        }
        // Exact fixed source request. Inputs are genuinely absent;
        // no material, asset, placed preview or price authority is asserted.
        let body = match case.opcode {
            1783 => [
                &[0][..],
                &0i32.to_le_bytes(),
                &0i32.to_le_bytes(),
                &1i32.to_le_bytes(),
                &0i32.to_le_bytes(),
                &0i32.to_le_bytes(),
            ]
            .concat(),
            1784 | 1823 => vec![0; 12],
            1822 => (0i32..4)
                .flat_map(|slot| [slot.to_le_bytes(), 0i32.to_le_bytes()].concat())
                .collect::<Vec<_>>(),
            1891 => vec![0; 4],
            _ => unreachable!(),
        };
        let frames = client.exchange(case.opcode, &body);
        exact_case(&frames, case);
        assert_eq!(day(), today);
        let current = capture(&mut sql);
        assert!(
            baseline == current,
            "no-input craft or funding refusal changed physical state"
        );
        no_inputs(&current, &owner, id);
    }
    clean_exit(client);
    game.stop();
    assert_eq!(day(), today);
    let final_state = capture(&mut sql);
    assert!(baseline == final_state);
    no_inputs(&final_state, &owner, id);
    println!(
        "NATIVE_F213_F217_MIANG_NO_INPUT_REFUSAL_PASS actual_auth=2 exact_source_cases=20 closed=15 active=5 no_jades_compasses_preview_funding_run=true no_player_write=true"
    );
}
