//! Actual #824 natural Lv20 fresh owner, then fixed source #834 sequential earned rewards.
//! No seeded level, assets, current member, or receipt; no attachment claim.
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
            entry.enabled = enabled && entry.id == 2107;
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
    assert_eq!(next.enabled(2107), enabled);
    assert!(
        next.events
            .iter()
            .all(|e| e.enabled == (enabled && e.id == 2107))
    );
    assert!(next.events.iter().any(|e| e.id == 2403 && !e.enabled));
    let song = next.events.iter().find(|e| e.id == 2107).unwrap();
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
fn native_natural20_returned_reward_name_preflight() {
    let _ = fixture_name();
}

#[test]
#[ignore = "generated isolated MySQL and actual native owner TCP; targeted Actions only"]
fn actual_native_natural20_returned_sequential_reward() {
    let env = |key| std::env::var(key).unwrap();
    assert_eq!(
        env("A022_NATURAL20_SOURCE_HEAD"),
        "8c7a090ffe19285cdc2a7e05afb98f88c6411396"
    );
    assert_eq!(env("A022_NATURAL20_SOURCE_RUN"), "52983761877");
    assert_eq!(env("A022_NATURAL20_SOURCE_JOB"), "164049049745");
    assert_eq!(
        env("A020_PRIOR_CONFIRM_ACTUAL_HEAD"),
        "859168e3e2567fe09960e8d897e66d285c7efda1"
    );
    assert_eq!(env("A020_PRIOR_CONFIRM_ACTUAL_RUN"), "52918286401");
    assert_eq!(env("A020_PRIOR_CONFIRM_ACTUAL_JOB"), "163832014483");
    assert_eq!(
        env("A021_PRIOR_ENTRY_ACTUAL_HEAD"),
        "f01b7a048020963737211f65d2da8c3ec0c4bad9"
    );
    assert_eq!(env("A021_PRIOR_ENTRY_ACTUAL_RUN"), "52924058720");
    assert_eq!(env("A021_PRIOR_ENTRY_ACTUAL_JOB"), "163850812074");
    assert_eq!(
        env("A021_FIRST_CLEAR_SOURCE_HEAD"),
        "a6259b675b4c726d4ff1c24c9cfaed06b450899c"
    );
    assert_eq!(env("A021_FIRST_CLEAR_SOURCE_RUN"), "52891468830");
    assert_eq!(env("A021_FIRST_CLEAR_SOURCE_JOB"), "163744234826");
    assert_eq!(
        env("A022_PRIOR_CLEAR_ACTUAL_HEAD"),
        "d08d43bb9586462c3b6c056b539ab6685af254db"
    );
    assert_eq!(env("A022_PRIOR_CLEAR_ACTUAL_RUN"), "52927936127");
    assert_eq!(env("A022_PRIOR_CLEAR_ACTUAL_JOB"), "163863436756");
    assert_eq!(
        env("A022_NEXT_CLEAR_SOURCE_HEAD"),
        "ba8e1cb5c6b894f648af87ed7d177c7b33f0e3d8"
    );
    assert_eq!(env("A022_NEXT_CLEAR_SOURCE_RUN"), "52893565534");
    assert_eq!(env("A022_NEXT_CLEAR_SOURCE_JOB"), "163751196811");
    assert_eq!(
        env("A022_9502_SOURCE_HEAD"),
        "0755139800821dca0b5b28ca108ea97cdc20cb74"
    );
    assert_eq!(env("A022_9502_SOURCE_RUN"), "52921722084");
    assert_eq!(env("A022_9502_SOURCE_JOB"), "163843189003");
    assert_eq!(
        env("A022_9507_ACTUAL_HEAD"),
        "e4de54a56ab9ca0b1c3c68795858a639478409d6"
    );
    assert_eq!(env("A022_9507_ACTUAL_RUN"), "52935135925");
    assert_eq!(env("A022_9507_ACTUAL_JOB"), "163887304265");
    assert_eq!(
        env("A022_9503_SOURCE_HEAD"),
        "e31f4b221a85942dd83fa917d325ee4566e0baa4"
    );
    assert_eq!(env("A022_9503_SOURCE_RUN"), "52923497769");
    assert_eq!(env("A022_9503_SOURCE_JOB"), "163848979190");
    assert_eq!(
        env("A022_9502_ACTUAL_HEAD"),
        "4511f4678c4718f7635bd6fd9f3dff3b0d561a69"
    );
    assert_eq!(env("A022_9502_ACTUAL_RUN"), "52940063257");
    assert_eq!(env("A022_9502_ACTUAL_JOB"), "163903772420");
    let database = env("A022_NEXT_9503_NATIVE_DATABASE");
    assert!(
        database
            .strip_prefix("dnf100_a022_next_9503_")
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
    let owner = env("A022_NEXT_9503_NATIVE_OWNER");
    let password = env("A022_NEXT_9503_NATIVE_PASSWORD");
    let mac = env("A022_NEXT_9503_NATIVE_MAC");
    assert!(
        owner
            .strip_prefix("fixture_")
            .is_some_and(|s| generated_hex(s, 12))
    );
    assert!(generated_hex(&password, 48) && generated_hex(&mac, 12));
    let private = PathBuf::from(env("A022_NEXT_9503_NATIVE_PRIVATE"));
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
        .and_then(|s| s.strip_prefix("a022-next-9503-native-"))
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
    assert_eq!(
        env("A032_PRIOR_ZERO_SOURCE_ACTUAL_HEAD"),
        "a3b6424d318c96f2e597dfdcf192ccf0519abc95"
    );
    assert_eq!(env("A032_PRIOR_ZERO_SOURCE_ACTUAL_RUN"), "52780790484");
    assert_eq!(env("A032_PRIOR_ZERO_SOURCE_ACTUAL_JOB"), "163368867294");
    assert_eq!(
        env("A032_NATURAL_LV2_SOURCE_PROGRAM"),
        "d169b51ee62e9f1a60cf975a8b4f3eb3d7506bd3"
    );
    assert_eq!(
        env("A030_NATURAL_LV2_PRIOR_NATIVE_HEAD"),
        "0e438c4f7e82b9b770faeaa94e3bb947146345c5"
    );
    assert_eq!(env("A030_NATURAL_LV2_PRIOR_NATIVE_RUN"), "52909316289");
    assert_eq!(env("A030_NATURAL_LV2_PRIOR_NATIVE_JOB"), "163802657414");
    assert_eq!(
        env("A030_NATURAL_LV2_SOURCE_HEAD"),
        "ee6c852215e6d100ddbd96bd52ca6a5222da1bed"
    );
    assert_eq!(env("A030_NATURAL_LV2_SOURCE_RUN"), "52889186824");
    assert_eq!(env("A030_NATURAL_LV2_SOURCE_JOB"), "163736752163");
    assert_eq!(
        env("A019_NATURAL_LV2_WELCOME_ACTUAL_HEAD"),
        "6a2a8dbdb41ca3b3898b0ece1daf1ce089549bfe"
    );
    assert_eq!(env("A019_NATURAL_LV2_WELCOME_ACTUAL_RUN"), "52912611476");
    assert_eq!(env("A019_NATURAL_LV2_WELCOME_ACTUAL_JOB"), "163813413304");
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
    let natural = own_job2(&capture(&mut sql), &owner, row.id);
    let ns = natural.state().unwrap();
    assert_eq!(natural.level, 2);
    assert_eq!(ns["tutorial_finished"], true);
    assert_eq!(ns["exp"], 1000);
    assert_eq!(natural.effective_experience().unwrap(), 1000);
    assert_eq!(ns["grow_type"], 1);
    assert!(ns.get("cera").is_none_or(|v| v.as_i64() == Some(0)));
    for k in ["accepted_quests", "completed_quests"] {
        assert!(ns[k].as_array().is_none_or(Vec::is_empty));
    }
    let baseline = capture(&mut sql);
    assert_eq!((baseline.accounts.len(), baseline.roles.len()), (1, 1));
    let account: Value = serde_json::from_str(&baseline.accounts[0]).unwrap();
    assert!(account["Id"].as_str() == Some(owner.as_str()));
    let g: Value = serde_json::from_str(&baseline.world.1).unwrap();
    assert!(g["BladeSong"].as_object().unwrap().is_empty());
    let wallet = g["AccountCera"].as_object().unwrap();
    let adventure = g["AdventureAccounts"].as_object().unwrap();
    assert!(
        wallet.len() == 1 && wallet.get(&owner).and_then(Value::as_i64) == Some(0),
        "NATIVE_A032_NATURAL_LV2_PRIOR_WALLET_NOT_OWN_ZERO"
    );
    assert!(
        adventure.len() == 1
            && adventure
                .get(&owner)
                .is_some_and(|own| own["LoginDay"] == day && own["LoginDays"] == 1),
        "NATIVE_A032_NATURAL_LV2_PRIOR_ADVENTURE_NOT_DAY1"
    );
    fn exit(c: &mut Client) {
        c.send(3, &[0]);
        let f = c.frame();
        assert_eq!((f[0], op(&f)), (1, 3));
        assert_eq!(&f[16..], &[1, 0, 0, 0, 0]);
        let mut one = [0u8];
        assert_eq!(c.stream.read(&mut one).unwrap(), 0);
    }
    exit(&mut client);
    drop(client);
    assert!(capture(&mut sql) == baseline);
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
    assert!(job2_ack(&fresh.exchange(1, &login), 1));
    assert!(job2_notices(&fresh.exchange(8, &[]), 2) > 0);
    assert!(capture(&mut sql) == baseline);
    configure(&control, true);
    assert!(capture(&mut sql) == baseline);
    let began = (SystemHostClock.unix_millis().unwrap() / 1000) as i64;
    response(&fresh.exchange(681, &request(0)), true);
    let ended = (SystemHostClock.unix_millis().unwrap() / 1000) as i64;
    let after = capture(&mut sql);
    first_registration(&baseline, &after, &owner, row.id, began, ended);
    let welcome_start = (SystemHostClock.unix_millis().unwrap() / 1000) as i64;
    welcome_select(&mut fresh, row.id, true, true, false, &mut sql);
    let retained = capture(&mut sql);
    verify_welcome(
        &after,
        &retained,
        &owner,
        row.id,
        welcome_start,
        (SystemHostClock.unix_millis().unwrap() / 1000) as i64,
    );
    let confirmed_frames = fresh.exchange(1593, &[1]);
    let replies: Vec<_> = confirmed_frames
        .iter()
        .filter(|f| (f[0] == 1 && op(f) == 1593) || (f[0] == 0 && matches!(op(f), 1605 | 2 | 1606)))
        .collect();
    assert_eq!(
        replies.iter().map(|f| (f[0], op(f))).collect::<Vec<_>>(),
        [(1, 1593), (0, 1605), (0, 2), (0, 2), (0, 1606)]
    );
    assert_eq!(plain_body(replies[0], 1), [1]);
    assert_eq!(plain_body(replies[1], 14), confirmed_prompt());
    let summary = decoded_actor_body(replies[2]);
    assert_eq!(i32::from_le_bytes(summary[95..99].try_into().unwrap()), 100);
    assert_eq!(
        u16::from_le_bytes(summary[145..147].try_into().unwrap()),
        row.id
    );
    let name_len = u32::from_le_bytes(summary[147..151].try_into().unwrap()) as usize;
    assert_eq!(&summary[151 + name_len..154 + name_len], &[2, 1, 2]);
    let detail = decoded_actor_body(replies[3]);
    assert_eq!(
        u16::from_le_bytes(detail[26..28].try_into().unwrap()),
        row.id
    );
    assert_eq!(plain_body(replies[4], 12), [0; 12]);
    let profile = dof100_domain::native_encoded_name::VerifiedNativeNameProfile::require(
        dof100_domain::native_encoded_name::VERIFIED_NATIVE_NAME_PROFILE_ID,
    )
    .unwrap();
    let text = profile
        .encode_text("成长加速 · 已转换。请重新打开当前等级的地下城选图，若提示转职请先完成转职。")
        .unwrap();
    let mut expected_notice = vec![2];
    expected_notice.extend((text.len() as u32).to_le_bytes());
    expected_notice.extend(text);
    let messages: Vec<_> = confirmed_frames
        .iter()
        .enumerate()
        .filter(|(_, f)| f[0] == 0 && op(f) == 488)
        .collect();
    assert_eq!(messages.len(), 1);
    assert!(
        messages[0].0
            > confirmed_frames
                .iter()
                .position(|f| f[0] == 0 && op(f) == 1606)
                .unwrap()
    );
    assert_eq!(
        plain_body(messages[0].1, expected_notice.len()),
        expected_notice
    );

    let confirmed = capture(&mut sql);
    assert_eq!(confirmed.world.0, retained.world.0 + 1);
    assert!(
        confirmed.accounts == retained.accounts
            && confirmed.roles == retained.roles
            && confirmed.docs == retained.docs
    );
    let mut expected: Value = serde_json::from_str(&retained.world.1).unwrap();
    let member = &mut expected["BladeSong"][&owner];
    assert_eq!(member["Revision"], 3);
    assert_eq!(member["InitialLevel"], 2);
    assert_eq!(member["AccelerationConfirmed"], false);
    member["Revision"] = json!(4);
    member["AccelerationConfirmed"] = json!(true);
    assert!(expected == serde_json::from_str::<Value>(&confirmed.world.1).unwrap());
    configure(&control, false);
    assert!(capture(&mut sql) == confirmed);
    exit(&mut fresh);
    drop(fresh);
    assert!(capture(&mut sql) == confirmed);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac})).unwrap(),
            SystemHostClock.unix_millis().unwrap()
        )
        .unwrap()
        .status,
        200
    );
    let mut reopened = Client::connect(address);
    reopened.send(585, &[&[0; 8][..], mac.as_bytes()].concat());
    assert!(job2_ack(&reopened.exchange(1, &login), 1));
    assert!(job2_notices(&reopened.exchange(8, &[]), 2) > 0);
    assert!(capture(&mut sql) == confirmed);
    welcome_select(&mut reopened, row.id, false, false, true, &mut sql);
    assert!(capture(&mut sql) == confirmed);
    configure(&control, true);
    welcome_return(&mut reopened, &mut sql, &confirmed);
    welcome_select(&mut reopened, row.id, true, false, true, &mut sql);
    assert!(capture(&mut sql) == confirmed);
    let actual_entry_prior = capture(&mut sql);
    assert!(actual_entry_prior == confirmed);
    let physical_before = own_job2(&actual_entry_prior, &owner, row.id);
    assert_eq!(physical_before.level, 2);
    assert_eq!(physical_before.effective_experience().unwrap(), 1000);
    let state_before = physical_before.state().unwrap();
    assert_eq!(state_before["fatigue"], 156);
    assert_eq!(state_before["tutorial_finished"], true);

    let one = |frames: &[Vec<u8>], class: u8, opcode: u16, expected: &[u8]| {
        let rows = frames
            .iter()
            .filter(|f| f[0] == class && op(f) == opcode)
            .collect::<Vec<_>>();
        assert_eq!(rows.len(), 1);
        assert_eq!(plain_body(rows[0], expected.len()), expected);
    };
    let no_result = |frames: &[Vec<u8>]| {
        assert!(
            !frames
                .iter()
                .any(|f| f[0] == 0 && matches!(op(f), 31 | 34 | 35 | 38))
        );
    };

    let selector = reopened.exchange(15, &[]);
    one(&selector, 1, 15, &[1, 1, 0]);
    one(&selector, 0, 27, &[0; 47]);
    assert!(capture(&mut sql) == actual_entry_prior);

    let mut choice = 9501u32.to_le_bytes().to_vec();
    choice.push(2);
    let entry_before_ms = SystemHostClock.unix_millis().unwrap();
    let entered = reopened.exchange(16, &choice);
    let mut ack = vec![1, 3];
    ack.extend(row.id.to_le_bytes());
    one(&entered, 1, 16, &ack);
    let mut info28 = [0u8; 38];
    info28[..4].copy_from_slice(&9501u32.to_le_bytes());
    info28[4] = 2;
    info28[8] = 2;
    info28[10] = 255;
    info28[11] = 255;
    info28[16] = 12;
    info28[20..24].fill(255);
    one(&entered, 0, 28, &info28);
    // Independent fixed source expectation; not a runtime map registration.
    let mut first29 = [0u8; 67];
    first29[3..7].copy_from_slice(&523124044u32.to_le_bytes());
    first29[7] = 2;
    first29[9] = 1;
    first29[13] = 1;
    first29[14..18].copy_from_slice(&310307u32.to_le_bytes());
    first29[18] = 2;
    for (i, id) in [402u16, 403].into_iter().enumerate() {
        let p = 19 + 22 * i;
        first29[p + 2..p + 6].copy_from_slice(&(i as u32).to_le_bytes());
        first29[p + 6..p + 8].copy_from_slice(&id.to_le_bytes());
        first29[p + 8..p + 12].copy_from_slice(&1u32.to_le_bytes());
        first29[p + 12] = 1;
        first29[p + 16] = 255;
    }
    first29[66] = 255;
    one(&entered, 0, 29, &first29);
    let mut fatigue36 = [0u8; 10];
    fatigue36[0] = 3;
    fatigue36[2] = 156;
    one(&entered, 0, 36, &fatigue36);
    no_result(&entered);
    let paid = capture(&mut sql);
    assert_eq!(paid.world.0, actual_entry_prior.world.0 + 1);
    assert!(
        paid.world.1 == actual_entry_prior.world.1
            && paid.accounts == actual_entry_prior.accounts
            && paid.docs == actual_entry_prior.docs
    );
    let paid_row = own_job2(&paid, &owner, row.id);
    let mut paid_state = state_before.clone();
    paid_state["fatigue"] = json!(153);
    assert_eq!(paid_row.state().unwrap(), paid_state);
    let mut paid_header = physical_before.clone();
    paid_header.state_json = paid_row.state_json.clone();
    assert!(paid_header == paid_row);

    let load = reopened.exchange(37, &[]);
    one(&load, 1, 37, &[1]);
    one(&load, 0, 30, &[0; 5]);
    one(&load, 0, 36, &fatigue36);
    no_result(&load);
    assert!(capture(&mut sql) == paid);

    // Fixed original #746 true source rooms/11 enemies, no intermediate
    // experience, wear or drop. The normal paid run above is actual.
    let maps = [310307u32, 310308, 310309];
    let codes: [&[u32]; 3] = [&[1, 1], &[1, 2, 1, 1, 2], &[2, 107000903, 14, 14]];
    let starts = [402u16, 404, 409];
    let exp37 = |level: u8, total: u64, sp: u16| {
        let mut body = vec![0u8; 91];
        body[0] = level;
        body[1..9].copy_from_slice(&total.to_le_bytes());
        body[13..15].copy_from_slice(&sp.to_le_bytes());
        body[15..17].copy_from_slice(&sp.to_le_bytes());
        body
    };
    let mut kills = 0usize;
    let mut notices = 0usize;
    for room in 0..3 {
        if room > 0 {
            let moved = reopened.exchange(45, &[room as u8, 0]);
            one(&moved, 1, 45, &[1]);
            let n = codes[room].len();
            let mut room29 = vec![0u8; 23 + 22 * n];
            room29[0] = room as u8;
            room29[3..7].copy_from_slice(&523124044u32.to_le_bytes());
            room29[7] = 2;
            room29[9] = 1;
            room29[13] = 1;
            room29[14..18].copy_from_slice(&maps[room].to_le_bytes());
            room29[18] = n as u8;
            for j in 0..n {
                let at = 19 + 22 * j;
                let id = starts[room] + j as u16;
                room29[at + 2..at + 6].copy_from_slice(&(j as u32).to_le_bytes());
                room29[at + 6..at + 8].copy_from_slice(&id.to_le_bytes());
                room29[at + 8..at + 12].copy_from_slice(&codes[room][j].to_le_bytes());
                room29[at + 12] = 1;
                room29[at + 13] = if room == 2 && j == 1 { 3 } else { 0 };
                room29[at + 16] = 255;
            }
            *room29.last_mut().unwrap() = 255;
            one(&moved, 0, 29, &room29);
            one(&moved, 0, 36, &fatigue36);
            no_result(&moved);
            assert!(capture(&mut sql) == paid);
            let loaded = reopened.exchange(37, &[]);
            one(&loaded, 1, 37, &[1]);
            one(&loaded, 0, 30, &[0; 5]);
            one(&loaded, 0, 36, &fatigue36);
            no_result(&loaded);
            assert!(capture(&mut sql) == paid);
        }
        for j in 0..codes[room].len() {
            // Only current real original actor whose full body was seen in
            // the actual loaded room; no synthetic actor or source state.
            let id = starts[room] + j as u16;
            let result = reopened.exchange(39, &u32::from(id).to_le_bytes());
            let mut ground = [0u8; 9];
            ground[..2].copy_from_slice(&id.to_le_bytes());
            ground[6] = 255;
            one(&result, 0, 38, &ground);
            one(&result, 0, 37, &exp37(2, 1000, 30));
            assert!(
                !result
                    .iter()
                    .any(|f| f[0] == 0 && matches!(op(f), 14 | 34 | 35))
            );
            let terminal = room == 2 && j + 1 == codes[room].len();
            assert_eq!(job2_notices(&result, 31), usize::from(terminal));
            if terminal {
                one(&result, 0, 31, &[0]);
                notices += 1;
            }
            kills += 1;
            assert!(capture(&mut sql) == paid);
        }
    }
    assert_eq!((kills, notices), (11, 1));
    let settled_frames = reopened.exchange(46, &[0; 16]);
    let mut result34 = settled_frames.iter().filter(|f| f[0] == 0 && op(f) == 34);
    let actual34 = plain_body(result34.next().expect("actual result34"), 16);
    assert!(result34.next().is_none());
    let elapsed = u32::from_le_bytes(actual34[1..5].try_into().unwrap());
    assert!(
        u64::from(elapsed)
            <= SystemHostClock
                .unix_millis()
                .unwrap()
                .saturating_sub(entry_before_ms)
    );
    let mut expected34 = [0u8; 16];
    expected34[1..5].copy_from_slice(&elapsed.to_le_bytes());
    expected34[7] = 1;
    expected34[8] = 1;
    expected34[9..11].copy_from_slice(&row.id.to_le_bytes());
    expected34[11..15].copy_from_slice(&elapsed.to_le_bytes());
    assert_eq!(actual34, expected34);
    let mut reward35 = vec![0u8; 261];
    reward35[..4].copy_from_slice(&5260u32.to_le_bytes());
    for at in [4, 139, 195] {
        reward35[at] = 1;
    }
    one(&settled_frames, 0, 35, &reward35);
    one(&settled_frames, 0, 37, &exp37(5, 6260, 120));
    one(&settled_frames, 0, 36, &fatigue36);
    one(&settled_frames, 0, 261, &[1]);
    let order = settled_frames
        .iter()
        .filter(|f| f[0] == 0 && matches!(op(f), 34 | 37 | 35 | 36 | 261))
        .map(|f| op(f))
        .collect::<Vec<_>>();
    assert_eq!(order, [34, 37, 35, 36, 261]);
    let settled = capture(&mut sql);
    assert_eq!(settled.world.0, paid.world.0 + 1);
    assert!(
        settled.world.1 == paid.world.1
            && settled.accounts == paid.accounts
            && settled.docs == paid.docs
    );
    let actual_after = own_job2(&settled, &owner, row.id);
    let mut expected_state = paid_row.state().unwrap();
    expected_state["level"] = json!(5);
    expected_state["exp"] = json!(6260);
    expected_state["skills"] = json!([
        [4, 1, 2],
        [5, 1, 4],
        [12, 1, 5],
        [18, 1, 105],
        [27, 1, 6],
        [47, 1, 1],
        [55, 1, 106],
        [169, 1, 0],
        [174, 1, 103],
        [179, 7, 102],
        [190, 1, 3],
        [197, 1, 107],
        [501, 1, 108],
        [511, 1, 104]
    ]);
    assert_eq!(actual_after.state().unwrap(), expected_state);
    let mut expected_header = paid_row.clone();
    expected_header.level = 5;
    expected_header.state_json = actual_after.state_json.clone();
    assert!(actual_after == expected_header);
    let repeat = reopened.exchange(46, &[0; 16]);
    assert!(
        !repeat
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 34 | 35 | 37 | 261))
    );
    assert!(capture(&mut sql) == settled);
    // Source completed ordinary acceleration return. No automatic card,
    // reward claim or further map; full saved experience/fatigue retained.
    let returned = reopened.exchange(42, &[]);
    one(&returned, 1, 42, &[1]);
    assert!(returned.iter().any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
    one(&returned, 0, 1605, &confirmed_prompt());
    one(&returned, 0, 1606, &[0; 12]);
    let mut retained_view = [0u8; 43];
    retained_view[0] = 1;
    retained_view[4] = 1;
    one(&returned, 0, 1589, &retained_view);
    one(&returned, 0, 2085, &[0; 808]);
    no_result(&returned);
    assert!(capture(&mut sql) == settled);

    // Independent next fixed source route: same actual authenticated owner,
    // same socket after successful real 9501 C42; no fresh L5 selection.
    let next_prior = capture(&mut sql);
    assert!(next_prior == settled);
    let next_before = own_job2(&next_prior, &owner, row.id);
    assert_eq!(next_before.level, 5);
    assert_eq!(next_before.state().unwrap()["exp"], 6260);
    let selector = reopened.exchange(15, &[]);
    one(&selector, 1, 15, &[1, 1, 0]);
    one(&selector, 0, 27, &[0; 47]);
    assert!(capture(&mut sql) == next_prior);
    let maps = [310310u32, 310311, 310312, 310313];
    let codes: [&[u32]; 4] = [
        &[1, 1, 4],
        &[11, 4, 1, 1, 4],
        &[11, 4, 14, 11],
        &[14, 15, 14, 11, 11],
    ];
    let starts = [402u16, 405, 410, 414];
    let room_body = |room: usize| {
        let n = codes[room].len();
        let mut out = vec![0u8; 23 + 22 * n];
        out[0] = room as u8;
        out[3..7].copy_from_slice(&523124044u32.to_le_bytes());
        out[7] = 2;
        out[9] = 1;
        out[13] = 1;
        out[14..18].copy_from_slice(&maps[room].to_le_bytes());
        out[18] = n as u8;
        for j in 0..n {
            let at = 19 + 22 * j;
            let id = starts[room] + j as u16;
            out[at + 2..at + 6].copy_from_slice(&(j as u32).to_le_bytes());
            out[at + 6..at + 8].copy_from_slice(&id.to_le_bytes());
            out[at + 8..at + 12].copy_from_slice(&codes[room][j].to_le_bytes());
            out[at + 12] = 5;
            out[at + 13] = if room == 3 && j == 1 { 3 } else { 0 };
            out[at + 16] = 255;
        }
        *out.last_mut().unwrap() = 255;
        out
    };
    let mut next_fatigue = [0u8; 10];
    next_fatigue[0] = 6;
    next_fatigue[2] = 156;
    let mut request = 9507u32.to_le_bytes().to_vec();
    request.push(2);
    let entry_wall = SystemHostClock.unix_millis().unwrap();
    let entered = reopened.exchange(16, &request);
    let mut ack = vec![1, 3];
    ack.extend(row.id.to_le_bytes());
    one(&entered, 1, 16, &ack);
    let mut info = [0u8; 38];
    info[..4].copy_from_slice(&9507u32.to_le_bytes());
    info[4] = 2;
    info[8] = 3;
    info[10] = 255;
    info[11] = 255;
    info[16] = 12;
    info[20..24].fill(255);
    one(&entered, 0, 28, &info);
    one(&entered, 0, 29, &room_body(0));
    one(&entered, 0, 36, &next_fatigue);
    no_result(&entered);
    let next_paid = capture(&mut sql);
    assert_eq!(next_paid.world.0, next_prior.world.0 + 1);
    assert!(
        next_paid.world.1 == next_prior.world.1
            && next_paid.accounts == next_prior.accounts
            && next_paid.docs == next_prior.docs
    );
    let next_row = own_job2(&next_paid, &owner, row.id);
    let mut expected_paid = next_before.state().unwrap();
    expected_paid["fatigue"] = json!(150);
    assert_eq!(next_row.state().unwrap(), expected_paid);
    let mut expected_header = next_before.clone();
    expected_header.state_json = next_row.state_json.clone();
    assert!(expected_header == next_row);
    let mut count = 0usize;
    let mut notices = 0usize;
    for room in 0..4 {
        if room > 0 {
            let moved = reopened.exchange(45, &[room as u8, 0]);
            one(&moved, 1, 45, &[1]);
            one(&moved, 0, 29, &room_body(room));
            one(&moved, 0, 36, &next_fatigue);
            no_result(&moved);
            assert!(capture(&mut sql) == next_paid);
        }
        let loaded = reopened.exchange(37, &[]);
        one(&loaded, 1, 37, &[1]);
        one(&loaded, 0, 30, &[0; 5]);
        one(&loaded, 0, 36, &next_fatigue);
        no_result(&loaded);
        assert!(capture(&mut sql) == next_paid);
        for j in 0..codes[room].len() {
            let id = starts[room] + j as u16;
            let died = reopened.exchange(39, &u32::from(id).to_le_bytes());
            let mut ground = [0u8; 9];
            ground[..2].copy_from_slice(&id.to_le_bytes());
            ground[6] = 255;
            one(&died, 0, 38, &ground);
            one(&died, 0, 37, &exp37(5, 6260, 120));
            assert!(
                !died
                    .iter()
                    .any(|f| f[0] == 0 && matches!(op(f), 14 | 34 | 35))
            );
            let terminal = room == 3 && j + 1 == codes[room].len();
            assert_eq!(job2_notices(&died, 31), usize::from(terminal));
            if terminal {
                one(&died, 0, 31, &[0]);
                notices += 1;
            }
            count += 1;
            assert!(capture(&mut sql) == next_paid);
        }
    }
    assert_eq!((count, notices), (17, 1));
    let result = reopened.exchange(46, &[0; 16]);
    let mut reports = result.iter().filter(|f| f[0] == 0 && op(f) == 34);
    let body = plain_body(reports.next().expect("actual next result"), 16);
    assert!(reports.next().is_none());
    let elapsed = u32::from_le_bytes(body[1..5].try_into().unwrap());
    assert!(
        u64::from(elapsed)
            <= SystemHostClock
                .unix_millis()
                .unwrap()
                .saturating_sub(entry_wall)
    );
    let mut expected = [0u8; 16];
    expected[1..5].copy_from_slice(&elapsed.to_le_bytes());
    expected[7] = 1;
    expected[8] = 1;
    expected[9..11].copy_from_slice(&row.id.to_le_bytes());
    expected[11..15].copy_from_slice(&elapsed.to_le_bytes());
    assert_eq!(body, expected);
    let mut reward = vec![0u8; 261];
    reward[..4].copy_from_slice(&49100u32.to_le_bytes());
    for at in [4, 139, 195] {
        reward[at] = 1;
    }
    one(&result, 0, 35, &reward);
    one(&result, 0, 37, &exp37(10, 55360, 270));
    one(&result, 0, 36, &next_fatigue);
    one(&result, 0, 261, &[1]);
    assert_eq!(
        result
            .iter()
            .filter(|f| f[0] == 0 && matches!(op(f), 34 | 37 | 35 | 36 | 261))
            .map(|f| op(f))
            .collect::<Vec<_>>(),
        [34, 37, 35, 36, 261]
    );
    let final_next = capture(&mut sql);
    assert_eq!(final_next.world.0, next_paid.world.0 + 1);
    assert!(
        final_next.world.1 == next_paid.world.1
            && final_next.accounts == next_paid.accounts
            && final_next.docs == next_paid.docs
    );
    let final_row = own_job2(&final_next, &owner, row.id);
    let mut expected_state = next_row.state().unwrap();
    expected_state["level"] = json!(10);
    expected_state["exp"] = json!(55360);
    assert_eq!(final_row.state().unwrap(), expected_state);
    let mut expected_header = next_row.clone();
    expected_header.level = 10;
    expected_header.state_json = final_row.state_json.clone();
    assert!(final_row == expected_header);
    let repeat = reopened.exchange(46, &[0; 16]);
    assert!(
        !repeat
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 34 | 35 | 37 | 261))
    );
    assert!(capture(&mut sql) == final_next);
    let returned = reopened.exchange(42, &[]);
    one(&returned, 1, 42, &[1]);
    assert!(returned.iter().any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
    one(&returned, 0, 1605, &confirmed_prompt());
    one(&returned, 0, 1606, &[0; 12]);
    one(&returned, 0, 1589, &retained_view);
    one(&returned, 0, 2085, &[0; 808]);
    no_result(&returned);
    assert!(capture(&mut sql) == final_next);

    // Independent next fixed source route: same actual authenticated owner,
    // same socket after successful real 9507 C42; no fresh L10 selection.
    let next_prior = capture(&mut sql);
    assert!(next_prior == final_next);
    let next_before = own_job2(&next_prior, &owner, row.id);
    assert_eq!(next_before.level, 10);
    assert_eq!(next_before.state().unwrap()["exp"], 55360);
    let selector = reopened.exchange(15, &[]);
    one(&selector, 1, 15, &[1, 1, 0]);
    one(&selector, 0, 27, &[0; 47]);
    assert!(capture(&mut sql) == next_prior);
    let maps = [310314u32, 310315, 310316, 310317, 310318, 310319, 310320];
    let codes: [&[u32]; 7] = [
        &[11, 11, 7],
        &[7, 11, 4, 11],
        &[13, 12, 5001, 4, 4],
        &[22, 4, 7],
        &[210, 210, 210, 5002, 211],
        &[210, 50001, 5003, 210, 210],
        &[107000911, 210, 210, 211, 211],
    ];
    let starts = [402u16, 405, 409, 414, 417, 422, 427];
    let xs = [0, 1, 2, 3, 3, 4, 5];
    let ys = [1, 1, 1, 1, 0, 0, 0];
    let room_body = |room: usize| {
        let n = codes[room].len();
        let mut out = vec![0u8; 23 + 22 * n];
        out[0] = xs[room];
        out[1] = ys[room];
        out[3..7].copy_from_slice(&523124044u32.to_le_bytes());
        out[7] = 2;
        out[9] = 1;
        out[13] = 1;
        out[14..18].copy_from_slice(&maps[room].to_le_bytes());
        out[18] = n as u8;
        for j in 0..n {
            let at = 19 + 22 * j;
            let id = starts[room] + j as u16;
            out[at + 2..at + 6].copy_from_slice(&(j as u32).to_le_bytes());
            out[at + 6..at + 8].copy_from_slice(&id.to_le_bytes());
            out[at + 8..at + 12].copy_from_slice(&codes[room][j].to_le_bytes());
            out[at + 12] = 10;
            out[at + 13] = if (room == 3 || room == 6) && j == 0 {
                3
            } else {
                0
            };
            out[at + 16] = 255;
        }
        *out.last_mut().unwrap() = 255;
        out
    };
    let mut next_fatigue = [0u8; 10];
    next_fatigue[0] = 9;
    next_fatigue[2] = 156;
    let mut request = 9502u32.to_le_bytes().to_vec();
    request.push(2);
    let entry_wall = SystemHostClock.unix_millis().unwrap();
    let entered = reopened.exchange(16, &request);
    let mut ack = vec![1, 3];
    ack.extend(row.id.to_le_bytes());
    one(&entered, 1, 16, &ack);
    let mut info = [0u8; 38];
    info[..4].copy_from_slice(&9502u32.to_le_bytes());
    info[4] = 2;
    info[8] = 5;
    info[10] = 255;
    info[11] = 255;
    info[16] = 12;
    info[20..24].fill(255);
    one(&entered, 0, 28, &info);
    one(&entered, 0, 29, &room_body(0));
    one(&entered, 0, 36, &next_fatigue);
    no_result(&entered);
    let next_paid = capture(&mut sql);
    assert_eq!(next_paid.world.0, next_prior.world.0 + 1);
    assert!(
        next_paid.world.1 == next_prior.world.1
            && next_paid.accounts == next_prior.accounts
            && next_paid.docs == next_prior.docs
    );
    let next_row = own_job2(&next_paid, &owner, row.id);
    let mut expected_paid = next_before.state().unwrap();
    expected_paid["fatigue"] = json!(147);
    assert_eq!(next_row.state().unwrap(), expected_paid);
    let mut expected_header = next_before.clone();
    expected_header.state_json = next_row.state_json.clone();
    assert!(expected_header == next_row);
    let mut count = 0usize;
    let mut notices = 0usize;
    for room in 0..7 {
        if room > 0 {
            let moved = reopened.exchange(45, &[xs[room], ys[room]]);
            one(&moved, 1, 45, &[1]);
            one(&moved, 0, 29, &room_body(room));
            one(&moved, 0, 36, &next_fatigue);
            no_result(&moved);
            assert!(capture(&mut sql) == next_paid);
        }
        let loaded = reopened.exchange(37, &[]);
        one(&loaded, 1, 37, &[1]);
        one(&loaded, 0, 30, &[0; 5]);
        one(&loaded, 0, 36, &next_fatigue);
        no_result(&loaded);
        assert!(capture(&mut sql) == next_paid);
        for j in 0..codes[room].len() {
            let id = starts[room] + j as u16;
            let died = reopened.exchange(39, &u32::from(id).to_le_bytes());
            let mut ground = [0u8; 9];
            ground[..2].copy_from_slice(&id.to_le_bytes());
            ground[6] = 255;
            one(&died, 0, 38, &ground);
            one(&died, 0, 37, &exp37(10, 55360, 270));
            assert!(
                !died
                    .iter()
                    .any(|f| f[0] == 0 && matches!(op(f), 14 | 34 | 35))
            );
            let terminal = room == 6 && j + 1 == codes[room].len();
            assert_eq!(job2_notices(&died, 31), usize::from(terminal));
            if terminal {
                one(&died, 0, 31, &[0]);
                notices += 1;
            }
            count += 1;
            assert!(capture(&mut sql) == next_paid);
        }
    }
    assert_eq!((count, notices), (30, 1));
    let result = reopened.exchange(46, &[0; 16]);
    let mut reports = result.iter().filter(|f| f[0] == 0 && op(f) == 34);
    let body = plain_body(reports.next().expect("actual next result"), 16);
    assert!(reports.next().is_none());
    let elapsed = u32::from_le_bytes(body[1..5].try_into().unwrap());
    assert!(
        u64::from(elapsed)
            <= SystemHostClock
                .unix_millis()
                .unwrap()
                .saturating_sub(entry_wall)
    );
    let mut expected = [0u8; 16];
    expected[1..5].copy_from_slice(&elapsed.to_le_bytes());
    expected[7] = 1;
    expected[8] = 1;
    expected[9..11].copy_from_slice(&row.id.to_le_bytes());
    expected[11..15].copy_from_slice(&elapsed.to_le_bytes());
    assert_eq!(body, expected);
    let mut reward = vec![0u8; 261];
    reward[..4].copy_from_slice(&465640u32.to_le_bytes());
    for at in [4, 139, 195] {
        reward[at] = 1;
    }
    one(&result, 0, 35, &reward);
    one(&result, 0, 37, &exp37(17, 521000, 690));
    one(&result, 0, 36, &next_fatigue);
    one(&result, 0, 261, &[1]);
    assert_eq!(
        result
            .iter()
            .filter(|f| f[0] == 0 && matches!(op(f), 34 | 37 | 35 | 36 | 261))
            .map(|f| op(f))
            .collect::<Vec<_>>(),
        [34, 37, 35, 36, 261]
    );
    let final_next = capture(&mut sql);
    assert_eq!(final_next.world.0, next_paid.world.0 + 1);
    assert!(
        final_next.world.1 == next_paid.world.1
            && final_next.accounts == next_paid.accounts
            && final_next.docs == next_paid.docs
    );
    let final_row = own_job2(&final_next, &owner, row.id);
    let mut expected_state = next_row.state().unwrap();
    expected_state["level"] = json!(17);
    expected_state["exp"] = json!(521000);
    expected_state["skills"] = json!([
        [4, 1, 2],
        [5, 1, 4],
        [7, 1, 7],
        [12, 1, 5],
        [18, 1, 105],
        [27, 1, 6],
        [47, 1, 1],
        [55, 1, 106],
        [169, 1, 0],
        [174, 1, 103],
        [179, 7, 102],
        [190, 1, 3],
        [197, 1, 107],
        [501, 1, 108],
        [511, 1, 104]
    ]);
    assert_eq!(final_row.state().unwrap(), expected_state);
    let mut expected_header = next_row.clone();
    expected_header.level = 17;
    expected_header.state_json = final_row.state_json.clone();
    assert!(final_row == expected_header);
    let repeat = reopened.exchange(46, &[0; 16]);
    assert!(
        !repeat
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 34 | 35 | 37 | 261))
    );
    assert!(capture(&mut sql) == final_next);
    let returned = reopened.exchange(42, &[]);
    one(&returned, 1, 42, &[1]);
    assert!(returned.iter().any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
    one(&returned, 0, 1605, &confirmed_prompt());
    one(&returned, 0, 1606, &[0; 12]);
    one(&returned, 0, 1589, &retained_view);
    one(&returned, 0, 2085, &[0; 808]);
    no_result(&returned);
    assert!(capture(&mut sql) == final_next);

    // Independent next fixed source route: same actual authenticated owner,
    // same socket after successful real 9502 C42; no fresh L17 selection.
    let next_prior = capture(&mut sql);
    assert!(next_prior == final_next);
    let next_before = own_job2(&next_prior, &owner, row.id);
    assert_eq!(next_before.level, 17);
    assert_eq!(next_before.state().unwrap()["exp"], 521000);
    let selector = reopened.exchange(15, &[]);
    one(&selector, 1, 15, &[1, 1, 0]);
    one(&selector, 0, 27, &[0; 47]);
    assert!(capture(&mut sql) == next_prior);
    let maps = [310321u32, 310322, 310323, 310324, 310325, 310326, 310327];
    let codes: [&[u32]; 7] = [
        &[51, 51, 50],
        &[70, 72, 50, 50, 51, 72, 72],
        &[70, 72, 50, 51, 50, 51],
        &[50, 51, 71, 72, 50, 72],
        &[34, 33, 33, 38, 37, 50094, 33],
        &[39, 50008, 75, 75, 37, 50094, 34],
        &[34, 3001, 75, 75, 50094],
    ];
    let starts = [402u16, 405, 412, 418, 424, 431, 438];
    let xs = [3, 2, 1, 0, 0, 1, 2];
    let ys = [1, 1, 1, 1, 0, 0, 0];
    let room_body = |room: usize| {
        let n = codes[room].len();
        let mut out = vec![0u8; 23 + 22 * n];
        out[0] = xs[room];
        out[1] = ys[room];
        out[3..7].copy_from_slice(&523124044u32.to_le_bytes());
        out[7] = 2;
        out[9] = 1;
        out[13] = 1;
        out[14..18].copy_from_slice(&maps[room].to_le_bytes());
        out[18] = n as u8;
        for j in 0..n {
            let at = 19 + 22 * j;
            let id = starts[room] + j as u16;
            out[at + 2..at + 6].copy_from_slice(&(j as u32).to_le_bytes());
            out[at + 6..at + 8].copy_from_slice(&id.to_le_bytes());
            out[at + 8..at + 12].copy_from_slice(&codes[room][j].to_le_bytes());
            out[at + 12] = 17;
            out[at + 13] = if (room == 3 && j == 2) || (room == 6 && j == 1) {
                3
            } else {
                0
            };
            out[at + 16] = 255;
        }
        *out.last_mut().unwrap() = 255;
        out
    };
    let mut next_fatigue = [0u8; 10];
    next_fatigue[0] = 12;
    next_fatigue[2] = 156;
    let mut request = 9503u32.to_le_bytes().to_vec();
    request.push(2);
    let entry_wall = SystemHostClock.unix_millis().unwrap();
    let entered = reopened.exchange(16, &request);
    let mut ack = vec![1, 3];
    ack.extend(row.id.to_le_bytes());
    one(&entered, 1, 16, &ack);
    let mut info = [0u8; 38];
    info[..4].copy_from_slice(&9503u32.to_le_bytes());
    info[4] = 2;
    info[8] = 2;
    info[10] = 255;
    info[11] = 255;
    info[16] = 12;
    info[20..24].fill(255);
    one(&entered, 0, 28, &info);
    one(&entered, 0, 29, &room_body(0));
    one(&entered, 0, 36, &next_fatigue);
    no_result(&entered);
    let next_paid = capture(&mut sql);
    assert_eq!(next_paid.world.0, next_prior.world.0 + 1);
    assert!(
        next_paid.world.1 == next_prior.world.1
            && next_paid.accounts == next_prior.accounts
            && next_paid.docs == next_prior.docs
    );
    let next_row = own_job2(&next_paid, &owner, row.id);
    let mut expected_paid = next_before.state().unwrap();
    expected_paid["fatigue"] = json!(144);
    assert_eq!(next_row.state().unwrap(), expected_paid);
    let mut expected_header = next_before.clone();
    expected_header.state_json = next_row.state_json.clone();
    assert!(expected_header == next_row);
    let mut count = 0usize;
    let mut notices = 0usize;
    for room in 0..7 {
        if room > 0 {
            let moved = reopened.exchange(45, &[xs[room], ys[room]]);
            one(&moved, 1, 45, &[1]);
            one(&moved, 0, 29, &room_body(room));
            one(&moved, 0, 36, &next_fatigue);
            no_result(&moved);
            assert!(capture(&mut sql) == next_paid);
        }
        let loaded = reopened.exchange(37, &[]);
        one(&loaded, 1, 37, &[1]);
        one(&loaded, 0, 30, &[0; 5]);
        one(&loaded, 0, 36, &next_fatigue);
        no_result(&loaded);
        assert!(capture(&mut sql) == next_paid);
        for j in 0..codes[room].len() {
            let id = starts[room] + j as u16;
            let died = reopened.exchange(39, &u32::from(id).to_le_bytes());
            let mut ground = [0u8; 9];
            ground[..2].copy_from_slice(&id.to_le_bytes());
            ground[6] = 255;
            one(&died, 0, 38, &ground);
            one(&died, 0, 37, &exp37(17, 521000, 690));
            assert!(
                !died
                    .iter()
                    .any(|f| f[0] == 0 && matches!(op(f), 14 | 34 | 35))
            );
            let terminal = room == 6 && j + 1 == codes[room].len();
            assert_eq!(job2_notices(&died, 31), usize::from(terminal));
            if terminal {
                one(&died, 0, 31, &[0]);
                notices += 1;
            }
            count += 1;
            assert!(capture(&mut sql) == next_paid);
        }
    }
    assert_eq!((count, notices), (41, 1));
    let result = reopened.exchange(46, &[0; 16]);
    let mut reports = result.iter().filter(|f| f[0] == 0 && op(f) == 34);
    let body = plain_body(reports.next().expect("actual next result"), 16);
    assert!(reports.next().is_none());
    let elapsed = u32::from_le_bytes(body[1..5].try_into().unwrap());
    assert!(
        u64::from(elapsed)
            <= SystemHostClock
                .unix_millis()
                .unwrap()
                .saturating_sub(entry_wall)
    );
    let mut expected = [0u8; 16];
    expected[1..5].copy_from_slice(&elapsed.to_le_bytes());
    expected[7] = 1;
    expected[8] = 1;
    expected[9..11].copy_from_slice(&row.id.to_le_bytes());
    expected[11..15].copy_from_slice(&elapsed.to_le_bytes());
    assert_eq!(body, expected);
    let mut reward = vec![0u8; 261];
    reward[..4].copy_from_slice(&698958u32.to_le_bytes());
    for at in [4, 139, 195] {
        reward[at] = 1;
    }
    one(&result, 0, 35, &reward);
    one(&result, 0, 37, &exp37(20, 1219958, 870));
    one(&result, 0, 36, &next_fatigue);
    one(&result, 0, 261, &[1]);
    assert_eq!(
        result
            .iter()
            .filter(|f| f[0] == 0 && matches!(op(f), 34 | 37 | 35 | 36 | 261))
            .map(|f| op(f))
            .collect::<Vec<_>>(),
        [34, 37, 35, 36, 261]
    );
    let final_next = capture(&mut sql);
    assert_eq!(final_next.world.0, next_paid.world.0 + 1);
    assert!(
        final_next.world.1 == next_paid.world.1
            && final_next.accounts == next_paid.accounts
            && final_next.docs == next_paid.docs
    );
    let final_row = own_job2(&final_next, &owner, row.id);
    let mut expected_state = next_row.state().unwrap();
    expected_state["level"] = json!(20);
    expected_state["exp"] = json!(1219958);
    expected_state["skills"] = json!([
        [4, 1, 2],
        [5, 1, 4],
        [7, 1, 7],
        [12, 1, 5],
        [18, 1, 105],
        [27, 1, 6],
        [47, 1, 1],
        [55, 1, 106],
        [169, 1, 0],
        [174, 1, 103],
        [179, 7, 102],
        [190, 1, 3],
        [197, 1, 107],
        [501, 1, 108],
        [511, 1, 104]
    ]);
    assert_eq!(final_row.state().unwrap(), expected_state);
    let mut expected_header = next_row.clone();
    expected_header.level = 20;
    expected_header.state_json = final_row.state_json.clone();
    assert!(final_row == expected_header);
    let repeat = reopened.exchange(46, &[0; 16]);
    assert!(
        !repeat
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 34 | 35 | 37 | 261))
    );
    assert!(capture(&mut sql) == final_next);
    let returned = reopened.exchange(42, &[]);
    one(&returned, 1, 42, &[1]);
    assert!(returned.iter().any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
    one(&returned, 0, 1605, &confirmed_prompt());
    one(&returned, 0, 1606, &[0; 12]);
    one(&returned, 0, 1589, &retained_view);
    one(&returned, 0, 2085, &[0; 808]);
    no_result(&returned);
    assert!(capture(&mut sql) == final_next);
    let settled = final_next;
    // Scope is the actual returned normal owner, before any fresh selection.
    // Exact source #834 allows only the next earned adjacent tier. Both
    // rewards are derived by the existing server from its actual own member.
    let mut earned = settled;
    for (previous, tier, item) in [(0u8, 10u8, 490025811u32), (10, 20, 490025814)] {
        println!("NATIVE_NATURAL20_SEQUENTIAL_STAGE claim-{tier}");
        let begin = (SystemHostClock.unix_millis().unwrap() / 1000) as i64;
        let frames = reopened.exchange(680, &[112, 1, 0, 0, 1, 0, 0, 0]);
        let end = (SystemHostClock.unix_millis().unwrap() / 1000) as i64;
        verify_earned20_frames(&frames, tier);
        let after = capture(&mut sql);
        verify_earned20_physical(
            &earned,
            &after,
            &owner,
            row.id,
            (previous, tier, item),
            (begin, end),
        );
        earned = after;
    }
    println!("NATIVE_NATURAL20_SEQUENTIAL_STAGE next30-refused");
    let refused = reopened.exchange(680, &[112, 1, 0, 0, 1, 0, 0, 0]);
    one(&refused, 1, 680, &[0, 19, 0, 112, 1, 0, 0]);
    verify_earned20_feedback(&refused, 30);
    assert_eq!(
        refused
            .iter()
            .filter(|f| (f[0] == 1 && op(f) == 680) || (f[0] == 0 && op(f) == 488))
            .map(|f| op(f))
            .collect::<Vec<_>>(),
        [680, 488, 488]
    );
    assert!(
        !refused
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 99 | 1589 | 2085 | 13 | 14))
    );
    assert!(capture(&mut sql) == earned);

    // Original #834 actually reauthenticates and reselects after both
    // claims. No fake archive is inserted to make this pass.
    println!("NATIVE_NATURAL20_SEQUENTIAL_STAGE fresh-retained");
    exit(&mut reopened);
    drop(reopened);
    assert!(capture(&mut sql) == earned);
    assert_eq!(
        auth.login(
            &serde_json::to_vec(&json!({"account":owner,"password":password,"mac":mac})).unwrap(),
            SystemHostClock.unix_millis().unwrap()
        )
        .unwrap()
        .status,
        200
    );
    let mut final_session = Client::connect(address);
    final_session.send(585, &[&[0; 8][..], mac.as_bytes()].concat());
    assert!(job2_ack(&final_session.exchange(1, &login), 1));
    assert!(job2_notices(&final_session.exchange(8, &[]), 2) > 0);
    assert!(capture(&mut sql) == earned);
    let selected = final_session.select();
    assert!(selected.iter().any(|f| f[0] == 0
        && op(f) == 2
        && f[15] == 0
        && f.len() >= 151 + 16
        && f[16] == 0
        && f[16 + 95..16 + 99] == 100i32.to_le_bytes()));
    one(&selected, 0, 1605, &confirmed_prompt());
    one(&selected, 0, 1606, &[0; 12]);
    let mut retained = [0u8; 43];
    retained[0] = 1;
    retained[1] = 20;
    retained[4] = 1;
    one(&selected, 0, 1589, &retained);
    one(&selected, 0, 2085, &[0; 808]);
    assert!(capture(&mut sql) == earned);
    let ready = final_session.exchange(1715, &[0; 16]);
    one(&ready, 1, 1715, &[1, 0, 0, 0, 0]);
    assert!(selected.iter().chain(&ready).any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == row.id
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
    assert!(capture(&mut sql) == earned);
    exit(&mut final_session);
    drop(final_session);
    game.stop();
    assert!(capture(&mut sql) == earned);
    assert_eq!(
        dof100_native_host::journey::service_day(
            (SystemHostClock.unix_millis().unwrap() / 1000) as i64
        )
        .unwrap(),
        day
    );
    println!(
        "NATIVE_NATURAL20_RETURNED_REWARD_FRESH_PASS natural20=1 actual_current_return=1 actual_level10=1 actual_level20=1 next30_refused=1 final_physical_retained=1 fresh_reselect=true no_attachment_claim=true"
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

fn request(index: u32) -> [u8; 16] {
    let mut body = [0u8; 16];
    body[..4].copy_from_slice(&368u32.to_le_bytes());
    body[4..8].copy_from_slice(&1u32.to_le_bytes());
    body[8..12].copy_from_slice(&index.to_le_bytes());
    body
}

fn response(frames: &[Vec<u8>], success: bool) {
    let relevant: Vec<_> = frames
        .iter()
        .filter(|f| (f[0] == 1 && op(f) == 681) || (f[0] == 0 && op(f) == 1588))
        .collect();
    let mut ack = vec![0u8; if success { 45 } else { 47 }];
    if success {
        ack[0] = 1;
        ack[1..5].copy_from_slice(&368u32.to_le_bytes());
        assert_eq!(relevant.len(), 2);
        assert!(
            relevant[0][0] == 0
                && op(relevant[0]) == 1588
                && relevant[0][15] == 0
                && relevant[0][16..] == [0, 1, 0, 0, 0, 0, 2, 0, 0]
        );
    } else {
        ack[1..3].copy_from_slice(&19u16.to_le_bytes());
        ack[3..7].copy_from_slice(&368u32.to_le_bytes());
        assert_eq!(relevant.len(), 1);
    }
    let last = relevant.last().unwrap();
    assert!(last[0] == 1 && op(last) == 681 && last[15] == 0 && last[16..] == ack);
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 99 | 14 | 53 | 1589 | 2085 | 1587))
    );
}

