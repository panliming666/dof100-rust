// Reuse the already proven loopback auth/TCP/SQL fixture helpers unchanged.
include!("arad_box_shop_tcp.rs");

use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use dof100_native_host::avatar_c99_catalog::Catalog;

const C99_PIN: &str = "68d38fbd5e2a26e6cbef6a500325a27299ddac1f";
const C99_TOOL: u32 = 21;
const C99_FIRST: u32 = 39000;
const C99_SECOND: u32 = 39020;
const C99_EXPLICIT: u32 = 39086;

// Only bounded stage labels and source/path line numbers leave this test
// on failure. Never print panic payloads, SQL snapshots or actual identities.
const C99_DIAG_PHASES: &[&str] = &[
    "source",
    "identity",
    "native-store",
    "fixture",
    "register",
    "create-roles",
    "starter-bag",
    "held-shape",
    "canonical-wallet",
    "host-start",
    "auth",
    "select",
    "initial-projection",
    "fixed-view",
    "window-before",
    "window-exchange",
    "window-frames",
    "window-physical",
    "case-select",
    "case-before",
    "case-source",
    "case-exchange",
    "case-physical",
    "case-frames",
    "case-success",
    "final",
];
static C99_DIAG_PHASE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
fn c99_phase(name: &'static str) {
    let at = C99_DIAG_PHASES
        .iter()
        .position(|phase| *phase == name)
        .expect("fixed test phase");
    C99_DIAG_PHASE.store(at as u8, Ordering::SeqCst);
    println!("AVATAR_C99_NATIVE_DIAG phase={name}");
}
fn c99_install_panic_diagnostic() {
    std::panic::set_hook(Box::new(|info| {
        let at = usize::from(C99_DIAG_PHASE.load(Ordering::SeqCst));
        let phase = C99_DIAG_PHASES.get(at).copied().unwrap_or("source");
        let (origin, line) = info.location().map_or(("other", 0), |loc| {
            let file = loc.file();
            let origin = if file.ends_with("ordinary_avatar_c99.rs") {
                "test"
            } else if file.ends_with("arad_box_shop_tcp.rs") {
                "shared"
            } else {
                "other"
            };
            (origin, if origin == "other" { 0 } else { loc.line() })
        });
        eprintln!("AVATAR_C99_NATIVE_PANIC phase={phase} source={origin} line={line}");
    }));
}
fn c99_projection_equal(actual: &Value, expected: &Value) -> bool {
    println!(
        "AVATAR_C99_NATIVE_PROJECTION bag={} avatars={} baglocks={} avatarlocks={} dyes={} last={}",
        u8::from(actual["Bag"] == expected["Bag"]),
        u8::from(actual["Avatars"] == expected["Avatars"]),
        u8::from(actual["BagLocks"] == expected["BagLocks"]),
        u8::from(actual["AvatarLocks"] == expected["AvatarLocks"]),
        u8::from(actual["Dyes"] == expected["Dyes"]),
        u8::from(actual["Last"] == expected["Last"])
    );
    actual == expected
}

