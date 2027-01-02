//! Disposable loopback integration. No real accounts or client automation.

use dof100_native_host::{
    auth::{AuthService, PendingLogins},
    auth_http::HostClock,
    game::{NativeGameConfig, NativeGameServer},
    store::{CharacterRecord, NativeMysqlConfig, NativeMysqlStore},
};
use mysql::{Conn, OptsBuilder, params, prelude::Queryable};
use serde_json::json;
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
}

fn get(frames: &[Vec<u8>], class: u8, n: u16) -> &[u8] {
    &frames
        .iter()
        .find(|f| f[0] == class && op(f) == n)
        .unwrap_or_else(|| {
            panic!(
                "missing {class}:{n}, received {:?}",
                frames
                    .iter()
                    .map(|f| (f[0], op(f), f.len() - 16))
                    .collect::<Vec<_>>()
            )
        })[16..]
}
fn success(c: &mut Client, code: u16, b: &[u8]) -> Vec<Vec<u8>> {
    let frames = c.exchange(code, b);
    assert_eq!(get(&frames, 1, code)[0], 1, "request {code} failed");
    frames
}
#[test]
#[ignore = "requires empty disposable anton86_test_* MySQL on 127.0.0.1:33906"]
fn anton86_native_flow() {
    run_anton_flow(false);
}

#[test]
#[ignore = "requires dedicated loopback MySQL, private 86 index and enabled Anton"]
fn anton86_gateway_flow() {
    assert!(crate::campaign86::anton_enabled());
    assert!(std::env::var_os("DNF100_ANTON86_LOCAL").is_none());
    assert!(std::env::var_os("ANTON_QA_ZACTOR").is_none());
    run_anton_flow(true);
}