fn first_registration(
    before: &Snapshot,
    after: &Snapshot,
    owner: &str,
    role: u16,
    began: i64,
    ended: i64,
) {
    assert_eq!(after.world.0, before.world.0 + 1);
    assert!(
        before.accounts == after.accounts
            && before.roles == after.roles
            && before.docs == after.docs
    );
    let mut old: Value = serde_json::from_str(&before.world.1).unwrap();
    let new: Value = serde_json::from_str(&after.world.1).unwrap();
    let prior = old["BladeSong"].as_object().unwrap();
    let next = new["BladeSong"].as_object().unwrap();
    assert!(prior.is_empty() && next.len() == 1);
    let actual = &next[owner];
    let at = actual["RegisteredAt"].as_i64().unwrap();
    assert!((began..=ended).contains(&at));
    let expected = json!({
        "AccountId":owner,"Revision":1,"CharId":role,"RosterIndex":0,"InitialLevel":2,
        "RegisteredAt":at,"RequiresAccelerationChoice":true,"AccelerationConfirmed":false,
        "AccelerationPrompt":0,"AccelerationGuideManual":false,"AdditionalCharacters":null,
        "FirstRewardSent":false,"GrowthWelcomePending":true,"GuidePreference":false,
        "InfoFirstPending":true,"ClaimedLevelReward":0,
        "Missions":(0..100).map(|id|json!({"Id":id,"Progress":0,"Claimed":false})).collect::<Vec<_>>(),
        "MissionDay":"","MissionWeek":"","GrowthEntryDay":"","GrowthEntries":{},
        "TrainLevel":0,"TrainExp":0,"BadgeExchanges":[]
    });
    assert!(actual == &expected);
    old["BladeSong"][owner] = expected;
    // Source #714 actual first prior existing own wallet must remain
    // exactly unchanged. No missing-key normalization or actual grant.
    let prior_wallet = old["AccountCera"].as_object().unwrap();
    let next_wallet = new["AccountCera"].as_object().unwrap();
    assert!(prior_wallet.len() == 1 && prior_wallet.get(owner).and_then(Value::as_i64) == Some(0));
    assert!(prior_wallet == next_wallet);
    assert!(old == new);
}

