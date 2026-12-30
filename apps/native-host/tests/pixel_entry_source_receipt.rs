//! A091 original source receipt comparison is read-only. A separate ignored
//! service-only test exercises two document CAS writes in a generated isolated
//! native schema; no native request routing or current-session admission.
//! No source account or character is imported, and no receipt is authorization.
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::Read,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
const BASELINE: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Receipt {
    schema: u32,
    source_commit: String,
    rust_commit: String,
    day: i32,
    prior_panel_hex: String,
    entries: Vec<Entry>,
    fresh_panels_hex: Vec<String>,
    fresh_town601: Value,
    fresh_pixel: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase", deny_unknown_fields)]
struct Entry {
    before_town601: Value,
    before_pixel: Value,
    after_town601: Value,
    after_pixel: Value,
    panel_hex: String,
    ack_hex: String,
    before_document_revision: i64,
    after_document_revision: i64,
}

fn defaults() -> (Value, Value) {
    let pinned: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/festival-defaults.json"
    ))
    .expect("pinned source default");
    assert_eq!(pinned["Commit"].as_str(), Some(BASELINE));
    (
        pinned["Account"]["Town601"].clone(),
        pinned["Account"]["Pixel"].clone(),
    )
}

fn put_i32(out: &mut [u8], at: usize, value: i32) {
    out[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn coord(out: &mut [u8], at: usize, value: i16) {
    out[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn panel(town: &Value, entered: bool) -> Vec<u8> {
    let mut out = vec![0; 0x34ec];
    out[0] = 1;
    put_i32(&mut out, 8, 500);
    let homes = town["Homes"]
        .as_array()
        .expect("fixed canonical initial homes");
    assert_eq!(homes.len(), 7);
    put_i32(&mut out, 0xc, 7);
    for (i, h) in homes.iter().enumerate() {
        let at = 0x10 + 12 * i;
        let value =
            |key| i32::try_from(h[key].as_i64().expect("fixed integer")).expect("fixed range");
        put_i32(&mut out, at, value("Id"));
        coord(&mut out, at + 4, i16::try_from(value("X")).unwrap());
        coord(&mut out, at + 6, i16::try_from(value("Y")).unwrap());
        out[at + 8] = u8::try_from(value("Level")).unwrap();
    }
    put_i32(&mut out, 0xe20, 4);
    for i in 0..4 {
        let at = 0xe24 + 80 * i;
        put_i32(&mut out, at, 10000 + i as i32);
        put_i32(&mut out, at + 4, 1);
        put_i32(&mut out, at + 12, 156);
        put_i32(&mut out, at + 32, 1000);
    }
    put_i32(&mut out, 0x1324, 1);
    put_i32(&mut out, 0x1328, 10);
    put_i32(&mut out, 0x132c, 10);
    if entered {
        put_i32(&mut out, 0x343c, 1);
        for i in 0..3 {
            put_i32(&mut out, 0x345c + 8 * i, 1);
        }
    }
    out
}

fn decode_exact_hex(text: &str, expected: &[u8]) -> bool {
    if text.len() != expected.len() * 2 || !text.is_ascii() {
        return false;
    }
    text.as_bytes()
        .chunks_exact(2)
        .zip(expected)
        .all(|(pair, &byte)| {
            let digit = |c| match c {
                b'0'..=b'9' => Some(c - b'0'),
                b'A'..=b'F' => Some(c - b'A' + 10),
                _ => None,
            };
            matches!((digit(pair[0]),digit(pair[1])),(Some(a),Some(b)) if (a<<4)|b==byte)
        })
}

fn compare(receipt: &Receipt, day: i32, commit: &str, expected_entries: usize) {
    assert_eq!(receipt.schema, 1);
    assert_eq!(receipt.source_commit, SOURCE);
    assert_eq!(receipt.rust_commit, commit);
    assert_eq!(receipt.day, day);
    assert!(day > 0);
    assert!(matches!(expected_entries, 2 | 3));
    assert_eq!(receipt.entries.len(), expected_entries);
    let (mut town, mut pixel) = defaults();
    assert!(decode_exact_hex(
        &receipt.prior_panel_hex,
        &panel(&town, false)
    ));
    let mut ack = vec![0; 45];
    ack[0] = 1;
    put_i32(&mut ack, 1, 601);
    put_i32(&mut ack, 5, 14);
    put_i32(&mut ack, 9, 1);
    for (i, step) in receipt.entries.iter().enumerate() {
        assert_eq!(step.before_town601, town);
        assert_eq!(step.before_pixel, pixel);
        assert!(step.before_document_revision >= 0);
        assert_eq!(
            step.before_document_revision.checked_add(1),
            Some(step.after_document_revision)
        );
        if i > 0 {
            assert_eq!(
                step.before_document_revision,
                receipt.entries[i - 1].after_document_revision
            );
        }
        town["Version"] = json!(i + 1);
        if i == 0 {
            pixel["Day"] = json!(day);
            pixel["Revision"] = json!(1);
            pixel["LastConnect"] = json!(day);
            pixel["PixelBossMask"] = json!(0);
            pixel["Today"] = json!({"0":1,"3":0});
            pixel["Total"] = json!({"0":1,"1":1,"2":1,"17":0});
        }
        assert_eq!(step.after_town601, town);
        assert_eq!(step.after_pixel, pixel);
        assert!(decode_exact_hex(&step.ack_hex, &ack));
        assert!(decode_exact_hex(&step.panel_hex, &panel(&town, true)));
    }
    assert_eq!(receipt.fresh_town601, town);
    assert_eq!(receipt.fresh_pixel, pixel);
    assert!(!receipt.fresh_panels_hex.is_empty());
    assert!(
        receipt
            .fresh_panels_hex
            .iter()
            .all(|body| decode_exact_hex(body, &panel(&town, true)))
    );
}

fn actual_receipt() -> (Receipt, i32, String) {
    let pathname = env::var("CSHARP_PIXEL_ENTRY_RECEIPT_JSON").expect("private source receipt");
    let sha = env::var("CSHARP_PIXEL_ENTRY_RECEIPT_SHA256").expect("same-run receipt digest");
    let commit = env::var("RUST_COMMIT").expect("exact tested revision");
    assert_eq!(commit.len(), 40);
    assert!(
        commit
            .as_bytes()
            .iter()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
    const MAX_RECEIPT: u64 = 512 * 1024;
    let runner_temp = env::var("RUNNER_TEMP").expect("same-run generated temporary root");
    let root = Path::new(&runner_temp);
    let path = Path::new(&pathname);
    let parent = path.parent().expect("private source receipt directory");
    let name = parent
        .file_name()
        .and_then(|v| v.to_str())
        .expect("generated directory name");
    let suffix = name
        .strip_prefix("pixel-town-entry-")
        .expect("generated source directory");
    assert!(
        root.is_absolute()
            && path.is_absolute()
            && parent.parent() == Some(root)
            && suffix.len() == 6
            && suffix.as_bytes().iter().all(u8::is_ascii_alphanumeric)
            && path.file_name().and_then(|v| v.to_str()) == Some("pixel-entry-receipt.json"),
        "exact private generated source receipt path"
    );
    assert!(
        fs::symlink_metadata(root).is_ok_and(|m| m.file_type().is_dir())
            && fs::symlink_metadata(parent).is_ok_and(|m| m.file_type().is_dir())
            && fs::canonicalize(path).is_ok_and(|p| p == path),
        "no linked source receipt path"
    );
    let metadata = fs::symlink_metadata(path).expect("private source receipt metadata");
    assert!(
        metadata.file_type().is_file() && metadata.len() <= MAX_RECEIPT,
        "bounded regular source receipt"
    );
    let mut data = Vec::new();
    fs::File::open(path)
        .expect("same-run source receipt")
        .take(MAX_RECEIPT + 1)
        .read_to_end(&mut data)
        .expect("bounded source receipt read");
    assert!(
        data.len() as u64 <= MAX_RECEIPT,
        "bounded original source receipt"
    );
    assert_eq!(format!("{:x}", Sha256::digest(&data)), sha);
    let receipt: Receipt = serde_json::from_slice(&data).expect("strict source receipt");
    let now = i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("actual clock")
            .as_secs(),
    )
    .unwrap();
    let day = i32::try_from(dof100_domain::FatigueDay::from_unix_seconds(now).ordinal() + 719_162)
        .unwrap();
    (receipt, day, commit)
}

#[test]
#[ignore = "requires same-run private actual original source receipt"]
fn actual_source_canonical_pixel_entry_receipt() {
    let (receipt, day, commit) = actual_receipt();
    let expected_entries = if env::var("CSHARP_PIXEL_ENTRY_THIRD_REPEAT").as_deref() == Ok("1") {
        3
    } else {
        2
    };
    if expected_entries == 3 {
        assert_eq!(
            env::var("CSHARP_PIXEL_ENTRY_PHASE_PROOF").as_deref(),
            Ok("1")
        );
    }
    compare(&receipt, day, &commit, expected_entries);
    println!(
        "NATIVE_PIXEL_ENTRY_SOURCE_RECEIPT_PASS prior=1 entries={expected_entries} source_fact_once=1 retained=1 exact_default_no_import=1"
    );
}

#[test]
fn rejects_noncanonical_response_hex() {
    assert!(decode_exact_hex("00AB", &[0, 0xab]));
    assert!(!decode_exact_hex("00ab", &[0, 0xab]));
    assert!(!decode_exact_hex("00AX", &[0, 0xab]));
    assert!(!decode_exact_hex("00AB00", &[0, 0xab]));
}

// Detached A091 service-only proof. It deliberately does not establish
// native game-session readiness or register activity601, any new admission,
// or a public mutation service. Original current-owner TCP eligibility was
// demonstrated separately in the same-run source receipt.
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    festival::NativeFestivalCatalog,
    journey::{JourneyChange, service_day},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore, StoreError,
    },
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use std::{net::SocketAddr, sync::Arc};

// This private service-only witness is constructed from the actual generated
// account's verified one-use login and its physical native role. It is not a
// Session/CurrentPlayer witness and cannot authorize an activity route.
struct ServiceOwner {
    authenticated: String,
    role: CharacterRecord,
}
struct OpaqueEntryPlan {
    expected: dof100_native_host::store::JourneyDocument,
    document: Value,
    version: i64,
    day: i32,
}

fn source_shape(day: i32, entered: bool, version: i64) -> Result<Value, StoreError> {
    let catalog = NativeFestivalCatalog::pinned()?;
    let mut book = catalog.normalize_account(None)?;
    catalog.require_supported(&book)?;
    if !entered {
        return Ok(book);
    }
    if day <= 0 || !(1..=2).contains(&version) {
        return Err(StoreError::InvalidRecord);
    }
    book["Town601"]["Version"] = json!(version);
    book["Pixel"]["Day"] = json!(day);
    book["Pixel"]["Revision"] = json!(1);
    book["Pixel"]["LastConnect"] = json!(day);
    book["Pixel"]["PixelBossMask"] = json!(0);
    book["Pixel"]["Today"] = json!({"0": 1, "3": 0});
    book["Pixel"]["Total"] = json!({"0": 1, "1": 1, "2": 1, "17": 0});
    Ok(book)
}
fn default_auction() -> Result<Value, StoreError> {
    // Existing pinned local default document, not a source account snapshot.
    let root: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/journey-catalog.json"
    ))
    .map_err(|_| StoreError::InvalidRecord)?;
    if root["Commit"] != BASELINE
        || !root["Auction"].is_object()
        || root["Auction"]["Festivals"] != json!({})
        || root["Auction"]["Mails"] != json!([])
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok(root["Auction"].clone())
}
fn with_owned_book(mut doc: Value, owner: &str, book: Value) -> Result<Value, StoreError> {
    doc["Festivals"]
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?
        .insert(owner.to_owned(), book);
    Ok(doc)
}

fn plan_owned_initial_or_repeat(
    expected: &dof100_native_host::store::JourneyDocument,
    owner: &ServiceOwner,
    day: i32,
) -> Result<OpaqueEntryPlan, StoreError> {
    if day <= 0
        || owner.authenticated.is_empty()
        || owner.role.account_id != owner.authenticated
        || owner.role.id == 0
        || (owner.role.job, owner.role.level, owner.role.slot) != (2, 1, 0)
        || owner.role.state()?["grow_type"] != 1
        || expected.revision < 0
        || (expected.revision == 0) != expected.document.is_none()
    {
        return Err(StoreError::InvalidRecord);
    }
    let base = default_auction()?;
    let initial_own = with_owned_book(
        base.clone(),
        &owner.authenticated,
        source_shape(day, false, 0)?,
    )?;
    let first = with_owned_book(
        base.clone(),
        &owner.authenticated,
        source_shape(day, true, 1)?,
    )?;
    let version = match expected.document.as_ref() {
        None => 1,
        Some(doc) if doc == &base || doc == &initial_own => 1,
        Some(doc) if doc == &first => 2,
        _ => return Err(StoreError::InvalidRecord),
    };
    let document = with_owned_book(
        base,
        &owner.authenticated,
        source_shape(day, true, version)?,
    )?;
    Ok(OpaqueEntryPlan {
        expected: expected.clone(),
        document,
        version,
        day,
    })
}

fn commit_proof_only(
    store: &NativeMysqlStore,
    plan: OpaqueEntryPlan,
) -> Result<dof100_native_host::store::JourneyDocument, StoreError> {
    let now = i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| StoreError::InvalidRecord)?
            .as_secs(),
    )
    .map_err(|_| StoreError::InvalidRecord)?;
    if service_day(now)? != plan.day {
        return Err(StoreError::InvalidRecord);
    }
    // Existing generic opaque auction document CAS exercised through its
    // existing public wrapper. No Journey route, fact or UI is invoked.
    let prepared = store.commit_journey(
        &plan.expected,
        JourneyChange {
            document: plan.document,
            shown: None,
            version: plan.version,
        },
    )?;
    assert!(prepared.shown.is_none());
    Ok(prepared.document)
}
fn same_physical(store: &NativeMysqlStore, before: &NativeAccountSnapshot) {
    let after = store
        .account_snapshot(&before.account.id)
        .expect("same own physical role");
    assert!(
        after.revision == before.revision
            && after.globals == before.globals
            && after.characters == before.characters
            && serde_json::to_value(after.account).ok()
                == serde_json::to_value(&before.account).ok(),
        "no account, role, world or asset changes"
    );
}
fn generated_hex(s: &str, size: usize) -> bool {
    s.len() == size
        && s.as_bytes()
            .iter()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
}

