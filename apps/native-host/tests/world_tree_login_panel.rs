//! A122: future exact current-owner default and first durable same-day login.
//! Test-only candidate; requires real native default+login integration and same-run source receipts.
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
#[path = "world_tree_login_source_receipt.rs"]
mod login_receipt;
#[path = "world_tree_default_source_receipt.rs"]
mod original_receipt;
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
fn panel(frames: &[Vec<u8>], visible: bool, source_digest: &str) {
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 1340 | 1565 | 2055 | 2134 | 538 | 2110 | 2149))
    );
    let status: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 2163)
        .collect();
    assert_eq!(status.len(), usize::from(visible));
    if visible {
        assert_eq!(status[0][15], 0);
        assert_eq!(status[0][16..].len(), 238);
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
            entry.enabled = enabled && entry.id == 4182;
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
    assert_eq!(next.enabled(4182), enabled);
    assert!(next.events.iter().all(|e| !e.enabled || e.id == 4182));
}

fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let text = "世界树见证";
    let name =
        dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(profile, text)
            .unwrap();
    assert_eq!(text.chars().count(), 5);
    assert_eq!(name.raw().len(), 10);
    assert_eq!(name.decoded(), text);
    name
}
#[test]
fn actual_fixture_name_encoding() {
    let _ = fixture_name();
}
#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_world_tree_default_and_login() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A122_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a122_native_")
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
    let owner = env("A122_NATIVE_OWNER");
    let password = env("A122_NATIVE_PASSWORD");
    let mac = env("A122_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A122_NATIVE_PRIVATE"));
    assert!(private.is_absolute() && private.is_dir());
    let day = dof100_native_host::journey::service_day(
        (SystemHostClock.unix_millis().unwrap() / 1000) as i64,
    )
    .unwrap();
    assert_eq!(
        std::env::var("SOURCE_COMMIT").unwrap(),
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let source_digest =
        original_receipt::original_default_digest(&private, &env("RUST_COMMIT"), day);
    let login_private = PathBuf::from(env("A122_LOGIN_NATIVE_PRIVATE"));
    let positive_digest =
        login_receipt::original_login_digest(&login_private, &env("RUST_COMMIT"), day);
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
    let join = || {
        assert_eq!(
            auth.login(
                &serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac}))
                    .unwrap(),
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
        client
    };
    let mut client = join();
    panel(&client.select(), false, &source_digest);
    panel(&client.ready(), false, &source_digest);
    let before = capture(&mut sql);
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
                ["Tree", "FoundSets", "Forest", "ActiveRing"]
                    .iter()
                    .all(|key| {
                        account
                            .get(*key)
                            .is_none_or(|value| default.get(*key) == Some(value))
                    })
            })
    };
    assert!(unchanged_default(&before));
    let mut pulse = |client: &mut Client, expected| {
        let frames = client.ready();
        panel(&frames, expected, &source_digest);
        no_activity_visibility_change(&frames);
        assert!(
            before == capture(&mut sql),
            "physical current owner snapshot changed"
        );
    };
    configure(&control, true);
    pulse(&mut client, true);
    pulse(&mut client, false);
    configure(&control, false);
    pulse(&mut client, false);
    assert_eq!(
        day,
        dof100_native_host::journey::service_day(
            (SystemHostClock.unix_millis().unwrap() / 1000) as i64,
        )
        .unwrap(),
        "actual same service day"
    );
    assert!(unchanged_default(&capture(&mut sql)));

    fn exit(client: &mut Client) {
        client.send(3, &[0]);
        let ack = client.frame();
        assert_eq!((ack[0], op(&ack)), (1, 3));
        assert_eq!(ack[16..], [1, 0, 0, 0, 0]);
        assert_eq!(client.stream.read(&mut [0; 1]).unwrap(), 0);
    }
    exit(&mut client);
    let baseline = capture(&mut sql);
    assert!(baseline == before);
    let globals: Value = serde_json::from_str(&baseline.world.1).unwrap();
    assert_eq!(globals["AdventureAccounts"][&owner]["LoginDay"], day);
    assert!(
        globals["AdventureAccounts"][&owner]["LoginDays"]
            .as_i64()
            .unwrap()
            >= 1
    );
    // Real closed prior ordinary login establishes independent Adventure
    // day. Source-positive receipt is separate generated C# schema; no
    // source data, asset, clock or actor is imported into native.
    let old = baseline
        .docs
        .iter()
        .find(|(key, _, _)| key == "auction-mailbox");
    let mut expected: Value = old.map_or_else(
        || json!({"NextId":1,"Listings":[],"Bids":[],"History":[],"Mails":[],"GmDeliveries":{},
            "StoryCardDeliveries":[],"DevilHelperDeliveries":{},"Level100Deliveries":[],
            "BladeSongDeliveries":{},"AssaultGiftDays":{},"Festivals":{},"BotGoldPool":5000000000i64,
            "BotDailySpent":0,"BotDailyDate":"","BotListedCount":0,"BotBoughtCount":0}),
        |(_, _, raw)| serde_json::from_str(raw).unwrap(),
    );
    assert_eq!(expected["Festivals"], json!({}));
    let mut expected_festival = default.clone();
    expected_festival["Tree"]["Day"] = json!(day);
    expected_festival["Tree"]["Week"] = json!((day - 3) / 7);
    expected_festival["Tree"]["LastLogin"] = json!(day);
    expected_festival["Tree"]["LoginAll"] = json!(1);
    expected_festival["Tree"]["LoginWeek"] = json!(1);
    expected["Festivals"][&owner] = expected_festival;
    configure(&control, true);
    assert!(baseline == capture(&mut sql));

    // Definite native SQL fault in isolated disposable schema only. Source
    // #604 did not exercise a fault; this asserts no false positive
    // receipt or durable write, not exact source rollback frame parity.
    sql.query_drop("CREATE TRIGGER a122_login_insert_fault BEFORE INSERT ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated tree rollback'; END IF; END").unwrap();
    sql.query_drop("CREATE TRIGGER a122_login_update_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated tree rollback'; END IF; END").unwrap();
    let mut fault = join();
    let failed_entry = fault.select();
    let failed_ready = fault.ready();
    fn no_positive(frames: &[Vec<u8>], default_digest: &str) {
        let status: Vec<_> = frames
            .iter()
            .filter(|f| f[0] == 0 && op(f) == 2163)
            .collect();
        assert!(status.len() <= 1);
        panel(frames, !status.is_empty(), default_digest);
    }
    no_positive(&failed_entry, &source_digest);
    no_positive(&failed_ready, &source_digest);
    sql.query_drop("DROP TRIGGER a122_login_insert_fault")
        .unwrap();
    sql.query_drop("DROP TRIGGER a122_login_update_fault")
        .unwrap();
    assert!(baseline == capture(&mut sql));
    exit(&mut fault);
    assert!(baseline == capture(&mut sql));

    let committed = |sql: &mut Conn| {
        let image = capture(sql);
        assert!(
            image.world == baseline.world
                && image.accounts == baseline.accounts
                && image.roles == baseline.roles
        );
        let doc = image
            .docs
            .iter()
            .find(|(key, _, _)| key == "auction-mailbox")
            .unwrap();
        assert_eq!(doc.1, old.map_or(1, |(_, rev, _)| rev + 1));
        assert_eq!(serde_json::from_str::<Value>(&doc.2).unwrap(), expected);
        assert_eq!(
            image
                .docs
                .iter()
                .filter(|(key, _, _)| key != "auction-mailbox")
                .collect::<Vec<_>>(),
            baseline
                .docs
                .iter()
                .filter(|(key, _, _)| key != "auction-mailbox")
                .collect::<Vec<_>>(),
        );
        image
    };
    let mut active = join();
    panel(&active.select(), true, &positive_digest);
    let first = committed(&mut sql);
    panel(&active.ready(), false, &positive_digest);
    assert!(first == capture(&mut sql));
    panel(&active.ready(), false, &positive_digest);
    assert!(first == capture(&mut sql));
    panel(&active.exchange(7, &[]), false, &positive_digest);
    panel(&active.select(), true, &positive_digest);
    panel(&active.ready(), false, &positive_digest);
    assert!(first == capture(&mut sql));
    configure(&control, false);
    panel(&active.ready(), false, &positive_digest);
    configure(&control, true);
    let frames = active.ready();
    panel(&frames, true, &positive_digest);
    no_activity_visibility_change(&frames);
    panel(&active.ready(), false, &positive_digest);
    assert!(first == capture(&mut sql));
    exit(&mut active);
    assert!(first == capture(&mut sql));
    let mut fresh = join();
    panel(&fresh.select(), true, &positive_digest);
    panel(&fresh.ready(), false, &positive_digest);
    configure(&control, false);
    panel(&fresh.ready(), false, &positive_digest);
    exit(&mut fresh);
    assert!(first == capture(&mut sql));
    assert_eq!(
        day,
        dof100_native_host::journey::service_day(
            (SystemHostClock.unix_millis().unwrap() / 1000) as i64,
        )
        .unwrap()
    );
    game.stop();
    println!(
        "NATIVE_A122_LOGIN_PASS original_default_exact=1 original_positive_exact=4 native_one_document_delta=1 isolated_definite_rollback=1 no_false_positive=true same_day_repeat_reselect_relogin_zero=true no_claim_reward_battle=true"
    );
}
