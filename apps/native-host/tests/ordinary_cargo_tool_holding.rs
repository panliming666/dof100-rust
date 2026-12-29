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
    // ordinary tool/material triples. Do not discard any unexpected row for comparison.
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
    // Physical custody never consumes a tool or changes the ordinary warehouse stage.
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
    for name in ["inventory", "personal_cargo_items"] {
        old_state.as_object_mut().unwrap().remove(name);
        next_state.as_object_mut().unwrap().remove(name);
    }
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
    let mut names = [
        "locked-bag",
        "locked-cargo",
        "full-cargo",
        "closed-cargo",
        "bag-rollback",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<Vec<_>>();
    for n in 0..2 {
        for prefix in ["bag-swap", "bag-split", "bag-merge", "bag-repeat-empty"] {
            names.push(format!("{prefix}-{n}"));
        }
    }
    names.extend(
        [
            "cargo-withdraw-rollback",
            "gold-manual-empty",
            "gold-manual-stack",
            "cargo-deposit-rollback",
            "silver-deposit-empty",
            "silver-deposit-stack",
            "silver-withdraw-manual-empty",
            "silver-withdraw-stack",
            "gold-deposit-auto-empty",
            "gold-deposit-auto-stack",
            "gold-withdraw-auto-stack",
            "gold-withdraw-manual-empty",
            "cargo-reconnect-repeat",
        ]
        .map(str::to_owned),
    );
    names
}
#[test]
#[ignore = "actual fixed C# and native normal owner custody on independent loopback MySQL"]
fn actual_csharp_ordinary_cargo_tool_holding_only() {
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_CARGO_TOOL_HOLD_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert!(
        fixture["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && fixture["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
            && fixture["OrdinaryCargoToolHolding"] == true
            && fixture["ControlledExistingHoldings"] == true
            && fixture["Complete"] == true
    );
    let cases = fixture["Cases"].as_array().unwrap();
    let names = expected_names();
    assert_eq!((cases.len(), names.len()), (26, 26));
    let source: CharacterRecord = serde_json::from_value(fixture["Role"].clone()).unwrap();
    let sibling: CharacterRecord = serde_json::from_value(fixture["Sibling"].clone()).unwrap();
    let other: CharacterRecord = serde_json::from_value(fixture["Other"].clone()).unwrap();
    let name = std::env::var("RUST_CARGO_TOOL_HOLD_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_cargo_tool_hold_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CARGO_TOOL_HOLD_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("RUST_CARGO_TOOL_HOLD_TEST_ACCOUNT").unwrap();
    let owner_password = std::env::var("RUST_CARGO_TOOL_HOLD_LOGIN_PASSWORD").unwrap();
    let device = std::env::var("RUST_CARGO_TOOL_HOLD_TEST_MAC").unwrap();
    let foreign = std::env::var("RUST_CARGO_TOOL_HOLD_OTHER_ACCOUNT").unwrap();
    let foreign_password = std::env::var("RUST_CARGO_TOOL_HOLD_OTHER_PASSWORD").unwrap();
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
    println!("CARGO_TOOL_HOLDING_CHECK selection");
    let initial = physical(&mut sql);
    let expected_initial = &fixture["Initial"];
    assert!(
        projection(&selected(&initial, source.id), created) == *expected_initial,
        "initial actual physical holdings"
    );
    let initial_totals = totals(expected_initial);
    assert_eq!(
        (initial_totals.get(&110), initial_totals.get(&68)),
        (Some(&7), Some(&7))
    );
    let quantity = |projection: &Value, name: &str, item: i64| {
        projection[name]
            .as_array()
            .unwrap()
            .iter()
            .filter(|r| r[1].as_i64() == Some(item))
            .map(|r| r[2].as_i64().unwrap())
            .sum::<i64>()
    };
    assert_eq!(
        (
            quantity(expected_initial, "Bag", 110),
            quantity(expected_initial, "Cargo", 110),
            quantity(expected_initial, "Bag", 68),
            quantity(expected_initial, "Cargo", 68)
        ),
        (6, 1, 5, 2)
    );
    let mut successes = 0;
    let mut rejects = 0;
    let mut faults = 0;
    for (case, expected_name) in cases.iter().zip(names) {
        assert!(case["Name"] == expected_name);
        println!("CARGO_TOOL_HOLDING_CASE {expected_name}");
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
        assert_eq!(op, 19);
        let body = decode(&case["Body"]);
        assert!(
            body.len() == 28
                && matches!(body[0], 0 | 2)
                && matches!(body[11], 0 | 2)
                && (body[0] == 0 || body[11] == 0)
                && matches!(u32::from_le_bytes(body[3..7].try_into().unwrap()), 110 | 68)
        );
        let success = matches!(
            expected_name.as_str(),
            "gold-manual-empty"
                | "gold-manual-stack"
                | "silver-deposit-empty"
                | "silver-deposit-stack"
                | "silver-withdraw-manual-empty"
                | "silver-withdraw-stack"
                | "gold-deposit-auto-empty"
                | "gold-deposit-auto-stack"
                | "gold-withdraw-auto-stack"
                | "gold-withdraw-manual-empty"
        ) || ["bag-swap-", "bag-split-", "bag-merge-"].iter().any(|&p| {
            expected_name
                .strip_prefix(p)
                .and_then(|v| v.parse::<usize>().ok())
                .is_some_and(|n| n < 2)
        });
        assert!(
            case["Success"].as_bool() == Some(success)
                && case["Changed"].as_bool() == Some(success)
        );
        if success {
            successes += 1;
        } else {
            rejects += 1;
        }
        let fault = case["Fault"].as_bool().unwrap();
        assert_eq!(
            fault,
            matches!(
                expected_name.as_str(),
                "bag-rollback" | "cargo-withdraw-rollback" | "cargo-deposit-rollback"
            )
        );
        if fault {
            faults += 1;
            sql.query_drop("CREATE TRIGGER cargo_tool_holding_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'").unwrap();
        }
        let frames = exchange(&mut stream, op, &body);
        if fault {
            sql.query_drop("DROP TRIGGER cargo_tool_holding_fault")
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
        println!("CARGO_TOOL_HOLDING_CHECK source-frames");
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
                && quantity(&actual, "Bag", 110) + quantity(&actual, "Cargo", 110) == 7
                && quantity(&actual, "Bag", 68) + quantity(&actual, "Cargo", 68) == 7,
            "actual physical quantity conservation"
        );
        println!("CARGO_TOOL_HOLDING_CHECK physical");
    }
    let final_row = selected(&physical(&mut sql), source.id);
    let final_projection = projection(&final_row, (clock.0.load(Ordering::SeqCst) / 1000) as i64);
    assert!(final_projection == fixture["Final"] && totals(&final_projection) == initial_totals);
    assert_eq!(
        (
            quantity(&final_projection, "Bag", 110),
            quantity(&final_projection, "Cargo", 110),
            quantity(&final_projection, "Bag", 68),
            quantity(&final_projection, "Cargo", 68)
        ),
        (6, 1, 7, 0)
    );
    assert_eq!((successes, rejects, faults), (16, 10, 3));
    retire(stream);
    server.stop();
    println!(
        "NATIVE_ORDINARY_CARGO_TOOL_HOLDING_PASS templates=2 cases=26 success=16 rejected=10 rollback=3 controlled-held=1"
    );
}

// Native-only continuation of the independently passed fixed-source legacy
// capacity observation. The source receipt is the public aggregate, NOT a
// copied source wire capture. Only isolated, prior existing ordinary rows.
#[test]
#[ignore = "dedicated isolated native ordinary legacy cargo capacity regression"]
fn actual_native_ordinary_legacy_cargo_capacity_only() {
    const ITEMS: [i64; 4] = [8474, 1107, 1113, 8];
    let name = std::env::var("RUST_CARGO_TOOL_HOLD_TEST_DATABASE").unwrap();
    assert!(
        name.strip_prefix("dnf100_legacy_cargo_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    let user = std::env::var("RUST_CARGO_TOOL_HOLD_SQL_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("RUST_CARGO_TOOL_HOLD_TEST_ACCOUNT").unwrap();
    let owner_password = std::env::var("RUST_CARGO_TOOL_HOLD_LOGIN_PASSWORD").unwrap();
    let device = std::env::var("RUST_CARGO_TOOL_HOLD_TEST_MAC").unwrap();
    let foreign = std::env::var("RUST_CARGO_TOOL_HOLD_OTHER_ACCOUNT").unwrap();
    let foreign_password = std::env::var("RUST_CARGO_TOOL_HOLD_OTHER_PASSWORD").unwrap();
    assert!(
        random_suffix(&user, "audit_", 12)
            && random_suffix(&password, "", 48)
            && random_suffix(&owner, "fixture_", 12)
            && random_suffix(&owner_password, "", 48)
            && random_suffix(&device, "", 12)
            && random_suffix(&foreign, "fixture_", 12)
            && random_suffix(&foreign_password, "", 48)
            && owner != foreign
    );
    println!("LEGACY_CARGO_CHECK normal-create");
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &name,
        &user,
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let clock = Arc::new(dof100_native_host::auth_http::SystemHostClock);
    let created = (clock.unix_millis().unwrap() / 1000) as i64;
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    for (account, secret) in [(&owner, &owner_password), (&foreign, &foreign_password)] {
        assert!(
            store
                .create_account(account, &hash_csharp_password(secret).unwrap(), created)
                .unwrap()
        );
    }
    // Original normal source creation for this already-passed source mode:
    // job9 NormalizeCareer(9,1) == 0. Native's existing normal constructor
    // must accept this branch without any modification; otherwise stop.
    let make = |account: &str, name: &str| {
        let role_name = NativeEncodedRoleName::from_decoded(codec, name).unwrap();
        store
            .create_character(account, &role_name, 9, 0, 50, created)
            .unwrap()
            .unwrap()
    };
    let original = make(&owner, "冒险观者");
    let sibling = make(&owner, "仓储同户");
    let other = make(&foreign, "仓储异户");
    assert!(
        original.slot == 0
            && sibling.slot == 1
            && other.slot == 0
            && original.account_id == owner
            && sibling.account_id == owner
            && other.account_id == foreign
            && original.id != sibling.id
            && original.id != other.id
    );
    for row in [&original, &sibling, &other] {
        assert!(row.job == 9 && row.level == 1);
        assert_eq!(row.state().unwrap()["grow_type"].as_u64(), Some(0));
    }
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
    println!("LEGACY_CARGO_CHECK prior-held");
    let prior_physical = physical(&mut sql);
    let prior = store.account_snapshot(&owner).unwrap();
    assert!(
        prior.revision == prior_physical["Revision"].as_i64().unwrap()
            && selected(&prior_physical, original.id) == original
            && selected(&prior_physical, sibling.id) == sibling
            && selected(&prior_physical, other.id) == other
            && prior.characters.iter().any(|r| r == &original)
            && prior.characters.iter().any(|r| r == &sibling)
    );
    let mut held = original.clone();
    let mut state = original.state().unwrap();
    assert_eq!(
        dof100_native_host::personal_cargo::cargo_capacity(&state),
        8
    );
    assert!(
        dof100_native_host::personal_cargo::rows(&state, created)
            .unwrap()
            .is_empty()
    );
    assert!(!bag_rows(&state).iter().any(|r| (80..=84).contains(&r.0)));
    for slot in 80..=84 {
        for field in [
            "inventory_locks",
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
            "adventure_item_expiry",
        ] {
            assert!(
                state[field].is_null()
                    || state[field]
                        .as_object()
                        .is_some_and(|m| !m.contains_key(&slot.to_string()))
            );
        }
    }
    let mut old_rows = Vec::new();
    for (i, item) in ITEMS.into_iter().enumerate() {
        old_rows.push(json!([8 + i, item, 2]));
        old_rows.push(json!([i, item, 3]));
    }
    // Controlled old custody only in the dedicated isolated empty database.
    // No bag item, capacity, qualification, persistent entitlement, or
    // production grant is changed. The original current prior CAS is used.
    state["personal_cargo_items"] = json!(old_rows);
    held.state_json = state.to_string();
    let mut expected_globals: Value =
        serde_json::from_str(prior_physical["Globals"].as_str().unwrap()).unwrap();
    assert_eq!(expected_globals, prior.globals);
    let wallets = expected_globals
        .as_object_mut()
        .unwrap()
        .entry("AccountCera")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .unwrap();
    for row in characters(&prior_physical) {
        assert_eq!(row.state().unwrap()["cera"].as_i64(), Some(0));
        assert_eq!(
            wallets.entry(row.account_id).or_insert(json!(0)).as_i64(),
            Some(0)
        );
    }
    assert!(wallets.len() == 2 && wallets.contains_key(&owner) && wallets.contains_key(&foreign));
    let setup = store
        .save_native_character_no_cera_delta_stage(&prior, &held)
        .unwrap();
    let established = physical(&mut sql);
    assert!(
        setup.snapshot.revision == prior.revision + 1
            && setup.character == held
            && setup.snapshot.globals == expected_globals
            && established["Revision"].as_i64() == Some(prior.revision + 1)
            && serde_json::from_str::<Value>(established["Globals"].as_str().unwrap()).unwrap()
                == expected_globals
            && established["Accounts"] == prior_physical["Accounts"]
            && established["Documents"] == prior_physical["Documents"]
            && selected(&established, held.id) == held
            && selected(&established, sibling.id) == sibling
            && selected(&established, other.id) == other
    );
    let pending = Arc::new(PendingLogins::default());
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
        assert_eq!(
            auth.login(
                &serde_json::to_vec(
                    &json!({"account":owner,"password":owner_password,"mac":device})
                )
                .unwrap(),
                clock.unix_millis().unwrap(),
            )
            .unwrap()
            .status,
            200
        );
        open_tcp(address, &device)
    };
    // Compare actual current owner-visible cargo display with the original
    // strict serializer, never a permissive read that could alter authority.
    let view = |row: &CharacterRecord| {
        let state = row.state().unwrap();
        let now = (clock.unix_millis().unwrap() / 1000) as i64;
        assert_eq!(
            dof100_native_host::personal_cargo::cargo_capacity(&state),
            8
        );
        assert_eq!(
            state.get("personal_cargo_expansion_stage"),
            held.state().unwrap().get("personal_cargo_expansion_stage")
        );
        let mut cargo = dof100_native_host::personal_cargo::rows(&state, now).unwrap();
        cargo.sort_unstable();
        assert_eq!(cargo.len(), 8);
        for (i, item) in ITEMS.into_iter().enumerate() {
            assert!(cargo.contains(&(8 + i as i32, item, 2)));
        }
        json!({"Bag":bag_rows(&state),"Cargo":cargo})
    };
    let verify_cargo_frame = |frames: &[Vec<u8>], row: &CharacterRecord| {
        let expected = dof100_native_host::personal_cargo::personal_cargo_body(
            row,
            (clock.unix_millis().unwrap() / 1000) as i64,
        )
        .unwrap();
        assert_eq!(&expected[..5], &[2, 8, 0, 8, 0]);
        assert!(
            frames
                .iter()
                .any(|f| key(f, 0, 13) && f.get(16..) == Some(expected.as_slice()))
        );
    };
    let mut stream = open();
    println!("LEGACY_CARGO_CHECK selection");
    let frames = exchange(&mut stream, 4, &[0, 0]);
    assert!(frames.iter().any(|f| key(f, 1, 4) && f.get(16) == Some(&1)));
    let initial = physical(&mut sql);
    let current = selected(&initial, held.id);
    verify_cargo_frame(&frames, &current);
    let initial_view = view(&current);
    assert_eq!(initial_view, view(&held));
    let initial_totals = totals(&initial_view);
    let mut expected_bag = bag_rows(&current.state().unwrap());
    let mut expected_cargo =
        dof100_native_host::personal_cargo::rows(&current.state().unwrap(), created).unwrap();
    expected_bag.sort_unstable();
    expected_cargo.sort_unstable();
    let mut successes = 0;
    let mut rejects = 0;
    let mut faults = 0;
    // Source proof aggregate: eight invalid old-slot attempts, four genuine
    // in-range moves, one rollback, and two old-slot attempts after reselect
    // and reconnect. No private source frame was retained or reconstructed.
    let mut cases = Vec::new();
    for (i, item) in ITEMS.into_iter().enumerate() {
        cases.push((i, item, 8 + i as u16, 80 + i as u16, false, false, 0u8));
        cases.push((i, item, 8 + i as u16, u16::MAX, false, false, 1u8));
        if i == 0 {
            cases.push((i, item, i as u16, 80, false, true, 2));
        }
        cases.push((i, item, i as u16, 80 + i as u16, true, false, 3));
    }
    cases.push((0, ITEMS[0], 8, 84, false, false, 4));
    cases.push((3, ITEMS[3], 11, 84, false, false, 5));
    assert_eq!(cases.len(), 15);
    for (i, item, from, to, success, fault, kind) in cases {
        let phase = [
            "old-explicit",
            "old-auto",
            "normal-rollback",
            "normal-in-range",
            "old-reselect",
            "old-reconnect",
        ][usize::from(kind)];
        println!("LEGACY_CARGO_CASE {phase}");
        if kind == 4 {
            let list = exchange(&mut stream, 7, &[]);
            assert!(list.iter().any(|f| key(f, 1, 7) && f.get(16) == Some(&1)));
            select(&mut stream);
        } else if kind == 5 {
            retire(stream);
            stream = open();
            select(&mut stream);
        }
        let before = physical(&mut sql);
        let prior = selected(&before, held.id);
        assert_eq!(
            view(&prior),
            json!({"Bag":expected_bag,"Cargo":expected_cargo})
        );
        let mut body = vec![2];
        body.extend(from.to_le_bytes());
        body.extend(u32::try_from(item).unwrap().to_le_bytes());
        body.extend(1u32.to_le_bytes());
        body.push(0);
        body.extend(to.to_le_bytes());
        body.extend([0u8; 14]);
        if fault {
            sql.query_drop("CREATE TRIGGER legacy_cargo_capacity_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated custody rollback'").unwrap();
        }
        let frames = exchange(&mut stream, 19, &body);
        if fault {
            sql.query_drop("DROP TRIGGER legacy_cargo_capacity_fault")
                .unwrap();
            faults += 1;
        }
        let ack = frames.iter().filter(|f| key(f, 1, 19)).collect::<Vec<_>>();
        assert!(ack.len() == 1 && ack[0].get(16) == Some(&u8::from(success)));
        let after = physical(&mut sql);
        let current = selected(&after, held.id);
        check_physical(&before, &after, held.id, success);
        if success {
            successes += 1;
            let slot = i as i32;
            let index = expected_cargo
                .iter()
                .position(|r| *r == (slot, item, 3))
                .unwrap();
            expected_cargo[index].2 = 2;
            expected_bag.push((i32::from(to), item, 1));
            expected_bag.sort_unstable();
            verify_cargo_frame(&frames, &current);
        } else {
            rejects += 1;
        }
        let now = view(&current);
        assert_eq!(now, json!({"Bag":expected_bag,"Cargo":expected_cargo}));
        assert_eq!(totals(&now), initial_totals);
    }
    assert_eq!((successes, rejects, faults), (4, 11, 1));
    assert_eq!(selected(&physical(&mut sql), sibling.id), sibling);
    assert_eq!(selected(&physical(&mut sql), other.id), other);
    retire(stream);
    server.stop();
    println!(
        "NATIVE_ORDINARY_LEGACY_CARGO_CAPACITY_ACTUAL_PASS templates=4 cases=15 success=4 rejected=11 rollback=1 old-visible=4 controlled-held=1"
    );
}