fn service_fixture_name() -> NativeEncodedRoleName {
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let name = NativeEncodedRoleName::from_decoded(profile, "像素进入验").unwrap();
    assert_eq!(name.raw().len(), 10);
    assert!(name.decoded() == "像素进入验");
    name
}

#[test]
fn native_pixel_entry_service_fixture_name_preflight() {
    let _ = service_fixture_name();
}

#[test]
#[ignore = "same-run original receipt and isolated synthetic owner SQL service proof only"]
fn actual_owned_default_pixel_entry_document_cas() {
    let (receipt, day, commit) = actual_receipt();
    // Existing detached service proof remains the historical two-entry scope.
    compare(&receipt, day, &commit, 2);
    let env = |key| env::var(key).expect("required generated isolated fixture");
    let database = env("RUST_PIXEL_ENTRY_DATABASE");
    let user = env("RUST_PIXEL_ENTRY_SQL_USER");
    let db_password = env("RUST_AUTH_TEST_PASSWORD");
    let account = env("RUST_PIXEL_ENTRY_GAME_OWNER");
    let password = env("RUST_PIXEL_ENTRY_GAME_PASSWORD");
    let mac = env("RUST_PIXEL_ENTRY_GAME_MAC");
    assert!(
        database
            .strip_prefix("dnf100_pixel_entry_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()))
            && user
                .strip_prefix("cn100_audit_")
                .is_some_and(|s| generated_hex(s, 12))
            && generated_hex(&db_password, 48)
            && account
                .strip_prefix("fixture_")
                .is_some_and(|s| generated_hex(s, 12))
            && generated_hex(&password, 48)
            && generated_hex(&mac, 12),
        "explicit generated isolated own local database"
    );
    let addr: SocketAddr = "127.0.0.1:33360".parse().unwrap();
    let config = NativeMysqlConfig::local(addr, &database, &user, db_password.clone()).unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).expect("new isolated schema"));
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(db_password)),
    )
    .expect("isolated schema connection");
    let counts = |sql: &mut Conn| {
        let accounts: u64 = sql
            .query_first("SELECT COUNT(*) FROM cn100_accounts")
            .unwrap()
            .unwrap();
        let roles: u64 = sql
            .query_first("SELECT COUNT(*) FROM cn100_characters")
            .unwrap()
            .unwrap();
        let docs: u64 = sql
            .query_first("SELECT COUNT(*) FROM cn100_documents")
            .unwrap()
            .unwrap();
        (accounts, roles, docs)
    };
    assert_eq!(counts(&mut sql), (0, 0, 0));
    let now = i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs(),
    )
    .unwrap();
    assert_eq!(service_day(now).unwrap(), day);
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let credentials =
        serde_json::to_vec(&json!({"account":account,"password":password,"mac":mac})).unwrap();
    assert_eq!(auth.register(&credentials, now).unwrap().status, 200);
    let name = service_fixture_name();
    let row = store
        .create_character(&account, &name, 2, 1, 50, now)
        .unwrap()
        .unwrap();
    let tick = u64::try_from(now).unwrap() * 1000;
    assert_eq!(auth.login(&credentials, tick).unwrap().status, 200);
    let authenticated = pending
        .take(&mac, Some(&account), tick)
        .unwrap()
        .expect("actual one-use owner auth");
    assert!(authenticated == account);
    assert!(pending.take(&mac, Some(&account), tick).unwrap().is_none());
    let physical = store.account_snapshot(&authenticated).unwrap();
    assert!(
        physical.characters.len() == 1
            && physical.characters[0] == row
            && physical.account.id == authenticated
    );
    let owner = ServiceOwner {
        authenticated,
        role: row,
    };
    assert_eq!(counts(&mut sql), (1, 1, 0));
    let initial = store.load_journey_document().unwrap();
    assert!(initial.revision == 0 && initial.document.is_none());

    let planned = plan_owned_initial_or_repeat(&initial, &owner, day).unwrap();
    let stale = plan_owned_initial_or_repeat(&initial, &owner, day).unwrap();
    assert_eq!(counts(&mut sql), (1, 1, 0));
    same_physical(&store, &physical);
    let first = commit_proof_only(&store, planned).unwrap();
    assert_eq!(first.revision, 1);
    let stored_first = first.document.as_ref().unwrap();
    assert_eq!(
        stored_first["Festivals"][&owner.authenticated]["Town601"],
        receipt.entries[0].after_town601
    );
    assert_eq!(
        stored_first["Festivals"][&owner.authenticated]["Pixel"],
        receipt.entries[0].after_pixel
    );
    assert_eq!(counts(&mut sql), (1, 1, 1));
    same_physical(&store, &physical);
    assert!(matches!(
        commit_proof_only(&store, stale),
        Err(StoreError::RevisionConflict)
    ));
    assert!(store.load_journey_document().unwrap() == first);
    same_physical(&store, &physical);

    let wrong_owner = ServiceOwner {
        authenticated: "invalid-fixture-owner".to_owned(),
        role: owner.role.clone(),
    };
    assert!(plan_owned_initial_or_repeat(&first, &wrong_owner, day).is_err());
    assert!(plan_owned_initial_or_repeat(&first, &owner, day + 1).is_err());
    let mut unsupported = first.clone();
    unsupported.document.as_mut().unwrap()["Festivals"][&owner.authenticated]["Town601"]["NextTrip"] =
        json!(1);
    assert!(plan_owned_initial_or_repeat(&unsupported, &owner, day).is_err());
    assert!(store.load_journey_document().unwrap() == first);

    // Fault only this newly created disposable isolated schema. A failed
    // existing document CAS cannot consume a second source entry revision.
    sql.query_drop("CREATE TRIGGER pixel_entry_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='detached pixel entry fixture failure'; END IF; END").unwrap();
    let fault = commit_proof_only(
        &store,
        plan_owned_initial_or_repeat(&first, &owner, day).unwrap(),
    );
    sql.query_drop("DROP TRIGGER pixel_entry_fault").unwrap();
    assert!(matches!(fault, Err(StoreError::Unavailable)));
    assert!(store.load_journey_document().unwrap() == first);
    same_physical(&store, &physical);

    let current = store.load_journey_document().unwrap();
    let second = commit_proof_only(
        &store,
        plan_owned_initial_or_repeat(&current, &owner, day).unwrap(),
    )
    .unwrap();
    assert_eq!(second.revision, 2);
    let stored_second = second.document.as_ref().unwrap();
    assert_eq!(
        stored_second["Festivals"][&owner.authenticated]["Town601"],
        receipt.entries[1].after_town601
    );
    assert_eq!(
        stored_second["Festivals"][&owner.authenticated]["Pixel"],
        receipt.entries[1].after_pixel
    );
    assert!(store.load_journey_document().unwrap() == second);
    assert!(plan_owned_initial_or_repeat(&second, &owner, day).is_err());
    assert_eq!(counts(&mut sql), (1, 1, 1));
    same_physical(&store, &physical);
    println!(
        "NATIVE_PIXEL_ENTRY_DETACHED_CAS_PASS actual_service_auth=1 owned_physical_role=1 first=1 repeat=1 stale=1 rollback=1 strict_unsupported=3 no_client_route=true"
    );
}

