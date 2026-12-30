use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    selection_session::RequestedRoster,
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

#[path = "support/observed_arad.rs"]
mod observed_arad;

struct Clock {
    now: AtomicU64,
}
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.now.load(Ordering::SeqCst))
    }
}
fn bytes(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn client(stream: &mut TcpStream, opcode: u16, body: &[u8]) {
    let mut packet = vec![0; 13];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&opcode.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet.extend(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn frame(stream: &mut TcpStream) -> io::Result<Vec<u8>> {
    let mut head = [0; 16];
    stream.read_exact(&mut head)?;
    let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut packet = vec![0; size];
    packet[..16].copy_from_slice(&head);
    stream.read_exact(&mut packet[16..])?;
    Ok(packet)
}
fn silence(stream: &mut TcpStream) {
    stream
        .set_read_timeout(Some(Duration::from_millis(350)))
        .unwrap();
    let error = frame(stream).unwrap_err();
    assert!(matches!(
        error.kind(),
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
    ));
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
}
fn barrier(stream: &mut TcpStream, selected: bool, discard_setup_frames: bool) {
    client(stream, 637, &[]);
    loop {
        let packet = frame(stream).expect("actual read-only C637 completion barrier");
        if packet[0] == 1 && u16::from_le_bytes(packet[1..3].try_into().unwrap()) == 637 {
            let expected: &[u8] = if selected { &[0, 1, 0] } else { &[1, 0] };
            assert_eq!(&packet[16..], expected, "source C637 selected/roster ACK");
            break;
        }
        assert!(
            discard_setup_frames,
            "extra packet before the command completion barrier"
        );
    }
    silence(stream);
}
fn install(sql: &mut Conn, checkpoint: &Value) {
    for table in ["cn100_characters", "cn100_accounts", "cn100_documents"] {
        sql.query_drop(format!("DELETE FROM {table}")).unwrap();
    }
    for (ordinal, account) in checkpoint["Accounts"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
    {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)", params! {"id"=>account["Id"].as_str().unwrap(),"ordinal"=>ordinal as i32,"json"=>account.to_string()}).unwrap();
    }
    for (ordinal, raw) in checkpoint["Rows"].as_array().unwrap().iter().enumerate() {
        let row: CharacterRecord = serde_json::from_value(raw.clone()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)", params! {"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal as i32,"json"=>raw.to_string()}).unwrap();
    }
    for document in checkpoint["Documents"].as_array().unwrap() {
        sql.exec_drop("INSERT INTO cn100_documents(document_key,revision,payload) VALUES(:key,:revision,:payload)", params! {"key"=>document["Key"].as_str().unwrap(),"revision"=>document["Revision"].as_i64().unwrap(),"payload"=>document["Payload"].to_string()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:revision,globals_json=:globals WHERE singleton=1", params! {"revision"=>checkpoint["Revision"].as_i64().unwrap(),"globals"=>checkpoint["Globals"].to_string()}).unwrap();
}
fn checkpoint(sql: &mut Conn, expected: &Value) {
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    assert_eq!(revision, expected["Revision"].as_i64().unwrap());
    assert_eq!(
        serde_json::from_str::<Value>(&globals).unwrap(),
        expected["Globals"]
    );
    let rows: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value")
        .unwrap();
    assert_eq!(rows.len(), expected["Rows"].as_array().unwrap().len());
    for (actual, expected) in rows.into_iter().zip(expected["Rows"].as_array().unwrap()) {
        let mut actual: CharacterRecord = serde_json::from_str(&actual).unwrap();
        let expected: CharacterRecord = serde_json::from_value(expected.clone()).unwrap();
        assert_eq!(
            actual.state().unwrap(),
            expected.state().unwrap(),
            "complete physical state"
        );
        actual.state_json = expected.state_json.clone();
        assert_eq!(actual, expected, "complete role metadata");
    }
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value")
        .unwrap();
    assert_eq!(
        accounts
            .into_iter()
            .map(|raw| serde_json::from_str::<Value>(&raw).unwrap())
            .collect::<Vec<_>>(),
        *expected["Accounts"].as_array().unwrap()
    );
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    assert_eq!(
        documents.len(),
        expected["Documents"].as_array().unwrap().len()
    );
    for ((key, revision, payload), expected) in documents
        .into_iter()
        .zip(expected["Documents"].as_array().unwrap())
    {
        assert_eq!(key, expected["Key"].as_str().unwrap());
        assert_eq!(revision, expected["Revision"].as_i64().unwrap());
        assert_eq!(
            serde_json::from_str::<Value>(&payload).unwrap(),
            expected["Payload"]
        );
    }
}

fn cache(
    snapshot: &dof100_native_host::store::NativeAccountSnapshot,
) -> (Vec<CharacterRecord>, BTreeMap<u16, RequestedRoster>) {
    (
        snapshot.characters.clone(),
        snapshot
            .characters
            .iter()
            .map(|row| {
                (
                    row.id,
                    RequestedRoster::from_physical(snapshot, row).unwrap(),
                )
            })
            .collect(),
    )
}
fn cache_equals(
    roster: &[CharacterRecord],
    authority: &BTreeMap<u16, RequestedRoster>,
    expected: &Value,
) {
    let expected = expected.as_array().unwrap();
    assert_eq!(roster.len(), expected.len());
    assert_eq!(authority.len(), expected.len());
    for (physical, expected) in roster.iter().zip(expected) {
        let old = &authority[&physical.id];
        let original: CharacterRecord = serde_json::from_value(expected["Row"].clone()).unwrap();
        assert_eq!(
            old.row.state().unwrap(),
            original.state().unwrap(),
            "complete logical roster cache"
        );
        let mut metadata = old.row.clone();
        metadata.state_json = original.state_json.clone();
        assert_eq!(metadata, original, "all cached headers");
        assert_eq!(
            serde_json::to_value(old.fixed_revision).unwrap(),
            expected["FixedRevision"],
            "hidden fixed-material credential"
        );
    }
}
fn external(store: &NativeMysqlStore, owner: &str, step: &Value) {
    let before = store.account_snapshot(owner).unwrap();
    let mut row = before
        .characters
        .iter()
        .find(|row| u64::from(row.id) == step["Character"].as_u64().unwrap())
        .unwrap()
        .clone();
    let mut globals = before.globals.clone();
    let mut state = row.state().unwrap();
    match step["Kind"].as_str().unwrap() {
        "sibling" => {
            assert_eq!(row.slot, 1);
            state["inventory"]
                .as_array_mut()
                .unwrap()
                .push(serde_json::json!([70, 6002, 7]));
            row.level = 2;
            row.state_json = state.to_string();
        }
        "fixed" => {
            let delta = step["Delta"].as_i64().unwrap();
            assert!(matches!(delta, -1 | 1));
            let pool = &mut globals["AccountFixedMaterials"][owner];
            pool["Counts"][0] = serde_json::json!(pool["Counts"][0].as_i64().unwrap() + delta);
            pool["Revision"] = serde_json::json!(pool["Revision"].as_i64().unwrap() + 1);
        }
        "header" => {
            assert_eq!(step["Level"], 61);
            row.level = 61;
        }
        "gold" => {
            assert_eq!(step["Delta"], 1);
            state["gold"] = serde_json::json!(state["gold"].as_i64().unwrap() + 1);
            row.state_json = state.to_string();
        }
        _ => panic!("unknown isolated external operation"),
    }
    store
        .save_native_world_stage(&before, &row, &globals, true)
        .unwrap();
}

#[test]
#[ignore = "actual c1 fd72 three-box account cargo moves through full login/C4/TCP; isolated supervisor MySQL and source runner"]
fn actual_fd72_account_cargo_three_boxes_native_tcp() {
    source_account_cargo_native_tcp(false);
}

#[test]
#[ignore = "actual selected owner count mismatch: original same-owner paid warehouse prefix and exact native response order; isolated MySQL/TCP"]
fn actual_fd72_account_cargo_count_resync_native_tcp() {
    source_account_cargo_native_tcp(true);
}

fn source_account_cargo_native_tcp(count_resync_only: bool) {
    let raw =
        std::fs::read(std::env::var("CSHARP_ACCOUNT_BOXES_FD72_SOURCE_JSON").unwrap()).unwrap();
    assert!(raw.len() <= 67_108_864);
    let source: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(
        source["SourceCommit"],
        "fd72e69992bcdf9cf46257469944832420df8a28"
    );
    assert_eq!(
        source["Cases"].as_array().unwrap().len(),
        if count_resync_only { 0 } else { 60 }
    );
    let fixture = &source["Network"];
    let cases = fixture["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), if count_resync_only { 4 } else { 12 });
    if count_resync_only {
        assert!(cases.iter().map(|c| c["Name"].as_str().unwrap()).eq([
            "deposit-first",
            "repeat-deposit",
            "withdraw-first",
            "count-resync"
        ]));
    }
    let owner = std::env::var("RUST_ACCOUNT_BOXES_FD72_ACCOUNT").unwrap() + "_tcp";
    assert_eq!(fixture["Owner"], owner);
    let database = std::env::var("RUST_ACCOUNT_BOXES_FD72_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_boxfd72_rust_")
            .is_some_and(|suffix| !suffix.is_empty() && suffix.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_ACCOUNT_BOXES_FD72_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let login_password = std::env::var("RUST_ACCOUNT_BOXES_FD72_LOGIN_PASSWORD").unwrap();
    let mac = std::env::var("RUST_ACCOUNT_BOXES_FD72_MAC").unwrap();
    assert!(
        user.starts_with("cn100_audit_")
            && password.len() == 48
            && login_password.len() == 48
            && mac.len() == 12
    );
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
        password.clone(),
    )
    .unwrap();
    // The historical full workflow initializes the Rust schema in its
    // preceding source-SQL test. This standalone network-only workflow
    // starts with its own empty disposable schema instead.
    let store = Arc::new(
        if count_resync_only {
            NativeMysqlStore::initialize_empty(config)
        } else {
            NativeMysqlStore::open(config)
        }
        .unwrap(),
    );
    let options = OptsBuilder::new()
        .ip_or_hostname(Some("127.0.0.1"))
        .tcp_port(33360)
        .prefer_socket(false)
        .db_name(Some(database))
        .user(Some(user))
        .pass(Some(password));
    let mut sql = Conn::new(options.clone()).unwrap();
    install(&mut sql, &fixture["Initial"]);
    let now = fixture["InitialNowMillis"].as_u64().unwrap();
    let clock = Arc::new(Clock {
        now: AtomicU64::new(now),
    });
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    assert_eq!(
        auth.login(
            &serde_json::to_vec(
                &serde_json::json!({"account":owner,"password":login_password,"mac":mac})
            )
            .unwrap(),
            now
        )
        .unwrap()
        .status,
        200
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = NativeGameServer::start_with_clock_and_arad_entropy(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
        Arc::new(observed_arad::ObservedArad::new(&owner, &fixture["EntryEntropy"]).unwrap()),
    )
    .unwrap();
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    frame(&mut stream).unwrap();
    client(
        &mut stream,
        585,
        &[vec![0; 8], mac.as_bytes().to_vec()].concat(),
    );
    client(&mut stream, 8, &[]);
    barrier(&mut stream, false, true);
    checkpoint(&mut sql, &fixture["AfterRoster"]);
    println!("ACCOUNT_BOXES_FD72_TCP_CASE entry-c4");
    client(&mut stream, 4, &[0, 0]);
    barrier(&mut stream, true, true);
    checkpoint(&mut sql, &fixture["AfterEntry"]);
    let (mut roster, mut authority) = cache(&store.account_snapshot(&owner).unwrap());
    let mut total_frames = 0;
    let mut success = 0;
    let mut refusals = 0;
    for case in cases {
        println!(
            "ACCOUNT_BOXES_FD72_TCP_CASE {}",
            case["Name"].as_str().unwrap()
        );
        clock
            .now
            .store(case["NowMillis"].as_u64().unwrap(), Ordering::SeqCst);
        if case["Reselect"].as_bool().unwrap() {
            client(&mut stream, 7, &[]);
            barrier(&mut stream, false, true);
            client(&mut stream, 4, &[0, 0]);
            barrier(&mut stream, true, true);
            (roster, authority) = cache(&store.account_snapshot(&owner).unwrap());
        }
        if let Some(slot) = case["Selection"].as_u64() {
            assert_eq!(slot, 1);
            client(&mut stream, 4, &[slot as u8, 0]);
            barrier(&mut stream, true, true);
            let snapshot = store.account_snapshot(&owner).unwrap();
            let selected = snapshot
                .characters
                .iter()
                .find(|row| u64::from(row.slot) == slot)
                .unwrap();
            dof100_native_host::gold_contract_purchase::adopt_current_cache(
                &snapshot,
                selected,
                &mut roster,
                &mut authority,
            )
            .unwrap();
        }
        checkpoint(&mut sql, &case["BeforeExternal"]);
        for step in case["ExternalSteps"].as_array().unwrap() {
            external(&store, &owner, step);
            checkpoint(&mut sql, &step["After"]);
        }
        checkpoint(&mut sql, &case["Before"]);
        cache_equals(&roster, &authority, &case["CacheBefore"]);
        let current: CharacterRecord = serde_json::from_value(case["Selected"].clone()).unwrap();
        if case["Name"] == "stale-hidden-version" {
            assert!(case["RawMatchesCurrent"].as_bool().unwrap());
            assert_ne!(case["SelectedFixedRevision"], case["CurrentFixedRevision"]);
            assert_eq!(case["ExternalSteps"].as_array().unwrap().len(), 2);
        }
        let is_count_resync = count_resync_only && case["Name"] == "count-resync";
        if is_count_resync {
            assert_eq!(case["Success"], false);
            assert_eq!(case["Resync"], true);
            assert_eq!(case["RawMatchesCurrent"], true);
            assert!(case["SelectedFixedRevision"] == case["CurrentFixedRevision"]);
            assert!(case["Before"] == case["After"]);
            assert_eq!(case["Frames"].as_array().unwrap().len(), 3);
            assert_eq!(current.account_id, owner);
        }
        client(&mut stream, 19, &bytes(&case["Body"]));
        for (index, expected) in case["Frames"].as_array().unwrap().iter().enumerate() {
            let expected = bytes(expected);
            let actual = frame(&mut stream).unwrap();
            if is_count_resync {
                // Ordered wire headers and first payload field, independently
                // of the oracle's complete frame equality assertions below.
                let (class, opcode, first_body) = [(1, 19, 0), (0, 13, 0), (0, 13, 12)][index];
                assert_eq!(
                    (
                        actual[0],
                        u16::from_le_bytes(actual[1..3].try_into().unwrap()),
                        actual[16]
                    ),
                    (class, opcode, first_body)
                );
            }
            assert_eq!(
                &actual[..7],
                &expected[..7],
                "actual source frame kind/length"
            );
            assert_eq!(
                &actual[13..],
                &expected[13..],
                "complete actual source frame payload"
            );
            assert_eq!(
                dof100_wire::checksum(&actual[11..]).to_le_bytes(),
                actual[7..11]
            );
            total_frames += 1;
        }
        barrier(&mut stream, true, false);
        checkpoint(&mut sql, &case["After"]);
        if case["Success"].as_bool().unwrap() || case["Resync"].as_bool().unwrap() {
            let saved = store.account_snapshot(&owner).unwrap();
            let current = saved
                .characters
                .iter()
                .find(|row| row.id == current.id)
                .unwrap();
            dof100_native_host::gold_contract_purchase::adopt_current_cache(
                &saved,
                current,
                &mut roster,
                &mut authority,
            )
            .unwrap();
        }
        if case["Success"].as_bool().unwrap() {
            success += 1;
        } else {
            refusals += 1;
            assert_eq!(case["Before"], case["After"]);
        }
        cache_equals(&roster, &authority, &case["CacheAfter"]);
    }
    drop(stream);
    server.stop();
    checkpoint(&mut sql, &fixture["AfterClose"]);
    if count_resync_only {
        assert_eq!((success, refusals, total_frames), (3, 1, 12));
        println!(
            "RUST_ACCOUNT_CARGO_COUNT_RESYNC_PASS commands=4 setup=3 rejected=1 ordered=3 no_write=1"
        );
    } else {
        assert_eq!((success, refusals), (7, 5));
        println!(
            "RUST_ACCOUNT_BOXES_FD72_TCP_PASS commands=12 success=7 rejected=5 frames={total_frames}"
        );
    }
}
