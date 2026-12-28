// Use the existing real, local, authenticated fixture transport and SQL
// observation helpers. No test-only production route is registered here.
include!("arad_box_shop_tcp.rs");

use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};

const DREAM_PIN: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const DREAM_TOOL: i64 = 490710163;
const DREAM_PRODUCT: i64 = 401550101;
const DREAM_PHASES: &[&str] = &[
    "source",
    "store",
    "create",
    "holdings",
    "normalize",
    "auth",
    "select",
    "windows",
    "case-before",
    "case-wire",
    "case-physical",
    "case-success",
    "relogin",
    "final",
];
static DREAM_PHASE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
fn dream_phase(name: &'static str) {
    let i = DREAM_PHASES.iter().position(|p| *p == name).unwrap();
    DREAM_PHASE.store(i as u8, Ordering::SeqCst);
    println!("DREAM_EIGHT_NATIVE_PHASE {name}");
}
fn dream_install_diagnostic() {
    std::panic::set_hook(Box::new(|info| {
        let phase = DREAM_PHASES
            .get(usize::from(DREAM_PHASE.load(Ordering::SeqCst)))
            .copied()
            .unwrap_or("source");
        let (origin, line) = info.location().map_or(("other", 0), |loc| {
            let file = loc.file();
            let origin = if file.ends_with("ordinary_avatar_dream_eight.rs") {
                "test"
            } else if file.ends_with("arad_box_shop_tcp.rs") {
                "shared"
            } else {
                "other"
            };
            (origin, if origin == "other" { 0 } else { loc.line() })
        });
        eprintln!("DREAM_EIGHT_NATIVE_PANIC phase={phase} source={origin} line={line}");
    }));
}
fn dream_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}
fn dream_roles(s: &Value) -> Vec<CharacterRecord> {
    s["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| serde_json::from_str(r.as_str().unwrap()).unwrap())
        .collect()
}
fn dream_role(s: &Value, id: u16) -> CharacterRecord {
    let mut roles = dream_roles(s).into_iter().filter(|r| r.id == id);
    let row = roles.next().unwrap();
    assert!(roles.next().is_none());
    row
}
fn dream_other_raw(s: &Value, id: u16) -> Vec<&Value> {
    s["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|raw| {
            serde_json::from_str::<CharacterRecord>(raw.as_str().unwrap())
                .unwrap()
                .id
                != id
        })
        .collect()
}
fn dream_rows(s: &Value, key: &str) -> Vec<Value> {
    let mut rows = s[key].as_array().cloned().unwrap_or_default();
    rows.sort_by_key(|row| row[0].as_i64().unwrap());
    rows
}
fn dream_projection(row: &CharacterRecord) -> Value {
    let s = row.state().unwrap();
    json!({"Bag":dream_rows(&s,"inventory"),"Avatars":dream_rows(&s,"avatar_inventory"),
        "Deadlines":s["adventure_item_expiry"],"BagLocks":s["inventory_locks"],"AvatarLocks":s["avatar_locks"],
        "Dyes":s["avatar_dyes"],"Last":119+dof100_native_host::avatar_inventory::extra_slots(&s)})
}
fn dream_projection_match(actual: &Value, source: &Value, starts: &BTreeMap<i64, i64>) {
    let mut expected = source.clone();
    for (slot, started) in starts {
        let row = expected["Avatars"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|row| row[0].as_i64() == Some(*slot))
            .unwrap();
        assert!(row[1] == DREAM_PRODUCT && row[2] == 3 && row[4] == 1 && row[5] == 2);
        row[3] = json!(started);
    }
    println!(
        "DREAM_EIGHT_NATIVE_PROJECTION bag={} avatars={} deadlines={} locks={} dyes={} last={}",
        u8::from(actual["Bag"] == expected["Bag"]),
        u8::from(actual["Avatars"] == expected["Avatars"]),
        u8::from(actual["Deadlines"] == expected["Deadlines"]),
        u8::from(
            actual["BagLocks"] == expected["BagLocks"]
                && actual["AvatarLocks"] == expected["AvatarLocks"]
        ),
        u8::from(actual["Dyes"] == expected["Dyes"]),
        u8::from(actual["Last"] == expected["Last"])
    );
    assert!(
        actual == &expected,
        "exact original projection, only actual independent permanent purchase instant"
    );
}
fn dream_physical(before: &Value, after: &Value, id: u16, changed: bool) {
    println!(
        "DREAM_EIGHT_NATIVE_STATE globals={} accounts={} docs={} chars={}",
        u8::from(before["Globals"] == after["Globals"]),
        u8::from(before["Accounts"] == after["Accounts"]),
        u8::from(before["Documents"] == after["Documents"]),
        u8::from(before["Characters"] == after["Characters"])
    );
    assert_eq!(
        after["Revision"].as_i64().unwrap(),
        before["Revision"].as_i64().unwrap() + i64::from(changed)
    );
    if !changed {
        assert!(
            before == after,
            "original window, denial and rollback do not write"
        );
        return;
    }
    for key in ["Globals", "Accounts", "Documents"] {
        assert!(before[key] == after[key], "unchanged unrelated documents");
    }
    assert!(
        dream_other_raw(before, id) == dream_other_raw(after, id),
        "sibling and foreign raw records unchanged"
    );
    let old = dream_role(before, id);
    let next = dream_role(after, id);
    let mut comparable = old.clone();
    comparable.state_json = next.state_json.clone();
    assert!(comparable == next, "same owned physical role");
    let mut a = old.state().unwrap();
    let mut b = next.state().unwrap();
    for key in ["inventory", "avatar_inventory", "adventure_item_expiry"] {
        a.as_object_mut().unwrap().remove(key);
        b.as_object_mut().unwrap().remove(key);
    }
    assert!(a == b, "only consumed carried source fields change");
}
fn dream_existing_zero_view(snap: &Value, owner: &str) {
    let globals = world(snap);
    let pool = &globals["AccountFixedMaterials"][owner];
    assert!(
        pool["Version"] == 1
            && pool["Revision"] == 0
            && pool["Counts"]
                .as_array()
                .is_some_and(|a| a.len() == 12 && a.iter().all(|v| v.as_i64() == Some(0)))
            && globals.get("AccountFixedMaterialBlocks").is_none_or(
                |m| m.is_null() || m.as_object().is_some_and(|m| !m.contains_key(owner))
            )
    );
}
fn dream_connect(auth_addr: SocketAddr, game_addr: SocketAddr) -> Client {
    dream_phase("auth");
    let account = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let password = std::env::var("CN100_TEST_GAME_PASSWORD").unwrap();
    let mac = std::env::var("CN100_TEST_GAME_MAC").unwrap();
    let body =
        serde_json::to_vec(&json!({"account":account,"password":password,"mac":mac})).unwrap();
    let reply = http_login(auth_addr, &body);
    assert!(reply.starts_with(b"HTTP/1.1 200 "));
    let stream = TcpStream::connect(game_addr).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(20)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut client = Client {
        stream,
        outbound: 0,
        inbound: 0,
    };
    assert_eq!(client.frame()[..3], [1, 1, 0]);
    let mut report = vec![0; 8];
    report.extend_from_slice(mac.as_bytes());
    client.send(585, &report);
    let mut mid = (account.len() as u32).to_le_bytes().to_vec();
    mid.extend_from_slice(account.as_bytes());
    mid.push(0);
    mid.extend_from_slice(&0u32.to_le_bytes());
    mid.push(0);
    mid.extend_from_slice(&512u32.to_le_bytes());
    mid.extend_from_slice(&[0; 512 + 12 + 2]);
    assert!(
        client
            .exchange(1, &mid)
            .iter()
            .any(|f| f[0] == 1 && op(f) == 1 && f[16] == 1)
    );
    assert!(
        client
            .exchange(8, &[])
            .iter()
            .any(|f| f[0] == 0 && op(f) == 2)
    );
    client
}
fn dream_select(client: &mut Client, id: u16) {
    dream_phase("select");
    let frames = client.exchange(4, &[0, 0]);
    let ack = frames
        .iter()
        .filter(|f| f[0] == 1 && op(f) == 4)
        .collect::<Vec<_>>();
    assert!(
        ack.len() == 1
            && ack[0].len() >= 27
            && ack[0][16] == 1
            && u16::from_le_bytes(ack[0][25..27].try_into().unwrap()) == id,
        "actual ordinary current physical owner"
    );
}
fn dream_prepare(store: &Arc<NativeMysqlStore>, sql: &mut Conn, source: &Value) -> u16 {
    dream_phase("create");
    let prototype: CharacterRecord = serde_json::from_value(source["Role"].clone()).unwrap();
    let sibling: CharacterRecord = serde_json::from_value(source["Sibling"].clone()).unwrap();
    let other: CharacterRecord = serde_json::from_value(source["Other"].clone()).unwrap();
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let other_owner = std::env::var("CN100_TEST_GAME_OTHER_OWNER").unwrap();
    assert!(
        prototype.account_id == owner
            && sibling.account_id == owner
            && other.account_id == other_owner
            && owner != other_owner
            && prototype.slot == 0
            && sibling.slot == 1
            && other.slot == 0
    );
    let auth = AuthService::new(store.clone(), Arc::new(PendingLogins::default()));
    let now = dream_now();
    for (account, password) in [
        (&owner, std::env::var("CN100_TEST_GAME_PASSWORD").unwrap()),
        (
            &other_owner,
            std::env::var("CN100_TEST_GAME_OTHER_PASSWORD").unwrap(),
        ),
    ] {
        assert_eq!(
            auth.register(
                &serde_json::to_vec(&json!({"account":account,"password":password})).unwrap(),
                now
            )
            .unwrap()
            .status,
            200
        );
    }
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let mut roles = Vec::new();
    for expected in [&prototype, &sibling, &other] {
        assert!(expected.job == 0 && expected.level == 1);
        let original = expected.state().unwrap();
        let name = NativeEncodedRoleName::from_decoded(profile, &expected.name).unwrap();
        let grow = original["grow_type"].as_u64().unwrap_or(0) as u8 & 15;
        let actual = store
            .create_character(&expected.account_id, &name, 0, grow, 50, now)
            .unwrap()
            .unwrap();
        assert!(
            actual.id == expected.id
                && actual.account_id == expected.account_id
                && actual.slot == expected.slot
                && actual.name == expected.name
                && actual.job == expected.job
                && actual.level == expected.level
                && actual.state().unwrap()["grow_type"] == original["grow_type"]
        );
        roles.push(actual);
    }
    dream_phase("holdings");
    let row = roles.remove(0);
    let mut state = row.state().unwrap();
    let controlled = prototype.state().unwrap();
    let bag = dream_rows(&controlled, "inventory");
    let orig = dream_rows(&state, "inventory");
    assert!(
        orig == bag
            .iter()
            .filter(|r| r[0] != 65 && r[0] != 66 && r[0] != 67)
            .cloned()
            .collect::<Vec<_>>()
    );
    let deadline_before = source["ReceiptBefore"].as_i64().unwrap();
    let deadline_after = source["ReceiptAfter"].as_i64().unwrap();
    assert!(deadline_before <= deadline_after && deadline_after - deadline_before <= 10);
    let deadlines = controlled["adventure_item_expiry"].as_object().unwrap();
    assert_eq!(deadlines.len(), 3);
    for slot in [65, 66, 67] {
        assert!(
            bag.iter()
                .filter(|r| r[0] == slot)
                .eq([&json!([slot, DREAM_TOOL, 1])])
        );
        let a = deadlines[&slot.to_string()].as_array().unwrap();
        assert_eq!(a.len(), 2);
        assert_eq!(a[0], DREAM_TOOL);
        let end = a[1].as_i64().unwrap();
        assert!(
            end >= deadline_before + 30 * 86400
                && end <= deadline_after + 30 * 86400
                && end > dream_now(),
            "actual source writer's unchanged currently live expiry"
        );
    }
    assert_eq!(
        dof100_native_host::period_inventory::voucher_days(DREAM_TOOL),
        30
    );
    assert!(
        state["adventure_item_expiry"].is_null()
            && state["avatar_dyes"].is_null()
            && controlled["avatar_dyes"].is_null()
    );
    let avatars = dream_rows(&controlled, "avatar_inventory");
    assert!(dream_rows(&state, "avatar_inventory").is_empty() && avatars.len() == 20);
    for (i, a) in avatars.iter().enumerate() {
        let slot = i + 1;
        let item = match slot {
            1..=16 => 39020 + (slot - 1) % 8,
            17 => 39000,
            18 => 39020,
            19 => 39021,
            20 => 39022,
            _ => unreachable!(),
        };
        assert!(a == &json!([slot, item, 3, 0, 1, 0]));
    }
    assert!(
        state["avatar_locks"]
            .as_object()
            .is_none_or(|m| m.is_empty())
            && controlled["avatar_locks"] == json!({"19":true})
    );
    let mut locks = controlled["inventory_locks"].as_object().unwrap().clone();
    assert_eq!(locks.remove("67"), Some(json!(true)));
    assert!(
        state["inventory_locks"]
            .as_object()
            .is_some_and(|m| m == &locks)
            || (state["inventory_locks"].is_null() && locks.is_empty())
    );
    // The exact original source receipt-generated fields, not hand-filled
    // deadlines or a claimed natural acquisition, on the one controlled
    // already created isolated role prior to opening the host.
    for field in [
        "inventory",
        "avatar_inventory",
        "inventory_locks",
        "avatar_locks",
        "adventure_item_expiry",
    ] {
        state[field] = controlled[field].clone();
    }
    let mut held = row.clone();
    held.state_json = state.to_string();
    dream_phase("normalize");
    let prior_raw = snapshot(sql);
    let prior = store.account_snapshot(&owner).unwrap();
    let all = dream_roles(&prior_raw);
    assert!(
        all.len() == 3
            && dream_role(&prior_raw, row.id) == row
            && prior.characters.iter().any(|r| r == &row)
            && all
                .iter()
                .all(|r| r.state().unwrap()["cera"].as_i64() == Some(0))
            && held.state().unwrap()["cera"].as_i64() == Some(0)
    );
    let mut expected_globals = world(&prior_raw);
    assert!(expected_globals == prior.globals);
    let wallets = expected_globals
        .as_object_mut()
        .unwrap()
        .entry("AccountCera")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .unwrap();
    assert!(
        wallets
            .iter()
            .all(|(a, v)| (a == &owner || a == &other_owner) && v.as_i64() == Some(0))
    );
    for role in all {
        wallets.entry(role.account_id).or_insert_with(|| json!(0));
    }
    let saved = store
        .save_native_character_no_cera_delta_stage(&prior, &held)
        .unwrap();
    let after = snapshot(sql);
    assert!(
        saved.snapshot.revision == prior.revision + 1
            && after["Revision"].as_i64() == Some(prior.revision + 1)
            && saved.snapshot.globals == expected_globals
            && world(&after) == expected_globals
            && prior_raw["Accounts"] == after["Accounts"]
            && prior_raw["Documents"] == after["Documents"]
            && dream_other_raw(&prior_raw, row.id) == dream_other_raw(&after, row.id)
            && dream_role(&after, row.id) == held
    );
    dream_projection_match(
        &dream_projection(&held),
        &source["Initial"],
        &BTreeMap::new(),
    );
    row.id
}
fn dream_frames(actual: &[Vec<u8>], source: &Value) {
    let expected = source.as_array().unwrap();
    println!(
        "DREAM_EIGHT_NATIVE_FRAME actual={} expected={}",
        actual.len(),
        expected.len()
    );
    assert_eq!(actual.len(), expected.len());
    for (got, expected) in actual.iter().zip(expected) {
        let want = decode(expected);
        assert!(
            got.len() >= 16 && want.len() >= 16 && got[..7] == want[..7] && got[13..] == want[13..],
            "actual original full frame except independent sequence/checksum"
        );
    }
}
fn dream_success(
    prior: &CharacterRecord,
    saved: &CharacterRecord,
    case: &Value,
    start: i64,
    end: i64,
    starts: &mut BTreeMap<i64, i64>,
) {
    let body = decode(&case["Body"]);
    let tool = i64::from(u16::from_le_bytes(body[13..15].try_into().unwrap()));
    let slots = (0..8)
        .map(|i| {
            i64::from(u16::from_le_bytes(
                body[24 + i * 6..26 + i * 6].try_into().unwrap(),
            ))
        })
        .collect::<Vec<_>>();
    let before = dream_projection(prior);
    let after = dream_projection(saved);
    let old = before["Avatars"].as_array().unwrap();
    let now = after["Avatars"].as_array().unwrap();
    assert_eq!(now.len() + 7, old.len());
    assert!(
        old.iter()
            .filter(|a| !slots.contains(&a[0].as_i64().unwrap()))
            .eq(now
                .iter()
                .filter(|a| !slots.contains(&a[0].as_i64().unwrap())))
    );
    assert!(
        slots[1..]
            .iter()
            .all(|slot| now.iter().all(|row| row[0].as_i64() != Some(*slot)))
    );
    let product = now
        .iter()
        .find(|r| r[0].as_i64() == Some(slots[0]))
        .unwrap();
    let started = product[3].as_i64().unwrap();
    assert!(
        product[1] == DREAM_PRODUCT
            && product[2] == 3
            && product[4] == 1
            && product[5] == 2
            && started >= start
            && started <= end
    );
    let source_out = &case["Outcome"];
    assert!(
        source_out["Item"] == DREAM_PRODUCT
            && source_out["Period"] == 3
            && source_out["Ability"] == 2
            && source_out["ToolSlot"] == tool
    );
    let old_bag = before["Bag"].as_array().unwrap();
    let new_bag = after["Bag"].as_array().unwrap();
    assert!(
        old_bag
            .iter()
            .filter(|b| b[0] == tool)
            .eq([&json!([tool, DREAM_TOOL, 1])])
    );
    assert!(old_bag.iter().filter(|b| b[0] != tool).eq(new_bag.iter()));
    let mut deadlines = before["Deadlines"].as_object().unwrap().clone();
    assert!(
        deadlines.shift_remove(&tool.to_string()).is_some()
            && Value::Object(deadlines) == after["Deadlines"]
    );
    assert!(starts.insert(slots[0], started).is_none());
}

