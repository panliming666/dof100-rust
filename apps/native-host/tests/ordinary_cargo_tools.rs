// Independent normal owner cargo tool use parity on dedicated loopback SQL only.
// Source fixture has controlled existing ordinary standalone tools; no acquisition,
// fee, Pass activation, shared warehouse or other supply use.
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins, hash_csharp_password},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRepository, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn decode(v: &Value) -> Vec<u8> {
    STANDARD.decode(v.as_str().unwrap()).unwrap()
}
fn send(stream: &mut TcpStream, op: u16, body: &[u8]) {
    let mut packet = vec![0u8; 13];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&op.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet.extend(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn frame(stream: &mut TcpStream) -> Vec<u8> {
    let mut head = [0u8; 16];
    stream.read_exact(&mut head).expect("isolated frame header");
    let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut out = vec![0; size];
    out[..16].copy_from_slice(&head);
    stream
        .read_exact(&mut out[16..])
        .expect("isolated frame body");
    out
}
fn key(f: &[u8], class: u8, op: u16) -> bool {
    f.len() >= 16 && f[0] == class && u16::from_le_bytes(f[1..3].try_into().unwrap()) == op
}
fn exchange(stream: &mut TcpStream, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
    send(stream, op, body);
    send(stream, 637, &[]);
    let mut frames = Vec::new();
    for _ in 0..512 {
        let next = frame(stream);
        if key(&next, 1, 637) {
            return frames;
        }
        frames.push(next);
    }
    panic!("isolated command barrier");
}
fn open_tcp(address: SocketAddr, device: &str) -> TcpStream {
    let mut stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    frame(&mut stream);
    send(
        &mut stream,
        585,
        &[vec![0; 8], device.as_bytes().to_vec()].concat(),
    );
    let roster = exchange(&mut stream, 8, &[]);
    assert!(
        roster.iter().any(|f| key(f, 0, 2)),
        "ordinary source-shaped roster"
    );
    stream
}
fn select(stream: &mut TcpStream) {
    let frames = exchange(stream, 4, &[0, 0]);
    assert!(
        frames.iter().any(|f| key(f, 1, 4) && f.get(16) == Some(&1)),
        "normal own selection"
    );
}
fn retire(mut stream: TcpStream) {
    send(&mut stream, 3, &[0]);
    let mut ack = false;
    for _ in 0..32 {
        if key(&frame(&mut stream), 1, 3) {
            ack = true;
            break;
        }
    }
    assert!(ack, "normal logout");
    drop(stream);
    std::thread::sleep(Duration::from_millis(100));
}
fn random_suffix(value: &str, prefix: &str, len: usize) -> bool {
    value.strip_prefix(prefix).is_some_and(|v| {
        v.len() == len
            && v.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}
fn physical(sql: &mut Conn) -> Value {
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let characters: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    json!({"Accounts":accounts,"Characters":characters,"Documents":documents,
        "Revision":revision,"Globals":globals})
}
fn characters(snapshot: &Value) -> Vec<CharacterRecord> {
    snapshot["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| serde_json::from_str::<CharacterRecord>(row.as_str().unwrap()).unwrap())
        .collect()
}
fn selected(snapshot: &Value, id: u16) -> CharacterRecord {
    characters(snapshot)
        .into_iter()
        .find(|r| r.id == id)
        .unwrap()
}
fn bag_rows(state: &Value) -> Vec<(i32, i64, i64)> {
    // The controlled fixture is wholly permanent, positive, exact physical
    // consumable triples. Do not discard any unexpected row for comparison.
    let mut out = Vec::new();
    if let Some(rows) = state["inventory"].as_array() {
        for row in rows {
            let cells = row.as_array().expect("original physical inventory triple");
            assert_eq!(cells.len(), 3);
            let slot = i32::try_from(cells[0].as_i64().unwrap()).unwrap();
            let item = cells[1].as_i64().unwrap();
            let count = cells[2].as_i64().unwrap();
            assert!(slot >= 3 && item > 0 && count > 0);
            out.push((slot, item, count));
        }
    }
    out.sort_unstable();
    assert!(out.windows(2).all(|w| w[0].0 != w[1].0));
    out
}
fn projection(row: &CharacterRecord, now: i64) -> Value {
    let state = row.state().unwrap();
    let bag = bag_rows(&state);
    let mut cargo = dof100_native_host::personal_cargo::rows(&state, now).unwrap();
    cargo.sort_unstable();
    assert!(cargo.windows(2).all(|w| w[0].0 != w[1].0));
    // Both sides compare actual raw cargo tuples plus the original read.
    assert_eq!(
        cargo.len(),
        state["personal_cargo_items"].as_array().unwrap().len()
    );
    assert!(
        cargo
            .iter()
            .all(|(slot, item, count)| *slot >= 0 && *item > 0 && *count > 0)
    );
    let stage = state["personal_cargo_expansion_stage"].as_u64().unwrap();
    let capacity = dof100_native_host::personal_cargo::cargo_capacity(&state);
    assert!(stage <= 16 && u64::from(capacity) == 8 + 16 * stage);
    assert!(cargo.iter().all(|r| r.0 < i32::from(capacity)));
    json!({"Bag":bag,"Cargo":cargo,"Stage":stage,"Capacity":capacity,
        "Locks":state["inventory_locks"],"Gold":state["gold"],"Cera":state["cera"]})
}
fn totals(projection: &Value) -> BTreeMap<i64, i64> {
    let mut totals = BTreeMap::new();
    for name in ["Bag", "Cargo"] {
        for row in projection[name].as_array().unwrap() {
            let item = row[1].as_i64().unwrap();
            let count = row[2].as_i64().unwrap();
            let entry = totals.entry(item).or_insert(0i64);
            *entry = (*entry).checked_add(count).unwrap();
        }
    }
    totals
}
fn check_physical(before: &Value, after: &Value, role: u16, changed: bool) {
    assert_eq!(
        after["Revision"].as_i64().unwrap(),
        before["Revision"].as_i64().unwrap() + i64::from(changed)
    );
    if !changed {
        assert!(before == after, "rejected/noop physical equality");
        return;
    }
    for name in ["Globals", "Accounts", "Documents"] {
        assert!(
            before[name] == after[name],
            "ordinary cargo tool non-role physical equality"
        );
    }
    let mut old = selected(before, role);
    let next = selected(after, role);
    let mut old_state = old.state().unwrap();
    let mut next_state = next.state().unwrap();
    old.state_json = next.state_json.clone();
    assert!(old == next, "ordinary cargo tool role identity unchanged");
    for name in ["inventory", "personal_cargo_expansion_stage"] {
        old_state.as_object_mut().unwrap().remove(name);
        next_state.as_object_mut().unwrap().remove(name);
    }
    assert!(
        old_state == next_state,
        "ordinary cargo tool other role fields unchanged"
    );
    assert!(
        characters(before)
            .into_iter()
            .filter(|r| r.id != role)
            .eq(characters(after).into_iter().filter(|r| r.id != role)),
        "own sibling and independent role unchanged"
    );
}
fn expected_names() -> Vec<String> {
    [
        "empty-slot",
        "wrong-item",
        "locked-tool",
        "silver-rollback",
        "silver-use",
        "silver-repeat",
        "gold-rollback",
        "gold-use",
        "lower-silver",
        "gold-repeat",
        "gold-reselect",
        "silver-reconnect",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}

#[test]
#[ignore = "actual fixed C# and native normal owner cargo tool use on independent loopback MySQL"]
fn actual_csharp_ordinary_cargo_tools_only() {
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_CARGO_TOOL_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert!(
        fixture["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && fixture["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
            && fixture["OrdinaryCargoTools"] == true
            && fixture["ControlledExistingHoldings"] == true
            && fixture["Complete"] == true
    );
    let cases = fixture["Cases"].as_array().unwrap();
    let names = expected_names();
    assert_eq!((cases.len(), names.len()), (12, 12));
    let source: CharacterRecord = serde_json::from_value(fixture["Role"].clone()).unwrap();
    let sibling: CharacterRecord = serde_json::from_value(fixture["Sibling"].clone()).unwrap();
    let other: CharacterRecord = serde_json::from_value(fixture["Other"].clone()).unwrap();
    let name = std::env::var("RUST_CARGO_TOOL_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_cargo_tool_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CARGO_TOOL_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("RUST_CARGO_TOOL_TEST_ACCOUNT").unwrap();
    let owner_password = std::env::var("RUST_CARGO_TOOL_LOGIN_PASSWORD").unwrap();
    let device = std::env::var("RUST_CARGO_TOOL_TEST_MAC").unwrap();
    let foreign = std::env::var("RUST_CARGO_TOOL_OTHER_ACCOUNT").unwrap();
    let foreign_password = std::env::var("RUST_CARGO_TOOL_OTHER_PASSWORD").unwrap();
    assert!(
        random_suffix(&user, "audit_", 12)
            && random_suffix(&password, "", 48)
            && random_suffix(&owner, "fixture_", 12)
            && random_suffix(&owner_password, "", 48)
            && random_suffix(&device, "", 12)
            && random_suffix(&foreign, "fixture_", 12)
            && random_suffix(&foreign_password, "", 48)
    );
    assert!(
        owner != foreign
            && source.account_id == owner
            && sibling.account_id == owner
            && other.account_id == foreign
            && source.id != sibling.id
            && source.id != other.id
    );
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &name,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let pending = Arc::new(PendingLogins::default());
    let instant = cases[0]["Now"].as_u64().unwrap();
    let clock = Arc::new(Clock(AtomicU64::new(instant)));
    let created = (instant / 1000) as i64;
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    assert!(
        store
            .create_account(
                &owner,
                &hash_csharp_password(&owner_password).unwrap(),
                created
            )
            .unwrap()
    );
    let mut local = Vec::new();
    for row in [&source, &sibling] {
        let role_name = NativeEncodedRoleName::from_decoded(codec, &row.name).unwrap();
        let branch = (row.state().unwrap()["grow_type"].as_u64().unwrap() as u8) & 15;
        local.push(
            store
                .create_character(&owner, &role_name, row.job, branch, 50, created)
                .unwrap()
                .unwrap(),
        );
    }
    assert!(
        store
            .create_account(
                &foreign,
                &hash_csharp_password(&foreign_password).unwrap(),
                created
            )
            .unwrap()
    );
    let other_name = NativeEncodedRoleName::from_decoded(codec, &other.name).unwrap();
    let other_branch = (other.state().unwrap()["grow_type"].as_u64().unwrap() as u8) & 15;
    local.push(
        store
            .create_character(&foreign, &other_name, other.job, other_branch, 50, created)
            .unwrap()
            .unwrap(),
    );
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(name))
            .user(Some(user))
            .pass(Some(password)),
    )
    .unwrap();
    // Import only the three original synthetic records before starting any
    // host. Bind exact normal-created identity/owner and prior physical row.
    for ((generated, original), key) in local
        .iter()
        .zip([&source, &sibling, &other])
        .zip(["Role", "Sibling", "Other"])
    {
        assert!(
            generated.id == original.id
                && generated.account_id == original.account_id
                && generated.slot == original.slot
                && generated.job == original.job
        );
        let previous: String = sql.exec_first(
            "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id AND account_id=:owner",
            params!{"id"=>original.id,"owner"=>&original.account_id},
        ).unwrap().unwrap();
        assert!(serde_json::from_str::<CharacterRecord>(&previous).unwrap() == *generated);
        if original.id != source.id {
            sql.exec_drop("UPDATE cn100_characters SET snapshot_json=:row WHERE character_id=:id AND account_id=:owner AND snapshot_json=:previous",
                params!{"row"=>fixture[key].to_string(),"id"=>original.id,"owner"=>&original.account_id,"previous"=>previous}).unwrap();
            assert_eq!(sql.affected_rows(), 1);
        }
    }
    // Commit the controlled owner's existing holdings through the original
    // Cera-preserving CAS before starting any host. The source prepares missing
    // wallets for all actual durable role owners at this ordinary save boundary.
    let prior_physical = physical(&mut sql);
    let prior = store.account_snapshot(&owner).unwrap();
    assert!(
        prior.revision == prior_physical["Revision"].as_i64().unwrap()
            && selected(&prior_physical, source.id) == local[0]
            && selected(&prior_physical, sibling.id) == sibling
            && selected(&prior_physical, other.id) == other
            && prior.characters.iter().any(|r| r == &local[0])
            && prior.characters.iter().any(|r| r == &sibling)
    );
    let mut expected_globals: Value =
        serde_json::from_str(prior_physical["Globals"].as_str().unwrap()).unwrap();
    assert!(expected_globals == prior.globals);
    let wallets = expected_globals
        .as_object_mut()
        .unwrap()
        .entry("AccountCera")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .unwrap();
    for row in characters(&prior_physical) {
        assert!(row.state().unwrap()["cera"].as_i64() == Some(0));
        let existing = wallets.entry(row.account_id).or_insert(json!(0));
        assert!(existing.as_i64() == Some(0));
    }
    assert!(source.state().unwrap()["cera"].as_i64() == Some(0));
    assert!(wallets.len() == 2 && wallets.contains_key(&owner) && wallets.contains_key(&foreign));
    let setup = store
        .save_native_character_no_cera_delta_stage(&prior, &source)
        .unwrap();
    let established = physical(&mut sql);
    assert_eq!(setup.snapshot.revision, prior.revision + 1);
    assert!(setup.snapshot.globals == expected_globals && setup.character == source);
    assert_eq!(
        established["Revision"].as_i64().unwrap(),
        prior.revision + 1
    );
    assert!(
        serde_json::from_str::<Value>(established["Globals"].as_str().unwrap()).unwrap()
            == expected_globals
            && established["Accounts"] == prior_physical["Accounts"]
            && established["Documents"] == prior_physical["Documents"]
            && selected(&established, source.id) == source
            && selected(&established, sibling.id) == sibling
            && selected(&established, other.id) == other
    );
    let auth = AuthService::new(store.clone(), pending.clone());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let server = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let open = || {
        let now = clock.0.load(Ordering::SeqCst);
        assert_eq!(
            auth.login(
                &serde_json::to_vec(
                    &json!({"account":owner,"password":owner_password,"mac":device})
                )
                .unwrap(),
                now
            )
            .unwrap()
            .status,
            200
        );
        open_tcp(address, &device)
    };
    let mut stream = open();
    select(&mut stream);
    println!("CARGO_TOOLS_CHECK selection");
    let initial = physical(&mut sql);
    let expected_initial = &fixture["Initial"];
    assert!(
        projection(&selected(&initial, source.id), created) == *expected_initial,
        "initial actual physical holdings"
    );
    let mut expected_totals = totals(expected_initial);
    let mut stage = 0u64;
    let mut successes = 0;
    let mut faults = 0;

    for (case, expected_name) in cases.iter().zip(names) {
        assert!(case["Name"] == expected_name);
        println!("CARGO_TOOLS_CASE {expected_name}");
        let now = case["Now"].as_u64().unwrap();
        clock.0.store(now, Ordering::SeqCst);
        if case["Reselect"] == true {
            let frames = exchange(&mut stream, 7, &[]);
            assert!(frames.iter().any(|f| key(f, 1, 7) && f.get(16) == Some(&1)));
            select(&mut stream);
        }
        if case["Reconnect"] == true {
            retire(stream);
            stream = open();
            select(&mut stream);
        }
        let before = physical(&mut sql);
        let prior = selected(&before, source.id);
        assert!(
            projection(&prior, (now / 1000) as i64) == case["Before"],
            "actual baseline"
        );
        let op = u16::try_from(case["Opcode"].as_u64().unwrap()).unwrap();
        assert_eq!(op, 44);
        let body = decode(&case["Body"]);
        assert!(body.len() == 15 && body[2] == 0);
        let item = u32::from_le_bytes(body[7..11].try_into().unwrap());
        let target = match item {
            110 => 2,
            68 => 4,
            _ => panic!("ordinary standalone tool scope"),
        };
        assert_eq!(case["Before"]["Stage"].as_u64().unwrap(), stage);
        let success = case["Success"].as_bool().unwrap();
        let fault = case["Fault"].as_bool().unwrap();
        if fault {
            faults += 1;
            sql.query_drop("CREATE TRIGGER ordinary_cargo_tool_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'").unwrap();
        }
        let frames = exchange(&mut stream, op, &body);
        if fault {
            sql.query_drop("DROP TRIGGER ordinary_cargo_tool_fault")
                .unwrap();
        }
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), expected.len(), "actual source frame count");
        for (actual, want) in frames.iter().zip(expected) {
            let want = decode(want);
            assert!(
                actual[..7] == want[..7] && actual[13..] == want[13..],
                "actual source frame"
            );
            assert!(dof100_wire::checksum(&actual[11..]).to_le_bytes() == actual[7..11]);
        }
        let ack = frames.iter().filter(|f| key(f, 1, op)).collect::<Vec<_>>();
        assert!(
            ack.len() == 1 && ack[0].get(16) == Some(&u8::from(case["Success"].as_bool().unwrap()))
        );
        println!("CARGO_TOOLS_CHECK source-frames");
        let after = physical(&mut sql);
        check_physical(&before, &after, source.id, success);
        let actual = projection(&selected(&after, source.id), (now / 1000) as i64);
        if success {
            assert!(stage < target);
            stage = target;
            successes += 1;
            let count = expected_totals.get_mut(&i64::from(item)).unwrap();
            assert!(*count > 0);
            *count -= 1;
            assert_eq!(frames.len(), 5);
            assert!(
                key(&frames[0], 1, 44)
                    && key(&frames[1], 0, 14)
                    && key(&frames[2], 0, 66)
                    && key(&frames[3], 0, 488)
                    && key(&frames[4], 0, 488)
            );
            assert_eq!(frames[2][16..], [1, 0, (8 + 16 * stage) as u8, 0]);
        } else {
            assert!(frames[0].len() == 28 && frames[0][16..20] == [0, 20, 0, 0]);
        }
        assert!(
            actual == case["After"]
                && totals(&actual) == expected_totals
                && actual["Stage"].as_u64().unwrap() == stage
                && actual["Capacity"].as_u64().unwrap() == 8 + 16 * stage,
            "actual physical existing tool quantity and original stage"
        );
        println!("CARGO_TOOLS_CHECK physical");
    }
    let final_row = selected(&physical(&mut sql), source.id);
    let final_projection = projection(&final_row, (clock.0.load(Ordering::SeqCst) / 1000) as i64);
    assert!(final_projection == fixture["Final"] && totals(&final_projection) == expected_totals);
    assert_eq!((stage, successes, faults), (4, 2, 2));
    retire(stream);
    server.stop();
    println!(
        "NATIVE_ORDINARY_CARGO_TOOLS_PASS templates=2 cases=12 success=2 rejected=10 rollback=2 final-capacity=72 controlled-held=1"
    );
}
