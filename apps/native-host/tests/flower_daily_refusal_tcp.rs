//! A057 future actual current own unqualified Flower daily refusal.
//! Fixed fd72 original #680 passed four literal C681 requests; independent
//! generated native owner via actual A055 closed-ready prior. Test only;
//! no source state import, qualifying fact, claim, reward or runtime grant.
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
    fs,
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    os::unix::fs::PermissionsExt,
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
    fn exit(&mut self) {
        self.send(3, &[0]);
        let ack = self.frame();
        assert!(ack[0] == 1 && op(&ack) == 3 && ack[16..] == [1, 0, 0, 0, 0]);
        let mut one = [0u8; 1];
        assert_eq!(self.stream.read(&mut one).unwrap(), 0);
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
            .any(|f| f[0] == 0 && matches!(op(f), 1340 | 1565 | 2055 | 2134 | 538 | 2110 | 2163))
    );
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 1 && matches!(op(f), 681 | 1288))
    );
    let status: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 1198)
        .collect();
    assert_eq!(status.len(), usize::from(visible));
    if visible {
        assert_eq!(status[0][15], 0);
        let mut expected = [0u8; 37];
        expected[..4].copy_from_slice(&2370_i32.to_le_bytes());
        assert_eq!(status[0][16..], expected);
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
fn assert_daily_refusal(frames: &[Vec<u8>], active: bool) {
    // Fixed original #680 C# CodePage54936 expected literal bytes,
    // independently encoded; not the same runtime texture/feedback codec.
    let text: &[u8] = if active {
        &[
            200, 252, 192, 246, 209, 199, 181, 196, 185, 229, 192, 246, 187, 168, 192, 186, 32,
            161, 164, 32, 199, 235, 211, 195, 32, 49, 55, 32, 188, 182, 210, 212, 201, 207, 181,
            196, 189, 199, 201, 171, 205, 168, 185, 216, 205, 198, 188, 246, 181, 216, 207, 194,
            179, 199, 161, 163,
        ]
    } else {
        &[
            200, 252, 192, 246, 209, 199, 181, 196, 185, 229, 192, 246, 187, 168, 192, 186, 32,
            161, 164, 32, 187, 238, 182, 175, 206, 180, 191, 170, 198, 244, 161, 163,
        ]
    };
    let feedback = |mode| {
        let mut body = vec![mode];
        body.extend((text.len() as u32).to_le_bytes());
        body.extend(text);
        body
    };
    let mut ack = [0u8; 47];
    ack[1..3].copy_from_slice(&19u16.to_le_bytes());
    ack[3..7].copy_from_slice(&2370u32.to_le_bytes());
    let replies: Vec<_> = frames
        .iter()
        .filter(|f| (f[0] == 1 && op(f) == 681) || (f[0] == 0 && matches!(op(f), 488 | 1198)))
        .collect();
    let offset = usize::from(active);
    assert_eq!(replies.len(), offset + 3);
    assert!(replies.iter().all(|f| f[15] == 0));
    if active {
        let mut expected = [0u8; 37];
        expected[..4].copy_from_slice(&2370u32.to_le_bytes());
        assert_eq!((replies[0][0], op(replies[0])), (0, 1198));
        assert_eq!(&replies[0][16..], &expected);
    }
    for (index, mode) in [2u8, 3].into_iter().enumerate() {
        let frame = replies[offset + index];
        assert_eq!((frame[0], op(frame)), (0, 488));
        assert!(
            frame[16..] == feedback(mode),
            "fixed source private refusal body"
        );
    }
    assert_eq!((replies[offset + 2][0], op(replies[offset + 2])), (1, 681));
    assert!(replies[offset + 2][16..] == ack, "fixed source Fail19 ACK");
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 13 | 14 | 53 | 99 | 108))
    );
}

fn same_day(day: i32) {
    assert_eq!(
        day,
        dof100_native_host::journey::service_day(
            (SystemHostClock.unix_millis().unwrap() / 1000) as i64,
        )
        .unwrap()
    );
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
            entry.enabled = enabled && entry.id == 2370;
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
    assert_eq!(next.enabled(2370), enabled);
    assert!(
        next.events
            .iter()
            .all(|e| e.enabled == (enabled && e.id == 2370))
    );
    assert!(next.events.iter().any(|e| e.id == 2403 && !e.enabled));
    let flower = next.events.iter().find(|e| e.id == 2370).unwrap();
    assert!(flower.start_utc.is_none() && flower.end_utc.is_none());
}

fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    use dof100_domain::native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    };
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let text = "花篮日常证";
    let name = NativeEncodedRoleName::from_decoded(profile, text).unwrap();
    assert_eq!(text.chars().count(), 5);
    assert_eq!(name.raw().len(), 10);
    assert_eq!(name.decoded(), text);
    name
}

#[test]
fn native_flower_daily_fixture_name_preflight() {
    let _ = fixture_name();
}

