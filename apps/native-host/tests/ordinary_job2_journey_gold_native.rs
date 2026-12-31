//! A008 ordinary natural gold pickup only, original #739 verified.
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
fn configure(control: &ActivityControl, active: bool) {
    let before = control.read().unwrap();
    let next = before
        .events
        .iter()
        .cloned()
        .map(|mut event| {
            event.enabled = active && event.id == 389;
            event
        })
        .collect::<Vec<_>>();
    let updated = control
        .update_validated(before.revision, active, &next, |candidate| {
            JourneySchedule::from_shared_json(
                &serde_json::to_string(candidate).map_err(std::io::Error::other)?,
            )
            .map(|_| ())
        })
        .unwrap();
    assert!(updated.revision == before.revision + 1 && updated.enabled(389) == active);
    assert!(updated.events.iter().all(|e| !e.enabled || e.id == 389));
    assert!(updated.events.iter().any(|e| e.id == 2403 && !e.enabled));
    for old in &before.events {
        let current = updated.events.iter().find(|e| e.id == old.id).unwrap();
        assert!(old.start_utc == current.start_utc && old.end_utc == current.end_utc);
    }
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
fn native_ordinary_job2_journey_gold_name_preflight() {
    let _ = fixture_name();
}

#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_ordinary_job2_journey_gold() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A008_JOURNEY_GOLD_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a008_journey_gold_native_")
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
    let owner = env("A008_JOURNEY_GOLD_NATIVE_OWNER");
    let password = env("A008_JOURNEY_GOLD_NATIVE_PASSWORD");
    let mac = env("A008_JOURNEY_GOLD_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A008_JOURNEY_GOLD_NATIVE_PRIVATE"));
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
        .and_then(|s| s.strip_prefix("a008-journey-gold-native-"))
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
        env("A008_JOURNEY_GOLD_SOURCE_ACTUAL_HEAD"),
        "81f3542b7530ae10ea908d61f05c1089e746ac6d"
    );
    assert_eq!(env("A008_JOURNEY_GOLD_SOURCE_ACTUAL_RUN"), "52886989026");
    assert_eq!(env("A008_JOURNEY_GOLD_SOURCE_ACTUAL_JOB"), "163729489448");
    let file = private.join("native-a008-activities.json");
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
    configure(&control, true);
    let began = std::time::Instant::now();
    let ready = client.exchange(1715, &[0; 16]);
    assert!(
        job2_ack(&ready, 1715)
            && job2_notices(&ready, 1292) == 1
            && job2_notices(&ready, 1785) == 1
    );
    let preserved = assert_a008_gold(&mut client, &mut sql, &owner, row.id);
    let preserved_doc = own_journey_doc(&capture(&mut sql), &owner);
    assert!(began.elapsed() < Duration::from_secs(45));
    configure(&control, false);
    let returned = client.exchange(42, &[]);
    assert!(job2_ack(&returned, 42));
    assert!(returned.iter().any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38));
    assert_eq!(job2_notices(&returned, 34) + job2_notices(&returned, 35), 0);
    let verify_retained = |snap: &Snapshot| {
        let (rev, doc) = own_journey_doc(snap, &owner);
        assert_eq!(rev, preserved_doc.0);
        assert!(doc == preserved_doc.1, "full own Journey archive retained");
        assert_eq!(
            (
                doc["Festivals"][&owner]["Journey"]["Progress"][7]
                    .as_i64()
                    .unwrap(),
                own_job2(snap, &owner, row.id).state().unwrap()["gold"]
                    .as_i64()
                    .unwrap()
            ),
            preserved
        );
    };
    verify_retained(&capture(&mut sql));
    normal_exit(&mut client);
    drop(client);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac})).unwrap(),
            SystemHostClock.unix_millis().unwrap()
        )
        .unwrap()
        .status,
        200
    );
    let mut fresh = Client::connect(address);
    fresh.send(585, &[&[0; 8][..], mac.as_bytes()].concat());
    let frames = fresh.exchange(1, &login);
    assert!(job2_ack(&frames, 1));
    assert!(job2_notices(&fresh.exchange(8, &[]), 2) > 0);
    fresh.select();
    assert!(job2_ack(&fresh.exchange(1715, &[0; 16]), 1715));
    verify_retained(&capture(&mut sql));
    normal_exit(&mut fresh);
    drop(fresh);
    game.stop();
    assert_eq!(
        dof100_native_host::journey::service_day(
            (SystemHostClock.unix_millis().unwrap() / 1000) as i64
        )
        .unwrap(),
        day
    );
    verify_retained(&capture(&mut sql));
    println!(
        "NATIVE_A008_ORDINARY_GOLD_PASS actual_auth=2 natural_lv2=1 actual_ordinary_entry=1 actual_rng_gold=1 one_source_pickup_fact=1 repeat_zero=1 fresh_retained=1 no_seed_or_claim=true"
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

fn observed_gold(frames: &[Vec<u8>], actor: u16) -> Option<(u32, u32)> {
    let mut notices = frames.iter().filter(|f| f[0] == 0 && op(f) == 38);
    let frame = notices.next().expect("actual N38");
    assert!(notices.next().is_none() && frame[15] == 0);
    let body = &frame[16..];
    assert!(body.len() >= 9);
    assert_eq!(u16::from_le_bytes(body[..2].try_into().unwrap()), actor);
    let rows = usize::from(u16::from_le_bytes(body[2..4].try_into().unwrap()));
    assert_eq!(body.len(), 9 + rows * 161);
    for index in 0..rows {
        let at = 4 + 161 * index;
        let item = u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap());
        let count = u32::from_le_bytes(body[at + 10..at + 14].try_into().unwrap());
        if item == 0 && count > 0 {
            return Some((
                u32::from_le_bytes(body[at..at + 4].try_into().unwrap()),
                count,
            ));
        }
    }
    None
}
fn pickup_frames(frames: &[Vec<u8>], key: u32, count: u32, id: u16, total: u32) {
    let one = |class, opcode| {
        let mut matched = frames.iter().filter(|f| f[0] == class && op(f) == opcode);
        let frame = matched.next().expect("actual pickup reply packet");
        assert!(matched.next().is_none() && frame[15] == 0);
        &frame[16..]
    };
    assert_eq!(one(1, 43), &[1]);
    let key_body = key.to_le_bytes();
    let request = dof100_wire::GroundPickup43Request::decode(&key_body).unwrap();
    let actual = dof100_wire::GroundPickup39Shape::decode(request, one(0, 39))
        .unwrap()
        .fields();
    assert_eq!(
        actual,
        dof100_wire::GroundPickup39Fields::Gold {
            object_key: key,
            reported_picker: id,
            reported_amount: count
        }
    );
    assert_eq!(
        dof100_wire::GoldWallet14::decode(one(0, 14))
            .unwrap()
            .total_gold(),
        total
    );
}