fn c99_chars(snap: &Value) -> Vec<CharacterRecord> {
    snap["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|raw| serde_json::from_str(raw.as_str().unwrap()).unwrap())
        .collect()
}
fn c99_role(snap: &Value, id: u16) -> CharacterRecord {
    let mut rows = c99_chars(snap).into_iter().filter(|r| r.id == id);
    let role = rows.next().unwrap();
    assert!(rows.next().is_none(), "one existing physical role");
    role
}
fn c99_raw_rows(state: &Value, key: &str) -> Vec<Value> {
    let mut rows = state[key].as_array().cloned().unwrap_or_default();
    rows.sort_by_key(|r| r[0].as_i64().unwrap());
    rows
}
fn c99_projection(row: &CharacterRecord) -> Value {
    let state = row.state().unwrap();
    json!({
        "Bag":c99_raw_rows(&state,"inventory"),
        "Avatars":c99_raw_rows(&state,"avatar_inventory"),
        "BagLocks":state["inventory_locks"],
        "AvatarLocks":state["avatar_locks"],
        "Dyes":state["avatar_dyes"],
        "Last":119+dof100_native_host::avatar_inventory::extra_slots(&state)
    })
}
fn c99_other_raw(snap: &Value, id: u16) -> Vec<&Value> {
    snap["Characters"]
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
fn c99_physical(before: &Value, after: &Value, id: u16, changed: bool) {
    println!(
        "AVATAR_C99_NATIVE_STATE revision={} globals={} accounts={} documents={} characters={}",
        u8::from(
            after["Revision"].as_i64()
                == before["Revision"].as_i64().map(|r| r + i64::from(changed))
        ),
        u8::from(before["Globals"] == after["Globals"]),
        u8::from(before["Accounts"] == after["Accounts"]),
        u8::from(before["Documents"] == after["Documents"]),
        u8::from(before["Characters"] == after["Characters"])
    );
    assert_eq!(
        after["Revision"].as_i64().unwrap(),
        before["Revision"].as_i64().unwrap() + i64::from(changed),
        "only original successful character save"
    );
    if !changed {
        assert!(before == after, "denial/window/fault physical zero writes");
        return;
    }
    for k in ["Globals", "Accounts", "Documents"] {
        assert!(
            before[k] == after[k],
            "no unrelated physical document changes"
        );
    }
    let old = c99_role(before, id);
    let next = c99_role(after, id);
    let mut comparable = old.clone();
    comparable.state_json = next.state_json.clone();
    assert!(comparable == next, "same original physical identity");
    assert!(
        c99_other_raw(before, id) == c99_other_raw(after, id),
        "other physical characters unchanged byte-for-byte"
    );
    let mut old_state = old.state().unwrap();
    let mut next_state = next.state().unwrap();
    for key in ["inventory", "avatar_inventory"] {
        old_state.as_object_mut().unwrap().remove(key);
        next_state.as_object_mut().unwrap().remove(key);
    }
    assert!(
        old_state == next_state,
        "only original two carried inventory containers change"
    );
}
fn c99_existing_zero_view(snap: &Value, owner: &str) {
    let globals = world(snap);
    let pool = &globals["AccountFixedMaterials"][owner];
    println!(
        "AVATAR_C99_NATIVE_ZERO version={} revision={} counts={} unblocked={}",
        u8::from(pool["Version"] == 1),
        u8::from(pool["Revision"] == 0),
        u8::from(pool["Counts"].as_array().is_some_and(
            |counts| counts.len() == 12 && counts.iter().all(|v| v.as_i64() == Some(0))
        )),
        u8::from(
            globals.get("AccountFixedMaterialBlocks").is_none_or(
                |v| v.is_null() || v.as_object().is_some_and(|m| !m.contains_key(owner))
            )
        )
    );
    assert!(
        pool["Version"] == 1
            && pool["Revision"] == 0
            && pool["Counts"].as_array().is_some_and(
                |counts| counts.len() == 12 && counts.iter().all(|v| v.as_i64() == Some(0))
            )
            && globals.get("AccountFixedMaterialBlocks").is_none_or(
                |v| v.is_null() || v.as_object().is_some_and(|m| !m.contains_key(owner))
            ),
        "actual selection initialized its own ordinary fixed view"
    );
}
// Reuse the exact original authorized test helper from the already-passed
// ordinary HeldCustody fixture. Its helper functions are byte-for-byte the
// same as the later F124 fixture. The focused workflow uses an exact C99
// test-name filter; it never runs the included fixture's ignored test.
mod c99_normal_fixture {
    include!("ordinary_held_custody.rs");

    pub(super) fn connect_known(address: SocketAddr, device: &str) -> TcpStream {
        open_tcp(address, device)
    }

    pub(super) fn exchange_known(stream: &mut TcpStream, op: u16, body: &[u8]) -> Vec<Vec<u8>> {
        exchange(stream, op, body)
    }

    pub(super) fn send_known(stream: &mut TcpStream, op: u16, body: &[u8]) {
        send(stream, op, body);
    }

    pub(super) fn frame_known(stream: &mut TcpStream) -> Vec<u8> {
        frame(stream)
    }
}

struct C99Client {
    stream: TcpStream,
}

impl C99Client {
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        c99_normal_fixture::exchange_known(&mut self.stream, opcode, body)
    }

    fn send(&mut self, opcode: u16, body: &[u8]) {
        c99_normal_fixture::send_known(&mut self.stream, opcode, body);
    }

    fn frame(&mut self) -> Vec<u8> {
        c99_normal_fixture::frame_known(&mut self.stream)
    }
}

fn c99_connect(
    auth: &AuthService<NativeMysqlStore>,
    game_address: SocketAddr,
    now: u64,
) -> C99Client {
    c99_phase("auth");
    let account = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let password = std::env::var("CN100_TEST_GAME_PASSWORD").unwrap();
    let device = std::env::var("CN100_TEST_GAME_MAC").unwrap();
    let body =
        serde_json::to_vec(&json!({"account":account,"password":password,"mac":device})).unwrap();
    // Genuine credential verification and normal pending authorization,
    // exactly as the proven isolated HeldCustody/F124 test fixture.
    let authenticated = auth.login(&body, now).unwrap().status == 200;
    println!(
        "AVATAR_C99_NATIVE_AUTH_SERVICE success={}",
        u8::from(authenticated)
    );
    assert!(authenticated);
    let stream = c99_normal_fixture::connect_known(game_address, &device);
    println!("AVATAR_C99_NATIVE_AUTH_FIXTURE success=1");
    C99Client { stream }
}

fn c99_select(client: &mut C99Client, id: u16) {
    c99_phase("select");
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
        "actual own source role selection"
    );
}
fn c99_prepare_role(
    store: &Arc<NativeMysqlStore>,
    sql: &mut Conn,
    source: &Value,
    clock_sec: i64,
) -> u16 {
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
    c99_phase("register");
    let registration = AuthService::new(store.clone(), Arc::new(PendingLogins::default()));
    for (account, password) in [
        (&owner, std::env::var("CN100_TEST_GAME_PASSWORD").unwrap()),
        (
            &other_owner,
            std::env::var("CN100_TEST_GAME_OTHER_PASSWORD").unwrap(),
        ),
    ] {
        assert_eq!(
            registration
                .register(
                    &serde_json::to_vec(&json!({"account":account,"password":password})).unwrap(),
                    clock_sec
                )
                .unwrap()
                .status,
            200
        );
    }
    c99_phase("create-roles");
    let profile = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let mut actual_roles = Vec::new();
    for expected in [&prototype, &sibling, &other] {
        assert!(expected.job == 0 && expected.level == 1);
        let name = NativeEncodedRoleName::from_decoded(profile, &expected.name).unwrap();
        let original = expected.state().unwrap();
        let grow = original["grow_type"].as_u64().unwrap_or(0) as u8 & 15;
        let actual = store
            .create_character(
                &expected.account_id,
                &name,
                expected.job,
                grow,
                50,
                clock_sec,
            )
            .unwrap()
            .unwrap();
        println!(
            "AVATAR_C99_NATIVE_ROLE identity={} branch={} ordinary={}",
            u8::from(
                actual.id == expected.id
                    && actual.account_id == expected.account_id
                    && actual.name == expected.name
                    && actual.slot == expected.slot
            ),
            u8::from(actual.state().unwrap()["grow_type"] == original["grow_type"]),
            u8::from(actual.job == expected.job && actual.level == expected.level)
        );
        assert!(
            actual.id == expected.id
                && actual.account_id == expected.account_id
                && actual.name == expected.name
                && actual.slot == expected.slot
                && actual.job == expected.job
                && actual.level == expected.level,
            "same ordinary creation rules and original identity"
        );
        assert_eq!(
            actual.state().unwrap()["grow_type"],
            original["grow_type"],
            "same ordinary original branch"
        );
        actual_roles.push(actual);
    }
    c99_phase("starter-bag");
    let row = actual_roles.remove(0);
    let mut state = row.state().unwrap();
    let controlled = prototype.state().unwrap();
    let old_bag = c99_raw_rows(&state, "inventory");
    let source_bag = c99_raw_rows(&controlled, "inventory");
    let kept = source_bag
        .iter()
        .filter(|r| r[0] != 65 && r[0] != 67)
        .cloned()
        .collect::<Vec<_>>();
    println!(
        "AVATAR_C99_NATIVE_STARTER same={} free={}",
        u8::from(old_bag == kept),
        u8::from(old_bag.iter().all(|r| r[0] != 65 && r[0] != 67))
    );
    assert!(
        old_bag == kept && old_bag.iter().all(|r| r[0] != 65 && r[0] != 67),
        "unchanged legitimate native starter bag"
    );
    assert!(
        source_bag
            .iter()
            .filter(|r| r[0] == 65)
            .eq([&json!([65, C99_TOOL, 3])])
            && source_bag
                .iter()
                .filter(|r| r[0] == 67)
                .eq([&json!([67, C99_TOOL, 1])])
    );
    c99_phase("held-shape");
    let source_avatars = c99_raw_rows(&controlled, "avatar_inventory");
    let catalog = Catalog::pinned().unwrap();
    assert!(c99_raw_rows(&state, "avatar_inventory").is_empty() && source_avatars.len() == 13);
    for (index, a) in source_avatars.iter().enumerate() {
        let item = a[1].as_u64().unwrap() as u32;
        assert!(
            a[0] == index + 1
                && matches!(item, C99_FIRST | C99_SECOND)
                && catalog
                    .material(0, item)
                    .is_some_and(|(p, g)| p == 0 && matches!(g, 1 | 2))
                && a[4] == 1
                && a[5] == 0
        );
    }
    assert!(
        state["avatar_dyes"].is_null()
            && controlled["avatar_dyes"].is_null()
            && state["avatar_locks"]
                .as_object()
                .is_none_or(|m| m.is_empty())
            && controlled["avatar_locks"] == json!({"6":true})
    );
    let mut expected_locks = controlled["inventory_locks"].as_object().unwrap().clone();
    assert_eq!(expected_locks.remove("67"), Some(json!(true)));
    assert!(
        state["inventory_locks"]
            .as_object()
            .is_some_and(|m| m == &expected_locks)
            || (state["inventory_locks"].is_null() && expected_locks.is_empty())
    );
    // Only controlled source-proved preholding on one already-created test
    // row, prior to starting either host. No production grant or natural
    // acquisition is asserted; source/native original qualification remains.
    for key in [
        "inventory",
        "avatar_inventory",
        "inventory_locks",
        "avatar_locks",
    ] {
        state[key] = controlled[key].clone();
    }
    let mut held = row.clone();
    held.state_json = state.to_string();
    // This one test-only prior write uses the genuine Cera-preserving
    // CommitCharacterState equivalent, as in the controlled ordinary story
    // fixture. A last freshly created zero-Cera role may not yet have its
    // durable wallet mapping; normalize only real missing zero mirrors before
    // the actual commands. Do not relax any of their physical comparisons.
    c99_phase("canonical-wallet");
    let prior_raw = snapshot(sql);
    let prior = store.account_snapshot(&owner).unwrap();
    let all_rows = c99_chars(&prior_raw);
    assert!(
        all_rows.len() == 3
            && c99_role(&prior_raw, row.id) == row
            && prior.characters.iter().any(|r| r == &row)
            && all_rows
                .iter()
                .all(|r| r.state().unwrap()["cera"].as_i64() == Some(0))
    );
    assert!(held.state().unwrap()["cera"].as_i64() == Some(0));
    let mut expected_globals = world(&prior_raw);
    assert!(expected_globals == prior.globals);
    let wallets = expected_globals
        .as_object_mut()
        .unwrap()
        .entry("AccountCera")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .unwrap();
    assert!(wallets.iter().all(
        |(account, value)| (account == &owner || account == &other_owner)
            && value.as_i64() == Some(0)
    ));
    println!(
        "AVATAR_C99_NATIVE_WALLET owner={} other={}",
        u8::from(wallets.contains_key(&owner)),
        u8::from(wallets.contains_key(&other_owner))
    );
    for role in all_rows {
        wallets.entry(role.account_id).or_insert_with(|| json!(0));
    }
    let stored = store
        .save_native_character_no_cera_delta_stage(&prior, &held)
        .unwrap();
    let after = snapshot(sql);
    assert!(
        stored.snapshot.revision == prior.revision + 1
            && after["Revision"].as_i64() == Some(prior.revision + 1)
            && stored.snapshot.globals == expected_globals
            && world(&after) == expected_globals
            && prior_raw["Accounts"] == after["Accounts"]
            && prior_raw["Documents"] == after["Documents"]
            && c99_other_raw(&prior_raw, row.id) == c99_other_raw(&after, row.id)
            && c99_role(&after, row.id) == held,
        "real prior zero mirror normalization only"
    );
    assert!(
        c99_projection_equal(&c99_projection(&held), &source["Initial"]),
        "exact original controlled preholding projection"
    );
    row.id
}
fn c99_frame_exact(actual: &[u8], expected: &Value) {
    let expected = decode(expected);
    let adequate = actual.len() >= 16 && expected.len() >= 16;
    println!(
        "AVATAR_C99_NATIVE_FRAME_MATCH header={} body={}",
        u8::from(adequate && actual[..7] == expected[..7]),
        u8::from(adequate && actual[13..] == expected[13..])
    );
    assert!(
        actual.len() >= 16
            && expected.len() >= 16
            && actual[..7] == expected[..7]
            && actual[13..] == expected[13..],
        "full source frame except independent sequence/checksum"
    );
}
fn c99_avatar(row: &Value) -> [i64; 6] {
    let a = row.as_array().unwrap();
    assert_eq!(a.len(), 6);
    std::array::from_fn(|i| a[i].as_i64().unwrap())
}
fn c99_expiry(a: [i64; 6], now: i64) -> (u32, u32) {
    if a[2] == 3 {
        return (0, 0);
    }
    assert!(matches!(a[2], 1 | 2));
    let end = a[3] + if a[2] == 1 { 7 * 86400 } else { 30 * 86400 };
    assert!((1..=i64::from(i32::MAX)).contains(&(end - now)) && end < i64::from(u32::MAX));
    ((end - now) as u32, end as u32)
}
fn c99_avatar_body(a: [i64; 6], now: i64) -> Vec<u8> {
    let (value, end) = c99_expiry(a, now);
    let mut body = vec![0; 168];
    body[0] = 1;
    body[1] = 1;
    body[3..5].copy_from_slice(&(a[0] as u16).to_le_bytes());
    body[5..9].copy_from_slice(&(a[1] as u32).to_le_bytes());
    body[9..13].copy_from_slice(&value.to_le_bytes());
    body[14..16].copy_from_slice(&(a[5] as u16).to_le_bytes());
    body[59..63].copy_from_slice(&end.to_le_bytes());
    body
}
fn c99_success(
    actual: &[Vec<u8>],
    case: &Value,
    before: &CharacterRecord,
    after: &CharacterRecord,
    now: i64,
) {
    let request = decode(&case["Body"]);
    let u16at = |at: usize| u16::from_le_bytes(request[at..at + 2].try_into().unwrap());
    let u32at = |at: usize| u32::from_le_bytes(request[at..at + 4].try_into().unwrap());
    let tool_slot = i64::from(u16at(0));
    let slots = [i64::from(u16at(2)), i64::from(u16at(8))];
    assert_eq!(tool_slot, 65);
    let prior = c99_projection(before);
    let saved = c99_projection(after);
    let old = prior["Avatars"].as_array().unwrap();
    let new = saved["Avatars"].as_array().unwrap();
    let find = |rows: &[Value], slot: i64| {
        rows.iter()
            .find(|a| a[0].as_i64() == Some(slot))
            .map(c99_avatar)
    };
    let first = find(old, slots[0]).unwrap();
    let second = find(old, slots[1]).unwrap();
    let product = find(new, slots[0]).unwrap();
    let bonus = find(new, slots[1]);
    let source_old = case["Before"]["Avatars"].as_array().unwrap();
    assert!(
        find(source_old, slots[0]) == Some(first) && find(source_old, slots[1]) == Some(second),
        "same actual original two input copies before source and native success"
    );

    assert_eq!(
        [first[1], second[1]],
        [i64::from(u32at(4)), i64::from(u32at(10))]
    );
    assert!(
        old.iter()
            .filter(|r| !slots.contains(&r[0].as_i64().unwrap()))
            .eq(new
                .iter()
                .filter(|r| !slots.contains(&r[0].as_i64().unwrap()))),
        "unchanged every other original avatar"
    );
    assert_eq!(new.len() + usize::from(bonus.is_none()), old.len());
    let catalog = Catalog::pinned().unwrap();
    let formula = catalog.formula(before.job, 0).unwrap();
    assert!(
        formula
            .advanced
            .iter()
            .any(|p| i64::from(p[0]) == product[1] && p[1] > 0)
    );
    if request[20] == 0 {
        assert_eq!(product[1], i64::from(C99_EXPLICIT));
    } else {
        assert_eq!(request[20], 1);
    }
    let duration = |a: [i64; 6]| i64::from(c99_expiry(a, now).0);
    let left = duration(first) + duration(second);
    let (period, start) = if first[2] == 3 && second[2] == 3 {
        (3, now)
    } else {
        assert!(first[2] != 3 && second[2] != 3 && left > 0);
        (2, now + left - 30 * 86400)
    };
    assert_eq!(
        [product[2], product[3], product[4], product[5]],
        [period, start, 1, 0]
    );
    if let Some(bonus) = bonus {
        assert!(
            formula
                .rare
                .iter()
                .any(|p| i64::from(p[0]) == bonus[1] && p[1] > 0)
        );
        assert_eq!(
            [bonus[2], bonus[3], bonus[4], bonus[5]],
            [period, start, 1, 0]
        );
    }
    // Original source's actual independent draw, not a native RNG seed or a
    // forced result. Only deterministic projection fields are cross-equal.
    let source_out = &case["Outcome"];
    assert!(
        formula
            .advanced
            .iter()
            .any(|p| source_out["Base"].as_u64() == Some(u64::from(p[0])))
    );
    if request[20] == 0 {
        assert_eq!(source_out["Base"], C99_EXPLICIT);
    }
    let source_bonus = source_out["Bonus"].as_u64().unwrap();
    assert!(source_bonus == 0 || formula.rare.iter().any(|p| u64::from(p[0]) == source_bonus));
    assert_eq!(source_out["Period"], period);
    assert_eq!(source_out["Ability"], 0);
    let old_bag = prior["Bag"].as_array().unwrap();
    let next_bag = saved["Bag"].as_array().unwrap();
    let old_tool = old_bag
        .iter()
        .find(|r| r[0] == tool_slot && r[1] == C99_TOOL)
        .unwrap()[2]
        .as_i64()
        .unwrap();
    let remaining = old_tool - 1;
    assert!(
        old_bag
            .iter()
            .filter(|r| r[0] != tool_slot)
            .eq(next_bag.iter().filter(|r| r[0] != tool_slot))
    );
    if remaining == 0 {
        assert!(next_bag.iter().all(|r| r[0] != tool_slot));
    } else {
        assert!(
            next_bag
                .iter()
                .any(|r| r == &json!([tool_slot, C99_TOOL, remaining]))
        );
    }
    assert_eq!(source_out["RemainingTool"], remaining);
    assert!(saved["Bag"] == case["After"]["Bag"]);
    let expected = case["Frames"].as_array().unwrap();
    assert_eq!(actual.len(), 4);
    assert_eq!(expected.len(), 4);
    assert!(
        actual[0][0] == 1
            && op(&actual[0]) == 99
            && actual[1..].iter().all(|f| f[0] == 0 && op(f) == 14)
    );
    // Independent exact source serializer for the actual native physical
    // result. The source itself validated its own same shape in Success().
    let mut ack = vec![1, 3, 0];
    ack.extend((tool_slot as u16).to_le_bytes());
    ack.extend(1u32.to_le_bytes());
    for slot in slots {
        ack.push(1);
        ack.extend((slot as u16).to_le_bytes());
        ack.extend(1u32.to_le_bytes());
    }
    for a in [Some(product), bonus] {
        if let Some(a) = a {
            ack.extend((a[0] as u16).to_le_bytes());
            ack.extend((a[1] as u32).to_le_bytes());
            ack.extend(c99_expiry(a, now).0.to_le_bytes());
            ack.extend((a[5] as u16).to_le_bytes());
            ack.extend([0; 8]);
        } else {
            ack.extend([0; 12]);
        }
    }
    assert!(
        actual[0][15] == 0 && actual[0][16..] == ack,
        "complete C99 actual result byte projection"
    );
    c99_frame_exact(&actual[1], &expected[1]);
    let empty = [slots[1], 0, 3, 0, 1, 0];
    assert!(
        actual[2][15] == 0 && actual[2][16..] == c99_avatar_body(product, now),
        "complete actual primary N14"
    );
    assert!(
        actual[3][15] == 0 && actual[3][16..] == c99_avatar_body(bonus.unwrap_or(empty), now),
        "complete actual bonus or empty N14"
    );
}

