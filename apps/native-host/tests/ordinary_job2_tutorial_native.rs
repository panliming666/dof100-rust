//! Ordinary job2/grow1 natural tutorial only, source #737 verified.
//! Genuine isolated current owner, no seeded level, assets or task facts.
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
    fn select(&mut self) -> Vec<Vec<u8>> {
        let frames = self.exchange(4, &[0, 0]);
        assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
        frames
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
fn native_ordinary_job2_tutorial_name_preflight() {
    let _ = fixture_name();
}

#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_ordinary_job2_natural_tutorial() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("JOB2_TUTORIAL_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_job2_tutorial_native_")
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
    let owner = env("JOB2_TUTORIAL_NATIVE_OWNER");
    let password = env("JOB2_TUTORIAL_NATIVE_PASSWORD");
    let mac = env("JOB2_TUTORIAL_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("JOB2_TUTORIAL_NATIVE_PRIVATE"));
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
        .and_then(|s| s.strip_prefix("job2-tutorial-native-"))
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
        env("JOB2_TUTORIAL_SOURCE_ACTUAL_HEAD"),
        "f05f5cf25c6d6042e12330388f1461f5fc5df629"
    );
    assert_eq!(env("JOB2_TUTORIAL_SOURCE_ACTUAL_RUN"), "52882392907");
    assert_eq!(env("JOB2_TUTORIAL_SOURCE_ACTUAL_JOB"), "163714047370");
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
    client.select();
    assert_job2_natural(&mut client, &mut sql, &owner, row.id);
    drop(client);
    game.stop();
    assert_eq!(
        dof100_native_host::journey::service_day(
            (SystemHostClock.unix_millis().unwrap() / 1000) as i64
        )
        .unwrap(),
        day
    );
    let final_row = own_job2(&capture(&mut sql), &owner, row.id);
    assert_eq!(final_row.level, 2);
    assert_eq!(final_row.state().unwrap()["exp"], 1000);
    println!(
        "NATIVE_ORDINARY_JOB2_NATURAL_TUTORIAL_PASS actual_rooms=4 actual_kills=7 level=2 normal_return=1 no_later_story=true"
    );
}

