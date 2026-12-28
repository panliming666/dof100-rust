#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    quests::{NativeQuestCatalog, QuestEnvironment},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    time::Duration,
};

fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn op(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
fn source() -> Value {
    let path = std::env::var("CSHARP_QUEST_DISPLAY_JSON").unwrap();
    assert!(std::fs::metadata(&path).unwrap().len() < 536_870_912);
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    source
}
fn seed(sql: &mut Conn, account: &AccountRecord, case: &Value) -> CharacterRecord {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for doc in case["BeforeDocuments"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)",params!{"key"=>doc["Key"].as_str().unwrap(),"revision"=>doc["Revision"].as_i64().unwrap(),"payload"=>doc["Raw"].as_str().unwrap()}).unwrap();
    }
    let character = row(&case["BeforeRole"]);
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:row)",
        params! {"owner"=>&account.id,"row"=>serde_json::to_string(account).unwrap()},
    )
    .unwrap();
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,0,:row)",params!{"id"=>character.id,"owner"=>&character.account_id,"slot"=>character.slot,"name"=>&character.name,"row"=>serde_json::to_string(&character).unwrap()}).unwrap();
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",params!{"revision"=>case["BeforeRevision"].as_i64().unwrap(),"globals"=>case["BeforeWorld"].to_string()}).unwrap();
    character
}
struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
    }
    fn monotonic_millis(&self) -> io::Result<i64> {
        Ok(1000)
    }
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut header = [0; 16];
    stream.read_exact(&mut header)?;
    let size = i32::from_le_bytes(header[3..7].try_into().unwrap());
    assert!((16..=1_048_576).contains(&size));
    let mut result = vec![0; size as usize];
    result[..16].copy_from_slice(&header);
    stream.read_exact(&mut result[16..])?;
    Ok(result)
}
fn request(stream: &mut TcpStream, sequence: &mut u16, opcode: u16, body: &[u8]) {
    let mut packet = vec![0; 13 + body.len()];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&opcode.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as i32).to_le_bytes());
    packet[11..13].copy_from_slice(&sequence.to_le_bytes());
    *sequence = sequence.wrapping_add(1);
    packet[13..].copy_from_slice(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn select(store: Arc<NativeMysqlStore>, account: &AccountRecord, now: u64) -> Vec<Vec<u8>> {
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let mac = "aabbccddee57";
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &json!({"account":account.id,"password":synthetic_fixture::login_secret(),"mac":mac})
            )
            .unwrap(),
            now
        )
        .unwrap()
        .status,
        200
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        Arc::new(Clock(now)),
    )
    .unwrap();
    let mut stream = TcpStream::connect(addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let _welcome = frame(&mut stream).unwrap();
    let mut seq = 0;
    request(
        &mut stream,
        &mut seq,
        585,
        &[&[0u8; 8][..], mac.as_bytes()].concat(),
    );
    request(&mut stream, &mut seq, 8, &[]);
    // C8's normal own-roster publication ends with N1767.
    let mut roster = Vec::new();
    loop {
        let f = frame(&mut stream).expect("actual ordinary own roster");
        let terminal = f[0] == 0 && op(&f) == 1767;
        roster.push(f);
        if terminal {
            break;
        }
        assert!(roster.len() < 1000);
    }
    assert!(roster.iter().any(|f| f[0] == 0 && op(f) == 2));
    request(&mut stream, &mut seq, 4, &[0, 0]);
    let mut selection = Vec::new();
    loop {
        selection.push(frame(&mut stream).expect("actual ordinary C4 terminal"));
        if selection.len() >= 3
            && selection[selection.len() - 3..]
                .iter()
                .map(|f| (f[0], op(f)))
                .eq([(0, 1605), (0, 1606), (0, 1)])
        {
            break;
        }
        assert!(selection.len() < 1000);
    }
    assert!(
        selection
            .iter()
            .any(|f| f[0] == 1 && op(f) == 4 && f[16] == 1)
    );
    // Serialize after the successful selection without invoking any quest action.
    request(&mut stream, &mut seq, 637, &[255]);
    loop {
        let f = frame(&mut stream).expect("ordinary read boundary");
        if f[0] == 1 && op(&f) == 637 {
            assert_eq!(&f[16..], &[0, 1, 0]);
            break;
        }
        selection.push(f);
        assert!(selection.len() < 1000);
    }
    drop(stream);
    game.stop();
    selection
}
fn persist_view(
    store: &NativeMysqlStore,
    account: &AccountRecord,
    before: &CharacterRecord,
    case: &Value,
    catalog: &NativeQuestCatalog,
    environment: &QuestEnvironment<'_>,
    packets: &[Vec<u8>],
) {
    let expected = decode(&case["Frame21"]);
    let actual = packets
        .iter()
        .rfind(|f| f[0] == 0 && op(f) == 21)
        .expect("real normal selection N21");
    assert_eq!(&actual[..3], &expected[..3]);
    assert_eq!(&actual[13..], &expected[13..], "exact normal N21 payload");
    assert_eq!(
        dof100_wire::checksum(&actual[11..]),
        u32::from_le_bytes(actual[7..11].try_into().unwrap())
    );
    assert_eq!(
        dof100_wire::checksum(&expected[11..]),
        u32::from_le_bytes(expected[7..11].try_into().unwrap())
    );
    let state = store.account_snapshot(&account.id).unwrap();
    assert_eq!(state.characters.len(), 1);
    let actual = &state.characters[0];
    let source = row(&case["AfterRole"]);
    assert_eq!(
        (actual.id, actual.job, actual.level),
        (source.id, source.job, source.level)
    );
    let before_state = before.state().unwrap();
    let actual_state = actual.state().unwrap();
    let source_state = source.state().unwrap();
    for key in ["completed_quests", "accepted_quests"] {
        assert_eq!(
            actual_state[key], before_state[key],
            "normal selection is read-only for tasks"
        );
        assert_eq!(
            actual_state[key], source_state[key],
            "original ordinary task ledger"
        );
    }
    let expected_ids: Vec<u32> = serde_json::from_value(case["Available"].clone()).unwrap();
    assert_eq!(
        catalog.available(actual, environment).unwrap(),
        expected_ids
    );
}