#[test]
#[ignore = "isolated source and native ordinary C99 controlled existing holdings, original actual server RNG; Actions only"]
fn source_ordinary_avatar_c99() {
    c99_install_panic_diagnostic();
    c99_phase("source");
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ORDINARY_AVATAR_C99_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    assert_eq!(source["SourceCommit"], C99_PIN);
    assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
    assert!(
        source["OrdinaryAvatarC99"] == true
            && source["ControlledExistingHoldings"] == true
            && source["Complete"] == true
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 14);
    let windows = source["Windows"].as_array().unwrap();
    assert_eq!(windows.len(), 2);
    c99_phase("identity");
    let db = std::env::var("RUST_ORDINARY_AVATAR_C99_DATABASE").unwrap();
    let sql_user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    let db_password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let other_owner = std::env::var("CN100_TEST_GAME_OTHER_OWNER").unwrap();
    let generated = |v: &str, prefix: &str, n: usize| {
        v.strip_prefix(prefix).is_some_and(|s| {
            s.len() == n
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
    };
    assert!(
        db.strip_prefix("dnf100_avatar_c99_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    assert!(
        generated(&sql_user, "audit_", 12)
            && generated(&owner, "fixture_", 12)
            && generated(&other_owner, "fixture_", 12)
            && owner != other_owner
    );
    assert!(
        generated(&db_password, "", 48)
            && generated(&std::env::var("CN100_TEST_GAME_PASSWORD").unwrap(), "", 48)
            && generated(
                &std::env::var("CN100_TEST_GAME_OTHER_PASSWORD").unwrap(),
                "",
                48
            )
            && generated(&std::env::var("CN100_TEST_GAME_MAC").unwrap(), "", 12)
    );
    c99_phase("native-store");
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                &sql_user,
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
            .db_name(Some(&db))
            .user(Some(&sql_user))
            .pass(Some(&db_password)),
    )
    .unwrap();
    let first_sec = windows[0]["Now"].as_i64().unwrap();
    c99_phase("fixture");
    println!("AVATAR_C99_NATIVE_PHASE prepare");
    let id = c99_prepare_role(&store, &mut sql, &source, first_sec);
    let clock = Arc::new(Clock(
        AtomicU64::new(first_sec as u64 * 1000),
        AtomicU64::new(1_000_000),
    ));
    c99_phase("host-start");
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let game_listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let game_address = game_listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        game_listener,
        store,
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock.clone(),
    )
    .unwrap();
    let mut client = c99_connect(&auth, game_address, clock.0.load(Ordering::SeqCst));
    c99_select(&mut client, id);
    c99_phase("initial-projection");
    let selected = snapshot(&mut sql);
    assert!(c99_projection_equal(
        &c99_projection(&c99_role(&selected, id)),
        &source["Initial"]
    ));
    c99_phase("fixed-view");
    c99_existing_zero_view(&selected, &owner);
    for (index, window) in windows.iter().enumerate() {
        assert_eq!(window["Opcode"], 44);
        assert_eq!(
            window["Name"],
            ["open-ordinary-tool", "open-locked-tool"][index]
        );
        assert_eq!(window["Success"], index == 0);
        let now = window["Now"].as_u64().unwrap();
        assert!(now * 1000 >= clock.0.load(Ordering::SeqCst));
        clock.0.store(now * 1000, Ordering::SeqCst);
        c99_phase("window-before");
        println!("AVATAR_C99_NATIVE_PHASE window");
        let before = snapshot(&mut sql);
        assert!(c99_projection(&c99_role(&before, id)) == window["Before"]);
        c99_phase("window-exchange");
        let frames = client.exchange(44, &decode(&window["Body"]));
        c99_phase("window-frames");
        let expected = window["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), if index == 0 { 2 } else { 1 });
        println!(
            "AVATAR_C99_NATIVE_FRAME actual={} expected={}",
            frames.len(),
            expected.len()
        );
        assert_eq!(frames.len(), expected.len());
        for (actual, expected) in frames.iter().zip(expected) {
            c99_frame_exact(actual, expected);
        }
        c99_phase("window-physical");
        let after = snapshot(&mut sql);
        c99_physical(&before, &after, id, false);
        assert!(c99_projection(&c99_role(&after, id)) == window["After"]);
    }
    let names = [
        "duplicate-slot",
        "wrong-item",
        "invalid-choice",
        "invalid-option",
        "locked-tool",
        "locked-avatar",
        "mixed-period",
        "expired-avatar",
        "explicit-ordinary",
        "duplicate-explicit",
        "random-timed",
        "rollback-ordinary",
        "retry-ordinary",
        "duplicate-retry",
    ];
    let mut success = 0;
    for (index, case) in cases.iter().enumerate() {
        assert_eq!(case["Name"], names[index]);
        assert_eq!(case["Opcode"], 99);
        println!("AVATAR_C99_NATIVE_CASE {}", names[index]);
        let now = case["BeforeTime"].as_u64().unwrap();
        assert!(now * 1000 >= clock.0.load(Ordering::SeqCst));
        clock.0.store(now * 1000, Ordering::SeqCst);
        clock.1.fetch_add(1000, Ordering::SeqCst);
        c99_phase("case-select");
        if case["Reselect"] == true {
            assert!(
                client
                    .exchange(7, &[])
                    .iter()
                    .any(|f| f[0] == 1 && op(f) == 7 && f[16] == 1)
            );
            c99_select(&mut client, id);
        }
        if case["Reconnect"] == true {
            client.send(3, &[0]);
            assert_eq!(client.frame()[..3], [1, 3, 0]);
            drop(client);
            std::thread::sleep(Duration::from_millis(1200));
            client = c99_connect(&auth, game_address, clock.0.load(Ordering::SeqCst));
            c99_select(&mut client, id);
        }
        c99_phase("case-before");
        let before = snapshot(&mut sql);
        c99_existing_zero_view(&before, &owner);
        c99_phase("case-source");
        let prior = c99_role(&before, id);
        let projection = c99_projection(&prior);
        for k in ["Bag", "BagLocks", "AvatarLocks", "Dyes", "Last"] {
            assert!(
                projection[k] == case["Before"][k],
                "same genuine source deterministic pre-state"
            );
        }
        println!("AVATAR_C99_NATIVE_CHECK before");
        if case["Fault"] == true {
            sql.query_drop("CREATE TRIGGER avatar_c99_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated avatar rollback'").unwrap();
        }
        c99_phase("case-exchange");
        let actual = client.exchange(99, &decode(&case["Body"]));
        println!(
            "AVATAR_C99_NATIVE_FRAME actual={} expected={}",
            actual.len(),
            case["Frames"].as_array().unwrap().len()
        );
        if case["Fault"] == true {
            sql.query_drop("DROP TRIGGER avatar_c99_fault").unwrap();
        }
        let after = snapshot(&mut sql);
        let changed = case["Success"] == true;
        c99_phase("case-physical");
        println!("AVATAR_C99_NATIVE_CHECK physical");
        c99_physical(&before, &after, id, changed);
        c99_phase("case-frames");
        println!("AVATAR_C99_NATIVE_CHECK frames");
        if changed {
            c99_phase("case-success");
            let saved = c99_role(&after, id);
            c99_success(&actual, case, &prior, &saved, now as i64);
            success += 1;
        } else {
            let expected = case["Frames"].as_array().unwrap();
            assert_eq!(actual.len(), 3);
            assert_eq!(expected.len(), 3);
            for (actual, expected) in actual.iter().zip(expected) {
                c99_frame_exact(actual, expected);
            }
        }
    }
    c99_phase("final");
    assert_eq!(success, 3);
    let final_role = c99_role(&snapshot(&mut sql), id);
    let final_projection = c99_projection(&final_role);
    for k in ["Bag", "BagLocks", "AvatarLocks", "Dyes", "Last"] {
        assert!(
            final_projection[k] == source["Final"][k],
            "actual final deterministic projection"
        );
    }
    drop(client);
    game.stop();
    println!(
        "NATIVE_ORDINARY_AVATAR_C99_PASS cases=14 success=3 rejected=11 actual-draw=1 controlled-held=1 windows=2"
    );
}
