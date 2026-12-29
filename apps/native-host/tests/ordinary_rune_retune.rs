//! Actual original C1818 with ordinary isolated source-controlled prior
//! holdings. No live identities, item acquisition, or source-selected draws.
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::{
    native_encoded_name::{
        NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
    },
    native_level_progression::experience_for_level,
};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::{HostClock, SystemHostClock},
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, prelude::Queryable};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
    time::Duration,
};
const STONE: u32 = 100400002;
const SECOND_STONE: u32 = 100400003;
const TOOL: i64 = 10317421;
const NAMES: [&str; 12] = [
    "malformed",
    "stale-stone",
    "missing-slot",
    "wrong-career",
    "missing-tool",
    "locked-tool",
    "rollback",
    "first",
    "cooldown",
    "second",
    "empty-tool",
    "low-level",
];
const PHASES: [&str; 13] = [
    "receipt", "database", "register", "create", "prior", "host", "auth", "select", "before",
    "exchange", "physical", "frames", "reselect",
];
static PHASE: AtomicU8 = AtomicU8::new(0);
fn phase(name: &str) {
    let index = PHASES.iter().position(|p| *p == name).expect("fixed phase");
    PHASE.store(index as u8, Ordering::SeqCst);
}
fn install_diagnostic() {
    std::panic::set_hook(Box::new(|_| {
        let value = PHASES[usize::from(PHASE.load(Ordering::SeqCst))];
        eprintln!("NATIVE_ORDINARY_RUNE_RETUNE_FAIL phase={value}");
    }));
}
fn decode(v: &Value) -> Vec<u8> {
    STANDARD.decode(v.as_str().unwrap()).unwrap()
}

struct Client {
    stream: TcpStream,
    outbound: u16,
    inbound: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0; 16];
        self.stream.read_exact(&mut head).unwrap();
        let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut frame[16..]).unwrap();
        if frame[15] == 1 {
            assert_eq!(&frame[7..16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
        } else {
            assert_eq!(
                u16::from_le_bytes(frame[11..13].try_into().unwrap()),
                self.inbound
            );
            self.inbound = self.inbound.wrapping_add(1);
            assert_eq!(
                u32::from_le_bytes(frame[7..11].try_into().unwrap()),
                dof100_wire::checksum(&frame[11..])
            );
        }
        frame
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let mut packet = vec![1];
        packet.extend(opcode.to_le_bytes());
        packet.extend((13u32 + body.len() as u32).to_le_bytes());
        packet.extend([0; 4]);
        packet.extend(self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        packet.extend_from_slice(body);
        let checksum = dof100_wire::checksum(&packet[11..]);
        packet[7..11].copy_from_slice(&checksum.to_le_bytes());
        self.stream.write_all(&packet).unwrap();
    }
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        // Real native dispatcher barrier. The previous request and its
        // common post-dispatch have run before C637 can be accepted.
        self.send(637, &[]);
        self.until_barrier()
    }
    fn until_barrier(&mut self) -> Vec<Vec<u8>> {
        let mut frames = Vec::new();
        for _ in 0..512 {
            let frame = self.frame();
            if frame[0] == 1 && op(&frame) == 637 {
                return frames;
            }
            frames.push(frame);
        }
        panic!("native C637 barrier missing");
    }
}
fn op(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}

