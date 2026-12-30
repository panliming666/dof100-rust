//! A072 future independent native SQL/TCP proof of the *single* real
//! source-first free wood entitlement. Original #659 passed its own
//! natural weighted draw; this test never imports that item/state/outcome.
//! No actual run until a reviewed private native bridge and store exist.
use dof100_native_host::{
    activity_control::ActivityControl,
    auth::{AuthService, PendingLogins},
    auth_http::{HostClock, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    journey_schedule::JourneySchedule,
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde_json::{Value, json};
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

fn panel(frames: &[Vec<u8>], used: Option<bool>) {
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 1340 | 1565 | 2055))
    );
    let status: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 2134)
        .collect();
    assert_eq!(status.len(), usize::from(used.is_some()));
    if let Some(used) = used {
        let mut body = [0; 28];
        body[16] = u8::from(used);
        assert_eq!(status[0][15], 0);
        assert_eq!(&status[0][16..], &body);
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
            entry.enabled = enabled && entry.id == 615;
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
    assert_eq!(next.enabled(615), enabled);
    assert!(next.events.iter().any(|e| e.id == 2403 && !e.enabled));
    assert!(
        next.events
            .iter()
            .any(|e| e.id == 615 && e.start_utc.is_none() && e.end_utc.is_none())
    );
    assert!(next.events.iter().all(|e| !e.enabled || e.id == 615));
}

const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
const NAME: &str = "木罐免费证";
fn fixture_name() -> dof100_domain::native_encoded_name::NativeEncodedRoleName {
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(profile, NAME).unwrap()
}
#[test]
fn actual_fixture_name_encoding() {
    let name = fixture_name();
    assert!(name.raw().len() == 10 && name.decoded() == NAME);
}

