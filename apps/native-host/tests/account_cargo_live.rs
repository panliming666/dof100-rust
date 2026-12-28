use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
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
fn request(stream: &mut TcpStream, seq: &mut u16, op: u16, body: &[u8]) {
    let mut packet = vec![0; 13 + body.len()];
    packet[0] = 1;
    packet[1..3].copy_from_slice(&op.to_le_bytes());
    packet[3..7].copy_from_slice(&((13 + body.len()) as u32).to_le_bytes());
    packet[11..13].copy_from_slice(&seq.to_le_bytes());
    *seq = seq.wrapping_add(1);
    packet[13..].copy_from_slice(body);
    let checksum = dof100_wire::checksum(&packet[11..]);
    packet[7..11].copy_from_slice(&checksum.to_le_bytes());
    stream.write_all(&packet).unwrap();
}
fn frame(stream: &mut TcpStream) -> Vec<u8> {
    let mut head = [0; 16];
    stream.read_exact(&mut head).unwrap();
    let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
    assert!((16..=1_048_576).contains(&size));
    let mut out = vec![0; size];
    out[..16].copy_from_slice(&head);
    stream.read_exact(&mut out[16..]).unwrap();
    if out[15] == 0 {
        assert_eq!(dof100_wire::checksum(&out[11..]).to_le_bytes(), out[7..11]);
    }
    out
}
struct Peer {
    wire: TcpStream,
    seq: u16,
}
impl Peer {
    fn call(&mut self, op: u16, body: &[u8]) {
        request(&mut self.wire, &mut self.seq, op, body);
    }
    // Same existing read-only boundary as other real native multi-peer proofs.
    fn barrier(&mut self) -> Vec<Vec<u8>> {
        self.call(637, &[]);
        let mut out = Vec::new();
        for _ in 0..512 {
            let p = frame(&mut self.wire);
            if p[..3] == [1, 125, 2] {
                return out;
            }
            out.push(p);
        }
        panic!("read-only boundary missing");
    }
    fn select(&mut self, slot: u8) -> Vec<Vec<u8>> {
        self.call(4, &[slot, 0]);
        let out = self.barrier();
        assert!(
            out.iter().any(|f| f[..3] == [1, 4, 0] && f[16] == 1),
            "real selected owner"
        );
        out
    }
}
fn join(
    addr: std::net::SocketAddr,
    auth: &AuthService<NativeMysqlStore>,
    account: &str,
    password: &str,
    mac: &str,
    now: u64,
) -> Peer {
    let login = serde_json::json!({"account":account,"password":password,"mac":mac});
    assert_eq!(
        auth.login(login.to_string().as_bytes(), now)
            .unwrap()
            .status,
        200
    );
    let mut wire = TcpStream::connect(addr).unwrap();
    wire.set_read_timeout(Some(Duration::from_secs(15)))
        .unwrap();
    frame(&mut wire);
    let mut peer = Peer { wire, seq: 0 };
    peer.call(585, &[&[0u8; 8][..], mac.as_bytes()].concat());
    peer.call(8, &[]);
    assert!(
        peer.barrier().iter().any(|f| f[..3] == [0, 2, 0]),
        "real roster"
    );
    peer
}
fn world(sql: &mut Conn) -> Value {
    let raw: String = sql
        .query_first("SELECT globals_json FROM cn100_world WHERE singleton=1")
        .unwrap()
        .unwrap();
    serde_json::from_str(&raw).unwrap()
}
fn cargo(globals: &Value, owner: &str) -> Value {
    serde_json::from_str(globals["AccountCargoItems"][owner].as_str().unwrap()).unwrap()
}
fn role(value: &Value) -> CharacterRecord {
    serde_json::from_value(value.clone()).unwrap()
}
fn compare_state(sql: &mut Conn, expected: &Value, owners: [&str; 2]) {
    let actual = world(sql);
    for owner in owners {
        assert!(
            cargo(&actual, owner) == cargo(&expected["Globals"], owner),
            "complete shared warehouse state"
        );
        assert!(
            actual["AccountCargoCapacity"][owner]
                == expected["Globals"]["AccountCargoCapacity"][owner],
            "capacity unchanged"
        );
    }
    for expected in expected["Roles"].as_array().unwrap() {
        let e = role(expected);
        let raw: String = sql
            .exec_first(
                "SELECT snapshot_json FROM cn100_characters WHERE character_id=:id",
                params! {"id"=>e.id},
            )
            .unwrap()
            .unwrap();
        let a: CharacterRecord = serde_json::from_str(&raw).unwrap();
        assert!(a.account_id == e.account_id && a.id == e.id);
        let actual = a.state().unwrap();
        let original = e.state().unwrap();
        for key in [
            "inventory",
            "personal_cargo_items",
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
            "adventure_item_expiry",
            "inventory_locks",
            "gold",
            "cera",
        ] {
            assert!(
                actual.get(key) == original.get(key),
                "physical asset field {key}"
            );
        }
    }
}
fn compare_frames(actual: &[Vec<u8>], expected: &Value) {
    let expected = expected.as_array().unwrap();
    if actual.len() != expected.len() {
        println!("ACCOUNT_CARGO_LIVE_COMPARE publication-count");
    }
    assert_eq!(actual.len(), expected.len(), "source publication count");
    for (got, source) in actual.iter().zip(expected) {
        let exp = decode(source);
        if got[..7] != exp[..7] {
            println!("ACCOUNT_CARGO_LIVE_COMPARE frame-header");
        }
        assert!(got[..7] == exp[..7], "source frame kind and size");
        if got[13..] != exp[13..] {
            println!("ACCOUNT_CARGO_LIVE_COMPARE frame-body");
        }
        assert!(got[13..] == exp[13..], "source frame body");
    }
}
fn random_suffix(value: &str, prefix: &str, n: usize) -> bool {
    value.strip_prefix(prefix).is_some_and(|v| {
        v.len() == n
            && v.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
}
#[test]
#[ignore = "actual C# same-account live source and three native TCP peers with isolated MySQL; Actions only"]
fn actual_account_cargo_live_same_account_town() {
    let fixture: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_CARGO_LIVE_SOURCE_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let db = std::env::var("RUST_CARGO_LIVE_DATABASE").unwrap();
    let sql_user = std::env::var("RUST_CARGO_LIVE_SQL_USER").unwrap();
    let sql_password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let owner = std::env::var("RUST_CARGO_LIVE_ACCOUNT").unwrap();
    let foreign = std::env::var("RUST_CARGO_LIVE_OTHER_ACCOUNT").unwrap();
    let login = std::env::var("RUST_CARGO_LIVE_LOGIN_PASSWORD").unwrap();
    let other_login = std::env::var("RUST_CARGO_LIVE_OTHER_PASSWORD").unwrap();
    let actor_mac = std::env::var("RUST_CARGO_LIVE_ACTOR_MAC").unwrap();
    let sibling_mac = std::env::var("RUST_CARGO_LIVE_SIBLING_MAC").unwrap();
    let other_mac = std::env::var("RUST_CARGO_LIVE_OTHER_MAC").unwrap();
    for id in [&actor_mac, &sibling_mac, &other_mac] {
        assert!(random_suffix(id, "", 12));
    }
    assert!(actor_mac != sibling_mac && actor_mac != other_mac && sibling_mac != other_mac);
    assert!(
        db.strip_prefix("dnf100_cargolive_rust_")
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    assert!(
        random_suffix(&sql_user, "cn100_audit_", 12)
            && random_suffix(&owner, "cargo_", 8)
            && random_suffix(&foreign, "peer_", 8)
    );
    assert!(
        random_suffix(&sql_password, "", 48)
            && random_suffix(&login, "", 48)
            && random_suffix(&other_login, "", 48)
    );
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &db,
                &sql_user,
                sql_password.clone(),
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
            .db_name(Some(db))
            .user(Some(sql_user))
            .pass(Some(sql_password)),
    )
    .unwrap();
    let initial = &fixture["Initial"];
    let accounts = initial["Accounts"].as_array().unwrap();
    assert!(
        accounts.len() == 2
            && accounts[0]["Id"].as_str() == Some(owner.as_str())
            && accounts[1]["Id"].as_str() == Some(foreign.as_str())
    );
    for (ordinal, account) in accounts.iter().enumerate() {
        sql.exec_drop("INSERT INTO cn100_accounts(account_id,ordinal_value,snapshot_json) VALUES(:id,:ordinal,:json)",params!{"id"=>account["Id"].as_str().unwrap(),"ordinal"=>ordinal as i32,"json"=>account.to_string()}).unwrap();
    }
    let state = &initial["State"];
    for (ordinal, raw) in state["Roles"].as_array().unwrap().iter().enumerate() {
        let r = role(raw);
        sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(:id,:owner,:slot,:name,:ordinal,:json)",params!{"id"=>r.id,"owner"=>&r.account_id,"slot"=>r.slot,"name"=>&r.name,"ordinal"=>ordinal as i32,"json"=>raw.to_string()}).unwrap();
    }
    sql.exec_drop(
        "UPDATE cn100_world SET revision=:rev,globals_json=:world WHERE singleton=1",
        params! {"rev"=>state["Revision"].as_i64().unwrap(),"world"=>state["Globals"].to_string()},
    )
    .unwrap();
    let cases = fixture["Cases"].as_array().unwrap();
    assert_eq!(cases.len(), 8);
    let now = cases[0]["Now"].as_u64().unwrap() * 1000;
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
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
    let mut peers = [
        join(addr, &auth, &owner, &login, &actor_mac, now),
        join(addr, &auth, &owner, &login, &sibling_mac, now),
        join(addr, &auth, &foreign, &other_login, &other_mac, now),
    ];
    for (i, p) in peers.iter_mut().enumerate() {
        p.select(u8::from(i == 1));
    }
    for p in &mut peers {
        p.barrier();
    }
    let mut peer_views = 0;
    let mut committed = 0;
    for case in cases {
        println!("ACCOUNT_CARGO_LIVE_CASE {}", case["Name"].as_str().unwrap());
        clock
            .0
            .store(case["Now"].as_u64().unwrap() * 1000, Ordering::SeqCst);
        println!("ACCOUNT_CARGO_LIVE_PHASE entry");
        let leave = case["Leave"].as_bool().unwrap();
        let reselect = case["Reselect"].as_bool().unwrap();
        let mut setup: [Vec<Vec<u8>>; 3] = std::array::from_fn(|_| Vec::new());
        if leave {
            peers[1].call(7, &[]);
            setup[1] = peers[1].barrier();
        }
        if reselect {
            setup[1].extend(peers[1].select(1));
            let selected = setup[1]
                .iter()
                .filter(|f| f.starts_with(&[0, 13, 0]) && f.get(16) == Some(&12))
                .cloned()
                .collect::<Vec<_>>();
            println!("ACCOUNT_CARGO_LIVE_PHASE selected-view");
            compare_frames(&selected, &case["SelectedFrames"]);
        }
        // Entry/roster effects have completed before this explicitly scoped
        // transfer. All transfer frames on all three streams are retained.
        println!("ACCOUNT_CARGO_LIVE_PHASE before-boundary");
        for (i, p) in peers.iter_mut().enumerate() {
            let frames = p.barrier();
            if leave || reselect {
                setup[i].extend(frames);
                let shared = setup[i]
                    .iter()
                    .filter(|f| f.starts_with(&[0, 13, 0]) && f.get(16) == Some(&12))
                    .cloned()
                    .collect::<Vec<_>>();
                compare_frames(&shared, &case["SetupSharedFrames"][i]);
            } else {
                assert!(frames.is_empty(), "no preexisting notifications");
            }
        }
        println!("ACCOUNT_CARGO_LIVE_PHASE before-assets");
        compare_state(&mut sql, &case["Before"], [&owner, &foreign]);
        let before = store.world_revision().unwrap();
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("CREATE TRIGGER cargo_live_fault BEFORE UPDATE ON cn100_world FOR EACH ROW SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated warehouse rollback'").unwrap();
        }
        let origin = case["Peer"].as_u64().unwrap() as usize;
        println!("ACCOUNT_CARGO_LIVE_PHASE command");
        peers[origin].call(19, &decode(&case["Body"]));
        let actual_origin = peers[origin].barrier();
        println!("ACCOUNT_CARGO_LIVE_PHASE actor-compare");
        compare_frames(&actual_origin, &case["Frames"][origin]);
        for (i, p) in peers.iter_mut().enumerate() {
            if i == origin {
                continue;
            }
            println!("ACCOUNT_CARGO_LIVE_PHASE peer-compare");
            let got = p.barrier();
            compare_frames(&got, &case["Frames"][i]);
            peer_views += got.len();
        }
        if case["Fault"].as_bool().unwrap() {
            sql.query_drop("DROP TRIGGER cargo_live_fault").unwrap();
        }
        println!("ACCOUNT_CARGO_LIVE_PHASE world");
        let delta = case["After"]["Revision"].as_i64().unwrap()
            - case["Before"]["Revision"].as_i64().unwrap();
        assert_eq!(store.world_revision().unwrap() - before, delta);
        committed += usize::from(case["Success"].as_bool().unwrap());
        println!("ACCOUNT_CARGO_LIVE_PHASE after-assets");
        compare_state(&mut sql, &case["After"], [&owner, &foreign]);
    }
    drop(peers);
    server.stop();
    assert_eq!((committed, peer_views), (5, 4));
    println!("NATIVE_ACCOUNT_CARGO_LIVE_PASS cases=8 committed=5 peerViews=4");
}