fn connect(
    address: SocketAddr,
    auth: &AuthService<NativeMysqlStore>,
    account: &str,
    password: &str,
    mac: &str,
    now: u64,
) -> Client {
    let body =
        serde_json::to_vec(&json!({"account":account,"password":password,"mac":mac})).unwrap();
    assert_eq!(auth.login(&body, now).unwrap().status, 200);
    let stream = TcpStream::connect(address).unwrap();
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
    mid.extend_from_slice(&0u32.to_le_bytes());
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

fn physical(sql: &mut Conn) -> Value {
    let accounts: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_accounts ORDER BY ordinal_value,account_id")
        .unwrap();
    let roles: Vec<String> = sql
        .query("SELECT snapshot_json FROM cn100_characters ORDER BY ordinal_value,character_id")
        .unwrap();
    let documents: Vec<(String, i64, String)> = sql
        .query("SELECT document_key,revision,payload FROM cn100_documents ORDER BY document_key")
        .unwrap();
    let (revision, globals): (i64, String) = sql
        .query_first("SELECT revision,globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    json!({"Accounts":accounts,"Characters":roles,"Globals":globals,"Documents":documents,"Revision":revision})
}
fn chars(p: &Value) -> Vec<CharacterRecord> {
    p["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| serde_json::from_str(v.as_str().unwrap()).unwrap())
        .collect()
}
fn role(p: &Value, id: u16) -> CharacterRecord {
    let mut matching = chars(p).into_iter().filter(|r| r.id == id);
    let row = matching.next().unwrap();
    assert!(matching.next().is_none());
    row
}
fn others(p: &Value, id: u16) -> Vec<&Value> {
    p["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| {
            serde_json::from_str::<CharacterRecord>(v.as_str().unwrap())
                .unwrap()
                .id
                != id
        })
        .collect()
}
fn globals(p: &Value) -> Value {
    serde_json::from_str(p["Globals"].as_str().unwrap()).unwrap()
}
fn projection(row: &CharacterRecord) -> Value {
    let s = row.state().unwrap();
    json!({"Bag":s["inventory"],"Stones":s["talisman_inventory"],"Locks":s["inventory_locks"],"Worn":s["worn_talisman"],"Gold":s["gold"].as_i64().unwrap_or(0)})
}
fn colors(projection: &Value, stone: u32) -> Vec<u8> {
    let rows = projection["Stones"].as_array().unwrap();
    let target = rows.iter().find(|r| r["Slot"] == 0).unwrap();
    assert!(target["Item"] == stone && rows.iter().filter(|r| r["Slot"] == 0).count() == 1);
    let colors = decode(&target["Sockets"]);
    assert!(
        colors.len() == 3
            && colors.iter().all(|v| (1..=5).contains(v))
            && colors[0] != colors[1]
            && colors[0] != colors[2]
            && colors[1] != colors[2]
    );
    colors
}
fn without_target_colors(mut p: Value, stone: u32) -> Value {
    colors(&p, stone);
    let target = p["Stones"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["Slot"] == 0)
        .unwrap();
    target["Sockets"] = Value::Null;
    p
}
fn same_source_projection(actual: &Value, source: &Value, stone: u32) {
    assert!(
        without_target_colors(actual.clone(), stone)
            == without_target_colors(source.clone(), stone)
    );
}
fn same_physical(a: &Value, b: &Value, id: u16, success: bool, stone: u32) {
    if !success {
        assert!(
            a == b,
            "failed actual C1818 must preserve all physical rows"
        );
        return;
    }
    assert_eq!(
        b["Revision"].as_i64().unwrap(),
        a["Revision"].as_i64().unwrap() + 1
    );
    for key in ["Accounts", "Globals", "Documents"] {
        assert!(a[key] == b[key], "unrelated original physical state");
    }
    assert!(others(a, id) == others(b, id));
    let old = role(a, id);
    let saved = role(b, id);
    let mut before = old.state().unwrap();
    let mut after = saved.state().unwrap();
    let mut expected = before["inventory"].as_array().unwrap().clone();
    let target = expected.iter_mut().find(|r| r[0] == 65).unwrap();
    let count = target[2].as_i64().unwrap();
    assert!(target[1] == TOOL && count > 0 && count <= 2);
    target[2] = json!(count - 1);
    if count == 1 {
        expected.retain(|r| r[0] != 65);
    }
    assert!(after["inventory"] == json!(expected));
    let mut stones = before["talisman_inventory"].clone();
    let actual = projection(&saved);
    let new_colors = colors(&actual, stone);
    let target = stones
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|r| r["Slot"] == 0)
        .unwrap();
    target["Sockets"] = json!(STANDARD.encode(new_colors));
    assert!(after["talisman_inventory"] == stones);
    for key in ["inventory", "talisman_inventory"] {
        before.as_object_mut().unwrap().remove(key);
        after.as_object_mut().unwrap().remove(key);
    }
    assert!(before == after, "actual other role state unchanged");
    let mut source = saved;
    source.state_json = old.state_json.clone();
    assert!(source == old, "same physical original character fields");
}
fn zero_view(snapshot: &Value, owner: &str) {
    let globals = globals(snapshot);
    let pool = &globals["AccountFixedMaterials"][owner];
    assert!(
        pool["Version"] == 1
            && pool["Revision"] == 0
            && pool["Counts"]
                .as_array()
                .is_some_and(|v| v.len() == 12 && v.iter().all(|x| x.as_i64() == Some(0)))
            && globals.get("AccountFixedMaterialBlocks").is_none_or(
                |v| v.is_null() || v.as_object().is_some_and(|m| !m.contains_key(owner))
            )
    );
}
fn choose(client: &mut Client, slot: u8, id: u16, sql: &mut Conn) {
    let frames = client.exchange(4, &[slot, 0]);
    let ack = frames
        .iter()
        .filter(|f| f[0] == 1 && op(f) == 4)
        .collect::<Vec<_>>();
    assert!(
        ack.len() == 1
            && ack[0].len() >= 27
            && ack[0][16] == 1
            && u16::from_le_bytes(ack[0][25..27].try_into().unwrap()) == id
    );
    let row = role(&physical(sql), id);
    let list = dof100_native_host::medal_rune::talisman_inventory(&row).unwrap();
    let matching = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 13 && f.get(16) == Some(&46))
        .collect::<Vec<_>>();
    assert!(matching.len() == 1 && matching[0][16..] == list);
}
fn exact_frames(frames: &[Vec<u8>], case: &Value, current: &Value, stone: u32) {
    let source = case["Frames"].as_array().unwrap();
    assert_eq!(frames.len(), source.len());
    assert_eq!(frames.len(), 3);
    let success = case["Success"] == true;
    for (index, (native, original)) in frames.iter().zip(source).enumerate() {
        assert!(
            native[0] == original["Class"].as_u64().unwrap() as u8
                && op(native) == original["Opcode"].as_u64().unwrap() as u16
                && native[15] == 0
        );
        let orig = decode(&original["Body"]);
        let real = &native[16..];
        if success && index == 0 {
            // Actual list-46 has exactly the three known source rows; only the
            // target stone's independently drawn three color bytes may differ.
            assert!(
                orig.len() == 3 + 3 * 153
                    && real.len() == orig.len()
                    && orig[..3] == [46, 3, 0]
                    && real[..3] == orig[..3]
            );
            let got = real.to_vec();
            let mut expected = orig;
            assert!(
                got[3..5] == [0, 0]
                    && expected[3..5] == [0, 0]
                    && got[5..9] == stone.to_le_bytes()
                    && expected[5..9] == stone.to_le_bytes()
            );
            let at = 3 + 114;
            assert!(
                got[at..at + 3] == colors(current, stone)
                    && expected[at..at + 3] == colors(&case["After"], stone)
            );
            expected[at..at + 3].copy_from_slice(&got[at..at + 3]);
            assert!(got == expected, "every other actual source body byte");
        } else {
            assert!(real == orig, "exact actual original nonrandom body");
        }
    }
}
fn generated(s: &str, prefix: &str, len: usize) -> bool {
    s.strip_prefix(prefix).is_some_and(|v| {
        v.len() == len
            && v.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}
#[test]
#[ignore = "actual original isolated C1818 same legitimate controlled prior; focused source/native only"]
fn actual_source_ordinary_rune_retune_tcp() {
    run_retune(false);
}

#[test]
#[ignore = "actual original isolated C1818 second fixed legitimate held stone; focused source/native only"]
fn actual_source_ordinary_rune_retune_second_tcp() {
    run_retune(true);
}

fn run_retune(second: bool) {
    let (stone, other_stone) = if second {
        (SECOND_STONE, STONE)
    } else {
        (STONE, SECOND_STONE)
    };
    install_diagnostic();
    phase("receipt");
    let path = std::env::var("CSHARP_ORDINARY_RUNE_RETUNE_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert!(
        source["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && source["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
            && source["OrdinaryRuneRetune"] == true
            && source["ControlledPrior"] == true
            && source["Complete"] == true
            && if second {
                source["Target"] == SECOND_STONE
            } else {
                source.get("Target").is_none()
            }
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 12);
    phase("database");
    let db = std::env::var("RUST_ORDINARY_RUNE_RETUNE_DATABASE").unwrap();
    let db_password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let other_owner = std::env::var("CN100_TEST_GAME_OTHER_OWNER").unwrap();
    let password = std::env::var("CN100_TEST_GAME_PASSWORD").unwrap();
    let other_password = std::env::var("CN100_TEST_GAME_OTHER_PASSWORD").unwrap();
    let mac = std::env::var("CN100_TEST_GAME_MAC").unwrap();
    assert!(
        db.strip_prefix("dnf100_rune_retune_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
            && generated(&db_password, "", 48)
            && generated(&owner, "fixture_", 12)
            && generated(&other_owner, "fixture_", 12)
            && owner != other_owner
            && generated(&password, "", 48)
            && generated(&other_password, "", 48)
            && generated(&mac, "", 12)
    );
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                "cn100_audit",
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
            .user(Some("cn100_audit"))
            .pass(Some(&db_password)),
    )
    .unwrap();
    assert!(chars(&physical(&mut sql)).is_empty());
    phase("register");
    let seconds = (SystemHostClock.unix_millis().unwrap() / 1000) as i64;
    let registration = AuthService::new(store.clone(), Arc::new(PendingLogins::default()));
    for (account, pw) in [(&owner, &password), (&other_owner, &other_password)] {
        assert_eq!(
            registration
                .register(
                    &serde_json::to_vec(&json!({"account":account,"password":pw})).unwrap(),
                    seconds
                )
                .unwrap()
                .status,
            200
        );
    }
    phase("create");
    let codec = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).unwrap();
    let mut roles = Vec::new();
    for (account, name) in [
        (&owner, "重调原石"),
        (&owner, "重调低级"),
        (&other_owner, "独立观察"),
    ] {
        let name = NativeEncodedRoleName::from_decoded(codec, name).unwrap();
        let row = store
            .create_character(account, &name, 0, 0, 50, seconds)
            .unwrap()
            .unwrap();
        assert!(row.job == 0 && row.level == 1);
        roles.push(row);
    }
    let first = roles[0].id;
    let sibling = roles[1].id;
    assert!(
        roles[0].account_id == owner
            && roles[0].slot == 0
            && roles[1].account_id == owner
            && roles[1].slot == 1
            && roles[2].account_id == other_owner
    );
    phase("prior");
    // Explicit test-only retained source-controlled initial state on already
    // normally created isolated roles; no actual acquisition or natural level claim.
    for (index, level) in [100u8, 90u8].into_iter().enumerate() {
        let label = ["Primary", "Sibling"][index];
        let prior = &source[label];
        assert!(
            prior["Level"] == level
                && prior["Job"] == 0
                && prior["StoredLevel"] == level
                && prior["Exp"].as_u64() == Some(experience_for_level(level).unwrap())
                && prior["Grow"] == 1
                && prior["Tutorial"] == true
        );
        let before = store.account_snapshot(&owner).unwrap();
        let raw_before = physical(&mut sql);
        let mut row = role(&raw_before, roles[index].id);
        let old = row.clone();
        assert!(
            row.account_id == owner
                && row.job == 0
                && row.level == 1
                && before.characters.iter().any(|r| r == &old)
        );
        let mut state = row.state().unwrap();
        let held = &prior["Held"];
        assert!(state["gold"].as_i64().unwrap_or(0) == held["Gold"].as_i64().unwrap());
        assert!(
            held["Bag"]
                == if index == 0 {
                    json!([[65, TOOL, 2], [66, TOOL, 1]])
                } else {
                    json!([[65, TOOL, 1]])
                }
        );
        assert!(if index == 0 {
            held["Locks"] == json!({"66":true})
        } else {
            held["Locks"].is_null() || held["Locks"] == json!({})
        });
        assert!(held["Worn"] == json!([]));
        assert_eq!(colors(held, stone), [1, 2, 3]);
        let expected = if index == 0 {
            json!([
                {"Slot":0,"Item":stone,"Sockets":STANDARD.encode([1,2,3])},
                {"Slot":1,"Item":other_stone,"Sockets":STANDARD.encode([3,4,5])},
                {"Slot":2,"Item":100400107,"Sockets":STANDARD.encode([2,3,4])}
            ])
        } else {
            json!([{"Slot":0,"Item":stone,"Sockets":STANDARD.encode([1,2,3])}])
        };
        assert!(held["Stones"] == expected);
        row.level = level;
        state["level"] = prior["StoredLevel"].clone();
        state["exp"] = prior["Exp"].clone();
        state["grow_type"] = prior["Grow"].clone();
        state["tutorial_finished"] = prior["Tutorial"].clone();
        for (key, value) in [
            ("inventory", "Bag"),
            ("talisman_inventory", "Stones"),
            ("inventory_locks", "Locks"),
            ("worn_talisman", "Worn"),
        ] {
            state[key] = held[value].clone();
        }
        row.state_json = state.to_string();
        let saved = store
            .save_native_character_no_cera_delta_stage(&before, &row)
            .unwrap();
        let after = physical(&mut sql);
        assert!(
            saved.snapshot.revision == before.revision + 1
                && role(&after, row.id) == row
                && raw_before["Accounts"] == after["Accounts"]
                && raw_before["Documents"] == after["Documents"]
                && others(&raw_before, row.id) == others(&after, row.id)
        );
        assert!(projection(&row) == *held);
        // Prior fixture writer follows the existing legitimate missing-zero wallet
        // reconciliation. No account money or other global value is created.
        let mut wanted = globals(&raw_before);
        let wallet = wanted
            .as_object_mut()
            .unwrap()
            .entry("AccountCera")
            .or_insert_with(|| json!({}))
            .as_object_mut()
            .unwrap();
        assert!(
            wallet
                .iter()
                .all(|(name, v)| (name == &owner || name == &other_owner) && v.as_i64() == Some(0))
        );
        for current in &roles {
            wallet
                .entry(current.account_id.clone())
                .or_insert_with(|| json!(0));
        }
        assert!(globals(&after) == wanted);
    }
    phase("host");
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let host = NativeGameServer::start(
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
    phase("auth");
    let mut client = connect(
        address,
        &auth,
        &owner,
        &password,
        &mac,
        SystemHostClock.unix_millis().unwrap(),
    );
    phase("select");
    choose(&mut client, 0, first, &mut sql);
    let mut id = first;
    let mut successes = 0;
    let mut persisted = None;
    for (index, case) in cases.iter().enumerate() {
        let name = NAMES[index];
        assert!(
            case["Name"] == name
                && case["Success"] == matches!(index, 7 | 9)
                && case["Fault"] == (index == 6)
        );
        if matches!(index, 9 | 10) {
            std::thread::sleep(Duration::from_millis(1100));
        }
        if index == 11 {
            phase("select");
            persisted = Some(role(&physical(&mut sql), first).state_json);
            assert!(
                client
                    .exchange(7, &[])
                    .iter()
                    .any(|f| f[0] == 1 && op(f) == 7 && f[16] == 1)
            );
            choose(&mut client, 1, sibling, &mut sql);
            id = sibling;
        }
        assert!(case["Slot"] == if id == first { 0 } else { 1 });
        phase("before");
        let before = physical(&mut sql);
        zero_view(&before, &owner);
        same_source_projection(&projection(&role(&before, id)), &case["Before"], stone);
        if index == 6 {
            sql.query_drop("CREATE TRIGGER retune_rust_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated retune failure'").unwrap();
        }
        phase("exchange");
        let frames = client.exchange(1818, &decode(&case["Body"]));
        if index == 6 {
            sql.query_drop("DROP TRIGGER retune_rust_fault").unwrap();
        }
        phase("physical");
        let after = physical(&mut sql);
        let succeeded = case["Success"] == true;
        same_physical(&before, &after, id, succeeded, stone);
        let actual = projection(&role(&after, id));
        same_source_projection(&actual, &case["After"], stone);
        phase("frames");
        exact_frames(&frames, case, &actual, stone);
        successes += usize::from(succeeded);
    }
    phase("reselect");
    assert!(
        client
            .exchange(7, &[])
            .iter()
            .any(|f| f[0] == 1 && op(f) == 7 && f[16] == 1)
    );
    choose(&mut client, 0, first, &mut sql);
    assert_eq!(
        role(&physical(&mut sql), first).state_json,
        persisted.unwrap()
    );
    assert_eq!(successes, 2);
    drop(client);
    host.stop();
    if second {
        println!(
            "NATIVE_ORDINARY_RUNE_RETUNE_SECOND_PASS template=100400003 cases=12 success=2 rejected=10 consumed=2 rollback=1 cooldown=1 reselect=1 controlled_prior=1 actual_draws=2"
        );
    } else {
        println!(
            "NATIVE_ORDINARY_RUNE_RETUNE_PASS cases=12 success=2 rejected=10 consumed=2 rollback=1 cooldown=1 reselect=1 controlled_prior=1 actual_draws=2"
        );
    }
}