fn normal_exit(c: &mut Client) {
    c.send(3, &[0]);
    let f = c.frame();
    assert_eq!((f[0], op(&f)), (1, 3));
    assert_eq!(&f[16..], &[1, 0, 0, 0, 0]);
    let mut one = [0u8];
    assert_eq!(c.stream.read(&mut one).unwrap(), 0);
}
fn own_journey_doc(s: &Snapshot, owner: &str) -> (i64, serde_json::Value) {
    let (_, rev, raw) = s
        .docs
        .iter()
        .find(|(k, _, _)| k == "auction-mailbox")
        .expect("actual current journey document");
    let body: serde_json::Value = serde_json::from_str(raw).unwrap();
    assert!(body["Festivals"][owner]["Journey"].is_object());
    (*rev, body)
}
fn check_actual_gold_journey(
    before: &Snapshot,
    after: &Snapshot,
    owner: &str,
    id: u16,
    actual_count: u32,
    actual_key: u32,
) {
    assert!(actual_count > 0);
    assert!(before.accounts == after.accounts);
    assert!(
        before
            .docs
            .iter()
            .filter(|(k, _, _)| k != "auction-mailbox")
            .eq(after.docs.iter().filter(|(k, _, _)| k != "auction-mailbox"))
    );
    let a = own_job2(before, owner, id);
    let b = own_job2(after, owner, id);
    let old = a.state().unwrap();
    let new = b.state().unwrap();
    let mut same_header = a.clone();
    same_header.state_json = b.state_json.clone();
    assert!(same_header == b);
    let mut expected_state = old.clone();
    let mut receipts = old["dungeon_reward_receipts"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let observed_receipts = new["dungeon_reward_receipts"].as_object().unwrap();
    let added = observed_receipts
        .iter()
        .filter(|(k, _)| !receipts.contains_key(*k))
        .collect::<Vec<_>>();
    assert_eq!(added.len(), 1);
    let (receipt, value) = added[0];
    assert_eq!(value, &json!(true));
    let parts = receipt.split(':').collect::<Vec<_>>();
    assert_eq!(parts.len(), 3);
    assert_eq!(parts[0], "pickup");
    assert!(
        parts[1]
            .parse::<u64>()
            .is_ok_and(|v| v > 0 && v.to_string() == parts[1])
    );
    assert_eq!(parts[2], actual_key.to_string());
    receipts.insert(receipt.clone(), json!(true));
    expected_state["dungeon_reward_receipts"] = json!(receipts);
    expected_state["gold"] = new["gold"].clone();
    assert!(expected_state == new);
    assert_eq!(after.world.0, before.world.0.checked_add(1).unwrap());
    let mut world: serde_json::Value = serde_json::from_str(&before.world.1).unwrap();
    let next_world: serde_json::Value = serde_json::from_str(&after.world.1).unwrap();
    let prior = world["AdventureAccounts"][owner].clone();
    assert!(prior.is_object());
    let after_account = next_world["AdventureAccounts"][owner].clone();
    assert!(after_account.is_object());
    let parse_ledger = |a: &serde_json::Value| -> serde_json::Value {
        serde_json::from_str(
            a["ChallengeState"]
                .as_str()
                .filter(|v| !v.is_empty())
                .unwrap_or("{}"),
        )
        .unwrap()
    };
    let old_ledger = parse_ledger(&prior);
    let new_ledger = parse_ledger(&after_account);
    assert_eq!(
        old_ledger["Finished"]
            .as_object()
            .cloned()
            .unwrap_or_default(),
        new_ledger["Finished"]
            .as_object()
            .cloned()
            .unwrap_or_default()
    );
    let mut expected_counts = old_ledger["Counts"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    for (key, goal) in [("58", 1_000_000i64), ("59", 3_000_000), ("60", 5_000_000)] {
        let previous = old_ledger["Counts"][key].as_i64().unwrap_or(0);
        let expected = previous + i64::from(actual_count);
        assert!(expected < goal);
        assert_eq!(new_ledger["Counts"][key], expected);
        expected_counts.insert(key.to_owned(), json!(expected));
    }
    assert_eq!(new_ledger["Counts"], json!(expected_counts));
    let mut prior_without = prior;
    prior_without["ChallengeState"] = after_account["ChallengeState"].clone();
    assert!(prior_without == after_account);
    world["AdventureAccounts"][owner] = after_account;
    assert!(world == next_world);
    assert_eq!(
        new["gold"].as_i64().unwrap(),
        old["gold"].as_i64().unwrap_or(0) + i64::from(actual_count)
    );
    assert_eq!(
        (b.level, b.effective_experience().unwrap()),
        (a.level, a.effective_experience().unwrap())
    );
    for k in [
        "inventory",
        "equipment",
        "cera",
        "accepted_quests",
        "completed_quests",
    ] {
        assert!(old[k] == new[k]);
    }
    let (rev, mut expected) = own_journey_doc(before, owner);
    let (actual_rev, actual) = own_journey_doc(after, owner);
    assert_eq!(actual_rev, rev.checked_add(1).unwrap());
    let book = expected["Festivals"][owner]["Journey"]
        .as_object_mut()
        .unwrap();
    let version = book["Version"].as_i64().unwrap();
    let progress = book["Progress"].as_array_mut().unwrap();
    assert_eq!(progress.len(), 12);
    assert_eq!(progress[7], 0);
    progress[7] = json!(progress[7].as_i64().unwrap().checked_add(1).unwrap());
    book.insert("Version".into(), json!(version.checked_add(1).unwrap()));
    assert!(
        actual == expected,
        "exact own Journey fact; no other doc changes"
    );
}
fn ordinary_gold_map(frames: &[Vec<u8>], expected: &serde_json::Value, cached: bool) -> Vec<u16> {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let mut notices = frames.iter().filter(|f| f[0] == 0 && op(f) == 29);
    let frame = notices.next().expect("actual ordinary map notice");
    assert!(notices.next().is_none());
    let body = if frame[15] == 1 {
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(&frame[16..])
            .read_to_end(&mut out)
            .unwrap();
        out
    } else {
        frame[16..].to_vec()
    };
    let fixed = STANDARD
        .decode(expected["Body29"].as_str().unwrap())
        .unwrap();
    if cached {
        assert_eq!(body.len(), 16);
        assert!(body[..13] == fixed[..13] && body[13..] == [0, 0, 255]);
        return Vec::new();
    }
    assert!(body == fixed && body.len() >= 23);
    assert_eq!(
        u32::from_le_bytes(body[14..18].try_into().unwrap()),
        expected["Map"].as_u64().unwrap() as u32
    );
    assert_eq!(body.len(), 23 + 22 * usize::from(body[18]));
    let observed: Vec<u16> = body[19..body.len() - 4]
        .chunks_exact(22)
        .map(|a| u16::from_le_bytes([a[6], a[7]]))
        .collect();
    let eligible: Vec<u16> = expected["Actors"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| {
            a["Friend"] == false && a["Special"] == 0 && matches!(a["Kind"].as_u64(), Some(0 | 3))
        })
        .map(|a| u16::try_from(a["Id"].as_u64().unwrap()).unwrap())
        .collect();
    assert!(
        eligible
            .iter()
            .all(|a| observed.iter().filter(|id| *id == a).count() == 1)
    );
    eligible
}
fn assert_a008_gold(c: &mut Client, sql: &mut Conn, owner: &str, id: u16) -> (i64, i64) {
    let role = own_job2(&capture(sql), owner, id);
    assert_eq!(role.level, 2);
    assert_eq!(role.state().unwrap()["exp"], 1000);
    let (_, book) = own_journey_doc(&capture(sql), owner);
    assert_eq!(book["Festivals"][owner]["Journey"]["Progress"][0], 1);
    assert_eq!(book["Festivals"][owner]["Journey"]["Progress"][7], 0);
    let _ = c.exchange(36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5]);
    let gate = c.exchange(35, &[194, 1, 74, 1, 2, 0, 0]);
    let street = c.exchange(36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5]);
    assert!(
        gate.iter().chain(&street).any(|f| f[0] == 0
            && op(f) == 23
            && f[15] == 0
            && f.len() >= 23
            && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
            && f[22] == 2),
        "actual normal area2"
    );
    let cat = dof100_native_host::ordinary3_room::metadata().unwrap();
    assert_eq!(
        cat["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(cat["Dungeon"], 3);
    let layout = cat["Ordinary"].as_array().unwrap();
    assert_eq!(
        layout
            .iter()
            .map(|v| v["Id"].as_u64().unwrap())
            .collect::<Vec<_>>(),
        [58548, 58549, 58550, 58551, 58552, 58553]
    );
    let maps = cat["Maps"].as_array().unwrap();
    let selector = c.exchange(15, &[]);
    assert!(job2_ack(&selector, 15) && job2_notices(&selector, 27) > 0);
    let mut frames = c.exchange(16, &[3, 0, 0, 0, 0]);
    assert!(job2_ack(&frames, 16));
    let after_entry = own_job2(&capture(sql), owner, id);
    let st = after_entry.state().unwrap();
    let now = (SystemHostClock.unix_millis().unwrap() / 1000) as i64;
    assert_eq!(
        dof100_native_host::daily_fatigue::normalize_fatigue(&st, now).unwrap()["fatigue"],
        155
    );
    let mut seen = std::collections::BTreeSet::new();
    let mut kills = 0usize;
    for (visit, index) in [0usize, 1, 3, 4, 2, 4, 5].into_iter().enumerate() {
        let cell = &layout[index];
        let map = cell["Id"].as_u64().unwrap();
        let expected = maps
            .iter()
            .find(|m| m["Map"].as_u64() == Some(map))
            .unwrap();
        if visit > 0 {
            let x = u8::try_from(cell["X"].as_u64().unwrap()).unwrap();
            let y = u8::try_from(cell["Y"].as_u64().unwrap()).unwrap();
            frames = c.exchange(45, &[x, y]);
            assert!(job2_ack(&frames, 45));
        }
        let first = seen.insert(map);
        let actors = ordinary_gold_map(&frames, expected, !first);
        let load = c.exchange(37, &[]);
        assert!(job2_ack(&load, 37) && job2_notices(&load, 30) > 0);
        for actor in actors {
            let response = c.exchange(39, &u32::from(actor).to_le_bytes());
            assert_eq!(job2_notices(&response, 38), 1);
            kills += 1;
            assert!(kills <= 32);
            if let Some((key, count)) = observed_gold(&response, actor) {
                assert!(
                    count < 1_000_000 && !matches!(count, 7 | 77 | 777 | 1777) && kills < 32,
                    "A008_SCOPE_NO_ORDINARY_NONTERMINAL_SAMPLE"
                );
                let before = capture(sql);
                let result = c.exchange(43, &key.to_le_bytes());
                assert!(
                    job2_ack(&result, 43)
                        && job2_notices(&result, 39) == 1
                        && job2_notices(&result, 14) >= 1
                );
                let after = capture(sql);
                check_actual_gold_journey(&before, &after, owner, id, count, key);
                let total = u32::try_from(
                    own_job2(&after, owner, id).state().unwrap()["gold"]
                        .as_i64()
                        .unwrap(),
                )
                .unwrap();
                pickup_frames(&result, key, count, id, total);
                let repeat = c.exchange(43, &key.to_le_bytes());
                pickup_frames(&repeat, key, count, id, total);
                assert!(
                    capture(sql) == after,
                    "actual duplicate gold/Journey zero write"
                );
                let (_, doc) = own_journey_doc(&after, owner);
                return (
                    doc["Festivals"][owner]["Journey"]["Progress"][7]
                        .as_i64()
                        .unwrap(),
                    own_job2(&after, owner, id).state().unwrap()["gold"]
                        .as_i64()
                        .unwrap(),
                );
            }
        }
    }
    assert_eq!(kills, 32);
    panic!("A008_NO_NATURAL_GOLD_SAMPLE_WITHIN_ONE_RUN");
}
