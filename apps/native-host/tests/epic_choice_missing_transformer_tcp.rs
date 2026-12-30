//! A078 future actual same-run source/current owner missing-transformer refusal.
//! No transformation, synthetic gear/ticket, state import, RNG, reward or broader eligibility.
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
            entry.enabled = enabled && entry.id == 2636;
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
    assert_eq!(next.enabled(2636), enabled);
    assert!(next.events.iter().any(|e| e.id == 2403 && !e.enabled));
    assert!(
        next.events
            .iter()
            .all(|e| e.enabled == (enabled && e.id == 2636))
    );
}

const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
const NAME: &str = "史诗选择证";
fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(profile, NAME).unwrap()
}
#[test]
fn actual_fixture_name_encoding() {
    let name = fixture_name();
    assert!(name.raw().len() == 10 && name.decoded() == NAME);
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct SourceReceipt {
    source: String,
    native: String,
    day: i32,
    opcode: u16,
    output: u32,
    cases: Vec<SourceCase>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct SourceCase {
    stage: String,
    visible: bool,
    frames: Vec<SourceFrame>,
}
#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct SourceFrame {
    kind: u8,
    op: u16,
    length: usize,
    sha256: String,
}
const OUTPUT: u32 = 100100843;
fn service_day() -> i32 {
    dof100_native_host::journey::service_day((SystemHostClock.unix_millis().unwrap() / 1000) as i64)
        .unwrap()
}
#[cfg(unix)]
fn private_mode(meta: &std::fs::Metadata, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(meta.permissions().mode() & 0o7777, mode);
}
#[cfg(not(unix))]
fn private_mode(_: &std::fs::Metadata, _: u32) {
    panic!("private Unix receipt required");
}
fn source_receipt(private: &std::path::Path) -> (i32, Vec<Vec<SourceFrame>>) {
    let root = PathBuf::from(std::env::var("RUNNER_TEMP").unwrap());
    assert!(root.is_absolute() && root.canonicalize().unwrap() == root);
    assert!(
        std::fs::symlink_metadata(&root)
            .unwrap()
            .file_type()
            .is_dir()
    );
    assert!(
        private.is_absolute()
            && private.canonicalize().unwrap() == private
            && private.parent() == Some(root.as_path())
    );
    let suffix = private
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .strip_prefix("jar-shop-panel-")
        .unwrap();
    assert!(suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric()));
    let dm = std::fs::symlink_metadata(private).unwrap();
    assert!(dm.file_type().is_dir());
    private_mode(&dm, 0o700);
    let path = private.join("epic-choice-refusal.json");
    let fm = std::fs::symlink_metadata(&path).unwrap();
    assert!(fm.file_type().is_file() && fm.len() <= 8192);
    private_mode(&fm, 0o600);
    assert_eq!(path.canonicalize().unwrap(), path);
    let file = std::fs::File::open(&path).unwrap();
    let opened = file.metadata().unwrap();
    assert!(opened.is_file() && opened.len() <= 8192);
    private_mode(&opened, 0o600);
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        assert!(
            fm.nlink() == 1
                && opened.nlink() == 1
                && (fm.dev(), fm.ino()) == (opened.dev(), opened.ino())
        );
    }
    let mut bytes = Vec::new();
    file.take(8193).read_to_end(&mut bytes).unwrap();
    let expected = std::env::var("A078_SOURCE_RECEIPT_SHA256").unwrap();
    assert!(
        bytes.len() <= 8192
            && generated_hex(&expected, 64)
            && format!("{:x}", Sha256::digest(&bytes)) == expected
    );
    let receipt: SourceReceipt = serde_json::from_slice(&bytes).unwrap();
    let head = std::env::var("RUST_COMMIT").unwrap();
    assert!(generated_hex(&head, 40));
    assert!(
        receipt.source == SOURCE
            && std::env::var("SOURCE_COMMIT").unwrap() == SOURCE
            && receipt.native == head
            && receipt.day == service_day()
            && receipt.opcode == 1937
            && receipt.output == OUTPUT
            && receipt.cases.len() == 4
    );
    let stages = [
        "closed",
        "enabled-no-ticket",
        "enabled-repeat",
        "fresh-closed",
    ];
    let mut replies = Vec::new();
    let mut ack = [0u8; 12];
    ack[0] = 1;
    ack[1..5].copy_from_slice(&19i32.to_le_bytes());
    let ack_digest = format!("{:x}", Sha256::digest(ack));
    for (index, case) in receipt.cases.into_iter().enumerate() {
        assert!(case.stage == stages[index]);
        assert_eq!(case.visible, index == 1 || index == 2);
        assert!(case.frames.len() == 3);
        assert!(
            case.frames[0].kind == 1
                && case.frames[0].op == 1937
                && case.frames[0].length == 12
                && case.frames[0].sha256 == ack_digest
        );
        for f in &case.frames[1..] {
            assert!(
                f.kind == 0
                    && f.op == 488
                    && (6..=512).contains(&f.length)
                    && generated_hex(&f.sha256, 64)
            );
        }
        assert!(
            case.frames[1].length == case.frames[2].length
                && case.frames[1].sha256 != case.frames[2].sha256
        );
        replies.push(case.frames);
    }
    assert!(replies.iter().all(|r| r == &replies[0]));
    (receipt.day, replies)
}
fn empty_positions(before: &Snapshot, owner: &str, id: u16) -> [u16; 2] {
    assert_eq!(before.roles.len(), 1);
    let role: CharacterRecord = serde_json::from_str(&before.roles[0]).unwrap();
    assert!(
        role.account_id == owner
            && role.id == id
            && role.level == 1
            && role.job == 2
            && role.slot == 0
    );
    let state = role.state().unwrap();
    assert_eq!(state.get("grow_type").and_then(Value::as_u64), Some(1));
    let mut used = std::collections::BTreeSet::new();
    if !state["inventory"].is_null() {
        let items = state["inventory"].as_array().unwrap();
        for item in items {
            let fields = item.as_array().unwrap();
            assert!(fields.len() >= 3);
            let slot = u16::try_from(fields[0].as_u64().unwrap()).unwrap();
            let item_id = fields[1].as_i64().unwrap();
            assert!(item_id > 0 && fields[2].as_i64().is_some_and(|n| n > 0));
            assert!(!matches!(item_id, 490026070 | 490026071));
            assert!(used.insert(slot));
        }
    }
    let now = i64::try_from(SystemHostClock.unix_millis().unwrap() / 1000).unwrap();
    let effective = dof100_native_host::period_inventory::effective_inventory(&state, now);
    let mut visible = std::collections::BTreeSet::new();
    for (slot, item, count) in effective {
        assert!(!matches!(item, 490026070 | 490026071) && count > 0);
        assert!(visible.insert(u16::try_from(slot).unwrap()));
    }
    let slots: Vec<u16> = (1..=128).filter(|s| !visible.contains(s)).take(2).collect();
    assert!(slots.iter().all(|s| !used.contains(s)));
    slots.try_into().unwrap()
}
fn refuse_epic(
    client: &mut Client,
    sql: &mut Conn,
    owner: &str,
    id: u16,
    day: i32,
    expected: &[SourceFrame],
) {
    let before = capture(sql);
    let slots = empty_positions(&before, owner, id);
    let mut request = [0u8; 9];
    request[1..3].copy_from_slice(&slots[0].to_le_bytes());
    request[3..5].copy_from_slice(&slots[1].to_le_bytes());
    request[5..9].copy_from_slice(&OUTPUT.to_le_bytes());
    let frames = client.exchange(1937, &request);
    let filtered: Vec<SourceFrame> = frames
        .iter()
        .filter(|f| (f[0] == 1 && op(f) == 1937) || (f[0] == 0 && op(f) == 488))
        .map(|f| {
            assert_eq!(f[15], 0);
            SourceFrame {
                kind: f[0],
                op: op(f),
                length: f.len() - 16,
                sha256: format!("{:x}", Sha256::digest(&f[16..])),
            }
        })
        .collect();
    assert!(
        filtered == expected,
        "actual current own no-transformer refusal differs from source"
    );
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 13 | 14 | 53 | 99))
    );
    let after = capture(sql);
    assert!(before == after, "refusal changed physical state");
    assert_eq!(empty_positions(&after, owner, id), slots);
    assert_eq!(service_day(), day);
}
fn exit(client: &mut Client) {
    client.send(3, &[0]);
    let ack = client.frame();
    assert!(ack[0] == 1 && op(&ack) == 3 && ack[16..] == [1, 0, 0, 0, 0]);
    let mut one = [0; 1];
    assert_eq!(client.stream.read(&mut one).unwrap(), 0);
}