const SOURCE_ACTUAL_HEAD: &str = "a91eddc8cf59f35797577e9c8fffe7a529cc1bf1";
const SOURCE_ACTUAL_RUN: &str = "52744383634";
const SOURCE_ACTUAL_JOB: &str = "163245331286";
const TITLE: &str = "土罐的特别袖珍罐商店";
const WOOD: [(u32, &str); 18] = [
    (490026074, "[期限]时间引导石礼盒 (100个)"),
    (490026075, "[期限]时间引导石礼盒 (150个)"),
    (490026077, "[期限]时间引导石礼盒 (200个)"),
    (490026079, "[期限]时间引导石礼盒 (250个)"),
    (490026167, "变异的扭转书"),
    (490026168, "异界气息净化书"),
    (490026093, "Lv100史诗自选礼盒 (武器除外)"),
    (490026098, "黑夜残息礼盒 (10个)"),
    (490026099, "黑夜残息礼盒 (15个)"),
    (490026100, "黑夜残息礼盒 (20个)"),
    (490026128, "绝望矿石礼盒 (50个)"),
    (490026133, "绝望矿石礼盒 (100个)"),
    (490026135, "绝望矿石礼盒 (150个)"),
    (490026136, "紫英花瓣礼盒 (5个)"),
    (490026137, "紫英花瓣礼盒 (10个)"),
    (490026165, "混沌灵念礼盒 (5个)"),
    (490026166, "混沌灵念礼盒 (10个)"),
    (490026169, "光芒圣痕护石自选礼盒"),
];
fn now_s() -> i64 {
    i64::try_from(SystemHostClock.unix_millis().unwrap() / 1000).unwrap()
}
fn service_day() -> i32 {
    dof100_native_host::journey::service_day(now_s()).unwrap()
}
fn private_root(path: &std::path::Path) {
    let root = PathBuf::from(std::env::var("RUNNER_TEMP").unwrap());
    assert!(root.is_absolute() && root.canonicalize().unwrap() == root);
    assert!(
        std::fs::symlink_metadata(&root)
            .unwrap()
            .file_type()
            .is_dir()
    );
    assert!(
        path.is_absolute()
            && path.canonicalize().unwrap() == path
            && path.parent() == Some(root.as_path())
    );
    let suffix = path
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .strip_prefix("jar-free-native-")
        .unwrap();
    assert!(suffix.len() == 6 && suffix.bytes().all(|b| b.is_ascii_alphanumeric()));
    let metadata = std::fs::symlink_metadata(path).unwrap();
    assert!(metadata.file_type().is_dir());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(metadata.permissions().mode() & 0o7777, 0o700);
    }
    #[cfg(not(unix))]
    panic!("private Unix directory required");
}
fn auction(snapshot: &Snapshot) -> Option<(i64, Value)> {
    snapshot
        .docs
        .iter()
        .find(|(key, _, _)| key == "auction-mailbox")
        .map(|(_, rev, raw)| (*rev, serde_json::from_str(raw).unwrap()))
}
fn equal_other(before: &Snapshot, after: &Snapshot) {
    assert!(
        before.world == after.world
            && before.accounts == after.accounts
            && before.roles == after.roles
    );
    let a: Vec<_> = before
        .docs
        .iter()
        .filter(|(key, _, _)| key != "auction-mailbox")
        .collect();
    let b: Vec<_> = after
        .docs
        .iter()
        .filter(|(key, _, _)| key != "auction-mailbox")
        .collect();
    assert!(a == b, "other documents changed");
}
fn no_coin(s: &Snapshot, owner: &str, role_id: u16) {
    let g: Value = serde_json::from_str(&s.world.1).unwrap();
    let coin = &g["AdventureAccounts"][owner]["Materials"]["Festival"]["DanjinCoin"];
    assert!(coin.is_null() || coin.as_u64() == Some(0));
    assert_eq!((s.accounts.len(), s.roles.len()), (1, 1));
    let row: CharacterRecord = serde_json::from_str(&s.roles[0]).unwrap();
    assert!(
        row.account_id == owner
            && row.id == role_id
            && row.slot == 0
            && row.level == 1
            && row.job == 2
            && row.state().unwrap()["grow_type"] == 1
    );
    let st = row.state().unwrap();
    assert!(
        st["inventory"].is_null()
            || st["inventory"]
                .as_array()
                .is_some_and(|items| items.iter().all(|item| item
                    .as_array()
                    .is_some_and(
                        |f| f.len() >= 3 && f[1].as_i64().is_some_and(|n| n != 490026073)
                    )))
    );
}
fn default_document() -> (Value, Value) {
    let pinned: Value = serde_json::from_str(include_str!(
        "../resources/native-entry/journey-catalog.json"
    ))
    .unwrap();
    let doc = pinned["Auction"].clone();
    let festival = pinned["Festival"].clone();
    assert!(
        doc["NextId"] == 1
            && doc["Mails"] == json!([])
            && doc["Festivals"] == json!({})
            && festival["Jars"] == json!({"FreeDay":-1,"Paid":0,"Revision":0,"Drawn":{}})
    );
    (doc, festival)
}
fn request() -> Vec<u8> {
    [615i32.to_le_bytes(), 1i32.to_le_bytes(), 0i32.to_le_bytes()].concat()
}
fn feedback(text: &str, kind: u8) -> Vec<u8> {
    let codec = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let bytes = codec.encode_text(text).unwrap();
    let mut body = vec![kind];
    body.extend((bytes.len() as u32).to_le_bytes());
    body.extend(bytes);
    body
}
fn relevant(frames: &[Vec<u8>]) -> Vec<(u8, u16, Vec<u8>)> {
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 13 | 14 | 53 | 108))
    );
    frames
        .iter()
        .filter(|f| (f[0] == 1 && op(f) == 680) || (f[0] == 0 && matches!(op(f), 99 | 488 | 2134)))
        .map(|f| {
            assert_eq!(f[15], 0);
            (f[0], op(f), f[16..].to_vec())
        })
        .collect()
}
fn refusal(frames: &[Vec<u8>], reason: &str, visible: Option<bool>) {
    let text = format!("土罐商店 · 本次未扣特制金币。{reason}");
    let mut expected = vec![
        (1, 680, vec![0, 19, 0, 0x67, 2, 0, 0]),
        (0, 488, feedback(&text, 2)),
        (0, 488, feedback(&text, 3)),
    ];
    if let Some(used) = visible {
        let mut p = vec![0; 28];
        p[16] = u8::from(used);
        expected.push((0, 2134, p));
    }
    assert!(
        relevant(frames) == expected,
        "actual source fixed refusal frame parity"
    );
}
struct Positive<'a> {
    prior: &'a Snapshot,
    after: &'a Snapshot,
    owner: &'a str,
    row: &'a CharacterRecord,
    day: i32,
    began: i64,
    ended: i64,
}
fn positive(frames: &[Vec<u8>], context: Positive<'_>) {
    let Positive {
        prior,
        after,
        owner,
        row,
        day,
        began,
        ended,
    } = context;
    equal_other(prior, after);
    let (mut expected, mut festival) = default_document();
    let rev = match auction(prior) {
        None => 0,
        Some((rev, actual)) => {
            assert!(actual == expected);
            rev
        }
    };
    let (new_rev, actual) = auction(after).unwrap();
    assert_eq!(new_rev, rev + 1);
    let mails = actual["Mails"].as_array().unwrap();
    assert_eq!(mails.len(), 1);
    let item = &mails[0]["Items"];
    assert_eq!(item.as_array().unwrap().len(), 1);
    let picked = u32::try_from(item[0]["ItemId"].as_u64().unwrap()).unwrap();
    // Independently observed, never a fixed historical source outcome.
    let name = WOOD.iter().find(|(id, _)| *id == picked).unwrap().1;
    let created = mails[0]["CreatedAt"].as_i64().unwrap();
    let expires = mails[0]["ExpiresAt"].as_i64().unwrap();
    let expiry_base = expires - 30 * 86_400;
    assert!(began <= created && created <= expiry_base && expiry_base <= ended);
    let expected_mail = json!({
        "Id":1,"ToCharId":row.id,"ToAccount":owner,"Sender":"土罐",
        "Title":TITLE,"Body":"袖珍罐开启奖励已送达！","Gold":0,"Cera":0,
        "Items":[{"RawItem":null,"Transfer":null,"ItemId":picked,"Count":1,"Claimed":false}],
        "CreatedAt":created,"ExpiresAt":expires,"Read":false,"Claimed":false,
        "GoldClaimed":false,"Saved":false
    });
    assert!(
        mails[0] == expected_mail,
        "actual one exact ordinary source mail"
    );
    festival["Jars"]["FreeDay"] = json!(day);
    festival["Jars"]["Revision"] = json!(1);
    expected["Festivals"][owner] = festival;
    expected["NextId"] = json!(2);
    expected["Mails"] = json!([expected_mail]);
    assert!(
        actual == expected,
        "whole original source-shape free wood commit only"
    );
    let mut ack = vec![0; 45];
    ack[0] = 1;
    ack[1..5].copy_from_slice(&615u32.to_le_bytes());
    ack[5..9].copy_from_slice(&1u32.to_le_bytes());
    ack[13..17].copy_from_slice(&picked.to_le_bytes());
    ack[17..21].copy_from_slice(&1u32.to_le_bytes());
    let delivery = format!("{TITLE} · {name} ×1 已寄到「{}」邮箱", row.name);
    let mut used = vec![0; 28];
    used[16] = 1;
    let expected_frames = vec![
        (0, 99, vec![1, 0]),
        (0, 488, feedback(&delivery, 2)),
        (0, 488, feedback(&delivery, 3)),
        (1, 680, ack),
        (
            0,
            488,
            feedback(
                "土罐商店 · 今日免费木罐已用，不增加能量，再开需要特制金币，公共仓库特制金币余 0，累计付费开罐 0 次。",
                2,
            ),
        ),
        (0, 2134, used),
    ];
    let actual_frames = relevant(frames);
    if actual_frames != expected_frames {
        // Diagnostic only: fixed scoped packet metadata, not payload bytes,
        // item IDs, owner/account/role identity or physical document.
        println!(
            "A072_NATIVE_POSITIVE_COUNT:actual={} expected=6 capped={}",
            actual_frames.len().min(16),
            actual_frames.len() > 16
        );
        for (index, (class, opcode, body)) in actual_frames.iter().take(12).enumerate() {
            let kind = match (*class, *opcode, body.first().copied()) {
                (0, 488, Some(2)) => "detail",
                (0, 488, Some(3)) => "short",
                (1, 680, Some(1)) => "success",
                (1, 680, Some(0)) => "failure",
                (0, 488, _) | (1, 680, _) => "other",
                _ => "none",
            };
            println!(
                "A072_NATIVE_POSITIVE_FRAME:index={index} class={class} opcode={opcode} length={} capped={} kind={kind}",
                body.len().min(2048),
                body.len() > 2048
            );
        }
        let first = (0..actual_frames.len().max(expected_frames.len()))
            .find(|&index| actual_frames.get(index) != expected_frames.get(index))
            .expect("known unequal scoped sequence");
        let field = match (actual_frames.get(first), expected_frames.get(first)) {
            (None, Some(_)) => "missing",
            (Some(_), None) => "extra",
            (Some((ac, ao, ab)), Some((ec, eo, eb))) => {
                if ac != ec || ao != eo {
                    "class-op"
                } else if ab.len() != eb.len() {
                    "length"
                } else {
                    "body"
                }
            }
            _ => "other",
        };
        println!(
            "A072_NATIVE_POSITIVE_DIFF:index={} field={field}",
            first.min(16)
        );
    }
    assert!(
        actual_frames == expected_frames,
        "actual source-equivalent current own positive sequence"
    );
}
fn exit(client: &mut Client) {
    client.send(3, &[0]);
    let ack = client.frame();
    assert!(ack[0] == 1 && op(&ack) == 3 && ack[16..] == [1, 0, 0, 0, 0]);
    let mut one = [0; 1];
    assert_eq!(client.stream.read(&mut one).unwrap(), 0);
}
#[test]
#[ignore = "requires actual approved source-proven private native owned isolated MySQL/TCP; targeted only"]
fn actual_native_own_first_free_wood_single_draw() {
    let env = |key| std::env::var(key).unwrap();
    assert!(
        env("A072_SOURCE_ACTUAL_HEAD") == SOURCE_ACTUAL_HEAD
            && env("A072_SOURCE_ACTUAL_RUN") == SOURCE_ACTUAL_RUN
            && env("A072_SOURCE_ACTUAL_JOB") == SOURCE_ACTUAL_JOB
            && env("SOURCE_COMMIT") == SOURCE
    );
    let database = env("A072_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a072_native_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let db_user = env("RUST_AUTH_TEST_USER");
    assert!(
        db_user
            .strip_prefix("audit_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let db_password = env("RUST_AUTH_TEST_PASSWORD");
    assert!(generated_hex(&db_password, 48));
    let owner = env("A072_NATIVE_OWNER");
    let password = env("A072_NATIVE_PASSWORD");
    let mac = env("A072_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A072_NATIVE_PRIVATE"));
    private_root(&private);
    let real_day = service_day();
    assert_eq!(
        dof100_native_host::journey::service_day(now_s() + 120).unwrap(),
        real_day
    );
    let file = private.join("native-a072-activities.json");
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
            (now / 1000) as i64
        )
        .unwrap()
        .status,
        200
    );
    let row = store
        .create_character(&owner, &fixture_name(), 2, 1, 50, (now / 1000) as i64)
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
    let connect = || {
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
        assert!(
            client
                .exchange(1, &login)
                .iter()
                .any(|f| f[0] == 1 && op(f) == 1 && f[16] == 1)
        );
        let roster = client.exchange(8, &[]);
        assert!(roster.iter().any(|f| f[0] == 0 && op(f) == 2));
        panel(&roster, None);
        let mut selected = client.select();
        selected.extend(client.ready());
        assert!(selected.iter().any(|f| f[0] == 0
            && op(f) == 23
            && f[15] == 0
            && f.len() >= 23
            && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
            && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
            && f[22] == 1));
        panel(&selected, None);
        client
    };

    let pulse = |client: &mut Client, sql: &mut Conn, shown| {
        let before = capture(sql);
        panel(&client.ready(), shown);
        assert!(before == capture(sql));
        no_coin(&before, &owner, row.id);
        assert_eq!(service_day(), real_day);
    };
    let mut client = connect();
    let baseline = capture(&mut sql);
    no_coin(&baseline, &owner, row.id);
    let (default, _) = default_document();
    assert!(auction(&baseline).is_none_or(|(_, d)| d == default));
    configure(&control, true);
    pulse(&mut client, &mut sql, Some(false));
    pulse(&mut client, &mut sql, None);
    assert!(baseline == capture(&mut sql));
    let before = capture(&mut sql);
    let operation = if auction(&before).is_none() {
        "INSERT"
    } else {
        "UPDATE"
    };
    println!("A072_NATIVE_STAGE:rollback");
    sql.query_drop(format!("CREATE TRIGGER a072_free_fault AFTER {operation} ON cn100_documents FOR EACH ROW BEGIN IF NEW.document_key='auction-mailbox' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated own A072 rollback'; END IF; END")).unwrap();
    let failed = client.exchange(680, &request());
    sql.query_drop("DROP TRIGGER a072_free_fault").unwrap();
    refusal(&failed, "开罐奖励未能保存，请刷新后重试。", Some(false));
    assert!(before == capture(&mut sql));
    assert_eq!(service_day(), real_day);
    println!("A072_NATIVE_STAGE:actual-free");
    let began = now_s();
    let frames = client.exchange(680, &request());
    let after = capture(&mut sql);
    positive(
        &frames,
        Positive {
            prior: &before,
            after: &after,
            owner: &owner,
            row: &row,
            day: real_day,
            began,
            ended: now_s(),
        },
    );
    no_coin(&after, &owner, row.id);
    // Actual monotonic source anti-double window, no injected clock.
    std::thread::sleep(Duration::from_millis(1600));
    assert_eq!(service_day(), real_day);
    refusal(
        &client.exchange(680, &request()),
        "需要土罐的特制金币 ×5，请检查可用数量和道具锁。",
        Some(true),
    );
    assert!(after == capture(&mut sql));
    configure(&control, false);
    refusal(&client.exchange(680, &request()), "商店未开启。", None);
    assert!(after == capture(&mut sql));
    exit(&mut client);
    assert!(after == capture(&mut sql));
    let mut fresh = connect();
    assert!(after == capture(&mut sql));
    configure(&control, true);
    pulse(&mut fresh, &mut sql, Some(true));
    refusal(
        &fresh.exchange(680, &request()),
        "需要土罐的特制金币 ×5，请检查可用数量和道具锁。",
        Some(true),
    );
    assert!(after == capture(&mut sql));
    configure(&control, false);
    exit(&mut fresh);
    assert!(after == capture(&mut sql));
    no_coin(&after, &owner, row.id);
    assert_eq!(service_day(), real_day);
    game.stop();
    assert!(after == capture(&mut sql));
    println!(
        "NATIVE_A072_FREE_WOOD_PASS source_prior_run=52744383634 actual_auth=2 actual_free_commit=1 source_weighted_pool=18 own_unclaimed_mail=1 paid_energy_coin_zero=true rollback=1 used_free_refusal=2 closed_refusal=1 no_other_assets=true"
    );
}
