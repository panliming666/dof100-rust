#[path = "support/synthetic_fixture.rs"]
mod synthetic_fixture;
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    premium_state::PremiumView,
    selection_switch::source_selected_runtime,
    skill_edit::{self, SkillEditScope},
    skills::{NativeTpCatalog, skill19_body},
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
    },
};
use dof100_wire::{MessageKey, encode_native_server_packet};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::Arc,
    time::Duration,
};

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn row(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn same(actual: CharacterRecord, mut expected: CharacterRecord) {
    assert_eq!(actual.state().unwrap(), expected.state().unwrap());
    expected.state_json = actual.state_json.clone();
    assert_eq!(actual, expected);
}
fn connect(database: &str, password: &str) -> Conn {
    Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap()
}
fn scope(account: &AccountRecord, case: &Value, prefix: &str) -> NativeAccountSnapshot {
    NativeAccountSnapshot {
        account: account.clone(),
        revision: case[format!("{prefix}Revision")].as_i64().unwrap(),
        globals: case[format!("{prefix}Globals")].clone(),
        characters: serde_json::from_value(case[format!("{prefix}Rows")].clone()).unwrap(),
    }
}
fn seed(sql: &mut Conn, snapshot: &NativeAccountSnapshot) {
    for table in ["cn100_documents", "cn100_characters", "cn100_accounts"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    let account = &snapshot.account;
    sql.exec_drop(
        "INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:owner,0,:row)",
        params! {"owner"=>&account.id,"row"=>serde_json::to_string(account).unwrap()},
    )
    .unwrap();
    for (i, c) in snapshot.characters.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:row)",params!{"id"=>c.id,"owner"=>&c.account_id,"slot"=>c.slot,"name"=>&c.name,"ordinal"=>i as i32,"row"=>serde_json::to_string(c).unwrap()}).unwrap();
    }
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1",
        params! {"revision"=>snapshot.revision,"globals"=>snapshot.globals.to_string()},
    )
    .unwrap();
}
fn expected_frame(ack: &[u8], expected: &Value, opcode: u16) {
    let bytes = decode(expected);
    assert_eq!(
        encode_native_server_packet(
            MessageKey { class: 1, opcode },
            u16::from_le_bytes(bytes[11..13].try_into().unwrap()),
            ack,
            false
        )
        .unwrap(),
        bytes
    );
}
struct Clock(u64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0)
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
fn drain_to_idle(stream: &mut TcpStream) -> Vec<Vec<u8>> {
    let mut frames = Vec::new();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frames.push(frame(stream).unwrap());
    stream
        .set_read_timeout(Some(Duration::from_millis(1000)))
        .unwrap();
    loop {
        match frame(stream) {
            Ok(frame) => frames.push(frame),
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                ) =>
            {
                break;
            }
            Err(err) => panic!("unexpected TCP closure: {err}"),
        }
        assert!(frames.len() < 1000);
    }
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frames
}
fn opcode(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}

