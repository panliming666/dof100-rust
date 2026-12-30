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

fn compare(receipt: &Receipt, day: i32, commit: &str) {
    assert_eq!(receipt.schema, 1);
    assert_eq!(receipt.source_commit, SOURCE);
    assert_eq!(receipt.rust_commit, commit);
    assert_eq!(receipt.day, day);
    assert!(day > 0);
    assert_eq!(receipt.entries.len(), 2);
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
        if i == 1 {
            assert_eq!(
                step.before_document_revision,
                receipt.entries[0].after_document_revision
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
    compare(&receipt, day, &commit);
    println!(
        "NATIVE_PIXEL_ENTRY_SOURCE_RECEIPT_PASS prior=1 entries=2 source_fact_once=1 retained=1 exact_default_no_import=1"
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
    compare(&receipt, day, &commit);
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
