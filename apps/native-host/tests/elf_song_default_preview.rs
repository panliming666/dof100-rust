//! A115: future exact current-owner already-ready closed baseline.
//! Test-only candidate; requires real native default display integration and same-run source receipt.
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
#[path = "elf_song_default_source_receipt.rs"]
mod original_receipt;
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
            .any(|f| f[0] == 0 && matches!(op(f), 1340 | 1565 | 2055 | 2134 | 538 | 2110 | 2163))
    );
    let status: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 2149)
        .collect();
    assert_eq!(status.len(), usize::from(visible));
    if visible {
        assert_eq!(status[0][15], 0);
        assert_eq!(status[0][16..].len(), 981);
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
            entry.enabled = enabled && entry.id == 4180;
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
    assert_eq!(next.enabled(4180), enabled);
    assert!(
        next.events
            .iter()
            .all(|e| e.enabled == (enabled && e.id == 4180))
    );
    assert!(next.events.iter().any(|e| e.id == 2403 && !e.enabled));
    let song = next.events.iter().find(|e| e.id == 4180).unwrap();
    assert!(song.start_utc.is_none() && song.end_utc.is_none());
}

fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    use dof100_domain::native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    };
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let text = "战歌新见证";
    let name = NativeEncodedRoleName::from_decoded(profile, text).unwrap();
    assert_eq!(text.chars().count(), 5);
    assert_eq!(name.raw().len(), 10);
    assert_eq!(name.decoded(), text);
    name
}

#[test]
fn native_elf_song_fixture_name_preflight() {
    let _ = fixture_name();
}

#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_elf_song_default_read_only() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A115_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a115_native_")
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
    let owner = env("A115_NATIVE_OWNER");
    let password = env("A115_NATIVE_PASSWORD");
    let mac = env("A115_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A115_NATIVE_PRIVATE"));
    let root = PathBuf::from(env("RUNNER_TEMP"));
    assert!(
        root.is_absolute()
            && private.is_absolute()
            && private.parent() == Some(root.as_path())
            && private.canonicalize().unwrap() == private
            && fs::symlink_metadata(&root).unwrap().file_type().is_dir()
    );
    let suffix = private
        .file_name()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("elf-song-native-"))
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
    let source_digest = original_receipt::original_default_digest(
        &PathBuf::from(env("A115_SOURCE_PRIVATE")),
        &env("RUST_COMMIT"),
        day,
    );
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
    let selected = client.select();
    panel(&selected, false, &source_digest);
    let ready = client.ready();
    panel(&ready, false, &source_digest);
    assert!(selected.iter().chain(ready.iter()).any(|f| f[0] == 0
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
            && physical
                .state()
                .unwrap()
                .get("grow_type")
                .and_then(serde_json::Value::as_u64)
                == Some(1)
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
                ["Song", "Defense", "LeafDay03", "LeafThrough03"]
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
    assert_eq!(
        day,
        dof100_native_host::journey::service_day(
            (SystemHostClock.unix_millis().unwrap() / 1000) as i64,
        )
        .unwrap(),
        "actual same service day"
    );
    assert!(unchanged_default(&capture(&mut sql)));
    // An initial successful C4 while the source event is active is not
    // the default read-only baseline, even if closed before first C1715.
    configure(&control, true);
    panel(&client.exchange(7, &[]), false, &source_digest);
    panel(&client.select(), false, &source_digest);
    configure(&control, false);
    let invalid = client.exchange(4, &[255, 255]);
    assert!(
        invalid
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16..] == [0, 20, 0])
    );
    panel(&invalid, false, &source_digest);
    panel(&client.ready(), false, &source_digest);
    let ready_before = capture(&mut sql);
    configure(&control, true);
    panel(&client.ready(), false, &source_digest);
    panel(&client.ready(), false, &source_digest);
    assert!(
        ready_before == capture(&mut sql),
        "unsupported selection wrote player state"
    );
    assert!(unchanged_default(&capture(&mut sql)));
    configure(&control, false);
    panel(&client.ready(), false, &source_digest);
    // A genuinely new closed C4 + ready may establish the narrow baseline;
    // the old blocked selection or its failed request never does.
    panel(&client.exchange(7, &[]), false, &source_digest);
    panel(&client.select(), false, &source_digest);
    panel(&client.ready(), false, &source_digest);
    let reset_before = capture(&mut sql);
    configure(&control, true);
    let frames = client.ready();
    panel(&frames, true, &source_digest);
    no_activity_visibility_change(&frames);
    assert!(reset_before == capture(&mut sql));
    configure(&control, false);
    panel(&client.ready(), false, &source_digest);
    assert!(reset_before == capture(&mut sql));
    drop(client);
    game.stop();
    println!(
        "NATIVE_A115_DEFAULT_PASS actual_auth=1 default981=2 ready_pulses=7 source_digest_exact=true initial_active_close_before_ready_absent=true invalid_c4_absent=true fresh_closed_reset_exact=1 no_general_n108=true no_player_write=true no_entry_run_research_reward=true"
    );
}
