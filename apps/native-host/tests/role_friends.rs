use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    role_friends::{self, EditPlan},
    store::{
        AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlConfig, NativeMysqlStore,
    },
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

fn row(id: u16, account: &str, name: &str, state: Value) -> CharacterRecord {
    CharacterRecord {
        id,
        account_id: account.into(),
        slot: 0,
        name: name.into(),
        level: 20,
        job: 0,
        state_json: state.to_string(),
        favorite_slot: 0,
        other: BTreeMap::new(),
    }
}
#[test]
fn role_owned_ids_prune_stale_only_on_real_edits_and_reject_bad_limits() {
    let owner = row(
        1,
        "a",
        "Owner",
        json!({"role_friends":[99999],"opaque":"keep"}),
    );
    let beta = row(2, "b", "Beta", json!({}));
    let alpha = row(3, "c", "Alpha", json!({}));
    let all = vec![owner.clone(), beta.clone(), alpha.clone()];
    let snapshot = NativeAccountSnapshot {
        revision: 1,
        globals: json!({}),
        account: AccountRecord {
            id: "a".into(),
            created: 0,
            password_hash: None,
            other: BTreeMap::new(),
        },
        characters: vec![owner.clone()],
    };
    assert_eq!(
        role_friends::plan(&snapshot, &owner, &all, "Beta", false).unwrap(),
        EditPlan::Unchanged
    );
    let EditPlan::Save(next) = role_friends::plan(&snapshot, &owner, &all, "Beta", true).unwrap()
    else {
        panic!("expected save");
    };
    assert_eq!(role_friends::ids(&next).unwrap(), vec![2]);
    assert_eq!(next.state().unwrap()["opaque"], "keep");
    assert_eq!(role_friends::ids(&owner).unwrap(), vec![99999]);
    assert_eq!(
        role_friends::plan(&snapshot, &beta, &all, "Alpha", true).unwrap(),
        EditPlan::Reject
    );
    let bad = row(4, "x", "Bad", json!({"role_friends":[1,1]}));
    assert!(role_friends::ids(&bad).is_err());
    let mut huge = Vec::new();
    for id in 2..=102 {
        huge.push(row(id, "b", &format!("Target{id}"), json!({})));
    }
    let full = row(
        1,
        "a",
        "Owner",
        json!({"role_friends":(2..=101).collect::<Vec<_>>()}),
    );
    let mut snap = snapshot.clone();
    snap.characters = vec![full.clone()];
    huge.push(full.clone());
    assert_eq!(
        role_friends::plan(&snap, &full, &huge, "Target102", true).unwrap(),
        EditPlan::Reject
    );
    let ordered = row(1, "a", "Owner", json!({"role_friends":[2,3]}));
    let mut roster = all.clone();
    roster[0] = ordered.clone();
    let body = role_friends::list_body(&ordered, &roster, 99, |friend| {
        if friend.id == 2 { Some((99, 14)) } else { None }
    })
    .unwrap();
    assert_eq!(&body[..8], &[0, 0, 0, 0, 2, 0, 0, 0]);
    assert_eq!(&body[8..15], &[99, 0, 0, 5, 0, 0, 0]);
    assert_eq!(&body[15..20], b"Alpha");
}
struct Clock(AtomicU64);
impl HostClock for Clock {
    fn unix_millis(&self) -> io::Result<u64> {
        Ok(self.0.load(Ordering::SeqCst))
    }
}
fn op(frame: &[u8]) -> u16 {
    u16::from_le_bytes(frame[1..3].try_into().unwrap())
}
struct Client {
    stream: TcpStream,
    outbound: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        let mut head = [0u8; 16];
        self.stream.read_exact(&mut head).unwrap();
        let len = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&len));
        let mut f = vec![0; len];
        f[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut f[16..]).unwrap();
        if f[15] == 0 {
            assert_eq!(dof100_wire::checksum(&f[11..]).to_le_bytes(), f[7..11]);
        }
        f
    }
    fn send(&mut self, opcode: u16, body: &[u8]) {
        let mut frame = vec![1];
        frame.extend(opcode.to_le_bytes());
        frame.extend((13u32 + body.len() as u32).to_le_bytes());
        frame.extend([0; 4]);
        frame.extend(self.outbound.to_le_bytes());
        self.outbound = self.outbound.wrapping_add(1);
        frame.extend(body);
        let sum = dof100_wire::checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&sum.to_le_bytes());
        self.stream.write_all(&frame).unwrap();
    }
    fn probe(&mut self) -> Vec<Vec<u8>> {
        self.send(637, &[]);
        let mut out = Vec::new();
        for _ in 0..512 {
            let f = self.frame();
            if f[0] == 1 && op(&f) == 637 {
                return out;
            }
            out.push(f);
        }
        panic!("native dispatcher barrier not reached")
    }
    fn exchange(&mut self, opcode: u16, body: &[u8]) -> Vec<Vec<u8>> {
        self.send(opcode, body);
        self.probe()
    }
    fn select_town(&mut self, slot: u16) -> Vec<Vec<u8>> {
        let _ = self.exchange(8, &[]);
        let frames = self.exchange(4, &slot.to_le_bytes());
        let reply = frames.iter().find(|f| f[0] == 1 && op(f) == 4);
        assert!(
            reply.is_some_and(|f| f[16] == 1),
            "selection slot {slot}, reply {:?}",
            reply.map(|f| &f[16..])
        );
        let _ = self.exchange(1715, &[0; 16]);
        let mut area = [0; 20];
        area[..4].copy_from_slice(&38u32.to_le_bytes());
        area[4] = 0;
        area[5..7].copy_from_slice(&622u16.to_le_bytes());
        area[7..9].copy_from_slice(&196u16.to_le_bytes());
        area[9] = 5;
        let _ = self.exchange(36, &area);
        frames
    }
}
fn open(
    auth: &AuthService<NativeMysqlStore>,
    address: SocketAddr,
    account: &str,
    mac: &str,
    now: u64,
) -> (Client, Vec<Vec<u8>>) {
    let login =
        serde_json::to_vec(&json!({"account":account,"password":"social-test-only","mac":mac}))
            .unwrap();
    assert_eq!(auth.login(&login, now).unwrap().status, 200);
    let stream = TcpStream::connect(address).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    let mut c = Client {
        stream,
        outbound: 0,
    };
    assert_eq!(&c.frame()[..3], &[1, 1, 0]);
    c.send(585, &[vec![0; 8], mac.as_bytes().to_vec()].concat());
    let _ = c.exchange(8, &[]);
    let selected = c.select_town(0);
    (c, selected)
}
fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}
fn lists(frames: &[Vec<u8>]) -> Vec<&Vec<u8>> {
    frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 273)
        .collect()
}
fn fixture_role(snapshot: &Value, id: u16) -> CharacterRecord {
    snapshot["Characters"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| serde_json::from_str::<CharacterRecord>(v.as_str().unwrap()).unwrap())
        .find(|r| r.id == id)
        .unwrap()
}
fn run_case(client: &mut Client, store: &NativeMysqlStore, sql: &mut Conn, case: &Value) {
    let before = store.world_revision().unwrap();
    if case["Fault"].as_bool().unwrap() {
        sql.query_drop("CREATE TRIGGER role_friend_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated friend save failure'").unwrap();
    }
    let opcode = case["Opcode"].as_u64().unwrap() as u16;
    let frames = client.exchange(opcode, &decode(&case["Request"]));
    if case["Fault"].as_bool().unwrap() {
        sql.query_drop("DROP TRIGGER role_friend_fault").unwrap();
    }
    let ack = frames
        .iter()
        .find(|f| f[0] == 1 && op(f) == opcode)
        .unwrap();
    assert_eq!(&ack[16..], decode(&case["Ack"]), "{}", case["Label"]);
    let views = lists(&frames);
    if case["Success"].as_bool().unwrap() {
        assert_eq!(views.len(), 1, "{}", case["Label"]);
        assert_eq!(
            &views[0][16..],
            decode(&case["ListOffline"]),
            "{}",
            case["Label"]
        );
    } else {
        assert!(
            views.is_empty(),
            "rejected edit published unexpected friend state"
        );
    }
    let role_id = case["RoleId"].as_u64().unwrap() as u16;
    let actual = store
        .characters("privacy_owner")
        .unwrap()
        .into_iter()
        .find(|r| r.id == role_id)
        .unwrap();
    let expected = fixture_role(&case["After"], role_id);
    assert_eq!(
        actual.state().unwrap()["role_friends"],
        expected.state().unwrap()["role_friends"],
        "{}",
        case["Label"]
    );
    assert_eq!(
        store.world_revision().unwrap() - before,
        case["After"]["Revision"].as_i64().unwrap() - case["Before"]["Revision"].as_i64().unwrap(),
        "{}",
        case["Label"]
    );
}
fn presence_view(owner: &mut Client, expect: &Value) {
    let frames = owner.probe();
    let views = lists(&frames);
    assert!(!views.is_empty(), "expected friend presence refresh");
    assert_eq!(&views.last().unwrap()[16..], decode(expect));
}
#[test]
#[ignore = "pinned C# friend list and isolated native TCP/MySQL; GitHub Actions only"]
fn source_role_friends_and_live_presence_transitions() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ROLE_FRIEND_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let database = std::env::var("RUST_FRIEND_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_friends_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        "cn100_audit",
        password.clone(),
    )
    .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33360)
            .prefer_socket(false)
            .db_name(Some(database))
            .user(Some("cn100_audit"))
            .pass(Some(password)),
    )
    .unwrap();
    let initial = &source["Initial"];
    for (ordinal, raw) in initial["Accounts"].as_array().unwrap().iter().enumerate() {
        let account: AccountRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)",
            params!{"id"=>account.id,"ordinal"=>ordinal,"json"=>raw.as_str().unwrap()}).unwrap();
    }
    for (ordinal, raw) in initial["Characters"].as_array().unwrap().iter().enumerate() {
        let row: CharacterRecord = serde_json::from_str(raw.as_str().unwrap()).unwrap();
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",
            params!{"id"=>row.id,"owner"=>row.account_id,"slot"=>row.slot,"name"=>row.name,"ordinal"=>ordinal,"json"=>raw.as_str().unwrap()}).unwrap();
    }
    sql.exec_drop("UPDATE cn100_world SET revision=:rev,globals_json=:globals WHERE singleton=1",
        params!{"rev"=>initial["Revision"].as_i64().unwrap(),"globals"=>initial["Globals"].as_str().unwrap()}).unwrap();
    let now = source["Now"].as_u64().unwrap() * 1000;
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let _server = NativeGameServer::start_with_clock(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
        clock,
    )
    .unwrap();
    let (mut owner, selected) = open(&auth, address, "privacy_owner", "aabbccddee10", now);
    assert_eq!(&lists(&selected).last().unwrap()[16..], &[0; 8]);
    let cases = source["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 14);
    let owner_cases = cases.iter().filter(|c| c["Slot"] == 0).collect::<Vec<_>>();
    for case in &owner_cases {
        run_case(&mut owner, &store, &mut sql, case);
    }
    let last = owner_cases.last().unwrap();
    let (mut peer, _) = open(&auth, address, "privacy_peer", "aabbccddee11", now);
    presence_view(&mut owner, &last["ListPeerOnline"]);
    let _ = peer.exchange(7, &[]);
    presence_view(&mut owner, &last["ListOffline"]);
    let _ = peer.select_town(1);
    assert!(lists(&owner.probe()).is_empty());
    let _ = peer.exchange(7, &[]);
    assert!(lists(&owner.probe()).is_empty());
    let _ = peer.select_town(0);
    presence_view(&mut owner, &last["ListPeerOnline"]);
    drop(peer);
    let mut offline = false;
    for _ in 0..100 {
        let frames = owner.probe();
        if let Some(view) = lists(&frames).last() {
            assert_eq!(&view[16..], decode(&last["ListOffline"]));
            offline = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(offline, "disconnect presence update");
    let _ = owner.exchange(7, &[]);
    let before = store.world_globals().unwrap();
    let rejection = owner.exchange(290, &decode(&cases[0]["Request"]));
    assert!(
        rejection
            .iter()
            .any(|f| f[0] == 1 && op(f) == 290 && f[16..] == [0, 21, 0])
    );
    assert_eq!(store.world_globals().unwrap(), before);
    let selected = owner.select_town(1);
    assert_eq!(
        &lists(&selected).last().unwrap()[16..],
        &[0; 8],
        "sibling starts with its own friend list"
    );
    for case in cases.iter().filter(|c| c["Slot"] == 1) {
        run_case(&mut owner, &store, &mut sql, case);
    }
    let _ = owner.exchange(7, &[]);
    let selected = owner.select_town(0);
    assert_eq!(
        &lists(&selected).last().unwrap()[16..],
        decode(&last["ListOffline"])
    );
    println!(
        "ROLE_FRIEND_NATIVE_PASS cases={} role_scope=true presence=true logout=true",
        cases.len()
    );
}
