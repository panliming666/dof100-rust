//! Detached A026 actual source/native owned earned attachment fixture.
//! Future isolated TCP/SQL only; no source state import or C160 activity.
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
    // Test-only fixed failure class. No identity, raw bytes or OS detail.
    fn read_frame_part(&mut self, part: &str, bytes: &mut [u8]) {
        if let Err(error) = self.stream.read_exact(bytes) {
            let kind = match error.kind() {
                std::io::ErrorKind::UnexpectedEof => "eof",
                std::io::ErrorKind::TimedOut => "timeout",
                std::io::ErrorKind::WouldBlock => "would-block",
                std::io::ErrorKind::ConnectionReset => "reset",
                std::io::ErrorKind::ConnectionAborted => "aborted",
                std::io::ErrorKind::BrokenPipe => "broken-pipe",
                _ => "other",
            };
            println!("A026_NATIVE_IO:{part}:{kind}");
            panic!("native frame read failed");
        }
    }
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0; 16];
        self.read_frame_part("header", &mut head);
        let len = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&len));
        let mut f = vec![0; len];
        f[..16].copy_from_slice(&head);
        self.read_frame_part("body", &mut f[16..]);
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
    fn select(&mut self, slot: u16) -> Vec<Vec<u8>> {
        let frames = self.exchange(4, &slot.to_le_bytes());
        assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
        frames
    }
}
fn panel(frames: &[Vec<u8>], expected: Option<u8>) {
    let status: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 1340)
        .collect();
    if let Some(value) = expected {
        assert!(!status.is_empty());
        assert!(status.iter().all(|f| f[15] == 0 && f[16..] == [value]));
    } else {
        assert!(status.is_empty());
    }
}
fn now_s() -> i64 {
    (SystemHostClock.unix_millis().unwrap() / 1000) as i64
}
fn day() -> i32 {
    dof100_native_host::journey::service_day(now_s()).unwrap()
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
            entry.enabled = enabled && entry.id == 320;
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
    assert_eq!(next.enabled(320), enabled);
    assert!(next.events.iter().all(|e| !e.enabled || e.id == 320));
}

// Same verified constructor used by the actual native role creation below.
// Explicitly test both conservative source-compatible 5-CJK/10-byte names
// before any SQL is started; the independent original roles need not have
// identical names because only actual source owner receipt packets compare.
fn fixture_names() -> [dof100_domain::native_encoded_name::NativeEncodedRoleName; 2] {
    use dof100_domain::native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    };
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    ["合金首领证", "合金同号证"].map(|text| {
        let name = NativeEncodedRoleName::from_decoded(profile, text).unwrap();
        assert_eq!(text.chars().count(), 5);
        assert_eq!(name.raw().len(), 10);
        assert_eq!(name.decoded(), text);
        name
    })
}

