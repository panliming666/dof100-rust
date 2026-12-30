//! A027 actual original/native own account first daily gift and cross-role refusal.
//! Both generated native roles use existing normal auth/creation and real C4.
//! Source emits only actual packet witnesses; no source gift/role state is imported.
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
fn original_cases() -> (i32, Vec<Value>) {
    let raw = std::fs::read(std::env::var("A027_SOURCE_RECEIPT").unwrap()).unwrap();
    assert!(raw.len() <= 200_000);
    assert_eq!(
        format!("{:x}", Sha256::digest(&raw)),
        std::env::var("A027_SOURCE_RECEIPT_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(
        source["Scope"],
        "original-own-two-role-assault-gift-daily-receipt"
    );
    assert!(
        source["ActualSourceTcp"] == true
            && source["GeneratedOwnAccount"] == true
            && source["WholePhysicalVerified"] == true
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(
        cases
            .iter()
            .map(|c| c["Label"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [
            "closed",
            "invalid",
            "rollback",
            "first-claim",
            "first-repeat",
            "second-legacy",
            "second-native",
            "fresh-legacy",
            "reclosed"
        ]
    );
    let source_day = i32::try_from(source["ServiceDay"].as_i64().unwrap()).unwrap();
    assert!(source_day > 0);
    (source_day, cases.clone())
}
fn exact_reply(cases: &[Value], label: &str, frames: &[Vec<u8>], cmd: u16) {
    let expected = &cases.iter().find(|c| c["Label"] == label).unwrap()["Replies"];
    let actual: Vec<_> = frames
        .iter()
        .filter(|f| (f[0] == 1 && op(f) == cmd) || (f[0] == 0 && matches!(op(f), 1340 | 99 | 488)))
        .map(|f| {
            assert_eq!(f[15], 0);
            json!({"Class": f[0], "Opcode": op(f), "Body": &f[16..]})
        })
        .collect();
    assert!(
        expected == &json!(actual),
        "exact original ACK/status/mail alarm/feedback order"
    );
    assert!(!frames.iter().any(|f| f[0] == 0 && matches!(op(f), 14 | 53)));
}
fn legacy() -> Vec<u8> {
    vec![64, 1, 0, 0, 0, 0, 0, 0]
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
fn native_assault_cross_role_fixture_names_preflight() {
    let [first, second] = fixture_names();
    assert_ne!(first, second);
}

#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_assault_gift_cross_role_once() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A027_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a027_native_")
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
    let owner = env("A027_NATIVE_OWNER");
    let password = env("A027_NATIVE_PASSWORD");
    let mac = env("A027_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A027_NATIVE_PRIVATE"));
    assert!(private.is_absolute() && private.is_dir());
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
    let (source_day, cases) = original_cases();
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
    fn exit(client: &mut Client) {
        client.send(3, &[0]);
        let ack = client.frame();
        assert_eq!((ack[0], op(&ack)), (1, 3));
        assert_eq!(ack[16..], [1, 0, 0, 0, 0]);
        assert_eq!(client.stream.read(&mut [0; 1]).unwrap(), 0);
    }
    let original_day = day();
    assert_eq!(original_day, source_day, "same actual source service day");
    let selected = |client: &mut Client, slot: u16, expected: Option<u8>| {
        let mut frames = client.select(slot);
        frames.extend(client.ready());
        // Actual selected original Seria room, never a fixture position.
        assert!(frames.iter().any(|f| f[0] == 0
            && op(f) == 23
            && f[15] == 0
            && f.len() >= 23
            && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
            && f[22] == 1));
        panel(&frames, expected);
    };
    let mut first = join();
    selected(&mut first, 0, None);
    let closed = capture(&mut sql);
    exact_reply(&cases, "closed", &first.exchange(1405, &[]), 1405);
    assert!(closed == capture(&mut sql));
    configure(&control, true);
    panel(&first.ready(), Some(0));
    let baseline = capture(&mut sql);
    assert!(closed == baseline);
    exact_reply(&cases, "invalid", &first.exchange(1405, &[1]), 1405);
    assert!(baseline == capture(&mut sql));
    sql.query_drop("CREATE TRIGGER assault_cross_role_insert_fault AFTER INSERT ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated claim rollback'").unwrap();
    sql.query_drop("CREATE TRIGGER assault_cross_role_update_fault AFTER UPDATE ON cn100_documents FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated claim rollback'").unwrap();
    let denied = first.exchange(1405, &[]);
    sql.query_drop("DROP TRIGGER assault_cross_role_insert_fault")
        .unwrap();
    sql.query_drop("DROP TRIGGER assault_cross_role_update_fault")
        .unwrap();
    exact_reply(&cases, "rollback", &denied, 1405);
    assert!(baseline == capture(&mut sql));
    let before = now_s();
    exact_reply(&cases, "first-claim", &first.exchange(1405, &[]), 1405);
    let after = now_s();
    let claimed = capture(&mut sql);
    assert!(
        baseline.world == claimed.world
            && baseline.accounts == claimed.accounts
            && baseline.roles == claimed.roles
    );
    let other_docs = |s: &Snapshot| {
        s.docs
            .iter()
            .filter(|(k, _, _)| k != "auction-mailbox")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert!(other_docs(&baseline) == other_docs(&claimed));
    let durable = |s: &Snapshot| -> Option<(i64, Value)> {
        s.docs
            .iter()
            .find(|(k, _, _)| k == "auction-mailbox")
            .map(|(_, r, p)| (*r, serde_json::from_str(p).unwrap()))
    };
    let (revision, mailbox) = durable(&claimed).unwrap();
    assert_eq!(revision, durable(&baseline).map_or(0, |(r, _)| r) + 1);
    assert!(mailbox["AssaultGiftDays"] == json!({(owner.clone()):original_day}));
    let mails = mailbox["Mails"].as_array().unwrap();
    assert_eq!(mails.len(), 1);
    let m = &mails[0];
    let created = m["CreatedAt"].as_i64().unwrap();
    let expiry = m["ExpiresAt"].as_i64().unwrap();
    assert!((before..=after).contains(&created) && expiry == created + 30 * 86400);
    assert_eq!(
        m,
        &json!({"Id":1,"ToCharId":row.id,"ToAccount":owner,"Sender":"AT-SO步行者","Title":"合金战士初上阵","Body":"合金战士初上阵活动奖励已送达， 请注意查收。","Gold":0,"Cera":0,"Items":[{"RawItem":null,"Transfer":null,"ItemId":490024725,"Count":1,"Claimed":false}],"CreatedAt":created,"ExpiresAt":expiry,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false})
    );
    let mut doc = mailbox.clone();
    doc["NextId"] = json!(1);
    doc["Mails"] = json!([]);
    doc["AssaultGiftDays"] = json!({});
    let original_default = json!({"NextId":1,"Listings":[],"Bids":[],"History":[],"Mails":[],"GmDeliveries":{},"StoryCardDeliveries":[],"DevilHelperDeliveries":{},"Level100Deliveries":[],"BladeSongDeliveries":{},"AssaultGiftDays":{},"Festivals":{},"BotGoldPool":5000000000i64,"BotDailySpent":0,"BotDailyDate":"","BotListedCount":0,"BotBoughtCount":0});
    assert!(doc == durable(&baseline).map_or(original_default, |(_, d)| d));
    assert_eq!(mailbox["NextId"], 2);
    exact_reply(&cases, "first-repeat", &first.exchange(1405, &[]), 1405);
    assert!(claimed == capture(&mut sql));
    exit(&mut first);
    drop(first);
    let mut other = join();
    selected(&mut other, 1, Some(1));
    assert_eq!(day(), original_day);
    let other_baseline = capture(&mut sql);
    assert!(durable(&other_baseline) == durable(&claimed));
    exact_reply(
        &cases,
        "second-legacy",
        &other.exchange(680, &legacy()),
        680,
    );
    assert!(other_baseline == capture(&mut sql));
    exact_reply(&cases, "second-native", &other.exchange(1405, &[]), 1405);
    assert!(other_baseline == capture(&mut sql));
    exit(&mut other);
    drop(other);
    let mut fresh = join();
    selected(&mut fresh, 0, Some(1));
    let fresh_baseline = capture(&mut sql);
    assert!(durable(&fresh_baseline) == durable(&claimed));
    exact_reply(&cases, "fresh-legacy", &fresh.exchange(680, &legacy()), 680);
    assert!(fresh_baseline == capture(&mut sql));
    configure(&control, false);
    panel(&fresh.ready(), None);
    assert!(fresh_baseline == capture(&mut sql));
    exact_reply(&cases, "reclosed", &fresh.exchange(1405, &[]), 1405);
    assert!(fresh_baseline == capture(&mut sql));
    assert_eq!(day(), original_day);
    exit(&mut fresh);
    drop(fresh);
    game.stop();
    println!(
        "NATIVE_ASSAULT_CROSS_ROLE_PASS actual_auth=3 own_roles=2 source_exact_cases=9 own_mail=1 account_receipt=1 rollback=1 no_attachment_claim_potion_wallet_bag=true"
    );
}