fn expected_welcome_feedback(kind: u8) -> Vec<u8> {
    let bytes = [
        179, 201, 179, 164, 188, 211, 203, 217, 32, 161, 164, 32, 214, 184, 182, 168, 189, 199,
        201, 171, 32, 161, 164, 32, 179, 201, 179, 164, 188, 211, 203, 217, 189, 199, 201, 171,
        215, 168, 207, 237, 192, 241, 186, 208, 32, 161, 193, 49, 32, 210, 209, 188, 196, 181, 189,
        181, 177, 199, 176, 189, 199, 201, 171, 211, 202, 207, 228, 163, 172, 199, 235, 178, 233,
        202, 213, 184, 189, 188, 254, 161, 163,
    ];
    let mut body = vec![kind];
    body.extend((bytes.len() as u32).to_le_bytes());
    body.extend(bytes);
    body
}
fn plain_body(frame: &[u8], length: usize) -> Vec<u8> {
    let body = if frame[15] == 0 {
        frame[16..].to_vec()
    } else {
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(&frame[16..])
            .take((length + 1) as u64)
            .read_to_end(&mut out)
            .unwrap();
        out
    };
    assert_eq!(body.len(), length);
    body
}
fn decoded_actor_body(frame: &[u8]) -> Vec<u8> {
    let body = if frame[15] == 0 {
        frame[16..].to_vec()
    } else {
        let mut out = Vec::new();
        flate2::read::ZlibDecoder::new(&frame[16..])
            .take(4097)
            .read_to_end(&mut out)
            .unwrap();
        out
    };
    assert!(!body.is_empty() && body.len() <= 4096);
    body
}
fn confirmed_prompt() -> Vec<u8> {
    let mut prompt = vec![0; 14];
    prompt[1] = 1;
    for offset in [2, 6, 10] {
        prompt[offset..offset + 4].copy_from_slice(&1i32.to_le_bytes());
    }
    prompt
}
fn welcome_select(
    client: &mut Client,
    role: u16,
    active: bool,
    first: bool,
    confirmed: bool,
    sql: &mut Conn,
) {
    let selected = client.exchange(4, &[0, 0]);
    assert!(
        selected
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    let panels: Vec<_> = selected
        .iter()
        .filter(|f| f[0] == 0 && matches!(op(f), 1589 | 2085))
        .collect();
    if active {
        let offers: Vec<_> = selected
            .iter()
            .filter(|f| f[0] == 0 && matches!(op(f), 1605 | 1606))
            .collect();
        assert_eq!(offers.len(), 2);
        assert_eq!(op(offers[0]), 1605);
        assert_eq!(op(offers[1]), 1606);
        let mut prompt = vec![0; 14];
        prompt[1] = 1;
        prompt[6..10].copy_from_slice(&1i32.to_le_bytes());
        assert_eq!(
            plain_body(offers[0], 14),
            if confirmed {
                confirmed_prompt()
            } else {
                prompt
            }
        );
        if confirmed {
            assert!(selected.iter().any(|f| f[0] == 0
                && op(f) == 2
                && f[15] == 0
                && f.len() >= 151 + 16
                && f[16] == 0
                && f[16 + 95..16 + 99] == 100i32.to_le_bytes()));
        }
        assert_eq!(plain_body(offers[1], 12), [0; 12]);
        assert_eq!(panels.len(), 2);
        assert_eq!(op(panels[0]), 1589);
        assert_eq!(op(panels[1]), 2085);
        let mut info = vec![0; 43];
        info[0] = 1;
        info[4] = u8::from(!first);
        assert_eq!(plain_body(panels[0], 43), info);
        assert_eq!(plain_body(panels[1], 808), vec![0; 808]);
    } else {
        assert!(panels.is_empty());
    }
    let feedback_positions: Vec<_> = selected
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            f[0] == 0
                && op(f) == 488
                && f[15] == 0
                && [expected_welcome_feedback(2), expected_welcome_feedback(3)]
                    .iter()
                    .any(|b| f[16..] == b[..])
        })
        .map(|(i, _)| i)
        .collect();
    if first {
        let alarm = selected
            .iter()
            .position(|f| f[0] == 0 && op(f) == 99 && f[15] == 0 && f[16..] == [1, 0])
            .expect("actual welcome alarm");
        assert_eq!(feedback_positions.len(), 2);
        assert!(
            alarm < feedback_positions[0]
                && feedback_positions[0] < feedback_positions[1]
                && feedback_positions[1]
                    < selected
                        .iter()
                        .position(|f| f[0] == 0 && op(f) == 1589)
                        .unwrap()
        );
        assert_eq!(
            selected[feedback_positions[0]][16..],
            expected_welcome_feedback(2)
        );
        assert_eq!(
            selected[feedback_positions[1]][16..],
            expected_welcome_feedback(3)
        );
    } else {
        assert!(feedback_positions.is_empty());
    }
    let retained = capture(sql);
    let ready = client.exchange(1715, &[0; 16]);
    assert!(
        ready
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1715 && f[16..] == [1, 0, 0, 0, 0])
    );
    assert!(
        !ready
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 1589 | 2085))
    );
    assert!(selected.iter().chain(&ready).any(|f| f[0] == 0
        && op(f) == 23
        && f[15] == 0
        && f.len() >= 23
        && u16::from_le_bytes(f[16..18].try_into().unwrap()) == role
        && u32::from_le_bytes(f[18..22].try_into().unwrap()) == 38
        && f[22] == 1));
    assert!(capture(sql) == retained);
}
fn welcome_return(c: &mut Client, sql: &mut Conn, final_state: &Snapshot) {
    let out = c.exchange(7, &[]);
    assert!(
        out.iter()
            .any(|f| f[0] == 1 && op(f) == 7 && f[16..] == [1, 0, 0, 0, 0])
    );
    assert!(out.iter().any(|f| f[0] == 0 && op(f) == 2));
    assert!(capture(sql) == *final_state);
}
fn verify_welcome(
    before: &Snapshot,
    after: &Snapshot,
    owner: &str,
    role: u16,
    began: i64,
    ended: i64,
) {
    assert_eq!(after.world.0, before.world.0 + 2);
    assert!(before.accounts == after.accounts && before.roles == after.roles);
    let mut old: Value = serde_json::from_str(&before.world.1).unwrap();
    let own = &mut old["BladeSong"][owner];
    assert_eq!(own["Revision"], 1);
    assert_eq!(own["InitialLevel"], 2);
    assert_eq!(own["AccelerationConfirmed"], false);
    assert_eq!(own["FirstRewardSent"], false);
    assert_eq!(own["GrowthWelcomePending"], true);
    assert_eq!(own["InfoFirstPending"], true);
    own["Revision"] = json!(3);
    own["FirstRewardSent"] = json!(true);
    own["GrowthWelcomePending"] = json!(false);
    own["InfoFirstPending"] = json!(false);
    assert!(old == serde_json::from_str::<Value>(&after.world.1).unwrap());
    let (rev, mut expected) = match before.docs.as_slice() {
        [] => (
            0,
            json!({"NextId":1,"Listings":[],"Bids":[],"History":[],"Mails":[],"GmDeliveries":{},"StoryCardDeliveries":[],"DevilHelperDeliveries":{},"Level100Deliveries":[],"BladeSongDeliveries":{},"AssaultGiftDays":{},"Festivals":{},"BotGoldPool":5000000000i64,"BotDailySpent":0,"BotDailyDate":"","BotListedCount":0,"BotBoughtCount":0}),
        ),
        [(key, r, raw)] if key == "auction-mailbox" => (*r, serde_json::from_str(raw).unwrap()),
        _ => panic!("exact original empty doc prior"),
    };
    assert_eq!(expected["NextId"], 1);
    assert_eq!(expected["Mails"], json!([]));
    assert_eq!(expected["BladeSongDeliveries"], json!({}));
    let [(key, actual_rev, raw)] = after.docs.as_slice() else {
        panic!("one own welcome document")
    };
    assert_eq!(key, "auction-mailbox");
    assert_eq!(*actual_rev, rev + 1);
    let actual: Value = serde_json::from_str(raw).unwrap();
    let created = actual["Mails"][0]["CreatedAt"].as_i64().unwrap();
    let expires = actual["Mails"][0]["ExpiresAt"].as_i64().unwrap();
    assert!(began <= created && created <= expires - 30 * 86400 && expires - 30 * 86400 <= ended);
    let mail = json!({"Id":1,"ToCharId":role,"ToAccount":owner,"Sender":"成长加速作战！","Title":"成长加速作战！","Body":"[成长加速作战！]活动奖励已送达， 请注意查收。","Gold":0,"Cera":0,"Items":[{"RawItem":null,"Transfer":null,"ItemId":490025807,"Count":1,"Claimed":false}],"CreatedAt":created,"ExpiresAt":expires,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false});
    expected["NextId"] = json!(2);
    expected["BladeSongDeliveries"][format!("{owner}/welcome")] = json!("");
    expected["Mails"] = json!([mail]);
    assert!(expected == actual);
}

