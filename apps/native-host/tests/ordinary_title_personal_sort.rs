// Independent normal owner custody parity on dedicated loopback SQL only.
// Source fixture has controlled existing ordinary holdings; no acquisition,
// mail, shared warehouse, transaction with other players or item use.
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
    // ordinary title/material triples. Do not discard any unexpected row for comparison.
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
    assert_eq!(state["personal_cargo_expansion_stage"].as_u64(), Some(0));
    assert_eq!(
        dof100_native_host::personal_cargo::cargo_capacity(&state),
        8
    );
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
    json!({"Bag":bag,"Cargo":cargo,"Locks":state["inventory_locks"]})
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
            "ordinary custody non-role physical equality"
        );
    }
    let mut old = selected(before, role);
    let next = selected(after, role);
    let mut old_state = old.state().unwrap();
    let mut next_state = next.state().unwrap();
    old.state_json = next.state_json.clone();
    assert!(old == next, "ordinary custody role identity unchanged");
    old_state
        .as_object_mut()
        .unwrap()
        .remove("personal_cargo_items");
    next_state
        .as_object_mut()
        .unwrap()
        .remove("personal_cargo_items");
    assert!(
        old_state == next_state,
        "ordinary custody other role fields unchanged"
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
        "sort-invalid-order",
        "sort-rollback",
        "sort-original-stable",
        "sort-repeat-noop",
        "sort-reselect-noop",
        "sort-reconnect-noop",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect()
}
#[test]
#[ignore = "actual fixed C# and native normal owner custody on independent loopback MySQL"]
fn actual_csharp_ordinary_title_personal_sort_only() {
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_TITLE_SORT_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert!(
        fixture["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && fixture["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
            && fixture["OrdinaryTitlePersonalSort"] == true
            && fixture["ControlledExistingHoldings"] == true
            && fixture["Complete"] == true
    );
    let cases = fixture["Cases"].as_array().unwrap();
    let names = expected_names();
    assert_eq!((cases.len(), names.len()), (6, 6));
    let source: CharacterRecord = serde_json::from_value(fixture["Role"].clone()).unwrap();
    let sibling: CharacterRecord = serde_json::from_value(fixture["Sibling"].clone()).unwrap();
    let other: CharacterRecord = serde_json::from_value(fixture["Other"].clone()).unwrap();
    let name = std::env::var("RUST_TITLE_SORT_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_title_sort_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_TITLE_SORT_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("RUST_TITLE_SORT_TEST_ACCOUNT").unwrap();
    let owner_password = std::env::var("RUST_TITLE_SORT_LOGIN_PASSWORD").unwrap();
    let device = std::env::var("RUST_TITLE_SORT_TEST_MAC").unwrap();
    let foreign = std::env::var("RUST_TITLE_SORT_OTHER_ACCOUNT").unwrap();
    let foreign_password = std::env::var("RUST_TITLE_SORT_OTHER_PASSWORD").unwrap();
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
    println!("TITLE_PERSONAL_SORT_CHECK selection");
    let initial = physical(&mut sql);
    let expected_initial = &fixture["Initial"];
    assert!(
        projection(&selected(&initial, source.id), created) == *expected_initial,
        "initial actual physical holdings"
    );
    const TITLE: i64 = 400330062;
    let initial_totals = totals(expected_initial);
    assert_eq!(initial_totals.get(&TITLE), Some(&3));
    let count_titles = |projection: &Value, name: &str| {
        projection[name]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r[1].as_i64() == Some(TITLE))
            .map(|r| {
                assert_eq!(r[2].as_i64(), Some(1));
                1usize
            })
            .sum::<usize>()
    };
    assert_eq!(
        (
            count_titles(expected_initial, "Bag"),
            count_titles(expected_initial, "Cargo")
        ),
        (0, 3)
    );
    let mut successes = 0;
    let mut rejects = 0;
    let mut faults = 0;
    for (case, expected_name) in cases.iter().zip(names) {
        assert!(case["Name"] == expected_name);
        println!("TITLE_PERSONAL_SORT_CASE {expected_name}");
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
        assert_eq!(op, 20);
        let body = decode(&case["Body"]);
        assert_eq!(
            body,
            [
                6,
                0,
                0,
                0,
                16,
                2,
                24,
                0,
                32,
                u8::from(expected_name == "sort-invalid-order")
            ]
        );
        let success = !matches!(
            expected_name.as_str(),
            "sort-invalid-order" | "sort-rollback"
        );
        let changed = expected_name == "sort-original-stable";
        assert!(
            case["Success"].as_bool() == Some(success)
                && case["Changed"].as_bool() == Some(changed)
        );
        if success {
            successes += 1;
        } else {
            rejects += 1;
        }
        let fault = case["Fault"].as_bool().unwrap();
        assert_eq!(fault, expected_name == "sort-rollback");
        if fault {
            faults += 1;
            sql.query_drop("CREATE TRIGGER title_personal_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'").unwrap();
        }
        let frames = exchange(&mut stream, op, &body);
        if fault {
            sql.query_drop("DROP TRIGGER title_personal_sort_fault")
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
        println!("TITLE_PERSONAL_SORT_CHECK source-frames");
        let after = physical(&mut sql);
        check_physical(
            &before,
            &after,
            source.id,
            case["Changed"].as_bool().unwrap(),
        );
        let actual = projection(&selected(&after, source.id), (now / 1000) as i64);
        assert!(
            actual == case["After"]
                && totals(&actual) == initial_totals
                && count_titles(&actual, "Bag") + count_titles(&actual, "Cargo") == 3,
            "actual physical quantity conservation"
        );
        println!("TITLE_PERSONAL_SORT_CHECK physical");
    }
    let final_row = selected(&physical(&mut sql), source.id);
    let final_projection = projection(&final_row, (clock.0.load(Ordering::SeqCst) / 1000) as i64);
    assert!(final_projection == fixture["Final"] && totals(&final_projection) == initial_totals);
    assert_eq!(
        (
            count_titles(&final_projection, "Bag"),
            count_titles(&final_projection, "Cargo")
        ),
        (0, 3)
    );
    assert_eq!((successes, rejects, faults), (4, 2, 1));
    let body = dof100_native_host::personal_cargo::personal_cargo_body(
        &final_row,
        (clock.0.load(Ordering::SeqCst) / 1000) as i64,
    )
    .unwrap();
    assert_eq!(body.len(), 5 + 4 * 153 + 1);
    for slot in [1usize, 2, 3] {
        let at = 5 + slot * 153;
        assert_eq!(
            u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
            slot as u16
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
            TITLE as u32
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
            1
        );
        assert_eq!(
            u16::from_le_bytes(body[at + 11..at + 13].try_into().unwrap()),
            0
        );
    }
    retire(stream);
    server.stop();
    println!(
        "NATIVE_ORDINARY_TITLE_PERSONAL_SORT_PASS templates=1 cases=6 success=4 rejected=2 rollback=1 controlled-held=1"
    );
}

#[test]
#[ignore = "actual fixed C# and native normal owner custody on independent loopback MySQL"]
fn actual_csharp_ordinary_cargo_tool_personal_sort_only() {
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_CARGO_TOOL_SORT_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert!(
        fixture["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && fixture["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
            && fixture["OrdinaryCargoToolPersonalSort"] == true
            && fixture["ControlledExistingHoldings"] == true
            && fixture["Complete"] == true
    );
    let cases = fixture["Cases"].as_array().unwrap();
    let names = expected_names();
    assert_eq!((cases.len(), names.len()), (6, 6));
    let source: CharacterRecord = serde_json::from_value(fixture["Role"].clone()).unwrap();
    let sibling: CharacterRecord = serde_json::from_value(fixture["Sibling"].clone()).unwrap();
    let other: CharacterRecord = serde_json::from_value(fixture["Other"].clone()).unwrap();
    let name = std::env::var("RUST_CARGO_TOOL_SORT_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_cargo_tool_sort_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CARGO_TOOL_SORT_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("RUST_CARGO_TOOL_SORT_TEST_ACCOUNT").unwrap();
    let owner_password = std::env::var("RUST_CARGO_TOOL_SORT_LOGIN_PASSWORD").unwrap();
    let device = std::env::var("RUST_CARGO_TOOL_SORT_TEST_MAC").unwrap();
    let foreign = std::env::var("RUST_CARGO_TOOL_SORT_OTHER_ACCOUNT").unwrap();
    let foreign_password = std::env::var("RUST_CARGO_TOOL_SORT_OTHER_PASSWORD").unwrap();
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
    println!("CARGO_TOOL_PERSONAL_SORT_CHECK selection");
    let initial = physical(&mut sql);
    let expected_initial = &fixture["Initial"];
    assert!(
        projection(&selected(&initial, source.id), created) == *expected_initial,
        "initial actual physical holdings"
    );
    let initial_totals = totals(expected_initial);
    assert_eq!(
        (initial_totals.get(&68), initial_totals.get(&110)),
        (Some(&5), Some(&6))
    );
    let count_tools = |projection: &Value, name: &str| {
        projection[name]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| matches!(r[1].as_i64(), Some(68 | 110)))
            .map(|r| {
                assert!(r[2].as_i64().is_some_and(|count| count > 0));
                1usize
            })
            .sum::<usize>()
    };
    assert_eq!(
        (
            count_tools(expected_initial, "Bag"),
            count_tools(expected_initial, "Cargo")
        ),
        (0, 5)
    );
    let mut successes = 0;
    let mut rejects = 0;
    let mut faults = 0;
    for (case, expected_name) in cases.iter().zip(names) {
        assert!(case["Name"] == expected_name);
        println!("CARGO_TOOL_PERSONAL_SORT_CASE {expected_name}");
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
        assert_eq!(op, 20);
        let body = decode(&case["Body"]);
        assert_eq!(
            body,
            [
                6,
                0,
                0,
                0,
                16,
                2,
                24,
                0,
                32,
                u8::from(expected_name == "sort-invalid-order")
            ]
        );
        let success = !matches!(
            expected_name.as_str(),
            "sort-invalid-order" | "sort-rollback"
        );
        let changed = expected_name == "sort-original-stable";
        assert!(
            case["Success"].as_bool() == Some(success)
                && case["Changed"].as_bool() == Some(changed)
        );
        if success {
            successes += 1;
        } else {
            rejects += 1;
        }
        let fault = case["Fault"].as_bool().unwrap();
        assert_eq!(fault, expected_name == "sort-rollback");
        if fault {
            faults += 1;
            sql.query_drop("CREATE TRIGGER cargo_tool_personal_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'").unwrap();
        }
        let frames = exchange(&mut stream, op, &body);
        if fault {
            sql.query_drop("DROP TRIGGER cargo_tool_personal_sort_fault")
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
        println!("CARGO_TOOL_PERSONAL_SORT_CHECK source-frames");
        let after = physical(&mut sql);
        check_physical(
            &before,
            &after,
            source.id,
            case["Changed"].as_bool().unwrap(),
        );
        let actual = projection(&selected(&after, source.id), (now / 1000) as i64);
        assert!(
            actual == case["After"]
                && totals(&actual) == initial_totals
                && count_tools(&actual, "Bag") == 0
                && count_tools(&actual, "Cargo") == 5,
            "actual physical quantity conservation"
        );
        println!("CARGO_TOOL_PERSONAL_SORT_CHECK physical");
    }
    let final_row = selected(&physical(&mut sql), source.id);
    let final_projection = projection(&final_row, (clock.0.load(Ordering::SeqCst) / 1000) as i64);
    assert!(final_projection == fixture["Final"] && totals(&final_projection) == initial_totals);
    assert_eq!(
        (
            count_tools(&final_projection, "Bag"),
            count_tools(&final_projection, "Cargo")
        ),
        (0, 5)
    );
    assert_eq!((successes, rejects, faults), (4, 2, 1));
    let body = dof100_native_host::personal_cargo::personal_cargo_body(
        &final_row,
        (clock.0.load(Ordering::SeqCst) / 1000) as i64,
    )
    .unwrap();
    assert_eq!(body.len(), 5 + 5 * 153 + 1);
    for (slot, item, count) in [
        (0usize, 68u32, 1u32),
        (1, 68, 4),
        (2, 110, 3),
        (3, 110, 2),
        (4, 110, 1),
    ] {
        let at = 5 + slot * 153;
        assert_eq!(
            u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
            slot as u16
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
            item
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
            count
        );
        assert_eq!(
            u16::from_le_bytes(body[at + 11..at + 13].try_into().unwrap()),
            0
        );
    }
    retire(stream);
    server.stop();
    println!(
        "NATIVE_ORDINARY_CARGO_TOOL_PERSONAL_SORT_PASS templates=2 stacks=5 cases=6 success=4 rejected=2 rollback=1 controlled-held=1"
    );
}

#[test]
#[ignore = "actual fixed C# and native normal owner custody on independent loopback MySQL"]
fn actual_csharp_ordinary_cargo_mixed_personal_sort_only() {
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_CARGO_MIXED_SORT_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert!(
        fixture["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && fixture["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
            && fixture["OrdinaryCargoMixedPersonalSort"] == true
            && fixture["ControlledExistingHoldings"] == true
            && fixture["Complete"] == true
    );
    let cases = fixture["Cases"].as_array().unwrap();
    let names = expected_names();
    assert_eq!((cases.len(), names.len()), (6, 6));
    let source: CharacterRecord = serde_json::from_value(fixture["Role"].clone()).unwrap();
    let sibling: CharacterRecord = serde_json::from_value(fixture["Sibling"].clone()).unwrap();
    let other: CharacterRecord = serde_json::from_value(fixture["Other"].clone()).unwrap();
    let name = std::env::var("RUST_CARGO_MIXED_SORT_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_cargo_mixed_sort_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CARGO_MIXED_SORT_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("RUST_CARGO_MIXED_SORT_TEST_ACCOUNT").unwrap();
    let owner_password = std::env::var("RUST_CARGO_MIXED_SORT_LOGIN_PASSWORD").unwrap();
    let device = std::env::var("RUST_CARGO_MIXED_SORT_TEST_MAC").unwrap();
    let foreign = std::env::var("RUST_CARGO_MIXED_SORT_OTHER_ACCOUNT").unwrap();
    let foreign_password = std::env::var("RUST_CARGO_MIXED_SORT_OTHER_PASSWORD").unwrap();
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
    println!("CARGO_MIXED_PERSONAL_SORT_CHECK selection");
    let initial = physical(&mut sql);
    let expected_initial = &fixture["Initial"];
    assert!(
        projection(&selected(&initial, source.id), created) == *expected_initial,
        "initial actual physical holdings"
    );
    let initial_totals = totals(expected_initial);
    assert_eq!(
        (initial_totals.get(&68), initial_totals.get(&110)),
        (Some(&5), Some(&5))
    );
    assert_eq!(initial_totals.get(&1107), Some(&6));
    assert_eq!(initial_totals.get(&400330062), Some(&2));
    assert_eq!(
        expected_initial["Cargo"],
        json!([
            [0, 400330062, 1],
            [1, 400330062, 1],
            [2, 1107, 3],
            [3, 1107, 2],
            [4, 110, 1],
            [5, 110, 4],
            [6, 68, 2],
            [7, 68, 3]
        ])
    );
    let count_tools = |projection: &Value, name: &str| {
        projection[name]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| matches!(r[1].as_i64(), Some(68 | 110)))
            .map(|r| {
                assert!(r[2].as_i64().is_some_and(|count| count > 0));
                1usize
            })
            .sum::<usize>()
    };
    assert_eq!(
        (
            count_tools(expected_initial, "Bag"),
            count_tools(expected_initial, "Cargo")
        ),
        (0, 4)
    );
    let mut successes = 0;
    let mut rejects = 0;
    let mut faults = 0;
    for (case, expected_name) in cases.iter().zip(names) {
        assert!(case["Name"] == expected_name);
        println!("CARGO_MIXED_PERSONAL_SORT_CASE {expected_name}");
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
        assert_eq!(op, 20);
        let body = decode(&case["Body"]);
        assert_eq!(
            body,
            [
                6,
                0,
                0,
                0,
                16,
                2,
                24,
                0,
                32,
                u8::from(expected_name == "sort-invalid-order")
            ]
        );
        let success = !matches!(
            expected_name.as_str(),
            "sort-invalid-order" | "sort-rollback"
        );
        let changed = expected_name == "sort-original-stable";
        assert!(
            case["Success"].as_bool() == Some(success)
                && case["Changed"].as_bool() == Some(changed)
        );
        if success {
            successes += 1;
        } else {
            rejects += 1;
        }
        let fault = case["Fault"].as_bool().unwrap();
        assert_eq!(fault, expected_name == "sort-rollback");
        if fault {
            faults += 1;
            sql.query_drop("CREATE TRIGGER cargo_mixed_personal_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'").unwrap();
        }
        let frames = exchange(&mut stream, op, &body);
        if fault {
            sql.query_drop("DROP TRIGGER cargo_mixed_personal_sort_fault")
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
        println!("CARGO_MIXED_PERSONAL_SORT_CHECK source-frames");
        let after = physical(&mut sql);
        check_physical(
            &before,
            &after,
            source.id,
            case["Changed"].as_bool().unwrap(),
        );
        let actual = projection(&selected(&after, source.id), (now / 1000) as i64);
        assert!(
            actual == case["After"]
                && totals(&actual) == initial_totals
                && count_tools(&actual, "Bag") == 0
                && count_tools(&actual, "Cargo") == 4,
            "actual physical quantity conservation"
        );
        println!("CARGO_MIXED_PERSONAL_SORT_CHECK physical");
    }
    let final_row = selected(&physical(&mut sql), source.id);
    let final_projection = projection(&final_row, (clock.0.load(Ordering::SeqCst) / 1000) as i64);
    assert!(final_projection == fixture["Final"] && totals(&final_projection) == initial_totals);
    assert_eq!(
        (
            count_tools(&final_projection, "Bag"),
            count_tools(&final_projection, "Cargo")
        ),
        (0, 4)
    );
    assert_eq!((successes, rejects, faults), (4, 2, 1));
    assert_eq!(
        final_row.state().unwrap()["personal_cargo_items"],
        json!([
            [1, 68, 2],
            [2, 68, 3],
            [4, 110, 1],
            [3, 110, 4],
            [5, 1107, 3],
            [6, 1107, 2],
            [0, 400330062, 1],
            [7, 400330062, 1]
        ])
    );
    assert_eq!(final_projection["Locks"]["131072"], true);
    assert_eq!(final_projection["Locks"]["131076"], true);
    let body = dof100_native_host::personal_cargo::personal_cargo_body(
        &final_row,
        (clock.0.load(Ordering::SeqCst) / 1000) as i64,
    )
    .unwrap();
    assert_eq!(body.len(), 5 + 8 * 153 + 1);
    for (slot, item, count) in [
        (0usize, 400330062u32, 1u32),
        (1, 68, 2),
        (2, 68, 3),
        (3, 110, 4),
        (4, 110, 1),
        (5, 1107, 3),
        (6, 1107, 2),
        (7, 400330062, 1),
    ] {
        let at = 5 + slot * 153;
        assert_eq!(
            u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
            slot as u16
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
            item
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
            count
        );
        assert_eq!(
            u16::from_le_bytes(body[at + 11..at + 13].try_into().unwrap()),
            0
        );
    }
    retire(stream);
    server.stop();
    println!(
        "NATIVE_ORDINARY_CARGO_MIXED_PERSONAL_SORT_PASS templates=4 rows=8 title-instances=2 locked=2 cases=6 success=4 rejected=2 rollback=1 controlled-held=1"
    );
}

#[test]
#[ignore = "actual fixed C# and native normal owner custody on independent loopback MySQL"]
fn actual_csharp_ordinary_cargo_all_known_mixed_personal_sort_only() {
    let group = std::env::var("CN100_TEST_CARGO_ALL_KNOWN_GROUP").unwrap();
    assert!(matches!(group.as_str(), "a" | "b"));
    let a = group == "a";
    let initial_rows = if a {
        json!([
            [0, 400330062, 1],
            [1, 8474, 2],
            [2, 8474, 3],
            [3, 2660671, 5],
            [4, 1113, 1],
            [5, 8, 2],
            [6, 110, 4],
            [7, 68, 3]
        ])
    } else {
        json!([
            [0, 400330062, 1],
            [1, 1107, 2],
            [2, 1117, 3],
            [3, 1116, 5],
            [4, 1111, 1],
            [5, 1110, 2],
            [6, 110, 4],
            [7, 68, 3]
        ])
    };
    let final_raw = if a {
        json!([
            [1, 8, 2],
            [2, 68, 3],
            [3, 110, 4],
            [4, 1113, 1],
            [5, 8474, 2],
            [6, 8474, 3],
            [7, 2660671, 5],
            [0, 400330062, 1]
        ])
    } else {
        json!([
            [1, 68, 3],
            [6, 110, 4],
            [2, 1107, 2],
            [3, 1110, 2],
            [4, 1111, 1],
            [5, 1116, 5],
            [7, 1117, 3],
            [0, 400330062, 1]
        ])
    };
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_CARGO_ALL_KNOWN_MIXED_SORT_SOURCE_JSON").unwrap())
            .unwrap(),
    )
    .unwrap();
    assert!(
        fixture["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && fixture["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
            && fixture["OrdinaryCargoAllKnownMixedPersonalSort"] == true
            && fixture["Group"] == group
            && fixture["ControlledExistingHoldings"] == true
            && fixture["Complete"] == true
    );
    let cases = fixture["Cases"].as_array().unwrap();
    let names = expected_names();
    assert_eq!((cases.len(), names.len()), (6, 6));
    let source: CharacterRecord = serde_json::from_value(fixture["Role"].clone()).unwrap();
    let sibling: CharacterRecord = serde_json::from_value(fixture["Sibling"].clone()).unwrap();
    let other: CharacterRecord = serde_json::from_value(fixture["Other"].clone()).unwrap();
    let name = std::env::var("RUST_CARGO_ALL_KNOWN_MIXED_SORT_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_cargo_all_known_mixed_sort_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CARGO_ALL_KNOWN_MIXED_SORT_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("RUST_CARGO_ALL_KNOWN_MIXED_SORT_TEST_ACCOUNT").unwrap();
    let owner_password = std::env::var("RUST_CARGO_ALL_KNOWN_MIXED_SORT_LOGIN_PASSWORD").unwrap();
    let device = std::env::var("RUST_CARGO_ALL_KNOWN_MIXED_SORT_TEST_MAC").unwrap();
    let foreign = std::env::var("RUST_CARGO_ALL_KNOWN_MIXED_SORT_OTHER_ACCOUNT").unwrap();
    let foreign_password = std::env::var("RUST_CARGO_ALL_KNOWN_MIXED_SORT_OTHER_PASSWORD").unwrap();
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
    println!("CARGO_ALL_KNOWN_MIXED_PERSONAL_SORT_CHECK selection");
    let initial = physical(&mut sql);
    let expected_initial = &fixture["Initial"];
    assert!(
        projection(&selected(&initial, source.id), created) == *expected_initial,
        "initial actual physical holdings"
    );
    let initial_totals = totals(expected_initial);
    assert_eq!(
        (initial_totals.get(&68), initial_totals.get(&110)),
        (Some(&3), Some(&4))
    );
    assert_eq!(initial_totals.get(&1107), Some(&(if a { 1 } else { 3 })));
    assert_eq!(initial_totals.get(&400330062), Some(&1));
    assert_eq!(expected_initial["Cargo"], initial_rows);
    let count_tools = |projection: &Value, name: &str| {
        projection[name]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| matches!(r[1].as_i64(), Some(68 | 110)))
            .map(|r| {
                assert!(r[2].as_i64().is_some_and(|count| count > 0));
                1usize
            })
            .sum::<usize>()
    };
    assert_eq!(
        (
            count_tools(expected_initial, "Bag"),
            count_tools(expected_initial, "Cargo")
        ),
        (0, 2)
    );
    let mut successes = 0;
    let mut rejects = 0;
    let mut faults = 0;
    for (case, expected_name) in cases.iter().zip(names) {
        assert!(case["Name"] == expected_name);
        println!("CARGO_ALL_KNOWN_MIXED_PERSONAL_SORT_CASE {expected_name}");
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
        assert_eq!(op, 20);
        let body = decode(&case["Body"]);
        assert_eq!(
            body,
            [
                6,
                0,
                0,
                0,
                16,
                2,
                24,
                0,
                32,
                u8::from(expected_name == "sort-invalid-order")
            ]
        );
        let success = !matches!(
            expected_name.as_str(),
            "sort-invalid-order" | "sort-rollback"
        );
        let changed = expected_name == "sort-original-stable";
        assert!(
            case["Success"].as_bool() == Some(success)
                && case["Changed"].as_bool() == Some(changed)
        );
        if success {
            successes += 1;
        } else {
            rejects += 1;
        }
        let fault = case["Fault"].as_bool().unwrap();
        assert_eq!(fault, expected_name == "sort-rollback");
        if fault {
            faults += 1;
            sql.query_drop("CREATE TRIGGER cargo_all_known_mixed_personal_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'").unwrap();
        }
        let frames = exchange(&mut stream, op, &body);
        if fault {
            sql.query_drop("DROP TRIGGER cargo_all_known_mixed_personal_sort_fault")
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
        println!("CARGO_ALL_KNOWN_MIXED_PERSONAL_SORT_CHECK source-frames");
        let after = physical(&mut sql);
        check_physical(
            &before,
            &after,
            source.id,
            case["Changed"].as_bool().unwrap(),
        );
        let actual = projection(&selected(&after, source.id), (now / 1000) as i64);
        assert!(
            actual == case["After"]
                && totals(&actual) == initial_totals
                && count_tools(&actual, "Bag") == 0
                && count_tools(&actual, "Cargo") == 2,
            "actual physical quantity conservation"
        );
        println!("CARGO_ALL_KNOWN_MIXED_PERSONAL_SORT_CHECK physical");
    }
    let final_row = selected(&physical(&mut sql), source.id);
    let final_projection = projection(&final_row, (clock.0.load(Ordering::SeqCst) / 1000) as i64);
    assert!(final_projection == fixture["Final"] && totals(&final_projection) == initial_totals);
    assert_eq!(
        (
            count_tools(&final_projection, "Bag"),
            count_tools(&final_projection, "Cargo")
        ),
        (0, 2)
    );
    assert_eq!((successes, rejects, faults), (4, 2, 1));
    assert_eq!(
        final_row.state().unwrap()["personal_cargo_items"],
        final_raw
    );
    assert_eq!(final_projection["Locks"]["131072"], true);
    assert_eq!(
        final_projection["Locks"][if a { "131076" } else { "131078" }],
        true
    );
    let body = dof100_native_host::personal_cargo::personal_cargo_body(
        &final_row,
        (clock.0.load(Ordering::SeqCst) / 1000) as i64,
    )
    .unwrap();
    assert_eq!(body.len(), 5 + 8 * 153 + 1);
    for expected in final_raw.as_array().unwrap() {
        let slot = expected[0].as_u64().unwrap() as usize;
        let item = expected[1].as_u64().unwrap() as u32;
        let count = expected[2].as_u64().unwrap() as u32;
        let at = 5 + slot * 153;
        assert_eq!(
            u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
            slot as u16
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
            item
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
            count
        );
        assert_eq!(
            u16::from_le_bytes(body[at + 11..at + 13].try_into().unwrap()),
            0
        );
    }
    retire(stream);
    server.stop();
    println!(
        "NATIVE_ORDINARY_CARGO_ALL_KNOWN_MIXED_PERSONAL_SORT_PASS group={group} rows=8 title-instances=1 locked=2 cases=6 success=4 rejected=2 rollback=1 controlled-held=1"
    );
}

#[test]
#[ignore = "actual fixed C# and native normal owner custody on independent loopback MySQL"]
fn actual_csharp_ordinary_cargo_material_tool_sort_only() {
    let group = std::env::var("CN100_TEST_CARGO_MATERIAL_TOOL_GROUP").unwrap();
    assert!(matches!(group.as_str(), "a" | "b"));
    let a = group == "a";
    let first: i64 = if a { 2 } else { i64::from(i32::MAX) - 1 };
    let initial_rows = json!([
        [1, 3027, first],
        [2, 3027, 3],
        [3, 3027, 4],
        [4, 3027, 1],
        [5, 110, 4],
        [6, 68, 2],
        [7, 68, 1]
    ]);
    let first_raw = if a {
        json!([
            [0, 68, 2],
            [1, 68, 1],
            [2, 110, 4],
            [4, 3027, 5],
            [3, 3027, 4],
            [5, 3027, 1]
        ])
    } else {
        json!([
            [0, 68, 2],
            [1, 68, 1],
            [2, 110, 4],
            [4, 3027, i32::MAX],
            [5, 3027, 2],
            [3, 3027, 4],
            [6, 3027, 1]
        ])
    };
    let final_raw = if a {
        json!([
            [0, 68, 2],
            [1, 68, 1],
            [2, 110, 4],
            [3, 3027, 4],
            [4, 3027, 6]
        ])
    } else {
        json!([
            [0, 68, 2],
            [1, 68, 1],
            [2, 110, 4],
            [3, 3027, 4],
            [4, 3027, i32::MAX],
            [5, 3027, 3]
        ])
    };
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_CARGO_MATERIAL_TOOL_SORT_SOURCE_JSON").unwrap())
            .unwrap(),
    )
    .unwrap();
    assert!(
        fixture["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && fixture["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
            && fixture["OrdinaryCargoMaterialToolSort"] == true
            && fixture["Group"] == group
            && fixture["ControlledExistingHoldings"] == true
            && fixture["Complete"] == true
    );
    let cases = fixture["Cases"].as_array().unwrap();
    let names = [
        "sort-invalid-order",
        "sort-rollback",
        "sort-original-stable",
        "sort-second-compact",
        "sort-repeat-noop",
        "sort-reselect-noop",
        "sort-reconnect-noop",
    ]
    .map(str::to_owned);
    assert_eq!((cases.len(), names.len()), (7, 7));
    let source: CharacterRecord = serde_json::from_value(fixture["Role"].clone()).unwrap();
    let sibling: CharacterRecord = serde_json::from_value(fixture["Sibling"].clone()).unwrap();
    let other: CharacterRecord = serde_json::from_value(fixture["Other"].clone()).unwrap();
    let name = std::env::var("RUST_CARGO_MATERIAL_TOOL_SORT_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_cargo_material_tool_sort_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CARGO_MATERIAL_TOOL_SORT_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("RUST_CARGO_MATERIAL_TOOL_SORT_TEST_ACCOUNT").unwrap();
    let owner_password = std::env::var("RUST_CARGO_MATERIAL_TOOL_SORT_LOGIN_PASSWORD").unwrap();
    let device = std::env::var("RUST_CARGO_MATERIAL_TOOL_SORT_TEST_MAC").unwrap();
    let foreign = std::env::var("RUST_CARGO_MATERIAL_TOOL_SORT_OTHER_ACCOUNT").unwrap();
    let foreign_password = std::env::var("RUST_CARGO_MATERIAL_TOOL_SORT_OTHER_PASSWORD").unwrap();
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
    println!("CARGO_MATERIAL_TOOL_SORT_CHECK selection");
    let initial = physical(&mut sql);
    let expected_initial = &fixture["Initial"];
    assert!(
        projection(&selected(&initial, source.id), created) == *expected_initial,
        "initial actual physical holdings"
    );
    let initial_totals = totals(expected_initial);
    assert_eq!(
        (initial_totals.get(&68), initial_totals.get(&110)),
        (Some(&3), Some(&4))
    );
    assert_eq!(initial_totals.get(&1107), Some(&1));
    assert_eq!(initial_totals.get(&3027), Some(&(first + 8)));
    assert_eq!(expected_initial["Cargo"], initial_rows);
    let count_tools = |projection: &Value, name: &str| {
        projection[name]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| matches!(r[1].as_i64(), Some(68 | 110)))
            .map(|r| {
                assert!(r[2].as_i64().is_some_and(|count| count > 0));
                1usize
            })
            .sum::<usize>()
    };
    assert_eq!(
        (
            count_tools(expected_initial, "Bag"),
            count_tools(expected_initial, "Cargo")
        ),
        (0, 3)
    );
    let mut successes = 0;
    let mut rejects = 0;
    let mut faults = 0;
    for (case, expected_name) in cases.iter().zip(names) {
        assert!(case["Name"] == expected_name);
        println!("CARGO_MATERIAL_TOOL_SORT_CASE {expected_name}");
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
        assert_eq!(op, 20);
        let body = decode(&case["Body"]);
        assert_eq!(
            body,
            [
                6,
                0,
                0,
                0,
                16,
                2,
                24,
                0,
                32,
                u8::from(expected_name == "sort-invalid-order")
            ]
        );
        let success = !matches!(
            expected_name.as_str(),
            "sort-invalid-order" | "sort-rollback"
        );
        let changed = matches!(
            expected_name.as_str(),
            "sort-original-stable" | "sort-second-compact"
        );
        assert!(
            case["Success"].as_bool() == Some(success)
                && case["Changed"].as_bool() == Some(changed)
        );
        if success {
            successes += 1;
        } else {
            rejects += 1;
        }
        let fault = case["Fault"].as_bool().unwrap();
        assert_eq!(fault, expected_name == "sort-rollback");
        if fault {
            faults += 1;
            sql.query_drop("CREATE TRIGGER cargo_material_tool_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'").unwrap();
        }
        let frames = exchange(&mut stream, op, &body);
        if fault {
            sql.query_drop("DROP TRIGGER cargo_material_tool_sort_fault")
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
        println!("CARGO_MATERIAL_TOOL_SORT_CHECK source-frames");
        let after = physical(&mut sql);
        check_physical(
            &before,
            &after,
            source.id,
            case["Changed"].as_bool().unwrap(),
        );
        let actual = projection(&selected(&after, source.id), (now / 1000) as i64);
        assert!(
            actual == case["After"]
                && totals(&actual) == initial_totals
                && count_tools(&actual, "Bag") == 0
                && count_tools(&actual, "Cargo") == 3,
            "actual physical quantity conservation"
        );
        if expected_name == "sort-original-stable" {
            assert_eq!(
                selected(&after, source.id).state().unwrap()["personal_cargo_items"],
                first_raw
            );
        }
        if expected_name == "sort-second-compact" {
            assert_eq!(
                selected(&after, source.id).state().unwrap()["personal_cargo_items"],
                final_raw
            );
        }
        println!("CARGO_MATERIAL_TOOL_SORT_CHECK physical");
    }
    let final_row = selected(&physical(&mut sql), source.id);
    let final_projection = projection(&final_row, (clock.0.load(Ordering::SeqCst) / 1000) as i64);
    assert!(final_projection == fixture["Final"] && totals(&final_projection) == initial_totals);
    assert_eq!(
        (
            count_tools(&final_projection, "Bag"),
            count_tools(&final_projection, "Cargo")
        ),
        (0, 3)
    );
    assert_eq!((successes, rejects, faults), (5, 2, 1));
    assert_eq!(
        final_row.state().unwrap()["personal_cargo_items"],
        final_raw
    );
    assert_eq!(final_projection["Locks"]["131075"], true);
    let body = dof100_native_host::personal_cargo::personal_cargo_body(
        &final_row,
        (clock.0.load(Ordering::SeqCst) / 1000) as i64,
    )
    .unwrap();
    assert_eq!(
        body.len(),
        5 + final_raw.as_array().unwrap().len() * 153 + 1
    );
    for expected in final_raw.as_array().unwrap() {
        let slot = expected[0].as_u64().unwrap() as usize;
        let item = expected[1].as_u64().unwrap() as u32;
        let count = expected[2].as_u64().unwrap() as u32;
        let at = 5 + slot * 153;
        assert_eq!(
            u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
            slot as u16
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
            item
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
            count
        );
        assert_eq!(
            u16::from_le_bytes(body[at + 11..at + 13].try_into().unwrap()),
            0
        );
    }
    retire(stream);
    server.stop();
    println!(
        "NATIVE_ORDINARY_CARGO_MATERIAL_TOOL_SORT_PASS group={group} rows=7 locked=1 compaction=2 cases=7 success=5 rejected=2 rollback=1 controlled-held=1"
    );
}

#[test]
#[ignore = "actual fixed C# and native normal owner custody on independent loopback MySQL"]
fn actual_csharp_ordinary_cargo_known_material_tool_sort_only() {
    let group = std::env::var("CN100_TEST_CARGO_KNOWN_MATERIAL_TOOL_GROUP").unwrap();
    assert!(matches!(group.as_str(), "a" | "b"));
    let a = group == "a";
    let initial_rows = if a {
        json!([
            [0, 3028, 3],
            [1, 3151, i64::from(i32::MAX) - 1],
            [2, 3151, 3],
            [3, 3142, 1],
            [4, 3030, 4],
            [5, 3028, 2],
            [6, 110, 4],
            [7, 68, 1]
        ])
    } else {
        json!([
            [0, 2680313, 995],
            [1, 3227, 6],
            [2, 3227, 4],
            [3, 3027, 6],
            [4, 2680313, 10],
            [5, 3156, 1],
            [6, 110, 4],
            [7, 68, 1]
        ])
    };
    let final_raw = if a {
        json!([
            [0, 68, 1],
            [6, 110, 4],
            [1, 3028, 5],
            [2, 3030, 4],
            [3, 3142, 1],
            [4, 3151, i32::MAX],
            [5, 3151, 2]
        ])
    } else {
        json!([
            [0, 68, 1],
            [1, 110, 4],
            [3, 3027, 6],
            [2, 3156, 1],
            [4, 3227, 10],
            [5, 2680313, 1000],
            [6, 2680313, 5]
        ])
    };
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_CARGO_KNOWN_MATERIAL_TOOL_SORT_SOURCE_JSON").unwrap())
            .unwrap(),
    )
    .unwrap();
    assert!(
        fixture["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && fixture["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
            && fixture["OrdinaryCargoKnownMaterialToolSort"] == true
            && fixture["Group"] == group
            && fixture["ControlledExistingHoldings"] == true
            && fixture["Complete"] == true
    );
    let cases = fixture["Cases"].as_array().unwrap();
    let names = [
        "sort-invalid-order",
        "sort-rollback",
        "sort-original-stable",
        "sort-reselect-reconnect-noop",
    ]
    .map(str::to_owned);
    assert_eq!((cases.len(), names.len()), (4, 4));
    let source: CharacterRecord = serde_json::from_value(fixture["Role"].clone()).unwrap();
    let sibling: CharacterRecord = serde_json::from_value(fixture["Sibling"].clone()).unwrap();
    let other: CharacterRecord = serde_json::from_value(fixture["Other"].clone()).unwrap();
    let name = std::env::var("RUST_CARGO_KNOWN_MATERIAL_TOOL_SORT_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_cargo_known_material_tool_sort_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CARGO_KNOWN_MATERIAL_TOOL_SORT_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("RUST_CARGO_KNOWN_MATERIAL_TOOL_SORT_TEST_ACCOUNT").unwrap();
    let owner_password =
        std::env::var("RUST_CARGO_KNOWN_MATERIAL_TOOL_SORT_LOGIN_PASSWORD").unwrap();
    let device = std::env::var("RUST_CARGO_KNOWN_MATERIAL_TOOL_SORT_TEST_MAC").unwrap();
    let foreign = std::env::var("RUST_CARGO_KNOWN_MATERIAL_TOOL_SORT_OTHER_ACCOUNT").unwrap();
    let foreign_password =
        std::env::var("RUST_CARGO_KNOWN_MATERIAL_TOOL_SORT_OTHER_PASSWORD").unwrap();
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
    println!("CARGO_KNOWN_MATERIAL_TOOL_SORT_CHECK selection");
    let initial = physical(&mut sql);
    let expected_initial = &fixture["Initial"];
    assert!(
        projection(&selected(&initial, source.id), created) == *expected_initial,
        "initial actual physical holdings"
    );
    let initial_totals = totals(expected_initial);
    assert_eq!(
        (initial_totals.get(&68), initial_totals.get(&110)),
        (Some(&1), Some(&4))
    );
    assert_eq!(initial_totals.get(&1107), Some(&1));
    if a {
        assert_eq!(initial_totals.get(&3028), Some(&5));
        assert_eq!(initial_totals.get(&3030), Some(&4));
        assert_eq!(initial_totals.get(&3142), Some(&1));
        assert_eq!(initial_totals.get(&3151), Some(&(i64::from(i32::MAX) + 2)));
    } else {
        assert_eq!(initial_totals.get(&3027), Some(&6));
        assert_eq!(initial_totals.get(&3156), Some(&1));
        assert_eq!(initial_totals.get(&3227), Some(&10));
        assert_eq!(initial_totals.get(&2680313), Some(&1005));
    }
    assert_eq!(expected_initial["Cargo"], initial_rows);
    let count_tools = |projection: &Value, name: &str| {
        projection[name]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| matches!(r[1].as_i64(), Some(68 | 110)))
            .map(|r| {
                assert!(r[2].as_i64().is_some_and(|count| count > 0));
                1usize
            })
            .sum::<usize>()
    };
    assert_eq!(
        (
            count_tools(expected_initial, "Bag"),
            count_tools(expected_initial, "Cargo")
        ),
        (0, 2)
    );
    let mut successes = 0;
    let mut rejects = 0;
    let mut faults = 0;
    for (case, expected_name) in cases.iter().zip(names) {
        assert!(case["Name"] == expected_name);
        println!("CARGO_KNOWN_MATERIAL_TOOL_SORT_CASE {expected_name}");
        let lifecycle_repeat = expected_name == "sort-reselect-reconnect-noop";
        assert_eq!(case["Reselect"].as_bool(), Some(lifecycle_repeat));
        assert_eq!(case["Reconnect"].as_bool(), Some(lifecycle_repeat));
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
        assert_eq!(op, 20);
        let body = decode(&case["Body"]);
        assert_eq!(
            body,
            [
                6,
                0,
                0,
                0,
                16,
                2,
                24,
                0,
                32,
                u8::from(expected_name == "sort-invalid-order")
            ]
        );
        let success = !matches!(
            expected_name.as_str(),
            "sort-invalid-order" | "sort-rollback"
        );
        let changed = expected_name == "sort-original-stable";
        assert!(
            case["Success"].as_bool() == Some(success)
                && case["Changed"].as_bool() == Some(changed)
        );
        if success {
            successes += 1;
        } else {
            rejects += 1;
        }
        let fault = case["Fault"].as_bool().unwrap();
        assert_eq!(fault, expected_name == "sort-rollback");
        if fault {
            faults += 1;
            sql.query_drop("CREATE TRIGGER cargo_known_material_tool_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'").unwrap();
        }
        let frames = exchange(&mut stream, op, &body);
        if fault {
            sql.query_drop("DROP TRIGGER cargo_known_material_tool_sort_fault")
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
        println!("CARGO_KNOWN_MATERIAL_TOOL_SORT_CHECK source-frames");
        let after = physical(&mut sql);
        check_physical(
            &before,
            &after,
            source.id,
            case["Changed"].as_bool().unwrap(),
        );
        let actual = projection(&selected(&after, source.id), (now / 1000) as i64);
        assert!(
            actual == case["After"]
                && totals(&actual) == initial_totals
                && count_tools(&actual, "Bag") == 0
                && count_tools(&actual, "Cargo") == 2,
            "actual physical quantity conservation"
        );
        if expected_name == "sort-original-stable" {
            assert_eq!(
                selected(&after, source.id).state().unwrap()["personal_cargo_items"],
                final_raw
            );
        }
        println!("CARGO_KNOWN_MATERIAL_TOOL_SORT_CHECK physical");
    }
    let final_row = selected(&physical(&mut sql), source.id);
    let final_projection = projection(&final_row, (clock.0.load(Ordering::SeqCst) / 1000) as i64);
    assert!(final_projection == fixture["Final"] && totals(&final_projection) == initial_totals);
    assert_eq!(
        (
            count_tools(&final_projection, "Bag"),
            count_tools(&final_projection, "Cargo")
        ),
        (0, 2)
    );
    assert_eq!((successes, rejects, faults), (2, 2, 1));
    assert_eq!(
        final_row.state().unwrap()["personal_cargo_items"],
        final_raw
    );
    assert_eq!(
        final_projection["Locks"][if a { "131078" } else { "131075" }],
        true
    );
    let body = dof100_native_host::personal_cargo::personal_cargo_body(
        &final_row,
        (clock.0.load(Ordering::SeqCst) / 1000) as i64,
    )
    .unwrap();
    assert_eq!(
        body.len(),
        5 + final_raw.as_array().unwrap().len() * 153 + 1
    );
    for expected in final_raw.as_array().unwrap() {
        let slot = expected[0].as_u64().unwrap() as usize;
        let item = expected[1].as_u64().unwrap() as u32;
        let count = expected[2].as_u64().unwrap() as u32;
        let at = 5 + slot * 153;
        assert_eq!(
            u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
            slot as u16
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
            item
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
            count
        );
        assert_eq!(
            u16::from_le_bytes(body[at + 11..at + 13].try_into().unwrap()),
            0
        );
    }
    retire(stream);
    server.stop();
    println!(
        "NATIVE_ORDINARY_CARGO_KNOWN_MATERIAL_TOOL_SORT_PASS group={group} rows=8 final=7 locked=1 compaction=1 cases=4 success=2 rejected=2 rollback=1 controlled-held=1"
    );
}

#[test]
#[ignore = "actual fixed C# and native normal owner custody on independent loopback MySQL"]
fn actual_csharp_ordinary_cargo_known_material_title_sort_only() {
    let group = std::env::var("CN100_TEST_CARGO_KNOWN_MATERIAL_TITLE_GROUP").unwrap();
    assert!(matches!(group.as_str(), "a" | "b"));
    let a = group == "a";
    let title = 400330062i64;
    let initial_rows = if a {
        json!([
            [0, 3028, 3],
            [1, 3151, i64::from(i32::MAX) - 1],
            [2, 3151, 3],
            [3, 3142, 1],
            [4, 3030, 4],
            [5, 3028, 2],
            [6, title, 1],
            [7, title, 1]
        ])
    } else {
        json!([
            [0, 2680313, 995],
            [1, 3227, 6],
            [2, 3227, 4],
            [3, 3027, 6],
            [4, 2680313, 10],
            [5, 3156, 1],
            [6, title, 1],
            [7, title, 1]
        ])
    };
    let final_raw = if a {
        json!([
            [0, 3028, 5],
            [1, 3030, 4],
            [2, 3142, 1],
            [3, 3151, i32::MAX],
            [4, 3151, 2],
            [6, title, 1],
            [5, title, 1]
        ])
    } else {
        json!([
            [3, 3027, 6],
            [0, 3156, 1],
            [1, 3227, 10],
            [2, 2680313, 1000],
            [4, 2680313, 5],
            [5, title, 1],
            [6, title, 1]
        ])
    };
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(
            std::env::var("CSHARP_CARGO_KNOWN_MATERIAL_TITLE_SORT_SOURCE_JSON").unwrap(),
        )
        .unwrap(),
    )
    .unwrap();
    assert!(
        fixture["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && fixture["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
            && fixture["OrdinaryCargoKnownMaterialTitleSort"] == true
            && fixture["Group"] == group
            && fixture["ControlledExistingHoldings"] == true
            && fixture["Complete"] == true
    );
    let cases = fixture["Cases"].as_array().unwrap();
    let names = [
        "sort-invalid-order",
        "sort-rollback",
        "sort-original-stable",
        "sort-reselect-reconnect-noop",
    ]
    .map(str::to_owned);
    assert_eq!((cases.len(), names.len()), (4, 4));
    let source: CharacterRecord = serde_json::from_value(fixture["Role"].clone()).unwrap();
    let sibling: CharacterRecord = serde_json::from_value(fixture["Sibling"].clone()).unwrap();
    let other: CharacterRecord = serde_json::from_value(fixture["Other"].clone()).unwrap();
    let name = std::env::var("RUST_CARGO_KNOWN_MATERIAL_TITLE_SORT_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_cargo_known_material_title_sort_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CARGO_KNOWN_MATERIAL_TITLE_SORT_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("RUST_CARGO_KNOWN_MATERIAL_TITLE_SORT_TEST_ACCOUNT").unwrap();
    let owner_password =
        std::env::var("RUST_CARGO_KNOWN_MATERIAL_TITLE_SORT_LOGIN_PASSWORD").unwrap();
    let device = std::env::var("RUST_CARGO_KNOWN_MATERIAL_TITLE_SORT_TEST_MAC").unwrap();
    let foreign = std::env::var("RUST_CARGO_KNOWN_MATERIAL_TITLE_SORT_OTHER_ACCOUNT").unwrap();
    let foreign_password =
        std::env::var("RUST_CARGO_KNOWN_MATERIAL_TITLE_SORT_OTHER_PASSWORD").unwrap();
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
    println!("CARGO_KNOWN_MATERIAL_TITLE_SORT_CHECK selection");
    let initial = physical(&mut sql);
    let expected_initial = &fixture["Initial"];
    assert!(
        projection(&selected(&initial, source.id), created) == *expected_initial,
        "initial actual physical holdings"
    );
    let initial_totals = totals(expected_initial);
    assert_eq!(initial_totals.get(&1107), Some(&1));
    if a {
        assert_eq!(initial_totals.get(&3028), Some(&5));
        assert_eq!(initial_totals.get(&3030), Some(&4));
        assert_eq!(initial_totals.get(&3142), Some(&1));
        assert_eq!(initial_totals.get(&3151), Some(&(i64::from(i32::MAX) + 2)));
    } else {
        assert_eq!(initial_totals.get(&3027), Some(&6));
        assert_eq!(initial_totals.get(&3156), Some(&1));
        assert_eq!(initial_totals.get(&3227), Some(&10));
        assert_eq!(initial_totals.get(&2680313), Some(&1005));
    }
    assert_eq!(expected_initial["Cargo"], initial_rows);
    let count_titles = |projection: &Value, name: &str| {
        projection[name]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r[1].as_i64() == Some(title))
            .map(|r| {
                assert_eq!(r[2].as_i64(), Some(1));
                1usize
            })
            .sum::<usize>()
    };
    let initial_bag_titles = count_titles(expected_initial, "Bag");
    assert_eq!(count_titles(expected_initial, "Cargo"), 2);
    assert_eq!(
        initial_totals.get(&title),
        Some(&(i64::try_from(initial_bag_titles).unwrap() + 2))
    );
    let mut successes = 0;
    let mut rejects = 0;
    let mut faults = 0;
    for (case, expected_name) in cases.iter().zip(names) {
        assert!(case["Name"] == expected_name);
        println!("CARGO_KNOWN_MATERIAL_TITLE_SORT_CASE {expected_name}");
        let lifecycle_repeat = expected_name == "sort-reselect-reconnect-noop";
        assert_eq!(case["Reselect"].as_bool(), Some(lifecycle_repeat));
        assert_eq!(case["Reconnect"].as_bool(), Some(lifecycle_repeat));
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
        assert_eq!(op, 20);
        let body = decode(&case["Body"]);
        assert_eq!(
            body,
            [
                6,
                0,
                0,
                0,
                16,
                2,
                24,
                0,
                32,
                u8::from(expected_name == "sort-invalid-order")
            ]
        );
        let success = !matches!(
            expected_name.as_str(),
            "sort-invalid-order" | "sort-rollback"
        );
        let changed = expected_name == "sort-original-stable";
        assert!(
            case["Success"].as_bool() == Some(success)
                && case["Changed"].as_bool() == Some(changed)
        );
        if success {
            successes += 1;
        } else {
            rejects += 1;
        }
        let fault = case["Fault"].as_bool().unwrap();
        assert_eq!(fault, expected_name == "sort-rollback");
        if fault {
            faults += 1;
            sql.query_drop("CREATE TRIGGER cargo_known_material_title_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'").unwrap();
        }
        let frames = exchange(&mut stream, op, &body);
        if fault {
            sql.query_drop("DROP TRIGGER cargo_known_material_title_sort_fault")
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
        println!("CARGO_KNOWN_MATERIAL_TITLE_SORT_CHECK source-frames");
        let after = physical(&mut sql);
        check_physical(
            &before,
            &after,
            source.id,
            case["Changed"].as_bool().unwrap(),
        );
        let actual = projection(&selected(&after, source.id), (now / 1000) as i64);
        assert!(
            actual == case["After"]
                && totals(&actual) == initial_totals
                && count_titles(&actual, "Bag") == initial_bag_titles
                && count_titles(&actual, "Cargo") == 2,
            "actual physical quantity conservation"
        );
        if expected_name == "sort-original-stable" {
            assert_eq!(
                selected(&after, source.id).state().unwrap()["personal_cargo_items"],
                final_raw
            );
        }
        println!("CARGO_KNOWN_MATERIAL_TITLE_SORT_CHECK physical");
    }
    let final_row = selected(&physical(&mut sql), source.id);
    let final_projection = projection(&final_row, (clock.0.load(Ordering::SeqCst) / 1000) as i64);
    assert!(final_projection == fixture["Final"] && totals(&final_projection) == initial_totals);
    assert_eq!(
        (
            count_titles(&final_projection, "Bag"),
            count_titles(&final_projection, "Cargo")
        ),
        (initial_bag_titles, 2)
    );
    assert_eq!((successes, rejects, faults), (2, 2, 1));
    assert_eq!(
        final_row.state().unwrap()["personal_cargo_items"],
        final_raw
    );
    assert_eq!(
        final_projection["Locks"][if a { "131078" } else { "131075" }],
        true
    );
    let body = dof100_native_host::personal_cargo::personal_cargo_body(
        &final_row,
        (clock.0.load(Ordering::SeqCst) / 1000) as i64,
    )
    .unwrap();
    assert_eq!(
        body.len(),
        5 + final_raw.as_array().unwrap().len() * 153 + 1
    );
    for expected in final_raw.as_array().unwrap() {
        let slot = expected[0].as_u64().unwrap() as usize;
        let item = expected[1].as_u64().unwrap() as u32;
        let count = expected[2].as_u64().unwrap() as u32;
        let at = 5 + slot * 153;
        assert_eq!(
            u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
            slot as u16
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
            item
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
            count
        );
        assert_eq!(
            u16::from_le_bytes(body[at + 11..at + 13].try_into().unwrap()),
            0
        );
    }
    retire(stream);
    server.stop();
    println!(
        "NATIVE_ORDINARY_CARGO_KNOWN_MATERIAL_TITLE_SORT_PASS group={group} rows=8 final=7 titles=2 locked=1 compaction=1 cases=4 success=2 rejected=2 rollback=1 controlled-held=1"
    );
}

fn durable_sort_projection(row: &CharacterRecord, now: i64) -> Value {
    let mut value = projection(row, now);
    value["Durability"] = row.state().unwrap()["durability"].clone();
    value
}

fn check_durable_sort_physical(before: &Value, after: &Value, role: u16, changed: bool) {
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
            "ordinary custody non-role physical equality"
        );
    }
    let mut old = selected(before, role);
    let next = selected(after, role);
    let mut old_state = old.state().unwrap();
    let mut next_state = next.state().unwrap();
    old.state_json = next.state_json.clone();
    assert!(old == next, "ordinary custody role identity unchanged");
    old_state
        .as_object_mut()
        .unwrap()
        .remove("personal_cargo_items");
    next_state
        .as_object_mut()
        .unwrap()
        .remove("personal_cargo_items");
    old_state.as_object_mut().unwrap().remove("durability");
    next_state.as_object_mut().unwrap().remove("durability");
    assert!(
        old_state == next_state,
        "ordinary custody other role fields unchanged"
    );
    assert!(
        characters(before)
            .into_iter()
            .filter(|r| r.id != role)
            .eq(characters(after).into_iter().filter(|r| r.id != role)),
        "own sibling and independent role unchanged"
    );
}

#[test]
#[ignore = "actual fixed C# and native normal owner custody on independent loopback MySQL"]
fn actual_csharp_ordinary_durable_charm_personal_sort_only() {
    let group = std::env::var("CN100_TEST_DURABLE_CHARM_SORT_GROUP").unwrap();
    assert!(matches!(group.as_str(), "a" | "b"));
    let a = group == "a";
    let ids = [
        400360007i64,
        400360011,
        400360012,
        400360018,
        400360019,
        400360020,
        400360021,
        400360022,
        400360023,
        400360024,
        400360025,
        400360026,
        400360027,
    ];
    let initial_rows = if a {
        json!([
            [0, ids[1], 1],
            [1, ids[2], 1],
            [2, ids[4], 1],
            [3, ids[3], 1],
            [4, ids[5], 1],
            [5, ids[6], 1],
            [6, ids[0], 1],
            [7, ids[0], 1]
        ])
    } else {
        json!([
            [0, ids[12], 1],
            [1, ids[8], 1],
            [2, ids[9], 1],
            [3, ids[10], 1],
            [4, ids[11], 1],
            [5, ids[12], 1],
            [6, ids[7], 1],
            [7, ids[7], 1]
        ])
    };
    let final_raw = if a {
        json!([
            [0, ids[0], 1],
            [1, ids[0], 1],
            [2, ids[1], 1],
            [4, ids[2], 1],
            [3, ids[3], 1],
            [5, ids[4], 1],
            [6, ids[5], 1],
            [7, ids[6], 1]
        ])
    } else {
        json!([
            [0, ids[7], 1],
            [1, ids[7], 1],
            [2, ids[8], 1],
            [4, ids[9], 1],
            [3, ids[10], 1],
            [5, ids[11], 1],
            [6, ids[12], 1],
            [7, ids[12], 1]
        ])
    };
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_DURABLE_CHARM_SORT_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert!(
        fixture["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && fixture["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
            && fixture["OrdinaryDurableCharmPersonalSort"] == true
            && fixture["Group"] == group
            && fixture["ControlledExistingHoldings"] == true
            && fixture["Complete"] == true
    );
    let cases = fixture["Cases"].as_array().unwrap();
    let names = expected_names();
    assert_eq!((cases.len(), names.len()), (6, 6));
    let source: CharacterRecord = serde_json::from_value(fixture["Role"].clone()).unwrap();
    let sibling: CharacterRecord = serde_json::from_value(fixture["Sibling"].clone()).unwrap();
    let other: CharacterRecord = serde_json::from_value(fixture["Other"].clone()).unwrap();
    let name = std::env::var("RUST_DURABLE_CHARM_SORT_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_durable_charm_sort_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_DURABLE_CHARM_SORT_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("RUST_DURABLE_CHARM_SORT_TEST_ACCOUNT").unwrap();
    let owner_password = std::env::var("RUST_DURABLE_CHARM_SORT_LOGIN_PASSWORD").unwrap();
    let device = std::env::var("RUST_DURABLE_CHARM_SORT_TEST_MAC").unwrap();
    let foreign = std::env::var("RUST_DURABLE_CHARM_SORT_OTHER_ACCOUNT").unwrap();
    let foreign_password = std::env::var("RUST_DURABLE_CHARM_SORT_OTHER_PASSWORD").unwrap();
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
    println!("DURABLE_CHARM_PERSONAL_SORT_CHECK selection");
    let initial = physical(&mut sql);
    let expected_initial = &fixture["Initial"];
    assert!(
        durable_sort_projection(&selected(&initial, source.id), created) == *expected_initial,
        "initial actual physical holdings"
    );
    let initial_totals = totals(expected_initial);
    assert_eq!(expected_initial["Cargo"], initial_rows);
    let mut expected_durability = expected_initial["Durability"].clone();
    assert_eq!(expected_durability["131079"], 0);
    assert_eq!(expected_durability["131078"], 37);
    assert_eq!(expected_durability["131075"], 65);
    assert!(
        initial_rows
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r[2] == 1 && ids.contains(&r[1].as_i64().unwrap()))
    );
    let mut successes = 0;
    let mut rejects = 0;
    let mut faults = 0;
    for (case, expected_name) in cases.iter().zip(names) {
        assert!(case["Name"] == expected_name);
        println!("DURABLE_CHARM_PERSONAL_SORT_CASE {expected_name}");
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
            durable_sort_projection(&prior, (now / 1000) as i64) == case["Before"],
            "actual baseline"
        );
        let op = u16::try_from(case["Opcode"].as_u64().unwrap()).unwrap();
        assert_eq!(op, 20);
        let body = decode(&case["Body"]);
        assert_eq!(
            body,
            [
                6,
                0,
                0,
                0,
                16,
                2,
                24,
                0,
                32,
                u8::from(expected_name == "sort-invalid-order")
            ]
        );
        let success = !matches!(
            expected_name.as_str(),
            "sort-invalid-order" | "sort-rollback"
        );
        let changed = expected_name == "sort-original-stable";
        assert!(
            case["Success"].as_bool() == Some(success)
                && case["Changed"].as_bool() == Some(changed)
        );
        if success {
            successes += 1;
        } else {
            rejects += 1;
        }
        let fault = case["Fault"].as_bool().unwrap();
        assert_eq!(fault, expected_name == "sort-rollback");
        if fault {
            faults += 1;
            sql.query_drop("CREATE TRIGGER durable_charm_personal_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'").unwrap();
        }
        let frames = exchange(&mut stream, op, &body);
        if fault {
            sql.query_drop("DROP TRIGGER durable_charm_personal_sort_fault")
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
        println!("DURABLE_CHARM_PERSONAL_SORT_CHECK source-frames");
        let after = physical(&mut sql);
        check_durable_sort_physical(
            &before,
            &after,
            source.id,
            case["Changed"].as_bool().unwrap(),
        );
        if changed {
            let map = expected_durability.as_object_mut().unwrap();
            assert_eq!(map.remove("131079"), Some(json!(0)));
            assert_eq!(map.remove("131078"), Some(json!(37)));
            assert!(map.insert("131072".into(), json!(37)).is_none());
            assert!(map.insert("131073".into(), json!(0)).is_none());
        }
        let actual = durable_sort_projection(&selected(&after, source.id), (now / 1000) as i64);
        assert!(
            actual == case["After"]
                && totals(&actual) == initial_totals
                && actual["Durability"] == expected_durability
                && actual["Cargo"].as_array().unwrap().len() == 8,
            "actual physical individual and durability conservation"
        );
        println!("DURABLE_CHARM_PERSONAL_SORT_CHECK physical");
    }
    let final_row = selected(&physical(&mut sql), source.id);
    let final_projection =
        durable_sort_projection(&final_row, (clock.0.load(Ordering::SeqCst) / 1000) as i64);
    assert!(final_projection == fixture["Final"] && totals(&final_projection) == initial_totals);
    assert_eq!(final_projection["Durability"], expected_durability);
    assert_eq!((successes, rejects, faults), (4, 2, 1));
    assert_eq!(
        final_row.state().unwrap()["personal_cargo_items"],
        final_raw
    );
    assert_eq!(final_projection["Locks"]["131075"], true);
    let body = dof100_native_host::personal_cargo::personal_cargo_body(
        &final_row,
        (clock.0.load(Ordering::SeqCst) / 1000) as i64,
    )
    .unwrap();
    assert_eq!(body.len(), 5 + 8 * 153 + 1);
    for expected in final_raw.as_array().unwrap() {
        let slot = expected[0].as_u64().unwrap() as usize;
        let item = expected[1].as_u64().unwrap() as u32;
        let count = expected[2].as_u64().unwrap() as u32;
        let at = 5 + slot * 153;
        assert_eq!(
            u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
            slot as u16
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
            item
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
            count
        );
        assert_eq!(
            u16::from_le_bytes(body[at + 11..at + 13].try_into().unwrap()),
            match slot {
                0 => 37,
                1 => 0,
                3 => 65,
                _ => 100,
            }
        );
    }
    retire(stream);
    server.stop();
    println!(
        "NATIVE_ORDINARY_DURABLE_CHARM_PERSONAL_SORT_PASS group={group} rows=8 individual-rows=8 locked=1 implicit-preserved=5 cases=6 success=4 rejected=2 rollback=1 controlled-held=1"
    );
}

#[test]
#[ignore = "actual fixed C# and native normal owner custody on independent loopback MySQL"]
fn actual_csharp_ordinary_known_mixed_charm_personal_sort_only() {
    let group = std::env::var("CN100_TEST_KNOWN_MIXED_CHARM_SORT_GROUP").unwrap();
    assert!(matches!(group.as_str(), "a" | "b" | "c" | "d"));
    let ids = [
        400360007i64,
        400360011,
        400360012,
        400360018,
        400360019,
        400360020,
        400360021,
        400360022,
        400360023,
        400360024,
        400360025,
        400360026,
        400360027,
    ];
    let title = 400330062;
    let initial_rows = match group.as_str() {
        "a" => json!([
            [0, ids[2], 1],
            [1, ids[0], 1],
            [2, ids[1], 1],
            [3, ids[3], 1],
            [4, title, 1],
            [5, 1107, 3],
            [6, 110, 2],
            [7, 68, 4]
        ]),
        "b" => json!([
            [0, ids[6], 1],
            [1, ids[4], 1],
            [2, ids[5], 1],
            [3, ids[7], 1],
            [4, 2660671, 1],
            [5, 1113, 3],
            [6, 8474, 2],
            [7, 8, 4]
        ]),
        "c" => json!([
            [0, ids[10], 1],
            [1, ids[8], 1],
            [2, ids[9], 1],
            [3, ids[11], 1],
            [4, 1117, 1],
            [5, 1116, 3],
            [6, 1111, 2],
            [7, 1110, 4]
        ]),
        _ => json!([
            [0, ids[12], 1],
            [1, ids[0], 1],
            [2, ids[12], 1],
            [3, ids[1], 1],
            [4, title, 1],
            [5, 1107, 3],
            [6, 1107, 2],
            [7, 68, 4]
        ]),
    };
    let final_raw = match group.as_str() {
        "a" => json!([
            [0, 68, 4],
            [1, 110, 2],
            [2, 1107, 3],
            [4, title, 1],
            [5, ids[0], 1],
            [6, ids[1], 1],
            [7, ids[2], 1],
            [3, ids[3], 1]
        ]),
        "b" => json!([
            [0, 8, 4],
            [1, 1113, 3],
            [2, 8474, 2],
            [4, 2660671, 1],
            [5, ids[4], 1],
            [6, ids[5], 1],
            [7, ids[6], 1],
            [3, ids[7], 1]
        ]),
        "c" => json!([
            [0, 1110, 4],
            [1, 1111, 2],
            [2, 1116, 3],
            [4, 1117, 1],
            [5, ids[8], 1],
            [6, ids[9], 1],
            [7, ids[10], 1],
            [3, ids[11], 1]
        ]),
        _ => json!([
            [0, 68, 4],
            [1, 1107, 3],
            [2, 1107, 2],
            [4, title, 1],
            [5, ids[0], 1],
            [3, ids[1], 1],
            [6, ids[12], 1],
            [7, ids[12], 1]
        ]),
    };
    let zero_slot = if group == "d" { 6usize } else { 7usize };
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_KNOWN_MIXED_CHARM_SORT_SOURCE_JSON").unwrap())
            .unwrap(),
    )
    .unwrap();
    assert!(
        fixture["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && fixture["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
            && fixture["OrdinaryKnownMixedCharmPersonalSort"] == true
            && fixture["Group"] == group
            && fixture["ControlledExistingHoldings"] == true
            && fixture["Complete"] == true
    );
    let cases = fixture["Cases"].as_array().unwrap();
    let names = expected_names();
    assert_eq!((cases.len(), names.len()), (6, 6));
    let source: CharacterRecord = serde_json::from_value(fixture["Role"].clone()).unwrap();
    let sibling: CharacterRecord = serde_json::from_value(fixture["Sibling"].clone()).unwrap();
    let other: CharacterRecord = serde_json::from_value(fixture["Other"].clone()).unwrap();
    let name = std::env::var("RUST_KNOWN_MIXED_CHARM_SORT_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_known_mixed_charm_sort_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_KNOWN_MIXED_CHARM_SORT_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("RUST_KNOWN_MIXED_CHARM_SORT_TEST_ACCOUNT").unwrap();
    let owner_password = std::env::var("RUST_KNOWN_MIXED_CHARM_SORT_LOGIN_PASSWORD").unwrap();
    let device = std::env::var("RUST_KNOWN_MIXED_CHARM_SORT_TEST_MAC").unwrap();
    let foreign = std::env::var("RUST_KNOWN_MIXED_CHARM_SORT_OTHER_ACCOUNT").unwrap();
    let foreign_password = std::env::var("RUST_KNOWN_MIXED_CHARM_SORT_OTHER_PASSWORD").unwrap();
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
    println!("KNOWN_MIXED_CHARM_PERSONAL_SORT_CHECK selection");
    let initial = physical(&mut sql);
    let expected_initial = &fixture["Initial"];
    assert!(
        durable_sort_projection(&selected(&initial, source.id), created) == *expected_initial,
        "initial actual physical holdings"
    );
    let initial_totals = totals(expected_initial);
    assert_eq!(expected_initial["Cargo"], initial_rows);
    let mut expected_durability = expected_initial["Durability"].clone();
    assert_eq!(expected_durability["131072"], 0);
    assert_eq!(expected_durability["131073"], 37);
    assert_eq!(expected_durability["131075"], 65);
    assert_eq!(
        initial_rows
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r[2] == 1 && ids.contains(&r[1].as_i64().unwrap()))
            .count(),
        4
    );
    let mut successes = 0;
    let mut rejects = 0;
    let mut faults = 0;
    for (case, expected_name) in cases.iter().zip(names) {
        assert!(case["Name"] == expected_name);
        println!("KNOWN_MIXED_CHARM_PERSONAL_SORT_CASE {expected_name}");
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
            durable_sort_projection(&prior, (now / 1000) as i64) == case["Before"],
            "actual baseline"
        );
        let op = u16::try_from(case["Opcode"].as_u64().unwrap()).unwrap();
        assert_eq!(op, 20);
        let body = decode(&case["Body"]);
        assert_eq!(
            body,
            [
                6,
                0,
                0,
                0,
                16,
                2,
                24,
                0,
                32,
                u8::from(expected_name == "sort-invalid-order")
            ]
        );
        let success = !matches!(
            expected_name.as_str(),
            "sort-invalid-order" | "sort-rollback"
        );
        let changed = expected_name == "sort-original-stable";
        assert!(
            case["Success"].as_bool() == Some(success)
                && case["Changed"].as_bool() == Some(changed)
        );
        if success {
            successes += 1;
        } else {
            rejects += 1;
        }
        let fault = case["Fault"].as_bool().unwrap();
        assert_eq!(fault, expected_name == "sort-rollback");
        if fault {
            faults += 1;
            sql.query_drop("CREATE TRIGGER known_mixed_charm_personal_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'").unwrap();
        }
        let frames = exchange(&mut stream, op, &body);
        if fault {
            sql.query_drop("DROP TRIGGER known_mixed_charm_personal_sort_fault")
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
        println!("KNOWN_MIXED_CHARM_PERSONAL_SORT_CHECK source-frames");
        let after = physical(&mut sql);
        check_durable_sort_physical(
            &before,
            &after,
            source.id,
            case["Changed"].as_bool().unwrap(),
        );
        if changed {
            let map = expected_durability.as_object_mut().unwrap();
            assert_eq!(map.remove("131072"), Some(json!(0)));
            assert_eq!(map.remove("131073"), Some(json!(37)));
            assert!(map.insert("131077".into(), json!(37)).is_none());
            assert!(
                map.insert((131072 + zero_slot).to_string(), json!(0))
                    .is_none()
            );
        }
        let actual = durable_sort_projection(&selected(&after, source.id), (now / 1000) as i64);
        assert!(
            actual == case["After"]
                && totals(&actual) == initial_totals
                && actual["Durability"] == expected_durability
                && actual["Cargo"].as_array().unwrap().len() == 8,
            "actual physical individual and durability conservation"
        );
        println!("KNOWN_MIXED_CHARM_PERSONAL_SORT_CHECK physical");
    }
    let final_row = selected(&physical(&mut sql), source.id);
    let final_projection =
        durable_sort_projection(&final_row, (clock.0.load(Ordering::SeqCst) / 1000) as i64);
    assert!(final_projection == fixture["Final"] && totals(&final_projection) == initial_totals);
    assert_eq!(final_projection["Durability"], expected_durability);
    assert_eq!((successes, rejects, faults), (4, 2, 1));
    assert_eq!(
        final_row.state().unwrap()["personal_cargo_items"],
        final_raw
    );
    assert_eq!(final_projection["Locks"]["131075"], true);
    assert_eq!(final_projection["Locks"]["131076"], true);
    let body = dof100_native_host::personal_cargo::personal_cargo_body(
        &final_row,
        (clock.0.load(Ordering::SeqCst) / 1000) as i64,
    )
    .unwrap();
    assert_eq!(body.len(), 5 + 8 * 153 + 1);
    for expected in final_raw.as_array().unwrap() {
        let slot = expected[0].as_u64().unwrap() as usize;
        let item = expected[1].as_u64().unwrap() as u32;
        let count = expected[2].as_u64().unwrap() as u32;
        let at = 5 + slot * 153;
        assert_eq!(
            u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
            slot as u16
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
            item
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
            count
        );
        assert_eq!(
            u16::from_le_bytes(body[at + 11..at + 13].try_into().unwrap()),
            if ids.contains(&(item as i64)) {
                if slot == 5 {
                    37
                } else if slot == zero_slot {
                    0
                } else if slot == 3 {
                    65
                } else {
                    100
                }
            } else {
                0
            }
        );
    }
    retire(stream);
    server.stop();
    println!(
        "NATIVE_ORDINARY_KNOWN_MIXED_CHARM_PERSONAL_SORT_PASS group={group} rows=8 charm-rows=4 ordinary-rows=4 locked=2 implicit-preserved=1 cases=6 success=4 rejected=2 rollback=1 controlled-held=1"
    );
}

#[test]
#[ignore = "actual fixed C# and native normal owner custody on independent loopback MySQL"]
fn actual_csharp_ordinary_durable_charm_material_sort_only() {
    let group = std::env::var("CN100_TEST_CHARM_MATERIAL_SORT_GROUP").unwrap();
    assert!(matches!(group.as_str(), "a" | "b" | "c" | "d"));
    let ids = [
        400360007i64,
        400360011,
        400360012,
        400360018,
        400360019,
        400360020,
        400360021,
        400360022,
        400360023,
        400360024,
        400360025,
        400360026,
        400360027,
    ];
    let initial_rows = match group.as_str() {
        "a" => json!([
            [0, ids[2], 1],
            [1, ids[0], 1],
            [2, ids[1], 1],
            [3, 3027, 2],
            [4, 3027, 3],
            [5, 3028, 4],
            [6, 3030, 1],
            [7, ids[3], 1]
        ]),
        "b" => json!([
            [0, ids[6], 1],
            [1, ids[4], 1],
            [2, ids[5], 1],
            [3, ids[7], 1],
            [4, 3142, 1],
            [5, 3151, 2],
            [6, 3151, 3],
            [7, 3156, 4]
        ]),
        "c" => json!([
            [0, 3227, 4],
            [1, 2680313, 995],
            [2, 2680313, 10],
            [3, ids[10], 1],
            [4, ids[8], 1],
            [5, ids[9], 1],
            [6, ids[11], 1],
            [7, ids[12], 1]
        ]),
        _ => json!([
            [0, 3027, 1],
            [1, 3030, 2],
            [2, 3151, i64::from(i32::MAX) - 1],
            [3, 3151, 3],
            [4, ids[12], 1],
            [5, ids[0], 1],
            [6, ids[12], 1],
            [7, ids[1], 1]
        ]),
    };
    let final_raw = match group.as_str() {
        "a" => json!([
            [0, 3027, 5],
            [1, 3028, 4],
            [2, 3030, 1],
            [3, ids[0], 1],
            [4, ids[1], 1],
            [5, ids[2], 1],
            [7, ids[3], 1]
        ]),
        "b" => json!([
            [0, 3142, 1],
            [1, 3151, 2],
            [2, 3151, 3],
            [4, 3156, 4],
            [5, ids[4], 1],
            [6, ids[5], 1],
            [7, ids[6], 1],
            [3, ids[7], 1]
        ]),
        "c" => json!([
            [0, 3227, 4],
            [1, 2680313, 1000],
            [2, 2680313, 5],
            [3, ids[8], 1],
            [4, ids[9], 1],
            [5, ids[10], 1],
            [6, ids[11], 1],
            [7, ids[12], 1]
        ]),
        _ => json!([
            [0, 3027, 1],
            [1, 3030, 2],
            [2, 3151, i32::MAX],
            [3, 3151, 2],
            [4, ids[0], 1],
            [7, ids[1], 1],
            [5, ids[12], 1],
            [6, ids[12], 1]
        ]),
    };
    let initial_wear: BTreeMap<i32, i64> = match group.as_str() {
        "a" => BTreeMap::new(),
        "b" => BTreeMap::from([(0, 0), (2, 37), (3, 65)]),
        "c" => BTreeMap::from([(3, 0), (5, 37), (6, 65)]),
        _ => BTreeMap::from([(5, 0), (6, 37), (7, 65)]),
    };
    let final_wear: BTreeMap<i32, i64> = match group.as_str() {
        "a" => BTreeMap::new(),
        "b" => BTreeMap::from([(7, 0), (6, 37), (3, 65)]),
        "c" => BTreeMap::from([(5, 0), (4, 37), (6, 65)]),
        _ => BTreeMap::from([(4, 0), (6, 37), (7, 65)]),
    };
    let lock_slot = match group.as_str() {
        "a" | "d" => 7,
        "b" => 3,
        _ => 6,
    };
    let charm_rows = if group == "c" { 5 } else { 4 };
    let final_count = final_raw.as_array().unwrap().len();
    let explicit = final_wear.len();
    let implicit = charm_rows - explicit;
    let fallback = u8::from(group == "b");
    let compaction = 1 - fallback;
    let cargo_wear = |v: &Value| {
        let mut actual = BTreeMap::new();
        if let Some(map) = v.as_object() {
            for (key, value) in map {
                let key = key.parse::<i32>().unwrap();
                if (131072..196608).contains(&key) {
                    actual.insert(key - 131072, value.as_i64().unwrap());
                }
            }
        } else {
            assert!(v.is_null());
        }
        actual
    };
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_CHARM_MATERIAL_SORT_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert!(
        fixture["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && fixture["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
            && fixture["OrdinaryDurableCharmMaterialSort"] == true
            && fixture["Group"] == group
            && fixture["ControlledExistingHoldings"] == true
            && fixture["Complete"] == true
    );
    let cases = fixture["Cases"].as_array().unwrap();
    let names = [
        "sort-invalid-order",
        "sort-rollback",
        "sort-original-stable",
        "sort-reselect-reconnect-noop",
    ]
    .map(str::to_owned);
    assert_eq!((cases.len(), names.len()), (4, 4));
    let source: CharacterRecord = serde_json::from_value(fixture["Role"].clone()).unwrap();
    let sibling: CharacterRecord = serde_json::from_value(fixture["Sibling"].clone()).unwrap();
    let other: CharacterRecord = serde_json::from_value(fixture["Other"].clone()).unwrap();
    let name = std::env::var("RUST_CHARM_MATERIAL_SORT_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_charm_material_sort_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CHARM_MATERIAL_SORT_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("RUST_CHARM_MATERIAL_SORT_TEST_ACCOUNT").unwrap();
    let owner_password = std::env::var("RUST_CHARM_MATERIAL_SORT_LOGIN_PASSWORD").unwrap();
    let device = std::env::var("RUST_CHARM_MATERIAL_SORT_TEST_MAC").unwrap();
    let foreign = std::env::var("RUST_CHARM_MATERIAL_SORT_OTHER_ACCOUNT").unwrap();
    let foreign_password = std::env::var("RUST_CHARM_MATERIAL_SORT_OTHER_PASSWORD").unwrap();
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
    println!("DURABLE_CHARM_MATERIAL_SORT_CHECK selection");
    let initial = physical(&mut sql);
    let expected_initial = &fixture["Initial"];
    assert!(
        durable_sort_projection(&selected(&initial, source.id), created) == *expected_initial,
        "initial actual physical holdings"
    );
    let initial_totals = totals(expected_initial);
    assert_eq!(expected_initial["Cargo"], initial_rows);
    let mut expected_durability = expected_initial["Durability"].clone();
    assert_eq!(cargo_wear(&expected_durability), initial_wear);
    assert_eq!(
        initial_rows
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r[2] == 1 && ids.contains(&r[1].as_i64().unwrap()))
            .count(),
        charm_rows
    );
    let mut sorted_once = false;
    let mut successes = 0;
    let mut rejects = 0;
    let mut faults = 0;
    for (case, expected_name) in cases.iter().zip(names) {
        assert!(case["Name"] == expected_name);
        println!("DURABLE_CHARM_MATERIAL_SORT_CASE {expected_name}");
        let lifecycle_repeat = expected_name == "sort-reselect-reconnect-noop";
        assert_eq!(case["Reselect"].as_bool(), Some(lifecycle_repeat));
        assert_eq!(case["Reconnect"].as_bool(), Some(lifecycle_repeat));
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
            durable_sort_projection(&prior, (now / 1000) as i64) == case["Before"],
            "actual baseline"
        );
        let op = u16::try_from(case["Opcode"].as_u64().unwrap()).unwrap();
        assert_eq!(op, 20);
        let body = decode(&case["Body"]);
        assert_eq!(
            body,
            [
                6,
                0,
                0,
                0,
                16,
                2,
                24,
                0,
                32,
                u8::from(expected_name == "sort-invalid-order")
            ]
        );
        let success = !matches!(
            expected_name.as_str(),
            "sort-invalid-order" | "sort-rollback"
        );
        let changed = expected_name == "sort-original-stable";
        assert!(
            case["Success"].as_bool() == Some(success)
                && case["Changed"].as_bool() == Some(changed)
        );
        if success {
            successes += 1;
        } else {
            rejects += 1;
        }
        let fault = case["Fault"].as_bool().unwrap();
        assert_eq!(fault, expected_name == "sort-rollback");
        if fault {
            faults += 1;
            sql.query_drop("CREATE TRIGGER durable_charm_material_sort_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'").unwrap();
        }
        let frames = exchange(&mut stream, op, &body);
        if fault {
            sql.query_drop("DROP TRIGGER durable_charm_material_sort_fault")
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
        println!("DURABLE_CHARM_MATERIAL_SORT_CHECK source-frames");
        let after = physical(&mut sql);
        check_durable_sort_physical(
            &before,
            &after,
            source.id,
            case["Changed"].as_bool().unwrap(),
        );
        if changed {
            sorted_once = true;
            if !initial_wear.is_empty() {
                let map = expected_durability.as_object_mut().unwrap();
                for (&slot, &value) in &initial_wear {
                    assert_eq!(map.remove(&(131072 + slot).to_string()), Some(json!(value)));
                }
                for (&slot, &value) in &final_wear {
                    assert!(
                        map.insert((131072 + slot).to_string(), json!(value))
                            .is_none()
                    );
                }
            }
            assert_eq!(
                selected(&after, source.id).state().unwrap()["personal_cargo_items"],
                final_raw
            );
        }
        let actual = durable_sort_projection(&selected(&after, source.id), (now / 1000) as i64);
        assert!(
            actual == case["After"]
                && totals(&actual) == initial_totals
                && actual["Durability"] == expected_durability
                && actual["Cargo"].as_array().unwrap().len()
                    == if sorted_once { final_count } else { 8 }
                && actual["Cargo"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|r| r[2] == 1 && ids.contains(&r[1].as_i64().unwrap()))
                    .count()
                    == charm_rows,
            "actual physical individual and durability conservation"
        );
        println!("DURABLE_CHARM_MATERIAL_SORT_CHECK physical");
    }
    let final_row = selected(&physical(&mut sql), source.id);
    let final_projection =
        durable_sort_projection(&final_row, (clock.0.load(Ordering::SeqCst) / 1000) as i64);
    assert!(final_projection == fixture["Final"] && totals(&final_projection) == initial_totals);
    assert_eq!(final_projection["Durability"], expected_durability);
    assert_eq!((successes, rejects, faults), (2, 2, 1));
    assert_eq!(
        final_row.state().unwrap()["personal_cargo_items"],
        final_raw
    );
    assert_eq!(
        final_projection["Locks"][(131072 + lock_slot).to_string()],
        true
    );
    assert_eq!(cargo_wear(&final_projection["Durability"]), final_wear);
    let body = dof100_native_host::personal_cargo::personal_cargo_body(
        &final_row,
        (clock.0.load(Ordering::SeqCst) / 1000) as i64,
    )
    .unwrap();
    assert_eq!(body.len(), 5 + final_count * 153 + 1);
    let mut ordered = final_raw.as_array().unwrap().clone();
    ordered.sort_by_key(|r| r[0].as_u64().unwrap());
    for (i, expected) in ordered.iter().enumerate() {
        let slot = expected[0].as_u64().unwrap() as u16;
        let item = expected[1].as_u64().unwrap() as u32;
        let count = expected[2].as_u64().unwrap() as u32;
        let at = 5 + i * 153;
        assert_eq!(
            u16::from_le_bytes(body[at..at + 2].try_into().unwrap()),
            slot
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 2..at + 6].try_into().unwrap()),
            item
        );
        assert_eq!(
            u32::from_le_bytes(body[at + 6..at + 10].try_into().unwrap()),
            count
        );
        let value = if ids.contains(&(item as i64)) {
            assert_eq!(count, 1);
            final_wear.get(&i32::from(slot)).copied().unwrap_or(100) as u16
        } else {
            0
        };
        assert_eq!(
            u16::from_le_bytes(body[at + 11..at + 13].try_into().unwrap()),
            value
        );
    }
    retire(stream);
    server.stop();
    println!(
        "NATIVE_ORDINARY_DURABLE_CHARM_MATERIAL_SORT_PASS group={group} rows=8 final={final_count} charm-rows={charm_rows} locked=1 explicit={explicit} implicit={implicit} compaction={compaction} fallback={fallback} cases=4 success=2 rejected=2 rollback=1 controlled-held=1"
    );
}
