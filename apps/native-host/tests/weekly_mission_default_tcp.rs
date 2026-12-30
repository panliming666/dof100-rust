//! A139: original N2110 default 225-byte own status on the existing ready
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
fn original_body(private: &std::path::Path, head: &str) -> Vec<u8> {
    let path = private.join("weekly-default-receipt.json");
    // This receipt is emitted only from actual source #583-shaped network
    // observations in the same isolated scoped workflow, never supplied
    // by a runtime player or imported into the native store.
    assert!(path.metadata().unwrap().len() < 4096);
    let receipt: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        receipt["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(receipt["RustCommit"], head);
    let day = dof100_native_host::journey::service_day(
        (SystemHostClock.unix_millis().unwrap() / 1000) as i64,
    )
    .unwrap();
    assert_eq!(receipt["Week"], (day - 3) / 7);
    assert_eq!(receipt["ReadyPulses"], 11);
    assert_eq!(receipt["Absent"], 7);
    assert_eq!(receipt["RevisionRepublish"], 1);
    assert_eq!(receipt["NoPlayerWrite"], true);
    assert_eq!(receipt["NoLoginTaskOrClaim"], true);
    let captures = receipt["ActualPanels"].as_array().unwrap();
    assert_eq!(captures.len(), 4);
    assert!(captures.iter().all(|value| value == &captures[0]));
    let encoded = captures[0].as_str().unwrap();
    assert_eq!(encoded.len(), 450);
    let body = encoded
        .as_bytes()
        .chunks_exact(2)
        .map(|pair| {
            let raw = std::str::from_utf8(pair).unwrap();
            u8::from_str_radix(raw, 16).unwrap()
        })
        .collect::<Vec<_>>();
    let mut expected = [0; 225];
    for (position, id) in [
        (9, 1),
        (21, 2),
        (33, 3),
        (45, 4),
        (57, 5),
        (69, 6),
        (81, 7),
        (93, 8),
    ] {
        expected[position] = id;
    }
    assert_eq!(body, expected);
    body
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

fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(profile, "每周展示证")
        .unwrap()
}
#[test]
fn actual_fixture_name_encoding() {
    let _ = fixture_name();
}
#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_weekly_mission_default_status_read_only() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A139_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a139_native_")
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
    let source = original_body(&private, &head);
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
    panel(&roster, false, &source);
    panel(&client.select(), false, &source);
    panel(&client.ready(), false, &source);
    let before = capture(&mut sql);
    // Only the naturally absent/default source weekly owner book: verify
    // it cannot be populated by this new read-only slice.
    let unchanged_default = |image: &Snapshot| {
        image.docs.iter().find(|(key,_,_)| key=="auction-mailbox")
            .is_none_or(|(_,_,raw)| {
                let doc:serde_json::Value=serde_json::from_str(raw).unwrap();
                doc.get("Festivals").and_then(|f|f.get(&owner)).and_then(|a|a.get("Weekly"))
                    .is_none_or(|book|*book==json!({"Week":-1,"LastLogin":-1,"Counts":[0,0,0,0,0,0,0,0],"Claimed":{},"ClaimNames":{},"Receipts":{},"MiangReceipts":{},"RaidReceipts":{},"LastClear":{}}))
            })
    };
    assert!(unchanged_default(&before));
    let day = dof100_native_host::journey::service_day(
        (SystemHostClock.unix_millis().unwrap() / 1000) as i64,
    )
    .unwrap();
    let mut pulse = |client: &mut Client, expected| {
        let frames = client.ready();
        panel(&frames, expected, &source);
        no_activity_visibility_change(&frames);
        assert!(
            before == capture(&mut sql),
            "physical current owner snapshot changed"
        );
    };
    pulse(&mut client, false);
    configure(&control, true);
    pulse(&mut client, true);
    pulse(&mut client, false);
    configure(&control, false);
    pulse(&mut client, false);
    configure(&control, true);
    pulse(&mut client, true);
    pulse(&mut client, false);
    configure(&control, false);
    pulse(&mut client, false);
    // Actual source same-active operator revision refresh is independent
    // from closing/reopening. The same role/week and identical body must be
    // re-emitted at the new revision, then suppressed for unchanged revision.
    configure(&control, true);
    pulse(&mut client, true);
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
    // The active C4 lifecycle is verified separately by the real task8
    // positive test in this combined feature, not an intentionally absent
    // default view. This test never activates event before a completed
    // genuine closed-ready owner selection.
    drop(client);
    game.stop();
    println!(
        "NATIVE_WEEKLY_DEFAULT_PASS actual_auth=1 ready_pulses=11 source_n2110_exact=4 n2110_absent=7 same_active_revision_republish=true no_general_n108=true no_player_write=true default_book_unchanged=true no_task8_on_already_ready_activation=true"
    );
}
