use base64::{Engine, engine::general_purpose::STANDARD};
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
    sync::Arc,
    time::Duration,
};

fn decode(value: &Value) -> Vec<u8> {
    STANDARD.decode(value.as_str().unwrap()).unwrap()
}

struct Client {
    stream: TcpStream,
    outbound: u16,
    inbound: u16,
}
impl Client {
    fn frame(&mut self) -> Vec<u8> {
        self.try_frame().expect("actual native frame")
    }
    fn try_frame(&mut self) -> std::io::Result<Vec<u8>> {
        let mut head = [0; 16];
        self.stream.read_exact(&mut head)?;
        let size = u32::from_le_bytes(head[3..7].try_into().unwrap()) as usize;
        assert!((16..=1_048_576).contains(&size));
        let mut frame = vec![0; size];
        frame[..16].copy_from_slice(&head);
        self.stream.read_exact(&mut frame[16..])?;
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
        Ok(frame)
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
fn snapshot(sql: &mut Conn) -> Value {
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
    json!({
        "Revision":revision,"Globals":globals,"Accounts":accounts,"Characters":characters,
        "Documents":documents.into_iter().map(|(key,revision,raw)|json!({"Key":key,"Revision":revision,"Raw":raw})).collect::<Vec<_>>()
    })
}
fn temporary(value: &str, prefix: &str, n: usize) -> bool {
    value.strip_prefix(prefix).is_some_and(|v| {
        v.len() == n
            && v.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    })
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

fn progress(snapshot: &Value, now: i64) -> Value {
    let rows = snapshot["Characters"].as_array().expect("isolated rows");
    if rows.is_empty() {
        return Value::Null;
    }
    assert_eq!(rows.len(), 1, "single natural role only");
    let row: CharacterRecord = serde_json::from_str(rows[0].as_str().unwrap()).unwrap();
    let state = row.state().unwrap();
    let normalized = dof100_native_host::daily_fatigue::normalize_fatigue(&state, now)
        .expect("original readable fatigue");
    let ids = |name: &str| {
        let mut result = state[name].as_array().map_or(Vec::new(), |values| {
            values
                .iter()
                .map(|v| v.as_u64().expect("original quest id"))
                .collect::<Vec<_>>()
        });
        result.sort_unstable();
        result
    };
    json!({
        "Id": row.id, "Job": row.job, "Level": row.level,
        "Exp": state["exp"].as_u64().unwrap_or(0),
        "Fatigue": normalized["fatigue"].as_i64().unwrap_or(156),
        "Tutorial": state["tutorial_finished"].as_bool().unwrap_or(false),
        "Accepted": ids("accepted_quests"), "Completed": ids("completed_quests"),
        "Gold": state["gold"].as_i64().unwrap_or(0).max(0),
        "Cera": state["cera"].as_i64().unwrap_or(0).max(0),
        "Inventory": state["inventory"], "Equipment": state["equipment"],
    })
}

fn signals(frames: &[Vec<u8>]) -> Vec<Value> {
    const NOTIFICATIONS: [u16; 13] = [21, 23, 24, 27, 28, 29, 30, 31, 34, 35, 37, 38, 561];
    const REPLIES: [u16; 12] = [4, 5, 15, 16, 31, 34, 37, 39, 42, 45, 46, 475];
    frames
        .iter()
        .filter(|f| {
            f.len() > 16
                && (f[0] == 0 && NOTIFICATIONS.contains(&op(f))
                    || f[0] == 1 && (REPLIES.contains(&op(f)) || op(f) == 120))
        })
        .map(|f| {
            json!({"Class":f[0],"Opcode":op(f),
            "Success":(f[0]==1).then_some(f[16])})
        })
        .collect()
}
fn verify_map(frames: &[Vec<u8>], source: &Value) {
    if source["Signals"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["Class"] == 0 && s["Opcode"] == 29)
    {
        let expected = source["Runtime"]["MapId"].as_u64().expect("original map");
        if expected == 0 {
            return;
        }
        let frame = frames
            .iter()
            .find(|f| f[0] == 0 && op(f) == 29)
            .expect("native map notice");
        let body = if frame[15] == 1 {
            let mut bytes = Vec::new();
            flate2::read::ZlibDecoder::new(&frame[16..])
                .read_to_end(&mut bytes)
                .unwrap();
            bytes
        } else {
            frame[16..].to_vec()
        };
        assert!(
            body.len() >= 18
                && u64::from(u32::from_le_bytes(body[14..18].try_into().unwrap())) == expected,
            "actual native loaded map differs"
        );
    }
}
fn check_fixture(cases: &[Value]) {
    let mut labels = vec![
        ("fresh-create".to_owned(), 5u16),
        ("select".to_owned(), 4),
        ("tutorial-begin".to_owned(), 120),
    ];
    let counts = [0, 2, 2, 3, 4, 4, 1];
    let mut kills = 0;
    for (i, count) in counts.into_iter().enumerate() {
        labels.push((format!("tutorial-load-{i}"), 37));
        for _ in 0..count {
            labels.push((format!("tutorial-fight-{kills}"), 39));
            if kills == 0 {
                labels.push(("tutorial-repeat".to_owned(), 39));
            }
            kills += 1;
        }
        if i < 6 {
            labels.push((format!("tutorial-next-{i}"), 45));
        }
    }
    labels.extend(
        [
            ("tutorial-finish", 46),
            ("tutorial-level-confirm", 475),
            ("tutorial-return", 42),
            ("tutorial-restart-reject", 120),
            ("early-next-reject", 31),
            ("accept-current-story", 31),
            ("repeat-accept", 31),
            ("early-handover-reject", 34),
            ("wrong-gate-position", 36),
            ("wrong-gate-reject", 16),
            ("original-gate", 36),
            ("original-selector", 15),
            ("actual-story-entry", 16),
        ]
        .into_iter()
        .map(|(label, op)| (label.to_owned(), op)),
    );
    assert_eq!(cases.len(), labels.len(), "fixed natural fixture count");
    for (step, (name, op)) in cases.iter().zip(labels) {
        assert!(
            step["Name"] == name && step["Opcode"] == op,
            "fixed fixture sequence only"
        );
        // A fixed actual source fixture generated in this same isolated run,
        // never a general input-driven player or an arbitrary remote target.
        let body = decode(&step["Body"]);
        let allowed = match op {
            5 => body.len() <= 80,
            4 => body.len() == 2,
            120 | 37 | 475 | 42 | 15 => body.is_empty(),
            39 => body.len() == 38,
            45 => body.len() == 64,
            46 => body.len() == 16,
            31 => body.len() == 4,
            34 => body.len() == 6,
            36 => body.len() == 10,
            16 => body.len() == 25,
            _ => false,
        };
        assert!(allowed, "fixed natural fixture shape only");
    }
}

#[test]
#[ignore = "independent actual source plus genuine native natural precondition, disposable MySQL only"]
fn actual_source_natural_3145_precondition() {
    run_precondition(false);
}

#[test]
#[ignore = "actual current native terminal completion SQL fault, fresh isolated role only"]
fn actual_native_natural_terminal_completion_fault() {
    run_precondition(true);
}

fn run_precondition(fault: bool) {
    run_precondition_with(fault, None);
}

type StoryCheck = fn(&mut Client, &mut Conn, &SystemHostClock, &Value);

fn run_precondition_with(fault: bool, story: Option<StoryCheck>) {
    let required = |name| std::env::var(name).expect("missing isolated environment");
    let raw = std::fs::read(required("NATURAL_PREFLIGHT_SOURCE_JSON")).unwrap();
    let source: Value = serde_json::from_slice(&raw).expect("actual same-run source evidence");
    assert!(source["SourceCommit"] == "68d38fbd5e2a26e6cbef6a500325a27299ddac1f");
    assert!(source["RustCommit"] == required("RUST_COMMIT"));
    assert!(source["InitialAccounts"] == 1 && source["InitialCharacters"] == 0);
    let cases = source["Cases"]
        .as_array()
        .expect("actual natural source cases");
    assert_eq!(cases.len(), 46);
    check_fixture(cases);

    let database = required(if fault {
        "NATURAL_PREFLIGHT_FAULT_DATABASE"
    } else {
        "NATURAL_PREFLIGHT_RUST_DATABASE"
    });
    let user = required("NATURAL_PREFLIGHT_SQL_USER");
    let sql_password = required("NATURAL_PREFLIGHT_SQL_PASSWORD");
    let account = required("NATURAL_PREFLIGHT_OWNER");
    let login_password = required("NATURAL_PREFLIGHT_LOGIN_SECRET");
    let mac = required("NATURAL_PREFLIGHT_MAC");
    assert!(
        database
            .strip_prefix(if fault {
                "dnf100_natural_fault_"
            } else {
                "dnf100_natural_rust_"
            })
            .is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    );
    assert!(
        temporary(&user, "cn100_audit_", 12)
            && temporary(&sql_password, "", 48)
            && temporary(&account, "natural_", 8)
            && temporary(&login_password, "", 48)
            && temporary(&mac, "", 12)
    );
    let store = Arc::new(
        NativeMysqlStore::initialize_empty(
            NativeMysqlConfig::local(
                "127.0.0.1:33360".parse().unwrap(),
                &database,
                &user,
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
            .db_name(Some(database))
            .user(Some(user))
            .pass(Some(sql_password)),
    )
    .unwrap();
    let initial = snapshot(&mut sql);
    assert!(
        initial["Accounts"].as_array().unwrap().is_empty()
            && initial["Characters"].as_array().unwrap().is_empty(),
        "fresh isolated native world"
    );
    let clock = Arc::new(SystemHostClock);
    let pending = Arc::new(PendingLogins::default());
    let auth = AuthService::new(store.clone(), pending.clone());
    let fresh = clock.unix_millis().unwrap();
    // Real production registration, no source character/account payload seed.
    let request =
        serde_json::to_vec(&json!({"account":account,"password":login_password,"mac":mac}))
            .unwrap();
    assert_eq!(
        auth.register(&request, (fresh / 1000) as i64)
            .unwrap()
            .status,
        200
    );
    let registered = snapshot(&mut sql);
    assert!(
        registered["Accounts"].as_array().unwrap().len() == 1
            && registered["Characters"].as_array().unwrap().is_empty()
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let game = NativeGameServer::start_with_clock(
        listener,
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
    let mut client = connect(
        address,
        &auth,
        &account,
        &login_password,
        &mac,
        clock.unix_millis().unwrap(),
    );
    let mut checked = 0;
    for step in cases {
        let name = step["Name"].as_str().unwrap();
        // check_fixture has already checked every label in the fixed order.
        if fault {
            println!("NATURAL_3145_FAULT_CASE {name}");
        } else {
            println!("NATURAL_3145_PREFLIGHT_CASE {name}");
        }
        let opcode = step["Opcode"].as_u64().unwrap() as u16;
        let before = snapshot(&mut sql);
        let now = (clock.unix_millis().unwrap() / 1000) as i64;
        println!("NATURAL_3145_PREFLIGHT_CHECK {name} before");
        assert!(
            progress(&before, now) == step["Before"],
            "native original precondition differs"
        );
        if fault && name == "tutorial-fight-15" {
            assert_eq!(opcode, 39);
            assert!(step["Before"]["Tutorial"] == false && step["After"]["Tutorial"] == true);
            // Reject only the genuine finished-flag transition in this fresh
            // native schema. The earlier actual experience save must succeed.
            sql.query_drop(
                "CREATE TRIGGER natural_tutorial_finish_fault BEFORE UPDATE ON cn100_characters FOR EACH ROW BEGIN IF COALESCE(JSON_UNQUOTE(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(OLD.snapshot_json,'$.StateJson')),'$.tutorial_finished')),'false') <> 'true' AND COALESCE(JSON_UNQUOTE(JSON_EXTRACT(JSON_UNQUOTE(JSON_EXTRACT(NEW.snapshot_json,'$.StateJson')),'$.tutorial_finished')),'false') = 'true' THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT='isolated tutorial completion failure'; END IF; END",
            ).unwrap();
            println!("NATURAL_3145_PREFLIGHT_CHECK {name} failure-prefix");
            client.send(opcode, &decode(&step["Body"]));
            // The original genuine SQL exception closes the connection.
            // Do not send a barrier or replay after the failed completion.
            let mut frames = Vec::new();
            let mut closed = false;
            for _ in 0..512 {
                match client.try_frame() {
                    Ok(frame) => frames.push(frame),
                    Err(error)
                        if matches!(
                            error.kind(),
                            std::io::ErrorKind::UnexpectedEof
                                | std::io::ErrorKind::ConnectionReset
                                | std::io::ErrorKind::BrokenPipe
                        ) =>
                    {
                        closed = true;
                        break;
                    }
                    Err(_) => break,
                }
            }
            assert!(closed, "actual terminal save failure must close connection");
            let expected_prefix = step["Signals"]
                .as_array()
                .unwrap()
                .iter()
                .take_while(|value| !(value["Class"] == 0 && value["Opcode"] == 31))
                .cloned()
                .collect::<Vec<_>>();
            assert!(
                step["Signals"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|value| value["Class"] == 0 && value["Opcode"] == 31)
            );
            assert!(!frames.iter().any(|frame| frame[0] == 0 && op(frame) == 31));
            assert!(
                signals(&frames) == expected_prefix,
                "terminal fault lost the original successful combat prefix"
            );
            let after = snapshot(&mut sql);
            sql.query_drop("DROP TRIGGER natural_tutorial_finish_fault")
                .unwrap();
            let mut expected_progress = step["After"].clone();
            // Expected assertion only: the source's actual final XP is
            // retained, but the failed independent completion flag is absent.
            expected_progress["Tutorial"] = json!(false);
            assert!(
                progress(&after, (clock.unix_millis().unwrap() / 1000) as i64) == expected_progress,
                "terminal fault did not retain actual combat experience prefix"
            );
            assert_eq!(
                after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
                1,
                "independent first native physical commit only"
            );
            for key in ["Accounts", "Globals", "Documents"] {
                assert!(
                    before[key] == after[key],
                    "unrelated physical scope changed"
                );
            }
            drop(client);
            game.stop();
            println!("NATIVE_NATURAL_3145_TERMINAL_FAULT_PASS xp-prefix=1 finish=0 n31=0 closed=1");
            return;
        }
        let frames = client.exchange(opcode, &decode(&step["Body"]));
        println!("NATURAL_3145_PREFLIGHT_CHECK {name} signals");
        assert!(
            json!(signals(&frames)) == step["Signals"],
            "native original required response differs"
        );
        println!("NATURAL_3145_PREFLIGHT_CHECK {name} map");
        verify_map(&frames, step);
        let after = snapshot(&mut sql);
        println!("NATURAL_3145_PREFLIGHT_CHECK {name} after");
        assert!(
            progress(&after, (clock.unix_millis().unwrap() / 1000) as i64) == step["After"],
            "native natural state differs"
        );
        println!("NATURAL_3145_PREFLIGHT_CHECK {name} revision");
        assert_eq!(
            after["Revision"].as_i64().unwrap() - before["Revision"].as_i64().unwrap(),
            step["AfterRevision"].as_i64().unwrap() - step["BeforeRevision"].as_i64().unwrap(),
            "original independent physical revision delta"
        );
        if step["Zero"] == true {
            println!("NATURAL_3145_PREFLIGHT_CHECK {name} zero");
            assert!(
                before == after,
                "native rejection/replay altered physical state"
            );
        }
        checked += 1;
    }
    assert!(
        !fault,
        "terminal negative did not reach fixed legitimate final actor"
    );
    assert!(
        progress(
            &snapshot(&mut sql),
            (clock.unix_millis().unwrap() / 1000) as i64
        ) == source["Final"],
        "actual final precondition"
    );
    assert_eq!(checked, 46);
    if let Some(check_story) = story {
        check_story(&mut client, &mut sql, clock.as_ref(), &source);
    }
    drop(client);
    game.stop();
    println!("NATIVE_NATURAL_3145_PREFLIGHT_PASS cases=46 kills=16 level=2 story-entry=1");
}
