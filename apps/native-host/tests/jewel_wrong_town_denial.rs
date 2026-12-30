//! A123: future exact ordinary current-owner wrong-town denial only.
//! Detached test-only; requires actual future scoped native integration + same-run source receipt.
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
fn panel(frames: &[Vec<u8>], visible: bool, source_digest: &str) {
    assert!(!frames.iter().any(
        |f| f[0] == 0 && matches!(op(f), 1340 | 1565 | 2055 | 2134 | 538 | 2110 | 2149 | 2163)
    ));
    let status: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 1198)
        .collect();
    assert_eq!(status.len(), usize::from(visible));
    if visible {
        assert_eq!(status[0][15], 0);
        assert_eq!(status[0][16..].len(), 37);
        assert_eq!(status[0][16..20], 4179u32.to_le_bytes());
        assert!(status[0][20..].iter().all(|&n| n == 0));
        assert_eq!(
            format!("{:x}", Sha256::digest(&status[0][16..])),
            source_digest
        );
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
            entry.enabled = enabled && entry.id == 4181;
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
    assert_eq!(next.enabled(4181), enabled);
    assert!(next.events.iter().all(|e| !e.enabled || e.id == 4181));
    assert!(next.events.iter().any(|e| e.id == 2403 && !e.enabled));
    let jewel = next.events.iter().find(|e| e.id == 4181).unwrap();
    assert!(jewel.start_utc.is_none() && jewel.end_utc.is_none());
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct Receipt {
    source_commit: String,
    rust_commit: String,
    service_day: i32,
    cases: Vec<RefusalCase>,
}
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct RefusalCase {
    stage: String,
    visible: bool,
    panel: Option<String>,
    detail: String,
    summary: String,
    ack: String,
}
fn private_dir(path: &std::path::Path, prefix: &str) {
    let root = PathBuf::from(std::env::var("RUNNER_TEMP").unwrap());
    assert!(root.is_absolute() && path.is_absolute() && path.parent() == Some(root.as_path()));
    let suffix = path
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix(prefix))
        .unwrap();
    assert!(suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric()));
    let meta = fs::symlink_metadata(path).unwrap();
    assert!(meta.file_type().is_dir() && meta.permissions().mode() & 0o077 == 0);
    assert!(fs::symlink_metadata(&root).unwrap().file_type().is_dir());
    assert!(fs::canonicalize(path).unwrap() == path);
}
fn read_receipt(day: i32, commit: &str) -> Receipt {
    assert!(generated_hex(commit, 40));
    let dir = PathBuf::from(std::env::var("A123_SOURCE_PRIVATE").unwrap());
    private_dir(&dir, "jewel-default-pulse-");
    let path = dir.join("jewel-wrong-town-receipt.json");
    let meta = fs::symlink_metadata(&path).unwrap();
    assert!(
        meta.file_type().is_file()
            && meta.nlink() == 1
            && meta.permissions().mode() & 0o077 == 0
            && meta.len() <= 4096
            && fs::canonicalize(&path).unwrap() == path
    );
    let file = File::open(&path).unwrap();
    let opened = file.metadata().unwrap();
    assert!(
        opened.is_file()
            && opened.len() <= 4096
            && opened.ino() == meta.ino()
            && opened.dev() == meta.dev()
            && opened.nlink() == 1
            && opened.permissions().mode() & 0o077 == 0
    );
    let mut bytes = Vec::new();
    file.take(4097).read_to_end(&mut bytes).unwrap();
    let expected_digest = std::env::var("A123_SOURCE_RECEIPT_SHA256").unwrap();
    assert!(
        bytes.len() <= 4096
            && generated_hex(&expected_digest, 64)
            && format!("{:x}", Sha256::digest(&bytes)) == expected_digest
            && fs::canonicalize(&path).unwrap() == path
    );
    let receipt: Receipt = serde_json::from_slice(&bytes).unwrap();
    assert!(
        receipt.source_commit == "fd72e69992bcdf9cf46257469944832420df8a28"
            && receipt.rust_commit == commit
            && receipt.service_day == day
    );
    let expected = [
        ("closed-refusal", false),
        ("enabled-refusal", true),
        ("enabled-repeat-refusal", true),
        ("reclosed-refusal", false),
    ];
    assert!(receipt.cases.len() == expected.len());
    for (case, (stage, visible)) in receipt.cases.iter().zip(expected) {
        assert!(case.stage == stage && case.visible == visible && case.panel.is_some() == visible);
        assert!(
            [&case.detail, &case.summary, &case.ack]
                .into_iter()
                .all(|hash| generated_hex(hash, 64))
        );
        assert!(
            case.panel
                .as_ref()
                .is_none_or(|hash| generated_hex(hash, 64))
        );
    }
    assert!(receipt.cases[1].panel == receipt.cases[2].panel);
    assert!(
        receipt
            .cases
            .iter()
            .all(|x| x.detail == receipt.cases[0].detail
                && x.summary == receipt.cases[0].summary
                && x.ack == receipt.cases[0].ack)
    );
    receipt
}
fn digest(frame: &[u8]) -> String {
    format!("{:x}", Sha256::digest(&frame[16..]))
}
fn refusal(frames: &[Vec<u8>], case: &RefusalCase, request: &[u8], panel_digest: &str) {
    panel(frames, case.visible, panel_digest);
    let feedback: Vec<_> = frames
        .iter()
        .enumerate()
        .filter(|(_, f)| f[0] == 0 && op(f) == 488)
        .collect();
    let ack: Vec<_> = frames
        .iter()
        .enumerate()
        .filter(|(_, f)| f[0] == 1 && op(f) == 681)
        .collect();
    assert!(feedback.len() == 2 && ack.len() == 1);
    assert!(feedback[0].0 < feedback[1].0 && feedback[1].0 < ack[0].0);
    let (detail, summary, response) = (feedback[0].1, feedback[1].1, ack[0].1);
    assert!(
        detail[15] == 0
            && summary[15] == 0
            && response[15] == 0
            && detail[16] == 2
            && summary[16] == 3
    );
    assert!(
        digest(detail) == case.detail
            && digest(summary) == case.summary
            && digest(response) == case.ack
    );
    let mut expected = [0u8; 47];
    expected[1..3].copy_from_slice(&19u16.to_le_bytes());
    expected[3..11].copy_from_slice(request);
    assert!(response[16..] == expected);
    if case.visible {
        let index = frames
            .iter()
            .position(|f| f[0] == 0 && op(f) == 1198)
            .unwrap();
        assert!(index < feedback[0].0);
    }
    no_activity_visibility_change(frames);
    assert!(!frames.iter().any(|f|f[0]==0&&matches!(op(f),2|14|99|2163)||f[0]==1&&op(f)==1288));
}

fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    use dof100_domain::native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    };
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let text = "宝戒新见证";
    let name = NativeEncodedRoleName::from_decoded(profile, text).unwrap();
    assert_eq!(text.chars().count(), 5);
    assert_eq!(name.raw().len(), 10);
    assert_eq!(name.decoded(), text);
    name
}

#[test]
fn native_jewel_wrong_town_fixture_name_preflight() {
    let _ = fixture_name();
}

#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_jewel_wrong_town_denial() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A123_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a123_native_")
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
    let owner = env("A123_NATIVE_OWNER");
    let password = env("A123_NATIVE_PASSWORD");
    let mac = env("A123_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A123_NATIVE_PRIVATE"));
    private_dir(&private, "jewel-wrong-town-native-");
    let day = dof100_native_host::journey::service_day(
        (SystemHostClock.unix_millis().unwrap() / 1000) as i64,
    )
    .unwrap();
    assert_eq!(
        std::env::var("SOURCE_COMMIT").unwrap(),
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let reference = read_receipt(day, &env("RUST_COMMIT"));
    let source_digest = reference.cases[1].panel.as_deref().unwrap().to_owned();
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
    panel(&roster, false, &source_digest);
    let mut selection = client.select();
    selection.extend(client.ready());
    panel(&selection, false, &source_digest);
    assert!(selection.iter().any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
    let before = capture(&mut sql);
    assert!(before.accounts.len() == 1 && before.roles.len() == 1);
    let physical: dof100_native_host::store::CharacterRecord =
        serde_json::from_str(&before.roles[0]).unwrap();
    assert!(
        physical.id == row.id
            && physical.account_id == owner
            && physical.slot == 0
            && physical.level == 1
            && physical.job == 2
    );
    let state = physical.state().unwrap();
    assert!(state.get("grow_type").and_then(serde_json::Value::as_u64) == Some(1));
    // Fixed fd72 ElfActivities.Pvf.cs Gems; the genuine owner holds none.
    const GEMS: [i64; 7] = [
        490025758, 490025741, 490025742, 490025743, 490025744, 490025745, 490025746,
    ];
    assert!(
        dof100_native_host::period_inventory::effective_inventory(
            &state,
            (SystemHostClock.unix_millis().unwrap() / 1000) as i64
        )
        .iter()
        .all(|(_, item, count)| *count <= 0 || !GEMS.contains(item))
    );
    // The source-proven actual missing/default owner book only. The
    // physical own account/world/roles/doc equality below proves no mutation.
    let default = dof100_native_host::festival::NativeFestivalCatalog::pinned()
        .unwrap()
        .normalize_account(None)
        .unwrap();
    let unchanged_default = |image: &Snapshot| {
        image
            .docs
            .iter()
            .find(|(key, _, _)| key == "auction-mailbox")
            .is_none_or(|(_, _, raw)| {
                let doc: serde_json::Value = serde_json::from_str(raw).unwrap();
                let Some(festivals) = doc.get("Festivals") else {
                    return true;
                };
                let Some(owners) = festivals.as_object() else {
                    return false;
                };
                let Some(account) = owners.get(&owner) else {
                    return true;
                };
                let Some(account) = account.as_object() else {
                    return false;
                };
                ["ActiveRing", "FoundSets"].iter().all(|key| {
                    account
                        .get(*key)
                        .is_none_or(|value| default.get(*key) == Some(value))
                })
            })
    };
    assert!(unchanged_default(&before));
    // Only the generated actual current ordinary wrong-town owner, no
    // location/asset imports or production profile changes.
    let request = [4179u32.to_le_bytes(), 7u32.to_le_bytes()].concat();
    let closed = client.ready();
    panel(&closed, false, &source_digest);
    assert!(before == capture(&mut sql));
    for (index, case) in reference.cases.iter().enumerate() {
        if index == 1 || index == 3 {
            configure(&control, index == 1);
            // Original A085 default panel is a separate feature boundary:
            // this refusal test compares its N1198 projection only, not the
            // original general N108 alias/visibility list.
            let pulse = client.ready();
            panel(&pulse, index == 1, &source_digest);
            assert!(before == capture(&mut sql));
        }
        let frames = client.exchange(681, &request);
        refusal(&frames, case, &request, &source_digest);
        assert!(before == capture(&mut sql));
        assert!(unchanged_default(&capture(&mut sql)));
        assert!(
            dof100_native_host::journey::service_day(
                (SystemHostClock.unix_millis().unwrap() / 1000) as i64
            )
            .unwrap()
                == day
        );
    }
    client.send(3, &[0]);
    let ack = client.frame();
    assert!(ack[0] == 1 && op(&ack) == 3 && ack[16..] == [1, 0, 0, 0, 0]);
    assert!(client.stream.read(&mut [0; 1]).unwrap() == 0);
    assert!(before == capture(&mut sql));
    game.stop();
    println!(
        "NATIVE_A123_WRONG_TOWN_PASS actual_auth=1 source_refusals_exact=4 default_panel=2 closed_panel_absent=2 private_feedback=8 no_player_write=true no_ring_gem_reward=true"
    );
}
