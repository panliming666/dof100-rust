//! A154: original exact ordinary C16 growth negative response on the existing ready
//! Town entry/heartbeat. The source-only oracle runs in a separate generated
//! schema. No prayer, drop, material, reward, or nondefault book is seeded.
use dof100_native_host::{
    activity_control::ActivityControl,
    auth::{AuthService, PendingLogins},
    auth_http::{HostClock, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    journey_schedule::JourneySchedule,
    store::{NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde_json::json;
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
fn receipt(private: &std::path::Path, head: &str) -> serde_json::Value {
    let root = PathBuf::from(std::env::var("RUNNER_TEMP").unwrap());
    assert!(root.is_absolute() && private.is_absolute());
    assert_eq!(private.parent(), Some(root.as_path()));
    let suffix = private
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .strip_prefix("growth-gate-denial-")
        .unwrap();
    assert!(suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric()));
    for dir in [root.as_path(), private] {
        assert!(std::fs::symlink_metadata(dir).unwrap().file_type().is_dir());
        assert_eq!(dir.canonicalize().unwrap(), dir);
    }
    let path = private.join("growth-gate-denial-receipt.json");
    let meta = std::fs::symlink_metadata(&path).unwrap();
    assert!(meta.file_type().is_file() && meta.len() < 16_384);
    assert_eq!(path.canonicalize().unwrap(), path);
    let mut raw = Vec::new();
    std::fs::File::open(path)
        .unwrap()
        .take(16_384)
        .read_to_end(&mut raw)
        .unwrap();
    assert!(raw.len() < 16_384);
    let value: serde_json::Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        value["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(value["RustCommit"], head);
    assert_eq!(value["ActualCaseCount"], 4);
    assert_eq!(value["NoPlayerWrite"], true);
    assert_eq!(value["NoEntryCardReward"], true);
    let cases = value["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 4);
    for (index, enabled) in [false, true, true, false].into_iter().enumerate() {
        assert_eq!(cases[index]["Enabled"], enabled);
        let case = &cases[index];
        let mut expected_request = 400002101u32.to_le_bytes().to_vec();
        expected_request.push(0);
        assert_eq!(hex(&case["Request"]), expected_request);
        assert_eq!(case["Level"], 1);
        assert_eq!(case["Job"], 2);
        assert_eq!(case["Grow"], 1);
        assert_eq!(case["AckClass"], 1);
        assert_eq!(case["AckOpcode"], 16);
        assert_eq!(case["Ack"], "001400");
        assert_eq!(case["FeedbackCount"], 2);
        assert_eq!(case["NoPlayerWrite"], true);
        assert_eq!(case["NoEntryCardReward"], true);
        let detail = hex(&case["Detail"]);
        let summary = hex(&case["Summary"]);
        assert!(detail.len() > 5 && summary.len() == detail.len());
        assert_eq!((detail[0], summary[0]), (2, 3));
        assert_eq!(
            i32::from_le_bytes(detail[1..5].try_into().unwrap()) as usize,
            detail.len() - 5
        );
        assert_eq!(&detail[1..], &summary[1..]);
    }
    assert_eq!(cases[0], cases[3]);
    assert_eq!(cases[1], cases[2]);
    assert_ne!(cases[0]["Detail"], cases[1]["Detail"]);
    value
}
fn hex(value: &serde_json::Value) -> Vec<u8> {
    let s = value.as_str().unwrap();
    assert!(
        s.len() % 2 == 0
            && s.len() < 2010
            && s.bytes().all(|b| matches!(b,b'0'..=b'9'|b'A'..=b'F'))
    );
    s.as_bytes()
        .chunks_exact(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}
fn denial(frames: &[Vec<u8>], source: &serde_json::Value) {
    let ack: Vec<_> = frames.iter().filter(|f| f[0] == 1 && op(f) == 16).collect();
    let hints: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 488)
        .collect();
    assert_eq!(ack.len(), 1);
    assert_eq!(hints.len(), 2);
    assert_eq!(ack[0][15], 0);
    assert_eq!(&ack[0][16..], hex(&source["Ack"]));
    assert_eq!(hints[0][15], 0);
    assert_eq!(&hints[0][16..], hex(&source["Detail"]));
    assert_eq!(hints[1][15], 0);
    assert_eq!(&hints[1][16..], hex(&source["Summary"]));
    let first = frames.iter().position(|f| f == ack[0]).unwrap();
    let second = frames.iter().position(|f| f == hints[0]).unwrap();
    let third = frames.iter().position(|f| f == hints[1]).unwrap();
    assert!(first < second && second < third);
    assert!(!frames.iter().any(|f| f[0] == 0
        && matches!(op(f), 14 | 29 | 31 | 34 | 35 | 99 | 108)
        || f[0] == 1 && op(f) == 46));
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
    assert!(next.events.iter().all(|e| !e.enabled || e.id == 2107));
}

fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let name = dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(
        profile,
        "成长拒绝证",
    )
    .unwrap();
    assert_eq!(name.raw().len(), 10);
    assert_eq!(name.decoded(), "成长拒绝证");
    name
}
#[test]
fn actual_fixture_name_encoding() {
    let _ = fixture_name();
}
#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_growth_gate_denial_read_only() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A154_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a154_native_")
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
    let owner = env("A154_NATIVE_OWNER");
    let password = env("A154_NATIVE_PASSWORD");
    let mac = env("A154_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A154_NATIVE_PRIVATE"));
    assert!(private.is_absolute() && private.is_dir());
    let head = env("RUST_COMMIT");
    assert!(generated_hex(&head, 40));
    assert_eq!(
        env("SOURCE_COMMIT"),
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let source = receipt(&private, &head);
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
    assert_eq!(
        auth.login(
            &serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac})).unwrap(),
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
    assert!(!roster.iter().any(|f| f[0] == 1 && op(f) == 16));
    let select = client.select();
    assert!(!select.iter().any(|f| f[0] == 1 && op(f) == 16));
    let ready = client.ready();
    assert!(!ready.iter().any(|f| f[0] == 1 && op(f) == 16));
    let baseline = capture(&mut sql);
    let mut request = [0u8; 5];
    request[..4].copy_from_slice(&400002101u32.to_le_bytes());
    for (index, enabled) in [false, true, true, false].into_iter().enumerate() {
        if index == 1 || index == 3 {
            configure(&control, enabled);
        }
        let frames = client.exchange(16, &request);
        denial(&frames, &source["Cases"][index]);
        assert!(
            baseline == capture(&mut sql),
            "original denial changed physical own state"
        );
    }
    drop(client);
    game.stop();
    println!(
        "NATIVE_GROWTH_GATE_DENIAL_PASS actual_auth=1 real_C16=4 source_closed=2 source_unqualified=2 exact_private_feedback=4 no_player_write=true no_entry_card_reward=true no_general_visibility=true"
    );
}