#[test]
#[ignore = "isolated original source/native DREAM with actual original receipt deadlines, ordinary fixed eight-piece only; Actions only"]
fn source_ordinary_avatar_dream_eight() {
    dream_install_diagnostic();
    dream_phase("source");
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ORDINARY_DREAM_EIGHT_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(source["SourceCommit"], DREAM_PIN);
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert!(
        source["OrdinaryDreamEight"] == true
            && source["ControlledExistingHoldings"] == true
            && source["OriginalReceiptDeadlines"] == true
            && source["Complete"] == true
    );
    let cases = source["Cases"].as_array().unwrap();
    let windows = source["Windows"].as_array().unwrap();
    assert_eq!(cases.len(), 13);
    assert_eq!(windows.len(), 2);
    let db = std::env::var("RUST_ORDINARY_DREAM_EIGHT_DATABASE").unwrap();
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let other = std::env::var("CN100_TEST_GAME_OTHER_OWNER").unwrap();
    let generated = |v: &str, prefix: &str, n: usize| {
        v.strip_prefix(prefix).is_some_and(|x| {
            x.len() == n
                && x.bytes()
                    .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        })
    };
    assert!(
        db.strip_prefix("dnf100_dream_eight_rust_")
            .is_some_and(|x| !x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
    );
    assert!(
        generated(&owner, "fixture_", 12)
            && generated(&other, "fixture_", 12)
            && owner != other
            && generated(&user, "audit_", 12)
            && generated(&password, "", 48)
    );
    assert!(
        generated(&std::env::var("CN100_TEST_GAME_PASSWORD").unwrap(), "", 48)
            && generated(
                &std::env::var("CN100_TEST_GAME_OTHER_PASSWORD").unwrap(),
                "",
                48
            )
            && generated(&std::env::var("CN100_TEST_GAME_MAC").unwrap(), "", 12)
    );
    dream_phase("store");
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                &user,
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
            .db_name(Some(&db))
            .user(Some(&user))
            .pass(Some(&password)),
    )
    .unwrap();
    let id = dream_prepare(&store, &mut sql, &source);
    let pending = Arc::new(PendingLogins::default());
    let auth_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let auth_addr = auth_listener.local_addr().unwrap();
    let auth = AuthHttpServer::start(
        auth_listener,
        Arc::new(AuthService::new(store.clone(), pending.clone())),
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    // The actual native host uses its ordinary real system clock. Source
    // receipt deadlines remain the genuine source-generated physical values.
    let game = NativeGameServer::start(
        listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
    )
    .unwrap();
    let mut client = dream_connect(auth_addr, address);
    dream_select(&mut client, id);
    let initial = snapshot(&mut sql);
    dream_existing_zero_view(&initial, &owner);
    let mut starts = BTreeMap::new();
    dream_projection_match(
        &dream_projection(&dream_role(&initial, id)),
        &source["Initial"],
        &starts,
    );
    dream_phase("windows");
    for (i, window) in windows.iter().enumerate() {
        assert_eq!(window["Name"], ["open-live-dream", "open-locked-dream"][i]);
        assert_eq!(window["Opcode"], 44);
        assert_eq!(window["Success"], i == 0);
        let before = snapshot(&mut sql);
        dream_projection_match(
            &dream_projection(&dream_role(&before, id)),
            &window["Before"],
            &starts,
        );
        let actual = client.exchange(44, &decode(&window["Body"]));
        dream_frames(&actual, &window["Frames"]);
        let after = snapshot(&mut sql);
        dream_physical(&before, &after, id, false);
        dream_projection_match(
            &dream_projection(&dream_role(&after, id)),
            &window["After"],
            &starts,
        );
    }
    let names = [
        "wrong-count",
        "duplicate-slot",
        "wrong-item",
        "wrong-product",
        "wrong-ability",
        "locked-tool",
        "locked-avatar",
        "basic-grade",
        "eight-ordinary",
        "duplicate-first",
        "rollback-ordinary",
        "retry-ordinary",
        "duplicate-retry",
    ];
    let mut successes = 0;
    for (index, case) in cases.iter().enumerate() {
        assert_eq!(case["Name"], names[index]);
        assert_eq!(case["Opcode"], 1113);
        println!("DREAM_EIGHT_NATIVE_CASE {}", names[index]);
        if case["Reselect"] == true {
            dream_phase("relogin");
            assert!(
                client
                    .exchange(7, &[])
                    .iter()
                    .any(|f| f[0] == 1 && op(f) == 7 && f[16] == 1)
            );
            dream_select(&mut client, id);
        }
        if case["Reconnect"] == true {
            dream_phase("relogin");
            client.send(3, &[0]);
            assert_eq!(client.frame()[..3], [1, 3, 0]);
            drop(client);
            std::thread::sleep(Duration::from_millis(1200));
            client = dream_connect(auth_addr, address);
            dream_select(&mut client, id);
        }
        dream_phase("case-before");
        let before = snapshot(&mut sql);
        dream_existing_zero_view(&before, &owner);
        let prior = dream_role(&before, id);
        dream_projection_match(&dream_projection(&prior), &case["Before"], &starts);
        let at = dream_now();
        if case["Fault"] == true {
            sql.query_drop("CREATE TRIGGER dream_eight_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated dream rollback'").unwrap();
        }
        dream_phase("case-wire");
        let actual = client.exchange(1113, &decode(&case["Body"]));
        if case["Fault"] == true {
            sql.query_drop("DROP TRIGGER dream_eight_fault").unwrap();
        }
        let end = dream_now();
        dream_frames(&actual, &case["Frames"]);
        dream_phase("case-physical");
        let after = snapshot(&mut sql);
        let changed = case["Success"] == true;
        dream_physical(&before, &after, id, changed);
        let actual_role = dream_role(&after, id);
        if changed {
            dream_phase("case-success");
            dream_success(&prior, &actual_role, case, at, end, &mut starts);
            successes += 1;
        }
        dream_projection_match(&dream_projection(&actual_role), &case["After"], &starts);
    }
    dream_phase("final");
    assert_eq!(successes, 2);
    assert_eq!(starts.len(), 2);
    let final_role = dream_role(&snapshot(&mut sql), id);
    dream_projection_match(&dream_projection(&final_role), &source["Final"], &starts);
    drop(client);
    game.stop();
    auth.stop();
    println!(
        "NATIVE_ORDINARY_DREAM_EIGHT_PASS cases=13 success=2 rejected=11 windows=2 original-receipt=1 controlled-held=1"
    );
}