fn own_job2(s: &Snapshot, owner: &str, id: u16) -> dof100_native_host::store::CharacterRecord {
    assert_eq!(s.roles.len(), 1);
    assert_eq!(s.accounts.len(), 1);
    let r: dof100_native_host::store::CharacterRecord = serde_json::from_str(&s.roles[0]).unwrap();
    assert_eq!(r.account_id, owner);
    assert_eq!(r.id, id);
    assert_eq!((r.job, r.slot), (2, 0));
    assert_eq!(r.state().unwrap()["grow_type"], 1);
    r
}
fn job2_ack(f: &[Vec<u8>], n: u16) -> bool {
    f.iter()
        .any(|x| x.len() > 16 && x[0] == 1 && op(x) == n && x[16] == 1)
}
fn job2_notices(f: &[Vec<u8>], n: u16) -> usize {
    f.iter().filter(|x| x[0] == 0 && op(x) == n).count()
}
fn job2_map(f: &[Vec<u8>], map: u32, enemy: &[u16]) {
    let mut it = f.iter().filter(|x| x[0] == 0 && op(x) == 29);
    let frame = it.next().expect("actual source-map notice");
    assert!(it.next().is_none());
    let body = if frame[15] == 1 {
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(&frame[16..])
            .read_to_end(&mut out)
            .unwrap();
        out
    } else {
        frame[16..].to_vec()
    };
    let original = dof100_native_host::room_transition::filtered_map29(
        map,
        &std::collections::BTreeSet::new(),
    )
    .unwrap();
    assert!(body == original, "actual current original room rows");
    assert!(body.len() >= 23);
    assert_eq!(u32::from_le_bytes(body[14..18].try_into().unwrap()), map);
    assert_eq!(body.len(), 23 + 22 * usize::from(body[18]));
    let observed: Vec<u16> = body[19..body.len() - 4]
        .chunks_exact(22)
        .map(|r| u16::from_le_bytes([r[6], r[7]]))
        .collect();
    assert!(
        enemy
            .iter()
            .all(|a| observed.iter().filter(|id| *id == a).count() == 1)
    );
}
fn assert_job2_natural(c: &mut Client, sql: &mut Conn, owner: &str, id: u16) {
    use dof100_domain::native_level_progression::experience_for_level;
    use dof100_domain::native_tutorial::ordinary_tutorial;
    let route = ordinary_tutorial(2).unwrap();
    assert_eq!(route.dungeon, 7110);
    assert_eq!(
        route.rooms.iter().map(|r| r.map).collect::<Vec<_>>(),
        [53118, 53119, 53120, 53121]
    );
    assert_eq!(
        route
            .rooms
            .iter()
            .map(|r| r.enemies.len())
            .collect::<Vec<_>>(),
        [0, 3, 1, 3]
    );
    let fresh = own_job2(&capture(sql), owner, id);
    assert_eq!(fresh.level, 1);
    assert_eq!(fresh.effective_experience().unwrap(), 0);
    assert_ne!(fresh.state().unwrap()["tutorial_finished"], true);
    let begin = c.exchange(120, &[]);
    assert!(job2_ack(&begin, 15) && job2_ack(&begin, 16));
    job2_map(&begin, route.rooms[0].map, route.rooms[0].enemies);
    let mut kills = 0;
    let mut clears = 0;
    for (i, room) in route.rooms.iter().enumerate() {
        let load = c.exchange(37, &[]);
        assert!(job2_ack(&load, 37) && job2_notices(&load, 30) > 0);
        for actor in room.enemies {
            // Fixed fd72 base Lv1 monster 30 x 1.3 x 2 = 78.
            // Only actually loaded current original enemy.
            let before = own_job2(&capture(sql), owner, id);
            assert_eq!(before.level, 1);
            let old = before.effective_experience().unwrap();
            let mut body = [0u8; 38];
            body[..4].copy_from_slice(&u32::from(*actor).to_le_bytes());
            let frames = c.exchange(39, &body);
            assert_eq!(job2_notices(&frames, 38), 1);
            let after = own_job2(&capture(sql), owner, id);
            assert_eq!(after.effective_experience().unwrap(), old + 78);
            kills += 1;
            clears += job2_notices(&frames, 31);
            if kills == 1 {
                let physical = capture(sql);
                let replay = c.exchange(39, &body);
                assert_eq!(job2_notices(&replay, 31), 0);
                assert!(capture(sql) == physical, "actual replay no write");
            }
        }
        if let Some(next) = route.rooms.get(i + 1) {
            let mut move_body = [0u8; 64];
            move_body[0] = next.x;
            move_body[1] = next.y;
            let moved = c.exchange(45, &move_body);
            assert!(job2_ack(&moved, 45));
            job2_map(&moved, next.map, next.enemies);
        }
    }
    assert_eq!((kills, clears), (7, 1));
    let terminal = own_job2(&capture(sql), owner, id);
    assert_eq!(terminal.level, 1);
    assert_eq!(terminal.effective_experience().unwrap(), 546);
    assert_eq!(terminal.state().unwrap()["exp"], 546);
    assert_eq!(terminal.state().unwrap()["tutorial_finished"], true);
    let settled = c.exchange(46, &[0; 16]);
    assert_eq!(job2_notices(&settled, 34) + job2_notices(&settled, 35), 0);
    assert!(!settled.iter().any(|f| f[0] == 1 && op(f) == 46));
    assert_eq!(
        own_job2(&capture(sql), owner, id)
            .effective_experience()
            .unwrap(),
        546
    );
    let confirmed = c.exchange(475, &[]);
    assert!(job2_ack(&confirmed, 475));
    let after = own_job2(&capture(sql), owner, id);
    assert_eq!(after.level, 2);
    assert_eq!(experience_for_level(2).unwrap(), 1000);
    assert_eq!(after.effective_experience().unwrap(), 1000);
    assert_eq!(after.state().unwrap()["exp"], 1000);
    let returned = c.exchange(42, &[]);
    assert!(job2_ack(&returned, 42));
    assert!(returned.iter().any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 0));
    let final_row = own_job2(&capture(sql), owner, id);
    let st = final_row.state().unwrap();
    assert_eq!(st["tutorial_finished"], true);
    assert_eq!(st["exp"], 1000);
    let now = (SystemHostClock.unix_millis().unwrap() / 1000) as i64;
    assert_eq!(
        dof100_native_host::daily_fatigue::normalize_fatigue(&st, now).unwrap()["fatigue"],
        156
    );
    for field in ["accepted_quests", "completed_quests"] {
        assert!(st[field].as_array().is_none_or(Vec::is_empty));
    }
    let unchanged = capture(sql);
    let refused = c.exchange(120, &[]);
    assert!(!job2_ack(&refused, 16));
    assert!(capture(sql) == unchanged);
    assert_eq!(
        own_job2(&unchanged, owner, id)
            .effective_experience()
            .unwrap(),
        1000
    );
}
