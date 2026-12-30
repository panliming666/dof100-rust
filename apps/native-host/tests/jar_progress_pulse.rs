//! A068: actual ordinary closed-ready owner pulse only. The source proof
//! passes the original default N538 in this run's private receipt. No active
//! selection-day mutation, fragment, claim, mail, reward or event admission.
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
    fn select(&mut self) -> Vec<Vec<u8>> {
        let frames = self.exchange(4, &[0, 0]);
        assert!(frames.iter().any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1));
        frames
    }
}
fn panel(frames: &[Vec<u8>], expected: Option<&[u8]>) {
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 1340 | 1565 | 1198))
    );
    let status: Vec<_> = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 538)
        .collect();
    assert_eq!(status.len(), usize::from(expected.is_some()));
    if let Some(body) = expected {
        assert_eq!(status[0][15], 0);
        assert_eq!(&status[0][16..], body);
    }
}
fn actual_source_body() -> Vec<u8> {
    let raw = std::fs::read(std::env::var("CSHARP_JAR_PROGRESS_PULSE_JSON").unwrap()).unwrap();
    assert!(raw.len() <= 200_000);
    assert_eq!(
        format!("{:x}", Sha256::digest(&raw)),
        std::env::var("CSHARP_JAR_PROGRESS_PULSE_SHA256").unwrap()
    );
    let source: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(
        source["Scope"],
        "original-owned-jar-default-ready-read-only"
    );
    assert_eq!(source["ActualSourceTcp"], true);
    assert_eq!(source["AuthenticReadyOwner"], true);
    assert_eq!(source["RoleLevel"], 1);
    let rows = source["Pulses"].as_array().unwrap();
    assert_eq!(rows.len(), 7);
    let cases = [
        ("closed-pulse", false),
        ("enabled-pulse", true),
        ("repeat-pulse", false),
        ("same-active-revision", false),
        ("closed-again-pulse", false),
        ("reopened-pulse", true),
        ("final-close-pulse", false),
    ];
    let mut exact = None;
    let mut expected_same = rows[2]["Profile"].clone();
    expected_same["Revision"] = json!(expected_same["Revision"].as_i64().unwrap() + 1);
    assert_eq!(rows[3]["Profile"], expected_same);
    assert_eq!(rows[2]["ServiceDay"], rows[3]["ServiceDay"]);
    for (row, (name, visible)) in rows.iter().zip(cases) {
        assert_eq!(row["Label"], name);
        assert_eq!(row["NoWrite"], true);
        assert_eq!(row["NoFragment"], true);
        if visible {
            let body: Vec<u8> = serde_json::from_value(row["Body"].clone()).unwrap();
            assert_eq!(body.len(), 41);
            if let Some(old) = exact.as_ref() {
                assert_eq!(old, &body);
            } else {
                exact = Some(body);
            }
        } else {
            assert!(row["Body"].is_null());
        }
    }
    exact.expect("two actual original source panel samples")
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
            entry.enabled = enabled && entry.id == 143;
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
    assert_eq!(next.enabled(143), enabled);
    assert!(next.events.iter().all(|e| !e.enabled || e.id == 143));
}