#[test]
#[ignore = "original ordinary self quest catalog views and normal C4 N21; Actions only"]
fn actual_csharp_quest_catalog_display() {
    let source = source();
    let metadata: Value = serde_json::from_slice(include_bytes!(
        "../resources/native-entry/quest-catalog.json"
    ))
    .unwrap();
    assert_eq!(source["Metadata"], metadata);
    assert_eq!(metadata["Rows"].as_array().unwrap().len(), 2941);
    let catalog = NativeQuestCatalog::pinned().unwrap();
    let permanent: BTreeSet<u16> = serde_json::from_value(source["VisibleEvents"].clone()).unwrap();
    assert_eq!(permanent, BTreeSet::from([414, 462, 482, 2449]));
    let environment = QuestEnvironment {
        visible_events: &permanent,
        sanctuary_week: -1,
    };
    let profiles = source["Profiles"].as_array().unwrap();
    assert_eq!(profiles.len(), 1584);
    let mut coverage = BTreeSet::new();
    for case in profiles {
        let row = row(&case["Row"]);
        assert_eq!(row.job, case["Job"].as_u64().unwrap() as u8);
        assert_eq!(row.level, case["Level"].as_u64().unwrap() as u8);
        assert!(coverage.insert((row.job, row.level)));
        let expected: Vec<u32> = serde_json::from_value(case["Available"].clone()).unwrap();
        assert!(!expected.contains(&u32::MAX));
        let actual = catalog.available(&row, &environment).unwrap();
        assert_eq!(
            actual, expected,
            "read-only ordinary job{} level{}",
            row.job, row.level
        );
        let completed: Vec<u32> = serde_json::from_value(case["Completed"].clone()).unwrap();
        assert_eq!(catalog.effective_completed(&row).unwrap(), completed);
        let wire = catalog.entry_view(&row, &environment).unwrap();
        assert_eq!(wire.available_quest21(), decode(&case["Body21"]));
    }
    assert_eq!(coverage.len(), 16 * 99);
    let database = std::env::var("RUST_QUEST_DISPLAY_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_quest_display_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                "cn100_audit",
                password.clone(),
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
            .db_name(Some(&database))
            .user(Some("cn100_audit"))
            .pass(Some(&password)),
    )
    .unwrap();
    let displays = source["Displays"].as_array().unwrap();
    assert_eq!(displays.len(), 16);
    for case in displays {
        let account: AccountRecord = serde_json::from_value(case["Account"].clone()).unwrap();
        let before = seed(&mut sql, &account, case);
        eprintln!("ordinary N21 own job{} level{}", before.job, before.level);
        let now = case["Now"].as_u64().unwrap() * 1000;
        let frames = select(store.clone(), &account, now);
        persist_view(
            &store,
            &account,
            &before,
            case,
            catalog,
            &environment,
            &frames,
        );
        if before.job == 0 {
            let repeated = select(store.clone(), &account, now);
            persist_view(
                &store,
                &account,
                &before,
                case,
                catalog,
                &environment,
                &repeated,
            );
        }
    }
    println!(
        "NATIVE_QUEST_CATALOG_DISPLAY_PASS rows=2941 profiles=1584 careers=16 actual-C4=17 no-task-write=true activity=off"
    );
}
