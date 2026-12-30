//! D097 actual current own Wuling read-only C745 preview parity.
//! Original #710 exact source is actual; no C36, entry, ticket, authority,
//! source-state import, movement or runtime registration.
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    activity_control::ActivityControl,
    auth::{AuthService, PendingLogins},
    auth_http::{HostClock, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    journey::service_day,
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde_json::json;
use std::{
    fs,
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::PathBuf,
    sync::Arc,
    time::Duration,
};
const SOURCE: &str = "fd72e69992bcdf9cf46257469944832420df8a28";
fn generated_hex(s: &str, size: usize) -> bool {
    s.len() == size
        && s.as_bytes()
            .iter()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
}

fn fixture_name() -> NativeEncodedRoleName {
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let name = NativeEncodedRoleName::from_decoded(profile, "五陵预检验").unwrap();
    assert_eq!(name.raw().len(), 10);
    assert!(name.decoded() == "五陵预检验");
    name
}

#[test]
fn native_wuling_preview_fixture_name_preflight() {
    let _ = fixture_name();
}
fn opcode(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
fn key(frame: &[u8], class: u8, op: u16) -> bool {
    frame[0] == class && opcode(frame) == op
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
        assert!(key(&client.frame(), 1, 1));
        client
    }
    fn frame(&mut self) -> Vec<u8> {
        let mut header = [0; 16];
        self.stream.read_exact(&mut header).unwrap();
        let length = u32::from_le_bytes(header[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&length));
        let mut frame = vec![0; length];
        frame[..16].copy_from_slice(&header);
        self.stream.read_exact(&mut frame[16..]).unwrap();
        assert!(matches!(frame[15], 0 | 1));
        if frame[15] == 0 {
            assert!(dof100_wire::checksum(&frame[11..]).to_le_bytes() == frame[7..11]);
        }
        frame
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
    fn exchange(&mut self, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(op, body);
        self.send(637, &[]); // Existing bounded read-only barrier.
        let mut frames = Vec::new();
        for _ in 0..512 {
            let frame = self.frame();
            if key(&frame, 1, 637) {
                return frames;
            }
            frames.push(frame);
        }
        panic!("native read-only barrier missing");
    }
    fn ready(&mut self) -> Vec<Vec<u8>> {
        let frames = self.exchange(1715, &[0; 16]);
        assert!(
            frames
                .iter()
                .any(|f| key(f, 1, 1715) && f[16..] == [1, 0, 0, 0, 0])
        );
        frames
    }
    fn select(&mut self) -> Vec<Vec<u8>> {
        let frames = self.exchange(4, &[0, 0]);
        assert!(frames.iter().any(|f| key(f, 1, 4) && f[16] == 1));
        frames
    }
    fn exit(&mut self) {
        self.send(3, &[0]);
        let ack = self.frame();
        assert!(key(&ack, 1, 3) && ack[16..] == [1, 0, 0, 0, 0]);
        assert!(self.stream.read(&mut [0; 1]).unwrap() == 0);
    }
}

#[derive(PartialEq)]
struct Snapshot {
    world: (i64, String),
    accounts: Vec<String>,
    roles: Vec<String>,
    documents: Vec<(String, i64, String)>,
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
        documents: sql
            .query(
                "SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key",
            )
            .unwrap(),
    }
}
fn day_now() -> i32 {
    service_day((SystemHostClock.unix_millis().unwrap() / 1000) as i64).unwrap()
}

fn configure_closed(control: &ActivityControl) {
    let before = control.read().unwrap();
    let next = before
        .events
        .iter()
        .cloned()
        .map(|mut event| {
            event.enabled = false;
            event
        })
        .collect::<Vec<_>>();
    let updated = control.update(before.revision, false, &next).unwrap();
    assert!(updated.revision == before.revision + 1 && !updated.master_enabled);
    assert!(updated.events.iter().all(|e| !e.enabled));
}

fn location(selected: &[Vec<u8>], ready: &[Vec<u8>], id: u16) {
    assert!(selected.iter().chain(ready).any(|f| key(f, 0, 23)
        && f[15] == 0
        && f.len() == 29
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == id
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
}

const LOW: &str = "达到17级后可前往五陵街道、星罗馆和司天鉴。";
const HIGH: &str = "五陵的选图房间需要95级，子午街可从五陵街道进入。";
const INVALID: &str = "五陵没有这个区域，请从原入口重新移动。";

fn preview(
    client: &mut Client,
    sql: &mut Conn,
    baseline: &Snapshot,
    town: u32,
    area: u8,
    denial: Option<&str>,
    day: i32,
) {
    assert!(*baseline == capture(sql) && day_now() == day);
    // Original source C745 consumes only these preview fields.
    let mut body = [0u8; 17];
    body[..4].copy_from_slice(&town.to_le_bytes());
    body[4] = area;
    body[16] = 3;
    let frames = client.exchange(745, &body);
    let acks = frames
        .iter()
        .enumerate()
        .filter(|(_, f)| key(f, 1, 745))
        .collect::<Vec<_>>();
    let info = frames
        .iter()
        .enumerate()
        .filter(|(_, f)| key(f, 0, 488))
        .collect::<Vec<_>>();
    let expected: &[u8] = if denial.is_some() { &[0, 19, 0] } else { &[1] };
    assert!(acks.len() == 1 && acks[0].1[15] == 0 && &acks[0].1[16..] == expected);
    assert_eq!(info.len(), if denial.is_some() { 2 } else { 0 });
    if let Some(denial) = denial {
        // Independent GB18030 bytes of the exact fixed C# CP54936 strings;
        // do not generate expectations with the production encoder.
        let raw: &[u8] = match denial {
            LOW => &[
                0xb4, 0xef, 0xb5, 0xbd, 0x31, 0x37, 0xbc, 0xb6, 0xba, 0xf3, 0xbf, 0xc9, 0xc7, 0xb0,
                0xcd, 0xf9, 0xce, 0xe5, 0xc1, 0xea, 0xbd, 0xd6, 0xb5, 0xc0, 0xa1, 0xa2, 0xd0, 0xc7,
                0xc2, 0xde, 0xb9, 0xdd, 0xba, 0xcd, 0xcb, 0xbe, 0xcc, 0xec, 0xbc, 0xf8, 0xa1, 0xa3,
            ],
            HIGH => &[
                0xce, 0xe5, 0xc1, 0xea, 0xb5, 0xc4, 0xd1, 0xa1, 0xcd, 0xbc, 0xb7, 0xbf, 0xbc, 0xe4,
                0xd0, 0xe8, 0xd2, 0xaa, 0x39, 0x35, 0xbc, 0xb6, 0xa3, 0xac, 0xd7, 0xd3, 0xce, 0xe7,
                0xbd, 0xd6, 0xbf, 0xc9, 0xb4, 0xd3, 0xce, 0xe5, 0xc1, 0xea, 0xbd, 0xd6, 0xb5, 0xc0,
                0xbd, 0xf8, 0xc8, 0xeb, 0xa1, 0xa3,
            ],
            INVALID => &[
                0xce, 0xe5, 0xc1, 0xea, 0xc3, 0xbb, 0xd3, 0xd0, 0xd5, 0xe2, 0xb8, 0xf6, 0xc7, 0xf8,
                0xd3, 0xf2, 0xa3, 0xac, 0xc7, 0xeb, 0xb4, 0xd3, 0xd4, 0xad, 0xc8, 0xeb, 0xbf, 0xda,
                0xd6, 0xd8, 0xd0, 0xc2, 0xd2, 0xc6, 0xb6, 0xaf, 0xa1, 0xa3,
            ],
            _ => unreachable!(),
        };
        assert!(acks[0].0 < info[0].0 && info[0].0 < info[1].0);
        for ((_, frame), mode) in info.into_iter().zip([2u8, 3]) {
            let mut expected = vec![mode];
            expected.extend((raw.len() as u32).to_le_bytes());
            expected.extend(raw);
            assert!(frame[15] == 0 && frame[16..] == expected);
        }
    }
    assert!(!frames.iter().any(|f| matches!(
        (f[0], opcode(f)),
        (0, 23 | 24 | 28 | 29 | 14 | 99) | (1, 36 | 15 | 16)
    )));
    assert!(*baseline == capture(sql) && day_now() == day);
}

#[test]
#[ignore = "isolated own actual TCP only after #710 source proof; no imported state"]
fn actual_native_own_wuling_preview() {
    let env = |key| std::env::var(key).expect("generated isolated fixture required");
    assert_eq!(env("SOURCE_COMMIT"), SOURCE);
    assert_eq!(
        env("D097_WULING_SOURCE_HEAD"),
        "f301c0b2935c3561f9c17705ff5352724f7aeb1b"
    );
    assert_eq!(env("D097_WULING_SOURCE_RUN"), "52777966052");
    assert_eq!(env("D097_WULING_SOURCE_JOB"), "163359227057");
    assert!(generated_hex(&env("RUST_COMMIT"), 40));
    let day = day_now();
    let database = env("D097_WULING_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_d097_wuling_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = env("RUST_AUTH_TEST_USER");
    assert!(
        user.strip_prefix("audit_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let db_password = env("RUST_AUTH_TEST_PASSWORD");
    let owner = env("D097_WULING_OWNER");
    let password = env("D097_WULING_PASSWORD");
    let mac = env("D097_WULING_MAC");
    assert!(
        generated_hex(&db_password, 48) && generated_hex(&password, 48) && generated_hex(&mac, 12)
    );
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    let private = PathBuf::from(env("D097_WULING_PRIVATE"));
    let root = PathBuf::from(env("RUNNER_TEMP"));
    let suffix = private
        .file_name()
        .and_then(|v| v.to_str())
        .and_then(|v| v.strip_prefix("wuling-preview-native-"))
        .expect("private generated native directory");
    assert!(
        root.is_absolute()
            && private.is_absolute()
            && private.parent() == Some(root.as_path())
            && suffix.len() == 6
            && suffix.bytes().all(|v| v.is_ascii_alphanumeric())
    );
    assert!(
        fs::symlink_metadata(&root).is_ok_and(|m| m.file_type().is_dir())
            && fs::canonicalize(&root).is_ok_and(|p| p == root)
            && fs::symlink_metadata(&private).is_ok_and(|m| {
                use std::os::unix::fs::PermissionsExt;
                m.file_type().is_dir() && m.permissions().mode() & 0o777 == 0o700
            })
            && fs::canonicalize(&private).is_ok_and(|p| p == private)
    );
    let activity_file = private.join("native-activities.json");
    assert!(!activity_file.exists());
    let control = ActivityControl::new(&activity_file);
    configure_closed(&control);
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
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
            .user(Some(user))
            .pass(Some(db_password)),
    )
    .unwrap();
    let empty = capture(&mut sql);
    assert!(empty.accounts.is_empty() && empty.roles.is_empty());
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let now = SystemHostClock.unix_millis().unwrap();
    assert!(
        auth.register(
            &serde_json::to_vec(&json!({"account":owner,"password":password})).unwrap(),
            (now / 1000) as i64
        )
        .unwrap()
        .status
            == 200
    );
    let row = store
        .create_character(&owner, &fixture_name(), 2, 1, 50, (now / 1000) as i64)
        .unwrap()
        .unwrap();
    assert!((row.level, row.job, row.slot) == (1, 2, 0) && row.account_id == owner);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock_and_activity_file(
        listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(SystemHostClock),
        Some(activity_file),
    )
    .unwrap();
    let join = || {
        assert!(
            auth.login(
                &serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac}))
                    .unwrap(),
                SystemHostClock.unix_millis().unwrap()
            )
            .unwrap()
            .status
                == 200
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
                .any(|f| key(f, 1, 1) && f[16] == 1)
        );
        assert!(client.exchange(8, &[]).iter().any(|f| key(f, 0, 2)));
        client
    };

    println!("NATIVE_D097_WULING_STAGE:first-auth");
    let mut client = join();
    let selected = client.select();
    let before_ready = capture(&mut sql);
    let ready = client.ready();
    location(&selected, &ready, row.id);
    let baseline = capture(&mut sql);
    assert!(before_ready == baseline && baseline.accounts.len() == 1 && baseline.roles.len() == 1);
    let physical: CharacterRecord = serde_json::from_str(&baseline.roles[0]).unwrap();
    assert!(
        (
            physical.id,
            physical.account_id.as_str(),
            physical.slot,
            physical.level,
            physical.job
        ) == (row.id, owner.as_str(), 0, 1, 2)
    );
    assert_eq!(physical.state().unwrap()["grow_type"], 1);
    println!("NATIVE_D097_WULING_STAGE:gate-preview");
    preview(&mut client, &mut sql, &baseline, 117, 0, None, day);
    println!("NATIVE_D097_WULING_STAGE:level-area-refusals");
    for (town, area, text) in [
        (117, 1, LOW),
        (117, 2, LOW),
        (117, 4, LOW),
        (117, 3, HIGH),
        (117, 5, INVALID),
        (121, 0, LOW),
        (122, 0, LOW),
    ] {
        preview(
            &mut client,
            &mut sql,
            &baseline,
            town,
            area,
            Some(text),
            day,
        );
    }
    preview(&mut client, &mut sql, &baseline, 117, 0, None, day);
    client.exit();
    assert!(baseline == capture(&mut sql));
    println!("NATIVE_D097_WULING_STAGE:fresh-auth");
    let mut fresh = join();
    let selected = fresh.select();
    let ready = fresh.ready();
    location(&selected, &ready, row.id);
    assert!(baseline == capture(&mut sql));
    preview(&mut fresh, &mut sql, &baseline, 117, 0, None, day);
    preview(&mut fresh, &mut sql, &baseline, 117, 3, Some(HIGH), day);
    fresh.exit();
    assert!(baseline == capture(&mut sql));
    game.stop();
    assert!(baseline == capture(&mut sql) && day_now() == day);
    println!(
        "NATIVE_D097_WULING_PREVIEW_PASS real_auth=2 current_gate_preview=3 exact_level_area_denials=8 fresh_same_owner=1 whole_physical_zero=true no_move_no_entry=true"
    );
}
