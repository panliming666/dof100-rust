//! A074 future actual same-run source/current owner paid quote refusal.
//! No purchase success, draw, reward, state import or broader eligibility.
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
fn panel(frames: &[Vec<u8>], visible: bool) {
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 1340 | 1565 | 2055))
    );
    let status: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 2134)
        .collect();
    assert_eq!(status.len(), usize::from(visible));
    if visible {
        assert_eq!(status[0][15], 0);
        assert_eq!(&status[0][16..], &[0; 28]);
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
            entry.enabled = enabled && entry.id == 615;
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
    assert_eq!(next.enabled(615), enabled);
    assert!(next.events.iter().all(|e| !e.enabled || e.id == 615));
}

const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
const NAME: &str = "土罐报价证";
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
    slot: i32,
    cost: i32,
    refusals: Vec<SourceCase>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct SourceCase {
    stage: String,
    frames: Vec<SourceFrame>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct SourceFrame {
    kind: u8,
    op: u16,
    body: String,
}
#[derive(PartialEq)]
struct Frame {
    kind: u8,
    op: u16,
    body: Vec<u8>,
}
fn decode_hex(input: &str) -> Vec<u8> {
    assert!(
        input.len() <= 2048
            && input.len() % 2 == 0
            && input
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
    );
    input
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}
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
fn source_receipt(private: &std::path::Path) -> (i32, Vec<Vec<Frame>>) {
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
    let path = private.join("stale-paid-quote.json");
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
    let expected = std::env::var("A074_SOURCE_RECEIPT_SHA256").unwrap();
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
            && receipt.slot == 1
            && receipt.cost == 2
            && receipt.refusals.len() == 4
    );
    let stages = [
        "closed-old-quote",
        "reopened-stale-quote",
        "refreshed-insufficient",
        "refreshed-repeat",
    ];
    let mut replies = Vec::new();
    for (index, case) in receipt.refusals.into_iter().enumerate() {
        assert!(case.stage == stages[index]);
        let frames: Vec<Frame> = case
            .frames
            .into_iter()
            .map(|f| Frame {
                kind: f.kind,
                op: f.op,
                body: decode_hex(&f.body),
            })
            .collect();
        assert!(frames.len() == if index == 0 { 3 } else { 4 });
        assert!(
            frames[0].kind == 1
                && frames[0].op == 680
                && frames[0].body == [0, 19, 0, 0x67, 2, 0, 0]
        );
        for (i, kind) in [(1, 2), (2, 3)] {
            let f = &frames[i];
            assert!(
                f.kind == 0
                    && f.op == 488
                    && f.body.len() > 5
                    && f.body[0] == kind
                    && u32::from_le_bytes(f.body[1..5].try_into().unwrap()) as usize
                        == f.body.len() - 5
            );
        }
        assert!(frames[1].body[1..] == frames[2].body[1..]);
        if index != 0 {
            assert!(frames[3].kind == 0 && frames[3].op == 2134 && frames[3].body == [0; 28]);
        }
        replies.push(frames);
    }
    assert!(replies[0] != replies[1] && replies[1] != replies[2] && replies[2] == replies[3]);
    (receipt.day, replies)
}