#[test]
#[ignore = "requires actual same-run original private receipt and separate owned MySQL/TCP; targeted only"]
fn actual_native_own_epic_choice_missing_transformer_refusal() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A078_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a078_native_")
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
    let owner = env("A078_NATIVE_OWNER");
    let password = env("A078_NATIVE_PASSWORD");
    let mac = env("A078_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A078_NATIVE_PRIVATE"));
    let (real_day, replies) = source_receipt(&private);
    assert_eq!(real_day, service_day());
    let file = private.join("native-a078-activities.json");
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
        client.select();
        client
    };
    let mut first = connect();
    first.ready();
    let baseline = capture(&mut sql);
    refuse_epic(&mut first, &mut sql, &owner, row.id, real_day, &replies[0]);
    configure(&control, true);
    refuse_epic(&mut first, &mut sql, &owner, row.id, real_day, &replies[1]);
    refuse_epic(&mut first, &mut sql, &owner, row.id, real_day, &replies[2]);
    configure(&control, false);
    assert!(baseline == capture(&mut sql));
    exit(&mut first);
    let mut fresh = connect();
    fresh.ready();
    let baseline = capture(&mut sql);
    refuse_epic(&mut fresh, &mut sql, &owner, row.id, real_day, &replies[3]);
    assert!(baseline == capture(&mut sql));
    exit(&mut fresh);
    game.stop();
    println!(
        "NATIVE_A078_EPIC_CHOICE_REFUSAL_PASS actual_auth=2 C1937=4 closed=2 enabled=2 no_transformer=true no_player_write=true no_transform_random_reward=true"
    );
}