#[test]
fn native_assault_attachment_fixture_names_preflight() {
    let [first, second] = fixture_names();
    assert_ne!(first, second);
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct SourceReceipt {
    source_commit: String,
    rust_commit: String,
    scope: String,
    actual_source_tcp: bool,
    generated_own_account: bool,
    source_own_roles: u8,
    whole_physical_verified: bool,
    service_day: i32,
    captured_c160: bool,
    cases: Vec<SourceCase>,
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct SourceCase {
    label: String,
    actual_current_own: bool,
    frames: Vec<SourceFrame>,
}
#[derive(serde::Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct SourceFrame {
    index: usize,
    class: u8,
    opcode: u16,
    // Compressed original frame flag is observed but actual parity is decoded
    // application response; no assertion of identical transport compression.
    #[serde(rename = "Compressed")]
    _compressed: bool,
    decoded_length: usize,
    canonical_length: usize,
    normalization: String,
    body_sha256: String,
}
fn private_dir(path: &std::path::Path, prefix: &str) {
    let root = PathBuf::from(std::env::var("RUNNER_TEMP").unwrap());
    let suffix = path
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|n| n.strip_prefix(prefix))
        .unwrap();
    assert!(root.is_absolute() && path.is_absolute() && path.parent() == Some(root.as_path()));
    assert!(suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric()));
    for dir in [root.as_path(), path] {
        let metadata = std::fs::symlink_metadata(dir).unwrap();
        assert!(metadata.file_type().is_dir());
        assert!(std::fs::canonicalize(dir).is_ok_and(|canonical| canonical == dir));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::symlink_metadata(path)
                .unwrap()
                .permissions()
                .mode()
                & 0o077,
            0
        );
    }
    #[cfg(not(unix))]
    panic!("isolated source and native attachment fixture requires Unix private modes");
}
fn source_mail_receipt() -> SourceReceipt {
    let path = PathBuf::from(std::env::var("A026_SOURCE_MAIL_RECEIPT").unwrap());
    let parent = path.parent().unwrap();
    private_dir(parent, "assault-held-gift-");
    assert_eq!(
        path.file_name().and_then(|v| v.to_str()),
        Some("assault-attachment-source.json")
    );
    assert!(std::fs::canonicalize(&path).is_ok_and(|canonical| canonical == path));
    let metadata = std::fs::symlink_metadata(&path).unwrap();
    assert!(metadata.file_type().is_file() && metadata.len() <= 32_768);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(metadata.permissions().mode() & 0o077, 0);
    }
    let mut bytes = Vec::new();
    std::fs::File::open(&path)
        .unwrap()
        .take(32_769)
        .read_to_end(&mut bytes)
        .unwrap();
    assert!(bytes.len() <= 32_768);
    let digest = std::env::var("A026_SOURCE_MAIL_RECEIPT_SHA256").unwrap();
    assert!(generated_hex(&digest, 64));
    assert!(
        format!("{:x}", Sha256::digest(&bytes)) == digest,
        "same-run source receipt digest"
    );
    let parsed: SourceReceipt = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        parsed.source_commit,
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(
        std::env::var("SOURCE_COMMIT").unwrap(),
        parsed.source_commit
    );
    assert!(generated_hex(&parsed.rust_commit, 40));
    assert_eq!(parsed.rust_commit, std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(
        parsed.scope,
        "original-own-earned-assault-attachment-response"
    );
    assert!(
        parsed.actual_source_tcp && parsed.generated_own_account && parsed.whole_physical_verified
    );
    assert_eq!(parsed.source_own_roles, 1);
    assert!(!parsed.captured_c160);
    assert_eq!(parsed.service_day, day());
    assert_eq!(
        parsed
            .cases
            .iter()
            .map(|v| v.label.as_str())
            .collect::<Vec<_>>(),
        ["visible", "wrong", "claim", "repeat"]
    );
    for case in &parsed.cases {
        assert!(case.actual_current_own);
        let expected = frame_keys(&case.label);
        assert_eq!(case.frames.len(), expected.len());
        for (index, (frame, key)) in case.frames.iter().zip(expected).enumerate() {
            assert_eq!(
                (frame.index, frame.class, frame.opcode),
                (index, key.0, key.1)
            );
            assert!((1..=131_072).contains(&frame.decoded_length));
            assert!((1..=131_072).contains(&frame.canonical_length));
            assert!(generated_hex(&frame.body_sha256, 64));
            assert_eq!(frame.normalization, normalization(&case.label, index));
        }
    }
    parsed
}
fn frame_keys(label: &str) -> &'static [(u8, u16)] {
    match label {
        "visible" => &[(1, 96), (0, 97), (0, 99)],
        "claim" => &[
            (1, 95),
            (0, 97),
            (0, 99),
            (0, 13),
            (0, 13),
            (0, 13),
            (0, 13),
            (0, 53),
            (0, 488),
            (0, 488),
        ],
        "wrong" | "repeat" => &[(1, 95), (0, 97), (0, 99), (0, 488), (0, 488)],
        _ => panic!("unknown source case label"),
    }
}
fn normalization(label: &str, index: usize) -> &'static str {
    match (label, index) {
        ("visible" | "wrong", 1) => "source-created-remaining",
        ("claim" | "repeat", 1) => "source-created",
        ("claim", 8 | 9) => "actual-own-display-name",
        _ => "none",
    }
}
fn decoded(frame: &[u8]) -> Vec<u8> {
    assert!(frame.len() >= 16 && frame.len() <= 262_144);
    let bytes = match frame[15] {
        0 => frame[16..].to_vec(),
        1 => {
            let mut bytes = Vec::new();
            flate2::read::ZlibDecoder::new(&frame[16..])
                .take(131_073)
                .read_to_end(&mut bytes)
                .unwrap();
            bytes
        }
        _ => panic!("invalid frame encoding"),
    };
    assert!((1..=131_072).contains(&bytes.len()));
    bytes
}
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> &'a [u8] {
        let end = self.at.checked_add(n).unwrap();
        let part = self
            .bytes
            .get(self.at..end)
            .expect("complete source-shaped field");
        self.at = end;
        part
    }
    fn u8(&mut self) -> u8 {
        self.take(1)[0]
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.take(2).try_into().unwrap())
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.take(8).try_into().unwrap())
    }
    fn dstr(&mut self, max: usize) -> &'a [u8] {
        let n = self.u32() as usize;
        assert!(n <= max);
        self.take(n)
    }
}
// Fixed fd72 ordinary Chinese wire text, GB18030 encoding. Only actual
// current own display name is removed; actual source label is retained.
const SENDER: &[u8] = &[65, 84, 45, 83, 79, 178, 189, 208, 208, 213, 223];
const MAIL_BODY: &[u8] = &[
    186, 207, 189, 240, 213, 189, 202, 191, 179, 245, 201, 207, 213, 243, 187, 238, 182, 175, 189,
    177, 192, 248, 210, 209, 203, 205, 180, 239, 163, 172, 32, 199, 235, 215, 162, 210, 226, 178,
    233, 202, 213, 161, 163,
];
const FEEDBACK_PREFIX: &[u8] = &[211, 202, 207, 228, 32, 161, 164, 32];
const INTERFIX: &[u8] = &[32, 161, 164, 32];
const QUICK_SUFFIX: &[u8] = &[
    32, 161, 193, 49, 32, 210, 209, 183, 197, 200, 235, 191, 236, 189, 221, 192, 184,
];
const BAG_SUFFIX: &[u8] = &[
    32, 161, 193, 49, 32, 210, 209, 183, 197, 200, 235, 207, 251, 186, 196, 198, 183, 192, 184,
];
const STALE: &[u8] = &[
    211, 202, 207, 228, 32, 161, 164, 32, 177, 190, 180, 206, 179, 201, 185, 166, 32, 48, 32, 207,
    238, 161, 163, 49, 32, 207, 238, 210, 209, 206, 222, 191, 201, 200, 161, 196, 218, 200, 221,
    163, 172, 193, 208, 177, 237, 210, 209, 203, 162, 208, 194, 161, 163,
];
const BOX: u32 = 490024725;
const POTION: u32 = 490024726;
fn mail_request(id: u64) -> Vec<u8> {
    let mut result = 1u32.to_le_bytes().to_vec();
    result.extend(id.to_le_bytes());
    result
}
fn normalized_n97(body: &[u8], mail: &Value, claimed: bool, start: i64, end: i64) -> Vec<u8> {
    let mut normalized = body.to_vec();
    assert!(start <= end && mail["Id"] == 1);
    let created = mail["CreatedAt"].as_i64().unwrap();
    let expiry = mail["ExpiresAt"].as_i64().unwrap();
    assert!(created <= end && expiry > end);
    let mut c = Cursor { bytes: body, at: 0 };
    assert_eq!(c.u8(), u8::from(!claimed));
    assert_eq!(c.u8(), 0);
    if !claimed {
        assert_eq!((c.u64(), c.u32()), (1001, 0));
        assert_eq!(c.dstr(29), SENDER);
        assert_eq!((c.u32(), c.u32()), (0, BOX));
        c.take(16);
        let item = c.take(153);
        assert_eq!(u32::from_le_bytes(item[2..6].try_into().unwrap()), BOX);
        assert_eq!(u32::from_le_bytes(item[6..10].try_into().unwrap()), 1);
        let remaining_at = c.at;
        let remaining = i64::from(c.u32());
        assert!(remaining > 0 && (expiry - end..=expiry - start).contains(&remaining));
        normalized[remaining_at..remaining_at + 4].fill(0);
        assert_eq!((c.u64(), c.u8()), (1, 0));
    }
    assert_eq!((c.u16(), c.u16(), c.u64(), c.u32()), (0, 1, 1, 0));
    assert_eq!(c.dstr(29), SENDER);
    assert_eq!(c.dstr(511), MAIL_BODY);
    let created_at = c.at;
    assert_eq!(i64::from(c.u32()), created);
    assert_eq!(c.u16(), if claimed { 2 } else { 1 });
    assert_eq!(c.u8(), 0);
    assert_eq!(c.at, body.len());
    normalized[created_at..created_at + 4].fill(0);
    normalized
}
fn normalized_feedback(body: &[u8], received: bool, kind: u8, name: &[u8], slot: u16) -> Vec<u8> {
    let mut c = Cursor { bytes: body, at: 0 };
    assert_eq!(c.u8(), kind);
    let text = c.dstr(1000);
    assert_eq!(c.at, body.len());
    let normalized = if received {
        let prefix = [FEEDBACK_PREFIX, name, INTERFIX].concat();
        let suffix = match slot {
            3..=8 => QUICK_SUFFIX,
            65..=120 => BAG_SUFFIX,
            _ => panic!("source actual receipt outside held bag scope"),
        };
        assert!(
            text.starts_with(&prefix)
                && text.ends_with(suffix)
                && text.len() > prefix.len() + suffix.len()
        );
        [FEEDBACK_PREFIX, b"<own>", INTERFIX, &text[prefix.len()..]].concat()
    } else {
        assert_eq!(text, STALE);
        text.to_vec()
    };
    let mut result = vec![kind];
    result.extend((normalized.len() as u32).to_le_bytes());
    result.extend(normalized);
    result
}
struct ObservedMailCase<'a> {
    label: &'a str,
    frames: &'a [Vec<u8>],
    mail: &'a Value,
    name: &'a [u8],
    start: i64,
    end: i64,
    slot: u16,
}
fn exact_source_case(receipt: &SourceReceipt, case: ObservedMailCase<'_>) {
    let expected = receipt
        .cases
        .iter()
        .find(|c| c.label == case.label)
        .unwrap();
    let actual_keys = case
        .frames
        .iter()
        .map(|f| (f[0], op(f)))
        .collect::<Vec<_>>();
    assert_eq!(actual_keys, frame_keys(case.label));
    let claimed = matches!(case.label, "claim" | "repeat");
    let received = case.label == "claim";
    for (i, (source, frame)) in expected.frames.iter().zip(case.frames).enumerate() {
        let body = decoded(frame);
        if i == 2 {
            assert_eq!(body, [u8::from(!claimed), 0]);
        }
        let normalized = match source.normalization.as_str() {
            "source-created" | "source-created-remaining" => {
                normalized_n97(&body, case.mail, claimed, case.start, case.end)
            }
            "actual-own-display-name" => normalized_feedback(
                &body,
                true,
                if i == 8 { 2 } else { 3 },
                case.name,
                case.slot,
            ),
            "none" if matches!(case.label, "wrong" | "repeat") && i >= 3 => normalized_feedback(
                &body,
                false,
                if i == 3 { 2 } else { 3 },
                case.name,
                case.slot,
            ),
            "none" => body.clone(),
            _ => panic!("unexpected source normalization"),
        };
        if !(received && i >= 8) {
            assert_eq!(body.len(), source.decoded_length);
        }
        assert_eq!(normalized.len(), source.canonical_length);
        assert!(
            format!("{:x}", Sha256::digest(&normalized)) == source.body_sha256,
            "source canonical body digest mismatch"
        );
    }
}
fn durable(s: &Snapshot) -> Option<(i64, Value)> {
    s.docs
        .iter()
        .find(|(key, _, _)| key == "auction-mailbox")
        .map(|(_, r, p)| (*r, serde_json::from_str(p).unwrap()))
}
fn other_docs(s: &Snapshot) -> Vec<(String, i64, String)> {
    s.docs
        .iter()
        .filter(|(key, _, _)| key != "auction-mailbox")
        .cloned()
        .collect()
}
fn role(s: &Snapshot, slot: u16) -> dof100_native_host::store::CharacterRecord {
    let rows = s
        .roles
        .iter()
        .map(|v| serde_json::from_str::<dof100_native_host::store::CharacterRecord>(v).unwrap())
        .filter(|r| r.slot == slot)
        .collect::<Vec<_>>();
    assert_eq!(rows.len(), 1);
    rows.into_iter().next().unwrap()
}
// Normal reauthentication/selection can have its own unrelated lawful
// metadata. Require exact persisted held-box/receipt on the same physical
// first owner row; the actual subsequent mailbox request itself must leave
// the entire fresh snapshot unchanged.
fn held_attachment_survives(prior: &Snapshot, fresh: &Snapshot) {
    let old = role(prior, 0);
    let current = role(fresh, 0);
    assert!(
        old.id == current.id && old.account_id == current.account_id && old.slot == current.slot
    );
    let old_state = old.state().unwrap();
    let current_state = current.state().unwrap();
    assert!(
        old_state["inventory"] == current_state["inventory"]
            && old_state["mail_receipts"] == current_state["mail_receipts"]
    );
}
fn no_credit(frames: &[Vec<u8>]) {
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 13 | 14 | 53 | 916))
    );
    let ack = frames
        .iter()
        .find(|f| f[0] == 1 && op(f) == 95)
        .map(|f| decoded(f))
        .unwrap();
    assert!(
        ack == [1, 0, 0, 0, 0] || ack == [0, 20, 0],
        "no successful attachment count"
    );
}