fn run_anton_flow(remote: bool) {
    let name = std::env::var("ANTON_TEST_DB").unwrap();
    assert!(
        name.strip_prefix("anton86_test_")
            .is_some_and(|s| s.len() == 10 && s.bytes().all(|c| c.is_ascii_hexdigit()))
    );
    let port = if remote {
        std::env::var("ANTON_TEST_PORT")
            .unwrap()
            .parse::<u16>()
            .unwrap()
    } else {
        assert_eq!(std::env::var("DNF100_ANTON86_LOCAL").as_deref(), Ok("1"));
        33906
    };
    let key = std::env::var("MYSQL_PWD").unwrap();
    let user = "anton_test";
    let config =
        NativeMysqlConfig::local((Ipv4Addr::LOCALHOST, port).into(), &name, user, key.clone())
            .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(port)
            .prefer_socket(false)
            .db_name(Some(name))
            .user(Some(user))
            .pass(Some(key)),
    )
    .unwrap();
    let now = if remote {
        crate::auth_http::SystemHostClock.unix_millis().unwrap()
    } else {
        1_798_700_000_000u64
    };
    let clock = Arc::new(Clock(AtomicU64::new(now)));
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let account = "antonfixture";
    let mac = "020000000086";
    let credentials =
        serde_json::to_vec(&json!({"account":account,"password":"OnlyForScratch86","mac":mac}))
            .unwrap();
    assert_eq!(
        auth.register(&credentials, (now / 1000) as i64)
            .unwrap()
            .status,
        200
    );
    let mut state = json!({"grow_type":1,"completed_quests":[12829],"inventory":[[132,490014758,1],[133,490014758,1]],"town_id":38,"area_id":0,"job":0,"level":86,"created":1798640949,"fatigue":156,"fatigue_day":"20261231","tutorial_finished":true,"equipment":[[11,401040091]],"skills":[],"accepted_quests":[],"exp":0,"gold":170000,"cera":0,"pos_x":1677,"pos_y":222,"sp_spent":0});
    let luke = !remote && std::env::var("LUKE_TEST").as_deref() == Ok("90");
    if remote {
        state["inventory"] = json!([]);
        state["fatigue_day"] = json!(crate::period_inventory::calendar((now / 1000) as i64).day);
    }
    if luke {
        state["level"] = json!(90);
        state["completed_quests"] = json!([12829, 4872]);
        state["inventory"] = json!([[132, 490014758, 1], [233, 10159649, 2]]);
    }
    let row = CharacterRecord {
        id: 1,
        slot: 0,
        job: 0,
        favorite_slot: 0,
        level: if luke { 90 } else { 86 },
        name: "本地回归".to_owned(),
        account_id: account.to_owned(),
        other: Default::default(),
        state_json: state.to_string(),
    };
    let ordinary = crate::roster::roster_body(std::slice::from_ref(&row), 50, 0).unwrap();
    let staged = |r: &CharacterRecord| {
        crate::roster::roster_for_channel(std::slice::from_ref(r), 50, 0, true).unwrap()
    };
    let mut expected = ordinary.clone();
    let flag = expected.len() - 10 - 68 + 46;
    assert_eq!(expected[flag], 0);
    expected[flag] = 1;
    assert_eq!(staged(&row), expected);
    let mut sibling = row.clone();
    state["completed_quests"] = json!([]);
    sibling.state_json = state.to_string();
    assert_eq!(staged(&sibling), ordinary);
    sibling = row.clone();
    sibling.level = 85;
    assert_eq!(staged(&sibling)[flag], 0);
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(1,:account,0,:name,0,:row)",params!{"account"=>account,"name"=>&row.name,"row"=>serde_json::to_string(&row).unwrap()}).unwrap();
    let config = NativeGameConfig {
        public_address: Ipv4Addr::LOCALHOST,
        relay_port: 20181,
        roster_slots: 50,
    };
    let gateway;
    let _server;
    let stream = if remote {
        let host = crate::game::gateway::GatewayHost::start(store.clone(), config).unwrap();
        let player = host.verify(&credentials).unwrap().unwrap();
        gateway = Some(host);
        player.open().unwrap()
    } else {
        gateway = None;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        _server = NativeGameServer::start_with_clock(
            listener,
            store.clone(),
            pending,
            config,
            clock.clone(),
        )
        .unwrap();
        assert_eq!(auth.login(&credentials, now).unwrap().status, 200);
        TcpStream::connect(address).unwrap()
    };
    stream
        .set_read_timeout(Some(Duration::from_secs(8)))
        .unwrap();
    stream.set_nodelay(true).unwrap();
    let mut c = Client {
        stream,
        outbound: 0,
    };
    assert_eq!(&c.frame()[..3], &[1, 1, 0]);
    c.send(585, &[vec![0; 8], mac.as_bytes().to_vec()].concat());
    c.exchange(8, &[]);
    success(&mut c, 4, &[0, 0]);
    c.exchange(1715, &[0; 16]);
    let mut warp = [0; 21];
    warp[0] = 19;
    warp[4] = 1;
    let order = |item: u32, n: u32| {
        [
            item,
            n,
            if crate::campaign86::q_profile() {
                10257
            } else {
                257
            },
            if crate::campaign86::q_profile() {
                328
            } else {
                330
            },
        ]
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .chain([0])
        .collect::<Vec<_>>()
    };
    if remote {
        // Only the configured merchant on the ship can sell these goods.
        assert_eq!(get(&c.exchange(21, &order(3341, 50)), 1, 21)[0], 0);
    }
    let lobby = c.exchange(36, &warp);
    if luke {
        warp[..5].copy_from_slice(&[32, 0, 0, 0, 3]);
    }
    assert_eq!(&get(&lobby, 0, 23)[2..7], &warp[..5]);
    if remote {
        let mut wrong_npc = order(3341, 50);
        wrong_npc[12..16].copy_from_slice(&327u32.to_le_bytes());
        assert_eq!(get(&c.exchange(21, &wrong_npc), 1, 21)[0], 0);
        let ticket = order(490014758, 1);
        assert_eq!(get(&c.exchange(21, &ticket), 1, 21)[0], 0);
        success(&mut c, 21, &order(3341, 100));
        assert_eq!(get(&c.exchange(21, &order(490014758, 2)), 1, 21)[0], 0);
        success(&mut c, 21, &ticket);
        success(&mut c, 21, &ticket);
        let saved = store
            .account_snapshot(account)
            .unwrap()
            .characters
            .remove(0);
        assert_eq!(saved.state().unwrap()["gold"], 70000);
        assert_eq!(
            crate::store::anton86::inspect(&saved, now / 1000)
                .unwrap()
                .tickets,
            2
        );
    }
    c.exchange(35, &[107, 3, 49, 1, 5, 0, 0]);
    let team = success(&mut c, 656, b"\x00\x04\x00\x00\x00Test\x00\x00\x00\x07");
    let waiting = if luke {
        [32, 0, 0, 0, 4]
    } else {
        [19, 0, 0, 0, 2]
    };
    assert_eq!(&get(&team, 0, 23)[2..7], &waiting);
    c.exchange(623, &[0; 13]);
    success(&mut c, 650, &[0]);
    let zactor = remote || std::env::var("ANTON_QA_ZACTOR").as_deref() == Ok("radio-E");
    let start = if zactor {
        assert_eq!(get(&c.exchange(36, &warp), 1, 36)[0], 0);
        success(&mut c, 650, &[1]);
        c.exchange(36, &warp)
    } else {
        success(&mut c, 658, &[])
    };

    assert_eq!(get(&start, 0, 581), &[] as &[u8]);
    let party = success(
        &mut c,
        12,
        b"\0\0\x09\0\0\0Party : 1\x04\xff\xff\xff\xff\x05\0\0\0\0\0\0\x07",
    );
    assert_eq!(get(&party, 0, 9).len(), 73);
    assert_eq!(success(&mut c, 658, &[]).len(), 1);
    assert_eq!(get(&c.exchange(15, &[]), 1, 15)[0], 0);
    clock.0.fetch_add(3000, Ordering::SeqCst);
    if remote {
        std::thread::sleep(Duration::from_millis(3120));
    }
    let choice = if zactor {
        c.exchange(36, &warp)
    } else {
        success(&mut c, 15, &[])
    };
    assert_eq!(get(&choice, 1, 15)[0], 1);
    if luke {
        assert_eq!(get(&choice, 0, 5), &[1, 0, 190, 19, 0, 0, 1]);
        assert_eq!(get(&c.exchange(16, &[210, 0, 0, 0, 0]), 1, 16)[0], 0);
        let mut start = [0; 25];
        start[..4].copy_from_slice(&5054u32.to_le_bytes());
        start[4] = 2;
        start[9..11].fill(255);
        let entered = success(&mut c, 16, &start);
        assert_eq!(get(&entered, 0, 28)[7], 2);
        let mut step = [0; 100];
        let foyer = get(&entered, 0, 29);
        assert_eq!(&foyer[..2], &[0, 0]);
        assert_eq!(&foyer[14..18], &74109u32.to_le_bytes());
        assert_eq!(foyer[18], 0);
        let load = success(&mut c, 37, &[0; 8]);
        assert_eq!(get(&load, 0, 30), &[0; 5]);
        assert_eq!(get(&load, 0, 3), &[1, 1, 0, 1]);
        assert!(!load.iter().any(|f| f[0] == 0 && op(f) == 29));
        step[0] = 1;
        let moved = success(&mut c, 45, &step);
        let second = get(&moved, 0, 29);
        assert_eq!(&second[..2], &[1, 0]);
        assert_eq!(&second[14..18], &74110u32.to_le_bytes());
        assert_eq!(second[18], 5);
        assert_eq!(get(&success(&mut c, 37, &[0; 8]), 0, 3), &[1, 1, 0, 1]);
        step[0] = 2;
        assert_eq!(get(&c.exchange(45, &step), 1, 45)[0], 0);
        assert_eq!(get(&c.exchange(46, &[0; 53]), 1, 46)[0], 0);
        let back = success(&mut c, 42, &[]);
        assert_eq!(&get(&back, 0, 23)[2..7], &waiting);
        success(&mut c, 15, &[]);
        let saved = store
            .account_snapshot(account)
            .unwrap()
            .characters
            .remove(0);
        let status =
            crate::store::anton86::inspect(&saved, clock.0.load(Ordering::SeqCst) / 1000).unwrap();
        assert_eq!((status.tickets, status.weekly), (1, 0));
        assert!(
            saved.state().unwrap()["inventory"]
                .as_array()
                .unwrap()
                .contains(&json!([132, 490014758, 1]))
        );
        eprintln!(
            "Luke 5054 foyer 74109 -> 74110 via C45, rejected premature exit and clear, returned to lobby, ticket count 1, weekly 0"
        );
    } else {
        assert_eq!(get(&choice, 0, 5), &[1, 0, 210, 0, 0, 0, 1]);
        assert_eq!(get(&choice, 0, 27).len(), 47);
        assert_eq!(get(&c.exchange(16, &[219, 0, 0, 0, 0]), 1, 16)[0], 0);

        let mut fog = [0; 25];
        fog[0] = 210;
        fog[4] = 2;
        fog[9..11].fill(255);
        success(&mut c, 16, &fog);
        success(&mut c, 37, &[0; 8]);
        for _ in 0..2 {
            let life = c.exchange(40, &[0; 6]);
            assert_eq!(&get(&life, 0, 32)[2..], &[0, 0]);
        }
        assert_eq!(get(&c.exchange(46, &[0; 53]), 1, 46)[0], 0);
        let back = success(&mut c, 42, &[]);
        assert_eq!(&get(&back, 0, 23)[2..7], &[19, 0, 0, 0, 2]);
        if let Some(ref host) = gateway {
            drop(c);
            for _ in 0..100 {
                if host.online_count() == 0 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            assert_eq!(host.online_count(), 0);
            let stream = host.verify(&credentials).unwrap().unwrap().open().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(8)))
                .unwrap();
            stream.set_nodelay(true).unwrap();
            c = Client {
                stream,
                outbound: 0,
            };
            assert_eq!(&c.frame()[..3], &[1, 1, 0]);
            c.send(585, &[vec![0; 8], mac.as_bytes().to_vec()].concat());
            c.exchange(8, &[]);
            success(&mut c, 4, &[0, 0]);
            c.exchange(1715, &[0; 16]);
            assert_eq!(get(&c.exchange(660, &42u32.to_le_bytes()), 1, 660)[0], 0);
            let resume = c.exchange(36, &warp);
            assert_eq!(&get(&resume, 0, 23)[2..7], &[19, 0, 0, 0, 2]);
            get(&resume, 0, 9);
        }
        success(&mut c, 15, &[]);
    }
    let mut rounds = 0;
    let phases: [&[u32]; 2] = if luke {
        [
            &[5054, 5055, 5056, 5054, 5055, 5056, 5054, 5055, 5056],
            &[5311, 5313, 5057, 5058, 5059, 5060, 5064, 5065, 5061, 5062],
        ]
    } else {
        [
            &[210, 210, 210, 210, 213, 215, 213, 215][..],
            &[218, 219, 220, 220, 220, 220, 220][..],
        ]
    };
    for (phase, route) in phases.into_iter().enumerate() {
        if phase == 1 {
            success(&mut c, 658, &[]);
            clock.0.fetch_add(3000, Ordering::SeqCst);
            if remote {
                std::thread::sleep(Duration::from_millis(3120));
            }
        }
        for (i, &id) in route.iter().enumerate() {
            if rounds != 0 {
                let open = success(&mut c, 15, &[]);
                assert!(
                    get(&open, 0, 5)[2..]
                        .chunks_exact(5)
                        .any(|d| d[..4] == id.to_le_bytes() && d[4] == 1),
                    "unavailable {id}"
                );
            }
            let mut enter = [0; 25];
            enter[..4].copy_from_slice(&id.to_le_bytes());
            enter[4] = 2;
            enter[9..11].fill(255);
            let mut frames = success(&mut c, 16, &enter);
            if rounds == 0 {
                assert_eq!(get(&frames, 0, 28)[4], 2);
                assert_eq!(get(&frames, 0, 29)[18], if luke { 0 } else { 5 });
                c.exchange(132, &[]);
                assert_eq!(get(&c.exchange(46, &[0; 53]), 1, 46)[0], 0);
            }
            let cells: &[[u8; 2]] = match id {
                5054 => &[[1, 0], [2, 0], [3, 0], [4, 0], [5, 0]],
                5055 | 5057 | 5060 => &[[1, 0], [2, 0], [3, 0], [4, 0]],
                5056 | 5311 | 5313 => &[[1, 0], [2, 0], [3, 0], [4, 0], [5, 0]],
                5058 => &[[1, 1], [1, 0], [2, 0], [3, 0], [3, 1], [4, 1]],
                5059 => &[[1, 0], [1, 1], [2, 1], [3, 1], [3, 0], [4, 0]],
                5064 => &[[1, 0], [2, 0], [3, 0]],
                5065 => &[[0, 0], [1, 0], [2, 0], [1, 0], [1, 1]],
                5061 | 5062 => &[[1, 0]],
                210 => &[[1, 0], [2, 0], [3, 0]],
                213 | 215 => &[[0, 3], [0, 2], [0, 1], [0, 0]],
                218 => &[
                    [3, 1],
                    [2, 1],
                    [1, 1],
                    [1, 0],
                    [0, 0],
                    [0, 1],
                    [1, 1],
                    [1, 2],
                    [2, 2],
                    [2, 3],
                    [2, 4],
                    [1, 4],
                    [1, 3],
                    [0, 3],
                    [0, 2],
                ],
                219 => &[[1, 0], [2, 0], [3, 0], [3, 1], [4, 1]],
                220 => &[[1, 0]],
                _ => unreachable!(),
            };

            for door in cells.iter().map(Some).chain(std::iter::once(None)) {
                let r = get(&frames, 0, 29);
                success(&mut c, 37, &[0; 8]);
                if r.len() > 16 {
                    for j in 0..r[18] as usize {
                        let at = 25 + 22 * j;
                        let mut death = [0x21; 74];
                        death[..2].copy_from_slice(&r[at..at + 2]);
                        death[2..4].fill(0);
                        let kill = c.exchange(39, &death);
                        assert_eq!(&get(&kill, 0, 38)[..2], &r[at..at + 2]);
                    }
                }
                if let Some(next) = door {
                    let mut step = [0; 100];
                    step[..2].copy_from_slice(next);
                    frames = success(&mut c, 45, &step);
                    assert_eq!(&get(&frames, 0, 29)[..2], next);
                }
            }
            if id == 5065 {
                let mut report = [0; 74];
                report[..4].copy_from_slice(&64062u32.to_le_bytes());
                report[4..6].fill(255);
                report[37] = 1;
                assert_eq!(get(&c.exchange(39, &report), 0, 31), &[0]);
            }
            if id == 218 {
                success(&mut c, 654, &[110, 0, 0, 0, 16, 39, 0, 0, 2]);
            }
            let finish = c.exchange(46, &[0; 53]);
            assert_eq!(&get(&finish, 0, 23)[2..7], &waiting);
            assert_eq!(
                finish.iter().any(|f| f[0] == 0 && op(f) == 588),
                i + 1 == route.len()
            );
            rounds += 1;
            clock.0.fetch_add(1000, Ordering::SeqCst);
        }
        success(&mut c, 651, &[0]);
        let movie = success(&mut c, 651, &[1]);
        assert_eq!(
            movie.iter().filter(|f| f[0] == 0 && op(f) == 587).count(),
            2
        );
        for k in [1, 0] {
            let cards = success(&mut c, 652, &[k, 1]);
            get(&cards, 0, 587);
            let repeated = success(&mut c, 652, &[k, 1]);
            assert!(!repeated.iter().any(|f| f[0] == 0 && op(f) == 587));
        }
        let saved = store
            .account_snapshot(account)
            .unwrap()
            .characters
            .remove(0);
        let access =
            crate::store::anton86::inspect(&saved, clock.0.load(Ordering::SeqCst) / 1000).unwrap();
        assert_eq!(access.weekly, phase as u8);
        assert_eq!(access.tickets, 1);
        assert_eq!(crate::store::anton86::rewards(&saved).unwrap().len(), 3);
        eprintln!(
            "raid regression: phase={} total maps={rounds} tickets={} weekly={}",
            phase + 1,
            access.tickets,
            access.weekly
        );
    }
    assert_eq!(rounds, if luke { 19 } else { 15 });
}

