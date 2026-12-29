//! Actual source and native original ordinary tool-15 C44 window only.
//! The source receipt is private synthetic holdings and actual response bodies,
//! not a server account, credential, production grant or a quality operation.
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_encoded_name::{
    NativeEncodedRoleName, VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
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
const TOOL: u32 = 15;
const NAMES: [&str; 8] = [
    "open",
    "repeat",
    "locked",
    "empty",
    "wrong-code",
    "zero-code",
    "sibling-empty",
    "reselect-open",
];
const PHASES: [&str; 12] = [
    "receipt", "database", "register", "create", "prior", "host", "auth", "select", "before",
    "exchange", "physical", "frames",
];
static PHASE: AtomicU8 = AtomicU8::new(0);
fn phase(name: &str) {
    let i = PHASES.iter().position(|p| *p == name).expect("fixed phase");
    PHASE.store(i as u8, Ordering::SeqCst);
}
fn install_diagnostic() {
    std::panic::set_hook(Box::new(|_| {
        let phase = PHASES[usize::from(PHASE.load(Ordering::SeqCst))];
        eprintln!("NATIVE_ORDINARY_QUALITY_WINDOW_FAIL phase={phase}");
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
    json!({"Bag":s["inventory"],"Locks":s["inventory_locks"],"Gold":s["gold"].as_i64().unwrap_or(0)})
}
fn zero_view(snapshot: &Value, owner: &str) {
    let g = globals(snapshot);
    let pool = &g["AccountFixedMaterials"][owner];
    assert!(
        pool["Version"] == 1
            && pool["Revision"] == 0
            && pool["Counts"]
                .as_array()
                .is_some_and(|v| v.len() == 12 && v.iter().all(|x| x.as_i64() == Some(0)))
            && g.get("AccountFixedMaterialBlocks").is_none_or(
                |v| v.is_null() || v.as_object().is_some_and(|m| !m.contains_key(owner))
            )
    );
}
fn choose(client: &mut Client, slot: u8, id: u16) {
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
}
fn generated(s: &str, prefix: &str, len: usize) -> bool {
    s.strip_prefix(prefix).is_some_and(|v| {
        v.len() == len
            && v.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}
fn body(slot: u16, instance: u32, code: u32) -> Vec<u8> {
    let mut req = slot.to_le_bytes().to_vec();
    req.extend(instance.to_le_bytes());
    req.extend(code.to_le_bytes());
    req
}
#[test]
#[ignore = "actual source and native ordinary held tool15 C44 nonconsuming window; isolated runner only"]
fn actual_source_ordinary_quality_window_tcp() {
    install_diagnostic();
    phase("receipt");
    let path = std::env::var("CSHARP_ORDINARY_QUALITY_WINDOW_JSON").unwrap();
    let source: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert!(
        source["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            && source["RustCommit"] == std::env::var("RUST_COMMIT").unwrap()
            && source["OrdinaryQualityWindow"] == true
            && source["ControlledPrior"] == true
            && source["Complete"] == true
    );
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 8);
    phase("database");
    let db = std::env::var("RUST_ORDINARY_QUALITY_WINDOW_DATABASE").unwrap();
    let db_password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("CN100_TEST_GAME_OWNER").unwrap();
    let other_owner = std::env::var("CN100_TEST_GAME_OTHER_OWNER").unwrap();
    let password = std::env::var("CN100_TEST_GAME_PASSWORD").unwrap();
    let other_password = std::env::var("CN100_TEST_GAME_OTHER_PASSWORD").unwrap();
    let mac = std::env::var("CN100_TEST_GAME_MAC").unwrap();
    assert!(
        db.strip_prefix("dnf100_quality_window_rust_")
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
        (&owner, "品级本人"),
        (&owner, "品级同户"),
        (&other_owner, "品级异户"),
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
    let primary = &source["Primary"];
    let sibling_prior = &source["Sibling"];
    for (prior, row) in [(primary, &roles[0]), (sibling_prior, &roles[1])] {
        assert!(
            prior["Level"] == 1
                && prior["Job"] == 0
                && row.state().unwrap()["grow_type"] == prior["Grow"]
        );
        assert!(
            row.state().unwrap()["gold"].as_i64().unwrap_or(0)
                == prior["Held"]["Gold"].as_i64().unwrap()
        );
    }
    // Normal previous starter bag must match source exactly. Only the two
    // fixed original held tool rows and their lock are introduced as the
    // isolated historical prior, not a grant to a real player.
    let prior = &primary["Held"];
    let mut row = roles[0].clone();
    let mut state = row.state().unwrap();
    let old_bag = state["inventory"].as_array().unwrap();
    let source_bag = prior["Bag"].as_array().unwrap();
    let kept = source_bag
        .iter()
        .filter(|r| r[0] != 65 && r[0] != 66)
        .cloned()
        .collect::<Vec<_>>();
    assert!(
        old_bag == &kept
            && old_bag
                .iter()
                .all(|r| r[0] != 65 && r[0] != 66 && r[0] != 67)
    );
    assert!(
        source_bag
            .iter()
            .filter(|r| r[0] == 65)
            .eq([&json!([65, 15, 2])])
            && source_bag
                .iter()
                .filter(|r| r[0] == 66)
                .eq([&json!([66, 15, 1])])
    );
    let mut locks = prior["Locks"].as_object().unwrap().clone();
    assert_eq!(locks.remove("66"), Some(json!(true)));
    assert!(
        state["inventory_locks"]
            .as_object()
            .is_some_and(|m| m == &locks)
            || (state["inventory_locks"].is_null() && locks.is_empty())
    );
    state["inventory"] = prior["Bag"].clone();
    state["inventory_locks"] = prior["Locks"].clone();
    row.state_json = state.to_string();
    let before = store.account_snapshot(&owner).unwrap();
    let raw = physical(&mut sql);
    assert!(
        before.characters.iter().any(|r| r == &roles[0])
            && role(&raw, first) == roles[0]
            && projection(&roles[1]) == sibling_prior["Held"]
    );
    let saved = store
        .save_native_character_no_cera_delta_stage(&before, &row)
        .unwrap();
    let after = physical(&mut sql);
    assert!(
        saved.snapshot.revision == before.revision + 1
            && role(&after, first) == row
            && projection(&row) == *prior
            && raw["Accounts"] == after["Accounts"]
            && raw["Documents"] == after["Documents"]
            && others(&raw, first) == others(&after, first)
    );
    let mut expected = globals(&raw);
    let wallet = expected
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
    for r in &roles {
        wallet
            .entry(r.account_id.clone())
            .or_insert_with(|| json!(0));
    }
    assert!(
        globals(&after) == expected,
        "only normal prior zero wallet reconciliation"
    );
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
    choose(&mut client, 0, first);
    let mut id = first;
    let mut preserved = None;
    let mut successes = 0;
    let slots = [65, 65, 66, 67, 65, 65, 65, 65];
    let codes = [TOOL, TOOL, TOOL, TOOL, 16, 0, TOOL, TOOL];
    for (index, case) in cases.iter().enumerate() {
        let success = matches!(index, 0 | 1 | 7);
        assert!(case["Name"] == NAMES[index] && case["Success"] == success);
        let request = decode(&case["Body"]);
        assert_eq!(request, body(slots[index], 42 + index as u32, codes[index]));
        if index == 6 {
            phase("select");
            preserved = Some(role(&physical(&mut sql), first).state_json);
            assert!(
                client
                    .exchange(7, &[])
                    .iter()
                    .any(|f| f[0] == 1 && op(f) == 7 && f[16] == 1)
            );
            choose(&mut client, 1, sibling);
            id = sibling;
        }
        if index == 7 {
            phase("select");
            assert!(
                client
                    .exchange(7, &[])
                    .iter()
                    .any(|f| f[0] == 1 && op(f) == 7 && f[16] == 1)
            );
            choose(&mut client, 0, first);
            id = first;
            assert_eq!(
                role(&physical(&mut sql), first).state_json,
                preserved.take().unwrap()
            );
        }
        assert!(case["Slot"] == if id == first { 0 } else { 1 });
        phase("before");
        let before = physical(&mut sql);
        zero_view(&before, &owner);
        assert!(
            projection(&role(&before, id)) == case["Before"] && case["Before"] == case["After"]
        );
        phase("exchange");
        let frames = client.exchange(44, &request);
        phase("physical");
        let after = physical(&mut sql);
        assert!(
            after == before,
            "every actual source-defined window/denial is zero physical writes"
        );
        assert!(projection(&role(&after, id)) == case["After"]);
        phase("frames");
        let expected = case["Frames"].as_array().unwrap();
        assert_eq!(frames.len(), if success { 2 } else { 1 });
        assert_eq!(frames.len(), expected.len());
        for (actual, want) in frames.iter().zip(expected) {
            assert!(
                actual[15] == 0
                    && actual[0] == want["Class"].as_u64().unwrap() as u8
                    && op(actual) == want["Opcode"].as_u64().unwrap() as u16
                    && actual[16..] == decode(&want["Body"])
            );
        }
        if success {
            assert!(
                id == first
                    && frames[0].len() == 28
                    && frames[0][16] == 1
                    && frames[1][16] == 0
                    && frames[1][16 + 5..16 + 9] == TOOL.to_le_bytes()
                    && frames[1][16 + 9..16 + 13] == 2u32.to_le_bytes()
            );
            successes += 1;
        } else {
            assert!(frames[0].len() == 28 && frames[0][16] == 0 && frames[0][17] == 20);
        }
    }
    assert_eq!(successes, 3);
    drop(client);
    host.stop();
    println!(
        "NATIVE_ORDINARY_QUALITY_WINDOW_PASS tool=15 cases=8 success=3 rejected=5 consumed=0 writes=0 reselect=1 controlled_prior=1"
    );
}