fn verify_earned20_feedback(frames: &[Vec<u8>], tier: u8) {
    let text: &[u8] = match tier {
        10 => &[
            179, 201, 179, 164, 188, 211, 203, 217, 32, 161, 164, 32, 76, 118, 46, 49, 48, 32, 161,
            164, 32, 76, 118, 49, 48, 180, 239, 179, 201, 192, 241, 186, 208, 32, 161, 193, 49, 32,
            210, 209, 188, 196, 181, 189, 181, 177, 199, 176, 189, 199, 201, 171, 211, 202, 207,
            228, 163, 172, 199, 235, 178, 233, 202, 213, 184, 189, 188, 254, 161, 163,
        ],
        20 => &[
            179, 201, 179, 164, 188, 211, 203, 217, 32, 161, 164, 32, 76, 118, 46, 50, 48, 32, 161,
            164, 32, 76, 118, 50, 48, 180, 239, 179, 201, 192, 241, 186, 208, 32, 161, 193, 49, 32,
            210, 209, 188, 196, 181, 189, 181, 177, 199, 176, 189, 199, 201, 171, 211, 202, 207,
            228, 163, 172, 199, 235, 178, 233, 202, 213, 184, 189, 188, 254, 161, 163,
        ],
        30 => &[
            179, 201, 179, 164, 188, 211, 203, 217, 32, 161, 164, 32, 207, 194, 210, 187, 181, 181,
            206, 170, 32, 76, 118, 46, 51, 48, 163, 172, 180, 239, 181, 189, 181, 200, 188, 182,
            186, 243, 212, 217, 193, 236, 200, 161, 161, 163,
        ],
        _ => unreachable!(),
    };
    let notices = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 488)
        .collect::<Vec<_>>();
    assert_eq!(notices.len(), 2);
    for (idx, kind) in [2u8, 3].into_iter().enumerate() {
        let mut expected = vec![kind];
        expected.extend((text.len() as u32).to_le_bytes());
        expected.extend(text);
        assert!(plain_body(notices[idx], expected.len()) == expected);
    }
}
fn one(frames: &[Vec<u8>], class: u8, opcode: u16, body: &[u8]) {
    let mut matching = frames.iter().filter(|f| f[0] == class && op(f) == opcode);
    let frame = matching.next().expect("expected one matching frame");
    assert!(matching.next().is_none(), "duplicate matching frame");
    assert!(plain_body(frame, body.len()) == body);
}
fn verify_earned20_frames(frames: &[Vec<u8>], tier: u8) {
    assert!(matches!(tier, 10 | 20));
    one(frames, 0, 99, &[tier / 10 + 1, 0]);
    let mut info = [0u8; 43];
    info[0] = 1;
    info[1] = tier;
    info[4] = 1;
    one(frames, 0, 1589, &info);
    one(frames, 0, 2085, &[0; 808]);
    let mut ack = [0u8; 45];
    ack[0] = 1;
    ack[1..5].copy_from_slice(&368u32.to_le_bytes());
    one(frames, 1, 680, &ack);
    verify_earned20_feedback(frames, tier);
    assert_eq!(
        frames
            .iter()
            .filter(|f| (f[0] == 0 && matches!(op(f), 99 | 1589 | 2085 | 488))
                || (f[0] == 1 && op(f) == 680))
            .map(|f| op(f))
            .collect::<Vec<_>>(),
        [99, 1589, 2085, 680, 488, 488]
    );
    assert!(
        !frames
            .iter()
            .any(|f| f[0] == 0 && matches!(op(f), 13 | 14 | 35))
    );
}
fn verify_earned20_physical(
    before: &Snapshot,
    after: &Snapshot,
    owner: &str,
    role: u16,
    reward: (u8, u8, u32),
    interval: (i64, i64),
) {
    let (prior, tier, item) = reward;
    let (began, ended) = interval;
    assert!(matches!(
        (prior, tier, item),
        (0, 10, 490025811) | (10, 20, 490025814)
    ));
    assert_eq!(after.world.0, before.world.0 + 1);
    assert!(after.accounts == before.accounts && after.roles == before.roles);
    let mut world: Value = serde_json::from_str(&before.world.1).unwrap();
    let member = &mut world["BladeSong"][owner];
    assert_eq!(member["InitialLevel"], 2);
    assert_eq!(member["ClaimedLevelReward"], prior);
    assert_eq!(member["Revision"], 4 + prior / 10);
    assert_eq!(member["AccelerationConfirmed"], true);
    member["Revision"] = json!(4 + tier / 10);
    member["ClaimedLevelReward"] = json!(tier);
    assert!(world == serde_json::from_str::<Value>(&after.world.1).unwrap());
    let [(key, rev, raw)] = before.docs.as_slice() else {
        panic!("actual single prior document")
    };
    let [(next_key, next_rev, next_raw)] = after.docs.as_slice() else {
        panic!("actual single after document")
    };
    assert!(key == "auction-mailbox" && next_key == key);
    assert_eq!(*next_rev, *rev + 1);
    let mut expected: Value = serde_json::from_str(raw).unwrap();
    let actual: Value = serde_json::from_str(next_raw).unwrap();
    let next = usize::from(tier / 10) + 1;
    assert_eq!(expected["NextId"], next);
    assert_eq!(expected["Mails"].as_array().unwrap().len(), next - 1);
    assert_eq!(actual["Mails"].as_array().unwrap().len(), next);
    assert_eq!(
        expected["BladeSongDeliveries"].as_object().unwrap().len(),
        next - 1
    );
    assert_eq!(
        expected["BladeSongDeliveries"][format!("{owner}/welcome")],
        ""
    );
    if prior == 10 {
        assert_eq!(
            expected["BladeSongDeliveries"][format!("{owner}/level/10")],
            ""
        );
    }
    let receipt = format!("{owner}/level/{tier}");
    assert!(expected["BladeSongDeliveries"].get(&receipt).is_none());
    let actual_mail = &actual["Mails"][next - 1];
    let created = actual_mail["CreatedAt"].as_i64().unwrap();
    let expires = actual_mail["ExpiresAt"].as_i64().unwrap();
    assert!(began <= created && created <= expires - 30 * 86400 && expires - 30 * 86400 <= ended);
    let mail = json!({"Id":next,"ToCharId":role,"ToAccount":owner,"Sender":"成长加速作战！","Title":"成长加速作战！",
        "Body":"[成长加速作战！]活动奖励已送达， 请注意查收。","Gold":0,"Cera":0,
        "Items":[{"RawItem":null,"Transfer":null,"ItemId":item,"Count":1,"Claimed":false}],
        "CreatedAt":created,"ExpiresAt":expires,"Read":false,"Claimed":false,"GoldClaimed":false,"Saved":false});
    assert!(actual_mail == &mail);
    expected["Mails"].as_array_mut().unwrap().push(mail);
    expected["NextId"] = json!(next + 1);
    expected["BladeSongDeliveries"][receipt] = json!("");
    assert!(expected == actual);
}