fn equal_snapshot(got: &NativeAccountSnapshot, want: &NativeAccountSnapshot) {
    assert_eq!(got.revision, want.revision);
    assert_eq!(
        serde_json::to_value(&got.account).unwrap(),
        serde_json::to_value(&want.account).unwrap()
    );
    assert_eq!(got.globals, want.globals);
    assert_eq!(got.characters.len(), 2);
    for (got, want) in got
        .characters
        .iter()
        .cloned()
        .zip(want.characters.iter().cloned())
    {
        same(got, want);
    }
}
fn join(
    store: Arc<NativeMysqlStore>,
    account: &AccountRecord,
    mac: &str,
    now: u64,
) -> (NativeGameServer, TcpStream, u16) {
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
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
    assert!(
        drain_to_idle(&mut stream)
            .iter()
            .any(|f| f[0] == 0 && opcode(f) == 2)
    );
    request(&mut stream, &mut seq, 4, &[0, 0]);
    assert!(
        drain_to_idle(&mut stream)
            .iter()
            .any(|f| f[0] == 1 && opcode(f) == 4 && f[16] == 1)
    );
    (game, stream, seq)
}
fn case_named<'a>(cases: &'a [Value], name: &str) -> &'a Value {
    cases.iter().find(|c| c["Name"] == name).unwrap()
}
fn tcp_case(stream: &mut TcpStream, sequence: &mut u16, case: &Value) {
    let op = case["Opcode"].as_u64().unwrap() as u16;
    request(stream, sequence, op, &decode(&case["Body"]));
    let frames = drain_to_idle(stream);
    assert_eq!(frames.len(), 1);
    let expected = decode(&case["Frame"]);
    assert_eq!(&frames[0][..3], &expected[..3]);
    assert_eq!(&frames[0][16..], &expected[16..]);
}
#[test]
#[ignore = "positive and stale hidden fixed material authority, actual C# source SQL and real native TCP, Actions only"]
fn actual_csharp_skill_edit_fixed_authority_sql_and_tcp() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_SKILL_EDIT_FIXED_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(
        source["SourceCommit"],
        "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
    );
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert_eq!(source["Schema"], 1);
    let account: AccountRecord = serde_json::from_value(source["Account"].clone()).unwrap();
    let database = std::env::var("RUST_SKILL_EDIT_FIXED_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_skill_edit_fixed_rust_")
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
    let mut sql = connect(&database, &password);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 21);
    let mut saves = 0;
    let mut faults = 0;
    for case in cases {
        let label = case["Name"].as_str().unwrap();
        let cached = scope(&account, case, "SelectedSnapshot");
        let before = scope(&account, case, "Before");
        let after = scope(&account, case, "After");
        let selected = row(&case["SelectedBefore"]);
        let cached_physical = cached
            .characters
            .iter()
            .find(|r| r.id == selected.id)
            .unwrap();
        same(
            source_selected_runtime(&cached, cached_physical).unwrap(),
            selected.clone(),
        );
        for presented in [cached_physical, &selected] {
            eprintln!("case {label} logical={}", presented == &selected);
            seed(&mut sql, &before);
            let fault = case["Fault"].as_bool().unwrap();
            if fault {
                sql.query_drop("CREATE TRIGGER skill_fixed_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='skill fixed save failed'").unwrap();
            }
            let op = case["Opcode"].as_u64().unwrap() as u16;
            let now = case["Now"].as_i64().unwrap();
            let body = decode(&case["Body"]);
            let result = skill_edit::execute_scoped(
                &store,
                SkillEditScope {
                    row: Some(presented),
                    account: Some(&account.id),
                    phase: "Town",
                    opcode: op,
                    body: &body,
                    now,
                    selected_snapshot: Some(&cached),
                },
            )
            .unwrap();
            if fault {
                sql.query_drop("DROP TRIGGER skill_fixed_fault").unwrap();
                faults += 1;
            }
            expected_frame(&result.ack, &case["Frame"], op);
            let actual = store.account_snapshot(&account.id).unwrap();
            equal_snapshot(&actual, &after);
            assert_eq!(
                result.saved.is_some(),
                case["Write"].as_bool().unwrap(),
                "{label}"
            );
            let logical = if let Some(saved) = result.saved {
                saves += 1;
                source_selected_runtime(&saved.snapshot, &saved.character).unwrap()
            } else {
                assert_eq!(actual.characters, before.characters);
                selected.clone()
            };
            same(logical.clone(), row(&case["SelectedAfter"]));
            let contract = PremiumView::read(&actual.globals, &account.id)
                .unwrap()
                .skill_contract(now);
            assert_eq!(
                skill19_body(&logical, NativeTpCatalog::pinned().unwrap(), contract).unwrap(),
                decode(&case["Panel19"]),
                "{label}"
            );
            let source_rows: Vec<CharacterRecord> =
                serde_json::from_value(case["LogicalAfterRows"].clone()).unwrap();
            for (got, want) in actual.characters.iter().zip(source_rows) {
                same(source_selected_runtime(&actual, got).unwrap(), want);
            }
        }
    }
    assert_eq!(saves, 8);
    assert_eq!(faults, 4);
    let initial = case_named(cases, "tcp-first");
    seed(&mut sql, &scope(&account, initial, "SelectedSnapshot"));
    let now = initial["Now"].as_u64().unwrap() * 1000;
    let (game, mut stream, mut seq) = join(store.clone(), &account, "aabbccddee77", now);
    tcp_case(&mut stream, &mut seq, initial);
    let fresh = store.account_snapshot(&account.id).unwrap();
    assert_eq!(
        fresh.characters[0].state().unwrap()["skills"],
        row(&initial["SelectedAfter"]).state().unwrap()["skills"]
    );
    // A source sibling's actual two offsetting saves produce the observed
    // unchanged counts + advanced hidden version. Apply that exact delta to
    // this isolated TCP fixture; do not change a selected physical row.
    let stale_reference = case_named(cases, "same-balance-slot");
    let source_before =
        &stale_reference["SelectedSnapshotGlobals"]["AccountFixedMaterials"][&account.id];
    let source_after = &stale_reference["BeforeGlobals"]["AccountFixedMaterials"][&account.id];
    assert_eq!(source_before["Counts"], source_after["Counts"]);
    let delta =
        source_after["Revision"].as_i64().unwrap() - source_before["Revision"].as_i64().unwrap();
    assert_eq!(delta, 2);
    let mut globals = fresh.globals.clone();
    let pool = &mut globals["AccountFixedMaterials"][&account.id];
    pool["Revision"] = json!(pool["Revision"].as_i64().unwrap() + delta);
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:rev,globals_json=:g WHERE singleton=1",
        params! {"rev"=>fresh.revision+delta,"g"=>globals.to_string()},
    )
    .unwrap();
    let stale = store.account_snapshot(&account.id).unwrap();
    for name in [
        "same-balance-slot",
        "same-balance-map",
        "same-balance-empty-slots",
        "same-balance-clear-absent",
        "same-balance-slot",
    ] {
        tcp_case(&mut stream, &mut seq, case_named(cases, name));
        let actual = store.account_snapshot(&account.id).unwrap();
        equal_snapshot(&actual, &stale);
    }
    drop(stream);
    game.stop();
    let reopened = Arc::new(
        NativeMysqlStore::open(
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
    let (game, mut stream, mut seq) = join(reopened.clone(), &account, "aabbccddee78", now + 1000);
    tcp_case(&mut stream, &mut seq, case_named(cases, "positive-map"));
    let current = reopened.account_snapshot(&account.id).unwrap();
    assert_eq!(
        current.globals["AccountFixedMaterials"][&account.id],
        stale.globals["AccountFixedMaterials"][&account.id]
    );
    assert_eq!(
        current.characters[0].state().unwrap()["skill_commands"],
        row(&case_named(cases, "positive-map")["SelectedAfter"])
            .state()
            .unwrap()["skill_commands"]
    );
    tcp_case(
        &mut stream,
        &mut seq,
        case_named(cases, "positive-repeat-map"),
    );
    equal_snapshot(&reopened.account_snapshot(&account.id).unwrap(), &current);
    drop(stream);
    game.stop();
    println!(
        "NATIVE_SKILL_EDIT_FIXED_PASS cases=21 views=2 saves={saves} faults={faults} stale-tcp=true relogin=true no-op-stale=true"
    );
}