fn no_paid_coin(before: &Snapshot, owner: &str, id: u16) {
    let globals: Value = serde_json::from_str(&before.world.1).unwrap();
    let coin = &globals["AdventureAccounts"][owner]["Materials"]["Festival"]["DanjinCoin"];
    assert!(coin.is_null() || coin.as_u64() == Some(0));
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
    assert!(
        state["inventory"].is_null()
            || state["inventory"]
                .as_array()
                .is_some_and(|items| items.iter().all(|item| item
                    .as_array()
                    .is_some_and(|fields| fields.len() >= 3
                        && fields[1].as_i64().is_some_and(|n| n != 490026073))))
    );
    assert!(
        before
            .docs
            .iter()
            .find(|(key, _, _)| key == "auction-mailbox")
            .is_none_or(|(_, _, raw)| {
                let doc: Value = serde_json::from_str(raw).unwrap();
                doc.get("Festivals")
                    .and_then(|f| f.get(owner))
                    .and_then(|a| a.get("Jars"))
                    .is_none_or(|book| {
                        *book == json!({"FreeDay":-1,"Paid":0,"Revision":0,"Drawn":{}})
                    })
                    && doc["Mails"].as_array().is_some_and(|m| m.is_empty())
            })
    );
}
fn refuse_paid(
    client: &mut Client,
    sql: &mut Conn,
    owner: &str,
    id: u16,
    day: i32,
    expected: &[Frame],
) {
    let before = capture(sql);
    no_paid_coin(&before, owner, id);
    let request = [615i32.to_le_bytes(), 1i32.to_le_bytes(), 1i32.to_le_bytes()].concat();
    let frames = client.exchange(680, &request);
    let filtered: Vec<Frame> = frames
        .iter()
        .filter(|f| (f[0] == 1 && op(f) == 680) || (f[0] == 0 && matches!(op(f), 488 | 2134)))
        .map(|f| {
            assert_eq!(f[15], 0);
            Frame {
                kind: f[0],
                op: op(f),
                body: f[16..].to_vec(),
            }
        })
        .collect();
    assert!(
        filtered == expected,
        "actual current own paid-refusal frames differ from source"
    );
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 13 | 14 | 53 | 99))
    );
    let after = capture(sql);
    assert!(before == after, "refusal changed physical state");
    no_paid_coin(&after, owner, id);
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
fn actual_native_own_stale_paid_jar_quote_refusal() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A074_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a074_native_")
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
    let owner = env("A074_NATIVE_OWNER");
    let password = env("A074_NATIVE_PASSWORD");
    let mac = env("A074_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A074_NATIVE_PRIVATE"));
    let (real_day, replies) = source_receipt(&private);
    assert_eq!(real_day, service_day());
    let file = private.join("native-a074-activities.json");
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
        panel(&roster, false);
        panel(&client.select(), false);
        client
    };
    let pulse = |client: &mut Client, sql: &mut Conn, visible| {
        let before = capture(sql);
        let frames = client.ready();
        panel(&frames, visible);
        no_activity_visibility_change(&frames);
        assert!(before == capture(sql));
        no_paid_coin(&before, &owner, row.id);
        assert_eq!(service_day(), real_day);
    };
    let mut client = connect();
    pulse(&mut client, &mut sql, false);
    let baseline = capture(&mut sql);
    configure(&control, true);
    pulse(&mut client, &mut sql, true);
    pulse(&mut client, &mut sql, false);
    configure(&control, false);
    refuse_paid(&mut client, &mut sql, &owner, row.id, real_day, &replies[0]);
    configure(&control, true);
    pulse(&mut client, &mut sql, true);
    configure(&control, false);
    configure(&control, true);
    for expected in &replies[1..] {
        refuse_paid(&mut client, &mut sql, &owner, row.id, real_day, expected);
    }
    configure(&control, false);
    pulse(&mut client, &mut sql, false);
    assert!(
        baseline == capture(&mut sql),
        "all actual refusal session physical state unchanged"
    );
    exit(&mut client);
    let mut fresh = connect();
    pulse(&mut fresh, &mut sql, false);
    let fresh_baseline = capture(&mut sql);
    configure(&control, true);
    pulse(&mut fresh, &mut sql, true);
    configure(&control, false);
    pulse(&mut fresh, &mut sql, false);
    assert!(
        fresh_baseline == capture(&mut sql),
        "all fresh quote display physical state unchanged"
    );
    exit(&mut fresh);
    game.stop();
    println!(
        "NATIVE_STALE_PAID_JAR_QUOTE_PASS actual_auth=2 paid_slot=1 cost=2 C680=4 exact_source_refusals=4 refreshed_panels=3 no_player_write=true no_draw_debit_reward=true"
    );
}