#[cfg(test)]
mod actual_live {
    use super::*;
    use dof100_native_host::{
        activity_control::ActivityControl,
        auth_http::{HostClock, SystemHostClock},
        game::{NativeGameConfig, NativeGameServer},
        journey_schedule::JourneySchedule,
    };
    use std::{
        io::Write,
        net::{Ipv4Addr, TcpListener, TcpStream},
        path::PathBuf,
        time::Duration,
    };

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
        fn observe_nonheartbeat(&mut self) -> Vec<Vec<u8>> {
            self.send(637, &[]);
            let mut frames = Vec::new();
            for _ in 0..512 {
                let frame = self.frame();
                if key(&frame, 1, 637) {
                    return frames;
                }
                frames.push(frame);
            }
            panic!("native observation barrier missing");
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
            world: sql.query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1").unwrap().unwrap(),
            accounts: sql.query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id").unwrap(),
            roles: sql.query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id").unwrap(),
            documents: sql.query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key").unwrap(),
        }
    }
    fn doc(image: &Snapshot) -> Option<&(String, i64, String)> {
        image
            .documents
            .iter()
            .find(|(key, _, _)| key == "auction-mailbox")
    }
    fn day_now() -> i32 {
        service_day((SystemHostClock.unix_millis().unwrap() / 1000) as i64).unwrap()
    }
    fn configure(control: &ActivityControl, enabled: bool) {
        let before = control.read().unwrap();
        let next = before
            .events
            .iter()
            .cloned()
            .map(|mut event| {
                event.enabled = enabled && event.id == 601;
                event
            })
            .collect::<Vec<_>>();
        let updated = control
            .update_validated(before.revision, enabled, &next, |candidate| {
                JourneySchedule::from_shared_json(
                    &serde_json::to_string(candidate).map_err(std::io::Error::other)?,
                )
                .map(|_| ())
            })
            .unwrap();
        assert!(updated.revision == before.revision + 1 && updated.enabled(601) == enabled);
        assert!(updated.events.iter().all(|e| !e.enabled || e.id == 601));
        assert!(updated.events.iter().any(|e| e.id == 2403 && !e.enabled));
        let pixel = updated.events.iter().find(|e| e.id == 601).unwrap();
        assert!(pixel.start_utc.is_none() && pixel.end_utc.is_none());
    }
    fn position(frames: &[Vec<u8>], class: u8, opcode: u16) -> usize {
        frames
            .iter()
            .position(|f| key(f, class, opcode))
            .expect("required source frame")
    }
    fn pixel_panel(frames: &[Vec<u8>], expected: Option<&str>) {
        let panels = frames
            .iter()
            .filter(|f| key(f, 0, 1940))
            .collect::<Vec<_>>();
        assert!(panels.len() == usize::from(expected.is_some()));
        if let Some(hex) = expected {
            assert!(panels[0][15] == 0 && decode_exact_hex(hex, &panels[0][16..]));
        }
        // This test deliberately validates only the entry lifecycle before a
        // visitor heartbeat. A094 real due visitor is a separate scope.
        assert!(!frames.iter().any(|f| key(f, 0, 1941)));
        assert!(!frames.iter().any(|f| f[0] == 0
            && matches!(
                opcode(f),
                1340 | 1565 | 2055 | 2134 | 538 | 2110 | 2149 | 2163
            )));
    }
    fn pixel_visibility(frames: &[Vec<u8>]) {
        let notices = frames.iter().filter(|f| key(f, 0, 108)).collect::<Vec<_>>();
        assert!(notices.len() == 1 && notices[0][15] == 1);
        let mut raw = Vec::new();
        flate2::read::ZlibDecoder::new(&notices[0][16..])
            .take(512)
            .read_to_end(&mut raw)
            .unwrap();
        assert!(raw.len() == 2 + 15 * 5 + 1 && raw[..2] == 5u16.to_le_bytes());
        let ids = raw[2..raw.len() - 1]
            .chunks_exact(15)
            .map(|row| {
                assert!(row[2] == 1 && row[3..].iter().all(|&v| v == 0));
                u16::from_le_bytes(row[..2].try_into().unwrap())
            })
            .collect::<Vec<_>>();
        assert!(ids == [414, 462, 482, 601, 2449] && raw.last() == Some(&0));
    }
    fn no_positive(frames: &[Vec<u8>]) {
        pixel_panel(frames, None);
        assert!(
            !frames
                .iter()
                .any(|f| key(f, 1, 681) && f.get(16) == Some(&1))
        );
    }

    /// Actual future targeted client test, not a substitute for the
    /// separate detached service CAS previously proven by #619.
    #[test]
    #[ignore = "future exact same-run source receipt and isolated native own TCP only"]
    fn actual_native_own_pixel_entry_three_times() {
        let env = |key| std::env::var(key).expect("generated isolated fixture required");
        assert!(
            env("CSHARP_PIXEL_ENTRY_PHASE_PROOF") == "1"
                && env("CSHARP_PIXEL_ENTRY_THIRD_REPEAT") == "1"
        );
        let (reference, day, commit) = actual_receipt();
        compare(&reference, day, &commit, 3);
        assert!(day_now() == day);
        let database = env("A091_LIVE_DATABASE");
        assert!(
            database
                .strip_prefix("dnf100_a091_live_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let user = env("RUST_AUTH_TEST_USER");
        assert!(
            user.strip_prefix("audit_")
                .is_some_and(|s| generated_hex(s, 12))
        );
        let db_password = env("RUST_AUTH_TEST_PASSWORD");
        let owner = env("A091_LIVE_OWNER");
        let password = env("A091_LIVE_PASSWORD");
        let mac = env("A091_LIVE_MAC");
        assert!(
            generated_hex(&db_password, 48)
                && generated_hex(&password, 48)
                && generated_hex(&mac, 12)
        );
        assert!(
            owner
                .strip_prefix("fixture_")
                .is_some_and(|s| generated_hex(s, 12))
        );
        let private = PathBuf::from(env("A091_LIVE_PRIVATE"));
        let root = PathBuf::from(env("RUNNER_TEMP"));
        let suffix = private
            .file_name()
            .and_then(|v| v.to_str())
            .and_then(|v| v.strip_prefix("pixel-town-native-"))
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
                && fs::symlink_metadata(&private).is_ok_and(|m| m.file_type().is_dir())
                && fs::canonicalize(&private).is_ok_and(|p| p == private)
        );
        let activity_file = private.join("native-activities.json");
        assert!(!activity_file.exists());
        let control = ActivityControl::new(&activity_file);
        configure(&control, false);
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
            .create_character(
                &owner,
                &service_fixture_name(),
                2,
                1,
                50,
                (now / 1000) as i64,
            )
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
        let mut client = join();
        pixel_panel(&client.select(), None);
        let before_ready = capture(&mut sql);
        pixel_panel(&client.ready(), None);
        let baseline = capture(&mut sql);
        assert!(before_ready == baseline);
        assert!(baseline.accounts.len() == 1 && baseline.roles.len() == 1);
        let base = default_auction().unwrap();
        let default_book = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        let initial_own = with_owned_book(base.clone(), &owner, default_book.clone()).unwrap();
        if let Some((_, revision, raw)) = doc(&baseline) {
            assert!(*revision > 0);
            let actual: Value = serde_json::from_str(raw).unwrap();
            assert!(actual == base || actual == initial_own);
        }
        configure(&control, true);
        let prior = client.ready();
        pixel_panel(&prior, Some(&reference.prior_panel_hex));
        pixel_visibility(&prior);
        assert!(
            position(&prior, 1, 1715) < position(&prior, 0, 108)
                && position(&prior, 0, 108) < position(&prior, 0, 1940)
        );
        assert!(baseline == capture(&mut sql));
        let repeated_ready = client.ready();
        pixel_panel(&repeated_ready, None);
        assert!(!repeated_ready.iter().any(|f| key(f, 0, 108)));
        assert!(baseline == capture(&mut sql));

        // Existing invalid C4 cannot mint or retire a valid prior own marker.
        let invalid = client.exchange(4, &[0xff, 0xff]);
        assert!(
            invalid
                .iter()
                .any(|f| key(f, 1, 4) && f[16..] == [0, 20, 0])
        );
        no_positive(&invalid);
        assert!(baseline == capture(&mut sql));
        let request = [
            601i32.to_le_bytes(),
            14i32.to_le_bytes(),
            1i32.to_le_bytes(),
        ]
        .concat();

        // Native-only isolated definite fault: no source rollback frame
        // parity is claimed from the older source positive fixture.
        sql.query_drop("CREATE TRIGGER a091_entry_insert_fault BEFORE INSERT ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated pixel rollback'; END IF; END").unwrap();
        sql.query_drop("CREATE TRIGGER a091_entry_update_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated pixel rollback'; END IF; END").unwrap();
        let fault = client.exchange(681, &request);
        no_positive(&fault);
        assert!(baseline == capture(&mut sql));
        sql.query_drop("DROP TRIGGER a091_entry_insert_fault")
            .unwrap();
        sql.query_drop("DROP TRIGGER a091_entry_update_fault")
            .unwrap();

        // The expected book is independently constructed from pinned native
        // defaults, not imported from source or written by the fixture.
        let mut book = default_book;
        let original_revision = doc(&baseline).map_or(0, |(_, r, _)| *r);
        for (index, source) in reference.entries.iter().enumerate() {
            let frames = client.exchange(681, &request);
            pixel_panel(&frames, Some(&source.panel_hex));
            let acks = frames.iter().filter(|f| key(f, 1, 681)).collect::<Vec<_>>();
            assert!(
                acks.len() == 1
                    && acks[0][15] == 0
                    && decode_exact_hex(&source.ack_hex, &acks[0][16..])
            );
            assert!(position(&frames, 0, 1940) < position(&frames, 1, 681));
            assert!(
                !frames
                    .iter()
                    .any(|f| f[0] == 0 && matches!(opcode(f), 14 | 99))
            );
            book["Town601"]["Version"] = json!(index + 1);
            if index == 0 {
                book["Pixel"]["Day"] = json!(day);
                book["Pixel"]["Revision"] = json!(1);
                book["Pixel"]["LastConnect"] = json!(day);
                book["Pixel"]["PixelBossMask"] = json!(0);
                book["Pixel"]["Today"] = json!({"0":1,"3":0});
                book["Pixel"]["Total"] = json!({"0":1,"1":1,"2":1,"17":0});
            }
            let expected = with_owned_book(base.clone(), &owner, book.clone()).unwrap();
            let after = capture(&mut sql);
            assert!(
                baseline.world == after.world
                    && baseline.accounts == after.accounts
                    && baseline.roles == after.roles
            );
            assert!(
                after
                    .documents
                    .iter()
                    .filter(|(k, _, _)| k != "auction-mailbox")
                    .eq(baseline
                        .documents
                        .iter()
                        .filter(|(k, _, _)| k != "auction-mailbox"))
            );
            let (_, revision, raw) = doc(&after).expect("actual native entry document");
            assert!(*revision == original_revision + index as i64 + 1);
            assert!(serde_json::from_str::<Value>(raw).unwrap() == expected);
            assert!(day_now() == day);
        }
        let committed = capture(&mut sql);
        // Source market was really armed by the three entries. A config
        // close/reopen with no actual changed C1715 visibility is not a
        // proven clear. This narrow native path must refuse re-admission;
        // no assertion of source rejection or A094 behavior is made.
        configure(&control, false);
        let observed = client.observe_nonheartbeat();
        no_positive(&observed);
        assert!(!observed.iter().any(|f| key(f, 0, 108)));
        configure(&control, true);
        let observed = client.observe_nonheartbeat();
        no_positive(&observed);
        assert!(!observed.iter().any(|f| key(f, 0, 108)));
        no_positive(&client.exchange(681, &request));
        assert!(committed == capture(&mut sql));
        client.exit();
        assert!(committed == capture(&mut sql));
        let mut fresh = join();
        // Authenticated account is not a current selected actor.
        no_positive(&fresh.exchange(681, &request));
        assert!(committed == capture(&mut sql));
        let fresh_select = fresh.select();
        assert!(reference.fresh_panels_hex.len() == 1);
        pixel_panel(&fresh_select, Some(&reference.fresh_panels_hex[0]));
        assert!(position(&fresh_select, 1, 4) < position(&fresh_select, 0, 1940));
        pixel_visibility(&fresh_select);
        assert!(position(&fresh_select, 0, 108) < position(&fresh_select, 0, 1940));
        let fresh_ready = fresh.ready();
        pixel_panel(&fresh_ready, None);
        assert!(!fresh_ready.iter().any(|f| key(f, 0, 108)));
        assert!(committed == capture(&mut sql));
        configure(&control, false);
        pixel_panel(&fresh.ready(), None);
        assert!(committed == capture(&mut sql));
        fresh.exit();
        assert!(committed == capture(&mut sql) && day_now() == day);
        game.stop();
        println!(
            "NATIVE_A091_LIVE_ENTRY_PASS actual_auth=2 original_phase_exact=1 native_entry=3 source_frames_exact=3 one_daily_fact=1 whole_document_only=3 invalid_c4_no_write=1 definite_fault_no_write=1 unselected_no_write=1 unobserved_close_reopen_zero=1 fresh_c4_exact=1 fresh_ready_duplicate=0 no_visitor_due_claim=true"
        );
    }

    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase", deny_unknown_fields)]
    struct DispatchReceipt {
        source_commit: String,
        rust_commit: String,
        service_day: i32,
        scope: String,
        cases: Vec<DispatchCase>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase", deny_unknown_fields)]
    struct DispatchCase {
        case: String,
        frames: Vec<DispatchFrameDigest>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase", deny_unknown_fields)]
    struct DispatchFrameDigest {
        category: u8,
        opcode: u16,
        body_length: usize,
        sha256: String,
    }
    const DISPATCH_STAGES: [&str; 8] = [
        "enabled-prior-view",
        "actual-entry",
        "actual-dispatch",
        "fresh-c4-projection",
        "fresh-ready-projection",
        "fresh-projected-return-denied",
        "fresh-ordinary-entry",
        "duplicate-return-denied",
    ];
    fn load_dispatch_receipt(day: i32) -> Option<DispatchReceipt> {
        match std::env::var("PIXEL_ACTIVE_RELOGIN_RECEIPT") {
            Err(std::env::VarError::NotPresent) => return None,
            Ok(value) if value == "1" => {}
            _ => panic!("explicit optional receipt mode required"),
        }
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let root = PathBuf::from(std::env::var("RUNNER_TEMP").unwrap());
        let private = PathBuf::from(std::env::var("A095_SOURCE_PRIVATE").unwrap());
        assert!(
            root.is_absolute() && private.is_absolute() && private.parent() == Some(root.as_path())
        );
        assert_eq!(root.canonicalize().unwrap(), root);
        assert_eq!(private.canonicalize().unwrap(), private);
        assert!(fs::symlink_metadata(&root).unwrap().file_type().is_dir());
        let suffix = private
            .file_name()
            .and_then(|x| x.to_str())
            .and_then(|x| x.strip_prefix("pixel-active-relogin-source-"))
            .unwrap();
        assert!(suffix.len() == 6 && suffix.bytes().all(|x| x.is_ascii_alphanumeric()));
        let meta = fs::symlink_metadata(&private).unwrap();
        assert!(meta.file_type().is_dir() && meta.permissions().mode() & 0o777 == 0o700);
        let path = private.join("pixel-active-relogin-receipt.json");
        let meta = fs::symlink_metadata(&path).unwrap();
        assert!(
            meta.file_type().is_file()
                && meta.nlink() == 1
                && meta.permissions().mode() & 0o777 == 0o600
                && meta.len() <= 8192
        );
        let file = fs::File::open(&path).unwrap();
        let opened = file.metadata().unwrap();
        assert!(
            opened.is_file()
                && opened.nlink() == 1
                && opened.permissions().mode() & 0o777 == 0o600
                && (opened.dev(), opened.ino(), opened.len())
                    == (meta.dev(), meta.ino(), meta.len())
        );
        assert_eq!(path.canonicalize().unwrap(), path);
        let mut bytes = Vec::new();
        file.take(8193).read_to_end(&mut bytes).unwrap();
        let expected = std::env::var("A095_SOURCE_RECEIPT_SHA256").unwrap();
        assert!(
            bytes.len() <= 8192
                && generated_hex(&expected, 64)
                && format!("{:x}", Sha256::digest(&bytes)) == expected
        );
        let receipt: DispatchReceipt = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(receipt.source_commit, SOURCE);
        assert_eq!(receipt.rust_commit, std::env::var("RUST_COMMIT").unwrap());
        assert_eq!(receipt.service_day, day);
        assert_eq!(
            receipt.scope,
            "A095 original first own dispatch and fresh projected return only"
        );
        assert_eq!(receipt.cases.len(), DISPATCH_STAGES.len());
        for (index, (case, stage)) in receipt.cases.iter().zip(DISPATCH_STAGES).enumerate() {
            assert_eq!(case.case, stage);
            let shape = case
                .frames
                .iter()
                .map(|f| (f.category, f.opcode, f.body_length))
                .collect::<Vec<_>>();
            match index {
                0 => assert_eq!(shape, [(0, 1940, 0x34ec)]),
                1 | 2 | 6 => assert_eq!(shape, [(0, 1940, 0x34ec), (1, 681, 45)]),
                3 | 4 => assert!(shape.len() <= 8 && shape.iter().all(|v| *v == (0, 1940, 0x34ec))),
                5 | 7 => assert_eq!(shape, [(1, 681, 47)]),
                _ => unreachable!(),
            }
            assert!(case.frames.iter().all(|f| generated_hex(&f.sha256, 64)));
        }
        assert!(!receipt.cases[3].frames.is_empty() || !receipt.cases[4].frames.is_empty());
        Some(receipt)
    }
    fn verify_dispatch_receipt(
        receipt: &Option<DispatchReceipt>,
        index: usize,
        frames: &[Vec<u8>],
        panels_only: bool,
    ) {
        let Some(receipt) = receipt else {
            return;
        };
        let actual = frames
            .iter()
            .filter(|f| key(f, 0, 1940) || (!panels_only && key(f, 1, 681)))
            .collect::<Vec<_>>();
        let observed = &receipt.cases[index].frames;
        assert_eq!(actual.len(), observed.len());
        for (frame, source) in actual.iter().zip(observed) {
            assert_eq!(
                (frame[0], opcode(frame), frame.len() - 16, frame[15]),
                (source.category, source.opcode, source.body_length, 0)
            );
            assert_eq!(format!("{:x}", Sha256::digest(&frame[16..])), source.sha256);
        }
    }

    // A095 exact fixed original #612 source expected stages, previously
    // actual run52705241345/job163114010031. These source-derived expected
    // values are read-only assertions, never source state import or seed.
    fn dispatch_panel(frames: &[Vec<u8>], expected: &[u8]) {
        let hex = expected
            .iter()
            .map(|b| format!("{b:02X}"))
            .collect::<String>();
        pixel_panel(frames, Some(&hex));
    }
    fn dispatch_ack(frames: &[Vec<u8>], request: &[u8], ok: bool) {
        let mut expected = vec![0; if ok { 45 } else { 47 }];
        let at = if ok {
            expected[0] = 1;
            1
        } else {
            expected[1..3].copy_from_slice(&19u16.to_le_bytes());
            3
        };
        expected[at..at + request.len()].copy_from_slice(request);
        let acks = frames.iter().filter(|f| key(f, 1, 681)).collect::<Vec<_>>();
        assert!(acks.len() == 1 && acks[0][15] == 0 && acks[0][16..] == expected);
        if ok {
            assert!(position(frames, 0, 1940) < position(frames, 1, 681));
        }
        assert!(
            !frames
                .iter()
                .any(|f| f[0] == 0 && matches!(opcode(f), 14 | 99))
        );
    }
    fn check_dispatch_document(before: &Snapshot, after: &Snapshot, expected: &Value, delta: i64) {
        assert!(
            before.world == after.world
                && before.accounts == after.accounts
                && before.roles == after.roles
        );
        assert!(
            before
                .documents
                .iter()
                .filter(|(k, _, _)| k != "auction-mailbox")
                .eq(after
                    .documents
                    .iter()
                    .filter(|(k, _, _)| k != "auction-mailbox"))
        );
        let prior = doc(before).map_or(0, |(_, revision, _)| *revision);
        let (_, revision, raw) = doc(after).expect("actual own Pixel committed document");
        assert_eq!(*revision, prior + delta);
        assert!(serde_json::from_str::<Value>(raw).unwrap() == *expected);
    }

    #[test]
    #[ignore = "future isolated generated own native TCP, fixed source #612 before/after model only"]
    fn actual_native_own_pixel_first_dispatch_relogin_return() {
        let env = |key| std::env::var(key).expect("generated isolated fixture required");
        assert_eq!(env("SOURCE_COMMIT"), SOURCE);
        assert!(generated_hex(&env("RUST_COMMIT"), 40));
        let day = day_now();
        let source_receipt = load_dispatch_receipt(day);
        let database = env("A095_LIVE_DATABASE");
        assert!(
            database
                .strip_prefix("dnf100_a095_live_")
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let user = env("RUST_AUTH_TEST_USER");
        assert!(
            user.strip_prefix("audit_")
                .is_some_and(|s| generated_hex(s, 12))
        );
        let db_password = env("RUST_AUTH_TEST_PASSWORD");
        let owner = env("A095_LIVE_OWNER");
        let password = env("A095_LIVE_PASSWORD");
        let mac = env("A095_LIVE_MAC");
        assert!(
            generated_hex(&db_password, 48)
                && generated_hex(&password, 48)
                && generated_hex(&mac, 12)
        );
        assert!(
            owner
                .strip_prefix("fixture_")
                .is_some_and(|s| generated_hex(s, 12))
        );
        let private = PathBuf::from(env("A095_LIVE_PRIVATE"));
        let root = PathBuf::from(env("RUNNER_TEMP"));
        let suffix = private
            .file_name()
            .and_then(|v| v.to_str())
            .and_then(|v| v.strip_prefix("pixel-dispatch-native-"))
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
        configure(&control, false);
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
            .create_character(
                &owner,
                &service_fixture_name(),
                2,
                1,
                50,
                (now / 1000) as i64,
            )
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

        let mut client = join();
        pixel_panel(&client.select(), None);
        let before_ready = capture(&mut sql);
        pixel_panel(&client.ready(), None);
        let baseline = capture(&mut sql);
        assert!(
            before_ready == baseline && baseline.accounts.len() == 1 && baseline.roles.len() == 1
        );
        let physical: dof100_native_host::store::CharacterRecord =
            serde_json::from_str(&baseline.roles[0]).unwrap();
        assert_eq!(
            (
                physical.id,
                physical.account_id.as_str(),
                physical.slot,
                physical.level,
                physical.job
            ),
            (row.id, owner.as_str(), 0, 1, 2)
        );
        let base = default_auction().unwrap();
        let mut book = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        assert!(book["Town601"]["Roster"].as_object().unwrap().is_empty());
        assert_eq!(book["Town601"]["Version"], 0);
        assert_eq!(book["Town601"]["NextTrip"], 0);
        let initial = with_owned_book(base.clone(), &owner, book.clone()).unwrap();
        if let Some((_, revision, raw)) = doc(&baseline) {
            assert!(*revision > 0);
            let current: Value = serde_json::from_str(raw).unwrap();
            assert!(current == base || current == initial);
        }
        configure(&control, true);
        let visible = client.ready();
        let default_panel = panel(&book["Town601"], false);
        dispatch_panel(&visible, &default_panel);
        verify_dispatch_receipt(&source_receipt, 0, &visible, true);
        pixel_visibility(&visible);
        assert!(
            position(&visible, 1, 1715) < position(&visible, 0, 108)
                && position(&visible, 0, 108) < position(&visible, 0, 1940)
        );
        assert!(baseline == capture(&mut sql));

        let entry = [601i32, 14, 1]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        let assign = [601i32, 13, 10000, 100]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        let explicit_return = [601i32, 13, 10000, 0]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        // No native source-backed actual entry yet: do not mint a trip.
        no_positive(&client.exchange(681, &assign));
        assert!(baseline == capture(&mut sql));

        let first_clock = std::time::Instant::now();
        let first = client.exchange(681, &entry);
        let first_panel = panel(&book["Town601"], true);
        dispatch_panel(&first, &first_panel);
        dispatch_ack(&first, &entry, true);
        verify_dispatch_receipt(&source_receipt, 1, &first, false);
        book["Town601"]["Version"] = json!(1);
        book["Pixel"]["Day"] = json!(day);
        book["Pixel"]["Revision"] = json!(1);
        book["Pixel"]["LastConnect"] = json!(day);
        book["Pixel"]["PixelBossMask"] = json!(0);
        book["Pixel"]["Today"] = json!({"0":1,"3":0});
        book["Pixel"]["Total"] = json!({"0":1,"1":1,"2":1,"17":0});
        let entered = capture(&mut sql);
        check_dispatch_document(
            &baseline,
            &entered,
            &with_owned_book(base.clone(), &owner, book.clone()).unwrap(),
            1,
        );

        // Future isolated native definite transactional failure only;
        // no source rollback body parity claimed by #612.
        sql.query_drop("CREATE TRIGGER a095_dispatch_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated pixel dispatch rollback'; END IF; END").unwrap();
        no_positive(&client.exchange(681, &assign));
        assert!(entered == capture(&mut sql));
        sql.query_drop("DROP TRIGGER a095_dispatch_fault").unwrap();

        // Real elapsed clock only; fail closed if slow test crosses the
        // unverified A094 natural visitor boundary. Never reset/forge time.
        assert!(first_clock.elapsed() < Duration::from_secs(8) && day_now() == day);
        let assigned = client.exchange(681, &assign);
        let mut active_panel = first_panel.clone();
        put_i32(&mut active_panel, 0xe24 + 28, 100);
        put_i32(&mut active_panel, 0x343c + 8, 1);
        dispatch_panel(&assigned, &active_panel);
        dispatch_ack(&assigned, &assign, true);
        verify_dispatch_receipt(&source_receipt, 2, &assigned, false);
        book["Town601"]["Version"] = json!(2);
        book["Town601"]["NextTrip"] = json!(1);
        let default_hero = json!({"Level":1,"Xp":0,"Energy":156,"Life":1000,"Route":0,
            "Owner":0,"Trip":0,"SurvivorsAfterLoss":0,"RestUntil":0,
            "Points":[0,0,0,0],"Gear":[0,0,0,0],"MaxLife":1000,"Ready":true,"RestRoom":0});
        let mut active_hero = default_hero.clone();
        active_hero["Owner"] = json!(row.id);
        active_hero["Route"] = json!(100);
        active_hero["Trip"] = json!(1);
        book["Town601"]["Roster"]["10000"] = active_hero;
        book["Pixel"]["Revision"] = json!(2);
        book["Pixel"]["Today"]["1"] = json!(1);
        let active = capture(&mut sql);
        check_dispatch_document(
            &entered,
            &active,
            &with_owned_book(base.clone(), &owner, book.clone()).unwrap(),
            1,
        );
        client.exit();
        assert!(active == capture(&mut sql));

        // Actual new one-use login and C4; no imported post-state or
        // fake cutoff. Original #612 observes a returned view without
        // touching the physical active trip.
        let mut fresh = join();
        no_positive(&fresh.exchange(681, &entry));
        assert!(active == capture(&mut sql));
        let mut returned_panel = first_panel.clone();
        put_i32(&mut returned_panel, 0x343c + 8, 1);
        let select = fresh.select();
        dispatch_panel(&select, &returned_panel);
        verify_dispatch_receipt(&source_receipt, 3, &select, true);
        assert!(position(&select, 1, 4) < position(&select, 0, 1940));
        pixel_visibility(&select);
        assert!(active == capture(&mut sql));
        // No actual source ready yet; native cannot persist projection.
        no_positive(&fresh.exchange(681, &entry));
        assert!(active == capture(&mut sql));
        let ready = fresh.ready();
        pixel_panel(&ready, None);
        verify_dispatch_receipt(&source_receipt, 4, &ready, true);
        assert!(active == capture(&mut sql) && day_now() == day);
        let deny = fresh.exchange(681, &explicit_return);
        pixel_panel(&deny, None);
        dispatch_ack(&deny, &explicit_return, false);
        verify_dispatch_receipt(&source_receipt, 5, &deny, false);
        assert!(active == capture(&mut sql));

        sql.query_drop("CREATE TRIGGER a095_return_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated pixel return rollback'; END IF; END").unwrap();
        no_positive(&fresh.exchange(681, &entry));
        assert!(active == capture(&mut sql));
        sql.query_drop("DROP TRIGGER a095_return_fault").unwrap();
        let returned_clock = std::time::Instant::now();
        let next = fresh.exchange(681, &entry);
        dispatch_panel(&next, &returned_panel);
        dispatch_ack(&next, &entry, true);
        verify_dispatch_receipt(&source_receipt, 6, &next, false);
        book["Town601"]["Version"] = json!(3);
        book["Town601"]["Roster"]["10000"] = default_hero;
        let returned = capture(&mut sql);
        check_dispatch_document(
            &active,
            &returned,
            &with_owned_book(base, &owner, book).unwrap(),
            1,
        );
        let denied = fresh.exchange(681, &explicit_return);
        pixel_panel(&denied, None);
        dispatch_ack(&denied, &explicit_return, false);
        verify_dispatch_receipt(&source_receipt, 7, &denied, false);
        assert!(returned == capture(&mut sql));
        assert!(returned_clock.elapsed() < Duration::from_secs(8));
        configure(&control, false);
        pixel_panel(&fresh.ready(), None);
        assert!(returned == capture(&mut sql));
        fresh.exit();
        assert!(returned == capture(&mut sql) && day_now() == day);
        game.stop();
        println!(
            "NATIVE_A095_OWN_DISPATCH_RELOGIN_PASS actual_auth=2 entry_once=1 dispatch_once=1 active_exit_no_write=1 fresh_projection_no_write=1 pre_ready_denied=1 actual_next_entry=1 persisted_returned=1 definite_fault_no_write=2 explicit_projected_return_denied=1 duplicate_return_denied=1 exact_own_doc_commits=3 no_visitor_battle_asset_reward=true"
        );
    }

    #[test]
    #[ignore = "future isolated native actual own manual recall, prior original actual f190b9a6"]
    fn actual_native_own_pixel_same_live_manual_recall() {
        run_a096(false);
    }

    #[test]
    #[ignore = "generated isolated database; exact actual source #681 interruption only"]
    fn actual_native_own_pixel_repeated_trip_interruption() {
        run_a096(true);
    }

    fn run_a096(interrupted: bool) {
        let env = |key| std::env::var(key).expect("generated isolated fixture required");
        assert_eq!(env("SOURCE_COMMIT"), SOURCE);
        assert!(generated_hex(&env("RUST_COMMIT"), 40));
        let (source_head, source_run, source_job, schema_prefix, private_prefix) = if interrupted {
            (
                "f4690ea7f6d66eb1932922feafb1cdd4a3590075",
                "52758621064",
                "163293358342",
                "dnf100_a096_interrupt_",
                "pixel-interrupt-native-",
            )
        } else {
            (
                "f190b9a6ea86febd19f56c9c2f0f37a2fcf08e26",
                "52700949877",
                "163099948325",
                "dnf100_a096_live_",
                "pixel-recall-native-",
            )
        };
        assert_eq!(env("A096_SOURCE_ACTUAL_HEAD"), source_head);
        assert_eq!(env("A096_SOURCE_ACTUAL_RUN"), source_run);
        assert_eq!(env("A096_SOURCE_ACTUAL_JOB"), source_job);
        let day = day_now();
        let database = env("A096_LIVE_DATABASE");
        assert!(
            database
                .strip_prefix(schema_prefix)
                .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        );
        let user = env("RUST_AUTH_TEST_USER");
        assert!(
            user.strip_prefix("audit_")
                .is_some_and(|s| generated_hex(s, 12))
        );
        let db_password = env("RUST_AUTH_TEST_PASSWORD");
        let owner = env("A096_LIVE_OWNER");
        let password = env("A096_LIVE_PASSWORD");
        let mac = env("A096_LIVE_MAC");
        assert!(
            generated_hex(&db_password, 48)
                && generated_hex(&password, 48)
                && generated_hex(&mac, 12)
        );
        assert!(
            owner
                .strip_prefix("fixture_")
                .is_some_and(|s| generated_hex(s, 12))
        );
        let private = PathBuf::from(env("A096_LIVE_PRIVATE"));
        let root = PathBuf::from(env("RUNNER_TEMP"));
        let suffix = private
            .file_name()
            .and_then(|v| v.to_str())
            .and_then(|v| v.strip_prefix(private_prefix))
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
        configure(&control, false);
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
            .create_character(
                &owner,
                &service_fixture_name(),
                2,
                1,
                50,
                (now / 1000) as i64,
            )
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

        let mut client = join();
        let selected = client.select();
        pixel_panel(&selected, None);
        let before_ready = capture(&mut sql);
        let initial_ready = client.ready();
        pixel_panel(&initial_ready, None);
        assert!(selected.iter().chain(&initial_ready).any(|f| key(f, 0, 23)
            && f[15] == 0
            && f.len() >= 23
            && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
            && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
            && f[22] == 1));
        let baseline = capture(&mut sql);
        assert!(
            before_ready == baseline && baseline.accounts.len() == 1 && baseline.roles.len() == 1
        );
        let physical: dof100_native_host::store::CharacterRecord =
            serde_json::from_str(&baseline.roles[0]).unwrap();
        assert_eq!(
            (
                physical.id,
                physical.account_id.as_str(),
                physical.slot,
                physical.level,
                physical.job
            ),
            (row.id, owner.as_str(), 0, 1, 2)
        );
        assert_eq!(
            physical
                .state()
                .unwrap()
                .get("grow_type")
                .and_then(serde_json::Value::as_u64),
            Some(1)
        );
        let base = default_auction().unwrap();
        let mut book = NativeFestivalCatalog::pinned()
            .unwrap()
            .normalize_account(None)
            .unwrap();
        assert!(book["Town601"]["Roster"].as_object().unwrap().is_empty());
        assert_eq!(book["Town601"]["Version"], 0);
        assert_eq!(book["Town601"]["NextTrip"], 0);
        let initial = with_owned_book(base.clone(), &owner, book.clone()).unwrap();
        if let Some((_, revision, raw)) = doc(&baseline) {
            assert!(*revision > 0);
            let current: Value = serde_json::from_str(raw).unwrap();
            assert!(current == base || current == initial);
        }
        configure(&control, true);
        let visible = client.ready();
        let default_panel = panel(&book["Town601"], false);
        dispatch_panel(&visible, &default_panel);
        pixel_visibility(&visible);
        assert!(
            position(&visible, 1, 1715) < position(&visible, 0, 108)
                && position(&visible, 0, 108) < position(&visible, 0, 1940)
        );
        assert!(baseline == capture(&mut sql));

        let entry = [601i32, 14, 1]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        let assign = [601i32, 13, 10000, 100]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        let explicit_return = [601i32, 13, 10000, 0]
            .into_iter()
            .flat_map(i32::to_le_bytes)
            .collect::<Vec<_>>();
        let first_clock = std::time::Instant::now();
        let first_wall = SystemHostClock.unix_millis().unwrap();
        let before_due = || {
            assert!(day_now() == day && first_clock.elapsed() < Duration::from_secs(8));
            assert!(
                SystemHostClock
                    .unix_millis()
                    .unwrap()
                    .checked_sub(first_wall)
                    .is_some_and(|ms| ms < 8000)
            );
        };
        let first = client.exchange(681, &entry);
        before_due();
        let first_panel = panel(&book["Town601"], true);
        dispatch_panel(&first, &first_panel);
        dispatch_ack(&first, &entry, true);
        book["Town601"]["Version"] = json!(1);
        book["Pixel"]["Day"] = json!(day);
        book["Pixel"]["Revision"] = json!(1);
        book["Pixel"]["LastConnect"] = json!(day);
        book["Pixel"]["PixelBossMask"] = json!(0);
        book["Pixel"]["Today"] = json!({"0":1,"3":0});
        book["Pixel"]["Total"] = json!({"0":1,"1":1,"2":1,"17":0});
        let entered = capture(&mut sql);
        check_dispatch_document(
            &baseline,
            &entered,
            &with_owned_book(base.clone(), &owner, book.clone()).unwrap(),
            1,
        );

        // Source actual f190b9a6 run52700949877/job163099948325:
        // real first dispatch, same-route repeat increments only Town Version,
        // same-live manual recall, duplicate refusal, genuine fresh retained.
        // No source state import, no battle/kill/reward/visitor.
        before_due();
        println!("NATIVE_A096_RECALL_STAGE:actual-dispatch");
        let assigned = client.exchange(681, &assign);
        before_due();
        let mut active_panel = first_panel.clone();
        put_i32(&mut active_panel, 0xe24 + 28, 100);
        put_i32(&mut active_panel, 0x343c + 8, 1);
        dispatch_panel(&assigned, &active_panel);
        dispatch_ack(&assigned, &assign, true);
        book["Town601"]["Version"] = json!(2);
        book["Town601"]["NextTrip"] = json!(1);
        let default_hero = json!({"Level":1,"Xp":0,"Energy":156,"Life":1000,"Route":0,
            "Owner":0,"Trip":0,"SurvivorsAfterLoss":0,"RestUntil":0,
            "Points":[0,0,0,0],"Gear":[0,0,0,0],"MaxLife":1000,"Ready":true,"RestRoom":0});
        let mut active_hero = default_hero.clone();
        active_hero["Owner"] = json!(row.id);
        active_hero["Route"] = json!(100);
        active_hero["Trip"] = json!(1);
        book["Town601"]["Roster"]["10000"] = active_hero;
        book["Pixel"]["Revision"] = json!(2);
        book["Pixel"]["Today"]["1"] = json!(1);
        let active = capture(&mut sql);
        check_dispatch_document(
            &entered,
            &active,
            &with_owned_book(base.clone(), &owner, book.clone()).unwrap(),
            1,
        );

        // Actual same live owner repeat follows source: exactly one durable
        // town Version update, no second trip, experience, or activity fact.
        before_due();
        println!("NATIVE_A096_RECALL_STAGE:same-route-repeat");
        let repeated_frames = client.exchange(681, &assign);
        before_due();
        dispatch_panel(&repeated_frames, &active_panel);
        dispatch_ack(&repeated_frames, &assign, true);
        book["Town601"]["Version"] = json!(3);
        let repeated = capture(&mut sql);
        check_dispatch_document(
            &active,
            &repeated,
            &with_owned_book(base.clone(), &owner, book.clone()).unwrap(),
            1,
        );

        if interrupted {
            // Actual corrected #681 source: V3 same-route trip is still
            // durable active when the real owner leaves; a fresh first
            // auth/C4 only projects the returned hero without a save.
            before_due();
            client.exit();
            assert!(repeated == capture(&mut sql));
            let mut fresh = join();
            let selected = fresh.select();
            pixel_visibility(&selected);
            let ready = fresh.ready();
            assert!(selected.iter().chain(&ready).any(|f| key(f, 0, 23)
                && f[15] == 0
                && f.len() >= 23
                && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
                && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
                && f[22] == 1));
            let mut returned_panel = first_panel.clone();
            put_i32(&mut returned_panel, 0x343c + 8, 1);
            let frames = selected.iter().chain(&ready).cloned().collect::<Vec<_>>();
            let panels = frames
                .iter()
                .filter(|f| key(f, 0, 1940))
                .collect::<Vec<_>>();
            // Source actual #681 asserted aggregate content, not separate
            // C4/C1715 packet counts.
            assert!(
                !panels.is_empty()
                    && panels
                        .iter()
                        .all(|f| f[15] == 0 && f[16..] == returned_panel)
            );
            assert!(!frames.iter().any(|f| key(f, 0, 1941)));
            assert!(repeated == capture(&mut sql) && day_now() == day);
            let denied = fresh.exchange(681, &explicit_return);
            pixel_panel(&denied, None);
            dispatch_ack(&denied, &explicit_return, false);
            assert!(repeated == capture(&mut sql));
            let next_clock = std::time::Instant::now();
            let next_wall = SystemHostClock.unix_millis().unwrap();
            let next_before_due = || {
                assert!(day_now() == day && next_clock.elapsed() < Duration::from_secs(8));
                assert!(
                    SystemHostClock
                        .unix_millis()
                        .unwrap()
                        .checked_sub(next_wall)
                        .is_some_and(|ms| ms < 8000)
                );
            };
            let entered_again = fresh.exchange(681, &entry);
            next_before_due();
            dispatch_panel(&entered_again, &returned_panel);
            dispatch_ack(&entered_again, &entry, true);
            book["Town601"]["Version"] = json!(4);
            book["Town601"]["Roster"]["10000"] = default_hero;
            let returned = capture(&mut sql);
            check_dispatch_document(
                &repeated,
                &returned,
                &with_owned_book(base, &owner, book.clone()).unwrap(),
                1,
            );
            let denied = fresh.exchange(681, &explicit_return);
            next_before_due();
            pixel_panel(&denied, None);
            dispatch_ack(&denied, &explicit_return, false);
            assert!(returned == capture(&mut sql));
            fresh.exit();
            assert!(returned == capture(&mut sql));
            // Third genuine auth, same-day exact persisted V4 returned view.
            // No new action, second entry, active trip or visitor minted.
            let mut final_peer = join();
            let selected = final_peer.select();
            pixel_visibility(&selected);
            let ready = final_peer.ready();
            assert!(selected.iter().chain(&ready).any(|f| key(f, 0, 23)
                && f[15] == 0
                && f.len() >= 23
                && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
                && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
                && f[22] == 1));
            let frames = selected.iter().chain(&ready).cloned().collect::<Vec<_>>();
            let panels = frames
                .iter()
                .filter(|f| key(f, 0, 1940))
                .collect::<Vec<_>>();
            assert!(
                !panels.is_empty()
                    && panels
                        .iter()
                        .all(|f| f[15] == 0 && f[16..] == returned_panel)
            );
            assert!(!frames.iter().any(|f| key(f, 0, 1941)));
            assert!(returned == capture(&mut sql) && day_now() == day);
            configure(&control, false);
            pixel_panel(&final_peer.ready(), None);
            assert!(returned == capture(&mut sql));
            final_peer.exit();
            assert!(returned == capture(&mut sql));
            game.stop();
            assert!(returned == capture(&mut sql) && day_now() == day);
            println!(
                "NATIVE_A096_REPEATED_ACTIVE_RELOGIN_PASS source_prior_run=52758621064 actual_auth=3 entry_once=1 dispatch_once=1 same_route_repeat=1 active_v3_exit_no_write=1 fresh_projected_return=1 fresh_durable_v3_active=1 projected_return_denied=1 actual_next_entry_v4=1 duplicate_return_denied=1 fresh_v4_retained=1 exact_own_doc_commits=4 no_visitor_battle_asset_reward=true"
            );
            return;
        }

        // Original explicit action13 area0 with actual current persisted
        // Route100/Trip1 and still same real authenticated connection.
        before_due();
        println!("NATIVE_A096_RECALL_STAGE:manual-recall");
        let recalled = client.exchange(681, &explicit_return);
        before_due();
        let mut returned_panel = first_panel.clone();
        put_i32(&mut returned_panel, 0x343c + 8, 1);
        dispatch_panel(&recalled, &returned_panel);
        dispatch_ack(&recalled, &explicit_return, true);
        book["Town601"]["Version"] = json!(4);
        book["Town601"]["Roster"]["10000"] = default_hero;
        let returned = capture(&mut sql);
        check_dispatch_document(
            &repeated,
            &returned,
            &with_owned_book(base, &owner, book.clone()).unwrap(),
            1,
        );
        println!("NATIVE_A096_RECALL_STAGE:duplicate-recall-denied");
        let denied = client.exchange(681, &explicit_return);
        before_due();
        pixel_panel(&denied, None);
        dispatch_ack(&denied, &explicit_return, false);
        assert!(returned == capture(&mut sql));
        client.exit();
        assert!(returned == capture(&mut sql));

        // Genuine fresh owner and ordinary current source returned display,
        // not passive active-trip recovery or another paid operation.
        println!("NATIVE_A096_RECALL_STAGE:fresh-retained");
        let mut fresh = join();
        let selected = fresh.select();
        pixel_visibility(&selected);
        let ready = fresh.ready();
        assert!(selected.iter().chain(&ready).any(|f| key(f, 0, 23)
            && f[15] == 0
            && f.len() >= 23
            && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
            && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
            && f[22] == 1));
        let all = selected.iter().chain(&ready).cloned().collect::<Vec<_>>();
        let panels = all.iter().filter(|f| key(f, 0, 1940)).collect::<Vec<_>>();
        assert!(
            !panels.is_empty()
                && panels
                    .iter()
                    .all(|f| f[15] == 0 && f[16..] == returned_panel)
        );
        assert!(!all.iter().any(|f| f[0] == 0
            && matches!(
                opcode(f),
                1941 | 1340 | 1565 | 2055 | 2134 | 538 | 2110 | 2149 | 2163
            )));
        assert!(returned == capture(&mut sql) && day_now() == day);
        configure(&control, false);
        pixel_panel(&fresh.ready(), None);
        assert!(returned == capture(&mut sql));
        fresh.exit();
        assert!(returned == capture(&mut sql) && day_now() == day);
        game.stop();
        assert!(returned == capture(&mut sql));
        println!(
            "NATIVE_A096_MANUAL_RECALL_PASS actual_auth=2 entry_once=1 dispatch_once=1 same_route_no_fact_repeat=1 manual_recall=1 duplicate_recall_denied=1 exact_own_doc_commits=4 fresh_no_orphan=1 no_visitor_battle_asset_reward=true"
        );
    }
}