#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_flower_daily_refusal() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A057_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a057_native_")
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
    let owner = env("A057_NATIVE_OWNER");
    let password = env("A057_NATIVE_PASSWORD");
    let mac = env("A057_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A057_NATIVE_PRIVATE"));
    let root = PathBuf::from(env("RUNNER_TEMP"));
    assert!(
        root.is_absolute()
            && private.is_absolute()
            && private.parent() == Some(root.as_path())
            && root.canonicalize().unwrap() == root
            && private.canonicalize().unwrap() == private
            && fs::symlink_metadata(&root).unwrap().file_type().is_dir()
    );
    let suffix = private
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("flower-daily-native-"))
        .unwrap();
    assert!(suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric()));
    let meta = fs::symlink_metadata(&private).unwrap();
    assert!(meta.file_type().is_dir() && meta.permissions().mode() & 0o777 == 0o700);
    let day = dof100_native_host::journey::service_day(
        (SystemHostClock.unix_millis().unwrap() / 1000) as i64,
    )
    .unwrap();
    assert_eq!(
        std::env::var("SOURCE_COMMIT").unwrap(),
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(
        env("A057_SOURCE_HEAD"),
        "f54b229e140ced3f7e4374e3925c374b3ba83219"
    );
    assert_eq!(env("A057_SOURCE_RUN"), "52757368769");
    assert_eq!(env("A057_SOURCE_JOB"), "163289108694");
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
        panel(&roster, false);
        client
    };
    let mut client = join();
    let selected = client.select();
    panel(&selected, false);
    let ready = client.ready();
    panel(&ready, false);
    assert!(selected.iter().chain(ready.iter()).any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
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
            && physical
                .state()
                .unwrap()
                .get("grow_type")
                .and_then(serde_json::Value::as_u64)
                == Some(1)
    );
    // Missing or exact default source owner only, with no unclaimed mail.
    let unchanged_default = |image: &Snapshot| {
        image
            .docs
            .iter()
            .find(|(key, _, _)| key == "auction-mailbox")
            .is_none_or(|(_, _, raw)| {
                let doc: serde_json::Value = serde_json::from_str(raw).unwrap();
                if doc.get("Mails") != Some(&json!([])) {
                    return false;
                }
                let Some(festivals) = doc.get("Festivals").and_then(serde_json::Value::as_object)
                else {
                    return false;
                };
                if festivals.len() > 1 {
                    return false;
                }
                let Some(account) = festivals.get(&owner) else {
                    return festivals.is_empty();
                };
                let Some(account) = account.as_object() else {
                    return false;
                };
                let default = json!({
                    "FlowerCount": 0, "FlowerDay": -1,
                    "Flower03": {
                        "Day": -1, "Proper": 0, "Character": 0, "Entry": 0,
                        "Paid": -1, "LastStart": 0, "DailyRecipient": 0,
                        "BouquetRecipients": null
                    }
                });
                ["FlowerCount", "FlowerDay", "Flower03"].iter().all(|key| {
                    account
                        .get(*key)
                        .is_none_or(|value| default.get(*key) == Some(value))
                })
            })
    };
    assert!(unchanged_default(&before));
    let refuse = |client: &mut Client, sql: &mut Conn, baseline: &Snapshot, active| {
        same_day(day);
        assert!(unchanged_default(baseline));
        assert!(capture(sql) == *baseline);
        let frames = client.exchange(681, &2370u32.to_le_bytes());
        assert_daily_refusal(&frames, active);
        assert!(
            capture(sql) == *baseline,
            "whole physical refusal must not write"
        );
        same_day(day);
    };
    refuse(&mut client, &mut sql, &before, false);
    configure(&control, true);
    let ready = client.ready();
    panel(&ready, true);
    no_activity_visibility_change(&ready);
    assert!(before == capture(&mut sql));
    refuse(&mut client, &mut sql, &before, true);
    refuse(&mut client, &mut sql, &before, true);
    configure(&control, false);
    let ready = client.ready();
    panel(&ready, false);
    no_activity_visibility_change(&ready);
    assert!(before == capture(&mut sql));
    client.exit();
    assert!(before == capture(&mut sql));

    let mut fresh = join();
    let selected = fresh.select();
    panel(&selected, false);
    let ready = fresh.ready();
    panel(&ready, false);
    assert!(selected.iter().chain(ready.iter()).any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
    let fresh_before = capture(&mut sql);
    assert!(fresh_before.accounts.len() == 1 && fresh_before.roles.len() == 1);
    let physical: dof100_native_host::store::CharacterRecord =
        serde_json::from_str(&fresh_before.roles[0]).unwrap();
    assert!(
        physical.id == row.id
            && physical.account_id == owner
            && physical.slot == 0
            && physical.level == 1
            && physical.job == 2
            && physical
                .state()
                .unwrap()
                .get("grow_type")
                .and_then(serde_json::Value::as_u64)
                == Some(1)
    );
    refuse(&mut fresh, &mut sql, &fresh_before, false);
    fresh.exit();
    assert!(fresh_before == capture(&mut sql));
    game.stop();
    assert!(fresh_before == capture(&mut sql));
    same_day(day);
    println!(
        "NATIVE_A057_FLOWER_DAILY_REFUSAL_PASS source_prior_run=52757368769 actual_auth=2 actual_C681=4 closed=2 unqualified=2 no_daily_fact=true no_claim_flower_mail_reward=true no_player_write=true"
    );
}