// UI-only test issuer. A private test instance is bound only after fresh DB
// initialization. The normal host has no such listener or issuer.
static QA_GATE: std::sync::OnceLock<[u8; 64]> = std::sync::OnceLock::new();
pub(crate) fn authenticate_qa_gateway(stream: &mut TcpStream) -> io::Result<Option<String>> {
    use subtle::ConstantTimeEq;
    let Some(expected) = QA_GATE.get() else {
        return Ok(None);
    };
    if stream.local_addr()? != "127.0.0.1:18529".parse().unwrap()
        || !stream.peer_addr()?.ip().is_loopback()
    {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    // The TLS gateway checks the random test-account password and PVF digest
    // and accepts game streams only for an active lease for this exact account.
    let mut proof = [0u8; 64];
    stream.read_exact(&mut proof)?;
    if !bool::from(expected.ct_eq(&proof)) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    Ok(Some("antonfixture".to_owned()))
}

#[test]
#[ignore = "only the isolated disposable UI runner with a verified TLS gateway"]
fn anton86_gui_sandbox() {
    let name = std::env::var("ANTON_TEST_DB").unwrap();
    assert!(
        name.strip_prefix("anton86_test_")
            .is_some_and(|s| s.len() == 10 && s.bytes().all(|c| c.is_ascii_hexdigit()))
    );
    assert_eq!(std::env::var("DNF100_ANTON86_LOCAL").as_deref(), Ok("1"));
    let key = std::env::var("MYSQL_PWD").unwrap();
    let user = "anton_test";
    let config =
        NativeMysqlConfig::local("127.0.0.1:33906".parse().unwrap(), &name, user, key.clone())
            .unwrap();
    let store = Arc::new(NativeMysqlStore::initialize_empty(config).unwrap());
    let mut sql = Conn::new(
        OptsBuilder::new()
            .ip_or_hostname(Some("127.0.0.1"))
            .tcp_port(33906)
            .prefer_socket(false)
            .db_name(Some(name))
            .user(Some(user))
            .pass(Some(key)),
    )
    .unwrap();
    let now = crate::auth_http::SystemHostClock.unix_millis().unwrap();

    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let account = "antonfixture";

    let credentials = serde_json::to_vec(
        &json!({"account":account,"password":std::env::var("ANTON_QA_PLAYER").unwrap()}),
    )
    .unwrap();
    assert_eq!(
        auth.register(&credentials, (now / 1000) as i64)
            .unwrap()
            .status,
        200
    );
    sql.query_drop("UPDATE cn100_world SET globals_json=JSON_SET(globals_json,'$.AccountFixedMaterials.antonfixture.Counts[4]',1000) WHERE singleton=1").unwrap();
    let mut state: serde_json::Value = serde_json::from_str(
        r#"{
 "grow_type": 1,
 "completed_quests": [
  12829
 ],
 "inventory": [
  [
   132,
   490014758,
   1
  ],
  [
   133,
   490014758,
   1
  ]
 ],
 "town_id": 38,
 "area_id": 0,
 "job": 0,
 "level": 86,
 "created": 1798640949,
 "fatigue": 156,
 "fatigue_day": "20261231",
 "tutorial_finished": true,
 "equipment": [
  [
   11,
   401040091
  ],
  [
   12,
   400170168
  ],
  [
   13,
   400070174
  ],
  [
   14,
   400220168
  ],
  [
   15,
   400120169
  ],
  [
   16,
   400270172
  ]
 ],
 "skills": [
  [
   1,
   5,
   118
  ],
  [
   3,
   10,
   119
  ],
  [
   4,
   1,
   115
  ],
  [
   5,
   1,
   0
  ],
  [
   8,
   1,
   7
  ],
  [
   9,
   33,
   120
  ],
  [
   12,
   1,
   111
  ],
  [
   13,
   1,
   112
  ],
  [
   14,
   1,
   114
  ],
  [
   15,
   1,
   113
  ],
  [
   16,
   1,
   117
  ],
  [
   17,
   1,
   11
  ],
  [
   20,
   43,
   129
  ],
  [
   25,
   10,
   4
  ],
  [
   27,
   20,
   110
  ],
  [
   33,
   10,
   109
  ],
  [
   37,
   1,
   108
  ],
  [
   38,
   10,
   8
  ],
  [
   46,
   10,
   1
  ],
  [
   49,
   1,
   12
  ],
  [
   58,
   16,
   13
  ],
  [
   64,
   43,
   130
  ],
  [
   65,
   46,
   5
  ],
  [
   67,
   1,
   3
  ],
  [
   68,
   36,
   127
  ],
  [
   72,
   31,
   122
  ],
  [
   73,
   28,
   121
  ],
  [
   77,
   43,
   131
  ],
  [
   94,
   1,
   105
  ],
  [
   98,
   31,
   128
  ],
  [
   105,
   1,
   9
  ],
  [
   107,
   41,
   125
  ],
  [
   108,
   38,
   124
  ],
  [
   109,
   36,
   123
  ],
  [
   110,
   10,
   10
  ],
  [
   161,
   3,
   132
  ],
  [
   169,
   1,
   2
  ],
  [
   174,
   1,
   102
  ],
  [
   179,
   7,
   103
  ],
  [
   186,
   10,
   126
  ],
  [
   190,
   1,
   6
  ],
  [
   197,
   1,
   106
  ],
  [
   261,
   5,
   116
  ],
  [
   501,
   1,
   107
  ],
  [
   511,
   1,
   104
  ]
 ],
 "accepted_quests": [],
 "exp": 0,
 "gold": 170000,
 "cera": 0,
 "pos_x": 1677,
 "pos_y": 222,
 "sp_spent": 0
}"#,
    )
    .unwrap();
    // High reinforcement is restricted to this disposable UI account.
    // The live raid, room levels, monster stats and kill checks stay intact.
    if std::env::var("ANTON_QA_GEAR").as_deref() == Ok("reinforced") {
        state["equipment"] = serde_json::json!([
            [11, 101040332],
            [12, 100190058],
            [13, 100090074],
            [14, 100240061],
            [15, 100140069],
            [16, 100290064],
            [18, 100341669],
            [19, 100350657],
            [21, 100310786],
            [22, 100310528],
            [23, 100320591]
        ]);
        state["completed_quests"] = serde_json::json!([674, 649, 675, 650, 12829]);
        state["ex_equip_slot_stat"] = serde_json::json!(3);
        let mut craft = serde_json::json!({});
        for e in state["equipment"].as_array().unwrap() {
            let slot = e[0].as_u64().unwrap();
            craft[(65536 + slot).to_string()] = serde_json::json!({"Item":e[1],"Upgrade":31,"Type":1,"Forge":if slot==11 {8}else{0}});
        }
        state["equipment_craft"] = craft;
    }
    let luke = std::env::var("LUKE_QA").as_deref() == Ok("90");
    if luke {
        state["level"] = serde_json::json!(90);
        state["completed_quests"] =
            serde_json::json!([674, 649, 675, 650, 12829, 4869, 4872, 12121]);
        state["inventory"] = serde_json::json!([[233, 10159649, 2]]);
    }
    let row = CharacterRecord {
        id: 1,
        slot: 0,
        job: 0,
        favorite_slot: 0,
        level: if luke { 90 } else { 86 },
        name: if luke { "卢克回归" } else { "本地回归" }.to_owned(),
        account_id: account.to_owned(),
        other: Default::default(),
        state_json: state.to_string(),
    };
    sql.exec_drop("INSERT INTO cn100_characters(character_id,account_id,slot_value,character_name,ordinal_value,snapshot_json) VALUES(1,:account,0,:name,0,:row)",params!{"account"=>account,"name"=>&row.name,"row"=>serde_json::to_string(&row).unwrap()}).unwrap();

    let proof = std::env::var("ANTON_QA_GATE").unwrap();
    assert!(proof.bytes().all(|b| b.is_ascii_hexdigit()));
    assert!(QA_GATE.set(proof.into_bytes().try_into().unwrap()).is_ok());
    let listener = TcpListener::bind("127.0.0.1:18529").unwrap();
    let server = NativeGameServer::start(
        listener,
        store.clone(),
        pending,
        NativeGameConfig {
            public_address: Ipv4Addr::LOCALHOST,
            relay_port: 20181,
            roster_slots: 50,
        },
    )
    .unwrap();
    // Direct connections without an authenticated gateway must receive no welcome.
    let mut rejected = TcpStream::connect("127.0.0.1:18529").unwrap();
    rejected
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    rejected.write_all(&[0; 64]).unwrap();
    assert!(matches!(rejected.read(&mut [0; 1]), Ok(0) | Err(_)));
    eprintln!("QA game ready");
    for _ in 0..7200 {
        if std::path::Path::new("../../..")
            .join("ui-stop.flag")
            .is_file()
        {
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    server.stop();
}
