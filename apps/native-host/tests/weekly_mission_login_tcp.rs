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
        self.stream.read_exact(&mut head).unwrap_or_else(|e| {
            println!("NATIVE_WEEKLY_LOGIN_IO:header:{:?}", e.kind());
            panic!("native isolated header read failed")
        });
        let len = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&len));
        let mut f = vec![0; len];
        f[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut f[16..]).unwrap_or_else(|e| {
            println!("NATIVE_WEEKLY_LOGIN_IO:body:{:?}", e.kind());
            panic!("native isolated body read failed")
        });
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
fn panel(frames: &[Vec<u8>], visible: bool, original: &[u8]) {
    // This read-only isolated scope cannot also publish other activity panels.
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 1340 | 1565))
    );
    let status: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 2110)
        .collect();
    assert_eq!(status.len(), usize::from(visible));
    if visible {
        assert_eq!(status[0][15], 0);
        assert_eq!(&status[0][16..], original);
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
            entry.enabled = enabled && entry.id == 2615;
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
    assert_eq!(next.enabled(2615), enabled);
    assert!(next.events.iter().all(|e| !e.enabled || e.id == 2615));
}

#[path = "weekly_mission_login_receipt.rs"]
mod receipt;

fn login_client(
    auth: &AuthService<NativeMysqlStore>,
    address: SocketAddr,
    owner: &str,
    password: &str,
    mac: &str,
) -> Client {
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
    client
}
fn logout(mut client: Client) {
    client.send(3, &[0]);
    for _ in 0..64 {
        let f = client.frame();
        if f[0] == 1 && op(&f) == 3 {
            assert_eq!(f[16], 1);
            let mut b = [0u8];
            assert_eq!(client.stream.read(&mut b).unwrap(), 0);
            return;
        }
    }
    panic!("actual logout acknowledgment missing");
}

fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(profile, "每周登录证")
        .unwrap()
}
#[test]
fn actual_fixture_name_encoding() {
    let _ = fixture_name();
}
#[test]
#[ignore = "generated isolated SQL and actual own native TCP only"]
fn actual_native_own_weekly_login_task8_transaction() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A139_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a139_login_native_")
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
    let owner = env("A139_NATIVE_OWNER");
    let password = env("A139_NATIVE_PASSWORD");
    let mac = env("A139_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A139_NATIVE_PRIVATE"));
    assert!(private.is_absolute() && private.is_dir());
    let head = env("RUST_COMMIT");
    assert!(generated_hex(&head, 40));
    assert_eq!(
        env("SOURCE_COMMIT"),
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    let day = dof100_native_host::journey::service_day(
        (SystemHostClock.unix_millis().unwrap() / 1000) as i64,
    )
    .unwrap();
    println!("NATIVE_WEEKLY_LOGIN_STAGE:receipt");
    let source = receipt::original_login_panel(&private, &head, day);
    let mut zero = source.clone();
    zero[97] = 0;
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

    println!("NATIVE_WEEKLY_LOGIN_STAGE:closed-auth");
    let mut first = login_client(&auth, address, &owner, &password, &mac);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:closed-select");
    panel(&first.select(), false, &zero);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:closed-ready");
    panel(&first.ready(), false, &zero);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:closed-exit");
    logout(first);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:baseline");
    let before = capture(&mut sql);
    configure(&control, true);
    // Disposable test schema only: actual first source-equivalent document
    // write failure, no changed state or invented success panel.
    sql.query_drop("CREATE TRIGGER weekly_login_insert_fault BEFORE INSERT ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='weekly fixture'; END IF; END").unwrap();
    sql.query_drop("CREATE TRIGGER weekly_login_update_fault BEFORE UPDATE ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='weekly fixture'; END IF; END").unwrap();
    println!("NATIVE_WEEKLY_LOGIN_STAGE:rollback-auth");
    let mut fault = login_client(&auth, address, &owner, &password, &mac);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:rollback-select");
    panel(&fault.select(), true, &zero);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:rollback-ready");
    panel(&fault.ready(), false, &zero);
    assert!(
        capture(&mut sql) == before,
        "weekly rollback changed durable state"
    );
    println!("NATIVE_WEEKLY_LOGIN_STAGE:rollback-exit");
    logout(fault);
    sql.query_drop("DROP TRIGGER weekly_login_insert_fault")
        .unwrap();
    sql.query_drop("DROP TRIGGER weekly_login_update_fault")
        .unwrap();
    println!("NATIVE_WEEKLY_LOGIN_STAGE:first-auth");
    let mut current = login_client(&auth, address, &owner, &password, &mac);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:first-select");
    panel(&current.select(), true, &source);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:first-physical");
    let after = capture(&mut sql);
    assert!(
        after.world == before.world
            && after.accounts == before.accounts
            && after.roles == before.roles
    );
    let old = before.docs.iter().find(|(k, _, _)| k == "auction-mailbox");
    let new = after
        .docs
        .iter()
        .find(|(k, _, _)| k == "auction-mailbox")
        .unwrap();
    assert_eq!(new.1, old.map_or(0, |d| d.1) + 1);
    let unrelated = |state: &Snapshot| {
        state
            .docs
            .iter()
            .filter(|(k, _, _)| k != "auction-mailbox")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert!(unrelated(&before) == unrelated(&after));
    let doc: serde_json::Value = serde_json::from_str(&new.2).unwrap();
    let book = &doc["Festivals"][&owner]["Weekly"];
    assert_eq!(
        book,
        &json!({"Week":(day-3)/7,"LastLogin":day,"Counts":[0,0,0,0,0,0,0,1],"Claimed":{},"ClaimNames":{},"Receipts":{},"MiangReceipts":{},"RaidReceipts":{},"LastClear":{}})
    );
    let mut comparison = doc.clone();
    comparison["Festivals"][&owner]["Weekly"] = json!({"Week":-1,"LastLogin":-1,"Counts":[0,0,0,0,0,0,0,0],"Claimed":{},"ClaimNames":{},"Receipts":{},"MiangReceipts":{},"RaidReceipts":{},"LastClear":{}});
    if let Some(old) = old {
        let old_doc: serde_json::Value = serde_json::from_str(&old.2).unwrap();
        if old_doc["Festivals"].get(&owner).is_none() {
            comparison["Festivals"]
                .as_object_mut()
                .unwrap()
                .remove(&owner);
        }
        assert_eq!(comparison, old_doc);
    } else {
        let pinned: serde_json::Value = serde_json::from_str(include_str!(
            "../resources/native-entry/journey-catalog.json"
        ))
        .unwrap();
        assert_eq!(comparison["Festivals"][&owner], pinned["Festival"]);
        comparison["Festivals"]
            .as_object_mut()
            .unwrap()
            .remove(&owner);
        assert_eq!(comparison, pinned["Auction"]);
    }
    // Active C4 really earned task8 before ready. A revision change can't
    // erase the durable fact or synthesize another.
    println!("NATIVE_WEEKLY_LOGIN_STAGE:close-before-ready");
    configure(&control, false);
    panel(&current.ready(), false, &source);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:reopen-earned");
    configure(&control, true);
    panel(&current.ready(), true, &source);
    panel(&current.ready(), false, &source);
    assert!(capture(&mut sql) == after);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:invalid-select");
    let denied = current.exchange(4, &[255, 255]);
    assert!(
        denied
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16..] == [0, 20, 0])
    );
    panel(&denied, false, &source);
    panel(&current.ready(), false, &source);
    assert!(capture(&mut sql) == after);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:same-day-roster");
    let deselected = current.exchange(7, &[]);
    assert!(
        deselected
            .iter()
            .any(|f| f[0] == 1 && op(f) == 7 && f[16] == 1)
    );
    println!("NATIVE_WEEKLY_LOGIN_STAGE:same-day-select");
    panel(&current.select(), true, &source);
    panel(&current.ready(), false, &source);
    assert!(capture(&mut sql) == after);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:same-day-exit");
    logout(current);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:fresh-auth");
    let mut fresh = login_client(&auth, address, &owner, &password, &mac);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:fresh-select");
    panel(&fresh.select(), true, &source);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:fresh-ready");
    panel(&fresh.ready(), false, &source);
    assert!(capture(&mut sql) == after);
    println!("NATIVE_WEEKLY_LOGIN_STAGE:fresh-exit");
    logout(fresh);
    game.stop();
    assert_eq!(
        day,
        dof100_native_host::journey::service_day(
            (SystemHostClock.unix_millis().unwrap() / 1000) as i64
        )
        .unwrap()
    );
    println!(
        "NATIVE_WEEKLY_LOGIN_PASS actual_auth=4 rollback_zero=1 first_task8=1 close_before_ready_earned=1 reopened_count1=1 same_day_reselect_zero=1 fresh_relogin_zero=1 no_other_writes=true"
    );
}