#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_own_jar_progress_ready_pulse_read_only() {
    let env = |key| std::env::var(key).unwrap();
    let database = env("A068_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a068_native_")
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
    let owner = env("A068_NATIVE_OWNER");
    let password = env("A068_NATIVE_PASSWORD");
    let mac = env("A068_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A068_NATIVE_PRIVATE"));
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
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let name = dof100_domain::native_encoded_name::NativeEncodedRoleName::from_decoded(
        profile,
        "袖珍罐进度见证",
    )
    .unwrap();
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
    let source_body = actual_source_body();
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
        panel(&roster, None);
        client
    };
    let mut client = join();
    panel(&client.select(), None);
    panel(&client.ready(), None);
    let before = capture(&mut sql);
    let actual_owner = store.account_snapshot(&owner).unwrap();
    assert_eq!(actual_owner.characters.len(), 1);
    let selected = &actual_owner.characters[0];
    assert_eq!(
        (selected.id, selected.level, &selected.account_id),
        (row.id, 1, &owner)
    );
    let selected_state = selected.state().unwrap();
    assert!(
        selected_state["inventory"]
            .as_array()
            .unwrap()
            .iter()
            .all(|item| item[1].as_i64() != Some(490026290))
    );
    let materials = dof100_native_host::adventure_account::normalized_account(
        actual_owner
            .globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&owner)),
        (SystemHostClock.unix_millis().unwrap() / 1000) as i64,
    )
    .unwrap();
    assert_eq!(materials["Materials"]["Festival"]["JarFragment"], 0);
    let unchanged_default_jar = |image: &Snapshot| {
        image.docs.iter().find(|(key,_,_)|key=="auction-mailbox").is_none_or(|(_,_,raw)|{
            let doc:Value=serde_json::from_str(raw).unwrap();
            doc.get("Festivals").and_then(|f|f.get(&owner)).and_then(|account|account.get("Jar03")).is_none_or(|book|
                *book==json!({"Day":0,"Today":0,"ThisWeek":0,"FatigueWeek":0,"Fatigue":0,"Total":0,"Claimed":0,"Recipients":null,"Entry":0,"Character":0}))
        })
    };
    assert!(unchanged_default_jar(&before));
    let day = dof100_native_host::journey::service_day(
        (SystemHostClock.unix_millis().unwrap() / 1000) as i64,
    )
    .unwrap();
    let pulse = |client: &mut Client, sql: &mut Conn, expected| {
        let frames = client.ready();
        panel(&frames, expected);
        no_activity_visibility_change(&frames);
        assert!(
            before == capture(sql),
            "physical current owner snapshot changed"
        );
    };
    pulse(&mut client, &mut sql, None);
    configure(&control, true);
    pulse(&mut client, &mut sql, Some(source_body.as_slice()));
    pulse(&mut client, &mut sql, None);
    configure(&control, true);
    pulse(&mut client, &mut sql, None);
    configure(&control, false);
    pulse(&mut client, &mut sql, None);
    configure(&control, true);
    pulse(&mut client, &mut sql, Some(source_body.as_slice()));
    configure(&control, false);
    pulse(&mut client, &mut sql, None);
    assert!(unchanged_default_jar(&capture(&mut sql)));
    fn exit(client: &mut Client) {
        client.send(3, &[0]);
        let ack = client.frame();
        assert_eq!((ack[0], op(&ack)), (1, 3));
        assert_eq!(ack[16..], [1, 0, 0, 0, 0]);
        let mut byte = [0; 1];
        assert_eq!(client.stream.read(&mut byte).unwrap(), 0);
    }
    exit(&mut client);
    drop(client);
    let mut fresh = join();
    panel(&fresh.select(), None);
    panel(&fresh.ready(), None);
    // Initial active C4 is unsupported even if the operator closes before
    // the first C1715. The original source active entering path can save Day.
    // No fabricated prior closed-ready baseline may be acquired by this role.
    configure(&control, true);
    panel(&fresh.exchange(7, &[]), None);
    panel(&fresh.select(), None);
    let active_before = capture(&mut sql);
    // Actual invalid roster index cannot erase this selected owner's prior
    // unverified active C4 marker. The existing failure keeps row/phase.
    let refused = fresh.exchange(4, &[1, 0]);
    assert!(
        refused
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16..] == [0, 20, 0])
    );
    panel(&refused, None);
    assert!(active_before == capture(&mut sql));
    configure(&control, false);
    let frames = fresh.ready();
    panel(&frames, None);
    no_activity_visibility_change(&frames);
    assert!(
        active_before == capture(&mut sql),
        "unsupported active C4 then closed ready wrote a book"
    );
    configure(&control, true);
    panel(&fresh.ready(), None);
    assert!(
        active_before == capture(&mut sql),
        "unverified initial active role gained a projection"
    );
    configure(&control, false);
    panel(&fresh.ready(), None);
    assert!(active_before == capture(&mut sql));
    // Only a new actual closed role selection can restore the known
    // closed-ready read-only scope; no old selection marker is reused.
    panel(&fresh.exchange(7, &[]), None);
    panel(&fresh.select(), None);
    panel(&fresh.ready(), None);
    let reset_before = capture(&mut sql);
    configure(&control, true);
    let frames = fresh.ready();
    panel(&frames, Some(source_body.as_slice()));
    no_activity_visibility_change(&frames);
    assert!(
        reset_before == capture(&mut sql),
        "new closed-ready selection projection wrote a book"
    );
    configure(&control, false);
    panel(&fresh.ready(), None);
    assert!(reset_before == capture(&mut sql));
    assert!(unchanged_default_jar(&capture(&mut sql)));
    assert_eq!(
        day,
        dof100_native_host::journey::service_day(
            (SystemHostClock.unix_millis().unwrap() / 1000) as i64
        )
        .unwrap()
    );
    exit(&mut fresh);
    drop(fresh);
    game.stop();
    println!(
        "NATIVE_JAR_PROGRESS_READY_PULSE_PASS actual_auth=2 source_exact=2 ready_pulses=7 n538_absent=5 same_active_revision_absent=1 no_general_n108=true no_player_write=true active_c4_invalid_reselect_retained=true active_c4_closed_before_ready_denied=true fresh_closed_reset_exact=1 no_claim_fragment_reward=true"
    );
}