#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_assault_attachment_once() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A026_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a026_native_")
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
    let owner = env("A026_NATIVE_OWNER");
    let password = env("A026_NATIVE_PASSWORD");
    let mac = env("A026_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A026_NATIVE_PRIVATE"));
    private_dir(&private, "assault-attachment-native-");
    let receipt = source_mail_receipt();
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
    let [name, name2] = fixture_names();
    let row = store
        .create_character(&owner, &name, 2, 1, 50, (now / 1000) as i64)
        .unwrap()
        .unwrap();
    assert_eq!((row.level, row.job, row.slot), (1, 2, 0));
    let second = store
        .create_character(&owner, &name2, 2, 1, 50, (now / 1000) as i64)
        .unwrap()
        .unwrap();
    assert_eq!((second.level, second.job, second.slot), (1, 2, 1));
    assert_ne!(row.id, second.id);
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
                SystemHostClock.unix_millis().unwrap()
            )
            .unwrap()
            .status,
            200
        );
        println!("A026_NATIVE_STAGE:auth-greeting");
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
        println!("A026_NATIVE_STAGE:auth-login");
        let frames = client.exchange(1, &login);
        assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 1 && f[16] == 1));
        println!("A026_NATIVE_STAGE:auth-roster");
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
    let original_day = day();
    assert_eq!(original_day, receipt.service_day);
    let selected = |client: &mut Client, slot: u16, expected: Option<u8>| {
        println!("A026_NATIVE_STAGE:selection");
        let mut frames = client.select(slot);
        println!("A026_NATIVE_STAGE:selection-ready");
        frames.extend(client.ready());
        assert!(frames.iter().any(|f| f[0] == 0
            && op(f) == 23
            && f[15] == 0
            && f.len() >= 23
            && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
            && f[22] == 1));
        panel(&frames, expected);
        // Pixel is closed throughout this ordinary two-role fixture, even
        // though its factory config entry is present. No optional Pixel
        // publication can interrupt the genuine C4/C1715 barrier above.
        assert!(!frames.iter().any(|f| f[0] == 0 && op(f) == 1940));
    };
    println!("A026_NATIVE_STAGE:first-auth");
    let mut first = join();
    let before_first_selection = capture(&mut sql);
    selected(&mut first, 0, None);
    let closed = capture(&mut sql);
    assert_eq!((closed.accounts.len(), closed.roles.len()), (1, 2));
    assert_eq!(
        (role(&closed, 0).id, role(&closed, 1).id),
        (row.id, second.id)
    );
    assert_eq!(role(&closed, 0).account_id, owner);
    assert_eq!(role(&closed, 1).account_id, owner);
    // Initial C4 may perform other normal source selection updates. The
    // unrelated optional Pixel observer must not invent a Town601 fact.
    let pixel_book = |image: &Snapshot| {
        durable(image)
            .map(|(_, doc)| doc["Festivals"][&owner]["Town601"].clone())
            .unwrap_or(Value::Null)
    };
    assert_eq!(pixel_book(&before_first_selection), pixel_book(&closed));
    println!("A026_NATIVE_STAGE:two-role-ready");
    configure(&control, true);
    println!("A026_NATIVE_STAGE:active-ready");
    panel(&first.ready(), Some(0));
    assert!(closed == capture(&mut sql));
    // Genuine existing A027 actual native path, not imported mail or seeded
    // entitlement. This is the only source of the later native proof.
    let gift_start = now_s();
    println!("A026_NATIVE_STAGE:earned-gift");
    let earned_frames = first.exchange(1405, &[]);
    let gift_end = now_s();
    let keys = earned_frames
        .iter()
        .map(|f| (f[0], op(f)))
        .collect::<Vec<_>>();
    assert_eq!(keys, [(1, 1405), (0, 1340), (0, 99), (0, 488), (0, 488)]);
    assert_eq!(decoded(&earned_frames[0]), [1]);
    assert_eq!(decoded(&earned_frames[1]), [1]);
    assert_eq!(decoded(&earned_frames[2]), [1, 0]);
    let earned = capture(&mut sql);
    assert!(
        closed.world == earned.world
            && closed.accounts == earned.accounts
            && closed.roles == earned.roles
            && other_docs(&closed) == other_docs(&earned)
    );
    let (earned_revision, mailbox) = durable(&earned).unwrap();
    assert_eq!(earned_revision, durable(&closed).map_or(0, |(r, _)| r) + 1);
    assert_eq!(
        mailbox["AssaultGiftDays"],
        json!({(owner.clone()):original_day})
    );
    assert_eq!(mailbox["NextId"], 2);
    let mails = mailbox["Mails"].as_array().unwrap();
    assert_eq!(mails.len(), 1);
    let earned_mail = &mails[0];
    let created = earned_mail["CreatedAt"].as_i64().unwrap();
    let expiry = earned_mail["ExpiresAt"].as_i64().unwrap();
    assert!((gift_start..=gift_end).contains(&created) && expiry == created + 30 * 86_400);
    assert!(
        earned_mail
            == &json!({"Id":1,"ToCharId":row.id,"ToAccount":owner,"Sender":"AT-SO步行者","Title":"合金战士初上阵","Body":"合金战士初上阵活动奖励已送达， 请注意查收。","Gold":0,"Cera":0,"Items":[{"RawItem":null,"Transfer":null,"ItemId":BOX,"Count":1,"Claimed":false}],"CreatedAt":created,"ExpiresAt":expiry,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false})
    );
    let mut prior_doc = mailbox.clone();
    prior_doc["NextId"] = json!(1);
    prior_doc["Mails"] = json!([]);
    prior_doc["AssaultGiftDays"] = json!({});
    let original_default = json!({"NextId":1,"Listings":[],"Bids":[],"History":[],"Mails":[],"GmDeliveries":{},
        "StoryCardDeliveries":[],"DevilHelperDeliveries":{},"Level100Deliveries":[],"BladeSongDeliveries":{},
        "AssaultGiftDays":{},"Festivals":{},"BotGoldPool":5000000000i64,"BotDailySpent":0,"BotDailyDate":"",
        "BotListedCount":0,"BotBoughtCount":0});
    // Keep the already actual A027 default schema, not a source state image.
    assert!(prior_doc == durable(&closed).map_or(original_default, |(_, v)| v));
    assert_eq!(row.name, name.decoded());
    let own_name = name.raw();
    let start = now_s();
    println!("A026_NATIVE_STAGE:visible-mail");
    let opened = first.exchange(96, &[]);
    let end = now_s();
    exact_source_case(
        &receipt,
        ObservedMailCase {
            label: "visible",
            frames: &opened,
            mail: earned_mail,
            name: own_name,
            start,
            end,
            slot: 0,
        },
    );
    assert!(earned == capture(&mut sql));
    let start = now_s();
    println!("A026_NATIVE_STAGE:wrong-claim");
    let wrong = first.exchange(95, &mail_request(1002));
    let end = now_s();
    exact_source_case(
        &receipt,
        ObservedMailCase {
            label: "wrong",
            frames: &wrong,
            mail: earned_mail,
            name: own_name,
            start,
            end,
            slot: 0,
        },
    );
    assert!(earned == capture(&mut sql));

    // Native definite rollback only. Source #610 did not inject a C95 SQL
    // failure and source header persistence has a separate prior role prefix.
    // Do not claim source partial-error parity from this atomic native check.
    sql.query_drop(format!("CREATE TRIGGER assault_attachment_role_fault AFTER UPDATE ON cn100_characters FOR EACH ROW BEGIN IF NEW.character_id={} THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated own attachment rollback'; END IF; END",row.id)).unwrap();
    println!("A026_NATIVE_STAGE:role-fault");
    let denied = first.exchange(95, &mail_request(1001));
    sql.query_drop("DROP TRIGGER assault_attachment_role_fault")
        .unwrap();
    no_credit(&denied);
    assert!(earned == capture(&mut sql));
    sql.query_drop("CREATE TRIGGER assault_attachment_doc_fault AFTER UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated own attachment rollback'; END IF; END").unwrap();
    println!("A026_NATIVE_STAGE:doc-fault");
    let denied = first.exchange(95, &mail_request(1001));
    sql.query_drop("DROP TRIGGER assault_attachment_doc_fault")
        .unwrap();
    no_credit(&denied);
    assert!(earned == capture(&mut sql));

    let start = now_s();
    println!("A026_NATIVE_STAGE:actual-claim");
    let actual = first.exchange(95, &mail_request(1001));
    let end = now_s();
    let held = capture(&mut sql);
    assert_eq!(held.world.0, earned.world.0 + 1);
    assert!(
        held.world.1 == earned.world.1
            && held.accounts == earned.accounts
            && other_docs(&held) == other_docs(&earned)
    );
    assert_eq!(earned.roles.len(), 2);
    assert_eq!(held.roles.len(), 2);
    // Actual first source quick slot (fresh ordinary fixture has space).
    // No slot, item, or amount is supplied by the client.
    let before_role = role(&earned, 0);
    let after_role = role(&held, 0);
    assert_eq!(before_role.id, row.id);
    assert!(role(&earned, 1) == role(&held, 1));
    let mut same_metadata = before_role.clone();
    same_metadata.state_json = after_role.state_json.clone();
    assert!(same_metadata == after_role);
    let mut expected_state = before_role.state().unwrap();
    let after_state = after_role.state().unwrap();
    let mut bag = expected_state["inventory"].as_array().unwrap().clone();
    assert!(bag.iter().all(|i| i[1] != BOX && i[1] != POTION));
    assert!(
        expected_state["mail_receipts"].is_null()
            || expected_state["mail_receipts"]
                .as_object()
                .is_some_and(|v| v.is_empty())
    );
    let slot = (3u16..=8)
        .find(|slot| !bag.iter().any(|i| i[0] == *slot))
        .expect("ordinary actual initial quick slot");
    bag.push(json!([slot, BOX, 1]));
    bag.sort_by_key(|i| i[0].as_i64().unwrap());
    expected_state["inventory"] = json!(bag);
    expected_state["mail_receipts"] = json!({(format!("1/{created}/0")):expiry});
    assert!(
        expected_state == after_state,
        "exact one own held box and one source receipt"
    );
    let (held_revision, held_doc) = durable(&held).unwrap();
    assert_eq!(held_revision, earned_revision + 1);
    let mut expected_doc = mailbox.clone();
    expected_doc["Mails"][0]["Read"] = json!(true);
    expected_doc["Mails"][0]["Claimed"] = json!(true);
    expected_doc["Mails"][0]["Items"][0]["Claimed"] = json!(true);
    assert!(held_doc == expected_doc);
    let held_mail = &held_doc["Mails"][0];
    exact_source_case(
        &receipt,
        ObservedMailCase {
            label: "claim",
            frames: &actual,
            mail: held_mail,
            name: own_name,
            start,
            end,
            slot,
        },
    );
    let start = now_s();
    println!("A026_NATIVE_STAGE:same-repeat");
    let repeated = first.exchange(95, &mail_request(1001));
    let end = now_s();
    exact_source_case(
        &receipt,
        ObservedMailCase {
            label: "repeat",
            frames: &repeated,
            mail: held_mail,
            name: own_name,
            start,
            end,
            slot,
        },
    );
    assert!(held == capture(&mut sql));
    println!("A026_NATIVE_STAGE:first-exit");
    exit(&mut first);
    drop(first);
    println!("A026_NATIVE_STAGE:sibling-auth");
    let mut other = join();
    selected(&mut other, 1, Some(1));
    let other_before = capture(&mut sql);
    assert!(durable(&other_before) == durable(&held));
    held_attachment_survives(&held, &other_before);
    println!("A026_NATIVE_STAGE:sibling-visible");
    let other_visible = other.exchange(96, &[]);
    let other_page = other_visible
        .iter()
        .find(|f| f[0] == 0 && op(f) == 97)
        .map(|f| decoded(f))
        .unwrap();
    assert_eq!(other_page, [0, 0, 0, 0, 0, 0]);
    println!("A026_NATIVE_STAGE:sibling-refusal");
    no_credit(&other.exchange(95, &mail_request(1001)));
    assert!(other_before == capture(&mut sql));
    println!("A026_NATIVE_STAGE:sibling-exit");
    exit(&mut other);
    drop(other);
    println!("A026_NATIVE_STAGE:fresh-auth");
    let mut fresh = join();
    selected(&mut fresh, 0, Some(1));
    let fresh_before = capture(&mut sql);
    assert!(durable(&fresh_before) == durable(&held));
    held_attachment_survives(&held, &fresh_before);
    let start = now_s();
    println!("A026_NATIVE_STAGE:fresh-repeat");
    let repeated = fresh.exchange(95, &mail_request(1001));
    let end = now_s();
    exact_source_case(
        &receipt,
        ObservedMailCase {
            label: "repeat",
            frames: &repeated,
            mail: held_mail,
            name: own_name,
            start,
            end,
            slot,
        },
    );
    assert!(fresh_before == capture(&mut sql));
    assert_eq!(day(), original_day);
    println!("A026_NATIVE_STAGE:fresh-exit");
    exit(&mut fresh);
    drop(fresh);
    game.stop();
    println!(
        "NATIVE_A026_ATTACHMENT_PASS actual_auth=3 own_roles=2 earned_a027=1 actual_source_cases=4 exact_one_box=1 receipt_header=1 rollback=2 wrong_repeat_other_relogin_zero=true no_c160_potion_wallet_credit=true"
    );
}
