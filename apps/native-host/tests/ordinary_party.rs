use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{AccountRecord, CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::{Value, json};
use std::{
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
    let game_password = std::env::var("GAME_FIXTURE_PASSWORD").unwrap();
    let login =
        serde_json::to_vec(&json!({"account":account,"password":game_password,"mac":mac})).unwrap();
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

fn view(client: &mut Client, expected: &Value) {
    let frames = client.exchange(105, &[]);
    let views = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 9)
        .collect::<Vec<_>>();
    assert!(!frames.iter().any(|f| f[0] == 1 && op(f) == 105));
    assert_eq!(
        &views.last().expect("current ordinary party view")[16..],
        decode(expected)
    );
}
fn ack(frames: &[Vec<u8>], opcode: u16, expected: &[u8]) {
    assert_eq!(
        &frames
            .iter()
            .find(|f| f[0] == 1 && op(f) == opcode)
            .expect("command reply")[16..],
        expected
    );
}
fn request(target: u16) -> Vec<u8> {
    let mut body = target.to_le_bytes().to_vec();
    body.extend([0; 11]);
    body
}
fn decision(sender: u16, choice: u32) -> Vec<u8> {
    let mut body = sender.to_le_bytes().to_vec();
    body.push(0);
    body.extend(choice.to_le_bytes());
    body
}
fn invited(client: &mut Client, sender: u16) {
    let frames = client.probe();
    assert!(
        frames
            .iter()
            .any(|f| f[0] == 0 && op(f) == 7 && f[16..18] == sender.to_le_bytes())
    );
}
fn update(client: &mut Client, expected: &Value) {
    let frames = client.probe();
    let seen = frames
        .iter()
        .rfind(|f| f[0] == 0 && op(f) == 9)
        .expect("party state publication");
    assert_eq!(&seen[16..], decode(expected));
}
fn realtime(client: &mut Client, request: &[u8], expected: &Value, store: &NativeMysqlStore) {
    let before = store.world_revision().unwrap();
    let globals = store.world_globals().unwrap();
    let frames = client.exchange(166, request);
    let replies = frames
        .iter()
        .filter(|f| f[0] == 0 && op(f) == 153)
        .collect::<Vec<_>>();
    assert_eq!(replies.len(), 1);
    assert_eq!(&replies[0][16..], decode(expected));
    assert_eq!(store.world_revision().unwrap(), before);
    assert!(store.world_globals().unwrap() == globals);
}
fn player_menu(
    client: &mut Client,
    target: u16,
    expected: &Value,
    refresh: &Value,
    store: &NativeMysqlStore,
) {
    let _ = client.probe();
    let before = store.world_revision().unwrap();
    let globals = store.world_globals().unwrap();
    let mut request = request(target);
    request[2] = 15;
    let frames = client.exchange(10, &request);
    ack(&frames, 10, &[1]);
    let menu = frames
        .iter()
        .position(|f| f[0] == 0 && op(f) == 7)
        .expect("ordinary player menu");
    assert_eq!(&frames[menu][16..], decode(expected));
    let update = frames.iter().position(|f| f[0] == 0 && op(f) == 9);
    if refresh.is_null() {
        assert!(update.is_none());
    } else {
        let update = update.expect("same-party local refresh");
        assert!(update < menu);
        assert_eq!(&frames[update][16..], decode(refresh));
    }
    assert_eq!(store.world_revision().unwrap(), before);
    assert!(store.world_globals().unwrap() == globals);
}
fn rejected_menu(client: &mut Client, request: &[u8], store: &NativeMysqlStore) {
    let _ = client.probe();
    let before = store.world_revision().unwrap();
    let globals = store.world_globals().unwrap();
    let frames = client.exchange(10, request);
    ack(&frames, 10, &[0, 18, 0, 15]);
    assert!(!frames.iter().any(|f| f[0] == 0 && matches!(op(f), 7 | 9)));
    assert_eq!(store.world_revision().unwrap(), before);
    assert!(store.world_globals().unwrap() == globals);
}
fn menu_request(target: u16) -> Vec<u8> {
    let mut body = request(target);
    body[2] = 15;
    body
}
#[test]
#[ignore = "pinned C# ordinary party views and isolated native TCP/MySQL; GitHub Actions only"]
fn source_views_and_authorized_local_party_lifecycle() {
    let source: Value = serde_json::from_slice(
        &std::fs::read(std::env::var("CSHARP_ORDINARY_PARTY_JSON").unwrap()).unwrap(),
    )
    .unwrap();
    let database = std::env::var("RUST_PARTY_TEST_DATABASE").unwrap();
    assert!(
        database
            .strip_prefix("dnf100_party_rust_")
            .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
    );
    let password = std::env::var("RUST_AUTH_TEST_PASSWORD").unwrap();
    let user = std::env::var("RUST_AUTH_TEST_USER").unwrap();
    let config = NativeMysqlConfig::local(
        "127.0.0.1:33360".parse().unwrap(),
        &database,
        &user,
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
            .user(Some(user))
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
        clock.clone(),
    )
    .unwrap();

    let ids = source["IDs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap() as u16)
        .collect::<Vec<_>>();
    let (mut a, _) = open(&auth, address, "party_player0", "aabbccddee10", now);
    let (mut b, _) = open(&auth, address, "party_player1", "aabbccddee11", now);
    rejected_menu(&mut b, &menu_request(ids[2]), &store);
    let (mut c, _) = open(&auth, address, "party_player2", "aabbccddee12", now);
    let (mut d, _) = open(&auth, address, "party_player3", "aabbccddee13", now);
    let (mut e, _) = open(&auth, address, "party_player4", "aabbccddee14", now);
    view(&mut a, &source["Solo"]);
    let locations = &source["Realtime"];
    let menus = &source["Menus"];
    let refresh = &source["MenuRefresh"];
    assert_eq!(menus.as_object().unwrap().len(), 6);
    player_menu(
        &mut a,
        ids[4],
        &menus["SoloTarget"],
        &refresh["SoloTarget"],
        &store,
    );
    let mut invalid = menu_request(ids[4]);
    invalid[3] = 1;
    rejected_menu(&mut a, &invalid, &store);
    assert_eq!(locations.as_object().unwrap().len(), 12);
    realtime(&mut a, &[], &locations["Solo"], &store);
    ack(&e.exchange(11, &decision(ids[0], 0)), 11, &[0, 21, 0, 0]);
    ack(&a.exchange(10, &request(ids[4])), 10, &[1]);
    invited(&mut e, ids[0]);
    let declined = [vec![1], ids[0].to_le_bytes().to_vec(), vec![0]].concat();
    ack(&e.exchange(11, &decision(ids[0], 1)), 11, &declined);
    let notices = a.probe();
    assert!(
        notices
            .iter()
            .any(|f| f[0] == 0 && op(f) == 8 && f[16..18] == ids[4].to_le_bytes())
    );
    ack(&a.exchange(10, &request(ids[4])), 10, &[1]);
    invited(&mut e, ids[0]);
    clock.0.fetch_add(61_000, Ordering::SeqCst);
    ack(&e.exchange(11, &decision(ids[0], 0)), 11, &[0, 21, 0, 0]);
    view(&mut e, &source["Solo"]);
    let mut create = [0; 15];
    create[1] = 1;
    create[2] = 4;
    ack(&a.exchange(12, &create), 12, &[1]);
    view(&mut a, &source["Created"]);
    realtime(&mut a, &[], &locations["Created"], &store);
    ack(&a.exchange(10, &request(ids[1])), 10, &[1]);
    invited(&mut b, ids[0]);
    let accepted = [vec![1], ids[0].to_le_bytes().to_vec(), vec![0]].concat();
    ack(&b.exchange(11, &decision(ids[0], 0)), 11, &accepted);
    update(&mut a, &source["Pair"]);
    view(&mut b, &source["Pair"]);
    realtime(&mut a, &[], &locations["Pair"], &store);
    player_menu(
        &mut a,
        ids[1],
        &menus["PairTarget"],
        &refresh["PairTarget"],
        &store,
    );
    assert!(!b.probe().iter().any(|f| f[0] == 0 && op(f) == 7));
    let mut movement = [194, 1, 74, 1, 2, 0, 0];
    movement[..2].copy_from_slice(&625u16.to_le_bytes());
    movement[2..4].copy_from_slice(&200u16.to_le_bytes());
    let _ = b.exchange(35, &movement);
    realtime(&mut b, &[], &locations["PairMoved"], &store);
    ack(&b.exchange(10, &request(ids[4])), 10, &[0, 18, 0, 0]);
    ack(&c.exchange(10, &request(ids[1])), 10, &[1]);
    invited(&mut a, ids[2]);
    let accepted = [vec![1], ids[2].to_le_bytes().to_vec(), vec![0]].concat();
    ack(&a.exchange(11, &decision(ids[2], 0)), 11, &accepted);
    update(&mut b, &source["Trio"]);
    update(&mut c, &source["Trio"]);
    ack(&a.exchange(10, &request(ids[3])), 10, &[1]);
    invited(&mut d, ids[0]);
    let accepted = [vec![1], ids[0].to_le_bytes().to_vec(), vec![0]].concat();
    ack(&d.exchange(11, &decision(ids[0], 0)), 11, &accepted);
    update(&mut a, &source["Full"]);
    view(&mut d, &source["Full"]);
    realtime(&mut a, &[], &locations["Full"], &store);
    player_menu(
        &mut e,
        ids[0],
        &menus["PublicOther"],
        &refresh["PublicOther"],
        &store,
    );
    ack(&e.exchange(12, &create), 12, &[1]);
    realtime(&mut e, &[], &locations["Other"], &store);
    player_menu(
        &mut e,
        ids[0],
        &menus["OtherParty"],
        &refresh["OtherParty"],
        &store,
    );
    realtime(&mut a, &[1, 2, 3], &locations["FullAgainstOther"], &store);
    assert!(!e.probe().iter().any(|f| f[0] == 0 && op(f) == 153));
    ack(&e.exchange(13, &[0; 4]), 13, &[1]);
    ack(&a.exchange(10, &request(ids[4])), 10, &[0, 18, 0, 0]);
    view(&mut e, &source["Solo"]);
    let left = a.exchange(13, &u32::from(ids[1]).to_le_bytes());
    ack(&left, 13, &[1]);
    assert_eq!(
        &left.iter().rfind(|f| f[0] == 0 && op(f) == 9).unwrap()[16..],
        decode(&source["RemovedLeader"])
    );
    update(&mut b, &source["Promoted"]);
    view(&mut a, &source["Solo"]);
    realtime(&mut a, &[], &locations["AfterLeave"], &store);
    realtime(&mut b, &[], &locations["Promoted"], &store);
    let left = d.exchange(13, &[0; 4]);
    ack(&left, 13, &[1]);
    assert_eq!(
        &left.iter().rfind(|f| f[0] == 0 && op(f) == 9).unwrap()[16..],
        decode(&source["RemovedPeer"])
    );
    update(&mut b, &source["Remaining"]);
    drop(c);
    let mut offline = false;
    for _ in 0..100 {
        let frames = b.probe();
        if let Some(f) = frames.iter().rfind(|f| f[0] == 0 && op(f) == 9)
            && f[16..] == decode(&source["Last"])
        {
            offline = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(offline, "offline party member removed");
    view(&mut b, &source["Last"]);
    realtime(&mut b, &[], &locations["Last"], &store);
    let (mut c, _) = open(&auth, address, "party_player2", "aabbccddee22", now);
    realtime(&mut c, &[], &locations["Retired"], &store);
    player_menu(
        &mut b,
        ids[2],
        &menus["Reentered"],
        &refresh["Reentered"],
        &store,
    );
    let left = b.exchange(13, &[0; 4]);
    ack(&left, 13, &[1]);
    assert_eq!(
        &left.iter().rfind(|f| f[0] == 0 && op(f) == 9).unwrap()[16..],
        decode(&source["RemovedLast"])
    );
    ack(&e.exchange(10, &request(ids[0])), 10, &[1]);
    invited(&mut a, ids[4]);
    let accepted = [vec![1], ids[4].to_le_bytes().to_vec(), vec![0]].concat();
    ack(&a.exchange(11, &decision(ids[4], 0)), 11, &accepted);
    update(&mut e, &source["NewPair"]);
    view(&mut a, &source["NewPair"]);
    realtime(&mut e, &[], &locations["NewPair"], &store);
    // Reuse the proven isolated ordinary3 public-town entrance sequence.
    let _ = a.exchange(36, &[38, 0, 0, 0, 1, 194, 1, 234, 0, 5]);
    let _ = a.exchange(35, &[194, 1, 74, 1, 2, 0, 0]);
    let _ = a.exchange(36, &[38, 0, 0, 0, 2, 44, 1, 250, 0, 5]);
    player_menu(
        &mut a,
        ids[4],
        &menus["CrossTownTarget"],
        &refresh["CrossTownTarget"],
        &store,
    );
    rejected_menu(&mut b, &menu_request(ids[0]), &store);
    let fatigue = || {
        store.characters("party_player0").unwrap()[0]
            .state()
            .unwrap()["fatigue"]
            .as_i64()
            .unwrap()
    };
    let before = fatigue();
    let enter = [3, 0, 0, 0, 0];
    ack(&a.exchange(16, &enter), 16, &[0, 20, 0]);
    assert_eq!(fatigue(), before);
    ack(&a.exchange(13, &[0; 4]), 13, &[1]);
    let entered = a.exchange(16, &enter);
    assert!(
        entered
            .iter()
            .any(|f| f[0] == 1 && op(f) == 16 && f[16] == 1),
        "previously admitted solitary ordinary entry"
    );
    assert_eq!(fatigue(), before - 1);
    ack(&a.exchange(37, &[]), 37, &[1]);
    rejected_menu(&mut a, &menu_request(ids[4]), &store);
    assert!(
        !a.exchange(166, &[])
            .iter()
            .any(|f| f[0] == 0 && op(f) == 153)
    );
    let _ = e.exchange(7, &[]);
    rejected_menu(&mut e, &menu_request(ids[0]), &store);
    assert!(
        !e.exchange(166, &[])
            .iter()
            .any(|f| f[0] == 0 && op(f) == 153)
    );
    let _ = e.select_town(0);
    view(&mut e, &source["Solo"]);
    println!(
        "ORDINARY_PARTY_NATIVE_PASS source_views=12 lifecycle=true capacity=true disconnect=true entry_guard=true realtime=12 menus=6"
    );
}
